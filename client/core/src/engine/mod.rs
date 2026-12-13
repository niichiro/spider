//! The core of the client: one loop that takes what the UI asks for, keeps
//! the cache of the account in step with what the server streams, and tells
//! the UI what changed.
//!
//! The loop wakes for a command, for an event of the stream, or for the next
//! moment something is due — a retry, a read mark, the end of a typing
//! indicator — and sleeps otherwise. Nothing is asked for again and again.
//!
//! The UI and the core talk over two channels and nothing else: the UI sends
//! `Command`s into [`Core::commands`], and every `Change` is handed to the
//! `tell` given to [`Core::start`], from the thread of the core.
//!
//! What the loop needs is laid out by what it is about: [`signing`] is the
//! session and the way to the server, [`sync`] keeps the cache in step with
//! the stream, [`actions`] is what the member does, [`shown`] what the UI is
//! shown, [`view`] what is open and for how long, [`stream`] the task that
//! brings the events in.

mod actions;
mod backoff;
mod shown;
mod signing;
mod stream;
mod sync;
mod view;

use std::{path::PathBuf, time::Duration};

use jiff::SignedDuration;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use crate::api::{Api, Failure, Reason};
use crate::error::Error;
use crate::model::{Conversation, Member, Message, Preference, SignInError, Workspace};
use crate::session::{self, Session};
use crate::store::{Store, account};
use crate::wire;

use backoff::Backoff;
use stream::{FromStream, pump};
use view::{Typing, View};

/// How long before the access token dies its session is refreshed.
const REFRESH_AHEAD: SignedDuration = SignedDuration::from_secs(60);
/// How long before the session is refreshed again when the server could not
/// be asked — and the least time between two renewals: a token that lives
/// no longer than [`REFRESH_AHEAD`] is not renewed in a hurry.
const REFRESH_RETRY: Duration = Duration::from_secs(15);

/// Where the client is pointed, and where it keeps what it has.
#[derive(Clone, Debug)]
pub struct Options {
    /// The server, as an `http://` address.
    pub server: String,
    /// The folder of the session and of the cache of each account.
    pub data_dir: PathBuf,
}

/// How the core stands with the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    /// The server cannot be reached. What is asked of it waits.
    Offline,
    /// The server is being reached.
    Connecting,
    /// The server takes the calls.
    Online,
}

/// The log of a chat as far as the cache holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Log {
    pub conversation_id: String,
    /// Oldest first, with what is still on its way at the end.
    pub messages: Vec<Message>,
    /// Whether messages wait before these.
    pub has_older: bool,
}

/// A page of messages from before what was shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Oldest first.
    pub messages: Vec<Message>,
    /// Whether messages wait before these.
    pub has_older: bool,
}

/// The thread hanging on a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thread {
    pub root: Message,
    /// Oldest first.
    pub replies: Vec<Message>,
    /// Whether replies wait before these.
    pub has_older: bool,
}

/// A password. It is not shown, not by a log and not by a failure message.
#[derive(Clone, PartialEq, Eq)]
pub struct Password(String);

impl Password {
    pub fn new(text: String) -> Self {
        Self(text)
    }

    fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("…")
    }
}

/// What the UI asks of the core. `thread_root_id` is the root of the thread
/// shown beside the open chat; `None` is the chat itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    SignIn {
        workspace_id: String,
        email: String,
        password: Password,
    },
    SignOut,
    /// Makes the chat the open one.
    OpenConversation {
        id: String,
    },
    /// Shows the thread hanging on the message beside the log.
    ShowThread {
        root_id: String,
    },
    /// Closes the thread.
    HideThread,
    /// Brings the page of messages before those the log shows.
    LoadOlder,
    /// Brings the page of replies before those the thread shows.
    LoadOlderReplies,
    Send {
        conversation_id: String,
        thread_root_id: Option<String>,
        text: String,
    },
    /// Puts a message the server refused back in the queue.
    Retry {
        message_id: String,
    },
    /// Takes a message the server refused out of the log.
    Discard {
        message_id: String,
    },
    /// Sets whether the member reacts with the emoji.
    SetReaction {
        message_id: String,
        emoji: String,
        active: bool,
    },
    SetPreference {
        conversation_id: String,
        preference: Preference,
        value: bool,
    },
    /// Opens the direct chat with the member.
    OpenDirect {
        partner_id: String,
    },
    /// Whether the UI shows the end of the open chat's log, or of its
    /// thread: what lands there is read.
    Reading {
        thread_root_id: Option<String>,
        reading: bool,
    },
    /// Whether the member is typing in the open chat, or in its thread.
    Typing {
        thread_root_id: Option<String>,
        typing: bool,
    },
}

