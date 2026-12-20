use std::collections::{HashMap, HashSet};
use std::time::Duration;

use jiff::Timestamp;
use tokio::time::Instant;

use crate::model::{Conversation, ConversationKind, Member, Message, Preference, Presence};
use crate::presenter::{ConversationRow, MemberRow, MessageRow, Presenter};
use crate::{Change, RowOp};

/// Time labels change on the minute.
const MINUTE: Duration = Duration::from_secs(60);

/// What a row is made from, so that a list of it can be shown.
pub(crate) trait Source {
    type Row: Clone + PartialEq;
    fn id(&self) -> &str;
    fn row_id(row: &Self::Row) -> &str;
}

impl Source for Message {
    type Row = MessageRow;

    fn id(&self) -> &str {
        &self.id
    }

    fn row_id(row: &MessageRow) -> &str {
        &row.id
    }
}

impl Source for Conversation {
    type Row = ConversationRow;

    fn id(&self) -> &str {
        &self.id
    }

    fn row_id(row: &ConversationRow) -> &str {
        &row.id
    }
}

impl Source for Member {
    type Row = MemberRow;

    fn id(&self) -> &str {
        &self.id
    }

    fn row_id(row: &MemberRow) -> &str {
        &row.id
    }
}

/// The rows of one list the UI shows.
pub(crate) struct Rows<S: Source> {
    rows: Vec<S::Row>,
}

impl<S: Source> Default for Rows<S> {
    fn default() -> Self {
        Self { rows: Vec::new() }
    }
}

impl<S: Source> Rows<S> {
    pub fn get(&self) -> &[S::Row] {
        &self.rows
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|row| S::row_id(row) == id)
    }

    /// The row at `at` as it stands now; told of when it came out different.
    pub fn set(&mut self, at: usize, row: S::Row) -> Option<RowOp<S::Row>> {
        if self.rows[at] == row {
            return None;
        }
        self.rows[at] = row.clone();
        Some(RowOp::Set { at, row })
    }

    /// A row that was not there, put after all the others.
    pub fn push(&mut self, row: S::Row) -> RowOp<S::Row> {
        let at = self.rows.len();
        self.rows.push(row.clone());
        RowOp::Insert { at, row }
    }

    /// Puts `sources` in place of what was shown and tells what to do with
    /// the rows. `make` makes the row at an index of the new list; it is asked
    /// only where `changed` says so of the source, or where the row is new —
    /// and a row is told of only when it came out different.
    pub fn show<'a>(
        &mut self,
        sources: impl IntoIterator<Item = &'a S>,
        changed: impl Fn(&S) -> bool,
        make: impl Fn(usize) -> S::Row,
    ) -> Vec<RowOp<S::Row>>
    where
        S: 'a,
    {
        let sources: Vec<&S> = sources.into_iter().collect();
        let old = &self.rows;
        // What both lists have at their ends stays where it is; what is between
        // is taken out and put in again.
        let head = old
            .iter()
            .zip(&sources)
            .take_while(|(row, source)| S::row_id(row) == source.id())
            .count();
        let tail = old
            .iter()
            .rev()
            .zip(sources.iter().rev())
            .take_while(|(row, source)| S::row_id(row) == source.id())
            .count()
            .min(old.len() - head)
            .min(sources.len() - head);
        let mut ops = Vec::new();
        for at in (head..old.len() - tail).rev() {
            ops.push(RowOp::Remove { at });
        }
        let mut rows = Vec::with_capacity(sources.len());
        for (at, source) in sources.iter().enumerate() {
            let stays = at < head || at >= sources.len() - tail;
            if !stays {
                let row = make(at);
                ops.push(RowOp::Insert {
                    at,
                    row: row.clone(),
                });
                rows.push(row);
                continue;
            }
            // Where the row was: the tail of the list is counted from its end.
            let was = if at < head {
                at
            } else {
                old.len() - (sources.len() - at)
            };
            let was = &old[was];
            let row = if changed(source) {
                make(at)
            } else {
                was.clone()
            };
            if row != *was {
                ops.push(RowOp::Set {
                    at,
                    row: row.clone(),
                });
            }
            rows.push(row);
        }
        self.rows = rows;
        ops
    }

    /// The rows as they stand, made anew; told of are only those that came out different.
    pub fn remade(&mut self, make: impl Fn(usize) -> S::Row) -> Vec<RowOp<S::Row>> {
        let mut ops = Vec::new();
        for (at, old) in self.rows.iter_mut().enumerate() {
            let row = make(at);
            if row != *old {
                ops.push(RowOp::Set {
                    at,
                    row: row.clone(),
                });
                *old = row;
            }
        }
        ops
    }
}

