//! The mock world: who is around, what chats exist, what was said in them and
//! who read it, with an event log for every member. It lives in memory and
//! starts over with every run.
//!
//! A message's `seq` is its position in its chat, from 1, never reused: read
//! cursors count in it. A member's events are numbered the same way, and the
//! client resumes its stream from the last number it applied.
//!
//! The world is one thing, read about in parts: [`told`] is the events and
//! the stream, [`chats`] what is asked of the chats, [`messages`] what is
//! asked of what was said.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use jiff::{Timestamp, ToSpan};
use spider_proto::spider::v1::{
    Conversation, ConversationKind, ConversationState, EventEnvelope, Member, Message, Workspace,
};
use tokio::sync::watch;

mod chats;
mod messages;
mod told;

use super::seed;
use crate::auth::AuthContext;
use crate::error::Error;

/// A moment or a duration, in milliseconds since the Unix epoch.
pub type Millis = i64;

/// How many events a member who was away can still be brought up to date by
/// replay; further back, the client starts over.
pub const EVENT_BUFFER: usize = 1024;

/// How long a member counts as typing when nothing refreshes it.
pub const TYPING_WINDOW: Millis = 6000;

/// How many messages a page holds when the caller does not say, and the most
/// it may hold.
pub const DEFAULT_PAGE: usize = 30;
pub const MAX_PAGE: usize = 100;

/// What the members answer with, in turn.
const ANSWERS: [&str; 3] = [
    "On it!",
    "Got it, thanks! 👍",
    "Sounds good, give me a few minutes.",
];

/// Now, as the wire says a moment: in milliseconds since the Unix epoch.
pub fn now() -> Millis {
    Timestamp::now().as_millisecond()
}

/// The moment `ms` says, this many minutes earlier, as the wire says it.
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

/// A communication space as the world keeps it: with its members.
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
    /// The members who starred, or muted, the chat.
    pub starred: Vec<String>,
    pub muted: Vec<String>,
}

/// One member's events: the last few kept for replay, and a bell for whoever
/// is streaming them.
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

/// What a member who is not at the keyboard does with a message that reached
/// them: they read it, and whoever the message addresses answers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Play {
    pub member: String,
    pub chat: String,
    /// The thread the message is in; empty for the chat itself.
    pub thread_root_id: String,
    pub up_to_seq: u64,
    /// Where they answer: `None` for the chat itself.
    pub answer: Option<Answer>,
}

/// What a member who started streaming holds on to.
pub struct Subscription {
    /// Rings with the newest position whenever an event lands.
    pub changed: watch::Receiver<u64>,
    /// The position the events of the stream come after.
    pub start: u64,
    /// Whether the stream opened with a snapshot.
    pub from_snapshot: bool,
    /// Tells this stream apart from the member's earlier ones.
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
    /// (thread root, member) → the newest message of the thread the member has
    /// read.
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
    /// The world as the seed lays it down, read by everybody but the member
    /// the seed leaves unread for.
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
        // The roots carry what their threads hold: how many replies, by
        // whom and when the last one came.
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

    /// Everybody has read everything, except for the chats Pavel left unread
    /// at the moments the seed names.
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

    /// The member, provided they share the caller's workspace.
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

    /// The member the address belongs to, whatever their workspace.
    pub fn member_by_email(&self, email: &str) -> Option<&Member> {
        self.members.iter().find(|member| member.email == email)
    }

    /// Whether `member` belongs to the workspace.
    pub fn in_space(&self, space_id: &str, member: &str) -> bool {
        self.members_of(space_id)
            .iter()
            .any(|known| known.id == member)
    }

    /// Whether `context` belongs to the workspace they signed into.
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

    /// The position of the newest message in the chat, or in the thread
    /// hanging on `root`; zero when there is none.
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

    /// How many replies of the thread `viewer` has not read. Only who takes
    /// part in the thread gets its new replies counted.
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

    /// The member's own flags, cursors and counters for the chat.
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

    /// The chat as `viewer` sees it.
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

    /// The message as `viewer` sees it.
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

    /// The message, as `viewer` sees it.
    pub fn presented(&self, id: &str, viewer: &str) -> Option<Message> {
        self.message(id).map(|message| self.view(message, viewer))
    }
}

/// Notes that `author` wrote in the thread, once, the first time they did.
fn join(participants: &mut HashMap<String, Vec<String>>, root: &str, author: &str) {
    let authors = participants.entry(root.to_owned()).or_default();
    if !authors.iter().any(|known| known == author) {
        authors.push(author.to_owned());
    }
}

/// Where an answer to the message goes: a direct chat answers where the
/// message is, a channel in the thread hanging on it.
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

/// A space as the services give it out.
pub fn space_view(space: &Space) -> Workspace {
    Workspace {
        id: space.id.clone(),
        name: space.name.clone(),
        member_count: u32::try_from(space.member_ids.len()).unwrap_or(u32::MAX),
    }
}

/// Who the text addresses among `members`: by the `<@id>` token, or by their
/// short name after an `@` that starts a word.
fn mentioned_by(text: &str, members: &[&Member]) -> Vec<String> {
    members
        .iter()
        .filter(|member| {
            text.contains(&format!("<@{}>", member.id)) || addresses(text, &member.name)
        })
        .map(|member| member.id.clone())
        .collect()
}

/// Whether `text` says `@name`: the `@` has to start a word and the name has
/// to end it, whatever the case. `@tim` is not Tim, and `mail@tim` is nobody.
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
