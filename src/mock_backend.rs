//! In-memory backend with enough seed data to exercise every screen.

mod seed;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use crate::backend::{Backend, SignInError};
use crate::mentions;
use crate::model::{
    Conversation, ConversationKind, Member, Message, Preference, Session, Timestamp, Workspace,
};

use seed::MAIN;

/// How many accounts the sign-in screen offers as one-tap suggestions.
const SIGN_IN_HINTS: usize = 3;

/// What one user has not read yet in one chat.
#[derive(Clone, Copy, Default)]
struct Unread {
    messages: u32,
    mentions: u32,
}

impl Unread {
    const fn new(messages: u32, mentions: u32) -> Self {
        Self { messages, mentions }
    }
}

#[derive(Default)]
struct Chat {
    workspace_id: String,
    id: String,
    kind: ConversationKind,
    name: String,
    topic: String,
    /// The other participant of a direct chat.
    partner_id: Option<String>,
    member_ids: Vec<String>,
    is_private: bool,
    /// The users who starred, or muted, the chat.
    starred: Vec<String>,
    muted: Vec<String>,
    unread: HashMap<String, Unread>,
}

impl Chat {
    fn has_member(&self, user_id: &str) -> bool {
        self.member_ids.iter().any(|id| id == user_id)
    }
}

pub struct MockBackend {
    workspaces: Vec<Workspace>,
    members: Vec<Member>,
    chats: Vec<Chat>,
    messages: Vec<Message>,
    next_message_id: usize,
    /// (user, workspace) → the chat they were in last.
    last_opened: HashMap<(String, String), String>,
}

impl Default for MockBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MockBackend {
    pub fn new() -> Self {
        let messages = seed::history(Timestamp::now());
        let next_message_id = messages.len() + 1;
        Self {
            workspaces: seed::workspaces(),
            members: seed::members(),
            chats: seed::chats(),
            messages,
            next_message_id,
            last_opened: seed::last_opened(),
        }
    }

    fn workspace(&self, id: &str) -> Option<&Workspace> {
        self.workspaces.iter().find(|workspace| workspace.id == id)
    }

    fn chat_mut(&mut self, id: &str) -> Option<&mut Chat> {
        self.chats.iter_mut().find(|chat| chat.id == id)
    }

    fn present_chat(&self, chat: &Chat, user_id: &str) -> Conversation {
        // A direct chat is named after the other person and described by what they do.
        let partner = match chat.kind {
            ConversationKind::Direct => chat.partner_id.as_deref().and_then(|id| self.member(id)),
            ConversationKind::Channel => None,
        };
        Conversation {
            id: chat.id.clone(),
            kind: chat.kind,
            name: partner
                .as_ref()
                .map_or_else(|| chat.name.clone(), |partner| partner.full_name.clone()),
            topic: partner
                .as_ref()
                .map_or_else(|| chat.topic.clone(), |partner| partner.title.clone()),
            partner_id: chat.partner_id.clone(),
            member_ids: chat.member_ids.clone(),
            is_private: chat.is_private,
            favorite: chat.starred.iter().any(|id| id == user_id),
            muted: chat.muted.iter().any(|id| id == user_id),
            unread: chat.unread.get(user_id).map_or(0, |unread| unread.messages),
            mentions: chat.unread.get(user_id).map_or(0, |unread| unread.mentions),
        }
    }

    /// A new message is unread for everyone else in the chat, and counts as a
    /// mention for those it names. A reply only mentions.
    fn mark_unread(&mut self, message: &Message) {
        let mentioned: Vec<&str> = self
            .members
            .iter()
            .filter(|member| {
                mentions::ranges(&message.text, &member.name)
                    .next()
                    .is_some()
            })
            .map(|member| member.id.as_str())
            .collect();
        let is_reply = message.thread_root_id.is_some();
        let Some(chat) = self
            .chats
            .iter_mut()
            .find(|chat| chat.id == message.conversation_id)
        else {
            return;
        };
        for user_id in chat
            .member_ids
            .iter()
            .filter(|id| id.as_str() != message.author_id)
        {
            let unread = chat.unread.entry(user_id.clone()).or_default();
            unread.messages += u32::from(!is_reply);
            unread.mentions += u32::from(mentioned.contains(&user_id.as_str()));
        }
    }
}

impl Backend for MockBackend {
    fn workspaces(&self) -> Vec<Workspace> {
        self.workspaces.clone()
    }

    fn sign_in(&self, workspace_id: &str, email: &str) -> Result<Session, SignInError> {
        let email = email.trim();
        let workspace = self
            .workspace(workspace_id)
            .ok_or_else(|| SignInError::UnknownWorkspace(workspace_id.into()))?;
        if !is_email(email) {
            return Err(SignInError::InvalidEmail(email.into()));
        }
        // The access scope of a workspace is who belongs to it.
        let member = workspace
            .member_ids
            .iter()
            .filter_map(|id| self.member(id))
            .find(|member| member.email.eq_ignore_ascii_case(email));
        let Some(member) = member else {
            return Err(SignInError::NotMember {
                email: email.into(),
                workspace: workspace.name.clone(),
            });
        };
        Ok(Session {
            user_id: member.id.clone(),
            workspace_id: workspace.id.clone(),
            resume_at: self
                .last_opened
                .get(&(member.id, workspace.id.clone()))
                .cloned(),
        })
    }

