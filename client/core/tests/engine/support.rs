//! What the tests of the engine stand on: a server in this process behind
//! a door that can be shut, the core on a thread of its own, and ways to
//! wait for what it tells the UI.

use std::{
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    thread::{self, JoinHandle},
    time::Duration,
};

use spider_core::{
    Change, Command, Connection, Log, Options, PAGE, Page, Password, Thread,
    api::Api,
    model::{Conversation, Delivery, Member, Message},
    run,
    session::Session,
};
use spider_proto::spider::v1::{self, Message as Said};
use spider_server::mock::world::{Chat, ChatKind};
use spider_server::{App, Config};
use tokio::{
    io::copy_bidirectional,
    net::{TcpListener, TcpStream},
    sync::{mpsc, watch},
    task::JoinSet,
    time::{Instant, timeout, timeout_at},
};

/// What the core says of itself, when `RUST_LOG` asks for it.
pub(super) fn logging() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
}

pub(super) const MAIN: &str = "artek-2026";
pub(super) const ME: &str = "pavel";
pub(super) const MY_EMAIL: &str = "pavel@artek.example";
pub(super) const LENA: &str = "lena";
pub(super) const LENA_EMAIL: &str = "lena@artek.example";
pub(super) const PASSWORD: &str = "spider-demo";
pub(super) const GENERAL: &str = "general";
pub(super) const RANDOM: &str = "random";
pub(super) const WITH_LENA: &str = "dm-pavel-lena";

/// How long the actors of the mock wait before they type, read and answer.
pub(super) const TYPING_AFTER: Duration = Duration::from_secs(1);
pub(super) const READ_AFTER: Duration = Duration::from_millis(2500);
pub(super) const ANSWER_AFTER: Duration = Duration::from_secs(4);
/// How long the member has to go on typing before it is said of again, and
/// to be quiet before it is said to have stopped.
pub(super) const HEARTBEAT: Duration = Duration::from_secs(4);
pub(super) const IDLE: Duration = Duration::from_secs(8);
/// How early a timer would have to fire for the test to mind, and how late
/// it may be on a machine that has its hands full.
pub(super) const EARLY: Duration = Duration::from_millis(50);
pub(super) const LATE: Duration = Duration::from_secs(2);
/// Longer than the core needs for anything here, and short enough to fail by.
pub(super) const WHILE: Duration = Duration::from_secs(10);

// ---- what the tests stand on: a server behind a door, the core on a task ----

/// A door between the core and the server. What it opens to can change, and
/// changing it cuts every connection that went through.
pub(super) struct Door {
    /// What the core is pointed at.
    pub(super) at: SocketAddr,
    pub(super) opens_to: watch::Sender<SocketAddr>,
}

impl Door {
    pub(super) async fn to(server: SocketAddr) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .expect("a port for the door");
        let at = listener.local_addr().expect("where the door is");
        let (opens_to, mut opens) = watch::channel(server);
        tokio::spawn(async move {
            let mut through = JoinSet::new();
            loop {
                tokio::select! {
                    _ = opens.changed() => {
                        opens.borrow_and_update();
                        through.abort_all();
                    }
                    accepted = listener.accept() => {
                        let (mine, _) = accepted.expect("whoever knocked is let in");
                        let to = *opens.borrow_and_update();
                        through.spawn(carry(mine, to));
                    }
                }
            }
        });
        Self { at, opens_to }
    }

    /// Lets the core through to `server`, cutting what went to the one before.
    pub(super) fn opens_to(&self, server: SocketAddr) {
        self.opens_to.send_replace(server);
    }
}

/// Carries a connection on to where the door opens; to nowhere, when it is
/// shut.
pub(super) async fn carry(mine: TcpStream, to: SocketAddr) {
    if let Ok(theirs) = TcpStream::connect(to).await {
        let (mut mine, mut theirs) = (mine, theirs);
        let _ = copy_bidirectional(&mut mine, &mut theirs).await;
    }
}

/// An address nothing listens on.
pub(super) async fn nowhere() -> SocketAddr {
    let held = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .expect("a port");
    held.local_addr().expect("where it is")
    // `held` is let go of here: the port is nobody's.
}

/// The core as the UI has it: on a thread of its own, with a runtime of its
/// own — the way [`spider_core::Core`] runs it.
pub(super) struct Running {
    pub(super) commands: mpsc::UnboundedSender<Command>,
    pub(super) changes: mpsc::UnboundedReceiver<Change>,
    /// The thread of the core; done once the core is.
    running: JoinHandle<()>,
}