/// The open chat as the UI shows it, with the thread beside it.
struct OpenChat {
    conversation_id: String,
    /// Oldest first; what is still on its way comes at the end.
    messages: Vec<Message>,
    rows: Rows<Message>,
    has_older: bool,
    thread: Option<OpenThread>,
}

struct OpenThread {
    root: Message,
    root_row: MessageRow,
    replies: Vec<Message>,
    rows: Rows<Message>,
    has_older: bool,
}

/// What the UI is shown: whom the member knows, the chats, and the one that is
/// open — as rows, made once and told of as they change.
pub(crate) struct Screen {
    /// A placeholder while nobody is in.
    me: Member,
    /// The member's own row, as it was last told of.
    me_row: Option<MemberRow>,
    members: HashMap<String, Member>,
    conversations: Vec<Conversation>,
    member_rows: Rows<Member>,
    channels: Rows<Conversation>,
    directs: Rows<Conversation>,
    favorites: Rows<Conversation>,
    /// The row of the open chat, as it was last told of.
    active: Option<ConversationRow>,
    /// Who a `@` can address in the open chat, as last told of.
    mention_rows: Vec<MemberRow>,
    chat: Option<OpenChat>,
    mention_color: u32,
    /// When the time labels of what is shown are looked at again.
    relabel_at: Option<Instant>,
}

