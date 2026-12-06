//! Domain model shared by the backend and the presenter. Nothing here knows
//! about Slint.

use std::time::{SystemTime, UNIX_EPOCH};

const MILLIS_PER_SECOND: u64 = 1000;
const MILLIS_PER_MINUTE: u64 = 60 * MILLIS_PER_SECOND;

/// A point in time, in milliseconds since the Unix epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(u64);

impl Timestamp {
    pub const fn from_millis(millis: u64) -> Self {
        Self(millis)
    }

    pub fn now() -> Self {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since_epoch| since_epoch.as_millis());
        Self(millis as u64)
    }

    pub fn as_millis(self) -> u64 {
        self.0
    }

    pub fn as_secs(self) -> u64 {
        self.0 / MILLIS_PER_SECOND
    }

    pub fn minutes_ago(self, minutes: u64) -> Self {
        Self(self.0.saturating_sub(minutes * MILLIS_PER_MINUTE))
    }

    /// Whole minutes from `self` up to `later`.
    pub fn minutes_until(self, later: Timestamp) -> u64 {
        later.0.saturating_sub(self.0) / MILLIS_PER_MINUTE
    }

    /// This moment `millis` later.
    pub fn later(self, millis: u64) -> Self {
        Self(self.0.saturating_add(millis))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Active,
    Away,
    Offline,
}

/// A communication space. Who may enter it is decided by the backend alone.
#[derive(Clone, Debug)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub member_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub id: String,
    /// Short name used in bylines and the sidebar.
    pub name: String,
    pub full_name: String,
    pub title: String,
    pub email: String,
    pub presence: Presence,
    /// Avatar tint, `0xRRGGBB`.
    pub color: u32,
    /// Hours ahead of UTC.
    pub utc_offset: i32,
}

