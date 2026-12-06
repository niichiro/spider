//! In-memory backend with enough seed data to exercise every screen. Its
//! members play along with what the app sends: they read it, and whoever a
//! message addresses starts typing and answers.

mod seed;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::time::Instant;

use crate::backend::{Backend, SignInError};
use crate::mentions;
use crate::model::{
    Conversation, ConversationKind, Member, Message, Preference, Session, Timestamp, Workspace,
};

use seed::{MAIN, PAVEL_LAST_READ_MINUTES_AGO};

/// How many accounts the sign-in screen offers as one-tap suggestions.
const SIGN_IN_HINTS: usize = 3;

/// How long the "server" takes with a message, in milliseconds.
const DELIVERY: u64 = 500;
/// The members read a message this long after it reached them.
const READING: u64 = 2000;
/// Whoever a message addresses starts typing this long after it, and answers
/// this long after it.
const TYPING: u64 = 1000;
const ANSWER: u64 = 4000;
/// How long a member counts as typing when nothing refreshes it.
const TYPING_WINDOW: u64 = 3000;

/// What the members answer with, in turn.
const ANSWERS: [&str; 3] = [
    "On it!",
    "Got it, thanks! 👍",
    "Sounds good, give me a few minutes.",
];

/// Who read what. The key is a chat or the root of a thread; inside, each
/// member has the number of the newest message they read, counted in the
/// order the messages arrived, from 1. Whoever never read has no entry.
type Reads = HashMap<String, HashMap<String, usize>>;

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
}

impl Chat {
    fn has_member(&self, user_id: &str) -> bool {
        self.member_ids.iter().any(|id| id == user_id)
    }
}

/// A member about to read up to `up_to`.
struct Reading {
    member: String,
    chat: String,
    thread: Option<String>,
    /// How far: the number of the message they read.
    up_to: usize,
    at: Timestamp,
}

/// A member answering a message.
struct Answer {
    member: String,
    chat: String,
    thread: Option<String>,
    typing_at: Timestamp,
    send_at: Timestamp,
    text: String,
}

/// A member typing in a chat, or in a thread, until `until`.
struct Typing {
    member: String,
    chat: String,
    thread: Option<String>,
    until: Timestamp,
}

enum Clock {
    /// Real time, counted from `from`.
    Ticking { from: Timestamp, started: Instant },
    /// Standing still; `advance` moves it.
    #[cfg(test)]
    Frozen(Timestamp),
}

pub struct MockBackend {
    workspaces: Vec<Workspace>,
    members: Vec<Member>,
    chats: Vec<Chat>,
    /// In the order they arrived; only ever appended to.
    messages: Vec<Message>,
    next_message_id: usize,
    /// (user, workspace) → the chat they were in last.
    last_opened: HashMap<(String, String), String>,
    chat_reads: Reads,
    thread_reads: Reads,
    /// The members who did something themselves. The backend plays nobody in
    /// here: their reading is their own.
    live: Vec<String>,
    /// Everything from this message on is new to the members.
    reacted: usize,
    reading: Vec<Reading>,
    answering: Vec<Answer>,
    typing: Vec<Typing>,
    answers_given: usize,
    clock: Clock,
}

impl Default for MockBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MockBackend {
    pub fn new() -> Self {
        let now = Timestamp::now();
        Self::seeded(
            now,
            Clock::Ticking {
                from: now,
                started: Instant::now(),
            },
        )
    }

    /// The backend at a moment that stands still until `advance`.
    #[cfg(test)]
    pub(super) fn frozen(now: Timestamp) -> Self {
        Self::seeded(now, Clock::Frozen(now))
    }

    /// Moves the standing clock forward.
    #[cfg(test)]
    pub(super) fn advance(&mut self, millis: u64) {
        if let Clock::Frozen(at) = &mut self.clock {
            *at = at.later(millis);
        }
    }

