use std::{
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    thread::{self, JoinHandle},
    time::Duration,
};

use spider_core::{
    Api, Change, Chat, Command, ConnectivityStatus, Options, PAGE, Page, Password, Thread,
    model::{Conversation, Delivery, Member, Message},
    run,
    session::Session,
};
use spider_proto::spider::v1::{self, Message as Said};
use spider_server::mock::world::{
    Conversation as ServerConversation, ConversationKind as ServerConversationKind,
};
use spider_server::{App, Config};
use tokio::{
    io::copy_bidirectional,
    net::{TcpListener, TcpStream},
    sync::{mpsc, watch},
    task::JoinSet,
    time::{Instant, timeout, timeout_at},
};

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
/// How long before typing is said of again, and how long quiet before it is said to have stopped.
pub(super) const HEARTBEAT: Duration = Duration::from_secs(4);
pub(super) const IDLE: Duration = Duration::from_secs(8);
/// How early a timer would have to fire for the test to mind, and how late it may be.
pub(super) const EARLY: Duration = Duration::from_millis(50);
pub(super) const LATE: Duration = Duration::from_secs(2);
/// Longer than the core needs for anything here, and short enough to fail by.
pub(super) const WHILE: Duration = Duration::from_secs(10);

/// Between the core and the server; changing where it opens cuts every connection.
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

    pub(super) fn opens_to(&self, server: SocketAddr) {
        self.opens_to.send_replace(server);
    }
}

pub(super) async fn carry(mine: TcpStream, to: SocketAddr) {
    if let Ok(theirs) = TcpStream::connect(to).await {
        let (mut mine, mut theirs) = (mine, theirs);
        let _ = copy_bidirectional(&mut mine, &mut theirs).await;
    }
}

pub(super) async fn nowhere() -> SocketAddr {
    let held = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .expect("a port");
    held.local_addr().expect("where it is")
    // `held` is let go of here: the port is nobody's.
}

/// On a thread and a runtime of its own — the way `spider_core::start` runs it.
pub(super) struct Running {
    pub(super) commands: mpsc::UnboundedSender<Command>,
    pub(super) changes: mpsc::UnboundedReceiver<Change>,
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

    /// Up to the next change that `is` one, that one included.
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

