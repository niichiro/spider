//! The ports of the core's logic: what it needs from the world around it
//! and what the UI may ask of it, said in the words of
//! [`model`](crate::model). The logic depends on these and on nothing else
//! from the outside; what stands behind them is the adapters' to say —
//! `api/` for the server, `store/` for the cache.
//!
//! ```text
//! client/src ──► Core ◄── engine ──► Remote ──► api/ (gRPC)
//!                 ▲          └─────► Cache  ──► store/ (SQLite)
//!                 └── tell(Change)
//! ```

use std::future::Future;
use std::path::Path;

use jiff::Timestamp;
use spider_proto::spider::v1::EventEnvelope;
use tokio_stream::Stream;

use crate::error::{Behind, Error};
use crate::model::{Conversation, Member, Message, Preference, Presence, SignInError, Workspace};

// ---- the UI ----

/// The core as the UI holds it: it is asked, and never waited for. What
/// comes of the asking is told of, from the thread of the core.
pub trait Core {
    /// Asks of the core, and does not wait. A core that is gone is asked in
    /// vain; one that could not go on said so, as [`Change::Failed`].
    fn ask(&self, command: Command);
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

    pub(crate) fn expose(&self) -> &str {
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

// ---- the server ----

/// Why the server turned a call down. It is what the client may tell apart,
/// and part of the contract with the server.
pub use spider_proto::spider::v1::Reason;

/// What spoiled a call.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    /// The server was not reached, or did not answer in time.
    #[error("the server was not reached: {0}")]
    Unreachable(#[source] Behind),
    /// The server answered, and turned the call down: for `reason`, when it
    /// says so; `transient` when it is worth asking again later.
    #[error("the server turned the call down: {told}")]
    TurnedDown {
        reason: Option<Reason>,
        transient: bool,
        told: String,
    },
    /// The server answered, but not with what the answer is made of.
    #[error("the answer is not whole: {0}")]
    Incomplete(&'static str),
    /// The server would not keep the session alive.
    #[error("the session is over")]
    SessionOver,
}

impl Failure {
    /// Whether nothing answered: the server was not reached, or did not
    /// answer in time.
    pub fn not_reached(&self) -> bool {
        matches!(self, Self::Unreachable(_))
    }

    /// Why the server turned the call down; `None` when the server was not
    /// reached, or does not say.
    pub fn reason(&self) -> Option<Reason> {
        match self {
            Self::TurnedDown { reason, .. } => *reason,
            _ => None,
        }
    }

    /// Whether the same call may be tried again later. What the server
    /// turned down for good is not.
    pub fn transient(&self) -> bool {
        match self {
            Self::Unreachable(_) => true,
            Self::TurnedDown { transient, .. } => *transient,
            Self::Incomplete(_) | Self::SessionOver => false,
        }
    }

    /// Whether nothing can be called any more under this session.
    pub fn session_over(&self) -> bool {
        matches!(self, Self::SessionOver)
    }
}

/// A pair of tokens as the server gives it: what opens the calls, and what
/// they are traded in for before the first one dies.
pub(crate) struct Tokens {
    pub access_token: String,
    /// When the access token dies.
    pub access_expires_at: Timestamp,
    pub refresh_token: String,
}

/// What a sign-in gives: the tokens, and who and where the member is.
pub(crate) struct LetIn {
    pub tokens: Tokens,
    pub me: Member,
    pub workspace: Workspace,
}

/// What asking for a page brought: the messages, oldest first, and whether
/// more wait before them; of a thread's replies, with the root as the server
/// has it now.
#[derive(Debug)]
pub(crate) struct Brought {
    pub messages: Vec<Message>,
    pub has_older: bool,
    pub root: Option<Message>,
}

/// The server as the core needs it. A call of the session carries its access
/// token; what only spoiled the call is a [`Failure`]. The events come as
/// the contract has them.
pub(crate) trait Remote: Send + Sync + 'static {
    // ---- without a session ----

    /// The spaces to choose from on the sign-in screen.
    async fn spaces(&self) -> Result<Vec<Workspace>, Failure>;

    /// Lets the member in.
    async fn sign_in(
        &self,
        workspace_id: &str,
        email: &str,
        password: &str,
    ) -> Result<LetIn, Failure>;

    /// Trades a refresh token in for a new pair; the old pair is dead from
    /// then on.
    async fn refresh(&self, refresh_token: &str) -> Result<Tokens, Failure>;

    // ---- of the session ----

    /// Ends the session the token belongs to.
    async fn sign_out(&self, token: &str) -> Result<(), Failure>;

    /// Everything that happens to the member from `after_seq` on, in order,
    /// until the server ends it. It is the one call awaited in a task of its
    /// own, so its future is said here to be `Send`: of an `async fn` that is
    /// known only behind a server of flesh.
    fn events(
        &self,
        token: &str,
        after_seq: u64,
    ) -> impl Future<
        Output = Result<impl Stream<Item = Result<EventEnvelope, Failure>> + Send, Failure>,
    > + Send;

    /// Sends what the member wrote, under the message's id; gives what the
    /// server made of it.
    async fn send(&self, token: &str, message: &Message) -> Result<Message, Failure>;

    /// Asks for up to `limit` messages of the chat's log before the one at
    /// `before`, oldest first.
    async fn log(
        &self,
        token: &str,
        conversation_id: &str,
        before: u64,
        limit: u32,
    ) -> Result<Brought, Failure>;

    /// Asks for up to `limit` replies of the thread before the one at
    /// `before`, oldest first.
    async fn replies(
        &self,
        token: &str,
        root_id: &str,
        before: u64,
        limit: u32,
    ) -> Result<Brought, Failure>;

    /// Sets, not toggles: whether the member reacts with the emoji.
    async fn react(&self, token: &str, on: &str, emoji: &str, active: bool) -> Result<(), Failure>;

    /// Tells the others that the member is typing in the place, or stopped;
    /// nothing is stored.
    async fn typing(
        &self,
        token: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        typing: bool,
    ) -> Result<(), Failure>;

    /// Sets whether the chat is favorite or muted; gives the chat as the
    /// server has it from then on.
    async fn preference(
        &self,
        token: &str,
        conversation_id: &str,
        preference: Preference,
        value: bool,
    ) -> Result<Conversation, Failure>;

    /// The direct chat of the member and the other one, made on first use.
    async fn direct(&self, token: &str, partner_id: &str) -> Result<Conversation, Failure>;

    /// Moves the member's read mark forward; it never moves back.
    async fn read(
        &self,
        token: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        up_to_seq: u64,
    ) -> Result<(), Failure>;
}

// ---- the cache ----

/// Whose cache it is, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Account {
    pub user_id: String,
    pub workspace_id: String,
    /// As the sign-in screen lists it; shown in the title bar.
    pub workspace_name: String,
    /// The last position of the member's event stream that is in the cache.
    pub stream_seq: u64,
    /// The chat the UI had open.
    pub open_conversation_id: Option<String>,
}

/// The cache of an account: what the core keeps of the workspace on this
/// device. Nothing of how it is kept is here. Every method is whole in
/// itself, and [`together`](Cache::together) makes several of them one.
pub(crate) trait Cache {
    // ---- the cache itself ----

