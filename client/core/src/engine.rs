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
use crate::core::{Core, Tell, ToCore};
use crate::error::Error;
use crate::events::{Flow, Touched, apply};
use crate::link::{Backoff, ServerLink};
use crate::model::{Conversation, Member, Message, Preference, SignInError, Workspace, moment};
use crate::remote::{Access, Api, FetchedPage, Remote, Tokens};
use crate::session::{self, Session};
use crate::view::{ChatOrThread, Shown, TypingDue, TypingToTell, View};
use crate::wire;
use crate::{Change, Chat, Command, Failure, Page, Password, Reason, Thread};

const REFRESH_AHEAD: SignedDuration = SignedDuration::from_secs(60);
/// The least time between two renewals too: a token that lives no longer than [`REFRESH_AHEAD`] would otherwise be renewed in a loop.
const REFRESH_RETRY: Duration = Duration::from_secs(15);

#[derive(Clone, Debug)]
pub struct Options {
    /// The server, as an `http://` address.
    pub server: String,
    pub data_dir: PathBuf,
}

struct SignedIn<C: Cache> {
    session: Session,
    cache: C,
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
        before_seq: u64,
    },
    /// The last page of the replies: it takes the place of what is shown.
    Replies {
        root_id: String,
    },
    OlderReplies {
        root_id: String,
        before_seq: u64,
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
        up_to_seq: u64,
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
    /// The session the call was made in: it is heard only if it is still the one there is.
    session: u64,
    /// Made once more after the session was renewed: a second refusal is final.
    again: bool,
    request: Request,
    result: Result<Outcome, Failure>,
}

impl Request {
    /// Made with the session's access token.
    fn signed(&self) -> bool {
        !matches!(
            self,
            Request::Workspaces | Request::SignIn { .. } | Request::Refresh { .. }
        )
    }