impl Screen {
    pub fn new(mention_color: u32) -> Self {
        Self {
            me: Member::placeholder(""),
            me_row: None,
            members: HashMap::new(),
            conversations: Vec::new(),
            member_rows: Rows::default(),
            channels: Rows::default(),
            directs: Rows::default(),
            favorites: Rows::default(),
            active: None,
            mention_rows: Vec::new(),
            chat: None,
            mention_color,
            relabel_at: None,
        }
    }

    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members.get(id)
    }

    /// Everybody the member knows, by id.
    pub fn members(&self) -> &HashMap<String, Member> {
        &self.members
    }

    /// The first channel of the list, for when nothing else is open.
    pub fn first_channel(&self) -> Option<&str> {
        self.conversations
            .iter()
            .find(|conversation| conversation.kind == ConversationKind::Channel)
            .map(|conversation| conversation.id.as_str())
    }

    fn looking(&self) -> Presenter<'_> {
        Presenter::looking(&self.me, &self.members, self.mention_color)
    }

    /// The member's own row, when it stands differently from what was told of.
    fn me_told(&mut self) -> Option<Change> {
        let row = self.looking().member(&self.me);
        if self.me_row.as_ref() != Some(&row) {
            self.me_row = Some(row.clone());
            return Some(Change::Me(row));
        }
        None
    }

    /// Nobody is in: nothing of the workspace is shown.
    pub fn signed_out(&mut self) {
        *self = Self::new(self.mention_color);
    }

    /// The member is in: the screen starts with them.
    pub fn signed_in(&mut self, me: Member, workspace: &str) -> Change {
        let row = self.looking().member(&me);
        self.me = me;
        self.me_row = Some(row.clone());
        Change::SignedIn {
            me: row,
            workspace: workspace.to_owned(),
        }
    }

    /// The whole list: it takes the place of whoever was known.
    pub fn members_listed(&mut self, listed: &[Member]) -> Vec<Change> {
        self.members = listed
            .iter()
            .map(|member| (member.id.clone(), member.clone()))
            .collect();
        let me = self.me.id.clone();
        if let Some(me) = listed.iter().find(|member| member.id == me) {
            self.me = me.clone();
        }
        let mut changes = Vec::new();
        changes.extend(self.me_told());
        let view = Presenter::looking(&self.me, &self.members, self.mention_color);
        let ops = self
            .member_rows
            .show(listed, |_| true, |at| view.member(&listed[at]));
        if !ops.is_empty() {
            changes.push(Change::Members(ops));
        }
        // A direct chat is named after its partner.
        let named: Vec<String> = self
            .conversations
            .iter()
            .filter(|conversation| {
                conversation
                    .partner_id
                    .as_ref()
                    .is_some_and(|partner| self.members.contains_key(partner))
            })
            .map(|conversation| conversation.id.clone())
            .collect();
        changes.extend(self.conversations_told(|conversation| named.contains(&conversation.id)));
        changes.extend(self.mentions_told());
        changes
    }

    /// One told of again is shown as they are now.
    pub fn member_updated(&mut self, member: Member) -> Vec<Change> {
        let id = member.id.clone();
        self.members.insert(id.clone(), member.clone());
        if id == self.me.id {
            self.me = member;
        }
        self.member_told(&id)
    }

    /// One is where they are now, and is shown so — of whom the directory knows.
    pub fn presence_changed(&mut self, member_id: &str, presence: Presence) -> Vec<Change> {
        let Some(member) = self.members.get_mut(member_id) else {
            return Vec::new();
        };
        member.presence = presence;
        if member_id == self.me.id {
            self.me.presence = presence;
        }
        self.member_told(member_id)
    }

    /// Who stands in the directory is told of as they are there now.
    fn member_told(&mut self, id: &str) -> Vec<Change> {
        let mut changes: Vec<Change> = self.me_told().into_iter().collect();
        let Some(member) = self.members.get(id) else {
            return changes;
        };
        let row = self.looking().member(member);
        let ops = match self.member_rows.position(id) {
            Some(at) => self.member_rows.set(at, row).into_iter().collect(),
            None => vec![self.member_rows.push(row)],
        };
        if !ops.is_empty() {
            changes.push(Change::Members(ops));
        }
        changes.extend(
            self.conversations_told(|conversation| conversation.partner_id.as_deref() == Some(id)),
        );
        changes.extend(self.mentions_told());
        changes
    }

    /// The whole list: it takes the place of whatever was known.
    pub fn conversations_listed(&mut self, listed: Vec<Conversation>) -> Vec<Change> {
        self.conversations = listed;
        let mut changes = self.conversations_told(|_| true);
        changes.extend(self.active_told());
        changes.extend(self.mentions_told());
        changes
    }

    /// A chat as it stands now, one that is new included.
    pub fn conversation_updated(&mut self, told: Conversation) -> Vec<Change> {
        let id = told.id.clone();
        match self.conversations.iter_mut().find(|known| known.id == id) {
            Some(known) => *known = told,
            None => self.conversations.push(told),
        }
        let mut changes = self.conversations_told(|conversation| conversation.id == id);
        changes.extend(self.active_told());
        changes.extend(self.mentions_told());
        changes
    }

    pub fn conversation_removed(&mut self, id: &str) -> Vec<Change> {
        self.conversations.retain(|known| known.id != id);
        let mut changes = self.conversations_told(|_| false);
        changes.extend(self.active_told());
        changes.extend(self.mentions_told());
        changes
    }

    /// Whether the member knows the chat.
    pub fn knows(&self, conversation_id: &str) -> bool {
        self.conversations
            .iter()
            .any(|conversation| conversation.id == conversation_id)
    }

    /// What the preference of a chat would be set to if it were toggled now;
    /// `None` of a chat the member does not know.
    pub fn toggled(&self, conversation_id: &str, preference: Preference) -> Option<bool> {
        self.conversations
            .iter()
            .find(|conversation| conversation.id == conversation_id)
            .map(|conversation| !conversation.preference(preference))
    }

    /// The three lists of the sidebar as they stand; `touched` says which
    /// chats may show differently now.
    fn conversations_told(&mut self, touched: impl Fn(&Conversation) -> bool) -> Vec<Change> {
        let view = Presenter::looking(&self.me, &self.members, self.mention_color);
        let listed = |kept: fn(&Conversation) -> bool| -> Vec<&Conversation> {
            self.conversations
                .iter()
                .filter(|conversation| kept(conversation))
                .collect()
        };
        let mut changes = Vec::new();
        let mut show = |rows: &mut Rows<Conversation>,
                        listed: Vec<&Conversation>,
                        change: fn(Vec<RowOp<ConversationRow>>) -> Change| {
            let ops = rows.show(
                listed.iter().copied(),
                |conversation| touched(conversation),
                |at| view.conversation(listed[at]),
            );
            if !ops.is_empty() {
                changes.push(change(ops));
            }
        };
        show(
            &mut self.channels,
            listed(|conversation| conversation.kind == ConversationKind::Channel),
            Change::Channels,
        );
        show(
            &mut self.directs,
            listed(|conversation| conversation.kind == ConversationKind::Direct),
            Change::Directs,
        );
        show(
            &mut self.favorites,
            listed(|conversation| conversation.favorite),
            Change::Favorites,
        );
        changes
    }

    /// The header of the open chat, when it stands differently.
    fn active_told(&mut self) -> Option<Change> {
        let Some(chat) = &self.chat else {
            self.active = None;
            return None;
        };
        let conversation = self
            .conversations
            .iter()
            .find(|conversation| conversation.id == chat.conversation_id)?;
        let row = Presenter::looking(&self.me, &self.members, self.mention_color)
            .conversation(conversation);
        if self.active.as_ref() != Some(&row) {
            self.active = Some(row.clone());
            return Some(Change::ActiveConversation(row));
        }
        None
    }

    /// Who a `@` can address in the open chat, as the member knows them now.
    fn mentions_told(&mut self) -> Option<Change> {
        let Some(chat) = &self.chat else {
            return None;
        };
        let conversation = self
            .conversations
            .iter()
            .find(|conversation| conversation.id == chat.conversation_id)?;
        let view = Presenter::looking(&self.me, &self.members, self.mention_color);
        let rows: Vec<MemberRow> = conversation
            .member_ids
            .iter()
            .filter_map(|id| self.members.get(id))
            .map(|member| view.member(member))
            .collect();
        if rows != self.mention_rows {
            self.mention_rows = rows.clone();
            return Some(Change::MentionCandidates(rows));
        }
        None
    }

    /// The open chat as the cache holds it: it takes the place of what was shown.
    pub fn chat_opened(
        &mut self,
        conversation_id: &str,
        messages: Vec<Message>,
        has_older: bool,
    ) -> Vec<Change> {
        if self.chat.as_ref().map(|chat| chat.conversation_id.as_str()) != Some(conversation_id) {
            self.chat = Some(OpenChat {
                conversation_id: conversation_id.to_owned(),
                messages: Vec::new(),
                rows: Rows::default(),
                has_older,
                thread: None,
            });
        }
        let Some(chat) = &mut self.chat else {
            return Vec::new();
        };
        let OpenChat {
            messages: shown,
            rows,
            has_older: kept,
            ..
        } = chat;
        *shown = messages;
        *kept = has_older;
        let view = Presenter::looking(&self.me, &self.members, self.mention_color);
        let ops = rows.show(
            shown.iter(),
            |_| true,
            |at| view.message(&shown[at], before(shown, at)),
        );
        self.plan_relabel();
        let mut changes = vec![Change::ChatOpened {
            conversation_id: conversation_id.to_owned(),
            ops,
            has_older,
        }];
        changes.extend(self.active_told());
        changes.extend(self.mentions_told());
        changes
    }

    /// What was touched is shown as it stands; told of are only the rows that
    /// came out different.
    pub fn chat_touched(&mut self, upserted: Vec<Message>, removed: Vec<String>) -> Option<Change> {
        let Some(chat) = &mut self.chat else {
            return None;
        };
        let OpenChat { messages, rows, .. } = chat;
        let changed = merge(messages, upserted, removed);
        let view = Presenter::looking(&self.me, &self.members, self.mention_color);
        let ops = rows.show(
            messages.iter(),
            |message| changed.contains(&message.id),
            |at| view.message(&messages[at], before(messages, at)),
        );
        (!ops.is_empty()).then_some(Change::ChatChanged(ops))
    }

    /// A page older than what is shown, put before it.
    pub fn chat_prepended(&mut self, mut older: Vec<Message>, has_older: bool) -> Option<Change> {
        let Some(chat) = &mut self.chat else {
            return None;
        };
        let OpenChat {
            messages,
            rows,
            has_older: kept,
            ..
        } = chat;
        // The first of what was shown may be folded into the page now.
        let mut changed: HashSet<String> = older.iter().map(|message| message.id.clone()).collect();
        changed.extend(messages.first().map(|message| message.id.clone()));
        older.append(messages);
        *messages = older;
        *kept = has_older;
        let view = Presenter::looking(&self.me, &self.members, self.mention_color);
        let ops = rows.show(
            messages.iter(),
            |message| changed.contains(&message.id),
            |at| view.message(&messages[at], before(messages, at)),
        );
        Some(Change::ChatPrepended { ops, has_older })
    }

    /// The chat that was open is open no more, and nothing took its place.
    pub fn chat_closed(&mut self) -> Option<Change> {
        if self.chat.take().is_some() {
            self.active = None;
            self.mention_rows.clear();
            self.relabel_at = None;
            return Some(Change::ChatClosed);
        }
        None
    }

    /// The thread beside the open chat as the cache holds it: it takes the
    /// place of what was shown.
    pub fn thread_opened(
        &mut self,
        root: Message,
        replies: Vec<Message>,
        has_older: bool,
    ) -> Option<Change> {
        let Some(chat) = &mut self.chat else {
            return None;
        };
        let view = Presenter::looking(&self.me, &self.members, self.mention_color);
        let root_row = view.message(&root, None);
        let rows = match chat.thread.take() {
            Some(thread) if thread.root.id == root.id => thread.rows,
            _ => Rows::default(),
        };
        let mut thread = OpenThread {
            root,
            root_row,
            replies,
            rows,
            has_older,
        };
        let OpenThread { replies, rows, .. } = &mut thread;
        let ops = rows.show(
            replies.iter(),
            |_| true,
            |at| view.message(&replies[at], before(replies, at)),
        );
        let root = thread.root_row.clone();
        chat.thread = Some(thread);
        Some(Change::ThreadOpened {
            root,
            ops,
            has_older,
        })
    }

    /// What was touched is shown as it stands: the root beside the chat, and the replies.
    pub fn thread_touched(
        &mut self,
        upserted: Vec<Message>,
        removed: Vec<String>,
    ) -> Option<Change> {
        let Some(chat) = &mut self.chat else {
            return None;
        };
        let Some(thread) = &mut chat.thread else {
            return None;
        };
        let OpenThread {
            root,
            root_row,
            replies,
            rows,
            ..
        } = thread;
        let view = Presenter::looking(&self.me, &self.members, self.mention_color);
        let mut root_told = None;
        let mut came = Vec::new();
        for message in upserted {
            if message.id == root.id {
                *root = message;
                let row = view.message(root, None);
                if row != *root_row {
                    *root_row = row.clone();
                    root_told = Some(row);
                }
            } else {
                came.push(message);
            }
        }
        // The root is shown beside the chat, not among the replies.
        let gone: Vec<String> = removed.into_iter().filter(|id| *id != root.id).collect();
        let changed = merge(replies, came, gone);
        let ops = rows.show(
            replies.iter(),
            |message| changed.contains(&message.id),
            |at| view.message(&replies[at], before(replies, at)),
        );
        (root_told.is_some() || !ops.is_empty()).then_some(Change::ThreadChanged {
            root: root_told,
            ops,
        })
    }

    /// A page of older replies, put before them.
    pub fn thread_prepended(&mut self, mut older: Vec<Message>, has_older: bool) -> Option<Change> {
        let Some(chat) = &mut self.chat else {
            return None;
        };
        let Some(thread) = &mut chat.thread else {
            return None;
        };
        let OpenThread {
            replies,
            rows,
            has_older: kept,
            ..
        } = thread;
        // The first of what was shown may be folded into the page now.
        let mut changed: HashSet<String> = older.iter().map(|message| message.id.clone()).collect();
        changed.extend(replies.first().map(|message| message.id.clone()));
        older.append(replies);
        *replies = older;
        *kept = has_older;
        let view = Presenter::looking(&self.me, &self.members, self.mention_color);
        let ops = rows.show(
            replies.iter(),
            |message| changed.contains(&message.id),
            |at| view.message(&replies[at], before(replies, at)),
        );
        Some(Change::ThreadPrepended { ops, has_older })
    }

    /// The core let go of the thread: what was shown of it goes.
    pub fn thread_closed(&mut self) -> Option<Change> {
        self.chat
            .as_mut()
            .and_then(|chat| chat.thread.take())
            .is_some()
            .then_some(Change::ThreadClosed)
    }

    /// Whether the member's `emoji` is on the message shown; `None` of a
    /// message that is not shown.
    pub fn reaction_on(&self, message_id: &str, emoji: &str) -> Option<bool> {
        let chat = self.chat.as_ref()?;
        let in_thread = chat
            .thread
            .iter()
            .flat_map(|thread| std::iter::once(&thread.root_row).chain(thread.rows.get()));
        let mine = |row: &MessageRow| {
            row.reactions
                .iter()
                .any(|reaction| reaction.emoji == emoji && reaction.mine)
        };
        chat.rows
            .get()
            .iter()
            .chain(in_thread)
            .find(|row| row.id == message_id)
            .map(mine)
    }

    /// When the time labels of what is shown are looked at again: the next
    /// minute, while a chat is open.
    pub fn relabel_at(&self) -> Option<Instant> {
        self.relabel_at
    }

    fn plan_relabel(&mut self) {
        self.relabel_at = Some(Instant::now() + until_next_minute(Timestamp::now()));
    }

    /// The rows of what is shown whose time labels stand differently now are
    /// told of.
    pub fn relabel(&mut self) -> Vec<Change> {
        let Some(chat) = &mut self.chat else {
            return Vec::new();
        };
        let view = Presenter::looking(&self.me, &self.members, self.mention_color);
        let OpenChat {
            messages,
            rows,
            thread,
            ..
        } = chat;
        let mut changes = Vec::new();
        let ops = rows.remade(|at| view.message(&messages[at], before(messages, at)));
        if !ops.is_empty() {
            changes.push(Change::ChatChanged(ops));
        }
        if let Some(thread) = thread {
            let OpenThread {
                root,
                root_row,
                replies,
                rows,
                ..
            } = thread;
            let mut root_told = None;
            let row = view.message(root, None);
            if row != *root_row {
                *root_row = row.clone();
                root_told = Some(row);
            }
            let ops = rows.remade(|at| view.message(&replies[at], before(replies, at)));
            if root_told.is_some() || !ops.is_empty() {
                changes.push(Change::ThreadChanged {
                    root: root_told,
                    ops,
                });
            }
        }
        self.plan_relabel();
        changes
    }
}

