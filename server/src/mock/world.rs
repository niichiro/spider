use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use jiff::{Timestamp, ToSpan};
use spider_proto::spider::v1;
use spider_proto::spider::v1::{
    CaughtUpEvent, ConversationRemovedEvent, ConversationState, ConversationUpdatedEvent,
    EventEnvelope, Member, Message, MessageDeletedEvent, MessageNewEvent, MessageUpdatedEvent,
    Preference, Presence, PresenceChangedEvent, Reaction, ReactionSetEvent, ReadReceiptEvent,
    ReadyEvent, ResyncRequiredEvent, TypingEvent, event_envelope::Event,
};
use tokio::sync::watch;
use uuid::Uuid;

use super::seed;
use crate::auth::{AuthContext, RequestStamp};
use crate::error::Error;

/// A moment or a duration, in milliseconds since the Unix epoch.
pub type Millis = i64;

/// How far back a member can still be brought up to date by replay.
pub const EVENT_BUFFER: usize = 1024;

/// How long a member counts as typing when nothing refreshes it.
pub const TYPING_WINDOW: Millis = 6000;

/// A page when the caller does not say, and the most it may hold.
pub const DEFAULT_PAGE: usize = 30;
pub const MAX_PAGE: usize = 100;

const ANSWERS: [&str; 3] = [
    "On it!",
    "Got it, thanks! 👍",
    "Sounds good, give me a few minutes.",
];

pub fn now() -> Millis {
    Timestamp::now().as_millisecond()
}

/// A moment too far back to be had is the one asked of.
pub fn minutes_before(ms: Millis, minutes: i64) -> Millis {
    let moment = Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH);
    moment
        .checked_sub(minutes.minutes())
        .map_or(ms, Timestamp::as_millisecond)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConversationKind {
    #[default]
    Channel,
    Direct,
}

pub struct Workspace {
    pub id: String,
    pub name: String,
    pub member_ids: Vec<String>,
}

#[derive(Clone, Default)]
pub struct Conversation {
    pub workspace_id: String,
    pub id: String,
    pub kind: ConversationKind,
    pub name: String,
    pub topic: String,
    pub member_ids: Vec<String>,
    pub is_private: bool,
    pub favorited: Vec<String>,
    pub muted: Vec<String>,
}

/// One member's events: the last few kept for replay, and a bell for whoever streams them.
pub struct EventLog {
    /// Rings with the newest position whenever an event lands.
    changed: watch::Sender<u64>,
    /// Oldest first; at most `EVENT_BUFFER`.
    ring: VecDeque<Arc<EventEnvelope>>,
    /// The number of the last event that made room; from it back nothing is kept.
    evicted: u64,
}

impl EventLog {
    fn new() -> Self {
        Self {
            changed: watch::channel(0).0,
            ring: VecDeque::new(),
            evicted: 0,
        }
    }
}

/// What a request changes: requests of different areas never stand in each other's way.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Area {
    Text(String),
    Deletion(String),
    Reaction {
        message: String,
        emoji: String,
    },
    ReadUpTo {
        conversation: String,
        thread: String,
    },
    Preference {
        conversation: String,
        preference: Preference,
    },
    Presence,
}

/// What a member who is not at the keyboard does with a message that reached them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowUp {
    pub member: String,
    pub conversation: String,
    /// The thread the message is in; empty for the chat itself.
    pub thread_root_id: String,
    pub up_to_server_sequence_id: u64,
    pub answer: Option<Answer>,
}

pub struct Subscription {
    /// Rings with the newest position whenever an event lands.
    pub changed: watch::Receiver<u64>,
    /// The position the events of the stream come after.
    pub start: u64,
    /// Whether the stream opened with a snapshot.
    pub from_snapshot: bool,
    pub id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub thread_root_id: Option<String>,
    pub text: String,
}

#[derive(Debug, PartialEq)]
pub struct MessagePage {
    pub messages: Vec<Message>,
    /// Whether there are more before them.
    pub has_older: bool,
}

#[derive(Debug, PartialEq)]
pub struct ThreadPage {
    pub root: Message,
    pub replies: Vec<Message>,
    /// Whether there are more before them.
    pub has_older: bool,
}

/// What comes after a position; `lost` when some of it did, so that the member has to start over.
pub struct Replay {
    pub events: Vec<Arc<EventEnvelope>>,
    pub lost: bool,
}

/// A message the world took, with what the members who are not at the keyboard will do with it.
pub struct SentMessage {
    pub message: Message,
    pub follow_ups: Vec<FollowUp>,
}

pub struct World {
    pub workspaces: Vec<Workspace>,
    pub members: Vec<Member>,
    pub conversations: Vec<Conversation>,
    /// In the order they arrived; only ever appended to.
    pub messages: Vec<Message>,
    /// Message id → who it is for, its author left out.
    recipients: HashMap<String, Vec<String>>,
    /// Thread root id → who wrote in the thread, the author of the root first.
    participants: HashMap<String, Vec<String>>,
    /// Thread root id → who replied in it, in the order of their first reply.
    repliers: HashMap<String, Vec<String>>,
    /// The number of what the server sends next. One for all: a message and the event that tells of it share it.
    server_sequence: u64,
    /// (member, what a request changes) → the stamp of the last request applied there.
    stamps: HashMap<(String, Area), RequestStamp>,
    /// The sessions whose requests were applied, oldest first: of two, the
    /// newer wins whatever the numbers.
    sessions: Vec<Uuid>,
    /// (chat, member) → the newest message of the chat the member has read.
    conversation_reads: HashMap<(String, String), u64>,
    /// (thread root, member) → the newest reply of the thread the member has read.
    thread_reads: HashMap<(String, String), u64>,
    logs: HashMap<String, EventLog>,
    /// The members a real client signed in as; nobody plays them.
    pub humans: HashSet<String>,
    /// Member → the newest stream they have open.
    streams: HashMap<String, u64>,
    next_stream_id: u64,
    next_message_number: u64,
    answers_given: usize,
}

