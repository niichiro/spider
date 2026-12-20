use std::collections::HashMap;

use jiff::{SignedDuration, Timestamp};

use crate::mentions;
use crate::model::{
    self as domain, Conversation, ConversationKind, Delivery, Member, Presence, Reaction,
    SignInError, Workspace,
};

mod time;

use time::{ago, day_label, time_of_day};

/// From this many on the badge reads "9+".
const BADGE_LIMIT: u32 = 9;

/// The reactions the picker offers, each with the label assistive tech reads out.
const QUICK_REACTIONS: [(&str, &str); 16] = [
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

const FOLD_WINDOW: SignedDuration = SignedDuration::from_secs(7 * 60);

const REPLY_AUTHORS_SHOWN: usize = 2;

/// Shown like a mention, counted as none.
const BROADCAST_MENTIONS: [&str; 2] = ["channel", "here"];

const UNKNOWN_TINT: u32 = 0x9a_9a_9a;

/// What a deleted message says in place of its text.
pub const DELETED: &str = "This message was deleted.";

/// Initials and tint (`0xRRGGBB`) of an avatar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvatarRow {
    pub initials: String,
    pub tint: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceRow {
    pub id: String,
    pub name: String,
    pub member_count: u32,
}

/// A member as a row shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberRow {
    pub id: String,
    pub name: String,
    pub full_name: String,
    pub title: String,
    pub email: String,
    /// Now, where the member is: "10:24 AM local time".
    pub local_time: String,
    pub presence: Presence,
    pub is_me: bool,
    pub avatar: AvatarRow,
}

/// A conversation as a row of the list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationRow {
    pub id: String,
    pub kind: ConversationKind,
    /// A direct chat is named after its partner.
    pub name: String,
    pub topic: String,
    /// Of a direct chat; empty for a channel.
    pub partner_id: String,
    pub member_count: usize,
    pub unread: bool,
    /// The mentions of a channel, or the unread messages of a direct chat; empty for none.
    pub badge: String,
    pub muted: bool,
    pub favorite: bool,
    pub is_private: bool,
    /// Of the partner of a direct chat.
    pub presence: Presence,
    pub avatar: AvatarRow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReactionRow {
    pub emoji: String,
    /// What assistive tech reads out.
    pub label: String,
    pub count: usize,
    pub mine: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmojiRow {
    pub glyph: String,
    pub label: String,
}

/// A message as one list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageRow {
    pub id: String,
    pub author_id: String,
    /// "Unknown" of somebody the member does not know.
    pub author_name: String,
    pub author: AvatarRow,
    pub time: String,
    /// Day label the separators are placed by, e.g. "March 8".
    pub date: String,
    /// Markdown source; of a deleted message, what it says instead.
    pub text: String,
    /// The same with the mentions set in the color of links: what is shown when the renderer takes it.
    pub marked_text: String,
    pub edited: bool,
    pub deleted: bool,
    /// Continues the previous message of the same author: avatar and byline are folded away.
    pub compact: bool,
    pub reply_count: u32,
    /// The first of those who replied.
    pub reply_authors: Vec<AvatarRow>,
    pub reply_preview: String,
    /// Replies in the thread not read yet.
    pub unread_replies: u32,
    pub reactions: Vec<ReactionRow>,
    /// How far a message of the member's own got; `None` of anybody else's.
    pub delivery: Option<Delivery>,
}

/// What a row is made from: who looks, whom they know, when, and in what color a mention is set.
pub struct Presenter<'a> {
    pub me: &'a Member,
    pub members: &'a HashMap<String, Member>,
    pub now: Timestamp,
    pub mention_color: u32,
}

pub fn sign_in_error(error: &SignInError) -> String {
    match error {
        SignInError::Offline => "Can’t reach the server. Check your connection.".into(),
        SignInError::InvalidCredentials => "That email and password don’t match.".into(),
        SignInError::NotMember { email, workspace } => {
            format!("Hmm… {email} isn’t a member of {workspace}.")
        }
        SignInError::UnknownWorkspace => "That workspace doesn’t exist.".into(),
        SignInError::InvalidEmail => "That doesn’t look like an email address.".into(),
        SignInError::TooManyAttempts => "Too many attempts. Try again in a few minutes.".into(),
        SignInError::SessionExpired => "Your session ended. Sign in again.".into(),
        SignInError::Failed => "Something went wrong. Try again.".into(),
    }
}

