use tokio::sync::mpsc::UnboundedSender;

use crate::model::{Preference, SignInError};
use crate::presenter::{ConversationRow, MemberRow, MessageRow, WorkspaceRow};

/// Asked without waiting; what comes of it is told over `tell`, from the thread of the core.
pub trait Core {
    fn ask(&self, command: Command);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectivityStatus {
    Offline,
    Connecting,
    Online,
}

/// Its `Debug` shows nothing of it.
#[derive(Clone, PartialEq, Eq)]
pub struct Password(String);

impl Password {
    pub fn new(text: String) -> Self {
        Self(text)
    }

    pub(crate) fn reveal(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("…")
    }
}

/// `thread_root_id` names the thread beside the open chat; `None` is the chat itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    SignIn {
        workspace_id: String,
        email: String,
        password: Password,
    },
    SignOut,
    OpenConversation {
        id: String,
    },
    ShowThread {
        root_id: String,
    },
    HideThread,
    LoadOlder,
    LoadOlderReplies,
    /// The text as the composer shows it: mentions by name.
    Send {
        conversation_id: String,
        thread_root_id: Option<String>,
        text: String,
    },
    Retry {
        message_id: String,
    },
    Discard {
        message_id: String,
    },
    /// Puts the member's reaction on a message that is shown, or takes it off.
    ToggleReaction {
        message_id: String,
        emoji: String,
    },
    TogglePreference {
        conversation_id: String,
        preference: Preference,
    },
    OpenDirect {
        partner_id: String,
    },
    /// Whether the end of the chat, or of the thread, is on screen: what lands there is read.
    Reading {
        thread_root_id: Option<String>,
        reading: bool,
    },
    Typing {
        thread_root_id: Option<String>,
        typing: bool,
    },
}

/// What to do with one row of a list the UI shows. `at` counts in the list as
/// it stands once the operations before it are applied: in one vector the
/// removals come first, from the last row up, then the rest, from the first row down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowOp<T> {
    Insert { at: usize, row: T },
    Set { at: usize, row: T },
    Remove { at: usize },
}

/// What the core tells the UI. Every row is ready to be shown as it is: the
/// UI puts it where the change says and decides nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Connectivity(ConnectivityStatus),
    Workspaces(Vec<WorkspaceRow>),
    SignedIn {
        me: MemberRow,
        workspace: String,
    },
    SignedOut,
    /// `text` is what the sign-in screen says of `reason`.
    SignInFailed {
        reason: SignInError,
        text: String,
    },
    /// The member as the server tells of them now.
    Me(MemberRow),
    /// Everybody of the workspace, in the order the server lists them.
    Members(Vec<RowOp<MemberRow>>),
    Channels(Vec<RowOp<ConversationRow>>),
    Directs(Vec<RowOp<ConversationRow>>),
    Favorites(Vec<RowOp<ConversationRow>>),
    /// The chat that is open, as its header shows it.
    ActiveConversation(ConversationRow),
    /// Who a `@` can address in the open chat, in the order the server lists them.
    MentionCandidates(Vec<MemberRow>),
    /// The open chat as the core holds it — another chat than before, or loaded
    /// anew. Of another chat the operations are counted from an empty list; of
    /// the chat that is open already, on top of what is shown.
    ChatOpened {
        conversation_id: String,
        ops: Vec<RowOp<MessageRow>>,
        has_older: bool,
    },
    ChatChanged(Vec<RowOp<MessageRow>>),
    /// Rows older than what the open chat shows, put before them.
    ChatPrepended {
        ops: Vec<RowOp<MessageRow>>,
        has_older: bool,
    },
    /// The chat that was open is open no more, and nothing took its place.
    ChatClosed,
    /// The thread beside the open chat as the core holds it — another thread
    /// than before, or loaded anew; counted as [`Change::ChatOpened`] is.
    ThreadOpened {
        root: MessageRow,
        ops: Vec<RowOp<MessageRow>>,
        has_older: bool,
    },
    ThreadChanged {
        /// Set when the root stands differently now.
        root: Option<MessageRow>,
        ops: Vec<RowOp<MessageRow>>,
    },
    ThreadPrepended {
        ops: Vec<RowOp<MessageRow>>,
        has_older: bool,
    },
    /// What was shown of the thread goes: it was closed, another thread took
    /// its place, or the chat moved on.
    ThreadClosed,
    /// Who is typing, as it stands now: the line to show, empty when nobody is.
    Typing {
        thread_root_id: Option<String>,
        line: String,
    },
    /// The core can go no further; the client has to be started again.
    CoreFailed(String),
}

pub(crate) const PAGE: usize = 30;

pub(crate) struct ToCore {
    pub(crate) commands: UnboundedSender<Command>,
}

impl Core for ToCore {
    fn ask(&self, command: Command) {
        let _ = self.commands.send(command);
    }
}

pub(crate) type Tell<'a> = &'a (dyn Fn(Change) + Sync);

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
