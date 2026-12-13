//! The messages: what is posted, how far it was read, and what is done
//! to it — edited, deleted, reacted to, answered.

use spider_proto::spider::v1::{
    Member, Message, MessageDeletedEvent, MessageNewEvent, MessageUpdatedEvent, Reaction,
    ReactionSetEvent, ReadReceiptEvent, TypingEvent, event_envelope::Event,
};

use super::{
    ANSWERS, Answer, Chat, ChatKind, DEFAULT_PAGE, MAX_PAGE, Millis, Play, World, answer_thread,
    join, mentioned_by, now,
};
use crate::auth::AuthContext;
use crate::error::Error;

impl World {
    /// Moves a read cursor forward; it never moves back. Reading shows on the
    /// messages of everybody else.
    pub fn mark_read(
        &mut self,
        member: &str,
        chat_id: &str,
        thread_root_id: &str,
        up_to: u64,
    ) -> Result<(), Error> {
        self.require_chat(chat_id, member)?;
        let in_thread = !thread_root_id.is_empty();
        if in_thread {
            self.check_thread(chat_id, thread_root_id)?;
        }
        let place = match in_thread {
            false => "",
            true => thread_root_id,
        };
        let up_to = up_to.min(self.newest_seq(chat_id, place));
        let (reads, key) = match in_thread {
            false => (&mut self.chat_reads, chat_id),
            true => (&mut self.thread_reads, thread_root_id),
        };
        let cursor = reads
            .entry((key.to_owned(), member.to_owned()))
            .or_insert(0);
        if up_to <= *cursor {
            return Ok(());
        }
        *cursor = up_to;

        let receipt = Event::ReadReceipt(ReadReceiptEvent {
            conversation_id: chat_id.to_owned(),
            thread_root_id: thread_root_id.to_owned(),
            member_id: member.to_owned(),
            up_to_seq: up_to,
        });
        self.tell_chat(chat_id, |_, _| Some(receipt.clone()));
        self.tell_conversation(chat_id, member);
        if in_thread {
            let message = self.presented(thread_root_id, member);
            if let Some(message) = message {
                self.publish(
                    member,
                    Event::MessageUpdated(MessageUpdatedEvent {
                        message: Some(message),
                    }),
                );
            }
        }
        Ok(())
    }

    /// Posts `text` as the caller. Repeating a call with the same
    /// `client_message_id` returns the message the first call made. Along with
    /// the message comes what the members who are not at the keyboard will do
    /// with it.
    pub fn send(
        &mut self,
        context: &AuthContext,
        chat_id: &str,
        thread_root_id: &str,
        client_message_id: &str,
        text: String,
    ) -> Result<(Message, Vec<Play>), Error> {
        let author = context.user_id.as_str();
        self.require_chat(chat_id, author)?;
        self.check_thread(chat_id, thread_root_id)?;
        if text.trim().is_empty() {
            return Err(Error::InvalidArgument("the text is empty"));
        }
        if !client_message_id.is_empty() {
            let existing = self
                .messages
                .iter()
                .find(|message| message.client_message_id == client_message_id)
                .map(|message| message.id.clone());
            if let Some(id) = existing {
                let message = self.message(&id).expect("a message that was just found");
                return Ok((self.view(message, author), Vec::new()));
            }
        }
        let (id, plays) = self.post(author, chat_id, thread_root_id, client_message_id, text);
        let message = self.message(&id).expect("a message that was just posted");
        Ok((self.view(message, author), plays))
    }

    /// Posts `text` as `member` on their own: what a member who is not at
    /// the keyboard answers with. Gives what that sets the others doing.
    pub fn answer(
        &mut self,
        member: &str,
        chat_id: &str,
        thread_root_id: &str,
        text: String,
    ) -> Result<Vec<Play>, Error> {
        self.require_chat(chat_id, member)?;
        self.check_thread(chat_id, thread_root_id)?;
        Ok(self.post(member, chat_id, thread_root_id, "", text).1)
    }