    async fn ask<R: Remote>(&self, remote: &R, token: &str) -> Result<Outcome, Failure> {
        let page = crate::PAGE as u32;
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
                before_seq,
            } => Outcome::Page(
                remote
                    .chat(token, conversation_id, *before_seq, page)
                    .await?,
            ),
            Request::Replies { root_id } => {
                Outcome::Page(remote.replies(token, root_id, 0, page).await?)
            }
            Request::OlderReplies {
                root_id,
                before_seq,
            } => Outcome::Page(remote.replies(token, root_id, *before_seq, page).await?),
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
            Request::MarkRead { place, up_to_seq } => {
                remote
                    .mark_read(
                        token,
                        &place.conversation_id,
                        place.thread_root_id.as_deref(),
                        *up_to_seq,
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
    signed_in: Option<SignedIn<C>>,
    workspaces: Vec<Workspace>,
    view: View,
    link: ServerLink,
    /// When to send what waits again.
    retry_at: Option<Instant>,
    retry_after: Backoff,
    token_refresh_at: Option<Instant>,
    /// The calls on their way; each comes back in [`Engine::on_answer`].
    requests: JoinSet<Answer>,
    /// Grows whenever the member signs in or out: what was asked in another session than the one there is is not heard.
    generation: u64,
    /// How many times the UI moved elsewhere: a direct chat asked for is not opened over a later move.
    moves: u64,
    /// Commands that came while the session was being opened or closed: done once it is there, in the order they came.
    waiting_for_the_session: Vec<Command>,
    on_its_way: OnItsWay,
}

/// What is with the server and what waits on it. All of it belongs to the session, and is let go of when the session changes.
#[derive(Default)]
struct OnItsWay {
    /// A message is with the server: the next one waits for it, in the order they came.
    message: bool,
    older_chat: bool,
    older_replies: bool,
    /// The chat loaded anew: what the stream brings waits meanwhile ([`Engine::stream_may_come`]).
    chat_loading: Option<String>,
    /// The UI moved to a chat or a thread that is still on its way: who types there is told of as it is
    /// shown, for the showing wipes what was told of before ([`Engine::log_came`], [`Engine::replies_came`]).
    typing_after_showing: bool,
    replies_loading: Option<String>,
    /// The sign-in is with the server: commands that come meanwhile wait for it.
    signing_in: bool,
    /// The sign-out is with the server: what is asked of meanwhile waits until the member is out.
    signing_out: bool,
    /// The move the UI was on when a direct chat was asked for.
    direct: Option<u64>,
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

impl OnItsWay {
    /// The load of this chat ended; of another one, still on its way, the stream keeps waiting.
    fn chat_load_ended(&mut self, conversation_id: &str) {
        if self.chat_loading.as_deref() == Some(conversation_id) {
            self.chat_loading = None;
        }
    }

    /// The load of this thread's replies ended; of another thread's, still on its way, the stream keeps waiting.
    fn replies_load_ended(&mut self, root_id: &str) {
        if self.replies_loading.as_deref() == Some(root_id) {
            self.replies_loading = None;
        }
    }
}

/// The engine as this application has it: the server over gRPC, the cache in SQLite.
impl Engine<Api, Store> {
    fn new(options: Options) -> Result<Self, Error> {
        let remote = Api::new(&options.server)
            .map_err(|error| Error::Server(options.server.clone(), Box::new(error)))?;
        // A session kept for another server opens nothing on this one.
        let saved =
            session::load(&options.data_dir)?.filter(|saved| saved.server == options.server);
        let signed_in = match saved {
            Some(session) => Some(SignedIn {
                cache: open_cache(&options.data_dir, &session)?,
                session,
            }),
            None => None,
        };
        Ok(Self {
            remote: Arc::new(remote),
            signed_in,
            workspaces: Vec::new(),
            view: View::default(),
            link: ServerLink::default(),
            retry_at: None,
            retry_after: Backoff::default(),
            token_refresh_at: None,
            requests: JoinSet::new(),
            generation: 0,
            moves: 0,
            waiting_for_the_session: Vec::new(),
            on_its_way: OnItsWay::default(),
            options,
        })
    }
}

pub(super) enum FromStream {
    Opened,
    Event(Box<v1::EventEnvelope>),
    /// The stream ended: with what went wrong, when anything did.
    Ended(Option<Failure>),
}

pub(super) async fn pump<R: Remote>(
    remote: Arc<R>,
    token: String,
    after_seq: u64,
    to_core: UnboundedSender<FromStream>,
) {
    let events = match remote.event_stream(&token, after_seq).await {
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
        match self.signed_in.is_some() {
            true => self.on_signed_in(None, events, emit),
            false => {
                emit(Change::SignedOut);
                self.look_for_server(emit);
                Ok(())
            }
        }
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
        let after_seq = self.cache().account()?.stream_seq;
        let (sent, received) = mpsc::unbounded_channel();
        // What the stream before would have brought is not waited for.
        let task = tokio::spawn(pump(self.remote.clone(), token, after_seq, sent)).abort_handle();
        self.link.opening_stream(task, emit);
        *events = received;
        tracing::debug!(from = after_seq, "the stream is opened");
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
            match self.signed_in.is_some() {
                true => self.connect(events, emit)?,
                false => self.look_for_server(emit),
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
        &self
            .signed_in
            .as_ref()
            .expect("a session opens a cache")
            .cache
    }

    fn cache_mut(&mut self) -> &mut C {
        &mut self
            .signed_in
            .as_mut()
            .expect("a session opens a cache")
            .cache
    }

    fn user(&self) -> Option<String> {
        self.signed_in
            .as_ref()
            .map(|signed| signed.session.user_id.clone())
    }

    fn token(&self) -> Option<String> {
        self.signed_in
            .as_ref()
            .map(|signed| signed.session.access_token.clone())
    }

    fn sign_in(&mut self, workspace_id: String, email: String, password: Password) {
        self.on_its_way.signing_in = true;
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
        self.session_changed();
        self.signed_in = Some(SignedIn { session, cache });
        self.on_signed_in(Some((access.me, access.workspace.name)), events, emit)?;
        // What came too early is done now, as the member is in.
        for command in std::mem::take(&mut self.waiting_for_the_session) {
            self.on_command(command, emit)?;
        }
        Ok(())
    }

    /// The session is open: the UI is put into the workspace as the cache holds it, and the stream opens.
    pub(super) fn on_signed_in(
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
        emit(Change::SignedIn { me, workspace });
        emit(Change::MemberList(members));
        emit(Change::ConversationList(chats));
        if let Some(conversation_id) = open {
            self.view.open = Some(Shown {
                conversation_id,
                thread_root_id: None,
            });
            self.show_chat(emit)?;
        }
        self.plan_token_refresh();
        self.connect(events, emit)
    }

    fn sign_out(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if self.on_its_way.signing_out {
            return Ok(());
        }
        // The server is told first while it listens: the member is signed out as soon as it heard, or could not.
        if self.link.in_step() && self.token().is_some() {
            self.on_its_way.signing_out = true;
            self.call(Request::SignOut, false);
            return Ok(());
        }
        self.signed_out(emit)
    }

    fn signed_out(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        // What came while the member was leaving is done once they left.
        let waiting = std::mem::take(&mut self.waiting_for_the_session);
        self.on_signed_out();
        self.view = View::default();
        emit(Change::SignedOut);
        self.look_for_server(emit);
        for command in waiting {
            self.on_command(command, emit)?;
        }
        Ok(())
    }

    fn on_signed_out(&mut self) {
        self.link.stream_stopped();
        self.retry_at = None;
        self.token_refresh_at = None;
        self.session_changed();
        self.waiting_for_the_session.clear();
        let Some(signed) = self.signed_in.take() else {
            return;
        };
        // The cache is closed before its file is taken away: Windows holds
        // on to a file that is open.
        let SignedIn { session, cache } = signed;
        drop(cache);
        // What the folder keeps by mistake is mended by the next sign-in.
        if let Err(error) = session::clear(&self.options.data_dir)
            .and_then(|()| session.remove_cache(&self.options.data_dir))
        {
            tracing::error!(%error, "the data folder still knows the session");
        }
    }

    /// Nothing asked under the session there was is heard, and nothing waits on the server any more.
    fn session_changed(&mut self) {
        self.generation += 1;
        self.on_its_way = OnItsWay::default();
    }

    pub(super) fn session_expired(&mut self, emit: Tell<'_>) {
        tracing::info!("the session is over: the server would not keep it alive");
        self.on_signed_out();
        self.view = View::default();
        emit(Change::SignedOut);
        emit(Change::SignInFailed(SignInError::SessionExpired));
        emit(Change::Workspaces(self.workspaces.clone()));
    }

    /// One renewal at a time: what needs it is noted on the one on its way, or starts one.
    fn renew(&mut self, note: impl FnOnce(&mut Renewal)) {
        if self.on_its_way.renewal.is_none() {
            self.on_its_way.renewal = Some(Renewal::default());
            let refresh_token = self
                .signed_in
                .as_ref()
                .map(|signed| signed.session.refresh_token.clone())
                .unwrap_or_default();
            self.call(Request::Refresh { refresh_token }, false);
        }
        if let Some(renewal) = self.on_its_way.renewal.as_mut() {
            note(renewal);
        }
    }

    fn session_renewed(
        &mut self,
        result: Result<Tokens, &Failure>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let Some(renewal) = self.on_its_way.renewal.take() else {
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
        let Some(signed) = self.signed_in.as_mut() else {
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
        // The token is being renewed: the call goes with the new one.
        if request.signed() && self.on_its_way.renewal.is_some() {
            self.renew(|renewal| renewal.waiting.push((request, again)));
            return;
        }
        let remote = self.remote.clone();
        let token = self.token().unwrap_or_default();
        let session = self.generation;
        self.requests.spawn(async move {
            let result = request.ask(&*remote, &token).await;
            Answer {
                session,
                again,
                request,
                result,
            }
        });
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
        // Asked in a session there is no more: the member signed in or out meanwhile.
        if answer.session != self.generation {
            return Ok(());
        }
        // The server refused the token: the session is renewed and the call made once more.
        let refused = matches!(
            &answer.result,
            Err(failure)
                if !answer.again
                    && answer.request.signed()
                    && failure.reason() == Some(Reason::Unauthenticated)
        );
        if refused {
            self.renew(|renewal| renewal.waiting.push((answer.request, false)));
            return Ok(());
        }
        let Answer {
            request, result, ..
        } = answer;
        match result {
            Ok(outcome) => self.answered(request, outcome, events, emit),
            Err(failure) => self.refused(request, &failure, events, emit),
        }
    }

    /// What a call brought is put where it belongs.
    fn answered(
        &mut self,
        request: Request,
        outcome: Outcome,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        match (request, outcome) {
            (Request::Workspaces, Outcome::Workspaces(workspaces)) => {
                self.workspaces = workspaces;
                emit(Change::Workspaces(self.workspaces.clone()));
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
                self.on_its_way.message = false;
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
                self.on_its_way.signing_in = false;
                self.waiting_for_the_session.clear();
                emit(Change::SignInFailed(self.sign_in_error(
                    failure,
                    &workspace_id,
                    &email,
                )));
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
                self.on_its_way.chat_load_ended(&conversation_id);
                // Asked for again when the stream is back.
                tracing::debug!(%failure, chat = %conversation_id, "the log was not brought");
            }
            Request::OlderChat { .. } => {
                self.on_its_way.older_chat = false;
                tracing::debug!(%failure, "no older messages were brought");
            }
            Request::Replies { root_id } => {
                self.on_its_way.replies_load_ended(&root_id);
                tracing::debug!(%failure, "the replies were not brought");
            }
            Request::OlderReplies { .. } => {
                self.on_its_way.older_replies = false;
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
                self.on_its_way.direct = None;
                tracing::debug!(%failure, "the direct chat was not opened");
            }
            Request::MarkRead { .. } => {
                tracing::debug!(%failure, "the server is not told what was read");
            }
        }
        Ok(())
    }

    fn plan_token_refresh(&mut self) {
        self.token_refresh_at = self.signed_in.as_ref().and_then(|signed| {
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
        let changing = self.on_its_way.signing_in || self.on_its_way.signing_out;
        if changing && !matches!(command, Command::SignOut) {
            self.waiting_for_the_session.push(command);
            return Ok(());
        }
        // Nothing of the workspace is asked of a client that is signed out.
        if self.signed_in.is_none() && !matches!(command, Command::SignIn { .. }) {
            return Ok(());
        }
        match command {
            Command::SignIn {
                workspace_id,
                email,
                password,
            } => self.sign_in(workspace_id, email, password),
            Command::SignOut => self.sign_out(emit)?,
            Command::OpenConversation { id } => {
                self.moves += 1;
                self.open_conversation(&id, emit)?;
            }
            Command::ShowThread { root_id } => {
                self.moves += 1;
                self.show_thread(&root_id, emit)?;
            }
            Command::HideThread => {
                self.moves += 1;
                self.hide_thread(emit)?;
            }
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
            Command::SetReaction {
                message_id,
                emoji,
                active,
            } => self.react(message_id, emoji, active),
            Command::SetPreference {
                conversation_id,
                preference,
                value,
            } => {
                self.set_preference(conversation_id, preference, value)?;
            }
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

    pub(super) fn open_conversation(&mut self, id: &str, emit: Tell<'_>) -> Result<(), Error> {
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
        self.cache_mut().set_open_conversation(Some(id))?;
        // Offline, or not yet in step, the chat is what the cache holds; the
        // server is asked for it once the stream is back. Asked for, it is
        // shown as it comes.
        let loaded = self.cache().chat_loaded(id)?;
        if self.link.in_step() && !loaded {
            self.on_its_way.typing_after_showing = true;
            self.load_chat(id)?;
            return Ok(());
        }
        self.show_chat(emit)?;
        self.show_typing(emit);
        Ok(())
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
            self.on_its_way.typing_after_showing = true;
            self.load_replies(root)?;
            return Ok(());
        }
        self.show_cached_thread(emit)?;
        self.show_typing(emit);
        Ok(())
    }

    fn hide_thread(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if let Some(place) = self.view.thread_closed() {
            self.tell_typing_now(place, false);
        }
        self.show_typing(emit);
        Ok(())
    }

    pub(super) fn send(
        &mut self,
        conversation_id: String,
        thread_root_id: Option<String>,
        text: String,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let text = text.trim().to_owned();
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
            text,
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
    pub(super) fn send_pending(&mut self) -> Result<(), Error> {
        if !self.link.in_step() || self.on_its_way.message {
            return Ok(());
        }
        let Some(next) = self.cache().next_pending()? else {
            return Ok(());
        };
        self.on_its_way.message = true;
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
        self.on_its_way.message = false;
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
        if !self.link.in_step() || self.on_its_way.older_chat {
            return Ok(());
        }
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let Some(before_seq) = self.cache().oldest_seq(&open.conversation_id, None)? else {
            return Ok(());
        };
        self.on_its_way.older_chat = true;
        self.call(
            Request::OlderChat {
                conversation_id: open.conversation_id,
                before_seq,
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
        self.on_its_way.older_chat = false;
        self.cache_mut().in_transaction(|cache| {
            for row in &page.messages {
                cache.keep_message(row)?;
            }
            cache.set_has_older(&conversation_id, page.has_older)
        })?;
        // Told of where the chat is still the open one; elsewhere the page
        // waits in the cache for when the chat is opened.
        if self
            .view
            .open
            .as_ref()
            .is_some_and(|open| open.conversation_id == conversation_id)
        {
            emit(Change::ChatPrepended(Box::new(Page {
                messages: page.messages,
                has_older: page.has_older,
            })));
        }
        Ok(())
    }

    /// One page is asked for at a time: asked for again, it would be the same page.
    fn load_older_replies(&mut self) -> Result<(), Error> {
        if !self.link.in_step() || self.on_its_way.older_replies {
            return Ok(());
        }
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let Some(root) = open.thread_root_id else {
            return Ok(());
        };
        let Some(before_seq) = self
            .cache()
            .oldest_seq(&open.conversation_id, Some(&root))?
        else {
            return Ok(());
        };
        self.on_its_way.older_replies = true;
        self.call(
            Request::OlderReplies {
                root_id: root,
                before_seq,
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
        self.on_its_way.older_replies = false;
        self.cache_mut().in_transaction(|cache| {
            for row in &page.messages {
                cache.keep_message(row)?;
            }
            cache.set_has_older_replies(&root_id, page.has_older)
        })?;
        let shown = self
            .view
            .open
            .as_ref()
            .and_then(|open| open.thread_root_id.as_deref())
            == Some(root_id.as_str());
        if shown {
            emit(Change::ThreadPrepended(Box::new(Page {
                messages: page.messages,
                has_older: page.has_older,
            })));
        }
        Ok(())
    }

    /// The UI hears of it from the stream, like of every reaction.
    fn react(&mut self, message_id: String, emoji: String, active: bool) {
        if !self.link.in_step() {
            tracing::debug!("offline: the reaction is not told of");
            return;
        }
        self.call(
            Request::SetReaction {
                message_id,
                emoji,
                active,
            },
            false,
        );
    }

    fn set_preference(
        &mut self,
        conversation_id: String,
        preference: Preference,
        value: bool,
    ) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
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
        emit(Change::ConversationUpdated(conversation));
        Ok(())
    }

    fn open_direct(&mut self, partner_id: String) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        self.on_its_way.direct = Some(self.moves);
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
        emit(Change::ConversationUpdated(conversation));
        // The member went elsewhere meanwhile: they stay where they went.
        if self.on_its_way.direct.take() == Some(self.moves) {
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
            .on_its_way
            .typing_waiting
            .iter_mut()
            .find(|(at, _)| *at == place)
        {
            Some(waiting) => waiting.1 = typing,
            None => self.on_its_way.typing_waiting.push((place, typing)),
        }
    }

    /// Starts the next tell when none is with the server; where the server does not listen, nothing is told.
    fn typing_next(&mut self) {
        if self.on_its_way.typing.is_some() {
            return;
        }
        if !self.link.in_step() {
            // The others could not be told: the next beat tells them, or the stream coming back.
            for (place, typing) in self.on_its_way.typing_waiting.drain(..) {
                if typing {
                    self.view.typing_not_told_at(&place);
                }
            }
            return;
        }
        let Some((place, typing)) = self.on_its_way.typing_waiting.first().cloned() else {
            return;
        };
        self.on_its_way.typing_waiting.remove(0);
        self.on_its_way.typing = Some((place.clone(), typing));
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
        if self.on_its_way.typing.is_some() {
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
        self.on_its_way.typing = None;
        self.typing_next();
    }

    fn mark_read(&mut self, place: &ChatOrThread) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        let Ok(Some(up_to_seq)) = self
            .cache()
            .newest_seq(&place.conversation_id, place.thread_root_id.as_deref())
        else {
            return Ok(());
        };
        self.call(
            Request::MarkRead {
                place: place.clone(),
                up_to_seq,
            },
            false,
        );
        Ok(())
    }

    pub(super) fn show_chat(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let (messages, has_older) = self.cache().chat(&open.conversation_id)?;
        emit(Change::ChatOpened(Box::new(Chat {
            conversation_id: open.conversation_id,
            messages,
            has_older,
        })));
        Ok(())
    }

    pub(super) fn show_cached_thread(&mut self, emit: Tell<'_>) -> Result<(), Error> {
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
        let thread = self
            .cache()
            .replies(&root)?
            .map(|(replies, has_older)| Thread {
                root: root_row,
                replies,
                has_older,
            });
        if let Some(thread) = thread {
            emit(Change::ThreadOpened(Box::new(thread)));
        }
        Ok(())
    }

    pub(super) fn load_chat(&mut self, conversation_id: &str) -> Result<(), Error> {
        // Already asked for: the answer shows it.
        if self.on_its_way.chat_loading.as_deref() == Some(conversation_id) {
            return Ok(());
        }
        self.on_its_way.chat_loading = Some(conversation_id.to_owned());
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
        self.on_its_way.chat_load_ended(&conversation_id);
        self.cache_mut().in_transaction(|cache| {
            // What came later than the page stays: a message of the member's own, taken meanwhile.
            cache.clear_chat(&conversation_id, newest_in(&page.messages))?;
            for row in &page.messages {
                cache.keep_message(row)?;
            }
            cache.mark_chat_loaded(&conversation_id, page.has_older)
        })?;
        // Shown where the chat is still the open one.
        if self
            .view
            .open
            .as_ref()
            .is_some_and(|open| open.conversation_id == conversation_id)
        {
            self.show_chat(emit)?;
            if std::mem::take(&mut self.on_its_way.typing_after_showing) {
                self.show_typing(emit);
            }
            // The root of the open thread went with what the page replaced: the thread is let go of, as when the UI closes it.
            if let Some(root) = self
                .view
                .open
                .as_ref()
                .and_then(|open| open.thread_root_id.clone())
                && self.cache().message(&root)?.is_none()
            {
                if let Some(place) = self.view.thread_closed() {
                    self.tell_typing_now(place, false);
                }
                emit(Change::ThreadClosed);
            }
            // A thread still open whose replies are not there is asked for now: its root came with the chat.
            if let Some(root) = self
                .view
                .open
                .as_ref()
                .and_then(|open| open.thread_root_id.clone())
                && !self.cache().replies_loaded(&root)?
            {
                self.load_replies(&root)?;
            }
        }
        Ok(())
    }

    pub(super) fn load_replies(&mut self, root: &str) -> Result<(), Error> {
        if self.on_its_way.replies_loading.as_deref() == Some(root) {
            return Ok(());
        }
        self.on_its_way.replies_loading = Some(root.to_owned());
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
        self.on_its_way.replies_load_ended(&root);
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
        let shown = self
            .view
            .open
            .as_ref()
            .and_then(|open| open.thread_root_id.as_deref())
            == Some(root.as_str());
        if shown {
            self.show_cached_thread(emit)?;
            if std::mem::take(&mut self.on_its_way.typing_after_showing) {
                self.show_typing(emit);
            }
        }
        Ok(())
    }

    /// What was touched is told of as it stands, oldest first.
    pub(super) fn show_touched(&self, touched: &Touched, emit: Tell<'_>) {
        let Some(open) = self.view.open.as_ref() else {
            return;
        };
        let in_chat = of_open_place(&touched.chat, |row| {
            row.conversation_id == open.conversation_id && row.thread_root_id.is_none()
        });
        if !in_chat.is_empty() || !touched.chat_gone.is_empty() {
            emit(Change::ChatChanged {
                upserted: in_chat,
                removed: touched.chat_gone.clone(),
            });
        }
        let Some(root) = open.thread_root_id.as_deref() else {
            return;
        };
        let in_thread = of_open_place(&touched.thread, |row| {
            row.conversation_id == open.conversation_id
                && (row.thread_root_id.as_deref() == Some(root) || row.id == root)
        });
        if !in_thread.is_empty() || !touched.thread_gone.is_empty() {
            emit(Change::ThreadChanged {
                upserted: in_thread,
                removed: touched.thread_gone.clone(),
            });
        }
    }

    pub(super) fn show_typing(&self, emit: Tell<'_>) {
        let Some(open) = self.view.open.as_ref() else {
            return;
        };
        let now = Instant::now();
        let mut places = vec![open.chat()];
        places.extend(open.thread());
        for place in places {
            let members = self.view.typing_in(&place, now);
            emit(Change::Typing {
                thread_root_id: place.thread_root_id,
                members,
            });
        }
    }

    pub(super) fn apply(
        &mut self,
        batch: Vec<v1::EventEnvelope>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let me = self.user().unwrap_or_default();
        let mut changes = Vec::new();
        let mut touched = Touched::default();
        let mut over = false;
        if let Some(signed) = self.signed_in.as_mut() {
            signed.cache.in_transaction(|cache| {
                let mut position = cache.account()?.stream_seq;
                for envelope in &batch {
                    // A snapshot is where a stream from zero starts, wherever
                    // the member's events stand.
                    if matches!(envelope.event, Some(Event::Ready(_))) {
                        position = envelope.seq.saturating_sub(1);
                    }
                    // The stream has no gaps: one means the client does not
                    // have what came before it.
                    let flow = if envelope.seq == position + 1 {
                        apply(&self.view, &me, cache, envelope, &mut changes, &mut touched)?
                    } else {
                        Flow::StartOver
                    };
                    if flow == Flow::StartOver {
                        // What is kept is no longer known to be whole: the server is asked again, from a snapshot;
                        // what is still on its way is the member's and stays.
                        cache.drop_accepted()?;
                        cache.unload_chats()?;
                        cache.set_stream_seq(0)?;
                        over = true;
                        return Ok(());
                    }
                    position = envelope.seq;
                }
                cache.set_stream_seq(position)
            })?;
        }
        let open = self
            .view
            .open
            .as_ref()
            .map(|open| open.conversation_id.as_str());
        let took_the_open = changes.iter().any(
            |change| matches!(change, Change::ConversationRemoved(id) if Some(id.as_str()) == open),
        );
        for change in changes {
            if let Change::MemberUpdated(member) = &change {
                self.view.member_updated(member);
            }
            emit(change);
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
            emit(Change::Workspaces(self.workspaces.clone()));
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
            // Read once as they begin; kept, and told of as they are, until they stop.
            let member = match self.view.typing_who(&who) {
                Some(known) => Some(known),
                None => self.cache().member(&who)?,
            };
            if let Some(member) = member {
                self.view.typing_came(place, member, until);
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
            && let Some(first) = self.first_channel()?
        {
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

    fn first_channel(&self) -> Result<Option<String>, Error> {
        Ok(self
            .cache()
            .conversations()?
            .into_iter()
            .find(|chat| chat.kind == crate::model::ConversationKind::Channel)
            .map(|chat| chat.id))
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
        let listed = self.cache().conversation(&id)?.is_some();
        if listed {
            return Ok(());
        }
        tracing::debug!(chat = %id, "the open chat is gone");
        self.view.open = None;
        match self.first_channel()? {
            Some(first) => self.open_conversation(&first, emit),
            None => {
                // Nothing takes its place: the next start opens nothing either.
                self.cache_mut().set_open_conversation(None)?;
                Ok(())
            }
        }
    }

    /// While a chat is loaded anew, what the stream brings waits: the page takes the place of what is shown,
    /// and what came after it on the server is to be applied after it here.
    fn stream_may_come(&self) -> bool {
        self.on_its_way.chat_loading.is_none() && self.on_its_way.replies_loading.is_none()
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
    rows.sort_by_key(|row| row.seq);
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

/// Starts the core on a thread of its own. Every change is given to `tell` from that thread;
/// the core ends when the UI lets go of what this gives it.
pub fn start(
    options: Options,
    tell: impl Fn(Change) + Send + Sync + 'static,
) -> Result<Box<dyn Core>, Error> {
    std::fs::create_dir_all(&options.data_dir)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(Error::Spawn)?;
    let (commands, asked) = mpsc::unbounded_channel::<Command>();
    std::thread::Builder::new()
        .name("spider-core".into())
        .spawn(move || {
            if let Err(error) = runtime.block_on(run(options, asked, &tell)) {
                tracing::error!(%error, "the core stops");
                tell(Change::CoreFailed(error.to_string()));
            }
        })
        .map_err(Error::Spawn)?;
    Ok(Box::new(ToCore { commands }))
}

/// The seq of the newest in a page; nothing, when the page is empty.
fn newest_in(messages: &[Message]) -> u64 {
    messages.last().and_then(|row| row.seq).unwrap_or(0)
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
        tokio::select! {
            _ = &mut wakeup, if engine.next_wakeup().is_some() => {
                engine.on_wakeup(&mut events, emit)?;
            }
            message = events.recv(), if engine.link.open() && engine.stream_may_come() => {
                engine.on_stream(message, &mut events, emit)?;
            }
            // An empty set would answer `None` at once, and the loop would spin.
            answer = engine.requests.join_next(), if !engine.requests.is_empty() => {
                engine.on_answer(answer, &mut events, emit)?;
            }
            command = commands.recv() => match command {
                None => break,
                Some(command) => engine.on_command(command, emit)?,
            },
        }
    }
    engine.link.stream_stopped();
    Ok(())
}
