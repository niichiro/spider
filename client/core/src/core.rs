use tokio::sync::mpsc::UnboundedSender;

use crate::model::{Conversation, Member, Message, Preference, SignInError, Workspace};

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub conversation_id: String,
    /// Oldest first; what is still on its way comes at the end.
    pub messages: Vec<Message>,
    pub has_older: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Oldest first.
    pub messages: Vec<Message>,
    pub has_older: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thread {
    pub root: Message,
    /// Oldest first.
    pub replies: Vec<Message>,
    pub has_older: bool,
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
    /// `active` sets the reaction; it does not toggle it.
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Connectivity(ConnectivityStatus),
    Workspaces(Vec<Workspace>),
    SignedIn {
        me: Member,
        workspace: String,
    },
    SignedOut,
    SignInFailed(SignInError),
    /// The whole list: it takes the place of whoever was known.
    MemberList(Vec<Member>),
    MemberUpdated(Member),
    /// The whole list: it takes the place of whatever was known.
    ConversationList(Vec<Conversation>),
    /// A chat as it stands now, one that is new included.
    ConversationUpdated(Conversation),
    ConversationRemoved(String),
    /// The chat as it stands: it takes the place of what was shown.
    ChatOpened(Box<Chat>),
    ChatChanged {
        upserted: Vec<Message>,
        removed: Vec<String>,
    },
    ChatPrepended(Box<Page>),
    ThreadOpened(Box<Thread>),
    ThreadChanged {
        upserted: Vec<Message>,
        removed: Vec<String>,
    },
    ThreadPrepended(Box<Page>),
    /// The core let go of the thread the UI shows: its root is no longer in the chat.
    ThreadClosed,
    /// Who is typing, as it stands now — not what changed.
    Typing {
        thread_root_id: Option<String>,
        members: Vec<Member>,
    },
    /// The core can go no further; the client has to be started again.
    CoreFailed(String),
}

pub const PAGE: usize = 30;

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
