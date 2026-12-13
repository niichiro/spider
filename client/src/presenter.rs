//! Turns domain objects into the structs the UI reads: colors, formatted
//! times, folded messages and thread summaries all come from here.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use jiff::{SignedDuration, Timestamp};

use slint::{Color, ModelRc, SharedString, StyledText, VecModel};

use crate::mentions;
use crate::model::{self as domain, SignInError};
use crate::{
    AvatarData, Conversation, ConversationKind, Delivery, Emoji, Member, Message, Presence,
    Reaction, Workspace,
};

mod time;

use time::{ago, clock, day_label};

/// More than this many unread, or mentions, are shown as "9+": the badge on
/// a chat stays as wide as it is with nine.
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

/// Slack folds a message into the one before it when the same author writes
/// again within this long.
const FOLD_WINDOW: SignedDuration = SignedDuration::from_secs(7 * 60);

/// How many of the people who replied are shown under the root message.
const REPLY_AUTHORS_SHOWN: usize = 2;

/// Names that address everybody in the chat. They are shown like a mention and
/// count as none.
const BROADCAST_MENTIONS: [&str; 2] = ["channel", "here"];

const UNKNOWN_TINT: Color = Color::from_rgb_u8(0x9a, 0x9a, 0x9a);

fn tint(rgb: u32) -> Color {
    Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn unknown_avatar() -> AvatarData {
    AvatarData {
        initials: "?".into(),
        tint: UNKNOWN_TINT,
    }
}

/// What the sign-in screen says about an attempt that was turned away.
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

/// The entries of the reaction picker.
pub fn quick_reactions() -> Vec<Emoji> {
    QUICK_REACTIONS
        .iter()
        .map(|(glyph, label)| Emoji {
            glyph: (*glyph).into(),
            label: (*label).into(),
        })
        .collect()
}

/// Label of a known emoji for assistive tech, "reaction" for anything else.
fn reaction_label(emoji: &str) -> &'static str {
    QUICK_REACTIONS
        .iter()
        .find(|(glyph, _)| *glyph == emoji)
        .map_or("reaction", |(_, label)| label)
}

pub fn presence(presence: domain::Presence) -> Presence {
    match presence {
        domain::Presence::Active => Presence::Active,
        domain::Presence::Away => Presence::Away,
        domain::Presence::Offline => Presence::Offline,
    }
}

pub fn avatar(member: &domain::Member) -> AvatarData {
    AvatarData {
        initials: member.initials().into(),
        tint: tint(member.color),
    }
}

pub fn workspace(workspace: &domain::Workspace) -> Workspace {
    Workspace {
        id: workspace.id.clone().into(),
        name: workspace.name.clone().into(),
        member_count: workspace.member_count as i32,
    }
}

pub fn member(member: &domain::Member, me: &str, now: Timestamp) -> Member {
    Member {
        id: member.id.clone().into(),
        name: member.name.clone().into(),
        full_name: member.full_name.clone().into(),
        title: member.title.clone().into(),
        email: member.email.clone().into(),
        local_time: format!("{} local time", clock(now, member.utc_offset)).into(),
        presence: presence(member.presence),
        is_me: member.id == me,
        avatar: avatar(member),
    }
}

fn reaction(reaction: &domain::Reaction, me: &str) -> Reaction {
    Reaction {
        emoji: reaction.emoji.clone().into(),
        label: reaction_label(&reaction.emoji).into(),
        count: reaction.user_ids.len() as i32,
        mine: reaction.user_ids.iter().any(|id| id == me),
    }
}

/// The number on a chat: nothing at zero, as it is up to nine, "9+" from ten
/// on.
pub fn counter(count: u32) -> SharedString {
    match count {
        0 => SharedString::new(),
        1..=BADGE_LIMIT => count.to_string().into(),
        _ => format!("{BADGE_LIMIT}+").into(),
    }
}

/// Who is typing in one place, in one line: "Lena is typing…", "Lena and
/// Timur are typing…"; from three on, how many are. Nothing when nobody is.
pub fn typing(members: &[domain::Member], verb: &str) -> SharedString {
    let line = match members {
        [] => return SharedString::new(),
        [one] => format!("{} is {verb}…", one.name),
        [one, two] => format!("{} and {} are {verb}…", one.name, two.name),
        _ => format!("Several people are {verb}…"),
    };
    line.into()
}

