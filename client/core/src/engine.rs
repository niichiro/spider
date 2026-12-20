use std::collections::HashSet;
use std::sync::Arc;
use std::{path::PathBuf, time::Duration};

use jiff::{SignedDuration, Timestamp};
use spider_proto::spider::v1;
use spider_proto::spider::v1::event_envelope::Event;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::task::{JoinError, JoinSet};
use tokio::time::Instant;
use tokio_stream::StreamExt;
use uuid::Uuid;

use crate::cache::{Cache, Store};
use crate::core::{Core, PAGE, Tell, ToCore};
use crate::error::Error;
use crate::events::{Flow, Told, Touched, apply};
use crate::link::{Backoff, ServerLink};
use crate::mentions;
use crate::model::{Conversation, Member, Message, Preference, SignInError, Workspace, moment};
use crate::presenter::{sign_in_error, typing_line, workspace};
use crate::remote::{Access, Api, Failure, FetchedPage, Reason, Remote, Tokens};
use crate::screen::Screen;
use crate::session::{self, Session};
use crate::view::{ChatOrThread, Shown, TypingDue, TypingToTell, View};
use crate::wire;
use crate::{Change, Command, Password};

const REFRESH_AHEAD: SignedDuration = SignedDuration::from_secs(60);
/// The least time between two renewals too: a token that lives no longer than [`REFRESH_AHEAD`] would otherwise be renewed in a loop.
const REFRESH_RETRY: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The server, as an `http://` address.
    pub server: String,
    pub data_dir: PathBuf,
    /// The color a mention is shown in, `0xRRGGBB`.
    pub mention_color: u32,
}

/// The account of a member that is in: its session and its cache.
struct SignedIn<C: Cache> {
    session: Session,
    cache: C,
}

/// The account as the engine holds it.
enum Account<C: Cache> {
    /// Nobody is in.
    Out,
    In(SignedIn<C>),
    /// The member signed out, and the UI is out already. What is still with the server is waited for and kept in
    /// the cache; then the server is told of the sign-out — if it listened when the member left.
    Leaving {
        signed: SignedIn<C>,
        server_listens: bool,
    },
}

impl<C: Cache> Account<C> {
    fn is_out(&self) -> bool {
        matches!(self, Self::Out)
    }

    fn is_leaving(&self) -> bool {
        matches!(self, Self::Leaving { .. })
    }

    /// Of whoever's account the engine holds, leaving included: the cache and the session are there.
    fn held(&self) -> Option<&SignedIn<C>> {
        match self {
            Self::Out => None,
            Self::In(signed) | Self::Leaving { signed, .. } => Some(signed),
        }
    }

    fn held_mut(&mut self) -> Option<&mut SignedIn<C>> {
        match self {
            Self::Out => None,
            Self::In(signed) | Self::Leaving { signed, .. } => Some(signed),
        }
    }

    /// Of a member that is in and not on their way out.
    fn signed(&self) -> Option<&SignedIn<C>> {
        match self {
            Self::In(signed) => Some(signed),
            Self::Out | Self::Leaving { .. } => None,
        }
    }

    fn signed_mut(&mut self) -> Option<&mut SignedIn<C>> {
        match self {
            Self::In(signed) => Some(signed),
            Self::Out | Self::Leaving { .. } => None,
        }
    }
}

/// A call to the server, made apart from the engine: the engine goes on, and hears of the answer in
/// [`Engine::on_answer`]. Nothing in the engine waits for the server.
enum Request {
    Workspaces,
    SignIn {
        workspace_id: String,
        email: String,
        password: Password,
    },
    Refresh {
        refresh_token: String,
    },
    SignOut,
    Send(Box<Message>),
    /// The last page of the chat: it takes the place of what is shown.
    Chat {
        conversation_id: String,
    },
    /// A page before the oldest one the cache holds.
    OlderChat {
        conversation_id: String,
        before_server_sequence_id: u64,
    },
    /// The last page of the replies: it takes the place of what is shown.
    Replies {
        root_id: String,
    },
    OlderReplies {
        root_id: String,
        before_server_sequence_id: u64,
    },
    SetReaction {
        message_id: String,
        emoji: String,
        active: bool,
    },
    SetTyping {
        place: ChatOrThread,
        typing: bool,
    },
    SetPreference {
        conversation_id: String,
        preference: Preference,
        value: bool,
    },
    OpenDirect {
        partner_id: String,
    },
    MarkRead {
        place: ChatOrThread,
        up_to_server_sequence_id: u64,
    },
}

/// What a call brought.
enum Outcome {
    Workspaces(Vec<Workspace>),
    SignedIn(Access),
    Renewed(Tokens),
    Sent(Message),
    Page(FetchedPage),
    Conversation(Conversation),
    Done,
}

struct Answer {
    /// Made once more after the session was renewed: a second refusal is final.
    again: bool,
    request: Request,
    result: Result<Outcome, Failure>,
}

/// What is asked of the server and not answered yet. What would be asked for again is the same call.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Asked {
    /// A message is with the server: the next one waits for it, in the order they came.
    Message,
    OlderChat,
    OlderReplies,
    /// The chat is loaded anew: what the stream brings waits meanwhile ([`Engine::stream_may_come`]).
    Chat(String),
    Replies(String),
}

impl Request {
    /// Made with the session's access token.
    fn signed(&self) -> bool {
        !matches!(
            self,
            Request::Workspaces | Request::SignIn { .. } | Request::Refresh { .. }
        )
    }

    /// What this call holds until it is answered.
    fn asked(&self) -> Option<Asked> {
        Some(match self {
            Request::Send(_) => Asked::Message,
            Request::Chat { conversation_id } => Asked::Chat(conversation_id.clone()),
            Request::OlderChat { .. } => Asked::OlderChat,
            Request::Replies { root_id } => Asked::Replies(root_id.clone()),
            Request::OlderReplies { .. } => Asked::OlderReplies,
            _ => return None,
        })
    }

    async fn ask<R: Remote>(&self, remote: &R, token: &str) -> Result<Outcome, Failure> {
        let page = PAGE as u32;
        Ok(match self {
            Request::Workspaces => Outcome::Workspaces(remote.workspaces().await?),
            Request::SignIn {
                workspace_id,
                email,
                password,
            } => Outcome::SignedIn(
                remote
                    .sign_in(workspace_id, email, password.reveal())
                    .await?,
            ),
            Request::Refresh { refresh_token } => {
                Outcome::Renewed(remote.refresh(refresh_token).await?)
            }
            Request::SignOut => {
                remote.sign_out(token).await?;
                Outcome::Done
            }
            Request::Send(message) => Outcome::Sent(remote.send(token, message).await?),
            Request::Chat { conversation_id } => {
                Outcome::Page(remote.chat(token, conversation_id, 0, page).await?)
            }
            Request::OlderChat {
                conversation_id,
                before_server_sequence_id,
            } => Outcome::Page(
                remote
                    .chat(token, conversation_id, *before_server_sequence_id, page)
                    .await?,
            ),
            Request::Replies { root_id } => {
                Outcome::Page(remote.replies(token, root_id, 0, page).await?)
            }
            Request::OlderReplies {
                root_id,
                before_server_sequence_id,
            } => Outcome::Page(
                remote
                    .replies(token, root_id, *before_server_sequence_id, page)
                    .await?,
            ),
            Request::SetReaction {
                message_id,
                emoji,
                active,
            } => {
                remote
                    .set_reaction(token, message_id, emoji, *active)
                    .await?;
                Outcome::Done
            }
            Request::SetTyping { place, typing } => {
                remote
                    .set_typing(
                        token,
                        &place.conversation_id,
                        place.thread_root_id.as_deref(),
                        *typing,
                    )
                    .await?;
                Outcome::Done
            }
            Request::SetPreference {
                conversation_id,
                preference,
                value,
            } => Outcome::Conversation(
                remote
                    .set_preference(token, conversation_id, *preference, *value)
                    .await?,
            ),
            Request::OpenDirect { partner_id } => {
                Outcome::Conversation(remote.open_direct(token, partner_id).await?)
            }
            Request::MarkRead {
                place,
                up_to_server_sequence_id,
            } => {
                remote
                    .mark_read(
                        token,
                        &place.conversation_id,
                        place.thread_root_id.as_deref(),
                        *up_to_server_sequence_id,
                    )
                    .await?;
                Outcome::Done
            }
        })
    }
}