impl World {
    /// The world as the seed lays it down.
    pub fn seeded(now: Millis) -> Self {
        let mut messages = seed::history(now);
        let conversations = seed::conversations();
        let members = seed::members();

        // In the order they were written.
        let mut order: Vec<usize> = (0..messages.len()).collect();
        order.sort_by_key(|&index| messages[index].created_ms);

        let mut recipients = HashMap::new();
        let mut participants: HashMap<String, Vec<String>> = HashMap::new();
        // The history takes the numbers first, in the order it was written.
        let mut server_sequence = 0;
        for index in &order {
            let message = &mut messages[*index];
            let conversation = conversation_in(&conversations, &message.conversation_id)
                .expect("a seeded chat for every seeded message");
            let names: Vec<&Member> = conversation
                .member_ids
                .iter()
                .filter_map(|id| members.iter().find(|member| &member.id == id))
                .collect();
            message.mention_user_ids = mentioned_in(&message.text, &names);
            server_sequence += 1;
            message.server_sequence_id = server_sequence;

            let (root, mut others) = if message.thread_root_id.is_empty() {
                (message.id.clone(), conversation.member_ids.clone())
            } else {
                let root = message.thread_root_id.clone();
                let authors = participants
                    .get(&root)
                    .expect("the root of a reply comes before it")
                    .clone();
                (root, authors)
            };
            let author = message.author_id.clone();
            others.retain(|id| id != &author);
            others.sort();
            recipients.insert(message.id.clone(), others);
            join(&mut participants, &root, &author);
        }
        // The roots carry what their threads hold.
        let mut repliers: HashMap<String, Vec<String>> = HashMap::new();
        for index in &order {
            let message = &messages[*index];
            if message.thread_root_id.is_empty() {
                continue;
            }
            let root_id = message.thread_root_id.clone();
            let replied_at = message.created_ms;
            join(&mut repliers, &root_id, &message.author_id);
            let root = messages
                .iter_mut()
                .find(|message| message.id == root_id)
                .expect("a seeded root for every seeded reply");
            root.reply_count += 1;
            root.reply_author_ids = repliers[&root_id].clone();
            root.thread_last_reply_at_ms = replied_at;
        }

        let mut world = Self {
            workspaces: seed::workspaces(),
            members,
            conversations,
            messages,
            recipients,
            participants,
            repliers,
            server_sequence,
            stamps: HashMap::new(),
            sessions: Vec::new(),
            conversation_reads: HashMap::new(),
            thread_reads: HashMap::new(),
            logs: HashMap::new(),
            humans: HashSet::new(),
            streams: HashMap::new(),
            next_stream_id: 0,
            next_message_number: 0,
            answers_given: 0,
        };
        world.next_message_number = u64::try_from(world.messages.len()).unwrap_or(u64::MAX);
        world.seed_reads(now);
        world
    }