pub fn conversation(
    conversation: &domain::Conversation,
    members: &HashMap<String, domain::Member>,
) -> Conversation {
    let partner = conversation
        .partner_id
        .as_deref()
        .and_then(|id| members.get(id));
    // Slack counts the unread messages of a direct chat the way it counts the
    // mentions of a channel; a channel with no mention is only set in bold.
    let badge = match conversation.kind {
        domain::ConversationKind::Channel => conversation.mentions,
        domain::ConversationKind::Direct => conversation.unread,
    };
    Conversation {
        id: conversation.id.clone().into(),
        kind: match conversation.kind {
            domain::ConversationKind::Channel => ConversationKind::Channel,
            domain::ConversationKind::Direct => ConversationKind::Direct,
        },
        name: partner
            .map_or_else(
                || conversation.name.clone(),
                |partner| partner.full_name.clone(),
            )
            .into(),
        topic: partner
            .map_or_else(
                || conversation.topic.clone(),
                |partner| partner.title.clone(),
            )
            .into(),
        partner_id: conversation.partner_id.clone().unwrap_or_default().into(),
        member_count: conversation.member_ids.len() as i32,
        unread: conversation.unread > 0,
        badge: counter(badge),
        muted: conversation.muted,
        favorite: conversation.favorite,
        is_private: conversation.is_private,
        presence: partner.map_or(Presence::Offline, |partner| presence(partner.presence)),
        avatar: partner.map_or_else(unknown_avatar, avatar),
    }
}

/// The renderer understands a subset of CommonMark; whatever it rejects is
/// still shown: first without the highlighting, then as plain text.
fn markdown(source: &str, marked: &str) -> StyledText {
    StyledText::from_markdown(marked)
        .or_else(|_| StyledText::from_markdown(source))
        .unwrap_or_else(|_| StyledText::from_plain_text(source))
}

/// The text of a message with every mention wrapped for the renderer. What
/// sits between backticks is left alone: code is shown as it was typed.
fn highlighted(shown: &mentions::Shown, color: Color) -> String {
    let source = &shown.text;
    let mut found: Vec<Range<usize>> = shown
        .names
        .iter()
        .cloned()
        .chain(
            BROADCAST_MENTIONS
                .iter()
                .flat_map(|name| mentions::ranges(source, name)),
        )
        .collect();
    found.sort_unstable_by_key(|span| (span.start, span.end));
    found.dedup();

    let tag = format!("<font color=\"{}\">", hex(color));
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

/// `color` the way markup spells it: `#rrggbb`.
fn hex(color: Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        color.red(),
        color.green(),
        color.blue()
    )
}

/// Everything needed to present the messages seen by one member.
pub struct MessageView<'a> {
    me: &'a domain::Member,
    members: &'a HashMap<String, domain::Member>,
    now: Timestamp,
    /// The color of a mention, the color links are shown in.
    mention_color: Color,
}

impl<'a> MessageView<'a> {
    pub fn new(
        me: &'a domain::Member,
        members: &'a HashMap<String, domain::Member>,
        now: Timestamp,
        mention_color: Color,
    ) -> Self {
        Self {
            me,
            members,
            now,
            mention_color,
        }
    }

    /// `previous` is the message shown right before this one in the same
    /// list.
    pub fn message(
        &self,
        message: &domain::Message,
        previous: Option<&domain::Message>,
    ) -> Message {
        let offset = self.me.utc_offset;
        let shown = mentions::shown(&message.text, self.members);
        let date = day_label(message.at, offset, self.now);
        let folded = previous.is_some_and(|previous| {
            previous.author_id == message.author_id
                && day_label(previous.at, offset, self.now) == date
                && message.at.duration_since(previous.at) <= FOLD_WINDOW
        });
        let author = self.members.get(&message.author_id);

        Message {
            id: message.id.clone().into(),
            author_id: message.author_id.clone().into(),
            author_name: author
                .map_or_else(|| "Unknown".into(), |author| author.name.clone().into()),
            author: author.map_or_else(unknown_avatar, avatar),
            time: clock(message.at, offset).into(),
            date: date.into(),
            text: match message.deleted {
                true => StyledText::from_plain_text(DELETED),
                false => markdown(&shown.text, &highlighted(&shown, self.mention_color)),
            },
            edited: message.edited,
            deleted: message.deleted,
            compact: folded,
            reply_count: message.reply_count as i32,
            reply_authors: ModelRc::from(Rc::new(VecModel::from(reply_authors(
                &message.reply_authors,
                self.members,
            )))),
            reply_preview: message
                .last_reply_at
                .map_or_else(String::new, |last| {
                    format!("Last reply {}", ago(last, offset, self.now))
                })
                .into(),
            unread_replies: message.unread_replies as i32,
            reactions: ModelRc::from(Rc::new(VecModel::from(
                message
                    .reactions
                    .iter()
                    .map(|entry| reaction(entry, &self.me.id))
                    .collect::<Vec<_>>(),
            ))),
            delivery: match message.delivery(&self.me.id) {
                None => Delivery::None,
                Some(domain::Delivery::Sending) => Delivery::Sending,
                Some(domain::Delivery::Sent) => Delivery::Sent,
                Some(domain::Delivery::Read) => Delivery::Read,
                Some(domain::Delivery::Failed) => Delivery::Failed,
            },
        }
    }
}