impl Running {
    pub(super) async fn at(server: SocketAddr, data: &Path) -> Self {
        logging();
        let (commands, asked) = mpsc::unbounded_channel();
        let (sent, changes) = mpsc::unbounded_channel();
        let options = Options {
            server: format!("http://{server}"),
            data_dir: data.to_path_buf(),
        };
        let tell = move |change| {
            let _ = sent.send(change);
        };
        let running = thread::Builder::new()
            .name("spider-core".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("a runtime for the core");
                runtime
                    .block_on(run(options, asked, &tell))
                    .expect("the core runs on");
            })
            .expect("the thread of the core starts");
        Self {
            commands,
            changes,
            running,
        }
    }

    pub(super) fn ask(&self, command: Command) {
        self.commands.send(command).expect("the core listens");
    }

    pub(super) async fn next(&mut self) -> Change {
        timeout(WHILE, self.changes.recv())
            .await
            .expect("the core went quiet")
            .expect("the core is gone")
    }

    /// The changes up to the next one that `is` one, that one included.
    pub(super) async fn until(&mut self, mut is: impl FnMut(&Change) -> bool) -> Vec<Change> {
        let mut seen = Vec::new();
        loop {
            let change = self.next().await;
            let found = is(&change);
            seen.push(change);
            if found {
                return seen;
            }
        }
    }

    /// The next change that `is` one; what comes before it is left behind.
    pub(super) async fn next_that(&mut self, is: impl Fn(&Change) -> bool) -> Change {
        self.until(is).await.pop().expect("a change that is one")
    }

    /// Says that nothing that `is` one comes for `long`.
    pub(super) async fn hears_nothing_of(&mut self, is: impl Fn(&Change) -> bool, long: Duration) {
        let until = Instant::now() + long;
        loop {
            match timeout_at(until, self.changes.recv()).await {
                Err(_elapsed) => return,
                Ok(None) => panic!("the core is gone"),
                Ok(Some(change)) => {
                    assert!(!is(&change), "it came after all: {change:?}");
                }
            }
        }
    }

    /// Lets the core go, and waits until it ended.
    pub(super) async fn stop(self) {
        let Self {
            commands, running, ..
        } = self;
        drop(commands);
        let ended = tokio::task::spawn_blocking(move || running.join());
        timeout(WHILE, ended)
            .await
            .expect("the core ends")
            .expect("the thread of the core is joined")
            .expect("the core ends well");
    }
}

/// The ids of messages the core keeps.
pub(super) fn ids(messages: &[Message]) -> Vec<String> {
    messages.iter().map(|message| message.id.clone()).collect()
}

/// The ids of messages as the server says them.
pub(super) fn said_ids(messages: &[Said]) -> Vec<String> {
    messages.iter().map(|message| message.id.clone()).collect()
}

/// The next time the log of the open chat is shown whole.
pub(super) async fn opened(core: &mut Running) -> Log {
    match core
        .next_that(|change| matches!(change, Change::Opened(_)))
        .await
    {
        Change::Opened(log) => *log,
        other => panic!("the log is shown whole: {other:?}"),
    }
}

/// The next page of messages brought from before the log.
pub(super) async fn prepended(core: &mut Running) -> Page {
    match core
        .next_that(|change| matches!(change, Change::Prepended(_)))
        .await
    {
        Change::Prepended(page) => *page,
        other => panic!("a page is put before the log: {other:?}"),
    }
}

/// The next change of the open chat's log that `is` one.
pub(super) async fn log_where(
    core: &mut Running,
    is: impl Fn(&[Message], &[String]) -> bool,
) -> (Vec<Message>, Vec<String>) {
    match core
        .next_that(|change| match change {
            Change::LogChanged { upserted, removed } => is(upserted, removed),
            _ => false,
        })
        .await
    {
        Change::LogChanged { upserted, removed } => (upserted, removed),
        other => panic!("the log changed: {other:?}"),
    }
}

/// The next time a message of the member's is in the log with `how` far it
/// got.
pub(super) async fn mine_got(core: &mut Running, how: Delivery) -> Message {
    let (upserted, _) = log_where(core, |upserted, _| got(upserted, how)).await;
    the_one(upserted, how)
}

