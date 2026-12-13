use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use jiff::{Timestamp, ToSpan};
use spider_proto::spider::v1::{
    CaughtUpEvent, Conversation, ConversationKind, ConversationRemovedEvent, ConversationState,
    ConversationUpdatedEvent, EventEnvelope, Member, Message, MessageDeletedEvent, MessageNewEvent,
    MessageUpdatedEvent, Preference, Presence, PresenceChangedEvent, Reaction, ReactionSetEvent,
    ReadReceiptEvent, ReadyEvent, ResyncRequiredEvent, TypingEvent, Workspace,
    event_envelope::Event,
};
use tokio::sync::watch;

use super::seed;
use crate::auth::AuthContext;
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
pub enum ChatKind {
    #[default]
    Channel,
    Direct,
}

pub struct Space {
    pub id: String,
    pub name: String,
    pub member_ids: Vec<String>,
}

#[derive(Clone, Default)]
pub struct Chat {
    pub workspace_id: String,
    pub id: String,
    pub kind: ChatKind,
    pub name: String,
    pub topic: String,
    pub member_ids: Vec<String>,
    pub is_private: bool,
    pub starred: Vec<String>,
    pub muted: Vec<String>,
}

/// One member's events: the last few kept for replay, and a bell for whoever streams them.
pub struct EventLog {
    /// Rings with the newest position whenever an event lands.
    changed: watch::Sender<u64>,
    /// Oldest first; at most `EVENT_BUFFER`.
    ring: VecDeque<Arc<EventEnvelope>>,
    last_seq: u64,
}

impl EventLog {
    fn new() -> Self {
        Self {
            changed: watch::channel(0).0,
            ring: VecDeque::new(),
            last_seq: 0,
        }
    }
}

/// What a member who is not at the keyboard does with a message that reached them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Play {
    pub member: String,
    pub chat: String,
    /// The thread the message is in; empty for the chat itself.
    pub thread_root_id: String,
    pub up_to_seq: u64,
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

pub struct World {
    pub spaces: Vec<Space>,
    pub members: Vec<Member>,
    pub chats: Vec<Chat>,
    /// In the order they arrived; only ever appended to.
    pub messages: Vec<Message>,
    /// Message id → who it is for, its author left out.
    recipients: HashMap<String, Vec<String>>,
    /// Thread root id → who wrote in the thread, the author of the root first.
    participants: HashMap<String, Vec<String>>,
    /// Thread root id → who replied in it, in the order of their first reply.
    repliers: HashMap<String, Vec<String>>,
    /// Chat id → the position of its newest message.
    last_seq: HashMap<String, u64>,
    /// (chat, member) → the newest message of the chat the member has read.
    chat_reads: HashMap<(String, String), u64>,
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
        let chats = seed::chats();
        let members = seed::members();

        // In the order they were written.
        let mut order: Vec<usize> = (0..messages.len()).collect();
        order.sort_by_key(|&index| messages[index].created_ms);