/// The first `REPLY_AUTHORS_SHOWN` of those who replied.
fn reply_authors(replied: &[String], members: &HashMap<String, domain::Member>) -> Vec<AvatarData> {
    replied
        .iter()
        .filter_map(|id| members.get(id).map(avatar))
        .take(REPLY_AUTHORS_SHOWN)
        .collect()
}

/// What stands where the text of a deleted message was.
const DELETED: &str = "This message was deleted.";

#[cfg(test)]
mod tests {
    use jiff::ToSpan;

    use super::*;
    use crate::model::Presence as DomainPresence;
    use slint::Model;

    /// 2026-12-06 10:24:00 UTC.
    const NOW: Timestamp = Timestamp::constant(1_796_552_640, 0);

    /// A message from this many minutes before `NOW`.
    fn minutes_ago(minutes: i64) -> Timestamp {
        NOW - minutes.minutes()
    }

    fn member(id: &str, full_name: &str, utc_offset: i32) -> domain::Member {
        domain::Member {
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
            seq: Some(1),
            at,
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
        kind: domain::ConversationKind,
        partner_id: Option<&str>,
        unread: u32,
        mentions: u32,
    ) -> domain::Conversation {
        domain::Conversation {
            id: "chat".into(),
            kind,
            name: "Chat".into(),
            topic: String::new(),
            partner_id: partner_id.map(Into::into),
            member_ids: vec!["pavel".into(), "lena".into()],
            is_private: false,
            last_seq: 0,
            last_message_at: None,
            favorite: false,
            muted: false,
            last_read_seq: 0,
            unread,
            mentions,
        }
    }

    fn members() -> HashMap<String, domain::Member> {
        HashMap::from([
            ("pavel".to_string(), member("pavel", "Pavel Sorokin", 3)),
            ("lena".to_string(), member("lena", "Lena Mironova", 3)),
            ("timur".to_string(), member("timur", "Timur Aliyev", 5)),
        ])
    }

    /// The color of a mention: that of links in the theme.
    const MENTION: Color = Color::from_rgb_u8(0x12, 0x64, 0xa3);

    fn marked(who: &str) -> String {
        format!("<font color=\"#1264a3\">{who}</font>")
    }

    fn seen_by<'a>(
        me: &'a domain::Member,
        members: &'a HashMap<String, domain::Member>,
    ) -> MessageView<'a> {
        MessageView::new(me, members, NOW, MENTION)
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
            .push(domain::Reaction::new("🎉", &["pavel", "timur"]));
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
            .map(|author| author.initials.to_string())
            .collect();
        assert_eq!(initials, ["LM", "TA"]);
        assert!(
            row.reply_preview.starts_with("Last reply "),
            "{}",
            row.reply_preview
        );
        let reaction = row.reactions.row_data(0).expect("one reaction");
        assert_eq!(reaction.label, "party popper");
        assert_eq!((reaction.count, reaction.mine), (2, true));