struct Engine<R: Remote, C: Cache> {
    options: Options,
    remote: Arc<R>,
    account: Account<C>,
    workspaces: Vec<Workspace>,
    view: View,
    /// What the UI is shown, as rows.
    screen: Screen,
    link: ServerLink,
    /// When to send what waits again.
    retry_at: Option<Instant>,
    retry_after: Backoff,
    token_refresh_at: Option<Instant>,
    /// The calls on their way; each comes back in [`Engine::on_answer`].
    requests: JoinSet<Answer>,
    /// What the calls on their way hold: asked for again, it would be the same call.
    asked: HashSet<Asked>,
    /// Commands that came while the session was being opened or closed: done once it is there, in the order they came.
    waiting_for_the_session: Vec<Command>,
    with_server: WithServer,
}

/// What is with the server and what waits on it. All of it belongs to the session, and is let go of when the session changes.
#[derive(Default)]
struct WithServer {
    /// The sign-in is with the server: commands that come meanwhile wait for it.
    signing_in: bool,
    /// One tell of typing is with the server at a time, in the order they came; the rest wait.
    typing: Option<(ChatOrThread, bool)>,
    typing_waiting: Vec<(ChatOrThread, bool)>,
    renewal: Option<Renewal>,
}

/// The session is being renewed; what waits for it.
#[derive(Default)]
struct Renewal {
    /// The stream was refused with the dead token: it is opened again, or the member is signed out.
    stream: bool,
    /// The timer asked: a server not reached is asked again later.
    planned: bool,
    /// Calls refused with the dead token, and whether each was already made again once.
    waiting: Vec<(Request, bool)>,
}

/// The engine as this application has it: the server over gRPC, the cache in SQLite.
impl Engine<Api, Store> {
    fn new(options: Options) -> Result<Self, Error> {
        let remote = Api::new(&options.server)
            .map_err(|error| Error::Server(options.server.clone(), Box::new(error)))?;
        // A session kept for another server opens nothing on this one.
        let saved =
            session::load(&options.data_dir)?.filter(|saved| saved.server == options.server);
        let account = match saved {
            Some(session) => Account::In(SignedIn {
                cache: open_cache(&options.data_dir, &session)?,
                session,
            }),
            None => Account::Out,
        };
        let screen = Screen::new(options.mention_color);
        Ok(Self {
            remote: Arc::new(remote),
            account,
            workspaces: Vec::new(),
            view: View::default(),
            screen,
            link: ServerLink::default(),
            retry_at: None,
            retry_after: Backoff::default(),
            token_refresh_at: None,
            requests: JoinSet::new(),
            asked: HashSet::new(),
            waiting_for_the_session: Vec::new(),
            with_server: WithServer::default(),
            options,
        })
    }
}

enum FromStream {
    Opened,
    Event(Box<v1::EventEnvelope>),
    /// The stream ended: with what went wrong, when anything did.
    Ended(Option<Failure>),
}

async fn pump<R: Remote>(
    remote: Arc<R>,
    token: String,
    after_server_sequence_id: u64,
    to_core: UnboundedSender<FromStream>,
) {
    let events = match remote.event_stream(&token, after_server_sequence_id).await {
        Ok(events) => events,
        Err(failure) => {
            let _ = to_core.send(FromStream::Ended(Some(failure)));
            return;
        }
    };
    let mut events = std::pin::pin!(events);
    if to_core.send(FromStream::Opened).is_err() {
        return;
    }
    loop {
        let next = match events.next().await {
            Some(Ok(envelope)) => FromStream::Event(Box::new(envelope)),
            Some(Err(failure)) => FromStream::Ended(Some(failure)),
            None => FromStream::Ended(None),
        };
        // Whoever stopped listening hears nothing more.
        let ended = matches!(next, FromStream::Ended(_));
        if to_core.send(next).is_err() || ended {
            return;
        }
    }
}

impl<R: Remote, C: Cache> Engine<R, C> {
    fn start(
        &mut self,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        if self.account.is_out() {
            emit(Change::SignedOut);
            self.look_for_server(emit);
            return Ok(());
        }
        self.on_signed_in(None, events, emit)
    }

    /// From where the cache stands: a snapshot when it never got an event, the last one it got otherwise.
    fn connect(
        &mut self,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let Some(token) = self.token() else {
            return Ok(());
        };
        let after_server_sequence_id = self.cache().account()?.server_sequence_id;
        let (sent, received) = mpsc::unbounded_channel();
        // What the stream before would have brought is not waited for.
        let task = tokio::spawn(pump(
            self.remote.clone(),
            token,
            after_server_sequence_id,
            sent,
        ))
        .abort_handle();
        self.link.opening_stream(task, emit);
        *events = received;
        tracing::debug!(from = after_server_sequence_id, "the stream is opened");
        Ok(())
    }

    fn on_stream(
        &mut self,
        message: Option<FromStream>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        // The task behind the stream is gone without a word: the stream ended all the same, and is opened again.
        let Some(message) = message else {
            return self.stream_ended(None, emit);
        };
        // What is already waiting is taken all at once, and applied in one go.
        let mut waiting = vec![message];
        while let Ok(next) = events.try_recv() {
            waiting.push(next);
        }
        let mut batch = Vec::new();
        for next in waiting {
            match next {
                FromStream::Event(envelope) => batch.push(*envelope),
                FromStream::Opened => self.link.stream_opened(emit),
                FromStream::Ended(how) => {
                    if !batch.is_empty() {
                        self.apply(batch, events, emit)?;
                    }
                    return self.stream_ended(how, emit);
                }
            }
        }
        if !batch.is_empty() {
            self.apply(batch, events, emit)?;
        }
        Ok(())
    }

    /// A refused session is renewed, and the answer opens the stream again or signs the member out; otherwise the server is
    /// tried again later, a little later each time.
    fn stream_ended(&mut self, how: Option<Failure>, emit: Tell<'_>) -> Result<(), Error> {
        let refused = matches!(
            how.as_ref().and_then(|failure| failure.reason()),
            Some(Reason::Unauthenticated)
        );
        if refused {
            self.renew(|renewal| renewal.stream = true);
            return Ok(());
        }
        let again = self.link.went_offline(emit);
        tracing::debug!(?how, in = ?again, "the stream ended; tried again later");
        Ok(())
    }

    fn on_wakeup(
        &mut self,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let now = Instant::now();
        if self.link.due(now) {
            if self.account.is_out() {
                self.look_for_server(emit);
            } else {
                self.connect(events, emit)?;
            }
        }
        if self.token_refresh_at.is_some_and(|at| at <= now) {
            self.token_refresh_at = None;
            self.renew(|renewal| renewal.planned = true);
        }
        if self.retry_at.is_some_and(|at| at <= now) {
            self.retry_at = None;
            self.send_pending()?;
        }
        // Typing indicators go out on their own.
        if self.view.drop_expired_typing(now) {
            self.show_typing(emit);
        }
        // Time labels of what is shown stand differently on the minute.
        if self.screen.relabel_at().is_some_and(|at| at <= now) {
            self.screen.relabel(emit);
        }
        self.tell_typing_due(now);
        for place in self.view.marks_due(now) {
            self.mark_read(&place)?;
        }
        Ok(())
    }