/// The message before the one at `at`, as its row is folded after it.
fn before(messages: &[Message], at: usize) -> Option<&Message> {
    at.checked_sub(1).and_then(|before| messages.get(before))
}

/// Puts what came in place of what was shown, oldest first; gives the ids of
/// the messages whose rows may stand differently now.
fn merge(
    messages: &mut Vec<Message>,
    upserted: Vec<Message>,
    removed: Vec<String>,
) -> HashSet<String> {
    let came: HashSet<String> = upserted.iter().map(|message| message.id.clone()).collect();
    let mut changed = came.clone();
    for id in &removed {
        if let Some(at) = messages.iter().position(|message| &message.id == id) {
            messages.remove(at);
            // What follows may now be folded into another one.
            changed.extend(messages.get(at).map(|next| next.id.clone()));
        }
    }
    for message in upserted {
        match messages.iter().position(|kept| kept.id == message.id) {
            Some(at) => messages[at] = message,
            None => messages.push(message),
        }
    }
    messages.sort_by_key(sort_key);
    // What follows a message that came may be folded into it now, or no more.
    let followers = (0..messages.len().saturating_sub(1))
        .filter(|at| came.contains(&messages[*at].id))
        .map(|at| messages[at + 1].id.clone());
    changed.extend(followers);
    changed
}

