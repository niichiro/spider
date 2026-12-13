//! The core of the client: one loop that takes what the UI asks for, keeps
//! the cache of the account in step with what the server streams, and tells
//! the UI what changed.
//!
//! The loop wakes for a command, for an event of the stream, or for the next
//! moment something is due — a retry, a read mark, the end of a typing
//! indicator — and sleeps otherwise. Nothing is asked for again and again.
//!
//! The UI and the core talk over two channels and nothing else: the UI asks
//! through `Core`, and every `Change` is handed to the `tell` given to
//! [`start`], from the thread of the core.
//!
//! What the loop needs is laid out by what it is about: [`signing`] is the
//! session and the way to the server, [`sync`] keeps the cache in step with
//! the stream, [`actions`] is what the member does, [`shown`] what the UI is
//! shown, [`view`] what is open and for how long, [`link`] how the core stands
//! with the server, [`stream`] the task that brings the events in.
//!
//! This is also where the parts are put together. The loop knows the server
//! and the cache only as `Remote` and `Cache`; only [`Engine::new`] gives it
//! the server of `api/` and the cache of `store/`.

mod actions;
mod backoff;
mod link;
mod shown;
mod signing;
mod stream;
mod sync;
mod view;

use std::sync::Arc;
use std::{path::PathBuf, time::Duration};

use jiff::SignedDuration;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::time::Instant;

use crate::api::Api;
use crate::error::Error;
use crate::model::Workspace;
use crate::port::{Cache, Change, Command, Core, Failure, Reason, Remote};
use crate::session::{self, Session};
use crate::store::Store;

use backoff::Backoff;
use link::Link;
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

/// The core as the UI holds it: the end of the queue the loop reads.
struct ToCore {
    commands: UnboundedSender<Command>,
}

impl Core for ToCore {
    fn ask(&self, command: Command) {
        let _ = self.commands.send(command);
    }
}

/// Starts the core on a thread of its own. Every change is given to `tell`,
/// from the thread of the core: the UI takes it from there to the thread of
/// its own. The core ends when the UI lets go of what this gives it.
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
                tell(Change::Failed(error.to_string()));
            }
        })
        .map_err(Error::Spawn)?;
    Ok(Box::new(ToCore { commands }))
}

/// Runs the core until nothing is left that could ask of it.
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
    engine.link.stops();
    Ok(())
}

type Tell<'a> = &'a (dyn Fn(Change) + Sync);

/// A signed-in member: what opens the calls, and what the member has kept.
struct SignedIn<C: Cache> {
    session: Session,
    cache: C,
}

/// How trading the refresh token in went.
enum Refresh {
    Renewed,
    /// The server would not keep the session alive; the member is signed out.
    Over,
    NotReached(Failure),
}

struct Engine<R: Remote, C: Cache> {
    options: Options,
    remote: Arc<R>,
    signed_in: Option<SignedIn<C>>,
    /// The spaces to choose from on the sign-in screen.
    workspaces: Vec<Workspace>,
    view: View,
    /// What was asked to be sent before the stream listed the chat it is
    /// for. It goes once the stream brought the client in step.
    early: Vec<(String, Option<String>, String)>,
    /// How the core stands with the server.
    link: Link,
    /// When to send what waits again.
    retry: Option<Instant>,
    /// The waits from one try of sending what waits to the next.
    retry_after: Backoff,
    /// When to trade the refresh token in, before the access token dies.
    token_due: Option<Instant>,
}

/// The engine as this application has it: the server over gRPC, the cache
/// in SQLite.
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
            early: Vec::new(),
            link: Link::default(),
            retry: None,
            retry_after: Backoff::default(),
            token_due: None,
            options,
        })
    }
}

impl<R: Remote, C: Cache> Engine<R, C> {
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
        let after_seq = self.cache().account()?.stream_seq;
        let (sent, received) = mpsc::unbounded_channel();
        // What the stream before would have brought is not waited for.
        let task = tokio::spawn(pump(self.remote.clone(), token, after_seq, sent)).abort_handle();
        self.link.reaching(task, emit);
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
        // The task behind the stream is gone without a word: the stream
        // ended all the same, and is opened again.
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
                FromStream::Open => self.link.taken(emit),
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
        let again = self.link.away(emit);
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
            self.link.again(),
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
        self.link.asking(emit);
        match self.remote.spaces().await {
            Ok(workspaces) => {
                self.workspaces = workspaces;
                emit(Change::Workspaces(self.workspaces.clone()));
                self.link.answered(emit);
            }
            Err(failure) => {
                tracing::debug!(%failure, "the server is not reached");
                self.link.away(emit);
            }
        }
        Ok(())
    }

    // ---- small things ----

    /// The cache of the signed-in member.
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
}

/// Opens the cache of the account, and makes a new one of a cache that
/// cannot be opened: a cache is only what the server can send again. What
/// was still on its way in it is lost with it.
fn open_cache<C: Cache>(data_dir: &std::path::Path, session: &Session) -> Result<C, Error> {
    let path = session.cache(data_dir);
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