    pub(super) async fn next_that(&mut self, is: impl Fn(&Change) -> bool) -> Change {
        self.until(is).await.pop().expect("a change that is one")
    }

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

pub(super) fn ids(messages: &[Message]) -> Vec<String> {
    messages.iter().map(|message| message.id.clone()).collect()
}

pub(super) fn said_ids(messages: &[Said]) -> Vec<String> {
    messages.iter().map(|message| message.id.clone()).collect()
}

pub(super) async fn opened(core: &mut Running) -> Chat {
    match core
        .next_that(|change| matches!(change, Change::ChatOpened(_)))
        .await
    {
        Change::ChatOpened(chat) => *chat,
        other => panic!("the log is shown whole: {other:?}"),
    }
}

pub(super) async fn prepended(core: &mut Running) -> Page {
    match core
        .next_that(|change| matches!(change, Change::ChatPrepended(_)))
        .await
    {
        Change::ChatPrepended(page) => *page,
        other => panic!("a page is put before the log: {other:?}"),
    }
}

pub(super) async fn chat_where(
    core: &mut Running,
    is: impl Fn(&[Message], &[String]) -> bool,
) -> (Vec<Message>, Vec<String>) {
    match core
        .next_that(|change| match change {
            Change::ChatChanged { upserted, removed } => is(upserted, removed),
            _ => false,
        })
        .await
    {
        Change::ChatChanged { upserted, removed } => (upserted, removed),
        other => panic!("the log changed: {other:?}"),
    }
}

pub(super) async fn mine_got(core: &mut Running, how: Delivery) -> Message {
    let (upserted, _) = chat_where(core, |upserted, _| got(upserted, how)).await;
    the_one(upserted, how)
}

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

/// The reply the server took: its key is let go of in the thread, and the root is told of as `heard`
/// in the chat and in the thread. The answer and what the server tells are two ways: which comes
/// first is not fixed. Gives what went with the key.
pub(super) async fn reply_taken(
    core: &mut Running,
    key: &str,
    heard: impl Fn(&Message) -> bool,
) -> (Vec<Message>, Vec<String>) {
    let mut taken: Option<(Vec<Message>, Vec<String>)> = None;
    let mut in_chat = false;
    let mut in_thread = false;
    core.until(|change| {
        match change {
            Change::ChatChanged { upserted, .. } => in_chat |= upserted.iter().any(&heard),
            Change::ThreadChanged { upserted, removed } => {
                in_thread |= upserted.iter().any(&heard);
                if removed.iter().any(|id| id == key) {
                    taken = Some((upserted.clone(), removed.clone()));
                }
            }
            _ => {}
        }
        taken.is_some() && in_chat && in_thread
    })
    .await;
    taken.expect("the reply is taken and the root hears of it")
}

pub(super) async fn thread_opened(core: &mut Running) -> Thread {
    match core
        .next_that(|change| matches!(change, Change::ThreadOpened(_)))
        .await
    {
        Change::ThreadOpened(thread) => *thread,
        other => panic!("the thread is shown: {other:?}"),
    }
}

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

/// As (thread, who).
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

pub(super) async fn conversation_of(core: &mut Running, id: &str) -> Conversation {
    conversation_where(core, |chat| chat.id == id).await
}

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

pub(super) async fn online(core: &mut Running) {
    assert_eq!(
        core.next_that(|change| matches!(change, Change::Connectivity(ConnectivityStatus::Online)))
            .await,
        Change::Connectivity(ConnectivityStatus::Online)
    );
}

pub(super) async fn offline(core: &mut Running) {
    assert_eq!(
        core.next_that(|change| matches!(
            change,
            Change::Connectivity(ConnectivityStatus::Offline)
        ))
        .await,
        Change::Connectivity(ConnectivityStatus::Offline)
    );
}

pub(super) fn sign_in() -> Command {
    Command::SignIn {
        workspace_id: MAIN.into(),
        email: MY_EMAIL.into(),
        password: Password::new(PASSWORD.into()),
    }
}

/// More than two pages of the member's own words: nobody plays the member, so nothing else comes.
pub(super) fn fill(chat: &str, app: &App) {
    app.with_world(|world| {
        for number in 0..(PAGE * 2 + 5) {
            world
                .answer(ME, chat, "", format!("Note {number}"))
                .expect("posted");
        }
    });
}

pub(super) fn said_in(chat: &str, app: &App) -> Vec<Said> {
    app.with_world(|world| {
        world
            .list_messages(ME, chat, 0, 100)
            .expect("a member of the chat")
            .messages
    })
}

pub(super) fn signed_chats_of(app: &App) -> Vec<ServerConversation> {
    app.with_world(|world| {
        world
            .conversations
            .iter()
            .filter(|chat| {
                chat.workspace_id == MAIN && chat.member_ids.iter().any(|member| member == ME)
            })
            .cloned()
            .collect()
    })
}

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
    /// `GENERAL` is open, its chat shown.
    pub(super) landing: Chat,
}

pub(super) async fn signed_in() -> SignedIn {
    signed_in_on(Config::default()).await
}

pub(super) async fn signed_in_on(config: Config) -> SignedIn {
    let (server, app) = spider_server::start_in_background(config)
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;

    assert_eq!(core.next().await, Change::SignedOut);
    assert_eq!(
        core.next().await,
        Change::Connectivity(ConnectivityStatus::Connecting)
    );
    assert!(
        matches!(core.next().await, Change::Workspaces(spaces) if spaces.iter().any(|space| space.id == MAIN)),
        "the spaces are listed"
    );
    assert_eq!(
        core.next().await,
        Change::Connectivity(ConnectivityStatus::Online)
    );

    core.ask(sign_in());
    let (me, workspace) = match core.next().await {
        Change::SignedIn { me, workspace } => (me, workspace),
        other => panic!("a sign-in starts with the member: {other:?}"),
    };
    assert_eq!(core.next().await, Change::MemberList(vec![me.clone()]));
    assert_eq!(core.next().await, Change::ConversationList(Vec::new()));
    assert_eq!(
        core.next().await,
        Change::Connectivity(ConnectivityStatus::Connecting)
    );
    assert_eq!(
        core.next().await,
        Change::Connectivity(ConnectivityStatus::Online)
    );
    let members = members(&mut core).await;
    let chats = conversations(&mut core).await;
    assert!(
        matches!(core.next().await, Change::Workspaces(_)),
        "the spaces come with the stream too"
    );
    let first = signed_chats_of(&app)
        .into_iter()
        .find(|chat| matches!(chat.kind, ServerConversationKind::Channel))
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

pub(super) fn kept_session(data: &Path) -> Session {
    spider_core::session::load(data)
        .expect("the file of the session is read")
        .expect("a session is kept")
}

pub(super) async fn still_open(server: SocketAddr, token: &str) -> bool {
    let api = Api::new(&format!("http://{server}")).expect("the server is an address");
    let request = v1::ListMessagesRequest {
        conversation_id: GENERAL.into(),
        before_seq: 0,
        limit: 1,
    };
    api.list_messages(token, request).await.is_ok()
}