pub fn quick_reactions() -> Vec<EmojiRow> {
    QUICK_REACTIONS
        .iter()
        .map(|(glyph, label)| EmojiRow {
            glyph: (*glyph).to_owned(),
            label: (*label).to_owned(),
        })
        .collect()
}

fn reaction_label(emoji: &str) -> &'static str {
    QUICK_REACTIONS
        .iter()
        .find(|(glyph, _)| *glyph == emoji)
        .map_or("reaction", |(_, label)| label)
}

pub fn workspace(workspace: &Workspace) -> WorkspaceRow {
    WorkspaceRow {
        id: workspace.id.clone(),
        name: workspace.name.clone(),
        member_count: workspace.member_count,
    }
}

pub fn badge_text(count: u32) -> String {
    match count {
        0 => String::new(),
        1..=BADGE_LIMIT => count.to_string(),
        _ => format!("{BADGE_LIMIT}+"),
    }
}

/// "Lena is typing…", "Lena and Timur are typing…"; from three on, how many are.
pub fn typing_line(names: &[&str], verb: &str) -> String {
    match names {
        [] => String::new(),
        [one] => format!("{one} is {verb}…"),
        [one, two] => format!("{one} and {two} are {verb}…"),
        _ => format!("Several people are {verb}…"),
    }
}

fn avatar(member: &Member) -> AvatarRow {
    AvatarRow {
        initials: member.initials(),
        tint: member.color,
    }
}

fn unknown_avatar() -> AvatarRow {
    AvatarRow {
        initials: "?".into(),
        tint: UNKNOWN_TINT,
    }
}

impl<'a> Presenter<'a> {
    /// As of now.
    pub fn looking(
        me: &'a Member,
        members: &'a HashMap<String, Member>,
        mention_color: u32,
    ) -> Self {
        Self {
            me,
            members,
            now: Timestamp::now(),
            mention_color,
        }
    }

    pub fn member(&self, member: &Member) -> MemberRow {
        MemberRow {
            id: member.id.clone(),
            name: member.name.clone(),
            full_name: member.full_name.clone(),
            title: member.title.clone(),
            email: member.email.clone(),
            local_time: format!("{} local time", time_of_day(self.now, member.utc_offset)),
            presence: member.presence,
            is_me: member.id == self.me.id,
            avatar: avatar(member),
        }
    }

    pub fn conversation(&self, conversation: &Conversation) -> ConversationRow {
        let partner = conversation
            .partner_id
            .as_deref()
            .and_then(|id| self.members.get(id));
        // Slack counts the unread messages of a direct chat the way it counts the
        // mentions of a channel; a channel with no mention is only set in bold.
        let badge = match conversation.kind {
            ConversationKind::Channel => conversation.mentions,
            ConversationKind::Direct => conversation.unread,
        };
        ConversationRow {
            id: conversation.id.clone(),
            kind: conversation.kind,
            name: partner.map_or_else(
                || conversation.name.clone(),
                |partner| partner.full_name.clone(),
            ),
            topic: partner.map_or_else(
                || conversation.topic.clone(),
                |partner| partner.title.clone(),
            ),
            partner_id: conversation.partner_id.clone().unwrap_or_default(),
            member_count: conversation.member_ids.len(),
            unread: conversation.unread > 0,
            badge: badge_text(badge),
            muted: conversation.muted,
            favorite: conversation.favorite,
            is_private: conversation.is_private,
            presence: partner.map_or(Presence::Offline, |partner| partner.presence),
            avatar: partner.map_or_else(unknown_avatar, avatar),
        }
    }