    fn next_wakeup(&self) -> Option<Instant> {
        [
            self.link.retry_at(),
            self.retry_at,
            self.token_refresh_at,
            self.view.next_mark(),
            self.view.next_typing_out(),
            self.view.next_keystroke_check(),
            self.screen.relabel_at(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Asked again and again, a little later each time, until the server answers.
    fn look_for_server(&mut self, emit: Tell<'_>) {
        self.link.checking(emit);
        self.call(Request::Workspaces, false);
    }

    fn cache(&self) -> &C {
        &self.account.held().expect("a session opens a cache").cache
    }

    fn cache_mut(&mut self) -> &mut C {
        &mut self
            .account
            .held_mut()
            .expect("a session opens a cache")
            .cache
    }

    fn user(&self) -> Option<String> {
        self.account
            .held()
            .map(|signed| signed.session.user_id.clone())
    }

    fn token(&self) -> Option<String> {
        self.account
            .held()
            .map(|signed| signed.session.access_token.clone())
    }

    fn sign_in(&mut self, workspace_id: String, email: String, password: Password) {
        self.with_server.signing_in = true;
        self.call(
            Request::SignIn {
                workspace_id,
                email,
                password,
            },
            false,
        );
    }

    fn sign_in_error(&self, failure: &Failure, workspace_id: &str, email: &str) -> SignInError {
        if failure.server_not_reached() {
            return SignInError::Offline;
        }
        match failure.reason() {
            Some(Reason::InvalidCredentials) => SignInError::InvalidCredentials,
            Some(Reason::NotMember) => SignInError::NotMember {
                email: email.to_owned(),
                workspace: self
                    .workspaces
                    .iter()
                    .find(|workspace| workspace.id == workspace_id)
                    .map_or_else(
                        || workspace_id.to_owned(),
                        |workspace| workspace.name.clone(),
                    ),
            },
            Some(Reason::UnknownWorkspace) => SignInError::UnknownWorkspace,
            Some(Reason::InvalidEmail) => SignInError::InvalidEmail,
            Some(Reason::TooManyAttempts) => SignInError::TooManyAttempts,
            // Said what the client cannot tell apart.
            _ => SignInError::Failed,
        }
    }

    fn welcomed(
        &mut self,
        access: Access,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let session = Session {
            server: self.options.server.clone(),
            user_id: access.me.id.clone(),
            workspace_id: access.workspace.id.clone(),
            access_token: access.tokens.access_token,
            access_expires_at: access.tokens.access_expires_at,
            refresh_token: access.tokens.refresh_token,
        };
        // The session file is for the next start. What cannot be written now
        // is mended by the next sign-in.
        if let Err(error) = session::save(&self.options.data_dir, &session) {
            tracing::error!(%error, "the session could not be kept");
        }
        let cache = open_cache(&self.options.data_dir, &session)?;
        self.account = Account::In(SignedIn { session, cache });
        self.session_changed();
        self.on_signed_in(Some((access.me, access.workspace.name)), events, emit)?;
        // What came too early is done now, as the member is in.
        for command in std::mem::take(&mut self.waiting_for_the_session) {
            self.on_command(command, emit)?;
        }
        Ok(())
    }

    /// The session is open: the UI is put into the workspace as the cache holds it, and the stream opens.
    fn on_signed_in(
        &mut self,
        signed_in_as: Option<(Member, String)>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        self.link.stream_stopped();
        self.view = View::default();
        if let Some((me, workspace)) = &signed_in_as {
            self.cache_mut().in_transaction(|cache| {
                cache.keep_member(me)?;
                cache.set_workspace_name(workspace)
            })?;
        }
        let (me, workspace, open, members, chats) = self.cache_mut().in_transaction(|cache| {
            let account = cache.account()?;
            // A cache made anew knows nobody, the member included: it knows
            // them by their id from now on, and the stream says the rest.
            let me = match cache.member(&account.user_id)? {
                Some(me) => me,
                None => {
                    let me = Member::placeholder(&account.user_id);
                    cache.keep_member(&me)?;
                    me
                }
            };
            Ok((
                me,
                account.workspace_name,
                account.open_conversation_id,
                cache.members()?,
                cache.conversations()?,
            ))
        })?;
        self.screen.signed_out();
        emit(self.screen.signed_in(me, &workspace));
        self.screen.members_listed(&members, emit);
        self.screen.conversations_listed(chats, emit);
        if let Some(conversation_id) = open {
            self.view.open = Some(Shown {
                conversation_id: conversation_id.clone(),
                thread_root_id: None,
            });
            self.show_chat_of(&conversation_id, emit)?;
        }
        self.plan_token_refresh();
        self.connect(events, emit)
    }

    /// The member is out at once. What is still with the server is waited for and kept in the cache; the server
    /// is told last, while its token lives for what was asked before.
    fn sign_out(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if self.account.is_leaving() {
            return Ok(());
        }
        let Account::In(signed) = std::mem::replace(&mut self.account, Account::Out) else {
            // Nobody is in: said all the same, and the server is looked for again.
            emit(Change::SignedOut);
            self.look_for_server(emit);
            return Ok(());
        };
        let server_listens = self.link.in_step();
        // The stream and the timers are of the session: they end here.
        self.link.close_stream();
        self.retry_at = None;
        self.token_refresh_at = None;
        // Nothing that waited for a renewed token is made: the token ends with the session.
        self.with_server.renewal = None;
        self.with_server.typing_waiting.clear();
        self.view = View::default();
        self.screen.signed_out();
        self.forget_the_session_on_the_disk();
        emit(Change::SignedOut);
        self.account = Account::Leaving {
            signed,
            server_listens,
        };
        self.tell_the_server_of_the_sign_out(emit)
    }

    /// The file of the session is for the next start: without it the next start asks for a sign-in.
    fn forget_the_session_on_the_disk(&self) {
        if let Err(error) = session::clear(&self.options.data_dir) {
            tracing::error!(%error, "the data folder still knows the session");
        }
    }

    /// Once nothing is with the server any more, the member that is leaving is let go of: the server is told,
    /// if it listened when they left, or could not have been.
    fn tell_the_server_of_the_sign_out(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let Account::Leaving { server_listens, .. } = self.account else {
            return Ok(());
        };
        if !self.requests.is_empty() {
            return Ok(());
        }
        if server_listens {
            self.call(Request::SignOut, false);
            return Ok(());
        }
        self.signed_out(emit)
    }

    /// The member is out for good: what came while they were leaving is done now.
    fn signed_out(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let waiting = std::mem::take(&mut self.waiting_for_the_session);
        self.on_signed_out();
        self.look_for_server(emit);
        for command in waiting {
            self.on_command(command, emit)?;
        }
        Ok(())
    }

    /// The session is let go of: nothing asked under it is heard, and the cache is closed. Its file stays:
    /// what was not sent yet waits in it for the next time this account is in.
    fn on_signed_out(&mut self) {
        self.link.stream_stopped();
        self.retry_at = None;
        self.token_refresh_at = None;
        self.session_changed();
        self.waiting_for_the_session.clear();
        self.account = Account::Out;
    }

    /// Nothing asked under the session there was is heard, and nothing waits on the server any more.
    fn session_changed(&mut self) {
        // The calls on their way go with the set that holds them: an answer that is late comes to nobody.
        self.requests = JoinSet::new();
        self.asked.clear();
        self.with_server = WithServer::default();
    }

    fn session_expired(&mut self, emit: Tell<'_>) {
        tracing::info!("the session is over: the server would not keep it alive");
        self.forget_the_session_on_the_disk();
        self.on_signed_out();
        self.view = View::default();
        self.screen.signed_out();
        emit(Change::SignedOut);
        let reason = SignInError::SessionExpired;
        emit(Change::SignInFailed {
            reason: reason.clone(),
            text: sign_in_error(&reason),
        });
        self.tell_workspaces(emit);
    }

    fn tell_workspaces(&self, emit: Tell<'_>) {
        let rows = self.workspaces.iter().map(workspace).collect();
        emit(Change::Workspaces(rows));
    }

    /// One renewal at a time: what needs it is noted on the one on its way, or starts one.
    fn renew(&mut self, note: impl FnOnce(&mut Renewal)) {
        if self.with_server.renewal.is_none() {
            self.with_server.renewal = Some(Renewal::default());
            let refresh_token = self
                .account
                .held()
                .map(|signed| signed.session.refresh_token.clone())
                .unwrap_or_default();
            self.call(Request::Refresh { refresh_token }, false);
        }
        if let Some(renewal) = self.with_server.renewal.as_mut() {
            note(renewal);
        }
    }

    fn session_renewed(
        &mut self,
        result: Result<Tokens, &Failure>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let Some(renewal) = self.with_server.renewal.take() else {
            return Ok(());
        };
        let failure = match result {
            Ok(tokens) => {
                self.tokens_renewed(tokens);
                if renewal.stream {
                    self.connect(events, emit)?;
                }
                for (request, again) in renewal.waiting {
                    self.call(request, !again);
                }
                return Ok(());
            }
            Err(failure) => failure,
        };
        let over = matches!(
            failure.reason(),
            Some(Reason::InvalidRefreshToken | Reason::Unauthenticated)
        );
        if renewal.stream {
            if over {
                self.session_expired(emit);
            }
            let again = self.link.went_offline(emit);
            tracing::debug!(%failure, in = ?again, "the session could not be renewed; tried again later");
            return Ok(());
        }
        // Asked for by the timer: a server not reached is asked again later.
        if renewal.planned && !over {
            self.token_refresh_at = Some(Instant::now() + REFRESH_RETRY);
        }
        let told = if over { &Failure::SessionOver } else { failure };
        for (request, _) in renewal.waiting {
            self.refused(request, told, events, emit)?;
        }
        Ok(())
    }

    fn tokens_renewed(&mut self, tokens: Tokens) {
        let Some(signed) = self.account.signed_mut() else {
            return;
        };
        signed.session.access_token = tokens.access_token;
        signed.session.access_expires_at = tokens.access_expires_at;
        signed.session.refresh_token = tokens.refresh_token;
        // The file is for the next start, as at the sign-in.
        if let Err(error) = session::save(&self.options.data_dir, &signed.session) {
            tracing::error!(%error, "the renewed session could not be kept");
        }
        self.plan_token_refresh();
    }

    /// Starts a call apart from the engine; its answer comes back in [`Engine::on_answer`]. Nothing here waits for the server.
    fn call(&mut self, request: Request, again: bool) {
        // Nothing goes to the server once the member is leaving, but the word of it.
        if self.account.is_leaving() && !matches!(request, Request::SignOut) {
            return;
        }
        // Held from now on, while the call may wait for a token: asked for again, it would be the same call.
        if let Some(asked) = request.asked() {
            self.asked.insert(asked);
        }
        // The token is being renewed: the call goes with the new one.
        if request.signed() && self.with_server.renewal.is_some() {
            self.renew(|renewal| renewal.waiting.push((request, again)));
            return;
        }
        let remote = self.remote.clone();
        let token = self.token().unwrap_or_default();
        self.requests.spawn(async move {
            let result = request.ask(&*remote, &token).await;
            Answer {
                again,
                request,
                result,
            }
        });
    }

    /// The call is answered, or refused for good: what it held can be asked for again.
    fn settled(&mut self, request: &Request) {
        if let Some(asked) = request.asked() {
            self.asked.remove(&asked);
        }
    }

    fn on_answer(
        &mut self,
        answer: Option<Result<Answer, JoinError>>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        // A call that was cancelled, or whose task died, is not heard of.
        let Some(Ok(answer)) = answer else {
            tracing::debug!("a call to the server ended without an answer");
            return Ok(());
        };
        let Answer {
            again,
            request,
            result,
        } = answer;
        // The server refused the token: the session is renewed and the call made once more.
        let refused = matches!(
            &result,
            Err(failure)
                if !again
                    && request.signed()
                    && failure.reason() == Some(Reason::Unauthenticated)
        );
        // The session of a member that is leaving is not renewed: it ends with them.
        if refused && !self.account.is_leaving() {
            self.renew(|renewal| renewal.waiting.push((request, false)));
            return Ok(());
        }
        let settled = match result {
            Ok(outcome) => self.answered(request, outcome, events, emit),
            Err(failure) => self.refused(request, &failure, events, emit),
        };
        // What was with the server may have been the last of it.
        self.tell_the_server_of_the_sign_out(emit)?;
        settled
    }

    /// What a call brought is put where it belongs.
    fn answered(
        &mut self,
        request: Request,
        outcome: Outcome,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        self.settled(&request);
        match (request, outcome) {
            (Request::Workspaces, Outcome::Workspaces(workspaces)) => {
                self.workspaces = workspaces;
                self.tell_workspaces(emit);
                self.link.signed_in(emit);
            }
            (Request::SignIn { .. }, Outcome::SignedIn(access)) => {
                return self.welcomed(access, events, emit);
            }
            (Request::Refresh { .. }, Outcome::Renewed(tokens)) => {
                return self.session_renewed(Ok(tokens), events, emit);
            }
            (Request::SignOut, Outcome::Done) => return self.signed_out(emit),
            (Request::Send(message), Outcome::Sent(row)) => {
                self.retry_after.reset();
                self.accepted_by_server(row, &message.id, message.is_reply(), emit)?;
                self.send_pending()?;
            }
            (Request::Chat { conversation_id }, Outcome::Page(page)) => {
                return self.chat_came(conversation_id, page, emit);
            }
            (
                Request::OlderChat {
                    conversation_id, ..
                },
                Outcome::Page(page),
            ) => return self.older_chat_came(conversation_id, page, emit),
            (Request::Replies { root_id }, Outcome::Page(page)) => {
                return self.replies_came(root_id, page, emit);
            }
            (Request::OlderReplies { root_id, .. }, Outcome::Page(page)) => {
                return self.older_replies_came(root_id, page, emit);
            }
            (
                Request::SetPreference {
                    preference, value, ..
                },
                Outcome::Conversation(told),
            ) => {
                return self.preference_set(preference, value, told, emit);
            }
            (Request::OpenDirect { .. }, Outcome::Conversation(conversation)) => {
                return self.direct_opened(conversation, emit);
            }
            (Request::SetTyping { .. }, Outcome::Done) => self.typing_answered(),
            (Request::SetReaction { .. } | Request::MarkRead { .. }, Outcome::Done) => {}
            _ => tracing::debug!("the answer does not fit the call"),
        }
        Ok(())
    }

    /// A call was refused, or the server was not reached: what becomes of what was asked.
    fn refused(
        &mut self,
        request: Request,
        failure: &Failure,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        self.settled(&request);
        match request {
            Request::Workspaces => {
                tracing::debug!(%failure, "the server is not reached");
                self.link.went_offline(emit);
            }
            Request::SignIn {
                workspace_id,
                email,
                ..
            } => {
                self.with_server.signing_in = false;
                self.waiting_for_the_session.clear();
                let reason = self.sign_in_error(failure, &workspace_id, &email);
                let text = sign_in_error(&reason);
                emit(Change::SignInFailed { reason, text });
                // The server went while the member sat at the sign-in: it is
                // looked for again, as when it was not there at the start.
                if failure.server_not_reached() {
                    self.link.went_offline(emit);
                }
            }
            Request::Refresh { .. } => return self.session_renewed(Err(failure), events, emit),
            Request::SignOut => {
                tracing::debug!(%failure, "the server was not told of the sign-out");
                return self.signed_out(emit);
            }
            Request::Send(message) => {
                return self.message_refused(*message, failure, emit);
            }
            Request::Chat { conversation_id } => {
                // Asked for again when the stream is back.
                tracing::debug!(%failure, chat = %conversation_id, "the log was not brought");
            }
            Request::OlderChat { .. } => {
                tracing::debug!(%failure, "no older messages were brought");
            }
            Request::Replies { .. } => {
                tracing::debug!(%failure, "the replies were not brought");
            }
            Request::OlderReplies { .. } => {
                tracing::debug!(%failure, "no older replies were brought");
            }
            Request::SetReaction { .. } => {
                tracing::debug!(%failure, "the reaction was not set");
            }
            Request::SetTyping { place, typing } => {
                tracing::debug!(%failure, typing, "the others are not told of typing");
                // The others could not be told: the next beat tells them, or the stream coming back.
                if typing {
                    self.view.typing_not_told_at(&place);
                }
                self.typing_answered();
            }
            Request::SetPreference { .. } => {
                tracing::debug!(%failure, "the preference was not set");
            }
            Request::OpenDirect { .. } => {
                self.view.direct_refused();
                tracing::debug!(%failure, "the direct chat was not opened");
            }
            Request::MarkRead { .. } => {
                tracing::debug!(%failure, "the server is not told what was read");
            }
        }
        Ok(())
    }

    fn plan_token_refresh(&mut self) {
        self.token_refresh_at = self.account.signed().and_then(|signed| {
            // A token that lives no longer than the head start would be due at once, and at once again:
            // it is left to die, and the first call that finds it dead trades the session in.
            let wait = signed.session.refresh_in(Timestamp::now(), REFRESH_AHEAD);
            let wait = Duration::try_from(wait)
                .unwrap_or_default()
                .max(REFRESH_RETRY);
            Instant::now().checked_add(wait)
        });
    }

    fn on_command(&mut self, command: Command, emit: Tell<'_>) -> Result<(), Error> {
        // While the session is being opened or closed, a command waits for it and is not lost.
        let changing = self.with_server.signing_in || self.account.is_leaving();
        if changing && !matches!(command, Command::SignOut) {
            self.waiting_for_the_session.push(command);
            return Ok(());
        }
        // Nothing of the workspace is asked of a client that is signed out.
        if self.account.is_out() && !matches!(command, Command::SignIn { .. }) {
            return Ok(());
        }
        match command {
            Command::SignIn {
                workspace_id,
                email,
                password,
            } => self.sign_in(workspace_id, email, password),
            Command::SignOut => self.sign_out(emit)?,
            Command::OpenConversation { id } => self.open_conversation(&id, emit)?,
            Command::ShowThread { root_id } => self.show_thread(&root_id, emit)?,
            Command::HideThread => self.hide_thread(emit)?,
            Command::LoadOlder => self.load_older()?,
            Command::LoadOlderReplies => self.load_older_replies()?,
            Command::Send {
                conversation_id,
                thread_root_id,
                text,
            } => {
                self.send(conversation_id, thread_root_id, text, emit)?;
            }
            Command::Retry { message_id } => self.retry(&message_id, emit)?,
            Command::Discard { message_id } => self.discard(&message_id, emit)?,
            Command::ToggleReaction { message_id, emoji } => self.react(message_id, emoji),
            Command::TogglePreference {
                conversation_id,
                preference,
            } => self.toggle_preference(conversation_id, preference)?,
            Command::OpenDirect { partner_id } => self.open_direct(partner_id)?,
            Command::Reading {
                thread_root_id,
                reading,
            } => {
                if let Some(place) = self.view.place(thread_root_id) {
                    self.view.reading(place, reading, Instant::now());
                }
            }
            Command::Typing {
                thread_root_id,
                typing,
            } => self.typing(thread_root_id, typing),
        }
        Ok(())
    }

    fn open_conversation(&mut self, id: &str, emit: Tell<'_>) -> Result<(), Error> {
        let same = self
            .view
            .open
            .as_ref()
            .is_some_and(|open| open.conversation_id == id && open.thread_root_id.is_none());
        if same {
            return Ok(());
        }
        let stopped = self.view.moved_to(Shown {
            conversation_id: id.to_owned(),
            thread_root_id: None,
        });
        if let Some(place) = stopped {
            self.tell_typing_now(place, false);
        }
        self.screen.thread_closed(emit);
        self.cache_mut().set_open_conversation(Some(id))?;
        // Offline, or not yet in step, the chat is what the cache holds; the
        // server is asked for it once the stream is back. Asked for, it is
        // shown as it comes.
        let loaded = self.cache().chat_loaded(id)?;
        if self.link.in_step() && !loaded {
            self.load_chat(id)?;
            return Ok(());
        }
        self.show_chat_of(id, emit)
    }

    fn show_thread(&mut self, root: &str, emit: Tell<'_>) -> Result<(), Error> {
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        if open.thread_root_id.as_deref() == Some(root) {
            return Ok(());
        }
        // A thread is opened from its root, which the open chat shows.
        let shown = self.cache().message(root)?.is_some_and(|row| {
            row.thread_root_id.is_none() && row.conversation_id == open.conversation_id
        });
        if !shown {
            return Ok(());
        }
        let stopped = self.view.moved_to(Shown {
            conversation_id: open.conversation_id,
            thread_root_id: Some(root.to_owned()),
        });
        if let Some(place) = stopped {
            self.tell_typing_now(place, false);
        }
        let loaded = self.cache().replies_loaded(root)?;
        if self.link.in_step() && !loaded {
            self.load_replies(root)?;
            return Ok(());
        }
        self.show_thread_of(root, emit)
    }

    fn hide_thread(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if let Some(place) = self.view.thread_closed() {
            self.tell_typing_now(place, false);
        }
        self.screen.thread_closed(emit);
        self.show_typing(emit);
        Ok(())
    }

    fn send(
        &mut self,
        conversation_id: String,
        thread_root_id: Option<String>,
        text: String,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let text = text.trim();
        let Some(me) = self.user().filter(|_| !text.is_empty()) else {
            return Ok(());
        };
        // Only a chat the member takes part in is written in.
        if self.cache().conversation(&conversation_id)?.is_none() {
            tracing::debug!(chat = %conversation_id, "a message is asked for in a chat the member is not in");
            return Ok(());
        }
        // The key the message is sent under is its id until the server
        // gives it one.
        let id = Uuid::new_v4().simple().to_string();
        let pending = Message::pending(
            &id,
            &conversation_id,
            thread_root_id,
            &me,
            Timestamp::now(),
            mentions::tokenized(text, self.screen.members()),
        );
        self.cache_mut().keep_message(&pending)?;
        let touched = Touched {
            chat: vec![pending.clone()],
            thread: vec![pending],
            ..Touched::default()
        };
        self.show_touched(&touched, emit);
        self.send_pending()
    }

    /// One message is with the server at a time, the oldest first; its answer sends the next.
    fn send_pending(&mut self) -> Result<(), Error> {
        if !self.link.in_step() || self.asked.contains(&Asked::Message) {
            return Ok(());
        }
        let Some(next) = self.cache().next_pending()? else {
            return Ok(());
        };
        self.call(Request::Send(Box::new(next)), false);
        Ok(())
    }

    /// The server did not take the message, or was not reached: what becomes of it, and of those that wait behind it.
    fn message_refused(
        &mut self,
        mut message: Message,
        failure: &Failure,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let key = message.id.clone();
        if failure.session_over() {
            return Ok(());
        }
        if failure.transient() {
            self.retry_at = Some(Instant::now() + self.retry_after.next());
            return Ok(());
        }
        tracing::info!(reason = ?failure.reason(), message = %key, "the server would not take a message");
        // Taken by the server meanwhile: the echo tells of it.
        if self.cache_mut().set_failed(&key, true)? {
            message.failed = true;
            let touched = Touched {
                chat: vec![message.clone()],
                thread: vec![message],
                ..Touched::default()
            };
            self.show_touched(&touched, emit);
        }
        self.send_pending()
    }

    fn accepted_by_server(
        &mut self,
        row: Message,
        key: &str,
        was_reply: bool,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let mut touched = Touched::default();
        let waited = self
            .cache_mut()
            .in_transaction(|cache| cache.accept_message(&row, key))?
            .is_some();
        if waited {
            let gone = if was_reply {
                &mut touched.thread_gone
            } else {
                &mut touched.chat_gone
            };
            gone.push(key.to_owned());
        }
        touched.chat.push(row.clone());
        touched.thread.push(row);
        self.show_touched(&touched, emit);
        Ok(())
    }

    fn retry(&mut self, message_id: &str, emit: Tell<'_>) -> Result<(), Error> {
        self.cache_mut().set_failed(message_id, false)?;
        let mut touched = Touched::default();
        if let Some(row) = self.cache().message(message_id)? {
            touched.chat.push(row.clone());
            touched.thread.push(row);
        }
        self.show_touched(&touched, emit);
        self.send_pending()
    }

    fn discard(&mut self, message_id: &str, emit: Tell<'_>) -> Result<(), Error> {
        let mut touched = Touched::default();
        self.cache_mut().in_transaction(|cache| {
            let reply = cache.message(message_id)?.is_some_and(|row| row.is_reply());
            // What the server took meanwhile stays.
            if cache.discard_pending(message_id)? {
                let gone = if reply {
                    &mut touched.thread_gone
                } else {
                    &mut touched.chat_gone
                };
                gone.push(message_id.to_owned());
            }
            Ok(())
        })?;
        self.show_touched(&touched, emit);
        Ok(())
    }

    /// One page is asked for at a time: asked for again, it would be the same page.
    fn load_older(&mut self) -> Result<(), Error> {
        if !self.link.in_step() || self.asked.contains(&Asked::OlderChat) {
            return Ok(());
        }
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let Some(before_server_sequence_id) = self
            .cache()
            .oldest_server_sequence_id(&open.conversation_id, None)?
        else {
            return Ok(());
        };
        self.call(
            Request::OlderChat {
                conversation_id: open.conversation_id,
                before_server_sequence_id,
            },
            false,
        );
        Ok(())
    }

    fn older_chat_came(
        &mut self,
        conversation_id: String,
        page: FetchedPage,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        self.cache_mut().in_transaction(|cache| {
            for row in &page.messages {
                cache.keep_message(row)?;
            }
            cache.set_has_older(&conversation_id, page.has_older)
        })?;
        // Told of where the chat is the open one; elsewhere the page
        // waits in the cache for when the chat is opened.
        self.show_page_of(&conversation_id, page.messages, page.has_older, emit);
        Ok(())
    }

    /// One page is asked for at a time: asked for again, it would be the same page.
    fn load_older_replies(&mut self) -> Result<(), Error> {
        if !self.link.in_step() || self.asked.contains(&Asked::OlderReplies) {
            return Ok(());
        }
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let Some(root) = open.thread_root_id else {
            return Ok(());
        };
        let Some(before_server_sequence_id) = self
            .cache()
            .oldest_server_sequence_id(&open.conversation_id, Some(&root))?
        else {
            return Ok(());
        };
        self.call(
            Request::OlderReplies {
                root_id: root,
                before_server_sequence_id,
            },
            false,
        );
        Ok(())
    }

    fn older_replies_came(
        &mut self,
        root_id: String,
        page: FetchedPage,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        self.cache_mut().in_transaction(|cache| {
            for row in &page.messages {
                cache.keep_message(row)?;
            }
            cache.set_has_older_replies(&root_id, page.has_older)
        })?;
        self.show_replies_page_of(&root_id, page.messages, page.has_older, emit);
        Ok(())
    }

    /// The UI hears of it from the stream, like of every reaction.
    fn react(&mut self, message_id: String, emoji: String) {
        if !self.link.in_step() {
            tracing::debug!("offline: the reaction is not told of");
            return;
        }
        // The member's reaction is put on a message that is shown, or taken off.
        let Some(active) = self
            .screen
            .reaction_on(&message_id, &emoji)
            .map(|mine| !mine)
        else {
            return;
        };
        self.call(
            Request::SetReaction {
                message_id,
                emoji,
                active,
            },
            false,
        );
    }

    /// The preference of a chat stands as the member knows the chat: it is turned over.
    fn toggle_preference(
        &mut self,
        conversation_id: String,
        preference: Preference,
    ) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        let Some(value) = self.screen.toggled(&conversation_id, preference) else {
            return Ok(());
        };
        self.call(
            Request::SetPreference {
                conversation_id,
                preference,
                value,
            },
            false,
        );
        Ok(())
    }

    /// Only the preference is taken from the answer: the stream may have said newer of the chat meanwhile.
    fn preference_set(
        &mut self,
        preference: Preference,
        value: bool,
        told: Conversation,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let mut conversation = self.cache().conversation(&told.id)?.unwrap_or(told);
        match preference {
            Preference::Favorite => conversation.favorite = value,
            Preference::Muted => conversation.muted = value,
        }
        self.cache_mut().keep_conversation(&conversation)?;
        // The server tells of it in the stream as well; telling now is only sooner.
        self.screen.conversation_updated(conversation, emit);
        Ok(())
    }

    fn open_direct(&mut self, partner_id: String) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        self.view.wants_direct(partner_id.clone());
        self.call(Request::OpenDirect { partner_id }, false);
        Ok(())
    }

    fn direct_opened(&mut self, told: Conversation, emit: Tell<'_>) -> Result<(), Error> {
        let id = told.id.clone();
        // The stream may have said of the chat meanwhile, and newer than the answer: what it said stays.
        let conversation = match self.cache().conversation(&id)? {
            Some(known) => known,
            None => {
                // The server tells of the chat only when it made it.
                self.cache_mut().keep_conversation(&told)?;
                told
            }
        };
        let wants = self.view.direct_came(conversation.partner_id.as_deref());
        self.screen.conversation_updated(conversation, emit);
        // The member may have gone elsewhere meanwhile: then they stay where they went.
        if wants {
            self.open_conversation(&id, emit)?;
        }
        Ok(())
    }

    fn typing(&mut self, thread_root_id: Option<String>, typing: bool) {
        let Some(place) = self.view.place(thread_root_id) else {
            return;
        };
        if typing {
            match self.view.keystroke(place, Instant::now()) {
                TypingToTell::Nothing => {}
                TypingToTell::Started { stopped, at } => {
                    if let Some(from) = stopped {
                        self.ask_typing(from, false);
                    }
                    self.ask_typing(at, true);
                }
            }
        } else if let Some(from) = self.view.typing_stopped(&place) {
            self.ask_typing(from, false);
        }
        self.typing_next();
    }

    /// Notes what the others are to be told; of one place the latest is told.
    fn ask_typing(&mut self, place: ChatOrThread, typing: bool) {
        match self
            .with_server
            .typing_waiting
            .iter_mut()
            .find(|(at, _)| *at == place)
        {
            Some(waiting) => waiting.1 = typing,
            None => self.with_server.typing_waiting.push((place, typing)),
        }
    }

    /// Starts the next tell when none is with the server; where the server does not listen, nothing is told.
    fn typing_next(&mut self) {
        if self.with_server.typing.is_some() {
            return;
        }
        if !self.link.in_step() {
            // The others could not be told: the next beat tells them, or the stream coming back.
            for (place, typing) in self.with_server.typing_waiting.drain(..) {
                if typing {
                    self.view.typing_not_told_at(&place);
                }
            }
            return;
        }
        let Some((place, typing)) = self.with_server.typing_waiting.first().cloned() else {
            return;
        };
        self.with_server.typing_waiting.remove(0);
        self.with_server.typing = Some((place.clone(), typing));
        self.call(Request::SetTyping { place, typing }, false);
    }

    /// A tell that is not to wait its beat: the place the member left is told they stopped.
    fn tell_typing_now(&mut self, place: ChatOrThread, typing: bool) {
        self.ask_typing(place, typing);
        self.typing_next();
    }

    /// The beat of typing: what waited goes, then what the view says is due.
    fn tell_typing_due(&mut self, now: Instant) {
        self.typing_next();
        if self.with_server.typing.is_some() {
            return;
        }
        let Some(typing) = self.view.typing_due(now) else {
            return;
        };
        let (place, typing) = match typing {
            TypingDue::Still(place) => (place, true),
            TypingDue::Stopped(place) => (place, false),
        };
        self.ask_typing(place, typing);
        self.typing_next();
    }

    /// The server answered the last tell: the next one goes.
    fn typing_answered(&mut self) {
        self.with_server.typing = None;
        self.typing_next();
    }

    fn mark_read(&mut self, place: &ChatOrThread) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        let Ok(Some(up_to_server_sequence_id)) = self
            .cache()
            .newest_server_sequence_id(&place.conversation_id, place.thread_root_id.as_deref())
        else {
            return Ok(());
        };
        self.call(
            Request::MarkRead {
                place: place.clone(),
                up_to_server_sequence_id,
            },
            false,
        );
        Ok(())
    }