    /// Opens the cache of an account where `path` is, making its tables if
    /// there are none, and leaves no chat in it with more than the last page
    /// of its log.
    fn open(path: &Path, user_id: &str, workspace_id: &str) -> Result<Self, Error>
    where
        Self: Sized;

    // ---- the account ----

    fn account(&self) -> Result<Account, Error>;

    /// Notes that everything up to `seq` of the stream is in the cache.
    fn set_stream_seq(&self, seq: u64) -> Result<(), Error>;

    /// Notes the chat the UI has open, or that it has none.
    fn set_open(&self, conversation_id: Option<&str>) -> Result<(), Error>;

    fn set_workspace_name(&self, name: &str) -> Result<(), Error>;

    // ---- the chats ----

    /// Every chat, in the order the server lists them.
    fn conversations(&self) -> Result<Vec<Conversation>, Error>;

    fn conversation(&self, id: &str) -> Result<Option<Conversation>, Error>;

    /// Puts the chat there as the server has it now, its members included;
    /// what the cache holds of its log is not the server's to say and stays
    /// as it is.
    fn keep_conversation(&self, conversation: &Conversation) -> Result<(), Error>;

    /// Makes the chats what the server lists now; a chat that is no longer
    /// in the list is gone from the cache, with all it held.
    fn replace_conversations(&self, conversations: &[Conversation]) -> Result<(), Error>;

    fn remove_conversation(&self, id: &str) -> Result<(), Error>;

    /// Whether the newest page of the chat's log is in the cache. Of a chat
    /// the cache does not know nothing is there: it may be asked for before
    /// the stream lists it.
    fn log_loaded(&self, id: &str) -> Result<bool, Error>;

    /// Notes that the newest page of the chat's log is in the cache, and
    /// whether messages wait before it.
    fn set_log_window(&self, id: &str, has_older: bool) -> Result<(), Error>;

    /// Notes whether messages wait before what the cache holds of the
    /// chat's log.
    fn set_has_older(&self, id: &str, has_older: bool) -> Result<(), Error>;

    /// Forgets that anything of any chat's log is in the cache.
    fn unload_logs(&self) -> Result<(), Error>;