        // Seen by Lena, the same reaction is not hers.
        let lena = seen_by(&members["lena"], &members);
        let reaction = lena
            .message(&root, None)
            .reactions
            .row_data(0)
            .expect("one reaction");
        assert!(!reaction.mine);
    }

    #[test]
    fn a_direct_chat_takes_its_partner_look() {
        let members = members();
        let mut chat = chat(domain::ConversationKind::Direct, Some("lena"), 1, 0);
        chat.id = "dm-pavel-lena".into();
        chat.favorite = true;

        let row = conversation(&chat, &members);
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
    fn markdown_is_parsed_and_bad_markup_still_shows() {
        assert_ne!(
            markdown("**bold**", "**bold**"),
            StyledText::from_plain_text("**bold**")
        );
        // Whatever the parser rejects must not panic or vanish.
        let _ = markdown(
            "<font color=\"red\">unclosed",
            "<font color=\"red\">unclosed",
        );
    }

    #[test]
    fn the_member_a_token_addresses_is_marked_whatever_was_typed() {
        let shown = mentions::shown("Thanks <@lena> and <@lena>!", &members());
        assert_eq!(
            highlighted(&shown, MENTION),
            format!("Thanks {} and {}!", marked("@Lena"), marked("@Lena")),
        );
    }

    #[test]
    fn everybody_is_marked_like_a_mention() {
        let shown = mentions::shown("@channel bus @here", &members());
        assert_eq!(
            highlighted(&shown, MENTION),
            format!("{} bus {}", marked("@channel"), marked("@here")),
        );
    }

    #[test]
    fn code_keeps_its_at_as_typed() {
        // Inside code the token is a name like anywhere else, only not marked.
        let shown = mentions::shown("`<@lena>` and ``<@lena>`` <@lena>", &members());
        assert_eq!(
            highlighted(&shown, MENTION),
            format!("`@Lena` and ``@Lena`` {}", marked("@Lena")),
        );
        // An address is not a mention of Lena either.
        let shown = mentions::shown("mail@lena", &members());
        assert_eq!(highlighted(&shown, MENTION), "mail@lena");
    }

    #[test]
    fn a_deleted_message_says_so_and_nothing_else() {
        let members = members();
        let view = seen_by(&members["pavel"], &members);
        let mut gone = message("m1", "lena", minutes_ago(1));
        gone.text = "A secret **was** here".into();
        gone.deleted = true;

        let row = view.message(&gone, None);
        assert!(row.deleted);
        assert_eq!(row.text, StyledText::from_plain_text(DELETED));
    }

    fn badge_of(kind: domain::ConversationKind, unread: u32, mentions: u32) -> (bool, String) {
        let chat = chat(kind, None, unread, mentions);
        let row = conversation(&chat, &members());
        (row.unread, row.badge.to_string())
    }

    #[test]
    fn a_badge_counts_to_nine_and_then_gives_up() {
        assert_eq!(counter(0), "");
        for count in 1..=9 {
            assert_eq!(counter(count), count.to_string());
        }
        assert_eq!(counter(10), "9+");
        assert_eq!(counter(23), "9+");
    }

    #[test]
    fn a_direct_chat_badges_its_unread_and_a_channel_its_mentions() {
        let direct = domain::ConversationKind::Direct;
        let channel = domain::ConversationKind::Channel;
        assert_eq!(badge_of(direct, 3, 0), (true, "3".into()));
        assert_eq!(badge_of(direct, 12, 0), (true, "9+".into()));
        // A channel is set in bold for what is unread, and counted for mentions only.
        assert_eq!(badge_of(channel, 5, 0), (true, "".into()));
        assert_eq!(badge_of(channel, 5, 2), (true, "2".into()));
        assert_eq!(badge_of(channel, 30, 12), (true, "9+".into()));
        assert_eq!(badge_of(channel, 0, 0), (false, "".into()));
    }

    fn typing_line(ids: &[&str], verb: &str) -> String {
        let members = members();
        let who: Vec<domain::Member> = ids
            .iter()
            .filter_map(|id| members.get(*id).cloned())
            .collect();
        typing(&who, verb).to_string()
    }

    #[test]
    fn who_is_typing_is_told_in_one_line() {
        assert_eq!(typing_line(&[], "typing"), "");
        assert_eq!(typing_line(&["lena"], "typing"), "Lena is typing…");
        assert_eq!(
            typing_line(&["lena", "timur"], "typing"),
            "Lena and Timur are typing…"
        );
        assert_eq!(
            typing_line(&["pavel", "lena", "timur"], "typing"),
            "Several people are typing…"
        );
        assert_eq!(
            typing_line(&["lena", "timur"], "replying"),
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
        mine.seq = None;
        assert_eq!(view.message(&mine, None).delivery, Delivery::Sending);
        mine.failed = true;
        assert_eq!(view.message(&mine, None).delivery, Delivery::Failed);
        mine.failed = false;
        mine.seq = Some(1);
        assert_eq!(view.message(&mine, None).delivery, Delivery::Sent);
        mine.read_by = vec!["lena".into()];
        assert_eq!(view.message(&mine, None).delivery, Delivery::Read);

        // Somebody else's message is not mine to follow.
        let theirs = message("m2", "lena", minutes_ago(4));
        assert_eq!(view.message(&theirs, None).delivery, Delivery::None);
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
        let away = domain::Member {
            presence: DomainPresence::Away,
            ..lena.clone()
        };
        let shown = super::member(&away, "pavel", NOW);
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
        assert_eq!(shown.avatar.initials.as_str(), "LM");
        assert_eq!(shown.avatar.tint, tint(0x112233));
        assert!(super::member(&lena, "lena", NOW).is_me);
    }

    #[test]
    fn a_workspace_is_listed_by_its_name_with_how_many_are_in_it() {
        let artek = domain::Workspace {
            id: "artek-2026".into(),
            name: "Artek 2026".into(),
            member_count: 9,
        };
        let listed = super::workspace(&artek);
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
        let named = reaction(&domain::Reaction::new(known, &["lena"]), "pavel");
        assert_eq!(named.label.as_str(), label);
        assert!(!named.mine);
        let unknown = reaction(&domain::Reaction::new(":shrug:", &["pavel"]), "pavel");
        assert_eq!(unknown.label.as_str(), "reaction");
        assert!(unknown.mine);
    }
}