    /// The open chat as the cache holds it.
    fn show_chat(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let Some(conversation_id) = self
            .view
            .open
            .as_ref()
            .map(|open| open.conversation_id.clone())
        else {
            return Ok(());
        };
        let (messages, has_older) = self.cache().chat(&conversation_id)?;
        self.screen
            .chat_opened(&conversation_id, messages, has_older, emit);
        Ok(())
    }

    /// The thread beside the open chat as the cache holds it.
    fn show_cached_thread(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let Some(root) = self
            .view
            .open
            .as_ref()
            .and_then(|open| open.thread_root_id.clone())
        else {
            return Ok(());
        };
        let Some(root_row) = self.cache().message(&root)? else {
            return Ok(());
        };
        if let Some((replies, has_older)) = self.cache().replies(&root)? {
            self.screen
                .thread_opened(root_row, replies, has_older, emit);
        }
        Ok(())
    }

    /// The open chat, when it is this one: shown as it stands, then whoever types there —
    /// the showing of a chat wipes what was told of the typing before.
    fn show_chat_of(&mut self, conversation_id: &str, emit: Tell<'_>) -> Result<(), Error> {
        if !self.shows_chat(conversation_id) {
            return Ok(());
        }
        self.show_chat(emit)?;
        self.show_typing(emit);
        Ok(())
    }