impl Member {
    /// Initials of the first two words of the full name, e.g. "PS".
    pub fn initials(&self) -> String {
        self.full_name
            .split_whitespace()
            .take(2)
            .filter_map(|word| word.chars().next())
            .flat_map(char::to_uppercase)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConversationKind {
    #[default]
    Channel,
    Direct,
}

/// What a member can switch on or off for a chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preference {
    Favorite,
    Muted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversation {
    pub id: String,
    pub kind: ConversationKind,
    pub name: String,
    /// Channel topic, or the job title of the other person in a direct chat.
    pub topic: String,
    /// The other participant of a direct chat.
    pub partner_id: Option<String>,
    pub member_ids: Vec<String>,
    pub is_private: bool,
    // Everything from here on is as seen by the user the list was built for.
    pub favorite: bool,
    pub muted: bool,
    pub unread: u32,
    pub mentions: u32,
}

impl Conversation {
    pub fn preference(&self, preference: Preference) -> bool {
        match preference {
            Preference::Favorite => self.favorite,
            Preference::Muted => self.muted,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    pub emoji: String,
    pub user_ids: Vec<String>,
}

impl Reaction {
    pub fn new(emoji: &str, user_ids: &[&str]) -> Self {
        Self {
            emoji: emoji.into(),
            user_ids: user_ids.iter().map(|id| (*id).into()).collect(),
        }
    }
}

/// How far a message got, for the member who sent it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// Still on its way to the backend.
    Sending,
    /// The backend has it; somebody it is for has not read it yet.
    Sent,
    /// Everybody it is for has read it.
    Read,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    /// The message a reply hangs on; `None` for a top-level message.
    pub thread_root_id: Option<String>,
    pub author_id: String,
    pub at: Timestamp,
    /// Markdown source.
    pub text: String,
    pub edited: bool,
    pub reactions: Vec<Reaction>,
    /// When the backend took the message; `None` while it is still on its way.
    pub delivered_at: Option<Timestamp>,
    /// Who else the message is for: the chat, or the thread it replies in.
    pub recipients: Vec<String>,
    /// Of those, who has read it. The backend fills it in on the way out.
    pub read_by: Vec<String>,
}

impl Message {
    /// How far the message got, as `viewer`'s own; `None` when it is
    /// somebody else's. It is read once everybody it is for has read it.
    pub fn delivery(&self, viewer: &str) -> Option<Delivery> {
        (self.author_id == viewer).then(|| match self.delivered_at {
            None => Delivery::Sending,
            Some(_)
                if self
                    .recipients
                    .iter()
                    .all(|member| self.read_by.contains(member)) =>
            {
                Delivery::Read
            }
            Some(_) => Delivery::Sent,
        })
    }

    /// Adds `user_id` to the reaction with `emoji`, or takes them off it; a
    /// reaction left without anybody goes away.
    pub fn toggle_reaction(&mut self, emoji: &str, user_id: &str) {
        match self
            .reactions
            .iter()
            .position(|reaction| reaction.emoji == emoji)
        {
            Some(index) => {
                let users = &mut self.reactions[index].user_ids;
                match users.iter().position(|id| id == user_id) {
                    Some(at) => {
                        users.remove(at);
                        if users.is_empty() {
                            self.reactions.remove(index);
                        }
                    }
                    None => users.push(user_id.into()),
                }
            }
            None => self.reactions.push(Reaction::new(emoji, &[user_id])),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Session {
    pub user_id: String,
    pub workspace_id: String,
    /// The chat the server last saw this member in, to pick up where they left off.
    pub resume_at: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{Delivery, Message, Reaction, Timestamp};

    fn message() -> Message {
        Message {
            id: "m1".into(),
            conversation_id: "general".into(),
            thread_root_id: None,
            author_id: "lena".into(),
            at: Timestamp::from_millis(0),
            text: "Hello".into(),
            edited: false,
            reactions: vec![Reaction::new("🔥", &["lena"])],
            delivered_at: None,
            recipients: vec!["pavel".into(), "timur".into()],
            read_by: Vec::new(),
        }
    }

    #[test]
    fn a_message_of_mine_is_sending_then_sent_then_read() {
        let mut mine = message();
        // Somebody else's message is no business of the viewer.
        assert_eq!(mine.delivery("pavel"), None);
        assert_eq!(mine.delivery("lena"), Some(Delivery::Sending));

        mine.delivered_at = Some(Timestamp::from_millis(1));
        assert_eq!(mine.delivery("lena"), Some(Delivery::Sent));
        // It takes both of the people it is for.
        mine.read_by.push("pavel".into());
        assert_eq!(mine.delivery("lena"), Some(Delivery::Sent));
        mine.read_by.push("timur".into());
        assert_eq!(mine.delivery("lena"), Some(Delivery::Read));
    }

    #[test]
    fn a_message_nobody_else_is_for_is_read_as_soon_as_it_arrived() {
        let mut mine = message();
        mine.recipients.clear();
        assert_eq!(mine.delivery("lena"), Some(Delivery::Sending));
        mine.delivered_at = Some(Timestamp::from_millis(1));
        assert_eq!(mine.delivery("lena"), Some(Delivery::Read));
    }

    #[test]
    fn reactions_toggle_per_user() {
        let mut message = message();
        message.toggle_reaction("🔥", "timur");
        assert_eq!(message.reactions[0].user_ids, ["lena", "timur"]);

        message.toggle_reaction("🔥", "lena");
        assert_eq!(message.reactions[0].user_ids, ["timur"]);

        // A reaction nobody is on any more goes away.
        message.toggle_reaction("🔥", "timur");
        assert!(message.reactions.is_empty());
    }

    #[test]
    fn a_reaction_nobody_used_yet_is_added() {
        let mut message = message();
        message.toggle_reaction("🎉", "pavel");
        assert_eq!(message.reactions.len(), 2);
        assert_eq!(message.reactions[1].emoji, "🎉");
        assert_eq!(message.reactions[1].user_ids, ["pavel"]);
    }
}
