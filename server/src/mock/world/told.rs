//! What members are told: the log of events every one of them has, the
//! stream it is read back through, and who is at the keyboard.

use std::sync::Arc;

use spider_proto::spider::v1::{
    CaughtUpEvent, ConversationUpdatedEvent, EventEnvelope, Presence, PresenceChangedEvent,
    ReadReceiptEvent, ReadyEvent, ResyncRequiredEvent, event_envelope::Event,
};

use super::{Chat, EVENT_BUFFER, EventLog, Subscription, World};
use crate::auth::AuthContext;
use crate::error::Error;

impl World {
    /// Puts `event` at the next position of `member`'s log, and gives that
    /// position.
    pub(super) fn publish(&mut self, member: &str, event: Event) -> u64 {
        let log = self
            .logs
            .entry(member.to_owned())
            .or_insert_with(EventLog::new);
        log.last_seq += 1;
        log.ring.push_back(Arc::new(EventEnvelope {
            seq: log.last_seq,
            event: Some(event),
        }));
        if log.ring.len() > EVENT_BUFFER {
            log.ring.pop_front();
        }
        log.changed.send_replace(log.last_seq);
        log.last_seq
    }

    /// Tells everybody in the chat what concerns them: what `make` gives for
    /// a member, or nothing.
    pub(super) fn tell_chat(&mut self, chat_id: &str, make: impl Fn(&Self, &str) -> Option<Event>) {
        let Some(chat) = self.chat(chat_id) else {
            return;
        };
        let members = chat.member_ids.clone();
        for member in members {
            if let Some(event) = make(self, &member) {
                self.publish(&member, event);
            }
        }
    }

    /// Tells everybody in the space.
    fn tell_space(&mut self, space_id: &str, event: Event) {
        let Some(space) = self.spaces.iter().find(|space| space.id == space_id) else {
            return;
        };
        let members = space.member_ids.clone();
        for member in members {
            self.publish(&member, event.clone());
        }
    }

    /// Tells `member` how the chat stands for them, in their stream.
    pub(super) fn tell_conversation(&mut self, chat_id: &str, member: &str) {
        let Some(chat) = self.chat(chat_id).cloned() else {
            return;
        };
        let conversation = self.conversation(&chat, member);
        self.publish(
            member,
            Event::ConversationUpdated(ConversationUpdatedEvent {
                conversation: Some(conversation),
            }),
        );
    }

    /// Notes that a real client acts as `member` from now on.
    pub fn humanize(&mut self, member: &str) {
        self.humans.insert(member.to_owned());
    }

    /// Notes that `member` opened a stream, and puts them at the keyboard.
    /// Gives what tells this stream apart from their earlier ones.
    fn stream_opened(&mut self, member: &str) -> u64 {
        self.next_stream_id += 1;
        let id = self.next_stream_id;
        self.streams.insert(member.to_owned(), id);
        let _ = self.set_presence(member, Presence::Active);
        id
    }

    /// Notes that the stream `id` of `member` ended, and takes them from the
    /// keyboard: unless a newer stream of theirs is open, as it is after a
    /// quick reconnect, whose end is not this one's to tell of.
    pub fn stream_closed(&mut self, member: &str, id: u64) {
        if self.streams.get(member) == Some(&id) {
            self.streams.remove(member);
            let _ = self.set_presence(member, Presence::Away);
        }
    }

    pub fn set_presence(&mut self, member: &str, presence: Presence) -> Result<(), Error> {
        let index = self
            .members
            .iter()
            .position(|known| known.id == member)
            .ok_or(Error::NotFound("member"))?;
        let presence = i32::from(presence);
        if self.members[index].presence == presence {
            return Ok(());
        }
        self.members[index].presence = presence;
        let spaces: Vec<String> = self
            .spaces
            .iter()
            .filter(|space| space.member_ids.iter().any(|id| id == member))
            .map(|space| space.id.clone())
            .collect();
        let event = Event::PresenceChanged(PresenceChangedEvent {
            member_id: member.to_owned(),
            presence,
        });
        for space_id in spaces {
            self.tell_space(&space_id, event.clone());
        }
        Ok(())
    }