    /// The open thread, when it is this one: shown as it stands, then whoever types there.
    fn show_thread_of(&mut self, root: &str, emit: Tell<'_>) -> Result<(), Error> {
        if !self.shows_thread(root) {
            return Ok(());
        }
        self.show_cached_thread(emit)?;
        self.show_typing(emit);
        Ok(())
    }

    /// A page older than what is shown, put on top of it — where it is the open chat.
    fn show_page_of(
        &mut self,
        conversation_id: &str,
        older: Vec<Message>,
        has_older: bool,
        emit: Tell<'_>,
    ) {
        if self.shows_chat(conversation_id) {
            self.screen.chat_prepended(older, has_older, emit);
        }
    }

    /// The same for the replies of the open thread.
    fn show_replies_page_of(
        &mut self,
        root: &str,
        older: Vec<Message>,
        has_older: bool,
        emit: Tell<'_>,
    ) {
        if self.shows_thread(root) {
            self.screen.thread_prepended(older, has_older, emit);
        }
    }

    fn shows_chat(&self, conversation_id: &str) -> bool {
        self.view
            .open
            .as_ref()
            .is_some_and(|open| open.conversation_id == conversation_id)
    }

    fn shows_thread(&self, root: &str) -> bool {
        self.view
            .open
            .as_ref()
            .and_then(|open| open.thread_root_id.as_deref())
            == Some(root)
    }