    // ---- the members ----

    /// Every member, in the order the server lists them.
    fn members(&self) -> Result<Vec<Member>, Error>;

    fn member(&self, id: &str) -> Result<Option<Member>, Error>;

    fn keep_member(&self, member: &Member) -> Result<(), Error>;

    /// Makes the members what the server lists now; whoever is no longer in
    /// the list is gone from the cache.
    fn replace_members(&self, members: &[Member]) -> Result<(), Error>;

    fn set_presence(&self, id: &str, presence: Presence) -> Result<(), Error>;

    // ---- the messages ----

    /// The log of the chat as far as the cache holds it: what the server
    /// took, oldest first, then what is still on its way; and whether
    /// messages wait before it.
    fn log(&self, conversation_id: &str) -> Result<(Vec<Message>, bool), Error>;

    /// The thread hanging on the message: its replies as far as the cache
    /// holds them, oldest first; `None` when the root is not in the cache.
    fn replies(&self, root_id: &str) -> Result<Option<(Vec<Message>, bool)>, Error>;

    fn message(&self, id: &str) -> Result<Option<Message>, Error>;

    /// Puts the message there as given, in the place of what was there
    /// under its id. How much of a thread is cached is not the message's to
    /// say and stays as it is.
    fn keep_message(&self, message: &Message) -> Result<(), Error>;

    /// What the server made of a message that was on its way: the one that
    /// waited under `sent_as` goes, this one takes its place. Tells which
    /// one that was, for the UI to let go of it; `None` when nothing
    /// waited: the stream brought a message the call had already brought.
    fn accept(&self, message: &Message, sent_as: &str) -> Result<Option<String>, Error>;

    /// The next message to send: the oldest that is on its way and was not
    /// refused.
    fn next_to_send(&self) -> Result<Option<Message>, Error>;

    /// The server would not take the message, or would after all; `false`
    /// when the server took it already.
    fn set_failed(&self, id: &str, failed: bool) -> Result<bool, Error>;

    /// Takes back a message that is still on its way; `false` when the
    /// server took it already.
    fn take_back(&self, id: &str) -> Result<bool, Error>;

    /// Notes that the author took their text back.
    fn set_deleted(&self, id: &str) -> Result<bool, Error>;

    /// Sets whether `member` reacts with `emoji`; `false` when the message
    /// is not in the cache.
    fn react(&self, id: &str, emoji: &str, member: &str, active: bool) -> Result<bool, Error>;

    /// The position of the oldest message the cache holds there: where a
    /// page of older ones ends.
    fn oldest(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
    ) -> Result<Option<u64>, Error>;

    /// The position of the newest message the cache holds there.
    fn newest(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
    ) -> Result<Option<u64>, Error>;

    /// Takes what the server sent out of the log of the chat, as is done
    /// before its newest page is put in; what is still on its way stays.
    fn clear_log(&self, conversation_id: &str) -> Result<(), Error>;

    /// Takes what the server sent out of the thread, as is done before its
    /// newest page of replies is put in.
    fn clear_replies(&self, root_id: &str) -> Result<(), Error>;

    /// Whether the newest page of the thread's replies is in the cache.
    fn replies_loaded(&self, root_id: &str) -> Result<bool, Error>;

    /// Notes that the newest page of the thread's replies is in the cache.
    fn set_replies_loaded(&self, root_id: &str) -> Result<(), Error>;

    /// What the member's own messages are in the chat, or in the thread:
    /// the ones whose fate the marks of the others decide.
    fn own_in(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        me: &str,
    ) -> Result<Vec<String>, Error>;

    /// Notes whether replies wait before the ones the cache holds.
    fn set_has_older_replies(&self, root_id: &str, has_older: bool) -> Result<(), Error>;

    /// Takes every message the server sent out of the cache: what is kept
    /// is no longer known to be whole, and the server will be asked again.
    /// What is still on its way is the user's and stays.
    fn forget_taken(&self) -> Result<(), Error>;

    // ---- the marks ----

    /// Moves a member's mark forward; a mark never moves back. Of a chat the
    /// cache does not keep nothing is kept: the mark belongs to the chat.
    fn keep_mark(
        &self,
        conversation_id: &str,
        thread_root_id: &str,
        member_id: &str,
        up_to_seq: u64,
    ) -> Result<(), Error>;

    /// Forgets every mark: what the server gives whole takes its place.
    fn forget_marks(&self) -> Result<(), Error>;

    // ---- one or none ----

    /// Does all of `work` against the cache, or none of it.
    fn together<R>(
        &mut self,
        work: impl FnOnce(&dyn Cache) -> Result<R, Error>,
    ) -> Result<R, Error>
    where
        Self: Sized;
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
