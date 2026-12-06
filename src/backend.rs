//! What the client needs from a server. `MockBackend` implements it in memory
//! until the real one exists.

use crate::model::{Conversation, Member, Message, Preference, Session, Workspace};

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum SignInError {
    /// The address is well-formed, but it is not in the access scope of the workspace.
    #[error("{email} is not a member of {workspace}")]
    NotMember { email: String, workspace: String },
    #[error("unknown workspace {0}")]
    UnknownWorkspace(String),
    #[error("invalid email {0}")]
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

    /// The members that `@` can address in the chat, in the order the client
    /// offers them. Empty where there is nobody to choose, as in a direct chat.
    fn mention_candidates(&self, conversation_id: &str) -> Vec<Member>;

    /// The chats `user_id` takes part in inside the workspace, with the unread
    /// counts and preferences of that user filled in.
    fn conversations(&self, workspace_id: &str, user_id: &str) -> Vec<Conversation>;

    /// Reading a chat is also where the next session resumes.
    fn mark_read(&mut self, user_id: &str, conversation_id: &str);

    /// Reading a thread leaves the rest of the chat as it was.
    fn mark_thread_read(&mut self, user_id: &str, root_id: &str);

    /// Gives the server time: what was sent is delivered, read and answered.
    /// The client calls it as long as it is open.
    fn sync(&mut self);

    /// Who is typing in the chat, or in the thread, other than `user_id`.
    fn typing(
        &self,
        user_id: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
    ) -> Vec<Member>;

    /// Tells the others whether `user_id` is typing there.
    fn set_typing(
        &mut self,
        user_id: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        typing: bool,
    );

    /// Every message of the chat, thread replies included, oldest first, with
    /// who has read each one filled in.
    fn history(&self, conversation_id: &str) -> Vec<Message>;

    /// The replies of a thread, oldest first.
    fn thread(&self, root_id: &str) -> Vec<Message>;

    fn message(&self, id: &str) -> Option<Message>;

    /// The replies of the thread that `user_id` has not read. Only who takes
    /// part in the thread gets its new replies counted.
    fn unread_replies(&self, user_id: &str, root_id: &str) -> u32;

    /// Posts `text` as `author_id`, in the chat or as a reply in the thread
    /// hanging on `thread_root_id`. What comes back is still on its way:
    /// `delivered_at` is `None` until the server takes the message.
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