    fn now(&self) -> Timestamp {
        match self.clock {
            Clock::Ticking { from, started } => {
                from.later(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX))
            }
            #[cfg(test)]
            Clock::Frozen(at) => at,
        }
    }

    fn seeded(now: Timestamp, clock: Clock) -> Self {
        let mut messages = seed::history(now);
        let chats = seed::chats();
        let mut order: Vec<usize> = (0..messages.len()).collect();
        order.sort_by_key(|&index| messages[index].at);
        let mut participants: HashMap<String, Vec<String>> = HashMap::new();
        for index in order {
            let message = &messages[index];
            let chat = chats
                .iter()
                .find(|chat| chat.id == message.conversation_id)
                .expect("a seeded chat for every seeded message");
            let (root, mut others) = match &message.thread_root_id {
                None => (message.id.clone(), chat.member_ids.clone()),
                Some(root) => (
                    root.clone(),
                    participants
                        .get(root)
                        .expect("the root of a reply comes before it")
                        .clone(),
                ),
            };
            let author = message.author_id.clone();
            others.retain(|id| id != &author);
            messages[index].recipients = others;
            participants.entry(root).or_default().push(author);
        }

        let mut backend = Self {
            workspaces: seed::workspaces(),
            members: seed::members(),
            chats,
            next_message_id: messages.len() + 1,
            last_opened: seed::last_opened(),
            chat_reads: Reads::new(),
            thread_reads: Reads::new(),
            live: Vec::new(),
            reacted: messages.len(),
            reading: Vec::new(),
            answering: Vec::new(),
            typing: Vec::new(),
            answers_given: 0,
            messages,
            clock,
        };
        backend.seed_reads(now);
        backend
    }

    /// Everybody has read everything, except for the chats Pavel left unread
    /// at the moments the seed names.
    fn seed_reads(&mut self, now: Timestamp) {
        let mut chats: Reads = HashMap::new();
        for chat in &self.chats {
            let up_to = self.newest_in(&chat.id, None).map_or(0, |index| index + 1);
            let readers = chats.entry(chat.id.clone()).or_default();
            for member in &chat.member_ids {
                readers.insert(member.clone(), up_to);
            }
        }
        for (chat, minutes_ago) in PAVEL_LAST_READ_MINUTES_AGO {
            let left_at = now.minutes_ago(minutes_ago);
            // The seed lays each chat down in the order it was written.
            let up_to = self
                .messages
                .iter()
                .enumerate()
                .filter(|(_, message)| {
                    message.conversation_id == chat
                        && message.thread_root_id.is_none()
                        && message.at <= left_at
                })
                .map(|(index, _)| index + 1)
                .max()
                .unwrap_or(0);
            chats
                .entry(chat.into())
                .or_default()
                .insert(seed::PAVEL.into(), up_to);
        }
        self.chat_reads = chats;

        let mut threads: Reads = HashMap::new();
        for message in &self.messages {
            let Some(root) = message.thread_root_id.as_deref() else {
                continue;
            };
            let readers = threads.entry(root.into()).or_default();
            for member in message
                .recipients
                .iter()
                .chain(std::iter::once(&message.author_id))
            {
                readers.insert(member.clone(), 0);
            }
        }
        for (root, readers) in &mut threads {
            let up_to = self
                .newest_in(root, Some(root))
                .map_or(0, |index| index + 1);
            for read in readers.values_mut() {
                *read = up_to;
            }
        }
        self.thread_reads = threads;
    }

    fn workspace(&self, id: &str) -> Option<&Workspace> {
        self.workspaces.iter().find(|workspace| workspace.id == id)
    }

    fn chat(&self, id: &str) -> Option<&Chat> {
        self.chats.iter().find(|chat| chat.id == id)
    }

    fn mark_live(&mut self, member: &str) {
        if !self.is_live(member) {
            self.live.push(member.into());
        }
    }

    fn is_live(&self, member: &str) -> bool {
        self.live.iter().any(|id| id == member)
    }

    /// A marker only ever moves forward: a member does not unread.
    fn mark(reads: &mut Reads, place: &str, member: &str, up_to: usize) {
        reads
            .entry(place.into())
            .or_default()
            .entry(member.into())
            .and_modify(|read| *read = (*read).max(up_to))
            .or_insert(up_to);
    }

    /// How far `member` read the place; 0 when they never did.
    fn read_up_to(reads: &Reads, place: &str, member: &str) -> usize {
        reads
            .get(place)
            .and_then(|readers| readers.get(member))
            .copied()
            .unwrap_or(0)
    }

    fn read_chat(&mut self, member: &str, chat: &str, up_to: usize) {
        Self::mark(&mut self.chat_reads, chat, member, up_to);
    }

    fn read_thread(&mut self, member: &str, root: &str, up_to: usize) {
        Self::mark(&mut self.thread_reads, root, member, up_to);
    }

    /// The last message that arrived in the chat, or in the thread hanging on
    /// `root`, by its place in `messages`.
    fn newest_in(&self, chat: &str, root: Option<&str>) -> Option<usize> {
        self.messages.iter().rposition(|message| match root {
            None => message.conversation_id == chat && message.thread_root_id.is_none(),
            Some(root) => message.id == root || message.thread_root_id.as_deref() == Some(root),
        })
    }

    /// Takes in everything that has arrived in the chat, or in the thread, so
    /// far.
    fn read_all(&mut self, member: &str, chat: &str, root: Option<&str>) {
        let Some(up_to) = self.newest_in(chat, root).map(|index| index + 1) else {
            return;
        };
        match root {
            None => self.read_chat(member, chat, up_to),
            Some(root) => self.read_thread(member, root, up_to),
        }
    }

    /// Whether `member` had read the chat, or the thread, by the time the
    /// message at `index` arrived.
    fn was_read_by(&self, member: &str, index: usize) -> bool {
        let message = &self.messages[index];
        match message.thread_root_id.as_deref() {
            None => Self::read_up_to(&self.chat_reads, &message.conversation_id, member) > index,
            Some(root) => Self::read_up_to(&self.thread_reads, root, member) > index,
        }
    }

    /// The message on its way out, with who has read it filled in.
    fn presented(&self, index: usize) -> Message {
        let mut message = self.messages[index].clone();
        message.read_by = message
            .recipients
            .iter()
            .filter(|member| self.was_read_by(member, index))
            .cloned()
            .collect();
        message
    }

    /// What `member` has not read in the chat: how many messages, and how
    /// many of all that is unread, replies included, address them.
    fn unread_in(&self, chat: &Chat, member: &str) -> (u32, u32) {
        let name = self
            .member(member)
            .map_or_else(String::new, |member| member.name);
        let mut unread = (0, 0);
        for (index, message) in self.messages.iter().enumerate() {
            if message.conversation_id != chat.id || message.author_id == member {
                continue;
            }
            if self.was_read_by(member, index) {
                continue;
            }
            if message.thread_root_id.is_none() {
                unread.0 += 1;
            }
            unread.1 += u32::from(mentions::ranges(&message.text, &name).next().is_some());
        }
        unread
    }

    /// Who else a message is for: the chat it goes into, or the thread it
    /// replies in.
    fn recipients(&self, chat: &str, thread: Option<&str>, author: &str) -> Vec<String> {
        let mut recipients: Vec<String> = match thread {
            None => self
                .chat(chat)
                .map(|chat| chat.member_ids.clone())
                .unwrap_or_default(),
            Some(root) => self
                .messages
                .iter()
                .filter(|message| {
                    message.id == root || message.thread_root_id.as_deref() == Some(root)
                })
                .map(|message| message.author_id.clone())
                .collect(),
        };
        recipients.retain(|id| id != author);
        recipients.sort();
        recipients.dedup();
        recipients
    }

    /// Puts a message into the chat or the thread, as `author`, at `at`.
    fn post(
        &mut self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        author_id: &str,
        text: String,
        at: Timestamp,
        delivered_at: Option<Timestamp>,
    ) -> Message {
        self.messages.push(Message {
            id: format!("m{}", self.next_message_id),
            conversation_id: conversation_id.into(),
            thread_root_id: thread_root_id.map(Into::into),
            author_id: author_id.into(),
            at,
            text,
            edited: false,
            reactions: Vec::new(),
            delivered_at,
            recipients: self.recipients(conversation_id, thread_root_id, author_id),
            read_by: Vec::new(),
        });
        self.next_message_id += 1;
        self.presented(self.messages.len() - 1)
    }

    /// The members take the messages that are new to them as people would:
    /// they read, and whoever a message addresses answers it.
    fn play_along(&mut self) {
        let first_new = self.reacted;
        let fresh = self.messages[first_new..].to_vec();
        self.reacted = self.messages.len();
        for (seen, message) in fresh.iter().enumerate() {
            let read_at = message.at.later(DELIVERY + READING);
            for member in &message.recipients {
                if self.is_live(member) {
                    continue;
                }
                self.reading.push(Reading {
                    member: member.clone(),
                    chat: message.conversation_id.clone(),
                    thread: message.thread_root_id.clone(),
                    up_to: first_new + seen + 1,
                    at: read_at,
                });
            }
            for (member, thread) in self.answered_by(message) {
                let text = self.next_answer();
                self.answering.push(Answer {
                    member,
                    chat: message.conversation_id.clone(),
                    thread,
                    typing_at: message.at.later(TYPING),
                    send_at: message.at.later(ANSWER),
                    text,
                });
            }
        }
    }

    /// The members who answer `message`, and where: the partner of a direct
    /// chat, and in a channel whoever it addresses, in its thread. Members
    /// who are at the keyboard answer for themselves.
    fn answered_by(&self, message: &Message) -> Vec<(String, Option<String>)> {
        let Some(chat) = self.chat(&message.conversation_id) else {
            return Vec::new();
        };
        let played = |member: &str| member != message.author_id && !self.is_live(member);
        match chat.kind {
            ConversationKind::Direct => chat
                .partner_id
                .iter()
                .filter(|partner| played(partner))
                .map(|partner| (partner.clone(), message.thread_root_id.clone()))
                .collect(),
            ConversationKind::Channel => {
                let thread = Some(
                    message
                        .thread_root_id
                        .clone()
                        .unwrap_or_else(|| message.id.clone()),
                );
                self.members
                    .iter()
                    .filter(|member| {
                        chat.has_member(&member.id)
                            && played(&member.id)
                            && mentions::ranges(&message.text, &member.name)
                                .next()
                                .is_some()
                    })
                    .map(|member| (member.id.clone(), thread.clone()))
                    .collect()
            }
        }
    }

    fn next_answer(&mut self) -> String {
        let text = ANSWERS[self.answers_given % ANSWERS.len()];
        self.answers_given += 1;
        text.into()
    }

    fn start_typing(&mut self, member: &str, chat: &str, thread: Option<&str>, until: Timestamp) {
        self.typing.retain(|typing| {
            typing.member != member || typing.chat != chat || typing.thread.as_deref() != thread
        });
        self.typing.push(Typing {
            member: member.into(),
            chat: chat.into(),
            thread: thread.map(Into::into),
            until,
        });
    }

    fn present_chat(&self, chat: &Chat, user_id: &str) -> Conversation {
        // A direct chat is named after the other person and described by what
        // they do: whoever that is, for whoever is looking.
        let partner = match chat.kind {
            ConversationKind::Direct => chat
                .member_ids
                .iter()
                .find(|id| id.as_str() != user_id)
                .and_then(|id| self.member(id)),
            ConversationKind::Channel => None,
        };
        let (unread, mentions) = self.unread_in(chat, user_id);
        Conversation {
            id: chat.id.clone(),
            kind: chat.kind,
            name: partner
                .as_ref()
                .map_or_else(|| chat.name.clone(), |partner| partner.full_name.clone()),
            topic: partner
                .as_ref()
                .map_or_else(|| chat.topic.clone(), |partner| partner.title.clone()),
            partner_id: partner.as_ref().map(|partner| partner.id.clone()),
            member_ids: chat.member_ids.clone(),
            is_private: chat.is_private,
            favorite: chat.starred.iter().any(|id| id == user_id),
            muted: chat.muted.iter().any(|id| id == user_id),
            unread,
            mentions,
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
        let Some(chat) = self.chats.iter().find(|chat| chat.id == conversation_id) else {
            return;
        };
        let workspace_id = chat.workspace_id.clone();
        self.mark_live(user_id);
        self.read_all(user_id, conversation_id, None);
        self.last_opened.insert(
            (user_id.to_string(), workspace_id),
            conversation_id.to_string(),
        );
    }

    fn mark_thread_read(&mut self, user_id: &str, root_id: &str) {
        self.mark_live(user_id);
        self.read_all(user_id, root_id, Some(root_id));
    }

    fn sync(&mut self) {
        let now = self.now();
        // The "server" takes its time with what was sent to it.
        for message in &mut self.messages {
            if message.delivered_at.is_none() && message.at.later(DELIVERY) <= now {
                message.delivered_at = Some(message.at.later(DELIVERY));
            }
        }
        self.play_along();
        // Reads fall due.
        for reading in std::mem::take(&mut self.reading) {
            if reading.at > now {
                self.reading.push(reading);
                continue;
            }
            match &reading.thread {
                None => self.read_chat(&reading.member, &reading.chat, reading.up_to),
                Some(root) => self.read_thread(&reading.member, root, reading.up_to),
            }
        }
        // Typing starts, answers arrive; the answers are messages to take as well.
        let starts: Vec<(String, String, Option<String>, Timestamp)> = self
            .answering
            .iter()
            .filter(|answer| answer.typing_at <= now)
            .map(|answer| {
                (
                    answer.member.clone(),
                    answer.chat.clone(),
                    answer.thread.clone(),
                    answer.send_at,
                )
            })
            .collect();
        for (member, chat, thread, until) in starts {
            self.start_typing(&member, &chat, thread.as_deref(), until);
        }
        for answer in std::mem::take(&mut self.answering) {
            if answer.send_at > now {
                self.answering.push(answer);
                continue;
            }
            self.post(
                &answer.chat,
                answer.thread.as_deref(),
                &answer.member,
                answer.text,
                answer.send_at,
                Some(answer.send_at),
            );
        }
        self.play_along();
        // The moment the answer arrives, its author is no longer typing.
        self.typing.retain(|typing| typing.until > now);
    }

    fn typing(
        &self,
        user_id: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
    ) -> Vec<Member> {
        let now = self.now();
        self.typing
            .iter()
            .filter(|typing| {
                typing.chat == conversation_id
                    && typing.thread.as_deref() == thread_root_id
                    && typing.member != user_id
                    && typing.until > now
            })
            .filter_map(|typing| self.member(&typing.member))
            .collect()
    }

    fn set_typing(
        &mut self,
        user_id: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        typing: bool,
    ) {
        self.mark_live(user_id);
        if typing {
            self.start_typing(
                user_id,
                conversation_id,
                thread_root_id,
                self.now().later(TYPING_WINDOW),
            );
        } else {
            self.typing.retain(|typing| {
                typing.member != user_id
                    || typing.chat != conversation_id
                    || typing.thread.as_deref() != thread_root_id
            });
        }
    }

    fn history(&self, conversation_id: &str) -> Vec<Message> {
        let mut history: Vec<Message> = self
            .messages
            .iter()
            .enumerate()
            .filter(|(_, message)| message.conversation_id == conversation_id)
            .map(|(index, _)| self.presented(index))
            .collect();
        history.sort_by_key(|message| message.at);
        history
    }

    fn thread(&self, root_id: &str) -> Vec<Message> {
        let mut replies: Vec<Message> = self
            .messages
            .iter()
            .enumerate()
            .filter(|(_, message)| message.thread_root_id.as_deref() == Some(root_id))
            .map(|(index, _)| self.presented(index))
            .collect();
        replies.sort_by_key(|message| message.at);
        replies
    }

    fn message(&self, id: &str) -> Option<Message> {
        self.messages
            .iter()
            .position(|message| message.id == id)
            .map(|index| self.presented(index))
    }

    fn unread_replies(&self, user_id: &str, root_id: &str) -> u32 {
        let unread = self
            .messages
            .iter()
            .enumerate()
            .filter(|(index, message)| {
                message.thread_root_id.as_deref() == Some(root_id)
                    && message
                        .recipients
                        .iter()
                        .any(|recipient| recipient == user_id)
                    && !self.was_read_by(user_id, *index)
            })
            .count();
        u32::try_from(unread).unwrap_or(u32::MAX)
    }

    fn send(
        &mut self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        author_id: &str,
        text: String,
    ) -> Message {
        self.mark_live(author_id);
        let at = self.now();
        self.post(conversation_id, thread_root_id, author_id, text, at, None)
    }

    fn toggle_reaction(&mut self, message_id: &str, emoji: &str, user_id: &str) -> Option<Message> {
        self.mark_live(user_id);
        let index = self
            .messages
            .iter()
            .position(|message| message.id == message_id)?;
        self.messages[index].toggle_reaction(emoji, user_id);
        Some(self.presented(index))
    }

    fn set_preference(
        &mut self,
        user_id: &str,
        conversation_id: &str,
        preference: Preference,
        value: bool,
    ) {
        self.mark_live(user_id);
        let Some(chat) = self
            .chats
            .iter_mut()
            .find(|chat| chat.id == conversation_id)
        else {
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
        self.mark_live(user_id);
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
    chat.kind == ConversationKind::Direct
        && chat.partner_id.as_deref() == Some(partner_id)
        && chat.has_member(user_id)
}

fn is_email(address: &str) -> bool {
    address.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
    }) && !address.chars().any(char::is_whitespace)
}
