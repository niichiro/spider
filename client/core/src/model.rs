//! What the client knows about the workspace: who is in it, what chats it
//! has and what was said in them. The core keeps it in step with the server,
//! the presenter turns it into what the UI shows. Nothing here knows about
//! either.

use jiff::Timestamp;

/// A moment as it is kept — on the wire and in the cache — from the
/// milliseconds since the Unix epoch it is kept as. Before the epoch, or
/// beyond what a moment can be, is the epoch.
pub fn moment(ms: i64) -> Timestamp {
    Timestamp::from_millisecond(ms.max(0)).unwrap_or(Timestamp::UNIX_EPOCH)
}

/// A moment as it is kept, where zero means none.
pub fn moment_or_none(ms: i64) -> Option<Timestamp> {
    (ms > 0).then(|| moment(ms))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Active,
    Away,
    Offline,
}

/// A communication space. Who may enter it is decided by the server alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub member_count: u32,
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
    /// The member as a cache that was made anew knows them: by their id
    /// alone. The stream says the rest.
    pub(crate) fn by_id(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: String::new(),
            full_name: String::new(),
            title: String::new(),
            email: String::new(),
            presence: Presence::Offline,
            color: 0,
            utc_offset: 0,
        }
    }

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
    /// Position of the newest message of the chat's log; replies to threads
    /// wait in their threads and are not counted.
    pub last_seq: u64,
    /// When the newest message of the log was taken; `None` without messages.
    pub last_message_at: Option<Timestamp>,
    // Everything from here on is as seen by the user the list was built for.
    pub favorite: bool,
    pub muted: bool,
    /// The newest message of the log the user has read.
    pub last_read_seq: u64,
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

/// A reaction: who put an emoji on a message.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

/// Sets whether `member` is on the reaction with `emoji`: setting what is
/// set already changes nothing, and a reaction nobody is on any more goes
/// away.
pub fn set_reaction(reactions: &mut Vec<Reaction>, emoji: &str, member: &str, active: bool) {
    let slot = reactions
        .iter_mut()
        .position(|reaction| reaction.emoji == emoji)
        .map(|at| &mut reactions[at]);
    match (active, slot) {
        (true, None) => reactions.push(Reaction {
            emoji: emoji.into(),
            user_ids: vec![member.into()],
        }),
        (true, Some(reaction)) => {
            if !reaction.user_ids.iter().any(|id| id == member) {
                reaction.user_ids.push(member.into());
            }
        }
        (false, Some(reaction)) => {
            reaction.user_ids.retain(|id| id != member);
            if reaction.user_ids.is_empty() {
                reactions.retain(|reaction| reaction.emoji != emoji);
            }
        }
        (false, None) => {}
    }
}

/// How far a message got, for the member who sent it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// Still on its way to the server.
    Sending,
    /// The server has it; somebody it is for has not read it yet.
    Sent,
    /// Everybody it is for has read it.
    Read,
    /// The server would not take it: it can be sent again, or taken back.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    /// The message a reply hangs on; `None` for a top-level message.
    pub thread_root_id: Option<String>,
    pub author_id: String,
    /// Its position in the chat, from 1; `None` until the server has
    /// taken it.
    pub seq: Option<u64>,
    /// When the server took the message; for one still on its way, when it
    /// was written.
    pub at: Timestamp,
    /// Markdown source.
    pub text: String,
    pub edited: bool,
    /// The text is gone; the message keeps its place.
    pub deleted: bool,
    pub reactions: Vec<Reaction>,
    // Of the thread hanging on a top-level message.
    pub reply_count: u32,
    /// Who replied in it, in the order of their first reply.
    pub reply_authors: Vec<String>,
    pub last_reply_at: Option<Timestamp>,
    /// How many of the replies the viewer has not read.
    pub unread_replies: u32,
    // From here on, what the author alone is told.
    /// Who else the message is for: the chat, or the thread it replies in.
    pub recipients: Vec<String>,
    /// Of those, who has read it.
    pub read_by: Vec<String>,
    /// The server refused it; only a message still on its way can be refused.
    pub failed: bool,
}

impl Message {
    /// A message of `author`'s on its way to the server, sent under `id`:
    /// its id until the server gives it one.
    pub fn pending(
        id: &str,
        conversation_id: &str,
        thread_root_id: Option<String>,
        author: &str,
        at: Timestamp,
        text: String,
    ) -> Self {
        Self {
            id: id.into(),
            conversation_id: conversation_id.into(),
            thread_root_id,
            author_id: author.into(),
            seq: None,
            at,
            text,
            edited: false,
            deleted: false,
            reactions: Vec::new(),
            reply_count: 0,
            reply_authors: Vec::new(),
            last_reply_at: None,
            unread_replies: 0,
            recipients: Vec::new(),
            read_by: Vec::new(),
            failed: false,
        }
    }

    pub fn is_reply(&self) -> bool {
        self.thread_root_id.is_some()
    }

