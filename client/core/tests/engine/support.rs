use std::{
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    thread::{self, JoinHandle},
    time::Duration,
};

use spider_core::{
    Change, Command, ConnectivityStatus, ConversationRow, MemberRow, MessageRow, Options, Password,
    RowOp,
    model::{Delivery, SignInError},
    run,
};
use spider_harness::Holds;
pub(super) use spider_harness::still_open;
use spider_proto::spider::v1::Message as Said;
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
pub(super) const OLGA: &str = "olga";
pub(super) const TIMUR: &str = "timur";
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
/// How many messages a page holds, as the core promises it.
pub(super) const PAGE: usize = 30;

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

/// What the UI shows, told as it is told: every change is done to it as the UI does it.
#[derive(Default)]
pub(super) struct OnScreen {
    pub(super) me: Option<MemberRow>,
    pub(super) members: Vec<MemberRow>,
    pub(super) channels: Vec<ConversationRow>,
    pub(super) directs: Vec<ConversationRow>,
    pub(super) favorites: Vec<ConversationRow>,
    /// The open chat and which one it is; the thread beside it with its root. Empty while none is open.
    pub(super) chat_id: Option<String>,
    pub(super) chat: Vec<MessageRow>,
    pub(super) thread_root: Option<MessageRow>,
    pub(super) thread: Vec<MessageRow>,
}

impl OnScreen {
    /// The channels and the direct chats, as the sidebar lists them.
    pub(super) fn chats(&self) -> Vec<ConversationRow> {
        self.channels.iter().chain(&self.directs).cloned().collect()
    }

    /// Does as the UI does with a change; gives the ids of the rows it took out.
    fn shows(&mut self, change: &Change) -> Vec<String> {
        match change {
            Change::SignedIn { me, .. } => self.me = Some(me.clone()),
            Change::SignedOut => *self = Self::default(),
            Change::Me(me) => self.me = Some(me.clone()),
            Change::Members(ops) => {
                return put(&mut self.members, ops, |member| member.id.as_str());
            }
            Change::Channels(ops) => return put(&mut self.channels, ops, |chat| chat.id.as_str()),
            Change::Directs(ops) => return put(&mut self.directs, ops, |chat| chat.id.as_str()),
            Change::Favorites(ops) => {
                return put(&mut self.favorites, ops, |chat| chat.id.as_str());
            }
            Change::ChatOpened {
                conversation_id,
                ops,
                ..
            } => {
                // Another chat takes the place of what was shown; the same one is told of on top of it.
                if self.chat_id.as_deref() != Some(conversation_id) {
                    self.chat.clear();
                    self.chat_id = Some(conversation_id.clone());
                }
                return put(&mut self.chat, ops, |row| row.id.as_str());
            }
            Change::ChatChanged(ops) | Change::ChatPrepended { ops, .. } => {
                return put(&mut self.chat, ops, |row| row.id.as_str());
            }
            Change::ChatClosed => {
                self.chat.clear();
                self.chat_id = None;
            }
            Change::ThreadOpened { root, ops, .. } => {
                // Another thread takes the place of what was shown; the same one is told of on top of it.
                if self
                    .thread_root
                    .as_ref()
                    .is_none_or(|shown| shown.id != root.id)
                {
                    self.thread.clear();
                }
                self.thread_root = Some(root.clone());
                return put(&mut self.thread, ops, |row| row.id.as_str());
            }
            Change::ThreadChanged { root, ops } => {
                self.thread_root.clone_from(root);
                return put(&mut self.thread, ops, |row| row.id.as_str());
            }
            Change::ThreadPrepended { ops, .. } => {
                return put(&mut self.thread, ops, |row| row.id.as_str());
            }
            Change::ThreadClosed => {
                self.thread.clear();
                self.thread_root = None;
            }
            _ => {}
        }
        Vec::new()
    }