/// What the core tells the UI, in the order it happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Connection(Connection),
    /// The spaces to choose from on the sign-in screen.
    Workspaces(Vec<Workspace>),
    SignedIn {
        me: Member,
        workspace: String,
    },
    SignedOut,
    SignInFailed(SignInError),
    /// Everybody of the workspace, as the server lists them; it takes the
    /// place of whoever was known.
    MemberList(Vec<Member>),
    MemberUpdated(Member),
    /// The chats the member takes part in; they take the place of whatever
    /// was known.
    ConversationList(Vec<Conversation>),
    /// A chat as it stands now, or one that is new.
    ConversationUpdated(Conversation),
    ConversationRemoved(String),
    /// The log of the open chat, as it stands: it takes the place of what
    /// was shown.
    Opened(Box<Log>),
    /// What changed in the open chat's log.
    LogChanged {
        upserted: Vec<Message>,
        removed: Vec<String>,
    },
    /// A page from before the log: it goes on top of what was shown.
    Prepended(Box<Page>),
    /// The thread beside the log, as it stands.
    ThreadOpened(Box<Thread>),
    /// What changed in the open thread.
    ThreadChanged {
        upserted: Vec<Message>,
        removed: Vec<String>,
    },
    /// A page of replies from before those the thread shows.
    ThreadPrepended(Box<Page>),
    /// Who is typing in the open chat (`thread_root_id` is `None`) or in its
    /// thread, as it stands now.
    Typing {
        thread_root_id: Option<String>,
        members: Vec<Member>,
    },
    /// The core could not go on. The client has to be started again.
    Failed(String),
}

/// The core started on a thread of its own: what the UI holds to ask of it.
pub struct Core {
    /// What the UI asks of the core. The core ends when every clone of it
    /// is dropped.
    pub commands: UnboundedSender<Command>,
}

impl Core {
    /// Starts the core on a thread of its own. Every change is given to
    /// `tell`, from the thread of the core: the UI takes it from there to
    /// the thread of its own.
    pub fn start(
        options: Options,
        tell: impl Fn(Change) + Send + Sync + 'static,
    ) -> Result<Self, Error> {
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
                    tell(Change::Failed(error.to_string()));
                }
            })
            .map_err(Error::Spawn)?;
        Ok(Self { commands })
    }
}

/// Runs the core until the UI lets go of it.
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
            message = events.recv(), if engine.streaming() => {
                engine.on_stream(message, &mut events, emit).await?;
            }
            command = commands.recv() => match command {
                None => break,
                Some(command) => engine.on_command(command, &mut events, emit).await?,
            },
        }
    }
    engine.stop_stream();
    Ok(())
}

type Tell<'a> = &'a (dyn Fn(Change) + Sync);

/// A signed-in member: what opens the calls, and what the member has kept.
struct SignedIn {
    session: Session,
    store: Store,
}

/// How trading the refresh token in went.
enum Refresh {
    Renewed,
    /// The server would not keep the session alive; the member is signed out.
    Over,
    NotReached(Failure),
}