    /// The state as it stands, for the caller: of the workspace the caller
    /// is in and of no other.
    pub fn snapshot(&self, context: &AuthContext) -> ReadyEvent {
        ReadyEvent {
            me: self.member(&context.user_id).cloned(),
            workspaces: self.list_workspaces(),
            members: self
                .members_of(&context.workspace_id)
                .into_iter()
                .cloned()
                .collect(),
            conversations: self.list_conversations(context).unwrap_or_default(),
            receipts: self.receipts(context),
        }
    }

    /// How far the others have read in the caller's chats and threads: what
    /// the caller needs to know how far their own messages got. Only of the
    /// chats the snapshot lists — the two have to agree.
    fn receipts(&self, context: &AuthContext) -> Vec<ReadReceiptEvent> {
        let member = context.user_id.as_str();
        let chats: Vec<&Chat> = self
            .chats
            .iter()
            .filter(|chat| Self::takes_part_in(chat, context))
            .collect();
        let mut receipts = Vec::new();
        for chat in &chats {
            for other in &chat.member_ids {
                let up_to_seq = self.chat_read(&chat.id, other);
                if other != member && up_to_seq > 0 {
                    receipts.push(ReadReceiptEvent {
                        conversation_id: chat.id.clone(),
                        thread_root_id: String::new(),
                        member_id: other.clone(),
                        up_to_seq,
                    });
                }
            }
        }
        for ((root, other), up_to_seq) in &self.thread_reads {
            let in_chat = self
                .message(root)
                .is_some_and(|root| chats.iter().any(|chat| chat.id == root.conversation_id));
            if other != member && *up_to_seq > 0 && in_chat {
                receipts.push(ReadReceiptEvent {
                    conversation_id: self
                        .message(root)
                        .map_or_else(String::new, |root| root.conversation_id.clone()),
                    thread_root_id: root.clone(),
                    member_id: other.clone(),
                    up_to_seq: *up_to_seq,
                });
            }
        }
        receipts
    }

    /// Starts streaming the caller's events. From a snapshot when `after_seq`
    /// is zero; otherwise after that position, or from a `ResyncRequired` when
    /// the position is too far back to replay.
    pub fn subscribe(&mut self, context: &AuthContext, after_seq: u64) -> Subscription {
        let member = context.user_id.as_str();
        let log = self
            .logs
            .entry(member.to_owned())
            .or_insert_with(EventLog::new);
        let changed = log.changed.subscribe();
        let last_seq = log.last_seq;
        let too_far_back = after_seq > last_seq || after_seq + (EVENT_BUFFER as u64) < last_seq;
        let (start, from_snapshot) = if after_seq == 0 {
            let ready = self.snapshot(context);
            (self.publish(member, Event::Ready(ready)) - 1, true)
        } else if too_far_back {
            let told = self.publish(member, Event::ResyncRequired(ResyncRequiredEvent {}));
            (told - 1, false)
        } else {
            (after_seq, false)
        };
        let id = self.stream_opened(member);
        Subscription {
            changed,
            start,
            from_snapshot,
            id,
        }
    }

    /// Tells `member` in their stream that everything before this point has
    /// come through: the end of a replay, from where the client goes on.
    pub fn caught_up(&mut self, member: &str) -> u64 {
        self.publish(member, Event::CaughtUp(CaughtUpEvent {}))
    }

    /// Tells `member` in their stream that they are too far behind to be
    /// brought up to date by replay; gives the position it was told at.
    pub fn resync(&mut self, member: &str) -> u64 {
        self.publish(member, Event::ResyncRequired(ResyncRequiredEvent {}))
    }

    /// What came after `position` in `member`'s log: the events, and whether
    /// some were lost on the way, so that the member has to start over.
    pub fn events_after(&self, member: &str, position: u64) -> (Vec<Arc<EventEnvelope>>, bool) {
        let Some(log) = self.logs.get(member) else {
            return (Vec::new(), false);
        };
        let lost = log
            .ring
            .front()
            .is_some_and(|oldest| oldest.seq > position + 1);
        let events = log
            .ring
            .iter()
            .filter(|envelope| envelope.seq > position)
            .cloned()
            .collect();
        (events, lost)
    }
}