    /// Whether the change has nothing to it but the time labels looked at again.
    fn relabels(&self, change: &Change) -> bool {
        let (shown, ops) = match change {
            Change::ChatChanged(ops) => (&self.chat, ops),
            Change::ThreadChanged { root: None, ops } => (&self.thread, ops),
            _ => return false,
        };
        ops.iter().all(|op| match op {
            RowOp::Set { at, row } => shown
                .get(*at)
                .is_some_and(|was| but_for_time(was) == but_for_time(row)),
            _ => false,
        })
    }
}

/// The row with its time labels left out.
fn but_for_time(row: &MessageRow) -> MessageRow {
    let mut row = row.clone();
    row.time.clear();
    row.date.clear();
    row
}

/// As the UI does with what it is told of a list: a row that came in is put where it goes, and one
/// that went is taken out — and named.
fn put<T: Clone>(rows: &mut Vec<T>, ops: &[RowOp<T>], id: fn(&T) -> &str) -> Vec<String> {
    let mut named: Vec<String> = rows.iter().map(|row| id(row).to_owned()).collect();
    let mut went = Vec::new();
    for op in ops {
        match op {
            RowOp::Insert { at, row } => {
                rows.insert(*at, row.clone());
                named.insert(*at, id(row).to_owned());
            }
            RowOp::Set { at, row } => {
                rows[*at] = row.clone();
                named[*at] = id(row).to_owned();
            }
            RowOp::Remove { at } => {
                rows.remove(*at);
                went.push(named.remove(*at));
            }
        }
    }
    went
}