    /// Everybody has read everything, except for the chats Pavel left unread.
    fn seed_reads(&mut self, now: Millis) {
        for conversation in &self.conversations {
            let up_to = self.newest_server_sequence_id(&conversation.id, "");
            for member in &conversation.member_ids {
                self.conversation_reads
                    .insert((conversation.id.clone(), member.clone()), up_to);
            }
        }
        for (conversation, minutes_ago) in seed::PAVEL_LAST_READ_MINUTES_AGO {
            let left_at = minutes_before(now, minutes_ago);
            let up_to = self
                .messages
                .iter()
                .filter(|message| {
                    message.conversation_id == conversation
                        && message.thread_root_id.is_empty()
                        && message.created_ms <= left_at
                })
                .map(|message| message.server_sequence_id)
                .max()
                .unwrap_or(0);
            self.conversation_reads
                .insert((conversation.into(), seed::PAVEL.into()), up_to);
        }
        // Whoever takes part in a thread read it whole.
        let threads: Vec<(String, Vec<String>)> = self
            .participants
            .iter()
            .map(|(root, authors)| (root.clone(), authors.clone()))
            .collect();
        for (root, authors) in threads {
            let up_to = self.newest_server_sequence_id("", &root);
            for author in authors {
                self.thread_reads.insert((root.clone(), author), up_to);
            }
        }
    }

    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members.iter().find(|member| member.id == id)
    }

    pub fn conversation(&self, id: &str) -> Option<&Conversation> {
        self.conversations
            .iter()
            .find(|conversation| conversation.id == id)
    }

    pub fn message(&self, id: &str) -> Option<&Message> {
        self.messages.iter().find(|message| message.id == id)
    }

    pub fn member_in(&self, context: &AuthContext, id: &str) -> Result<Member, Error> {
        self.require_membership(context)?;
        self.members_of(&context.workspace_id)
            .into_iter()
            .find(|member| member.id == id)
            .cloned()
            .ok_or(Error::NotFound("member"))
    }

    pub fn workspace(&self, id: &str) -> Option<&Workspace> {
        self.workspaces.iter().find(|workspace| workspace.id == id)
    }

    pub fn member_by_email(&self, email: &str) -> Option<&Member> {
        self.members.iter().find(|member| member.email == email)
    }

    pub fn is_member(&self, workspace_id: &str, member: &str) -> bool {
        self.members_of(workspace_id)
            .iter()
            .any(|known| known.id == member)
    }

    fn require_membership(&self, context: &AuthContext) -> Result<(), Error> {
        let within = self
            .workspaces
            .iter()
            .any(|workspace| workspace.id == context.workspace_id)
            && self
                .members_of(&context.workspace_id)
                .iter()
                .any(|member| member.id == context.user_id);
        match within {
            true => Ok(()),
            false => Err(Error::Forbidden),
        }
    }

    /// The chat, provided `member` takes part in it.
    fn require_conversation(&self, id: &str, member: &str) -> Result<&Conversation, Error> {
        let conversation = self
            .conversation(id)
            .ok_or(Error::NotFound("conversation"))?;
        if conversation.member_ids.iter().any(|id| id == member) {
            Ok(conversation)
        } else {
            Err(Error::Forbidden)
        }
    }

    /// The message a reply hangs on has to start a thread of this chat.
    fn check_thread(&self, conversation_id: &str, thread_root_id: &str) -> Result<(), Error> {
        if thread_root_id.is_empty() {
            return Ok(());
        }
        let root = self
            .message(thread_root_id)
            .ok_or(Error::NotFound("message"))?;
        match root.conversation_id == conversation_id && root.thread_root_id.is_empty() {
            true => Ok(()),
            false => Err(Error::InvalidArgument("not a message of this conversation")),
        }
    }

    fn members_of(&self, workspace_id: &str) -> Vec<&Member> {
        self.workspaces
            .iter()
            .filter(|workspace| workspace.id == workspace_id)
            .flat_map(|workspace| workspace.member_ids.iter())
            .filter_map(|id| self.members.iter().find(|member| &member.id == id))
            .collect()
    }

    /// Zero when there is none.
    fn newest_server_sequence_id(&self, conversation: &str, root: &str) -> u64 {
        self.messages
            .iter()
            .filter(|message| match root.is_empty() {
                true => {
                    message.conversation_id == conversation && message.thread_root_id.is_empty()
                }
                false => message.id == root || message.thread_root_id == root,
            })
            .map(|message| message.server_sequence_id)
            .max()
            .unwrap_or(0)
    }

    fn conversation_read_server_sequence_id(&self, conversation: &str, member: &str) -> u64 {
        self.conversation_reads
            .get(&(conversation.into(), member.into()))
            .copied()
            .unwrap_or(0)
    }

    fn thread_read_server_sequence_id(&self, root: &str, member: &str) -> u64 {
        self.thread_reads
            .get(&(root.into(), member.into()))
            .copied()
            .unwrap_or(0)
    }

    /// Only who takes part in the thread gets its new replies counted.
    pub fn unread_replies(&self, viewer: &str, root: &str) -> u32 {
        let takes_part = self
            .participants
            .get(root)
            .is_some_and(|authors| authors.iter().any(|author| author == viewer));
        if !takes_part {
            return 0;
        }
        let read = self.thread_read_server_sequence_id(root, viewer);
        let unread = self
            .messages
            .iter()
            // What the viewer wrote themselves is nothing new to them.
            .filter(|message| {
                message.thread_root_id == root
                    && message.author_id != viewer
                    && message.server_sequence_id > read
            })
            .count();
        u32::try_from(unread).unwrap_or(u32::MAX)
    }

    fn conversation_state(&self, viewer: &str, conversation: &Conversation) -> ConversationState {
        let read = self.conversation_read_server_sequence_id(&conversation.id, viewer);
        let mut unread = 0;
        let mut mentions = 0;
        for message in &self.messages {
            if message.conversation_id != conversation.id || message.author_id == viewer {
                continue;
            }
            // A reply in a thread does not count towards the chat; what it
            // says to the viewer counts as a mention until they read it.
            let reply = !message.thread_root_id.is_empty();
            let read_up_to = match reply {
                false => read,
                true => self.thread_read_server_sequence_id(&message.thread_root_id, viewer),
            };
            if !reply && message.server_sequence_id > read {
                unread += 1;
            }
            if message.server_sequence_id > read_up_to
                && message
                    .mention_user_ids
                    .iter()
                    .any(|mentioned| mentioned == viewer)
            {
                mentions += 1;
            }
        }
        ConversationState {
            favorite: conversation.favorited.iter().any(|id| id == viewer),
            muted: conversation.muted.iter().any(|id| id == viewer),
            last_read_server_sequence_id: read,
            unread_count: unread,
            mention_count: mentions,
        }
    }

    pub fn conversation_view(&self, conversation: &Conversation, viewer: &str) -> v1::Conversation {
        // A direct chat is named after the other person and described by what
        // they do: whoever that is, for whoever is looking.
        let partner = match conversation.kind {
            ConversationKind::Direct => conversation
                .member_ids
                .iter()
                .find(|id| id.as_str() != viewer)
                .and_then(|id| self.member(id)),
            ConversationKind::Channel => None,
        };
        v1::Conversation {
            id: conversation.id.clone(),
            kind: match conversation.kind {
                ConversationKind::Channel => i32::from(v1::ConversationKind::Channel),
                ConversationKind::Direct => i32::from(v1::ConversationKind::Direct),
            },
            name: partner.map_or_else(
                || conversation.name.clone(),
                |partner| partner.full_name.clone(),
            ),
            topic: partner.map_or_else(
                || conversation.topic.clone(),
                |partner| partner.title.clone(),
            ),
            partner_id: partner.map_or_else(String::new, |partner| partner.id.clone()),
            member_ids: conversation.member_ids.clone(),
            is_private: conversation.is_private,
            last_server_sequence_id: self.newest_server_sequence_id(&conversation.id, ""),
            last_message_at_ms: self
                .messages
                .iter()
                .filter(|message| {
                    message.conversation_id == conversation.id && message.thread_root_id.is_empty()
                })
                .map(|message| message.created_ms)
                .max()
                .unwrap_or(0),
            state: Some(self.conversation_state(viewer, conversation)),
        }
    }

    fn present(&self, message: &Message, viewer: &str) -> Message {
        let mut presented = message.clone();
        if message.thread_root_id.is_empty() {
            presented.unread_replies = self.unread_replies(viewer, &message.id);
            presented.thread_last_read_server_sequence_id =
                self.thread_read_server_sequence_id(&message.id, viewer);
        }
        presented.recipient_ids = match message.author_id == viewer {
            true => self
                .recipients
                .get(&message.id)
                .cloned()
                .unwrap_or_default(),
            false => Vec::new(),
        };
        if message.author_id != viewer {
            presented.client_message_id.clear();
        }
        presented
    }

    pub fn presented_message(&self, id: &str, viewer: &str) -> Option<Message> {
        self.message(id)
            .map(|message| self.present(message, viewer))
    }

    pub fn list_workspaces(&self) -> Vec<v1::Workspace> {
        self.workspaces.iter().map(workspace_view).collect()
    }

    pub fn list_members(&self, context: &AuthContext) -> Result<Vec<Member>, Error> {
        self.require_membership(context)?;
        Ok(self
            .members_of(&context.workspace_id)
            .into_iter()
            .cloned()
            .collect())
    }

    pub fn list_conversations(
        &self,
        context: &AuthContext,
    ) -> Result<Vec<v1::Conversation>, Error> {
        self.require_membership(context)?;
        Ok(self
            .conversations
            .iter()
            .filter(|conversation| Self::takes_part_in(conversation, context))
            .map(|conversation| self.conversation_view(conversation, &context.user_id))
            .collect())
    }

    pub(super) fn takes_part_in(conversation: &Conversation, context: &AuthContext) -> bool {
        conversation.workspace_id == context.workspace_id
            && conversation.member_ids.contains(&context.user_id)
    }

    /// Created on first use.
    pub fn open_direct(
        &mut self,
        context: &AuthContext,
        partner: &str,
    ) -> Result<v1::Conversation, Error> {
        self.require_membership(context)?;
        let me = context.user_id.as_str();
        let partner_known = self
            .members_of(&context.workspace_id)
            .iter()
            .any(|member| member.id == partner);
        if !partner_known || partner == me {
            return Err(Error::NotFound("member"));
        }
        let existing = self.conversations.iter().position(|conversation| {
            conversation.workspace_id == context.workspace_id
                && conversation.kind == ConversationKind::Direct
                && conversation.member_ids.len() == 2
                && conversation.member_ids.iter().any(|id| id == me)
                && conversation.member_ids.iter().any(|id| id == partner)
        });
        let conversation_id = match existing {
            Some(index) => self.conversations[index].id.clone(),
            None => {
                let mut pair = [me.to_owned(), partner.to_owned()];
                pair.sort();
                let id = format!("dm-{}-{}", pair[0], pair[1]);
                self.conversations.push(Conversation {
                    workspace_id: context.workspace_id.clone(),
                    id: id.clone(),
                    kind: ConversationKind::Direct,
                    member_ids: pair.to_vec(),
                    ..Conversation::default()
                });
                for member in pair {
                    self.tell_conversation_updated(&id, &member);
                }
                id
            }
        };
        let conversation = self
            .conversation(&conversation_id)
            .expect("a chat that was just found or made");
        Ok(self.conversation_view(conversation, me))
    }

    pub fn set_preference(
        &mut self,
        context: &AuthContext,
        conversation_id: &str,
        preference: Preference,
        value: bool,
        stamp: Option<&RequestStamp>,
    ) -> Result<v1::Conversation, Error> {
        self.require_conversation(conversation_id, &context.user_id)?;
        let me = context.user_id.as_str();
        if preference == Preference::Unspecified {
            return Err(Error::InvalidArgument("unknown preference"));
        }
        let area = Area::Preference {
            conversation: conversation_id.to_owned(),
            preference,
        };
        if self.takes_effect(me, area, stamp) {
            let conversation = self
                .conversations
                .iter_mut()
                .find(|conversation| conversation.id == conversation_id)
                .expect("a chat that was just checked");
            // Muted is the only one left once Unspecified was refused.
            let list = match preference {
                Preference::Favorite => &mut conversation.favorited,
                _ => &mut conversation.muted,
            };
            match value {
                true => {
                    if !list.iter().any(|id| id == me) {
                        list.push(me.to_owned());
                    }
                }
                false => list.retain(|id| id != me),
            }
            self.tell_conversation_updated(conversation_id, me);
        }
        let conversation = self
            .conversation(conversation_id)
            .expect("a chat that was just checked");
        Ok(self.conversation_view(conversation, me))
    }

    /// A chat of two is not left: left, it would be nobody's.
    pub fn leave_conversation(
        &mut self,
        context: &AuthContext,
        conversation_id: &str,
    ) -> Result<(), Error> {
        let me = context.user_id.as_str();
        self.require_conversation(conversation_id, me)?;
        let conversation = self
            .conversations
            .iter_mut()
            .find(|conversation| conversation.id == conversation_id)
            .expect("a chat that was just checked");
        if conversation.kind != ConversationKind::Channel {
            return Err(Error::InvalidArgument("a direct conversation is not left"));
        }
        conversation.member_ids.retain(|id| id != me);
        let staying = conversation.member_ids.clone();
        for other in staying {
            self.tell_conversation_updated(conversation_id, &other);
        }
        self.publish(
            me,
            Event::ConversationRemoved(ConversationRemovedEvent {
                conversation_id: conversation_id.to_owned(),
            }),
        );
        Ok(())
    }

    /// Whether the request is one to go by. Of a member and an area the
    /// greatest number of the newest session wins: what comes again under a
    /// number that was had, or under an older one, changes nothing. A request
    /// without a number goes as before.
    fn takes_effect(&mut self, member: &str, area: Area, stamp: Option<&RequestStamp>) -> bool {
        let Some(stamp) = stamp else {
            return true;
        };
        let key = (member.to_owned(), area);
        let had = self.stamps.get(&key).is_some_and(|known| {
            (
                self.session_order(known.session_id),
                known.client_sequence_id,
            ) >= (
                self.session_order(stamp.session_id),
                stamp.client_sequence_id,
            )
        });
        if had {
            return false;
        }
        if !self.sessions.contains(&stamp.session_id) {
            self.sessions.push(stamp.session_id);
        }
        self.stamps.insert(key, stamp.clone());
        true
    }

    /// Where a session stands among the ones whose requests were applied; one
    /// that did not count yet stands last.
    fn session_order(&self, session_id: Uuid) -> usize {
        self.sessions
            .iter()
            .position(|known| *known == session_id)
            .unwrap_or(self.sessions.len())
    }

    /// A cursor never moves back.
    pub fn mark_read(
        &mut self,
        member: &str,
        conversation_id: &str,
        thread_root_id: &str,
        up_to: u64,
        stamp: Option<&RequestStamp>,
    ) -> Result<(), Error> {
        self.require_conversation(conversation_id, member)?;
        let in_thread = !thread_root_id.is_empty();
        if in_thread {
            self.check_thread(conversation_id, thread_root_id)?;
        }
        let place = match in_thread {
            false => "",
            true => thread_root_id,
        };
        let up_to = up_to.min(self.newest_server_sequence_id(conversation_id, place));
        if !self.takes_effect(
            member,
            Area::ReadUpTo {
                conversation: conversation_id.to_owned(),
                thread: thread_root_id.to_owned(),
            },
            stamp,
        ) {
            return Ok(());
        }
        let (reads, key) = match in_thread {
            false => (&mut self.conversation_reads, conversation_id),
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
            conversation_id: conversation_id.to_owned(),
            thread_root_id: thread_root_id.to_owned(),
            member_id: member.to_owned(),
            up_to_server_sequence_id: up_to,
        });
        self.tell_conversation(conversation_id, |_, _| Some(receipt.clone()));
        self.tell_conversation_updated(conversation_id, member);
        if in_thread {
            let message = self.presented_message(thread_root_id, member);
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

    /// …along with what the members who are not at the keyboard will do with it.
    pub fn send(
        &mut self,
        context: &AuthContext,
        conversation_id: &str,
        thread_root_id: &str,
        client_message_id: &str,
        text: String,
    ) -> Result<SentMessage, Error> {
        let author = context.user_id.as_str();
        self.require_conversation(conversation_id, author)?;
        self.check_thread(conversation_id, thread_root_id)?;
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
                return Ok(SentMessage {
                    message: self.present(message, author),
                    follow_ups: Vec::new(),
                });
            }
        }
        let (id, follow_ups) = self.add_message(
            author,
            conversation_id,
            thread_root_id,
            client_message_id,
            text,
        );
        let message = self.message(&id).expect("a message that was just posted");
        Ok(SentMessage {
            message: self.present(message, author),
            follow_ups,
        })
    }

    pub fn answer(
        &mut self,
        member: &str,
        conversation_id: &str,
        thread_root_id: &str,
        text: String,
    ) -> Result<Vec<FollowUp>, Error> {
        self.require_conversation(conversation_id, member)?;
        self.check_thread(conversation_id, thread_root_id)?;
        Ok(self
            .add_message(member, conversation_id, thread_root_id, "", text)
            .1)
    }

    fn add_message(
        &mut self,
        author: &str,
        conversation_id: &str,
        thread_root_id: &str,
        client_message_id: &str,
        text: String,
    ) -> (String, Vec<FollowUp>) {
        // The message and the event that tells of it go under one number.
        let number = self.next_number();
        self.next_message_number += 1;
        let id = format!("m{}", self.next_message_number);
        let conversation = self
            .conversation(conversation_id)
            .cloned()
            .expect("a chat the author was checked against");
        let names: Vec<&Member> = conversation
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
            false => conversation.member_ids.clone(),
            true => self.participants.get(&root).cloned().unwrap_or_default(),
        };
        recipients.retain(|member| member != author);
        recipients.sort();
        let mentions = mentioned_in(&text, &names);
        let created_ms = now();
        self.messages.push(Message {
            id: id.clone(),
            conversation_id: conversation_id.to_owned(),
            thread_root_id: thread_root_id.to_owned(),
            author_id: author.to_owned(),
            server_sequence_id: number,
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
        self.deliver(&conversation.member_ids, number, move |world, viewer| {
            Some(Event::MessageNew(MessageNewEvent {
                message: world.presented_message(&new_id, viewer),
            }))
        });
        if reply {
            let root_id = root.clone();
            self.tell_conversation(conversation_id, move |world, viewer| {
                Some(Event::MessageUpdated(MessageUpdatedEvent {
                    message: world.presented_message(&root_id, viewer),
                }))
            });
        }
        let members = conversation.member_ids.clone();
        for member in members.into_iter().filter(|member| member != author) {
            self.tell_conversation_updated(conversation_id, &member);
        }

        let message = self
            .messages
            .last()
            .cloned()
            .expect("a message that was just posted");
        let mut follow_ups = Vec::new();
        for member in recipients
            .iter()
            .filter(|member| !self.humans.contains(*member))
        {
            let answer = match self.should_answer(&conversation, &message, member) {
                false => None,
                true => {
                    let text = ANSWERS[self.answers_given % ANSWERS.len()].to_owned();
                    self.answers_given += 1;
                    Some(Answer {
                        thread_root_id: answer_thread(&conversation, &message),
                        text,
                    })
                }
            };
            follow_ups.push(FollowUp {
                member: member.clone(),
                conversation: conversation_id.to_owned(),
                thread_root_id: thread_root_id.to_owned(),
                up_to_server_sequence_id: number,
                answer,
            });
        }
        (id, follow_ups)
    }

    /// A direct chat is answered by the partner of whoever wrote;
    /// a channel is answered, in the thread of the message, by whoever the message addresses.
    fn should_answer(&self, conversation: &Conversation, message: &Message, member: &str) -> bool {
        if member == message.author_id {
            return false;
        }
        match conversation.kind {
            ConversationKind::Direct => conversation.member_ids.iter().any(|other| other == member),
            ConversationKind::Channel => message.mention_user_ids.iter().any(|id| id == member),
        }
    }

    /// …and whether there are more before them.
    pub fn list_messages(
        &self,
        viewer: &str,
        conversation_id: &str,
        before_server_sequence_id: u64,
        limit: usize,
    ) -> Result<MessagePage, Error> {
        self.require_conversation(conversation_id, viewer)?;
        let matching: Vec<&Message> = self
            .messages
            .iter()
            .filter(|message| {
                message.conversation_id == conversation_id
                    && message.thread_root_id.is_empty()
                    && (before_server_sequence_id == 0
                        || message.server_sequence_id < before_server_sequence_id)
            })
            .collect();
        let (messages, has_older) = self.page(viewer, matching, limit);
        Ok(MessagePage {
            messages,
            has_older,
        })
    }

    /// …and whether there are more before them.
    pub fn list_replies(
        &self,
        viewer: &str,
        root_id: &str,
        before_server_sequence_id: u64,
        limit: usize,
    ) -> Result<ThreadPage, Error> {
        let root = self.message(root_id).ok_or(Error::NotFound("message"))?;
        if !root.thread_root_id.is_empty() {
            return Err(Error::InvalidArgument("a reply starts no thread"));
        }
        self.require_conversation(&root.conversation_id, viewer)?;
        let root = self.present(root, viewer);
        let matching: Vec<&Message> = self
            .messages
            .iter()
            .filter(|message| {
                message.thread_root_id == root_id
                    && (before_server_sequence_id == 0
                        || message.server_sequence_id < before_server_sequence_id)
            })
            .collect();
        let (replies, has_older) = self.page(viewer, matching, limit);
        Ok(ThreadPage {
            root,
            replies,
            has_older,
        })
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
            .map(|message| self.present(message, viewer))
            .collect();
        (messages, has_more)
    }

    pub fn edit_message(
        &mut self,
        context: &AuthContext,
        message_id: &str,
        text: String,
        stamp: Option<&RequestStamp>,
    ) -> Result<Message, Error> {
        if text.trim().is_empty() {
            return Err(Error::InvalidArgument("the text is empty"));
        }
        let message = self.message(message_id).ok_or(Error::NotFound("message"))?;
        let conversation_id = message.conversation_id.clone();
        if message.author_id != context.user_id {
            return Err(Error::Forbidden);
        }
        if !self.takes_effect(&context.user_id, Area::Text(message_id.to_owned()), stamp) {
            // The message as it stands: what was asked for is not what the member wants now.
            return self
                .presented_message(message_id, &context.user_id)
                .ok_or(Error::NotFound("message"));
        }
        let member_ids: Vec<String> = self
            .conversation(&conversation_id)
            .expect("the chat of a message that exists")
            .member_ids
            .clone();
        let names: Vec<&Member> = member_ids
            .iter()
            .filter_map(|member| self.member(member))
            .collect();
        let mentions = mentioned_in(&text, &names);
        let message = self
            .messages
            .iter_mut()
            .find(|message| message.id == message_id)
            .expect("a message that was just found");
        message.mention_user_ids = mentions;
        message.text = text;
        message.edited_ms = now();
        let id = message_id.to_owned();
        self.tell_conversation(&conversation_id, move |world, viewer| {
            Some(Event::MessageUpdated(MessageUpdatedEvent {
                message: world.presented_message(&id, viewer),
            }))
        });
        Ok(self
            .presented_message(message_id, &context.user_id)
            .expect("a message that was just edited"))
    }

    /// The text goes; the message keeps its place.
    pub fn delete_message(
        &mut self,
        context: &AuthContext,
        message_id: &str,
        stamp: Option<&RequestStamp>,
    ) -> Result<(), Error> {
        let message = self.message(message_id).ok_or(Error::NotFound("message"))?;
        if message.author_id != context.user_id {
            return Err(Error::Forbidden);
        }
        let (conversation_id, thread_root_id, number) = (
            message.conversation_id.clone(),
            message.thread_root_id.clone(),
            message.server_sequence_id,
        );
        if !self.takes_effect(
            &context.user_id,
            Area::Deletion(message_id.to_owned()),
            stamp,
        ) {
            return Ok(());
        }
        let deleted = MessageDeletedEvent {
            id: message_id.to_owned(),
            conversation_id,
            thread_root_id,
            server_sequence_id: number,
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
        let conversation_id = deleted.conversation_id.clone();
        self.tell_conversation(&conversation_id, move |_, _| {
            Some(Event::MessageDeleted(deleted.clone()))
        });
        Ok(())
    }

    /// Sets, never toggles.
    pub fn set_reaction(
        &mut self,
        viewer: &str,
        message_id: &str,
        emoji: &str,
        active: bool,
        stamp: Option<&RequestStamp>,
    ) -> Result<(), Error> {
        if emoji.is_empty() {
            return Err(Error::InvalidArgument("the emoji is empty"));
        }
        let conversation_id = self
            .message(message_id)
            .ok_or(Error::NotFound("message"))?
            .conversation_id
            .clone();
        self.require_conversation(&conversation_id, viewer)?;
        if !self.takes_effect(
            viewer,
            Area::Reaction {
                message: message_id.to_owned(),
                emoji: emoji.to_owned(),
            },
            stamp,
        ) {
            return Ok(());
        }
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
            conversation_id: conversation_id.clone(),
            emoji: emoji.to_owned(),
            member_id: viewer.to_owned(),
            active,
        });
        self.tell_conversation(&conversation_id, move |_, _| Some(event.clone()));
        Ok(())
    }

    /// Nothing is stored.
    pub fn set_typing(
        &mut self,
        member: &str,
        conversation_id: &str,
        thread_root_id: &str,
        until: Millis,
    ) -> Result<(), Error> {
        self.require_conversation(conversation_id, member)?;
        self.check_thread(conversation_id, thread_root_id)?;
        let event = Event::Typing(TypingEvent {
            conversation_id: conversation_id.to_owned(),
            thread_root_id: thread_root_id.to_owned(),
            member_id: member.to_owned(),
            until_ms: until,
        });
        self.tell_conversation(conversation_id, move |_, viewer| {
            (viewer != member).then(|| event.clone())
        });
        Ok(())
    }

    /// Puts `event` into the log of `member` under the next number; gives the number.
    pub(super) fn publish(&mut self, member: &str, event: Event) -> u64 {
        let number = self.next_number();
        self.keep(member, number, event);
        number
    }

    /// The number of what comes next: an event or a message, whoever it is for.
    fn next_number(&mut self) -> u64 {
        self.server_sequence += 1;
        self.server_sequence
    }

    /// How far the server got.
    pub fn got_to(&self) -> u64 {
        self.server_sequence
    }

    /// Puts what `make` gives each of them into their logs, all under the next number.
    fn tell(&mut self, members: &[String], make: impl Fn(&Self, &str) -> Option<Event>) {
        let number = self.next_number();
        self.deliver(members, number, make);
    }

    /// Under `number`: one event, told to whoever gets it.
    fn deliver(
        &mut self,
        members: &[String],
        number: u64,
        make: impl Fn(&Self, &str) -> Option<Event>,
    ) {
        for member in members {
            if let Some(event) = make(self, member) {
                self.keep(member, number, event);
            }
        }
    }

    /// One event, under its number, in the log of `member`.
    fn keep(&mut self, member: &str, number: u64, event: Event) {
        let log = self
            .logs
            .entry(member.to_owned())
            .or_insert_with(EventLog::new);
        log.ring.push_back(Arc::new(EventEnvelope {
            server_sequence_id: number,
            event: Some(event),
        }));
        while log.ring.len() > EVENT_BUFFER {
            log.evicted = log
                .ring
                .pop_front()
                .map_or(log.evicted, |gone| gone.server_sequence_id);
        }
        log.changed.send_replace(number);
    }

    /// Tells everybody in the chat what `make` gives for them, or nothing.
    pub(super) fn tell_conversation(
        &mut self,
        conversation_id: &str,
        make: impl Fn(&Self, &str) -> Option<Event>,
    ) {
        let Some(conversation) = self.conversation(conversation_id) else {
            return;
        };
        let members = conversation.member_ids.clone();
        self.tell(&members, make);
    }

    /// Tells `member` how the chat stands for them, in their stream.
    pub(super) fn tell_conversation_updated(&mut self, conversation_id: &str, member: &str) {
        let Some(conversation) = self.conversation(conversation_id).cloned() else {
            return;
        };
        let conversation = self.conversation_view(&conversation, member);
        self.publish(
            member,
            Event::ConversationUpdated(ConversationUpdatedEvent {
                conversation: Some(conversation),
            }),
        );
    }

    /// A real client acts as `member` from now on.
    pub fn mark_as_human(&mut self, member: &str) {
        self.humans.insert(member.to_owned());
    }

    /// Gives what tells this stream apart from their earlier ones.
    fn stream_opened(&mut self, member: &str) -> u64 {
        self.next_stream_id += 1;
        let id = self.next_stream_id;
        self.streams.insert(member.to_owned(), id);
        let _ = self.set_presence(member, Presence::Active, None);
        id
    }

    /// Unless a newer stream of theirs is open, as after a quick reconnect.
    pub fn stream_closed(&mut self, member: &str, id: u64) {
        if self.streams.get(member) == Some(&id) {
            self.streams.remove(member);
            let _ = self.set_presence(member, Presence::Away, None);
        }
    }

    pub fn set_presence(
        &mut self,
        member: &str,
        presence: Presence,
        stamp: Option<&RequestStamp>,
    ) -> Result<(), Error> {
        let index = self
            .members
            .iter()
            .position(|known| known.id == member)
            .ok_or(Error::NotFound("member"))?;
        if !self.takes_effect(member, Area::Presence, stamp) {
            return Ok(());
        }
        let presence = i32::from(presence);
        if self.members[index].presence == presence {
            return Ok(());
        }
        self.members[index].presence = presence;
        // Whoever shares a workspace with them hears of it, once.
        let mut told: Vec<String> = Vec::new();
        for workspace in self
            .workspaces
            .iter()
            .filter(|workspace| workspace.member_ids.iter().any(|id| id == member))
        {
            for other in &workspace.member_ids {
                if !told.contains(other) {
                    told.push(other.clone());
                }
            }
        }
        let event = Event::PresenceChanged(PresenceChangedEvent {
            member_id: member.to_owned(),
            presence,
        });
        self.tell(&told, move |_, _| Some(event.clone()));
        Ok(())
    }

    /// Of the workspace the caller is in and of no other.
    pub fn ready(&self, context: &AuthContext) -> ReadyEvent {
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

    /// Only of the chats the snapshot lists — the two have to agree.
    fn receipts(&self, context: &AuthContext) -> Vec<ReadReceiptEvent> {
        let member = context.user_id.as_str();
        let conversations: Vec<&Conversation> = self
            .conversations
            .iter()
            .filter(|conversation| Self::takes_part_in(conversation, context))
            .collect();
        let mut receipts = Vec::new();
        for conversation in &conversations {
            for other in &conversation.member_ids {
                let up_to_server_sequence_id =
                    self.conversation_read_server_sequence_id(&conversation.id, other);
                if other != member && up_to_server_sequence_id > 0 {
                    receipts.push(ReadReceiptEvent {
                        conversation_id: conversation.id.clone(),
                        thread_root_id: String::new(),
                        member_id: other.clone(),
                        up_to_server_sequence_id,
                    });
                }
            }
        }
        for ((root, other), up_to_server_sequence_id) in &self.thread_reads {
            let in_chat = self.message(root).is_some_and(|root| {
                conversations
                    .iter()
                    .any(|conversation| conversation.id == root.conversation_id)
            });
            if other != member && *up_to_server_sequence_id > 0 && in_chat {
                receipts.push(ReadReceiptEvent {
                    conversation_id: self
                        .message(root)
                        .map_or_else(String::new, |root| root.conversation_id.clone()),
                    thread_root_id: root.clone(),
                    member_id: other.clone(),
                    up_to_server_sequence_id: *up_to_server_sequence_id,
                });
            }
        }
        receipts
    }

    /// From a snapshot when the member stands nowhere; otherwise after where they stand, or from a
    /// `ResyncRequired` when what came after it is no longer kept.
    pub fn subscribe(
        &mut self,
        context: &AuthContext,
        after_server_sequence_id: u64,
    ) -> Subscription {
        let member = context.user_id.as_str();
        let (changed, evicted) = {
            let log = self
                .logs
                .entry(member.to_owned())
                .or_insert_with(EventLog::new);
            (log.changed.subscribe(), log.evicted)
        };
        // Or where the server never got.
        let too_far_back =
            after_server_sequence_id > self.server_sequence || evicted > after_server_sequence_id;
        let (start, from_snapshot) = if after_server_sequence_id == 0 {
            let ready = self.ready(context);
            (self.publish(member, Event::Ready(ready)) - 1, true)
        } else if too_far_back {
            let told = self.publish(member, Event::ResyncRequired(ResyncRequiredEvent {}));
            (told - 1, false)
        } else {
            (after_server_sequence_id, false)
        };
        let id = self.stream_opened(member);
        Subscription {
            changed,
            start,
            from_snapshot,
            id,
        }
    }

    pub fn caught_up(&mut self, member: &str) -> u64 {
        self.publish(member, Event::CaughtUp(CaughtUpEvent {}))
    }

    pub fn resync_required(&mut self, member: &str) -> u64 {
        self.publish(member, Event::ResyncRequired(ResyncRequiredEvent {}))
    }

    /// …and whether some were lost, so that the member has to start over.
    pub fn events_after(&self, member: &str, position: u64) -> Replay {
        let Some(log) = self.logs.get(member) else {
            return Replay {
                events: Vec::new(),
                lost: false,
            };
        };
        // What came after the position made room: the member cannot be brought up to date by replay.
        let lost = log.evicted > position;
        let events = log
            .ring
            .iter()
            .filter(|envelope| envelope.server_sequence_id > position)
            .cloned()
            .collect();
        Replay { events, lost }
    }
}

