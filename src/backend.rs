//! What the client needs from a server. `MockBackend` implements it in memory
//! until the real one exists.

use std::fmt;

use crate::model::{Conversation, Member, Message, Preference, Session, Workspace};

#[derive(Debug, PartialEq)]
pub enum SignInError {
    /// The address is well-formed, but it is not in the access scope of the workspace.
    NotMember {
        email: String,
        workspace: String,
    },
    UnknownWorkspace(String),
    InvalidEmail(String),
}

pub trait Backend {
    fn workspaces(&self) -> Vec<Workspace>;

    /// Checks the address against the access scope of the workspace and opens
    /// a session for the member it belongs to.
    fn sign_in(&self, workspace_id: &str, email: &str) -> Result<Session, SignInError>;

    /// Addresses the sign-in screen may offer as one-tap suggestions; empty on
    /// a real backend.
    fn sign_in_hints(&self) -> Vec<String>;

    fn member(&self, id: &str) -> Option<Member>;

    fn members(&self, workspace_id: &str) -> Vec<Member>;

    /// The chats `user_id` takes part in inside the workspace, with the unread
    /// counts and preferences of that user filled in.
    fn conversations(&self, workspace_id: &str, user_id: &str) -> Vec<Conversation>;

    /// Reading a chat is also where the next session resumes.
    fn mark_read(&mut self, user_id: &str, conversation_id: &str);

    /// Every message of the chat, thread replies included, oldest first.
    fn history(&self, conversation_id: &str) -> Vec<Message>;

    /// The replies of a thread, oldest first.
    fn thread(&self, root_id: &str) -> Vec<Message>;

    fn message(&self, id: &str) -> Option<Message>;

    /// Posts `text` as `author_id`, in the chat or as a reply in the thread
    /// hanging on `thread_root_id`.
    fn send(
        &mut self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        author_id: &str,
        text: String,
    ) -> Message;

    /// Returns the message as it stands afterwards, or `None` when there is no
    /// such message.
    fn toggle_reaction(&mut self, message_id: &str, emoji: &str, user_id: &str) -> Option<Message>;

    fn set_preference(
        &mut self,
        user_id: &str,
        conversation_id: &str,
        preference: Preference,
        value: bool,
    );

    /// The direct chat of the two members, created on first use.
    fn open_direct(&mut self, workspace_id: &str, user_id: &str, partner_id: &str) -> Conversation;
}

impl fmt::Display for SignInError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotMember { email, workspace } => {
                write!(f, "{email} is not a member of {workspace}")
            }
            Self::UnknownWorkspace(id) => write!(f, "unknown workspace {id}"),
            Self::InvalidEmail(email) => write!(f, "invalid email {email}"),
        }
    }
}

impl std::error::Error for SignInError {}