/// The next change of the open thread that `is` one.
pub(super) async fn thread_where(
    core: &mut Running,
    is: impl Fn(&[Message], &[String]) -> bool,
) -> (Vec<Message>, Vec<String>) {
    match core
        .next_that(|change| match change {
            Change::ThreadChanged { upserted, removed } => is(upserted, removed),
            _ => false,
        })
        .await
    {
        Change::ThreadChanged { upserted, removed } => (upserted, removed),
        other => panic!("the thread changed: {other:?}"),
    }
}

/// The next time the thread beside the log is shown.
pub(super) async fn thread_opened(core: &mut Running) -> Thread {
    match core
        .next_that(|change| matches!(change, Change::ThreadOpened(_)))
        .await
    {
        Change::ThreadOpened(thread) => *thread,
        other => panic!("the thread is shown: {other:?}"),
    }
}

/// The next page of replies brought from before the thread.
pub(super) async fn thread_prepended(core: &mut Running) -> Page {
    match core
        .next_that(|change| matches!(change, Change::ThreadPrepended(_)))
        .await
    {
        Change::ThreadPrepended(page) => *page,
        other => panic!("a page is put before the thread: {other:?}"),
    }
}

pub(super) fn got(upserted: &[Message], how: Delivery) -> bool {
    upserted.iter().any(|row| row.delivery(ME) == Some(how))
}

pub(super) fn the_one(upserted: Vec<Message>, how: Delivery) -> Message {
    upserted
        .into_iter()
        .find(|row| row.delivery(ME) == Some(how))
        .expect("it is the message")
}

/// The next time it is said of who is typing in the open chat, or in its
/// thread, as (thread, who).
pub(super) async fn typing_where(
    core: &mut Running,
    thread_root_id: Option<&str>,
    is: impl Fn(&[Member]) -> bool,
) -> (Option<String>, Vec<Member>) {
    match core
        .next_that(|change| match change {
            Change::Typing {
                thread_root_id: in_thread,
                members,
            } => in_thread.as_deref() == thread_root_id && is(members),
            _ => false,
        })
        .await
    {
        Change::Typing {
            thread_root_id,
            members,
        } => (thread_root_id, members),
        other => panic!("who is typing is said of: {other:?}"),
    }
}

pub(super) async fn members(core: &mut Running) -> Vec<Member> {
    match core
        .next_that(|change| matches!(change, Change::MemberList(_)))
        .await
    {
        Change::MemberList(members) => members,
        other => panic!("the members are listed: {other:?}"),
    }
}

pub(super) async fn conversations(core: &mut Running) -> Vec<Conversation> {
    match core
        .next_that(|change| matches!(change, Change::ConversationList(_)))
        .await
    {
        Change::ConversationList(chats) => chats,
        other => panic!("the chats are listed: {other:?}"),
    }
}

/// The next time the chat is told of as it stands.
pub(super) async fn conversation_of(core: &mut Running, id: &str) -> Conversation {
    conversation_where(core, |chat| chat.id == id).await
}

/// The next time a chat that `is` one is told of.
pub(super) async fn conversation_where(
    core: &mut Running,
    is: impl Fn(&Conversation) -> bool,
) -> Conversation {
    match core
        .next_that(|change| matches!(change, Change::ConversationUpdated(chat) if is(chat)))
        .await
    {
        Change::ConversationUpdated(chat) => chat,
        other => panic!("the chat is told of: {other:?}"),
    }
}

/// The next time the core says the server is there again.
pub(super) async fn online(core: &mut Running) {
    assert_eq!(
        core.next_that(|change| matches!(change, Change::Connection(Connection::Online)))
            .await,
        Change::Connection(Connection::Online)
    );
}

/// The next time the core says the server is out of reach.
pub(super) async fn offline(core: &mut Running) {
    assert_eq!(
        core.next_that(|change| matches!(change, Change::Connection(Connection::Offline)))
            .await,
        Change::Connection(Connection::Offline)
    );
}

pub(super) fn sign_in() -> Command {
    Command::SignIn {
        workspace_id: MAIN.into(),
        email: MY_EMAIL.into(),
        password: Password::new(PASSWORD.into()),
    }
}

/// Puts more than two pages of the member's own words into the chat: nobody
/// plays the member, so nothing else comes of it.
pub(super) fn fill(chat: &str, app: &App) {
    app.with_world(|world| {
        for number in 0..(PAGE * 2 + 5) {
            world
                .answer(ME, chat, "", format!("Note {number}"))
                .expect("posted");
        }
    });
}