        let mut last_seq: HashMap<String, u64> = HashMap::new();
        let mut recipients = HashMap::new();
        let mut participants: HashMap<String, Vec<String>> = HashMap::new();
        for index in &order {
            let message = &mut messages[*index];
            let chat = chat_in(&chats, &message.conversation_id)
                .expect("a seeded chat for every seeded message");
            let names: Vec<&Member> = chat
                .member_ids
                .iter()
                .filter_map(|id| members.iter().find(|member| &member.id == id))
                .collect();
            message.mention_user_ids = mentioned_by(&message.text, &names);
            let seq = last_seq.entry(chat.id.clone()).or_default();
            *seq += 1;
            message.seq = *seq;

            let (root, mut others) = if message.thread_root_id.is_empty() {
                (message.id.clone(), chat.member_ids.clone())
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
            spaces: seed::workspaces(),
            members,
            chats,
            messages,
            recipients,
            participants,
            repliers,
            last_seq,
            chat_reads: HashMap::new(),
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
        for chat in &self.chats {
            let up_to = self.newest_seq(&chat.id, "");
            for member in &chat.member_ids {
                self.chat_reads
                    .insert((chat.id.clone(), member.clone()), up_to);
            }
        }
        for (chat, minutes_ago) in seed::PAVEL_LAST_READ_MINUTES_AGO {
            let left_at = minutes_before(now, minutes_ago);
            let up_to = self
                .messages
                .iter()
                .filter(|message| {
                    message.conversation_id == chat
                        && message.thread_root_id.is_empty()
                        && message.created_ms <= left_at
                })
                .map(|message| message.seq)
                .max()
                .unwrap_or(0);
            self.chat_reads
                .insert((chat.into(), seed::PAVEL.into()), up_to);
        }
        // Whoever takes part in a thread read it whole.
        let threads: Vec<(String, Vec<String>)> = self
            .participants
            .iter()
            .map(|(root, authors)| (root.clone(), authors.clone()))
            .collect();
        for (root, authors) in threads {
            let up_to = self.newest_seq("", &root);
            for author in authors {
                self.thread_reads.insert((root.clone(), author), up_to);
            }
        }
    }

    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members.iter().find(|member| member.id == id)
    }

    pub fn chat(&self, id: &str) -> Option<&Chat> {
        self.chats.iter().find(|chat| chat.id == id)
    }

    pub fn message(&self, id: &str) -> Option<&Message> {
        self.messages.iter().find(|message| message.id == id)
    }

    pub fn get_member(&self, context: &AuthContext, id: &str) -> Result<Member, Error> {
        self.require_space(context)?;
        self.members_of(&context.workspace_id)
            .into_iter()
            .find(|member| member.id == id)
            .cloned()
            .ok_or(Error::NotFound("member"))
    }

    pub fn space(&self, id: &str) -> Option<&Space> {
        self.spaces.iter().find(|space| space.id == id)
    }

    pub fn member_by_email(&self, email: &str) -> Option<&Member> {
        self.members.iter().find(|member| member.email == email)
    }

    pub fn in_space(&self, space_id: &str, member: &str) -> bool {
        self.members_of(space_id)
            .iter()
            .any(|known| known.id == member)
    }