fn join(participants: &mut HashMap<String, Vec<String>>, root: &str, author: &str) {
    let authors = participants.entry(root.to_owned()).or_default();
    if !authors.iter().any(|known| known == author) {
        authors.push(author.to_owned());
    }
}

/// A direct chat answers where the message is, a channel in the thread hanging on it.
fn answer_thread(conversation: &Conversation, message: &Message) -> Option<String> {
    let same_place = (!message.thread_root_id.is_empty()).then(|| message.thread_root_id.clone());
    match conversation.kind {
        ConversationKind::Direct => same_place,
        ConversationKind::Channel => Some(match same_place {
            Some(root) => root,
            None => message.id.clone(),
        }),
    }
}

fn conversation_in<'a>(conversations: &'a [Conversation], id: &str) -> Option<&'a Conversation> {
    conversations
        .iter()
        .find(|conversation| conversation.id == id)
}

pub fn workspace_view(workspace: &Workspace) -> v1::Workspace {
    v1::Workspace {
        id: workspace.id.clone(),
        name: workspace.name.clone(),
        member_count: u32::try_from(workspace.member_ids.len()).unwrap_or(u32::MAX),
    }
}

/// By the `<@id>` token, or by their short name after an `@` that starts a word.
fn mentioned_in(text: &str, members: &[&Member]) -> Vec<String> {
    members
        .iter()
        .filter(|member| {
            text.contains(&format!("<@{}>", member.id)) || addresses(text, &member.name)
        })
        .map(|member| member.id.clone())
        .collect()
}

/// The `@` has to start a word and the name to end it: `@tim` is not Tim, `mail@tim` is nobody.
fn addresses(text: &str, name: &str) -> bool {
    text.char_indices()
        .filter(|(at, sign)| {
            *sign == '@'
                && text[..*at]
                    .chars()
                    .next_back()
                    .is_none_or(|before| !before.is_alphanumeric() && before != '_')
        })
        .filter_map(|(at, _)| {
            let after = &text[at + '@'.len_utf8()..];
            let word: String = after
                .chars()
                .take_while(|sign| sign.is_alphanumeric() || *sign == '_')
                .collect();
            let ends_name = after[word.len()..]
                .chars()
                .next()
                .is_none_or(|sign| !sign.is_alphanumeric() && sign != '_');
            ends_name.then_some(word)
        })
        .any(|word| word.eq_ignore_ascii_case(name))
}
