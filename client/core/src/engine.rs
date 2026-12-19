use std::sync::Arc;
use std::{path::PathBuf, time::Duration};

use jiff::{SignedDuration, Timestamp};
use spider_proto::spider::v1;
use spider_proto::spider::v1::event_envelope::Event;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::time::Instant;
use tokio_stream::StreamExt;
use uuid::Uuid;

use crate::cache::{Cache, Store};
use crate::core::{Core, Tell, ToCore};
use crate::error::Error;
use crate::events::{Flow, Touched, apply};
use crate::link::{Backoff, ServerLink};
use crate::model::{Member, Message, Preference, SignInError, Workspace, moment};
use crate::remote::{Api, Remote};
use crate::session::{self, Session};
use crate::view::{ChatOrThread, Shown, TypingDue, TypingToTell, View};
use crate::wire;
use crate::{Change, Command, Failure, Log, Page, Password, Reason, Thread};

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

enum Refresh {
    Renewed,
    /// The server would not keep the session alive; the member is signed out.
    SessionOver,
    NotReached(Failure),
}

struct EarlySend {
    conversation_id: String,
    thread_root_id: Option<String>,
    text: String,
}

struct Engine<R: Remote, C: Cache> {
    options: Options,
    remote: Arc<R>,
    signed_in: Option<SignedIn<C>>,
    workspaces: Vec<Workspace>,
    view: View,
    /// What was asked to be sent before the stream listed its chat; it goes once the client is in step.
    early_sends: Vec<EarlySend>,
    link: ServerLink,
    /// When to send what waits again.
    retry_at: Option<Instant>,
    retry_after: Backoff,
    token_refresh_at: Option<Instant>,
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
            early_sends: Vec::new(),
            link: ServerLink::default(),
            retry_at: None,
            retry_after: Backoff::default(),
            token_refresh_at: None,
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
    async fn start(
        &mut self,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        match self.signed_in.is_some() {
            true => self.on_signed_in(None, events, emit),
            false => {
                emit(Change::SignedOut);
                self.look_for_server(emit).await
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

    async fn on_stream(
        &mut self,
        message: Option<FromStream>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        // The task behind the stream is gone without a word: the stream ended all the same, and is opened again.
        let Some(message) = message else {
            return self.stream_ended(None, events, emit).await;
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
                        self.apply(batch, events, emit).await?;
                    }
                    return self.stream_ended(how, events, emit).await;
                }
            }
        }
        if !batch.is_empty() {
            self.apply(batch, events, emit).await?;
        }
        Ok(())
    }