    fn require_space(&self, context: &AuthContext) -> Result<(), Error> {
        let within = self
            .spaces
            .iter()
            .any(|space| space.id == context.workspace_id)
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
    fn require_chat(&self, id: &str, member: &str) -> Result<&Chat, Error> {
        let chat = self.chat(id).ok_or(Error::NotFound("chat"))?;
        if chat.member_ids.iter().any(|id| id == member) {
            Ok(chat)
        } else {
            Err(Error::Forbidden)
        }
    }

    /// The message a reply hangs on has to start a thread of this chat.
    fn check_thread(&self, chat_id: &str, thread_root_id: &str) -> Result<(), Error> {
        if thread_root_id.is_empty() {
            return Ok(());
        }
        let root = self
            .message(thread_root_id)
            .ok_or(Error::NotFound("message"))?;
        match root.conversation_id == chat_id && root.thread_root_id.is_empty() {
            true => Ok(()),
            false => Err(Error::InvalidArgument("not a message of this chat")),
        }
    }

    fn members_of(&self, space_id: &str) -> Vec<&Member> {
        self.spaces
            .iter()
            .filter(|space| space.id == space_id)
            .flat_map(|space| space.member_ids.iter())
            .filter_map(|id| self.members.iter().find(|member| &member.id == id))
            .collect()
    }

    /// Zero when there is none.
    fn newest_seq(&self, chat: &str, root: &str) -> u64 {
        self.messages
            .iter()
            .filter(|message| match root.is_empty() {
                true => message.conversation_id == chat && message.thread_root_id.is_empty(),
                false => message.id == root || message.thread_root_id == root,
            })
            .map(|message| message.seq)
            .max()
            .unwrap_or(0)
    }

    fn chat_read(&self, chat: &str, member: &str) -> u64 {
        self.chat_reads
            .get(&(chat.into(), member.into()))
            .copied()
            .unwrap_or(0)
    }

    fn thread_read(&self, root: &str, member: &str) -> u64 {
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
        let read = self.thread_read(root, viewer);
        let unread = self
            .messages
            .iter()
            // What the viewer wrote themselves is nothing new to them.
            .filter(|message| {
                message.thread_root_id == root && message.author_id != viewer && message.seq > read
            })
            .count();
        u32::try_from(unread).unwrap_or(u32::MAX)
    }

    fn state(&self, viewer: &str, chat: &Chat) -> ConversationState {
        let read = self.chat_read(&chat.id, viewer);
        let mut unread = 0;
        let mut mentions = 0;
        for message in &self.messages {
            if message.conversation_id != chat.id || message.author_id == viewer {
                continue;
            }
            // A reply in a thread does not count towards the chat; what it
            // says to the viewer counts as a mention until they read it.
            let reply = !message.thread_root_id.is_empty();
            let read_up_to = match reply {
                false => read,
                true => self.thread_read(&message.thread_root_id, viewer),
            };
            if !reply && message.seq > read {
                unread += 1;
            }
            if message.seq > read_up_to
                && message
                    .mention_user_ids
                    .iter()
                    .any(|mentioned| mentioned == viewer)
            {
                mentions += 1;
            }
        }
        ConversationState {
            favorite: chat.starred.iter().any(|id| id == viewer),
            muted: chat.muted.iter().any(|id| id == viewer),
            last_read_seq: read,
            unread_count: unread,
            mention_count: mentions,
        }
    }

    pub fn conversation(&self, chat: &Chat, viewer: &str) -> Conversation {
        // A direct chat is named after the other person and described by what
        // they do: whoever that is, for whoever is looking.
        let partner = match chat.kind {
            ChatKind::Direct => chat
                .member_ids
                .iter()
                .find(|id| id.as_str() != viewer)
                .and_then(|id| self.member(id)),
            ChatKind::Channel => None,
        };
        Conversation {
            id: chat.id.clone(),
            kind: match chat.kind {
                ChatKind::Channel => i32::from(ConversationKind::Channel),
                ChatKind::Direct => i32::from(ConversationKind::Direct),
            },
            name: partner.map_or_else(|| chat.name.clone(), |partner| partner.full_name.clone()),
            topic: partner.map_or_else(|| chat.topic.clone(), |partner| partner.title.clone()),
            partner_id: partner.map_or_else(String::new, |partner| partner.id.clone()),
            member_ids: chat.member_ids.clone(),
            is_private: chat.is_private,
            last_seq: self.newest_seq(&chat.id, ""),
            last_message_at_ms: self
                .messages
                .iter()
                .filter(|message| {
                    message.conversation_id == chat.id && message.thread_root_id.is_empty()
                })
                .map(|message| message.created_ms)
                .max()
                .unwrap_or(0),
            state: Some(self.state(viewer, chat)),
        }
    }

    fn view(&self, message: &Message, viewer: &str) -> Message {
        let mut view = message.clone();
        if message.thread_root_id.is_empty() {
            view.unread_replies = self.unread_replies(viewer, &message.id);
            view.thread_last_read_seq = self.thread_read(&message.id, viewer);
        }
        view.recipient_ids = match message.author_id == viewer {
            true => self
                .recipients
                .get(&message.id)
                .cloned()
                .unwrap_or_default(),
            false => Vec::new(),
        };
        if message.author_id != viewer {
            view.client_message_id.clear();
        }
        view
    }

    pub fn presented(&self, id: &str, viewer: &str) -> Option<Message> {
        self.message(id).map(|message| self.view(message, viewer))
    }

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

    pub fn list_conversations(&self, context: &AuthContext) -> Result<Vec<Conversation>, Error> {
        self.require_space(context)?;
        Ok(self
            .chats
            .iter()
            .filter(|chat| Self::takes_part_in(chat, context))
            .map(|chat| self.conversation(chat, &context.user_id))
            .collect())
    }

    pub(super) fn takes_part_in(chat: &Chat, context: &AuthContext) -> bool {
        chat.workspace_id == context.workspace_id && chat.member_ids.contains(&context.user_id)
    }

    /// Created on first use.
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

    /// A chat of two is not left: left, it would be nobody's.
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

    /// A cursor never moves back.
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

    /// …along with what the members who are not at the keyboard will do with it.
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

    /// A direct chat is answered by the partner of whoever wrote;
    /// a channel is answered, in the thread of the message, by whoever the message addresses.
    fn answered_by(&self, chat: &Chat, message: &Message, member: &str) -> bool {
        if member == message.author_id {
            return false;
        }
        match chat.kind {
            ChatKind::Direct => chat.member_ids.iter().any(|other| other == member),
            ChatKind::Channel => message.mention_user_ids.iter().any(|id| id == member),
        }
    }

    /// …and whether there are more before them.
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

    /// …and whether there are more before them.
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

    /// Sets, never toggles.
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

    /// Nothing is stored.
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

    /// Gives the position it was put at.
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

    /// Tells everybody in the chat what `make` gives for them, or nothing.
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

    /// A real client acts as `member` from now on.
    pub fn humanize(&mut self, member: &str) {
        self.humans.insert(member.to_owned());
    }

    /// Gives what tells this stream apart from their earlier ones.
    fn stream_opened(&mut self, member: &str) -> u64 {
        self.next_stream_id += 1;
        let id = self.next_stream_id;
        self.streams.insert(member.to_owned(), id);
        let _ = self.set_presence(member, Presence::Active);
        id
    }

    /// Unless a newer stream of theirs is open, as after a quick reconnect.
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

    /// Of the workspace the caller is in and of no other.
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

    /// Only of the chats the snapshot lists — the two have to agree.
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

    /// From a snapshot when `after_seq` is zero; otherwise after that position, or from a `ResyncRequired` when it is too far back.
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

    pub fn caught_up(&mut self, member: &str) -> u64 {
        self.publish(member, Event::CaughtUp(CaughtUpEvent {}))
    }

    pub fn resync(&mut self, member: &str) -> u64 {
        self.publish(member, Event::ResyncRequired(ResyncRequiredEvent {}))
    }

    /// …and whether some were lost, so that the member has to start over.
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

fn join(participants: &mut HashMap<String, Vec<String>>, root: &str, author: &str) {
    let authors = participants.entry(root.to_owned()).or_default();
    if !authors.iter().any(|known| known == author) {
        authors.push(author.to_owned());
    }
}

/// A direct chat answers where the message is, a channel in the thread hanging on it.
fn answer_thread(chat: &Chat, message: &Message) -> Option<String> {
    let same_place = (!message.thread_root_id.is_empty()).then(|| message.thread_root_id.clone());
    match chat.kind {
        ChatKind::Direct => same_place,
        ChatKind::Channel => Some(match same_place {
            Some(root) => root,
            None => message.id.clone(),
        }),
    }
}

fn chat_in<'a>(chats: &'a [Chat], id: &str) -> Option<&'a Chat> {
    chats.iter().find(|chat| chat.id == id)
}

pub fn space_view(space: &Space) -> Workspace {
    Workspace {
        id: space.id.clone(),
        name: space.name.clone(),
        member_count: u32::try_from(space.member_ids.len()).unwrap_or(u32::MAX),
    }
}

/// By the `<@id>` token, or by their short name after an `@` that starts a word.
fn mentioned_by(text: &str, members: &[&Member]) -> Vec<String> {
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