fn sort_key(message: &Message) -> (bool, u64, Timestamp) {
    (
        message.server_sequence_id.is_none(),
        message.server_sequence_id.unwrap_or(0),
        message.created_at,
    )
}

/// How long until the next whole minute: time labels change on minute marks.
fn until_next_minute(now: Timestamp) -> Duration {
    let past = Duration::from_secs(now.as_second().rem_euclid(60) as u64)
        + Duration::from_nanos(now.subsec_nanosecond() as u64);
    MINUTE.saturating_sub(past)
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;

    use super::{Rows, Source, until_next_minute};
    use crate::RowOp;

    #[derive(Clone, Debug, PartialEq)]
    struct Word(String);

    /// The row of a word: the word, and what it says of the one before it — as a message folds.
    #[derive(Clone, Debug, PartialEq)]
    struct Line {
        word: String,
        said: String,
    }

    impl Source for Word {
        type Row = Line;

        fn id(&self) -> &str {
            &self.0
        }

        fn row_id(row: &Line) -> &str {
            &row.word
        }
    }

    fn line(word: &str, said: &str) -> Line {
        Line {
            word: word.to_owned(),
            said: said.to_owned(),
        }
    }

    fn shown(rows: &mut Rows<Word>, words: &[&str], changed: &[&str]) -> Vec<RowOp<Line>> {
        let sources: Vec<Word> = words.iter().map(|word| Word((*word).to_owned())).collect();
        rows.show(
            &sources,
            |word| changed.contains(&word.0.as_str()),
            |at| {
                let after = at
                    .checked_sub(1)
                    .map(|before| sources[before].0.as_str())
                    .unwrap_or("nothing");
                line(&sources[at].0, &format!("{} after {after}", sources[at].0))
            },
        )
    }

    /// What the rows that came in or were made anew say, and where they stand.
    fn said(ops: &[RowOp<Line>]) -> Vec<(usize, String)> {
        ops.iter()
            .filter_map(|op| match op {
                RowOp::Insert { at, row } | RowOp::Set { at, row } => Some((*at, row.said.clone())),
                RowOp::Remove { .. } => None,
            })
            .collect()
    }

    /// What the rows say, from the first to the last.
    fn all(rows: &Rows<Word>) -> Vec<&str> {
        rows.get().iter().map(|row| row.said.as_str()).collect()
    }

    #[test]
    fn a_list_from_nothing_is_put_in_row_by_row() {
        let mut rows = Rows::default();
        let ops = shown(&mut rows, &["a", "b"], &[]);
        assert_eq!(
            said(&ops),
            [
                (0, "a after nothing".to_owned()),
                (1, "b after a".to_owned())
            ],
            "{ops:?}"
        );
        assert_eq!(all(&rows), ["a after nothing", "b after a"]);
    }

    #[test]
    fn what_comes_in_the_middle_pushes_the_rest_down_and_what_follows_folds_after_it() {
        let mut rows = Rows::default();
        shown(&mut rows, &["a", "c"], &[]);
        // What came, and what follows it: that one may be folded into another now.
        let ops = shown(&mut rows, &["a", "b", "c"], &["b", "c"]);
        assert_eq!(
            said(&ops),
            [(1, "b after a".to_owned()), (2, "c after b".to_owned())],
            "{ops:?}"
        );
        assert_eq!(all(&rows), ["a after nothing", "b after a", "c after b"]);
    }

    #[test]
    fn what_goes_takes_its_row_with_it_and_what_follows_is_looked_at_again() {
        let mut rows = Rows::default();
        shown(&mut rows, &["a", "b", "c"], &[]);
        let mut ops = shown(&mut rows, &["a", "c"], &["c"]);
        assert_eq!(
            ops.remove(0),
            RowOp::Remove { at: 1 },
            "the row that went is taken out first"
        );
        assert_eq!(said(&ops), [(1, "c after a".to_owned())], "{ops:?}");
        assert_eq!(all(&rows), ["a after nothing", "c after a"]);
    }

    #[test]
    fn a_row_that_stays_is_told_of_only_when_it_came_out_different() {
        let mut rows = Rows::default();
        shown(&mut rows, &["a", "b"], &[]);
        assert!(shown(&mut rows, &["a", "b"], &[]).is_empty());
        let ops = rows.remade(|at| line(["a", "b"][at], &format!("again {at}")));
        assert_eq!(
            said(&ops),
            [(0, "again 0".to_owned()), (1, "again 1".to_owned())]
        );
        assert!(
            rows.remade(|at| line(["a", "b"][at], &format!("again {at}")))
                .is_empty()
        );
    }

    #[test]
    fn a_row_that_moved_is_taken_out_and_put_in_where_it_went() {
        let mut rows = Rows::default();
        shown(&mut rows, &["a", "b", "c"], &[]);
        let ops = shown(&mut rows, &["c", "a", "b"], &[]);
        assert_eq!(
            ops,
            [
                RowOp::Remove { at: 2 },
                RowOp::Remove { at: 1 },
                RowOp::Remove { at: 0 },
                RowOp::Insert {
                    at: 0,
                    row: line("c", "c after nothing")
                },
                RowOp::Insert {
                    at: 1,
                    row: line("a", "a after c")
                },
                RowOp::Insert {
                    at: 2,
                    row: line("b", "b after a")
                },
            ]
        );
        assert_eq!(all(&rows), ["c after nothing", "a after c", "b after a"]);
    }

    #[test]
    fn a_page_put_in_front_moves_every_row_down() {
        let mut rows = Rows::default();
        shown(&mut rows, &["m", "n"], &[]);
        let mut ops = shown(&mut rows, &["k", "l", "m", "n"], &["k", "l", "m"]);
        assert_eq!(
            ops.remove(0),
            RowOp::Insert {
                at: 0,
                row: line("k", "k after nothing")
            }
        );
        assert_eq!(
            said(&ops),
            [(1, "l after k".to_owned()), (2, "m after l".to_owned())],
            "{ops:?}"
        );
        assert_eq!(
            all(&rows),
            ["k after nothing", "l after k", "m after l", "n after m"]
        );
    }

    #[test]
    fn time_labels_are_looked_at_again_on_the_next_minute_mark() {
        let now = jiff::Timestamp::UNIX_EPOCH;
        assert_eq!(until_next_minute(now), std::time::Duration::from_secs(60));
        assert_eq!(
            until_next_minute(now + 40.seconds()),
            std::time::Duration::from_secs(20)
        );
        assert_eq!(
            until_next_minute(now + 59.seconds() + 500.milliseconds()),
            std::time::Duration::from_millis(500)
        );
    }
}
