//! What the client needs from a server. `MockBackend` implements it in memory
//! until the real one exists.

use crate::model::{Conversation, Member, Message, Session, Workspace};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignInError {
    /// The address is fine, but the access scope of the workspace kept on the
    /// backend does not contain it.
    NotMember {
        email: String,
        workspace: String,
    },
    UnknownWorkspace(String),
    InvalidEmail(String),
}

pub trait Backend {
    /// Spaces that can be picked on the sign-in screen.
    fn workspaces(&self) -> Vec<Workspace>;

    /// Checks the address against the access scope of the workspace and opens
    /// a session for the member it belongs to.
    fn sign_in(&self, workspace_id: &str, email: &str) -> Result<Session, SignInError>;

    /// Addresses the sign-in screen may offer as one-tap suggestions. A real
    /// backend returns an empty list.
    fn sign_in_hints(&self) -> Vec<String>;

    fn member(&self, id: &str) -> Option<Member>;

    fn members(&self, workspace_id: &str) -> Vec<Member>;

    /// Chats `user_id` takes part in inside the workspace, with the unread
    /// counts and preferences of that user filled in.
    fn conversations(&self, workspace_id: &str, user_id: &str) -> Vec<Conversation>;

    fn mark_read(&mut self, user_id: &str, conversation_id: &str);

    /// Every message of the chat, thread replies included, oldest first.
    fn history(&self, conversation_id: &str) -> Vec<Message>;

    /// Replies of a thread, oldest first.
    fn thread(&self, root_id: &str) -> Vec<Message>;

    fn message(&self, id: &str) -> Option<Message>;

    /// Posts `text` as `author_id`, either in the channel or as a reply in the
    /// thread hanging on `thread_root_id`.
    fn send(
        &mut self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        author_id: &str,
        text: String,
    ) -> Message;

    /// Adds the user to the reaction, or takes them off when they are on it.
    fn toggle_reaction(
        &mut self,
        message_id: &str,
        emoji: &str,
        label: &str,
        user_id: &str,
    ) -> Option<Message>;

    fn set_favorite(&mut self, user_id: &str, conversation_id: &str, favorite: bool);

    fn set_muted(&mut self, user_id: &str, conversation_id: &str, muted: bool);

    /// The direct chat of the two members, created on first use.
    fn open_direct(&mut self, user_id: &str, partner_id: &str) -> Conversation;
}

impl std::fmt::Display for SignInError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotMember { email, workspace } => {
                write!(f, "{email} is not a member of {workspace}")
            }
            Self::UnknownWorkspace(id) => write!(f, "unknown workspace {id}"),
            Self::InvalidEmail(email) => write!(f, "invalid email {email}"),
        }
    }
}