    fn sign_in_hints(&self) -> Vec<String> {
        self.members(MAIN)
            .into_iter()
            .take(SIGN_IN_HINTS)
            .map(|member| member.email)
            .collect()
    }

    fn member(&self, id: &str) -> Option<Member> {
        self.members.iter().find(|member| member.id == id).cloned()
    }

    fn members(&self, workspace_id: &str) -> Vec<Member> {
        self.workspace(workspace_id)
            .into_iter()
            .flat_map(|workspace| &workspace.member_ids)
            .filter_map(|id| self.member(id))
            .collect()
    }

    fn mention_candidates(&self, conversation_id: &str) -> Vec<Member> {
        self.chats
            .iter()
            .filter(|chat| chat.id == conversation_id && chat.kind == ConversationKind::Channel)
            .flat_map(|chat| &chat.member_ids)
            .filter_map(|id| self.member(id))
            .collect()
    }

    fn conversations(&self, workspace_id: &str, user_id: &str) -> Vec<Conversation> {
        let mut list: Vec<Conversation> = self
            .chats
            .iter()
            .filter(|chat| chat.workspace_id == workspace_id && chat.has_member(user_id))
            .map(|chat| self.present_chat(chat, user_id))
            .collect();
        list.sort_by_key(|conversation| conversation.name.to_lowercase());
        list
    }

    fn mark_read(&mut self, user_id: &str, conversation_id: &str) {
        let Some(chat) = self.chat_mut(conversation_id) else {
            return;
        };
        chat.unread.remove(user_id);
        let key = (user_id.to_string(), chat.workspace_id.clone());
        self.last_opened.insert(key, conversation_id.to_string());
    }

    fn history(&self, conversation_id: &str) -> Vec<Message> {
        let mut history: Vec<Message> = self
            .messages
            .iter()
            .filter(|message| message.conversation_id == conversation_id)
            .cloned()
            .collect();
        history.sort_by_key(|message| message.at);
        history
    }

    fn thread(&self, root_id: &str) -> Vec<Message> {
        let mut replies: Vec<Message> = self
            .messages
            .iter()
            .filter(|message| message.thread_root_id.as_deref() == Some(root_id))
            .cloned()
            .collect();
        replies.sort_by_key(|message| message.at);
        replies
    }

    fn message(&self, id: &str) -> Option<Message> {
        self.messages
            .iter()
            .find(|message| message.id == id)
            .cloned()
    }

    fn send(
        &mut self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        author_id: &str,
        text: String,
    ) -> Message {
        let message = Message {
            id: format!("m{}", self.next_message_id),
            conversation_id: conversation_id.into(),
            thread_root_id: thread_root_id.map(Into::into),
            author_id: author_id.into(),
            at: Timestamp::now(),
            text,
            edited: false,
            reactions: Vec::new(),
        };
        self.next_message_id += 1;
        self.mark_unread(&message);
        self.messages.push(message.clone());
        message
    }

    fn toggle_reaction(&mut self, message_id: &str, emoji: &str, user_id: &str) -> Option<Message> {
        let message = self
            .messages
            .iter_mut()
            .find(|message| message.id == message_id)?;
        message.toggle_reaction(emoji, user_id);
        Some(message.clone())
    }

    fn set_preference(
        &mut self,
        user_id: &str,
        conversation_id: &str,
        preference: Preference,
        value: bool,
    ) {
        let Some(chat) = self.chat_mut(conversation_id) else {
            return;
        };
        let users = match preference {
            Preference::Favorite => &mut chat.starred,
            Preference::Muted => &mut chat.muted,
        };
        users.retain(|id| id != user_id);
        if value {
            users.push(user_id.into());
        }
    }

    fn open_direct(&mut self, workspace_id: &str, user_id: &str, partner_id: &str) -> Conversation {
        let index = match self
            .chats
            .iter()
            .position(|chat| is_direct_pair(chat, user_id, partner_id))
        {
            Some(index) => index,
            None => {
                self.chats.push(Chat {
                    workspace_id: workspace_id.into(),
                    id: format!("dm-{user_id}-{partner_id}"),
                    kind: ConversationKind::Direct,
                    partner_id: Some(partner_id.into()),
                    member_ids: vec![user_id.into(), partner_id.into()],
                    ..Default::default()
                });
                self.chats.len() - 1
            }
        };
        self.present_chat(&self.chats[index], user_id)
    }
}

/// A direct chat between the two users.
fn is_direct_pair(chat: &Chat, user_id: &str, partner_id: &str) -> bool {
    chat.kind == ConversationKind::Direct && chat.has_member(user_id) && chat.has_member(partner_id)
}

fn is_email(address: &str) -> bool {
    address.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
    }) && !address.chars().any(char::is_whitespace)
}
