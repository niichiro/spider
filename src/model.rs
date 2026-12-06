//! Domain model shared by the backend and the presenter. Nothing here knows
//! about Slint; `presenter` turns these types into the structs the UI reads.

use std::time::{SystemTime, UNIX_EPOCH};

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
            .map_or(0, |d| d.as_millis());
        Self(millis as u64)
    }

    /// A timestamp this many minutes in the past.
    pub fn minutes_ago(self, minutes: u64) -> Self {
        Self(self.0.saturating_sub(minutes * 60_000))
    }

    pub fn as_millis(self) -> u64 {
        self.0
    }

    /// Whole minutes from `self` up to `later`.
    pub fn minutes_until(self, later: Timestamp) -> u64 {
        later.0.saturating_sub(self.0) / 60_000
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Active,
    Away,
    Offline,
}

/// A communication space. Who may enter it is decided by the backend alone.
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub member_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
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
    /// Hours ahead of UTC; shown as "local time" on the profile.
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

#[derive(Clone, Debug, PartialEq)]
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
    /// The three fields below are as seen by the user the list was built for.
    pub favorite: bool,
    pub muted: bool,
    pub unread: u32,
    pub mentions: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    pub emoji: String,
    pub label: String,
    pub user_ids: Vec<String>,
}

/// The reactions the picker offers, with the label read out to assistive tech.
pub const REACTION_PALETTE: [(&str, &str); 16] = [
    ("👍", "thumbs up"),
    ("✅", "check mark"),
    ("🎉", "party popper"),
    ("😄", "grinning face"),
    ("❤️", "red heart"),
    ("🚀", "rocket"),
    ("👀", "eyes"),
    ("🙏", "folded hands"),
    ("🔥", "fire"),
    ("😂", "joy"),
    ("😮", "open mouth"),
    ("😢", "crying face"),
    ("💯", "hundred"),
    ("✨", "sparkles"),
    ("🙌", "raising hands"),
    ("🧠", "brain"),
];

impl Reaction {
    /// Label of a known emoji, "reaction" for anything else.
    pub fn label_of(emoji: &str) -> &'static str {
        REACTION_PALETTE
            .iter()
            .find(|(glyph, _)| *glyph == emoji)
            .map_or("reaction", |(_, label)| label)
    }

    pub fn new(emoji: &str, user_ids: &[&str]) -> Self {
        Self {
            emoji: emoji.into(),
            label: Self::label_of(emoji).into(),
            user_ids: user_ids.iter().map(|id| (*id).into()).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub user_id: String,
    pub workspace_id: String,
    /// The chat the server last saw this member in, to pick up where they left off.
    pub resume_at: Option<String>,
}