    fn load_chat(&mut self, conversation_id: &str) -> Result<(), Error> {
        // Asked for already: the answer shows it.
        if self
            .asked
            .contains(&Asked::Chat(conversation_id.to_owned()))
        {
            return Ok(());
        }
        self.call(
            Request::Chat {
                conversation_id: conversation_id.to_owned(),
            },
            false,
        );
        Ok(())
    }

    fn chat_came(
        &mut self,
        conversation_id: String,
        page: FetchedPage,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        self.cache_mut().in_transaction(|cache| {
            // What came later than the page stays: a message of the member's own, taken meanwhile.
            cache.clear_chat(&conversation_id, newest_in(&page.messages))?;
            for row in &page.messages {
                cache.keep_message(row)?;
            }
            cache.mark_chat_loaded(&conversation_id, page.has_older)
        })?;
        self.show_chat_of(&conversation_id, emit)?;
        self.settle_the_open_thread(emit)
    }

    /// The chat was replaced in the cache. The root of the open thread may have gone with what was replaced:
    /// the thread is let go of, as when the UI closes it. A thread whose replies are not there is asked for now:
    /// its root came with the chat.
    fn settle_the_open_thread(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let Some(root) = self
            .view
            .open
            .as_ref()
            .and_then(|open| open.thread_root_id.clone())
        else {
            return Ok(());
        };
        if self.cache().message(&root)?.is_none() {
            if let Some(place) = self.view.thread_closed() {
                self.tell_typing_now(place, false);
            }
            self.screen.thread_closed(emit);
        } else if !self.cache().replies_loaded(&root)? {
            self.load_replies(&root)?;
        }
        Ok(())
    }