struct Engine {
    options: Options,
    api: Api,
    signed_in: Option<SignedIn>,
    /// The spaces to choose from on the sign-in screen.
    workspaces: Vec<Workspace>,
    view: View,
    /// What was asked to be sent before the stream listed the chat it is
    /// for. It goes once the stream brought the client in step.
    early: Vec<(String, Option<String>, String)>,
    connection: Connection,
    /// Whether the stream of this connection brought the client in step: a
    /// snapshot came, or a replay ended.
    synched: bool,
    stream: Option<AbortHandle>,
    /// When to try the server again.
    reconnect: Option<Instant>,
    backoff: Backoff,
    /// When to send what waits again.
    retry: Option<Instant>,
    /// When to trade the refresh token in, before the access token dies.
    token_due: Option<Instant>,
}

impl Engine {
    fn new(options: Options) -> Result<Self, Error> {
        let api = Api::new(&options.server)
            .map_err(|error| Error::Server(options.server.clone(), error))?;
        // A session kept for another server opens nothing on this one.
        let saved =
            session::load(&options.data_dir)?.filter(|saved| saved.server == options.server);
        let signed_in = match saved {
            Some(session) => Some(SignedIn {
                store: open_cache(&options.data_dir, &session)?,
                session,
            }),
            None => None,
        };
        Ok(Self {
            api,
            signed_in,
            workspaces: Vec::new(),
            view: View::default(),
            early: Vec::new(),
            connection: Connection::Offline,
            synched: false,
            stream: None,
            reconnect: None,
            backoff: Backoff::default(),
            retry: None,
            token_due: None,
            options,
        })
    }

    async fn start(
        &mut self,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        match self.signed_in.is_some() {
            true => self.enter(None, events, emit),
            false => {
                emit(Change::SignedOut);
                self.look_for_server(emit).await
            }
        }
    }
    // ---- the stream ----

    /// Opens the stream from where the cache stands: from a snapshot when
    /// the cache never got an event, and from the last one it got otherwise.
    fn connect(
        &mut self,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let Some(token) = self.token() else {
            return Ok(());
        };
        // What the stream before would have brought is not waited for.
        self.stop_stream();
        self.synched = false;
        self.set_connection(Connection::Connecting, emit);
        let after_seq = self
            .cache()
            .read(|db| account::get(db).map(|account| account.stream_seq))?;
        let (sent, received) = mpsc::unbounded_channel();
        self.stream =
            Some(tokio::spawn(pump(self.api.clone(), token, after_seq, sent)).abort_handle());
        *events = received;
        self.reconnect = None;
        tracing::debug!(from = after_seq, "the stream is opened");
        Ok(())
    }

    fn stop_stream(&mut self) {
        if let Some(task) = self.stream.take() {
            task.abort();
        }
    }

    fn streaming(&self) -> bool {
        self.stream.is_some()
    }