    /// A refused session is renewed and the stream opened again; otherwise the server is tried again later, a little later each time.
    async fn stream_ended(
        &mut self,
        how: Option<Failure>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let refused = matches!(
            how.as_ref().and_then(|failure| failure.reason()),
            Some(Reason::Unauthenticated)
        );
        if refused {
            match self.refresh_session().await {
                Refresh::Renewed => return self.connect(events, emit),
                Refresh::SessionOver => self.session_expired(emit),
                Refresh::NotReached(failure) => {
                    tracing::debug!(%failure, "the session could not be renewed; tried again later");
                }
            }
        }
        let again = self.link.went_offline(emit);
        tracing::debug!(?how, in = ?again, "the stream ended; tried again later");
        Ok(())
    }
    async fn on_wakeup(
        &mut self,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let now = Instant::now();
        if self.link.due(now) {
            match self.signed_in.is_some() {
                true => self.connect(events, emit)?,
                false => self.look_for_server(emit).await?,
            }
        }
        if self.token_refresh_at.is_some_and(|at| at <= now) {
            self.token_refresh_at = None;
            match self.refresh_session().await {
                Refresh::Renewed | Refresh::SessionOver => {}
                Refresh::NotReached(failure) => {
                    tracing::debug!(%failure, "the session could not be renewed; tried again later");
                    self.token_refresh_at = Some(now + REFRESH_RETRY);
                }
            }
        }
        if self.retry_at.is_some_and(|at| at <= now) {
            self.retry_at = None;
            self.send_pending(emit).await?;
        }
        // Typing indicators go out on their own.
        if self.view.drop_expired_typing(now) {
            self.show_typing(emit);
        }
        if let Some(typing) = self.view.typing_due(now) {
            let (place, typing) = match typing {
                TypingDue::Still(place) => (place, true),
                TypingDue::Stopped(place) => (place, false),
            };
            self.tell_typing(&place, typing).await;
        }
        for place in self.view.marks_due(now) {
            self.mark_read(&place).await;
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
    async fn look_for_server(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        self.link.checking(emit);
        match self.remote.workspaces().await {
            Ok(workspaces) => {
                self.workspaces = workspaces;
                emit(Change::Workspaces(self.workspaces.clone()));
                self.link.signed_in(emit);
            }
            Err(failure) => {
                tracing::debug!(%failure, "the server is not reached");
                self.link.went_offline(emit);
            }
        }
        Ok(())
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

    pub(super) async fn sign_in(
        &mut self,
        workspace_id: String,
        email: String,
        password: Password,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let access = match self
            .remote
            .sign_in(&workspace_id, &email, password.reveal())
            .await
        {
            Ok(access) => access,
            Err(failure) => {
                emit(Change::SignInFailed(self.sign_in_error(
                    &failure,
                    &workspace_id,
                    &email,
                )));
                // The server went while the member sat at the sign-in: it is
                // looked for again, as when it was not there at the start.
                if failure.server_not_reached() {
                    self.link.went_offline(emit);
                }
                return Ok(());
            }
        };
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
        self.signed_in = Some(SignedIn { session, cache });
        self.on_signed_in(Some((access.me, access.workspace.name)), events, emit)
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
            self.show_log(emit)?;
        }
        self.plan_token_refresh();
        self.connect(events, emit)
    }

    pub(super) async fn sign_out(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if self.link.in_step()
            && let Some(token) = self.token()
            && let Err(failure) = self.remote.sign_out(&token).await
        {
            tracing::debug!(%failure, "the server was not told of the sign-out");
        }
        self.on_signed_out();
        self.view = View::default();
        emit(Change::SignedOut);
        self.look_for_server(emit).await
    }

    fn on_signed_out(&mut self) {
        self.link.stream_stopped();
        // What never went is not the next session's to send.
        self.early_sends.clear();
        self.retry_at = None;
        self.token_refresh_at = None;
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

    pub(super) fn session_expired(&mut self, emit: Tell<'_>) {
        tracing::info!("the session is over: the server would not keep it alive");
        self.on_signed_out();
        self.view = View::default();
        emit(Change::SignedOut);
        emit(Change::SignInFailed(SignInError::SessionExpired));
        emit(Change::Workspaces(self.workspaces.clone()));
    }

    pub(super) async fn refresh_session(&mut self) -> Refresh {
        let Some(refresh_token) = self
            .signed_in
            .as_ref()
            .map(|signed| signed.session.refresh_token.clone())
        else {
            return Refresh::SessionOver;
        };
        let tokens = match self.remote.refresh(&refresh_token).await {
            Ok(tokens) => tokens,
            Err(failure) => {
                return match failure.reason() {
                    Some(Reason::InvalidRefreshToken | Reason::Unauthenticated) => {
                        Refresh::SessionOver
                    }
                    _ => Refresh::NotReached(failure),
                };
            }
        };
        let Some(signed) = self.signed_in.as_mut() else {
            return Refresh::SessionOver;
        };
        signed.session.access_token = tokens.access_token;
        signed.session.access_expires_at = tokens.access_expires_at;
        signed.session.refresh_token = tokens.refresh_token;
        // The file is for the next start, as at the sign-in.
        if let Err(error) = session::save(&self.options.data_dir, &signed.session) {
            tracing::error!(%error, "the renewed session could not be kept");
        }
        self.plan_token_refresh();
        Refresh::Renewed
    }

    /// A token the server refuses is renewed, and the call made once more.
    pub(super) async fn call<T, F>(&mut self, make: F) -> Result<T, Failure>
    where
        F: AsyncFn(&R, &str) -> Result<T, Failure>,
    {
        let Some(token) = self.token() else {
            return Err(Failure::SessionOver);
        };
        match make(&self.remote, &token).await {
            Ok(answer) => return Ok(answer),
            Err(failure) if failure.reason() != Some(Reason::Unauthenticated) => {
                return Err(failure);
            }
            // The access token died early, as after a restart of the server:
            // the session is renewed, and the call is made once more.
            Err(_) => {}
        }
        match self.refresh_session().await {
            Refresh::Renewed => {}
            Refresh::SessionOver => return Err(Failure::SessionOver),
            Refresh::NotReached(failure) => return Err(failure),
        }
        let Some(token) = self.token() else {
            return Err(Failure::SessionOver);
        };
        make(&self.remote, &token).await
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

    pub(super) async fn on_command(
        &mut self,
        command: Command,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        // Nothing of the workspace is asked of a client that is signed out.
        if self.signed_in.is_none() && !matches!(command, Command::SignIn { .. }) {
            return Ok(());
        }
        match command {
            Command::SignIn {
                workspace_id,
                email,
                password,
            } => {
                self.sign_in(workspace_id, email, password, events, emit)
                    .await?
            }
            Command::SignOut => self.sign_out(emit).await?,
            Command::OpenConversation { id } => self.open_conversation(&id, emit).await?,
            Command::ShowThread { root_id } => self.show_thread(&root_id, emit).await?,
            Command::HideThread => self.hide_thread(emit).await?,
            Command::LoadOlder => self.load_older(emit).await?,
            Command::LoadOlderReplies => self.load_older_replies(emit).await?,
            Command::Send {
                conversation_id,
                thread_root_id,
                text,
            } => {
                self.send(conversation_id, thread_root_id, text, emit)
                    .await?
            }
            Command::Retry { message_id } => self.retry(&message_id, emit).await?,
            Command::Discard { message_id } => self.discard(&message_id, emit)?,
            Command::SetReaction {
                message_id,
                emoji,
                active,
            } => self.react(message_id, emoji, active).await,
            Command::SetPreference {
                conversation_id,
                preference,
                value,
            } => {
                self.set_preference(&conversation_id, preference, value, emit)
                    .await?
            }
            Command::OpenDirect { partner_id } => self.open_direct(&partner_id, emit).await?,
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
            } => self.typing(thread_root_id, typing).await,
        }
        Ok(())
    }

    pub(super) async fn open_conversation(
        &mut self,
        id: &str,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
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
            self.tell_typing(&place, false).await;
        }
        self.cache_mut().set_open_conversation(Some(id))?;
        // Offline, or not yet in step, the log is what the cache holds; the
        // server is asked for it once the stream is back.
        let loaded = self.cache().log_loaded(id)?;
        if self.link.in_step() && !loaded {
            self.load_log(id, emit).await?;
        } else {
            self.show_log(emit)?;
        }
        self.show_typing(emit);
        Ok(())
    }

    async fn show_thread(&mut self, root: &str, emit: Tell<'_>) -> Result<(), Error> {
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        if open.thread_root_id.as_deref() == Some(root) {
            return Ok(());
        }
        // A thread is opened from its root, which the log of the open chat
        // shows.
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
            self.tell_typing(&place, false).await;
        }
        let loaded = self.cache().replies_loaded(root)?;
        if self.link.in_step() && !loaded {
            self.load_replies(root, emit).await?;
        } else {
            self.show_cached_thread(emit)?;
        }
        self.show_typing(emit);
        Ok(())
    }

    async fn hide_thread(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if let Some(place) = self.view.thread_closed() {
            self.tell_typing(&place, false).await;
        }
        self.show_typing(emit);
        Ok(())
    }

    pub(super) async fn send(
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
        let known = self.cache().conversation(&conversation_id)?.is_some();
        if !known {
            if self.link.in_step() {
                tracing::debug!(chat = %conversation_id, "a message is asked for in a chat the member is not in");
                return Ok(());
            }
            // Not in step yet: the stream may be on its way with the chat.
            self.early_sends.push(EarlySend {
                conversation_id,
                thread_root_id,
                text,
            });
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
            log: vec![pending.clone()],
            thread: vec![pending],
            ..Touched::default()
        };
        self.show_touched(&touched, emit);
        self.send_pending(emit).await
    }

    pub(super) async fn send_pending(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        loop {
            let Some(mut next) = self.cache().next_pending()? else {
                return Ok(());
            };
            let key = next.id.clone();
            let was_reply = next.is_reply();
            let sent = self
                .call(async |remote, token| remote.send(token, &next).await)
                .await;
            match sent {
                Ok(row) => {
                    self.retry_after.reset();
                    self.accepted_by_server(row, &key, was_reply, emit)?;
                }
                Err(failure) if failure.session_over() => return Ok(()),
                Err(failure) if failure.transient() => {
                    self.retry_at = Some(Instant::now() + self.retry_after.next());
                    return Ok(());
                }
                Err(failure) => {
                    tracing::info!(reason = ?failure.reason(), message = %key, "the server would not take a message");
                    // Taken by the server meanwhile: the echo tells of it.
                    if self.cache_mut().set_failed(&key, true)? {
                        next.failed = true;
                        let touched = Touched {
                            log: vec![next.clone()],
                            thread: vec![next],
                            ..Touched::default()
                        };
                        self.show_touched(&touched, emit);
                    }
                }
            }
        }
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
                &mut touched.log_gone
            };
            gone.push(key.to_owned());
        }
        touched.log.push(row.clone());
        touched.thread.push(row);
        self.show_touched(&touched, emit);
        Ok(())
    }

    async fn retry(&mut self, message_id: &str, emit: Tell<'_>) -> Result<(), Error> {
        self.cache_mut().set_failed(message_id, false)?;
        let mut touched = Touched::default();
        if let Some(row) = self.cache().message(message_id)? {
            touched.log.push(row.clone());
            touched.thread.push(row);
        }
        self.show_touched(&touched, emit);
        self.send_pending(emit).await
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
                    &mut touched.log_gone
                };
                gone.push(message_id.to_owned());
            }
            Ok(())
        })?;
        self.show_touched(&touched, emit);
        Ok(())
    }

    async fn load_older(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let Some(before_seq) = self.cache().oldest_seq(&open.conversation_id, None)? else {
            return Ok(());
        };
        let Ok(page) = self
            .call(async |remote, token| {
                remote
                    .log(token, &open.conversation_id, before_seq, crate::PAGE as u32)
                    .await
            })
            .await
            .inspect_err(|failure| tracing::debug!(%failure, "no older messages were brought"))
        else {
            return Ok(());
        };
        let messages = page.messages;
        self.cache_mut().in_transaction(|cache| {
            for row in &messages {
                cache.keep_message(row)?;
            }
            cache.set_has_older(&open.conversation_id, page.has_older)
        })?;
        emit(Change::LogPrepended(Box::new(Page {
            messages,
            has_older: page.has_older,
        })));
        Ok(())
    }

    async fn load_older_replies(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let Some(root) = open.thread_root_id.clone() else {
            return Ok(());
        };
        let Some(before_seq) = self
            .cache()
            .oldest_seq(&open.conversation_id, Some(&root))?
        else {
            return Ok(());
        };
        let Ok(page) = self
            .call(async |remote, token| {
                remote
                    .replies(token, &root, before_seq, crate::PAGE as u32)
                    .await
            })
            .await
            .inspect_err(|failure| tracing::debug!(%failure, "no older replies were brought"))
        else {
            return Ok(());
        };
        let messages = page.messages;
        self.cache_mut().in_transaction(|cache| {
            for row in &messages {
                cache.keep_message(row)?;
            }
            cache.set_has_older_replies(&root, page.has_older)
        })?;
        emit(Change::ThreadPrepended(Box::new(Page {
            messages,
            has_older: page.has_older,
        })));
        Ok(())
    }

    /// The UI hears of it from the stream, like of every reaction.
    async fn react(&mut self, message_id: String, emoji: String, active: bool) {
        if !self.link.in_step() {
            tracing::debug!("offline: the reaction is not told of");
            return;
        }
        let _ = self
            .call(async |remote, token| {
                remote
                    .set_reaction(token, &message_id, &emoji, active)
                    .await
            })
            .await
            .inspect_err(|failure| tracing::debug!(%failure, "the reaction was not set"));
    }

    async fn set_preference(
        &mut self,
        conversation_id: &str,
        preference: Preference,
        value: bool,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        match self
            .call(async |remote, token| {
                remote
                    .set_preference(token, conversation_id, preference, value)
                    .await
            })
            .await
        {
            Ok(conversation) => {
                self.cache_mut().keep_conversation(&conversation)?;
                // The server tells of it in the stream as well; telling now
                // is only sooner.
                emit(Change::ConversationUpdated(conversation));
            }
            Err(failure) => tracing::debug!(%failure, "the preference was not set"),
        }
        Ok(())
    }

    async fn open_direct(&mut self, partner_id: &str, emit: Tell<'_>) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        match self
            .call(async |remote, token| remote.open_direct(token, partner_id).await)
            .await
        {
            Ok(conversation) => {
                let id = conversation.id.clone();
                self.cache_mut().keep_conversation(&conversation)?;
                // The server tells of the chat only when it made it.
                emit(Change::ConversationUpdated(conversation));
                self.open_conversation(&id, emit).await?;
            }
            Err(failure) => tracing::debug!(%failure, "the direct chat was not opened"),
        }
        Ok(())
    }

    async fn typing(&mut self, thread_root_id: Option<String>, typing: bool) {
        let Some(place) = self.view.place(thread_root_id) else {
            return;
        };
        if typing {
            match self.view.keystroke(place, Instant::now()) {
                TypingToTell::Nothing => {}
                TypingToTell::Started { stopped, at } => {
                    if let Some(from) = stopped {
                        self.tell_typing(&from, false).await;
                    }
                    self.tell_typing(&at, true).await;
                }
            }
        } else if let Some(from) = self.view.typing_stopped(&place) {
            self.tell_typing(&from, false).await;
        }
    }

    pub(super) async fn tell_typing(&mut self, place: &ChatOrThread, typing: bool) {
        if !self.link.in_step() {
            if typing {
                self.view.typing_not_told();
            }
            return;
        }
        let told = self
            .call(async |remote, token| {
                remote
                    .set_typing(
                        token,
                        &place.conversation_id,
                        place.thread_root_id.as_deref(),
                        typing,
                    )
                    .await
            })
            .await;
        if let Err(failure) = told {
            tracing::debug!(%failure, typing, "the others are not told of typing");
            if typing {
                self.view.typing_not_told();
            }
        }
    }

    pub(super) async fn mark_read(&mut self, place: &ChatOrThread) {
        if !self.link.in_step() {
            return;
        }
        let read = self
            .cache()
            .newest_seq(&place.conversation_id, place.thread_root_id.as_deref());
        let Ok(Some(up_to_seq)) = read else {
            return;
        };
        let _ = self
            .call(async |remote, token| {
                remote
                    .mark_read(
                        token,
                        &place.conversation_id,
                        place.thread_root_id.as_deref(),
                        up_to_seq,
                    )
                    .await
            })
            .await
            .inspect_err(
                |failure| tracing::debug!(%failure, "the server is not told what was read"),
            );
    }

    pub(super) fn show_log(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let (messages, has_older) = self.cache().log(&open.conversation_id)?;
        emit(Change::LogOpened(Box::new(Log {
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

    pub(super) async fn load_log(
        &mut self,
        conversation_id: &str,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let page = match self
            .call(async |remote, token| {
                remote
                    .log(token, conversation_id, 0, crate::PAGE as u32)
                    .await
            })
            .await
        {
            Ok(page) => page,
            // Asked for again when the stream is back.
            Err(failure) => {
                tracing::debug!(%failure, chat = conversation_id, "the log was not brought");
                return Ok(());
            }
        };
        let rows = page.messages;
        self.cache_mut().in_transaction(|cache| {
            cache.clear_log(conversation_id)?;
            for row in &rows {
                cache.keep_message(row)?;
            }
            cache.mark_log_loaded(conversation_id, page.has_older)
        })?;
        self.show_log(emit)
    }

    pub(super) async fn load_replies(&mut self, root: &str, emit: Tell<'_>) -> Result<(), Error> {
        let page = match self
            .call(async |remote, token| remote.replies(token, root, 0, crate::PAGE as u32).await)
            .await
        {
            Ok(page) => page,
            Err(failure) => {
                tracing::debug!(%failure, "the replies were not brought");
                return Ok(());
            }
        };
        let rows = page.messages;
        let told = page.root;
        self.cache_mut().in_transaction(|cache| {
            // The root is told of as the caller sees it; only if the cache holds it.
            if let Some(told) = &told
                && cache.message(root)?.is_some()
            {
                cache.keep_message(told)?;
            }
            cache.clear_replies(root)?;
            for row in &rows {
                cache.keep_message(row)?;
            }
            cache.set_replies_loaded(root)?;
            cache.set_has_older_replies(root, page.has_older)
        })?;
        self.show_cached_thread(emit)
    }

    /// What was touched is told of as it stands, oldest first.
    pub(super) fn show_touched(&self, touched: &Touched, emit: Tell<'_>) {
        let Some(open) = self.view.open.as_ref() else {
            return;
        };
        let in_log = of_open_place(&touched.log, |row| {
            row.conversation_id == open.conversation_id && row.thread_root_id.is_none()
        });
        if !in_log.is_empty() || !touched.log_gone.is_empty() {
            emit(Change::LogChanged {
                upserted: in_log,
                removed: touched.log_gone.clone(),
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

    pub(super) async fn apply(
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
                        cache.unload_logs()?;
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
            self.restore_open_chat(emit).await?;
        }
        if touched.in_step {
            self.link.brought_in_step();
            self.catch_up(emit).await?;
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
    async fn restore_open_chat(&mut self, emit: Tell<'_>) -> Result<(), Error> {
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
            Some(first) => self.open_conversation(&first, emit).await,
            None => Ok(()),
        }
    }

    /// The stream brought the client in step: what could not be asked for until now is.
    async fn catch_up(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        self.restore_open_chat(emit).await?;
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        if !self.cache().log_loaded(&open.conversation_id)? {
            self.load_log(&open.conversation_id, emit).await?;
        }
        if let Some(root) = &open.thread_root_id
            && !self.cache().replies_loaded(root)?
        {
            self.load_replies(root, emit).await?;
        }
        // What was asked for before the chats were listed goes now, in the
        for early in std::mem::take(&mut self.early_sends) {
            self.send(
                early.conversation_id,
                early.thread_root_id,
                early.text,
                emit,
            )
            .await?;
        }
        self.send_pending(emit).await?;
        // What is read is told of, now that the server listens again.
        self.view.mark_all(Instant::now());
        // And so is the member's typing, if the others were not told of it.
        if let Some(TypingDue::Still(place)) = self.view.typing_due(Instant::now()) {
            self.tell_typing(&place, true).await;
        }
        Ok(())
    }
}

/// Only what is shown in the open place, oldest first.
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

pub async fn run(
    options: Options,
    mut commands: UnboundedReceiver<Command>,
    emit: &(dyn Fn(Change) + Sync),
) -> Result<(), Error> {
    let mut engine = Engine::new(options)?;
    // What the stream hands over; nothing until a stream is open.
    let (_, mut events) = mpsc::unbounded_channel::<FromStream>();
    let mut wakeup = std::pin::pin!(tokio::time::sleep_until(Instant::now()));
    engine.start(&mut events, emit).await?;
    loop {
        if let Some(due) = engine.next_wakeup() {
            wakeup.as_mut().reset(due);
        }
        tokio::select! {
            _ = &mut wakeup, if engine.next_wakeup().is_some() => {
                engine.on_wakeup(&mut events, emit).await?;
            }
            message = events.recv(), if engine.link.open() => {
                engine.on_stream(message, &mut events, emit).await?;
            }
            command = commands.recv() => match command {
                None => break,
                Some(command) => engine.on_command(command, &mut events, emit).await?,
            },
        }
    }
    engine.link.stream_stopped();
    Ok(())
}