    fn load_replies(&mut self, root: &str) -> Result<(), Error> {
        if self.asked.contains(&Asked::Replies(root.to_owned())) {
            return Ok(());
        }
        self.call(
            Request::Replies {
                root_id: root.to_owned(),
            },
            false,
        );
        Ok(())
    }

    fn replies_came(
        &mut self,
        root: String,
        page: FetchedPage,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        self.cache_mut().in_transaction(|cache| {
            // The root is told of as the caller sees it; only if the cache holds it.
            if let Some(told) = &page.root
                && cache.message(&root)?.is_some()
            {
                cache.keep_message(told)?;
            }
            cache.clear_replies(&root, newest_in(&page.messages))?;
            for row in &page.messages {
                cache.keep_message(row)?;
            }
            cache.set_replies_loaded(&root)?;
            cache.set_has_older_replies(&root, page.has_older)
        })?;
        self.show_thread_of(&root, emit)
    }

    /// What was touched is shown as it stands: only the rows that came out
    /// different are told of.
    fn show_touched(&mut self, touched: &Touched, emit: Tell<'_>) {
        let Some(open) = self.view.open.as_ref() else {
            return;
        };
        let in_chat = of_open_place(&touched.chat, |row| {
            row.conversation_id == open.conversation_id && row.thread_root_id.is_none()
        });
        if !in_chat.is_empty() || !touched.chat_gone.is_empty() {
            self.screen
                .chat_touched(in_chat, touched.chat_gone.clone(), emit);
        }
        let Some(root) = open.thread_root_id.as_deref() else {
            return;
        };
        let in_thread = of_open_place(&touched.thread, |row| {
            row.conversation_id == open.conversation_id
                && (row.thread_root_id.as_deref() == Some(root) || row.id == root)
        });
        if !in_thread.is_empty() || !touched.thread_gone.is_empty() {
            self.screen
                .thread_touched(in_thread, touched.thread_gone.clone(), emit);
        }
    }

    /// Who types in the open chat and in the open thread, each as one line.
    fn show_typing(&self, emit: Tell<'_>) {
        let Some(open) = self.view.open.as_ref() else {
            return;
        };
        let now = Instant::now();
        let mut places = vec![open.chat()];
        places.extend(open.thread());
        for place in places {
            let verb = if place.thread_root_id.is_some() {
                "replying"
            } else {
                "typing"
            };
            let line = self.typing_line(&self.view.typing_in(&place, now), verb);
            emit(Change::Typing {
                thread_root_id: place.thread_root_id,
                line,
            });
        }
    }

    /// The names of who types, as the member knows them; who is not known is not named.
    fn typing_line(&self, who: &[String], verb: &str) -> String {
        let names: Vec<&str> = who
            .iter()
            .filter_map(|id| self.screen.member(id))
            .map(|member| member.name.as_str())
            .collect();
        typing_line(&names, verb)
    }