    /// Puts a message into the chat, or into its thread, and tells everybody.
    fn post(
        &mut self,
        author: &str,
        chat_id: &str,
        thread_root_id: &str,
        client_message_id: &str,
        text: String,
    ) -> (String, Vec<Play>) {
        let seq = self.last_seq.get(chat_id).copied().unwrap_or(0) + 1;
        self.last_seq.insert(chat_id.to_owned(), seq);
        self.next_message_number += 1;
        let id = format!("m{}", self.next_message_number);
        let chat = self
            .chat(chat_id)
            .cloned()
            .expect("a chat the author was checked against");
        let names: Vec<&Member> = chat
            .member_ids
            .iter()
            .filter_map(|member| self.member(member))
            .collect();
        let reply = !thread_root_id.is_empty();
        let root = match reply {
            false => id.clone(),
            true => thread_root_id.to_owned(),
        };
        let mut recipients = match reply {
            false => chat.member_ids.clone(),
            true => self.participants.get(&root).cloned().unwrap_or_default(),
        };
        recipients.retain(|member| member != author);
        recipients.sort();
        let mentions = mentioned_by(&text, &names);
        let created_ms = now();
        self.messages.push(Message {
            id: id.clone(),
            conversation_id: chat_id.to_owned(),
            thread_root_id: thread_root_id.to_owned(),
            author_id: author.to_owned(),
            seq,
            created_ms,
            text,
            mention_user_ids: mentions,
            client_message_id: client_message_id.to_owned(),
            ..Message::default()
        });
        self.recipients.insert(id.clone(), recipients.clone());
        join(&mut self.participants, &root, author);
        if reply {
            join(&mut self.repliers, &root, author);
            let repliers = self.repliers[&root].clone();
            if let Some(message) = self.messages.iter_mut().find(|message| message.id == root) {
                message.reply_count += 1;
                message.reply_author_ids = repliers;
                message.thread_last_reply_at_ms = created_ms;
            }
        }

        let new_id = id.clone();
        self.tell_chat(chat_id, move |world, viewer| {
            Some(Event::MessageNew(MessageNewEvent {
                message: world.presented(&new_id, viewer),
            }))
        });
        if reply {
            let root_id = root.clone();
            self.tell_chat(chat_id, move |world, viewer| {
                Some(Event::MessageUpdated(MessageUpdatedEvent {
                    message: world.presented(&root_id, viewer),
                }))
            });
        }
        let members = chat.member_ids.clone();
        for member in members.into_iter().filter(|member| member != author) {
            self.tell_conversation(chat_id, &member);
        }

        let message = self
            .messages
            .last()
            .cloned()
            .expect("a message that was just posted");
        let mut plays = Vec::new();
        for member in recipients
            .iter()
            .filter(|member| !self.humans.contains(*member))
        {
            let answer = match self.answered_by(&chat, &message, member) {
                false => None,
                true => {
                    let text = ANSWERS[self.answers_given % ANSWERS.len()].to_owned();
                    self.answers_given += 1;
                    Some(Answer {
                        thread_root_id: answer_thread(&chat, &message),
                        text,
                    })
                }
            };
            plays.push(Play {
                member: member.clone(),
                chat: chat_id.to_owned(),
                thread_root_id: thread_root_id.to_owned(),
                up_to_seq: seq,
                answer,
            });
        }
        (id, plays)
    }

    /// Whether the member answers the message. A direct chat is answered by
    /// the partner of whoever wrote; a channel is answered, in the thread of
    /// the message, by whoever the message addresses.
    fn answered_by(&self, chat: &Chat, message: &Message, member: &str) -> bool {
        if member == message.author_id {
            return false;
        }
        match chat.kind {
            ChatKind::Direct => chat.member_ids.iter().any(|other| other == member),
            ChatKind::Channel => message.mention_user_ids.iter().any(|id| id == member),
        }
    }

    /// Up to `limit` top-level messages before `before_seq`, oldest first;
    /// and whether there are more before them.
    pub fn list_messages(
        &self,
        viewer: &str,
        chat_id: &str,
        before_seq: u64,
        limit: usize,
    ) -> Result<(Vec<Message>, bool), Error> {
        self.require_chat(chat_id, viewer)?;
        let matching: Vec<&Message> = self
            .messages
            .iter()
            .filter(|message| {
                message.conversation_id == chat_id
                    && message.thread_root_id.is_empty()
                    && (before_seq == 0 || message.seq < before_seq)
            })
            .collect();
        Ok(self.page(viewer, matching, limit))
    }

    /// The thread root with up to `limit` replies before `before_seq`, oldest
    /// first; and whether there are more before them.
    pub fn list_replies(
        &self,
        viewer: &str,
        root_id: &str,
        before_seq: u64,
        limit: usize,
    ) -> Result<(Message, Vec<Message>, bool), Error> {
        let root = self.message(root_id).ok_or(Error::NotFound("message"))?;
        if !root.thread_root_id.is_empty() {
            return Err(Error::InvalidArgument("a reply starts no thread"));
        }
        self.require_chat(&root.conversation_id, viewer)?;
        let root = self.view(root, viewer);
        let matching: Vec<&Message> = self
            .messages
            .iter()
            .filter(|message| {
                message.thread_root_id == root_id && (before_seq == 0 || message.seq < before_seq)
            })
            .collect();
        let (replies, has_more) = self.page(viewer, matching, limit);
        Ok((root, replies, has_more))
    }

    fn page(&self, viewer: &str, matching: Vec<&Message>, limit: usize) -> (Vec<Message>, bool) {
        let limit = match limit {
            0 => DEFAULT_PAGE,
            limit => limit.min(MAX_PAGE),
        };
        let has_more = matching.len() > limit;
        let page = &matching[matching.len().saturating_sub(limit)..];
        let messages = page
            .iter()
            .map(|message| self.view(message, viewer))
            .collect();
        (messages, has_more)
    }