    /// `previous` is the message shown right before this one in the same list.
    pub fn message(
        &self,
        message: &domain::Message,
        previous: Option<&domain::Message>,
    ) -> MessageRow {
        let offset = self.me.utc_offset;
        let shown = mentions::shown(&message.text, self.members);
        let date = day_label(message.created_at, offset, self.now);
        let folded = previous.is_some_and(|previous| {
            previous.author_id == message.author_id
                && day_label(previous.created_at, offset, self.now) == date
                && message.created_at.duration_since(previous.created_at) <= FOLD_WINDOW
        });
        let author = self.members.get(&message.author_id);

        MessageRow {
            id: message.id.clone(),
            author_id: message.author_id.clone(),
            author_name: author.map_or_else(|| "Unknown".into(), |author| author.name.clone()),
            author: author.map_or_else(unknown_avatar, avatar),
            time: time_of_day(message.created_at, offset),
            date,
            text: if message.deleted {
                DELETED.into()
            } else {
                shown.text.clone()
            },
            marked_text: if message.deleted {
                DELETED.into()
            } else {
                highlight_mentions(&shown, self.mention_color)
            },
            edited: message.edited,
            deleted: message.deleted,
            compact: folded,
            reply_count: message.reply_count,
            reply_authors: reply_authors(&message.reply_authors, self.members),
            reply_preview: message.last_reply_at.map_or_else(String::new, |last| {
                format!("Last reply {}", ago(last, offset, self.now))
            }),
            unread_replies: message.unread_replies,
            reactions: message
                .reactions
                .iter()
                .map(|entry| reaction(entry, &self.me.id))
                .collect(),
            delivery: message.delivery(&self.me.id),
        }
    }
}

fn reaction(reaction: &Reaction, me: &str) -> ReactionRow {
    ReactionRow {
        emoji: reaction.emoji.clone(),
        label: reaction_label(&reaction.emoji).into(),
        count: reaction.user_ids.len(),
        mine: reaction.user_ids.iter().any(|id| id == me),
    }
}

fn reply_authors(replied: &[String], members: &HashMap<String, Member>) -> Vec<AvatarRow> {
    replied
        .iter()
        .filter_map(|id| members.get(id).map(avatar))
        .take(REPLY_AUTHORS_SHOWN)
        .collect()
}

/// What sits between backticks is left alone.
fn highlight_mentions(shown: &mentions::Shown, color: u32) -> String {
    let source = &shown.text;
    let mut found: Vec<std::ops::Range<usize>> = shown
        .names
        .iter()
        .cloned()
        .chain(
            BROADCAST_MENTIONS
                .iter()
                .flat_map(|name| mentions::mention_ranges(source, name)),
        )
        .collect();
    found.sort_unstable_by_key(|span| (span.start, span.end));
    found.dedup();

    let tag = format!("<font color=\"{}\">", color_hex(color));
    let code = mentions::code_spans(source);
    let mut marked = String::with_capacity(source.len() + found.len() * (tag.len() + 7));
    let mut at = 0;
    for mention in found {
        let in_code = code
            .iter()
            .any(|span| span.start <= mention.start && mention.start < span.end);
        if in_code || mention.start < at {
            continue;
        }
        marked.push_str(&source[at..mention.start]);
        marked.push_str(&tag);
        marked.push_str(&source[mention.clone()]);
        marked.push_str("</font>");
        at = mention.end;
    }
    marked.push_str(&source[at..]);
    marked
}