    fn apply(
        &mut self,
        batch: Vec<v1::EventEnvelope>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let me = self.user().unwrap_or_default();
        let mut told = Vec::new();
        let mut touched = Touched::default();
        let mut over = false;
        if let Some(signed) = self.account.signed_mut() {
            signed.cache.in_transaction(|cache| {
                let mut position = cache.account()?.server_sequence_id;
                for envelope in &batch {
                    // A snapshot is where a stream from zero starts, wherever
                    // the member's events stand.
                    if matches!(envelope.event, Some(Event::Ready(_))) {
                        position = envelope.server_sequence_id.saturating_sub(1);
                    }
                    // The numbers of what the member is not told lie between: what
                    // comes is applied once its number is past the last one. One that
                    // is not means the client does not have what came before it.
                    let flow = if envelope.server_sequence_id > position {
                        apply(&self.view, &me, cache, envelope, &mut told, &mut touched)?
                    } else {
                        Flow::StartOver
                    };
                    if flow == Flow::StartOver {
                        // What is kept is no longer known to be whole: the server is asked again, from a snapshot;
                        // what is still on its way is the member's and stays.
                        cache.drop_accepted()?;
                        cache.unload_chats()?;
                        cache.set_server_sequence_id(0)?;
                        over = true;
                        return Ok(());
                    }
                    position = envelope.server_sequence_id;
                }
                cache.set_server_sequence_id(position)
            })?;
        }
        let open = self
            .view
            .open
            .as_ref()
            .map(|open| open.conversation_id.as_str());
        let took_the_open = told
            .iter()
            .any(|told| matches!(told, Told::ConversationRemoved(id) if Some(id.as_str()) == open));
        for told in told {
            match told {
                Told::MemberList(members) => self.screen.members_listed(&members, emit),
                Told::MemberUpdated(member) => self.screen.member_updated(member, emit),
                Told::PresenceChanged {
                    member_id,
                    presence,
                } => self.screen.presence_changed(&member_id, presence, emit),
                Told::ConversationList(list) => self.screen.conversations_listed(list, emit),
                Told::ConversationUpdated(conversation) => {
                    self.screen.conversation_updated(conversation, emit)
                }
                Told::ConversationRemoved(id) => self.screen.conversation_removed(&id, emit),
            }
        }
        if over {
            tracing::info!("too much came without being seen: the cache is asked for anew");
            return self.connect(events, emit);
        }
        if let Some(ready) = batch.iter().find_map(|envelope| match &envelope.event {
            Some(Event::Ready(ready)) => Some(ready),
            _ => None,
        }) {
            self.workspaces = ready.workspaces.iter().map(wire::workspace).collect();
            self.tell_workspaces(emit);
        }
        self.show_touched(&touched, emit);
        let now = Instant::now();
        let seen_at = Timestamp::now();
        let typing = !touched.typing.is_empty();
        for (place, who, until_ms) in touched.typing {
            // The server says until when on the clock; the core keeps how long that is from now, on its own clock.
            let left =
                Duration::try_from(moment(until_ms).duration_since(seen_at)).unwrap_or_default();
            // An end too far off to be counted is one that never comes.
            let Some(until) = now.checked_add(left) else {
                continue;
            };
            if self.screen.member(&who).is_some() {
                self.view.typing_came(place, who, until);
            }
        }
        if typing {
            self.show_typing(emit);
        }
        for place in &touched.new_messages {
            self.view.message_arrived(place, now);
        }
        // The member came in with nothing open: the first channel is.
        if self.view.open.is_none()
            && let Some(first) = self.screen.first_channel()
        {
            let first = first.to_owned();
            self.view.open = Some(Shown {
                conversation_id: first.clone(),
                thread_root_id: None,
            });
            self.cache_mut().set_open_conversation(Some(&first))?;
        }
        // The chat that was open went with what came.
        if took_the_open {
            self.restore_open_chat(emit)?;
        }
        if touched.in_step {
            self.link.brought_in_step();
            self.catch_up(emit)?;
        }
        Ok(())
    }

    /// A chat the cache no longer lists is not open any more, whatever was open in it: the first channel takes its place.
    fn restore_open_chat(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let Some(id) = self
            .view
            .open
            .as_ref()
            .map(|open| open.conversation_id.clone())
        else {
            return Ok(());
        };
        if self.screen.knows(&id) {
            return Ok(());
        }
        tracing::debug!(chat = %id, "the open chat is gone");
        self.view.open = None;
        let first = self.screen.first_channel().map(ToOwned::to_owned);
        match first.as_deref() {
            Some(first) => self.open_conversation(first, emit),
            None => {
                // Nothing takes its place: the next start opens nothing either.
                self.cache_mut().set_open_conversation(None)?;
                self.screen.chat_closed(emit);
                Ok(())
            }
        }
    }

    /// While a chat is loaded anew, what the stream brings waits: the page takes the place of what is shown,
    /// and what came after it on the server is to be applied after it here.
    fn stream_may_come(&self) -> bool {
        !self
            .asked
            .iter()
            .any(|asked| matches!(asked, Asked::Chat(_) | Asked::Replies(_)))
    }

    /// The stream brought the client in step: what could not be asked for until now is.
    fn catch_up(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        self.restore_open_chat(emit)?;
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        if !self.cache().chat_loaded(&open.conversation_id)? {
            // The replies of the open thread are asked for once the chat is loaded
            // ([`Engine::chat_came`]).
            self.load_chat(&open.conversation_id)?;
        } else if let Some(root) = &open.thread_root_id
            && !self.cache().replies_loaded(root)?
        {
            self.load_replies(root)?;
        }
        self.send_pending()?;
        // What is read is told of, now that the server listens again.
        self.view.mark_all(Instant::now());
        // And so is the member's typing, if the others were not told of it.
        self.tell_typing_due(Instant::now());
        Ok(())
    }
}

fn of_open_place(rows: &[Message], is_shown: impl Fn(&Message) -> bool) -> Vec<Message> {
    let mut rows: Vec<Message> = rows.iter().filter(|row| is_shown(row)).cloned().collect();
    rows.sort_by_key(|row| row.server_sequence_id);
    rows
}

/// A cache that cannot be opened is made anew — a cache is only what the server can send again;
/// what was still on its way in it is lost.
fn open_cache<C: Cache>(data_dir: &std::path::Path, session: &Session) -> Result<C, Error> {
    let path = session.cache_file(data_dir);
    let open = || C::open(&path, &session.user_id, &session.workspace_id);
    match open() {
        Err(error) => {
            tracing::error!(%error, path = %path.display(), "the cache could not be opened; it is made anew");
            session.remove_cache(data_dir)?;
            open()
        }
        opened => opened,
    }
}

/// Starts the core on a thread of its own. What the core says of the world comes through the
/// channel given back with it; the core ends when the UI lets go of both.
pub fn start(options: Options) -> Result<(Box<dyn Core>, UnboundedReceiver<Change>), Error> {
    std::fs::create_dir_all(&options.data_dir)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(Error::Spawn)?;
    let (commands, asked) = mpsc::unbounded_channel::<Command>();
    let (changes, told) = mpsc::unbounded_channel::<Change>();
    std::thread::Builder::new()
        .name("spider-core".into())
        .spawn(move || {
            let tell = |change: Change| {
                let _ = changes.send(change);
            };
            if let Err(error) = runtime.block_on(run(options, asked, &tell)) {
                tracing::error!(%error, "the core stops");
                tell(Change::CoreFailed(error.to_string()));
            }
        })
        .map_err(Error::Spawn)?;
    Ok((Box::new(ToCore { commands }), told))
}

/// The server_sequence_id of the newest in a page; nothing, when the page is empty.
fn newest_in(messages: &[Message]) -> u64 {
    messages
        .last()
        .and_then(|row| row.server_sequence_id)
        .unwrap_or(0)
}

pub async fn run(
    options: Options,
    mut commands: UnboundedReceiver<Command>,
    emit: &(dyn Fn(Change) + Sync),
) -> Result<(), Error> {
    let mut engine = Engine::new(options)?;
    // What the stream hands over; nothing until a stream is open.
    let (_, mut events) = mpsc::unbounded_channel::<FromStream>();
    let mut wakeup = std::pin::pin!(tokio::time::sleep_until(Instant::now()));
    engine.start(&mut events, emit)?;
    // Nothing here waits for the server: a call is started apart, and its answer comes back as a message of its own.
    loop {
        if let Some(due) = engine.next_wakeup() {
            wakeup.as_mut().reset(due);
        }
        // The UI of a member that is leaving is out already: nothing of the workspace is told of until they are out
        // for good.
        let silent = |_: Change| {};
        let tell: Tell<'_> = if engine.account.is_leaving() {
            &silent
        } else {
            emit
        };
        tokio::select! {
            _ = &mut wakeup, if engine.next_wakeup().is_some() => {
                engine.on_wakeup(&mut events, tell)?;
            }
            message = events.recv(), if engine.link.open() && engine.stream_may_come() => {
                engine.on_stream(message, &mut events, tell)?;
            }
            // An empty set would answer `None` at once, and the loop would spin.
            answer = engine.requests.join_next(), if !engine.requests.is_empty() => {
                engine.on_answer(answer, &mut events, tell)?;
            }
            command = commands.recv() => match command {
                None => break,
                Some(command) => engine.on_command(command, tell)?,
            },
        }
    }
    engine.link.stream_stopped();
    Ok(())
}
