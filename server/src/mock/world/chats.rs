//! The chats as the services ask for them: the workspaces, who is in
//! them, the chats a member has, and what a member makes of a chat.

use spider_proto::spider::v1::{
    Conversation, ConversationRemovedEvent, Member, Preference, Workspace, event_envelope::Event,
};

use super::{Chat, ChatKind, World, space_view};
use crate::auth::AuthContext;
use crate::error::Error;

impl World {
    pub fn list_workspaces(&self) -> Vec<Workspace> {
        self.spaces.iter().map(space_view).collect()
    }

    pub fn list_members(&self, context: &AuthContext) -> Result<Vec<Member>, Error> {
        self.require_space(context)?;
        Ok(self
            .members_of(&context.workspace_id)
            .into_iter()
            .cloned()
            .collect())
    }

    /// The chats the caller takes part in, as they see them.
    pub fn list_conversations(&self, context: &AuthContext) -> Result<Vec<Conversation>, Error> {
        self.require_space(context)?;
        Ok(self
            .chats
            .iter()
            .filter(|chat| Self::takes_part_in(chat, context))
            .map(|chat| self.conversation(chat, &context.user_id))
            .collect())
    }

    /// Whether the chat is one of the caller's: of the workspace they are in,
    /// and with them in it.
    pub(super) fn takes_part_in(chat: &Chat, context: &AuthContext) -> bool {
        chat.workspace_id == context.workspace_id && chat.member_ids.contains(&context.user_id)
    }

    /// The direct chat of the caller and `partner`, created on first use.
    pub fn open_direct(
        &mut self,
        context: &AuthContext,
        partner: &str,
    ) -> Result<Conversation, Error> {
        self.require_space(context)?;
        let me = context.user_id.as_str();
        let partner_known = self
            .members_of(&context.workspace_id)
            .iter()
            .any(|member| member.id == partner);
        if !partner_known || partner == me {
            return Err(Error::NotFound("member"));
        }
        let existing = self.chats.iter().position(|chat| {
            chat.workspace_id == context.workspace_id
                && chat.kind == ChatKind::Direct
                && chat.member_ids.len() == 2
                && chat.member_ids.iter().any(|id| id == me)
                && chat.member_ids.iter().any(|id| id == partner)
        });
        let chat_id = match existing {
            Some(index) => self.chats[index].id.clone(),
            None => {
                let mut pair = [me.to_owned(), partner.to_owned()];
                pair.sort();
                let id = format!("dm-{}-{}", pair[0], pair[1]);
                self.chats.push(Chat {
                    workspace_id: context.workspace_id.clone(),
                    id: id.clone(),
                    kind: ChatKind::Direct,
                    member_ids: pair.to_vec(),
                    ..Chat::default()
                });
                for member in pair {
                    self.tell_conversation(&id, &member);
                }
                id
            }
        };
        let chat = self
            .chat(&chat_id)
            .expect("a chat that was just found or made");
        Ok(self.conversation(chat, me))
    }

    pub fn set_preference(
        &mut self,
        context: &AuthContext,
        chat_id: &str,
        preference: Preference,
        value: bool,
    ) -> Result<Conversation, Error> {
        self.require_chat(chat_id, &context.user_id)?;
        let chat = self
            .chats
            .iter_mut()
            .find(|chat| chat.id == chat_id)
            .expect("a chat that was just checked");
        let list = match preference {
            Preference::Favorite => &mut chat.starred,
            Preference::Muted => &mut chat.muted,
            Preference::Unspecified => return Err(Error::InvalidArgument("unknown preference")),
        };
        let me = &context.user_id;
        match value {
            true => {
                if !list.contains(me) {
                    list.push(me.clone());
                }
            }
            false => list.retain(|id| id != me),
        }
        self.tell_conversation(chat_id, me);
        let chat = self.chat(chat_id).expect("a chat that was just changed");
        Ok(self.conversation(chat, me))
    }

    /// Takes the caller out of the chat. They are told it is gone from their
    /// chats, and whoever stays is told how the chat stands now. A chat of
    /// two is not left: left, it would be nobody's.
    pub fn leave(&mut self, context: &AuthContext, chat_id: &str) -> Result<(), Error> {
        let me = context.user_id.as_str();
        self.require_chat(chat_id, me)?;
        let chat = self
            .chats
            .iter_mut()
            .find(|chat| chat.id == chat_id)
            .expect("a chat that was just checked");
        if chat.kind != ChatKind::Channel {
            return Err(Error::InvalidArgument("a direct chat is not left"));
        }
        chat.member_ids.retain(|id| id != me);
        let staying = chat.member_ids.clone();
        for other in staying {
            self.tell_conversation(chat_id, &other);
        }
        self.publish(
            me,
            Event::ConversationRemoved(ConversationRemovedEvent {
                conversation_id: chat_id.to_owned(),
            }),
        );
        Ok(())
    }
}