/// What the server holds of the chat's log, oldest first.
pub(super) fn said_in(chat: &str, app: &App) -> Vec<Said> {
    app.with_world(|world| {
        world
            .list_messages(ME, chat, 0, 100)
            .expect("a member of the chat")
            .0
    })
}

/// The chats of the member on the server, as the server lists them.
pub(super) fn signed_chats_of(app: &App) -> Vec<Chat> {
    app.with_world(|world| {
        world
            .chats
            .iter()
            .filter(|chat| {
                chat.workspace_id == MAIN && chat.member_ids.iter().any(|member| member == ME)
            })
            .cloned()
            .collect()
    })
}

/// A server in this process, and the core signed in to it as the member.
pub(super) struct SignedIn {
    pub(super) core: Running,
    pub(super) app: App,
    pub(super) door: Door,
    pub(super) server: SocketAddr,
    pub(super) data: tempfile::TempDir,
    pub(super) me: Member,
    pub(super) workspace: String,
    pub(super) members: Vec<Member>,
    pub(super) lena: Member,
    pub(super) chats: Vec<Conversation>,
    /// What the member landed in: `GENERAL` is open, its log shown.
    pub(super) landing: Log,
}

pub(super) async fn signed_in() -> SignedIn {
    signed_in_on(Config::default()).await
}

/// The same, on a server set up as `config` says.
pub(super) async fn signed_in_on(config: Config) -> SignedIn {
    let (server, app) = spider_server::start_in_background(config)
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;

    // Before the sign-in: the screen of it, and what there is to choose from.
    assert_eq!(core.next().await, Change::SignedOut);
    assert_eq!(
        core.next().await,
        Change::Connection(Connection::Connecting)
    );
    assert!(
        matches!(core.next().await, Change::Workspaces(spaces) if spaces.iter().any(|space| space.id == MAIN)),
        "the spaces are listed"
    );
    assert_eq!(core.next().await, Change::Connection(Connection::Online));

    core.ask(sign_in());
    let (me, workspace) = match core.next().await {
        Change::SignedIn { me, workspace } => (me, workspace),
        other => panic!("a sign-in starts with the member: {other:?}"),
    };
    // A cache that is new knows the member only; the stream brings the rest.
    assert_eq!(core.next().await, Change::MemberList(vec![me.clone()]));
    assert_eq!(core.next().await, Change::ConversationList(Vec::new()));
    assert_eq!(
        core.next().await,
        Change::Connection(Connection::Connecting)
    );
    assert_eq!(core.next().await, Change::Connection(Connection::Online));
    let members = members(&mut core).await;
    let chats = conversations(&mut core).await;
    assert!(
        matches!(core.next().await, Change::Workspaces(_)),
        "the spaces come with the stream too"
    );
    // With nothing open from before, the member lands in the first channel.
    let first = signed_chats_of(&app)
        .into_iter()
        .find(|chat| matches!(chat.kind, ChatKind::Channel))
        .expect("a channel");
    let landing = opened(&mut core).await;
    assert_eq!(landing.conversation_id, first.id);
    assert_eq!(landing.conversation_id, GENERAL);

    let lena = members
        .iter()
        .find(|member| member.id == LENA)
        .cloned()
        .expect("Lena is in the workspace");
    SignedIn {
        core,
        app,
        door,
        server,
        data,
        me,
        workspace,
        members,
        lena,
        chats,
        landing,
    }
}

/// Changes as they come, until one is `enough`.
pub(super) async fn heed(
    changes: &mut mpsc::UnboundedReceiver<Change>,
    mut enough: impl FnMut(&Change) -> bool,
) -> Change {
    loop {
        let change = timeout(WHILE, changes.recv())
            .await
            .expect("the core went quiet")
            .expect("the core is gone");
        if enough(&change) {
            return change;
        }
    }
}

/// The session as the data folder keeps it.
pub(super) fn kept_session(data: &Path) -> Session {
    spider_core::session::load(data)
        .expect("the file of the session is read")
        .expect("a session is kept")
}

/// Whether the server still opens its calls to `token`.
pub(super) async fn still_open(server: SocketAddr, token: &str) -> bool {
    let api = Api::new(&format!("http://{server}")).expect("the server is an address");
    let request = v1::ListMessagesRequest {
        conversation_id: GENERAL.into(),
        before_seq: 0,
        limit: 1,
    };
    api.list_messages(token, request).await.is_ok()
}