// On a thread and a runtime of its own — the way `spider_core::start` runs it.
pub(super) struct Running {
    pub(super) commands: mpsc::UnboundedSender<Command>,
    changes: mpsc::UnboundedReceiver<Change>,
    pub(super) on_screen: OnScreen,
    /// Of the change taken last: the rows it took out of the chat or the thread.
    pub(super) went: Vec<String>,
    /// Of the change taken last: whether it only had the time labels looked at again.
    relabelled: bool,
    /// A change looked at ahead of its turn — shown already — to be given next.
    ahead: Option<Change>,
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
            ..Options::default()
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
            on_screen: OnScreen::default(),
            went: Vec::new(),
            relabelled: false,
            ahead: None,
            running,
        }
    }

    pub(super) fn ask(&self, command: Command) {
        self.commands.send(command).expect("the core listens");
    }

    /// The next change as the UI would have it; the wait has no end of its own.
    async fn take(&mut self) -> Change {
        if let Some(change) = self.ahead.take() {
            // Its turn was judged when it was first taken: it is passed for nothing of the one before.
            self.relabelled = false;
            self.went.clear();
            return change;
        }
        let change = self.changes.recv().await.expect("the core is gone");
        self.relabelled = self.on_screen.relabels(&change);
        self.went = self.on_screen.shows(&change);
        change
    }

    /// Gives a change back to be taken next: it was looked at ahead of its turn.
    pub(super) fn give_back(&mut self, change: Change) {
        assert!(self.ahead.is_none(), "one change is held back at most");
        self.ahead = Some(change);
    }

    pub(super) async fn next(&mut self) -> Change {
        timeout(WHILE, self.take())
            .await
            .expect("the core went quiet")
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

    /// Nothing that `is` one comes in `long`. The time labels looked at again are not a change of what is said.
    pub(super) async fn hears_nothing_of(&mut self, is: impl Fn(&Change) -> bool, long: Duration) {
        let until = Instant::now() + long;
        loop {
            match timeout_at(until, self.take()).await {
                Err(_elapsed) => return,
                Ok(change) => {
                    assert!(
                        self.relabelled || !is(&change),
                        "it came after all: {change:?}"
                    );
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

/// The rows that came in or were made anew, in the order they were told.
pub(super) fn told(ops: &[RowOp<MessageRow>]) -> Vec<MessageRow> {
    ops.iter()
        .filter_map(|op| match op {
            RowOp::Insert { row, .. } | RowOp::Set { row, .. } => Some(row.clone()),
            RowOp::Remove { .. } => None,
        })
        .collect()
}

pub(super) fn ids(rows: &[MessageRow]) -> Vec<String> {
    rows.iter().map(|row| row.id.clone()).collect()
}

pub(super) fn said_ids(messages: &[Said]) -> Vec<String> {
    messages.iter().map(|message| message.id.clone()).collect()
}

/// A chat as the UI shows it once it is opened.
#[derive(Clone, Debug)]
pub(super) struct Opened {
    pub(super) conversation_id: String,
    /// Oldest first.
    pub(super) rows: Vec<MessageRow>,
    pub(super) has_older: bool,
}

pub(super) async fn opened(core: &mut Running) -> Opened {
    match core
        .next_that(|change| matches!(change, Change::ChatOpened { .. }))
        .await
    {
        Change::ChatOpened {
            conversation_id,
            has_older,
            ..
        } => Opened {
            conversation_id,
            rows: core.on_screen.chat.clone(),
            has_older,
        },
        other => panic!("the chat is shown: {other:?}"),
    }
}

/// A page of messages put in front of what was shown.
#[derive(Debug)]
pub(super) struct Prepended {
    /// The rows of the page, oldest first.
    pub(super) rows: Vec<MessageRow>,
    pub(super) has_older: bool,
}

/// Of a change that put a page in front of `shown`: the page as the UI shows it now.
fn the_page(shown: &[MessageRow], ops: &[RowOp<MessageRow>], has_older: bool) -> Prepended {
    let came = ops
        .iter()
        .filter(|op| matches!(op, RowOp::Insert { .. }))
        .count();
    Prepended {
        rows: shown[..came].to_vec(),
        has_older,
    }
}

pub(super) async fn prepended(core: &mut Running) -> Prepended {
    match core
        .next_that(|change| matches!(change, Change::ChatPrepended { .. }))
        .await
    {
        Change::ChatPrepended { ops, has_older } => the_page(&core.on_screen.chat, &ops, has_older),
        other => panic!("a page is put before the chat: {other:?}"),
    }
}

/// A thread as the UI shows it once it is opened: its root beside the chat, and its replies.
#[derive(Debug)]
pub(super) struct OpenedThread {
    pub(super) root: MessageRow,
    /// Oldest first.
    pub(super) rows: Vec<MessageRow>,
    pub(super) has_older: bool,
}

pub(super) async fn thread_opened(core: &mut Running) -> OpenedThread {
    match core
        .next_that(|change| matches!(change, Change::ThreadOpened { .. }))
        .await
    {
        Change::ThreadOpened {
            root, has_older, ..
        } => OpenedThread {
            root,
            rows: core.on_screen.thread.clone(),
            has_older,
        },
        other => panic!("the thread is shown: {other:?}"),
    }
}

pub(super) async fn thread_prepended(core: &mut Running) -> Prepended {
    match core
        .next_that(|change| matches!(change, Change::ThreadPrepended { .. }))
        .await
    {
        Change::ThreadPrepended { ops, has_older } => {
            the_page(&core.on_screen.thread, &ops, has_older)
        }
        other => panic!("a page is put before the thread: {other:?}"),
    }
}

/// The next telling of the open chat that `is` one: the rows that came in or were made anew,
/// and the ids of those that went.
pub(super) async fn chat_where(
    core: &mut Running,
    is: impl Fn(&[MessageRow], &[String]) -> bool,
) -> (Vec<MessageRow>, Vec<String>) {
    loop {
        let change = core.next().await;
        if core.relabelled {
            continue;
        }
        if let Change::ChatChanged(ops) = &change {
            let came = told(ops);
            let went = core.went.clone();
            if is(&came, &went) {
                return (came, went);
            }
        }
    }
}

/// The next telling of the open chat that says something: what the UI is to do with the rows,
/// one by one. A looking at the time labels again says nothing.
pub(super) async fn chat_ops(core: &mut Running) -> Vec<RowOp<MessageRow>> {
    loop {
        let change = core.next().await;
        if core.relabelled {
            continue;
        }
        if let Change::ChatChanged(ops) = change {
            return ops;
        }
    }
}

/// Up to the change after which the UI shows what `is` there.
pub(super) async fn until_shown(core: &mut Running, is: impl Fn(&OnScreen) -> bool) {
    while !is(&core.on_screen) {
        core.next().await;
    }
}

/// Up to the next telling of the open chat that `is` one — as it was opened, or as it changed.
/// Gives the rows that came in or were made anew, and the ids of those that went.
pub(super) async fn until_chat(
    core: &mut Running,
    mut is: impl FnMut(&[MessageRow], &[String]) -> bool,
) {
    loop {
        let change = core.next().await;
        let came = match &change {
            Change::ChatOpened { ops, .. } | Change::ChatChanged(ops) => told(ops),
            _ => continue,
        };
        let went = std::mem::take(&mut core.went);
        if is(&came, &went) {
            return;
        }
    }
}

/// The member's own message as it came to stand `how`.
pub(super) async fn mine_got(core: &mut Running, how: Delivery) -> MessageRow {
    let (came, _) = chat_where(core, |came, _| got(came, how)).await;
    the_one(came, how)
}

/// The next telling of the open thread that `is` one, as [`chat_where`] gives the chat.
pub(super) async fn thread_where(
    core: &mut Running,
    is: impl Fn(&[MessageRow], &[String]) -> bool,
) -> (Vec<MessageRow>, Vec<String>) {
    loop {
        let change = core.next().await;
        if core.relabelled {
            continue;
        }
        if let Change::ThreadChanged { ops, .. } = &change {
            let came = told(ops);
            let went = core.went.clone();
            if is(&came, &went) {
                return (came, went);
            }
        }
    }
}

/// The reply the server took: its key is let go of in the thread, and the root is told of as `heard`
/// in the chat and in the thread. The answer and what the server tells are two ways: which comes
/// first is not fixed. Gives what went with the key.
pub(super) async fn reply_taken(
    core: &mut Running,
    key: &str,
    heard: impl Fn(&MessageRow) -> bool,
) -> (Vec<MessageRow>, Vec<String>) {
    let mut taken: Option<(Vec<MessageRow>, Vec<String>)> = None;
    let mut in_chat = false;
    let mut in_thread = false;
    loop {
        let change = core.next().await;
        match &change {
            Change::ChatChanged(ops) => in_chat |= told(ops).iter().any(&heard),
            Change::ThreadChanged { root, ops } => {
                let came = told(ops);
                in_thread |= root.iter().chain(&came).any(&heard);
                if core.went.iter().any(|id| id == key) {
                    taken = Some((came, core.went.clone()));
                }
            }
            _ => {}
        }
        if in_chat
            && in_thread
            && let Some(taken) = taken
        {
            return taken;
        }
    }
}

pub(super) fn got(rows: &[MessageRow], how: Delivery) -> bool {
    rows.iter().any(|row| row.delivery == Some(how))
}

pub(super) fn the_one(came: Vec<MessageRow>, how: Delivery) -> MessageRow {
    came.into_iter()
        .find(|row| row.delivery == Some(how))
        .expect("it is the message")
}

/// Who types, as the line the UI shows, and where: in the chat (`None`) or in the thread of the root.
pub(super) async fn typing_where(
    core: &mut Running,
    thread_root_id: Option<&str>,
    is: impl Fn(&str) -> bool,
) -> (Option<String>, String) {
    match core
        .next_that(|change| match change {
            Change::Typing {
                thread_root_id: in_thread,
                line,
            } => in_thread.as_deref() == thread_root_id && is(line),
            _ => false,
        })
        .await
    {
        Change::Typing {
            thread_root_id,
            line,
        } => (thread_root_id, line),
        other => panic!("who is typing is said of: {other:?}"),
    }
}

/// The next telling of the members: everybody as the UI shows them then.
pub(super) async fn members(core: &mut Running) -> Vec<MemberRow> {
    core.next_that(|change| matches!(change, Change::Members(_)))
        .await;
    core.on_screen.members.clone()
}

/// The next member told of that `is` one, as the UI shows them then.
pub(super) async fn member_where(core: &mut Running, is: impl Fn(&MemberRow) -> bool) -> MemberRow {
    core.next_that(|change| match change {
        Change::Members(ops) => ops.iter().any(|op| match op {
            RowOp::Insert { row, .. } | RowOp::Set { row, .. } => is(row),
            RowOp::Remove { .. } => false,
        }),
        _ => false,
    })
    .await;
    core.on_screen
        .members
        .iter()
        .find(|member| is(member))
        .cloned()
        .expect("the member is shown")
}

/// Whether the change tells of one of the lists of the sidebar.
pub(super) fn is_a_list(change: &Change) -> bool {
    matches!(
        change,
        Change::Channels(_) | Change::Directs(_) | Change::Favorites(_)
    )
}

/// The chats a change tells of, that came in or were made anew.
fn chats_told(change: &Change) -> Vec<ConversationRow> {
    let ops = match change {
        Change::Channels(ops) | Change::Directs(ops) | Change::Favorites(ops) => ops,
        _ => return Vec::new(),
    };
    ops.iter()
        .filter_map(|op| match op {
            RowOp::Insert { row, .. } | RowOp::Set { row, .. } => Some(row.clone()),
            RowOp::Remove { .. } => None,
        })
        .collect()
}

/// Whether a change tells of a chat of the lists that `is` one.
pub(super) fn tells_of(change: &Change, is: impl Fn(&ConversationRow) -> bool) -> bool {
    chats_told(change).iter().any(&is)
}

/// Whether a change takes a chat out of one of the lists.
pub(super) fn takes_out(change: &Change) -> bool {
    match change {
        Change::Channels(ops) | Change::Directs(ops) | Change::Favorites(ops) => {
            ops.iter().any(|op| matches!(op, RowOp::Remove { .. }))
        }
        _ => false,
    }
}

/// The next change that takes a chat out of the lists: as the UI shows them, it was `id`.
pub(super) async fn chat_gone(core: &mut Running, id: &str) {
    loop {
        core.next_that(takes_out).await;
        if core.went.iter().any(|went| went == id) {
            return;
        }
    }
}

/// The chats as the lists tell them, one list after another: what the UI shows once the last of them is told.
pub(super) async fn chats_listed(core: &mut Running) -> Vec<ConversationRow> {
    core.next_that(is_a_list).await;
    // What follows the lists is not theirs: it is looked at ahead of its turn, and given back.
    loop {
        let change = core.next().await;
        if !is_a_list(&change) {
            core.give_back(change);
            break;
        }
    }
    core.on_screen.chats()
}

pub(super) async fn conversation_of(core: &mut Running, id: &str) -> ConversationRow {
    conversation_where(core, |chat| chat.id == id).await
}

/// The next chat told of in the lists that `is` one.
pub(super) async fn conversation_where(
    core: &mut Running,
    is: impl Fn(&ConversationRow) -> bool,
) -> ConversationRow {
    let change = core
        .next_that(|change| chats_told(change).iter().any(&is))
        .await;
    chats_told(&change)
        .into_iter()
        .find(|chat| is(chat))
        .expect("the chat is told of")
}

/// The next word of a sign-in that was refused.
pub(super) async fn sign_in_refused(core: &mut Running) -> Change {
    core.next_that(|change| matches!(change, Change::SignInFailed { .. }))
        .await
}

/// Whether that word says the sign-in was refused for `reason`, with something to show of it.
pub(super) fn refused_with(change: &Change, reason: SignInError) -> bool {
    matches!(
        change,
        Change::SignInFailed {
            reason: told,
            text,
        } if *told == reason && !text.is_empty()
    )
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
    pub(super) holds: Holds,
    pub(super) door: Door,
    pub(super) server: SocketAddr,
    pub(super) data: tempfile::TempDir,
    pub(super) me: MemberRow,
    pub(super) workspace: String,
    pub(super) members: Vec<MemberRow>,
    pub(super) lena: MemberRow,
    pub(super) chats: Vec<ConversationRow>,
    /// `GENERAL` is open, its chat shown.
    pub(super) landing: Opened,
}

pub(super) async fn signed_in() -> SignedIn {
    signed_in_on(Config::default()).await
}

pub(super) async fn signed_in_on(config: Config) -> SignedIn {
    let (server, app, holds) = spider_harness::start_in_background(config)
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
    // The cache is new: it knows the member alone, and no chat.
    assert_eq!(
        members(&mut core)
            .await
            .iter()
            .map(|member| member.id.as_str())
            .collect::<Vec<_>>(),
        [ME]
    );
    assert_eq!(
        core.next().await,
        Change::Connectivity(ConnectivityStatus::Connecting)
    );
    assert_eq!(
        core.next().await,
        Change::Connectivity(ConnectivityStatus::Online)
    );
    // The server lists everybody and every chat, and the spaces come with the stream too.
    let members = members(&mut core).await;
    let chats = chats_listed(&mut core).await;
    assert!(
        matches!(core.next().await, Change::Workspaces(_)),
        "the spaces come with the stream too"
    );
    // The member came in with nothing open: the first channel is.
    let first = signed_chats_of(&app)
        .into_iter()
        .find(|chat| matches!(chat.kind, ServerConversationKind::Channel))
        .expect("a channel");
    let landing = opened(&mut core).await;
    assert_eq!(landing.conversation_id, first.id);
    assert_eq!(landing.conversation_id, GENERAL);
    assert!(
        matches!(core.next().await, Change::ActiveConversation(chat) if chat.id == GENERAL),
        "the header is told of the open chat"
    );
    assert!(
        matches!(core.next().await, Change::MentionCandidates(who) if !who.is_empty()),
        "who a `@` can address in it is told of"
    );
    // The showing of a chat ends with who types there: nobody does.
    assert_eq!(
        core.next().await,
        Change::Typing {
            thread_root_id: None,
            line: String::new(),
        }
    );

    let lena = members
        .iter()
        .find(|member| member.id == LENA)
        .cloned()
        .expect("Lena is in the workspace");
    SignedIn {
        core,
        app,
        holds,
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

/// The session the folder keeps for the next start, as it is written there.
#[derive(serde::Deserialize)]
pub(super) struct KeptSession {
    pub(super) access_token: String,
    pub(super) refresh_token: String,
    #[serde(
        rename = "access_expires_at_ms",
        with = "jiff::fmt::serde::timestamp::millisecond::required"
    )]
    pub(super) access_expires_at: jiff::Timestamp,
}

pub(super) fn kept_session(data: &Path) -> KeptSession {
    let written = std::fs::read_to_string(data.join("session.json"))
        .expect("the file of the session is read");
    serde_json::from_str(&written).expect("a session is kept")
}

/// The session is gone from the folder; the cache of the account stays there for the next time it is in.
pub(super) fn only_the_cache_is_left(data: &Path) {
    assert!(!data.join("session.json").exists(), "the session is gone");
    let left: Vec<String> = std::fs::read_dir(data)
        .expect("the folder is there")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        left,
        [format!("spider-{ME}@{MAIN}.sqlite")],
        "the cache is all that is left"
    );
}