    async fn on_stream(
        &mut self,
        message: Option<FromStream>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        // What is already waiting is taken all at once, and applied in one go.
        let mut waiting: Vec<_> = message.into_iter().collect();
        while let Ok(next) = events.try_recv() {
            waiting.push(next);
        }
        let mut batch = Vec::new();
        for next in waiting {
            match next {
                FromStream::Event(envelope) => batch.push(*envelope),
                FromStream::Open => {
                    self.backoff.reset();
                    self.set_connection(Connection::Online, emit);
                }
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

    /// The stream is gone. The session is renewed when the server refused
    /// it, and the stream opened again; otherwise the server is tried again
    /// later, a little later each time.
    async fn stream_ended(
        &mut self,
        how: Option<Failure>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        self.stream = None;
        self.synched = false;
        let refused = matches!(
            how.as_ref().and_then(|failure| failure.reason()),
            Some(Reason::Unauthenticated)
        );
        if refused {
            match self.refresh().await {
                Refresh::Renewed => return self.connect(events, emit),
                Refresh::Over => self.expire(emit),
                Refresh::NotReached(failure) => {
                    tracing::debug!(%failure, "the session could not be renewed; tried again later");
                }
            }
        }
        self.set_connection(Connection::Offline, emit);
        let again = self.backoff.next();
        tracing::debug!(?how, in = ?again, "the stream ended; tried again later");
        self.reconnect = Some(Instant::now() + again);
        Ok(())
    }
    async fn on_wakeup(
        &mut self,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let now = Instant::now();
        if self.reconnect.is_some_and(|at| at <= now) {
            self.reconnect = None;
            match self.signed_in.is_some() {
                true => self.connect(events, emit)?,
                false => self.look_for_server(emit).await?,
            }
        }
        if self.token_due.is_some_and(|at| at <= now) {
            self.token_due = None;
            match self.refresh().await {
                Refresh::Renewed | Refresh::Over => {}
                Refresh::NotReached(failure) => {
                    tracing::debug!(%failure, "the session could not be renewed; tried again later");
                    self.token_due = Some(now + REFRESH_RETRY);
                }
            }
        }
        if self.retry.is_some_and(|at| at <= now) {
            self.retry = None;
            self.send_what_waits(emit).await?;
        }
        // Typing indicators go out on their own.
        if self.view.typing_went_out(now) {
            self.show_typing(emit)?;
        }
        if let Some(typing) = self.view.typing_tick(now) {
            let (place, typing) = match typing {
                Typing::Still(place) => (place, true),
                Typing::Stopped(place) => (place, false),
            };
            self.tell_typing(&place, typing).await;
        }
        for place in self.view.marks_due(now) {
            self.mark_read(&place).await;
        }
        Ok(())
    }

    /// When the next thing is due, if anything is.
    fn next_wakeup(&self) -> Option<Instant> {
        [
            self.reconnect,
            self.retry,
            self.token_due,
            self.view.next_mark(),
            self.view.next_typing_out(),
            self.view.next_keystroke_check(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Asks the server for the spaces to choose from. Until it answers the
    /// sign-in screen cannot go on, so it is asked again and again, a little
    /// later each time.
    async fn look_for_server(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        self.set_connection(Connection::Connecting, emit);
        match self.api.list_workspaces().await {
            Ok(list) => {
                self.workspaces = list.iter().map(wire::workspace).collect();
                emit(Change::Workspaces(self.workspaces.clone()));
                self.backoff.reset();
                self.set_connection(Connection::Online, emit);
            }
            Err(failure) => {
                tracing::debug!(%failure, "the server is not reached");
                self.set_connection(Connection::Offline, emit);
                self.reconnect = Some(Instant::now() + self.backoff.next());
            }
        }
        Ok(())
    }

    // ---- small things ----

    fn set_connection(&mut self, connection: Connection, emit: Tell<'_>) {
        if self.connection != connection {
            self.connection = connection;
            emit(Change::Connection(connection));
        }
    }

    /// The cache of the signed-in member.
    fn cache(&self) -> &Store {
        &self
            .signed_in
            .as_ref()
            .expect("a session opens a cache")
            .store
    }

    fn cache_mut(&mut self) -> &mut Store {
        &mut self
            .signed_in
            .as_mut()
            .expect("a session opens a cache")
            .store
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
}

/// Opens the cache of the account, and makes a new one of a cache that
/// cannot be opened: a cache is only what the server can send again. What
/// was still on its way in it is lost with it.
fn open_cache(data_dir: &std::path::Path, session: &Session) -> Result<Store, Error> {
    let path = session.cache(data_dir);
    let open = || Store::open(&path, &session.user_id, &session.workspace_id);
    match open() {
        Err(error) => {
            tracing::error!(%error, path = %path.display(), "the cache could not be opened; it is made anew");
            session.remove_cache(data_dir)?;
            open()
        }
        opened => opened,
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, Password};

    #[test]
    fn a_password_is_in_no_log_and_in_no_failure_message() {
        let asked = Command::SignIn {
            workspace_id: "artek-2026".into(),
            email: "pavel@artek.example".into(),
            password: Password::new("hunter2".into()),
        };
        let shown = format!("{asked:?}");
        assert!(shown.contains("pavel@artek.example"), "{shown}");
        assert!(!shown.contains("hunter2"), "{shown}");
    }
}