    /// How far the message got, as `viewer`'s own; `None` when it is
    /// somebody else's. It is read once everybody it is for has read it.
    pub fn delivery(&self, viewer: &str) -> Option<Delivery> {
        (self.author_id == viewer).then(|| match self.seq {
            None if self.failed => Delivery::Failed,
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
}

/// What the sign-in screen says about an attempt that was turned away.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SignInError {
    /// The server could not be reached.
    #[error("the server could not be reached")]
    Offline,
    /// The address may be unknown or the password wrong; the server does
    /// not say which, so that nobody can probe for addresses.
    #[error("wrong email or password")]
    InvalidCredentials,
    /// The address is well-formed, but it is not in the access scope of the workspace.
    #[error("{email} is not a member of {workspace}")]
    NotMember { email: String, workspace: String },
    #[error("unknown workspace")]
    UnknownWorkspace,
    #[error("invalid email")]
    InvalidEmail,
    /// Too many wrong attempts were made; the address has to wait.
    #[error("too many attempts")]
    TooManyAttempts,
    /// The session could not be kept alive any longer.
    #[error("the session expired")]
    SessionExpired,
    /// The server said what the client cannot tell apart.
    #[error("the sign-in did not go through")]
    Failed,
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::{Delivery, Message, Reaction, moment, moment_or_none, set_reaction};

    #[test]
    fn a_moment_is_read_from_how_it_is_kept() {
        assert_eq!(
            moment(1_796_552_640_000),
            Timestamp::constant(1_796_552_640, 0)
        );
        // Before the epoch, or beyond what a moment can be: the epoch.
        assert_eq!(moment(-5), Timestamp::UNIX_EPOCH);
        assert_eq!(moment(i64::MAX), Timestamp::UNIX_EPOCH);
        assert_eq!(moment_or_none(0), None);
        assert_eq!(moment_or_none(-1), None);
        assert_eq!(moment_or_none(9), Some(Timestamp::constant(0, 9_000_000)));
    }

    fn message() -> Message {
        Message {
            id: "m1".into(),
            conversation_id: "general".into(),
            thread_root_id: None,
            author_id: "lena".into(),
            seq: None,
            at: Timestamp::UNIX_EPOCH,
            text: "Hello".into(),
            edited: false,
            deleted: false,
            reactions: Vec::new(),
            reply_count: 0,
            reply_authors: Vec::new(),
            last_reply_at: None,
            unread_replies: 0,
            recipients: vec!["pavel".into(), "timur".into()],
            read_by: Vec::new(),
            failed: false,
        }
    }

    #[test]
    fn a_message_of_mine_is_sending_then_sent_then_read() {
        let mut mine = message();
        // Somebody else's message is no business of the viewer.
        assert_eq!(mine.delivery("pavel"), None);
        assert_eq!(mine.delivery("lena"), Some(Delivery::Sending));

        mine.seq = Some(3);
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
        mine.seq = Some(1);
        assert_eq!(mine.delivery("lena"), Some(Delivery::Read));
    }

    #[test]
    fn a_refused_message_is_failed_until_it_is_taken() {
        let mut mine = message();
        mine.failed = true;
        assert_eq!(mine.delivery("lena"), Some(Delivery::Failed));
        // Taken back, it is on its way again.
        mine.failed = false;
        assert_eq!(mine.delivery("lena"), Some(Delivery::Sending));
        // What the server took is never refused.
        mine.failed = true;
        mine.seq = Some(2);
        assert_eq!(mine.delivery("lena"), Some(Delivery::Sent));
    }

    #[test]
    fn a_reaction_is_set_per_member_in_the_order_they_came() {
        let mut reactions = Vec::new();
        set_reaction(&mut reactions, "🔥", "lena", true);
        set_reaction(&mut reactions, "✅", "timur", true);
        set_reaction(&mut reactions, "🔥", "timur", true);
        assert_eq!(packed(&reactions), ["🔥:lena,timur", "✅:timur"]);

        // Setting what is set already changes nothing, not even the order.
        set_reaction(&mut reactions, "🔥", "lena", true);
        assert_eq!(packed(&reactions), ["🔥:lena,timur", "✅:timur"]);
    }

    #[test]
    fn a_reaction_nobody_is_on_any_more_goes_away() {
        let mut reactions = vec![Reaction::new("🔥", &["lena", "timur"])];
        // Taking off who is not on changes nothing.
        set_reaction(&mut reactions, "🔥", "pavel", false);
        set_reaction(&mut reactions, "✅", "lena", false);
        assert_eq!(packed(&reactions), ["🔥:lena,timur"]);

        set_reaction(&mut reactions, "🔥", "lena", false);
        assert_eq!(packed(&reactions), ["🔥:timur"]);
        set_reaction(&mut reactions, "🔥", "timur", false);
        assert!(reactions.is_empty());
    }

    /// The reactions as one line each, to tell them apart in a failure.
    fn packed(reactions: &[Reaction]) -> Vec<String> {
        reactions
            .iter()
            .map(|reaction| format!("{}:{}", reaction.emoji, reaction.user_ids.join(",")))
            .collect()
    }

    #[test]
    fn only_a_reply_has_a_root() {
        let mut message = message();
        assert!(!message.is_reply());
        message.thread_root_id = Some("m0".into());
        assert!(message.is_reply());
    }

    #[test]
    fn a_reaction_lists_who_left_it() {
        let reaction = Reaction::new("🔥", &["lena", "timur"]);
        assert_eq!(reaction.emoji, "🔥");
        assert_eq!(reaction.user_ids, ["lena", "timur"]);
    }
}