    pub fn edit_message(
        &mut self,
        context: &AuthContext,
        message_id: &str,
        text: String,
    ) -> Result<Message, Error> {
        if text.trim().is_empty() {
            return Err(Error::InvalidArgument("the text is empty"));
        }
        let message = self.message(message_id).ok_or(Error::NotFound("message"))?;
        let chat_id = message.conversation_id.clone();
        if message.author_id != context.user_id {
            return Err(Error::Forbidden);
        }
        let member_ids: Vec<String> = self
            .chat(&chat_id)
            .expect("the chat of a message that exists")
            .member_ids
            .clone();
        let names: Vec<&Member> = member_ids
            .iter()
            .filter_map(|member| self.member(member))
            .collect();
        let mentions = mentioned_by(&text, &names);
        let message = self
            .messages
            .iter_mut()
            .find(|message| message.id == message_id)
            .expect("a message that was just found");
        message.mention_user_ids = mentions;
        message.text = text;
        message.edited_ms = now();
        let id = message_id.to_owned();
        self.tell_chat(&chat_id, move |world, viewer| {
            Some(Event::MessageUpdated(MessageUpdatedEvent {
                message: world.presented(&id, viewer),
            }))
        });
        Ok(self
            .presented(message_id, &context.user_id)
            .expect("a message that was just edited"))
    }

    /// The text goes; the message keeps its place.
    pub fn delete_message(&mut self, context: &AuthContext, message_id: &str) -> Result<(), Error> {
        let message = self.message(message_id).ok_or(Error::NotFound("message"))?;
        if message.author_id != context.user_id {
            return Err(Error::Forbidden);
        }
        let deleted = MessageDeletedEvent {
            id: message_id.to_owned(),
            conversation_id: message.conversation_id.clone(),
            thread_root_id: message.thread_root_id.clone(),
            seq: message.seq,
        };
        let message = self
            .messages
            .iter_mut()
            .find(|message| message.id == message_id)
            .expect("a message that was just found");
        message.deleted = true;
        message.text.clear();
        message.mention_user_ids.clear();
        message.reactions.clear();
        let chat_id = deleted.conversation_id.clone();
        self.tell_chat(&chat_id, move |_, _| {
            Some(Event::MessageDeleted(deleted.clone()))
        });
        Ok(())
    }

    /// Sets, not toggles: whether the caller reacts with `emoji`.
    pub fn set_reaction(
        &mut self,
        viewer: &str,
        message_id: &str,
        emoji: &str,
        active: bool,
    ) -> Result<(), Error> {
        if emoji.is_empty() {
            return Err(Error::InvalidArgument("the emoji is empty"));
        }
        let chat_id = self
            .message(message_id)
            .ok_or(Error::NotFound("message"))?
            .conversation_id
            .clone();
        self.require_chat(&chat_id, viewer)?;
        let message = self
            .messages
            .iter_mut()
            .find(|message| message.id == message_id)
            .expect("a message that was just found");
        let reactions = &mut message.reactions;
        let slot = reactions
            .iter()
            .position(|reaction| reaction.emoji == emoji);
        match (active, slot) {
            (true, Some(at)) => {
                if !reactions[at].user_ids.iter().any(|id| id == viewer) {
                    reactions[at].user_ids.push(viewer.to_owned());
                }
            }
            (true, None) => reactions.push(Reaction {
                emoji: emoji.to_owned(),
                user_ids: vec![viewer.to_owned()],
            }),
            (false, Some(at)) => {
                reactions[at].user_ids.retain(|id| id != viewer);
                if reactions[at].user_ids.is_empty() {
                    reactions.remove(at);
                }
            }
            (false, None) => {}
        }
        let event = Event::ReactionSet(ReactionSetEvent {
            message_id: message_id.to_owned(),
            conversation_id: chat_id.clone(),
            emoji: emoji.to_owned(),
            member_id: viewer.to_owned(),
            active,
        });
        self.tell_chat(&chat_id, move |_, _| Some(event.clone()));
        Ok(())
    }

    /// Tells the others that `member` is typing there, until `until`. Nothing
    /// is stored.
    pub fn typing(
        &mut self,
        member: &str,
        chat_id: &str,
        thread_root_id: &str,
        until: Millis,
    ) -> Result<(), Error> {
        self.require_chat(chat_id, member)?;
        self.check_thread(chat_id, thread_root_id)?;
        let event = Event::Typing(TypingEvent {
            conversation_id: chat_id.to_owned(),
            thread_root_id: thread_root_id.to_owned(),
            member_id: member.to_owned(),
            until_ms: until,
        });
        self.tell_chat(chat_id, move |_, viewer| {
            (viewer != member).then(|| event.clone())
        });
        Ok(())
    }
}