fn color_hex(color: u32) -> String {
    format!("#{color:06x}")
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;

    use super::*;
    use crate::model::Presence as DomainPresence;

    /// 2026-12-06 10:24:00 UTC.
    const NOW: Timestamp = Timestamp::constant(1_796_552_640, 0);

    fn minutes_ago(minutes: i64) -> Timestamp {
        NOW - minutes.minutes()
    }

    fn member(id: &str, full_name: &str, utc_offset: i32) -> Member {
        Member {
            id: id.into(),
            name: full_name.split_whitespace().next().unwrap().into(),
            full_name: full_name.into(),
            title: "Engineer".into(),
            email: format!("{id}@artek.example"),
            presence: DomainPresence::Active,
            color: 0x112233,
            utc_offset,
        }
    }

    fn message(id: &str, author: &str, at: Timestamp) -> domain::Message {
        domain::Message {
            id: id.into(),
            conversation_id: "general".into(),
            thread_root_id: None,
            author_id: author.into(),
            server_sequence_id: Some(1),
            created_at: at,
            text: "Hello **world**".into(),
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

    fn chat(
        kind: ConversationKind,
        partner_id: Option<&str>,
        unread: u32,
        mentions: u32,
    ) -> Conversation {
        Conversation {
            id: "chat".into(),
            kind,
            name: "Chat".into(),
            topic: String::new(),
            partner_id: partner_id.map(Into::into),
            member_ids: vec!["pavel".into(), "lena".into()],
            is_private: false,
            last_server_sequence_id: 0,
            last_message_at: None,
            favorite: false,
            muted: false,
            last_read_server_sequence_id: 0,
            unread,
            mentions,
        }
    }

    fn members() -> HashMap<String, Member> {
        HashMap::from([
            ("pavel".to_string(), member("pavel", "Pavel Sorokin", 3)),
            ("lena".to_string(), member("lena", "Lena Mironova", 3)),
            ("timur".to_string(), member("timur", "Timur Aliyev", 5)),
        ])
    }

    /// That of links in the theme.
    const MENTION: u32 = 0x12_64_a3;

    fn marked(who: &str) -> String {
        format!("<font color=\"#1264a3\">{who}</font>")
    }

    fn seen_by<'a>(me: &'a Member, members: &'a HashMap<String, Member>) -> Presenter<'a> {
        Presenter {
            me,
            members,
            now: NOW,
            mention_color: MENTION,
        }
    }

    #[test]
    fn consecutive_messages_of_one_author_fold_within_the_window() {
        let members = members();
        let view = seen_by(&members["pavel"], &members);
        let first = message("m1", "lena", minutes_ago(10));

        let row = |id: &str, author: &str, ago_by: i64| {
            view.message(&message(id, author, minutes_ago(ago_by)), Some(&first))
                .compact
        };
        assert!(row("m2", "lena", 5));
        assert!(!row("m3", "lena", 1));
        assert!(!row("m4", "timur", 5));
        // The first message of a list is never folded.
        assert!(!view.message(&first, None).compact);
    }

    #[test]
    fn a_thread_is_summarized_under_its_root() {
        let members = members();
        let view = seen_by(&members["pavel"], &members);

        let mut root = message("m1", "pavel", minutes_ago(60));
        root.reactions
            .push(Reaction::new("🎉", &["pavel", "timur"]));
        root.reply_count = 3;
        root.reply_authors = ["lena", "timur", "pavel"].map(Into::into).to_vec();
        root.last_reply_at = Some(minutes_ago(40));
        root.unread_replies = 1;

        let row = view.message(&root, None);
        assert_eq!((row.reply_count, row.unread_replies), (3, 1));
        // The first two of those who replied.
        let initials: Vec<String> = row
            .reply_authors
            .iter()
            .map(|author| author.initials.clone())
            .collect();
        assert_eq!(initials, ["LM", "TA"]);
        assert!(
            row.reply_preview.starts_with("Last reply "),
            "{}",
            row.reply_preview
        );
        let reaction = &row.reactions[0];
        assert_eq!(reaction.label, "party popper");
        assert_eq!((reaction.count, reaction.mine), (2, true));

        // Seen by Lena, the same reaction is not hers.
        let lena = seen_by(&members["lena"], &members);
        let reaction = &lena.message(&root, None).reactions[0];
        assert!(!reaction.mine);
    }

    #[test]
    fn a_direct_chat_takes_its_partner_look() {
        let members = members();
        let mut chat = chat(ConversationKind::Direct, Some("lena"), 1, 0);
        chat.id = "dm-pavel-lena".into();
        chat.favorite = true;

        let row = seen_by(&members["pavel"], &members).conversation(&chat);
        assert_eq!(
            (row.kind, row.presence),
            (ConversationKind::Direct, Presence::Active)
        );
        assert_eq!(row.avatar.initials, "LM");
        assert!(row.favorite);
        assert_eq!(
            (row.member_count, row.unread, row.badge.as_str()),
            (2, true, "1")
        );
    }

    #[test]
    fn the_member_a_token_addresses_is_marked_whatever_was_typed() {
        let shown = mentions::shown("Thanks <@lena> and <@lena>!", &members());
        assert_eq!(
            highlight_mentions(&shown, MENTION),
            format!("Thanks {} and {}!", marked("@Lena"), marked("@Lena")),
        );
    }

    #[test]
    fn everybody_is_marked_like_a_mention() {
        let shown = mentions::shown("@channel bus @here", &members());
        assert_eq!(
            highlight_mentions(&shown, MENTION),
            format!("{} bus {}", marked("@channel"), marked("@here")),
        );
    }

    #[test]
    fn code_keeps_its_at_as_typed() {
        // Inside code the token is a name like anywhere else, only not marked.
        let shown = mentions::shown("`<@lena>` and ``<@lena>`` <@lena>", &members());
        assert_eq!(
            highlight_mentions(&shown, MENTION),
            format!("`@Lena` and ``@Lena`` {}", marked("@Lena")),
        );
        let shown = mentions::shown("mail@lena", &members());
        assert_eq!(highlight_mentions(&shown, MENTION), "mail@lena");
    }

    #[test]
    fn a_deleted_message_says_so_and_nothing_else() {
        let members = members();
        let view = seen_by(&members["pavel"], &members);
        let mut gone = message("m1", "lena", minutes_ago(1));
        gone.text = "A secret **was** here <@lena>".into();
        gone.deleted = true;

        let row = view.message(&gone, None);
        assert!(row.deleted);
        assert_eq!(
            (row.text.as_str(), row.marked_text.as_str()),
            (DELETED, DELETED)
        );
    }

    fn badge_of(kind: ConversationKind, unread: u32, mentions: u32) -> (bool, String) {
        let chat = chat(kind, None, unread, mentions);
        let row = seen_by(&Member::placeholder("pavel"), &members()).conversation(&chat);
        (row.unread, row.badge)
    }

    #[test]
    fn a_badge_counts_to_nine_and_then_gives_up() {
        assert_eq!(badge_text(0), "");
        for count in 1..=9 {
            assert_eq!(badge_text(count), count.to_string());
        }
        assert_eq!(badge_text(10), "9+");
        assert_eq!(badge_text(23), "9+");
    }

    #[test]
    fn a_direct_chat_badges_its_unread_and_a_channel_its_mentions() {
        let direct = ConversationKind::Direct;
        let channel = ConversationKind::Channel;
        assert_eq!(badge_of(direct, 3, 0), (true, "3".into()));
        assert_eq!(badge_of(direct, 12, 0), (true, "9+".into()));
        // A channel is set in bold for what is unread, and counted for mentions only.
        assert_eq!(badge_of(channel, 5, 0), (true, "".into()));
        assert_eq!(badge_of(channel, 5, 2), (true, "2".into()));
        assert_eq!(badge_of(channel, 30, 12), (true, "9+".into()));
        assert_eq!(badge_of(channel, 0, 0), (false, "".into()));
    }

    fn line_of(names: &[&str], verb: &str) -> String {
        typing_line(names, verb)
    }

    #[test]
    fn who_is_typing_is_told_in_one_line() {
        assert_eq!(line_of(&[], "typing"), "");
        assert_eq!(line_of(&["Lena"], "typing"), "Lena is typing…");
        assert_eq!(
            line_of(&["Lena", "Timur"], "typing"),
            "Lena and Timur are typing…"
        );
        assert_eq!(
            line_of(&["Pavel", "Lena", "Timur"], "typing"),
            "Several people are typing…"
        );
        assert_eq!(
            line_of(&["Lena", "Timur"], "replying"),
            "Lena and Timur are replying…"
        );
    }

    #[test]
    fn only_my_own_messages_carry_a_status() {
        let members = members();
        let view = seen_by(&members["pavel"], &members);
        let mut mine = message("m1", "pavel", minutes_ago(5));
        mine.recipients = vec!["lena".into()];

        // Still on its way; refused by the server; taken; read.
        mine.server_sequence_id = None;
        assert_eq!(view.message(&mine, None).delivery, Some(Delivery::Sending));
        mine.failed = true;
        assert_eq!(view.message(&mine, None).delivery, Some(Delivery::Failed));
        mine.failed = false;
        mine.server_sequence_id = Some(1);
        assert_eq!(view.message(&mine, None).delivery, Some(Delivery::Sent));
        mine.read_by = vec!["lena".into()];
        assert_eq!(view.message(&mine, None).delivery, Some(Delivery::Read));

        // Somebody else's message is not mine to follow.
        let theirs = message("m2", "lena", minutes_ago(4));
        assert_eq!(view.message(&theirs, None).delivery, None);
    }

    #[test]
    fn every_turn_away_of_a_sign_in_has_its_words() {
        let said = |error: SignInError| sign_in_error(&error);
        assert_eq!(
            said(SignInError::NotMember {
                email: "tim@artek.example".into(),
                workspace: "artek-2026".into(),
            }),
            "Hmm… tim@artek.example isn’t a member of artek-2026."
        );
        for error in [
            SignInError::Offline,
            SignInError::InvalidCredentials,
            SignInError::UnknownWorkspace,
            SignInError::InvalidEmail,
            SignInError::TooManyAttempts,
            SignInError::SessionExpired,
            SignInError::Failed,
        ] {
            assert!(!said(error).is_empty());
        }
    }

    #[test]
    fn a_member_is_shown_as_they_are_and_marked_as_the_member_when_they_are() {
        let lena = member("lena", "Lena Mironova", 3);
        let away = Member {
            presence: DomainPresence::Away,
            ..lena.clone()
        };
        let nobody = HashMap::new();
        let shown = seen_by(&member("pavel", "Pavel Sorokin", 0), &nobody).member(&away);
        assert_eq!(
            (
                shown.id.as_str(),
                shown.name.as_str(),
                shown.full_name.as_str()
            ),
            ("lena", "Lena", "Lena Mironova")
        );
        assert_eq!(shown.presence, Presence::Away);
        assert!(!shown.is_me);
        assert_eq!(shown.avatar.initials, "LM");
        assert_eq!(shown.avatar.tint, 0x112233);
        // Where Lena is, three hours ahead of the moment of the test (10:24 UTC).
        assert_eq!(shown.local_time, "1:24 PM local time");
        assert!(seen_by(&lena, &nobody).member(&lena).is_me);
    }

    #[test]
    fn a_workspace_is_listed_by_its_name_with_how_many_are_in_it() {
        let artek = Workspace {
            id: "artek-2026".into(),
            name: "Artek 2026".into(),
            member_count: 9,
        };
        let listed = workspace(&artek);
        assert_eq!(
            (
                listed.id.as_str(),
                listed.name.as_str(),
                listed.member_count
            ),
            ("artek-2026", "Artek 2026", 9)
        );
    }

    #[test]
    fn a_reaction_is_named_for_assistive_tech_and_is_only_a_reaction_if_unknown() {
        let (known, label) = QUICK_REACTIONS[0];
        let named = reaction(&Reaction::new(known, &["lena"]), "pavel");
        assert_eq!(named.label, label);
        assert!(!named.mine);
        let unknown = reaction(&Reaction::new(":shrug:", &["pavel"]), "pavel");
        assert_eq!(unknown.label, "reaction");
        assert!(unknown.mine);
    }

    #[test]
    fn a_message_shows_its_text_with_the_mentions_marked_and_its_time_where_the_member_is() {
        let members = members();
        let mut mine = message("m1", "lena", minutes_ago(3));
        mine.text = "Thanks <@lena>, look".into();
        let row = seen_by(&members["pavel"], &members).message(&mine, None);
        assert_eq!(row.text, "Thanks @Lena, look");
        assert_eq!(row.marked_text, format!("Thanks {}, look", marked("@Lena")));
        // The member is three hours ahead of UTC, where it is 10:21.
        assert_eq!((row.time.as_str(), row.date.as_str()), ("1:21 PM", "Today"));
        assert_eq!(
            (row.author_name.as_str(), row.author.initials.as_str()),
            ("Lena", "LM")
        );
        assert_eq!(row.reply_preview, "");
    }
}
