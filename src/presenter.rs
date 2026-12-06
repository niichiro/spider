//! Turns domain objects into the structs the UI reads: colors, formatted
//! times, folded messages and thread summaries all come from here.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use slint::{Color, ModelRc, SharedString, StyledText, VecModel};

use crate::backend::SignInError;
use crate::mentions;
use crate::model::{self as domain, Timestamp};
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
/// again within this many minutes.
const FOLD_WINDOW_MINUTES: u64 = 7;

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

/// What the sign-in screen says about an address that was turned away.
pub fn sign_in_error(error: &SignInError) -> String {
    match error {
        SignInError::NotMember { email, workspace } => {
            format!("Hmm… {email} isn’t a member of {workspace}.")
        }
        SignInError::UnknownWorkspace(_) => "That workspace doesn’t exist.".into(),
        SignInError::InvalidEmail(_) => "That doesn’t look like an email address.".into(),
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
        member_count: workspace.member_ids.len() as i32,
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

/// `source` with every mention wrapped for the renderer. What sits between
/// backticks is left alone: code is shown as it was typed.
fn highlighted(source: &str, members: &HashMap<String, domain::Member>, color: Color) -> String {
    let mut found: Vec<Range<usize>> = members
        .values()
        .flat_map(|member| mentions::ranges(source, &member.name))
        .chain(
            BROADCAST_MENTIONS
                .iter()
                .flat_map(|name| mentions::ranges(source, name)),
        )
        .collect();
    found.sort_unstable_by_key(|span| (span.start, span.end));
    found.dedup();

    let tag = format!("<font color=\"{}\">", hex(color));
    let code = code_spans(source);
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

/// The spans of `text` between two runs of the same number of backticks.
fn code_spans(text: &str) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut offset = 0;
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let ticks = rest[open..]
            .bytes()
            .take_while(|byte| *byte == b'`')
            .count();
        let closing = "`".repeat(ticks);
        let body = &rest[open + ticks..];
        // A run longer than the opening one does not close the span.
        let end = body
            .match_indices(closing.as_str())
            .find(|(at, _)| !body[at + ticks..].starts_with('`'))
            .map(|(at, _)| open + ticks + at + ticks);
        let Some(end) = end else {
            break;
        };
        spans.push(offset + open..offset + end);
        rest = &rest[end..];
        offset += end;
    }
    spans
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

    /// `previous` is the message shown right before this one in the same list,
    /// `replies` the thread hanging on it, both oldest first; `unread` is how
    /// many of those replies the viewer has not read.
    pub fn message<'m>(
        &self,
        message: &domain::Message,
        previous: Option<&domain::Message>,
        replies: impl IntoIterator<Item = &'m domain::Message>,
        unread: u32,
    ) -> Message {
        let replies: Vec<&domain::Message> = replies.into_iter().collect();
        let offset = self.me.utc_offset;
        let date = day_label(message.at, offset, self.now);
        let folded = previous.is_some_and(|previous| {
            previous.author_id == message.author_id
                && day_label(previous.at, offset, self.now) == date
                && previous.at.minutes_until(message.at) <= FOLD_WINDOW_MINUTES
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
            text: markdown(
                &message.text,
                &highlighted(&message.text, self.members, self.mention_color),
            ),
            edited: message.edited,
            compact: folded,
            reply_count: replies.len() as i32,
            reply_authors: ModelRc::from(Rc::new(VecModel::from(reply_authors(
                &replies,
                self.members,
            )))),
            reply_preview: replies
                .last()
                .map_or_else(String::new, |last| {
                    format!("Last reply {}", ago(last.at, offset, self.now))
                })
                .into(),
            unread_replies: unread as i32,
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
            },
        }
    }
}

/// Up to `REPLY_AUTHORS_SHOWN` distinct people who replied, in order of their
/// first reply.
fn reply_authors(
    replies: &[&domain::Message],
    members: &HashMap<String, domain::Member>,
) -> Vec<AvatarData> {
    let mut seen = HashSet::new();
    replies
        .iter()
        .filter(|reply| seen.insert(reply.author_id.as_str()))
        .filter_map(|reply| members.get(&reply.author_id).map(avatar))
        .take(REPLY_AUTHORS_SHOWN)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Presence as DomainPresence;
    use slint::Model;

    /// 2026-12-06 10:24:00 UTC.
    const NOW: Timestamp = Timestamp::from_millis(1_796_552_640_000);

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
            at,
            text: "Hello **world**".into(),
            edited: false,
            reactions: Vec::new(),
            delivered_at: Some(at),
            recipients: Vec::new(),
            read_by: Vec::new(),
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
    const MARKED_LENA: &str = "<font color=\"#1264a3\">@lena</font>";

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
        let first = message("m1", "lena", NOW.minutes_ago(10));

        let row = |id: &str, author: &str, minutes_ago: u64| {
            view.message(
                &message(id, author, NOW.minutes_ago(minutes_ago)),
                Some(&first),
                [],
                0,
            )
            .compact
        };
        assert!(row("m2", "lena", 5));
        assert!(!row("m3", "lena", 1));
        assert!(!row("m4", "timur", 5));
        // The first message of a list is never folded.
        assert!(!view.message(&first, None, [], 0).compact);
    }

    #[test]
    fn a_thread_is_summarized_under_its_root() {
        let members = members();
        let view = seen_by(&members["pavel"], &members);

        let mut root = message("m1", "pavel", NOW.minutes_ago(60));
        root.reactions
            .push(domain::Reaction::new("🎉", &["pavel", "timur"]));
        let mut first = message("m2", "lena", NOW.minutes_ago(50));
        first.thread_root_id = Some("m1".into());
        let mut second = message("m3", "timur", NOW.minutes_ago(40));
        second.thread_root_id = Some("m1".into());

        let row = view.message(&root, None, &[first, second], 0);
        assert_eq!(row.reply_count, 2);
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
            .message(&root, None, [], 0)
            .reactions
            .row_data(0)
            .expect("one reaction");
        assert!(!reaction.mine);
    }

    #[test]
    fn a_direct_chat_takes_its_partner_look() {
        let members = members();
        let chat = domain::Conversation {
            id: "dm-pavel-lena".into(),
            kind: domain::ConversationKind::Direct,
            name: "Lena Mironova".into(),
            topic: String::new(),
            partner_id: Some("lena".into()),
            member_ids: vec!["pavel".into(), "lena".into()],
            is_private: false,
            favorite: true,
            muted: false,
            unread: 1,
            mentions: 0,
        };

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
    fn a_typed_mention_is_marked_whatever_the_case() {
        assert_eq!(
            highlighted("Thanks @lena and @LENA, @tim", &members(), MENTION),
            format!("Thanks {MARKED_LENA} and <font color=\"#1264a3\">@LENA</font>, @tim"),
        );
    }

    #[test]
    fn everybody_is_marked_like_a_mention() {
        assert_eq!(
            highlighted("@channel bus @here", &members(), MENTION),
            "<font color=\"#1264a3\">@channel</font> bus <font color=\"#1264a3\">@here</font>",
        );
    }

    #[test]
    fn code_keeps_its_at_as_typed() {
        assert_eq!(
            highlighted("`@lena` and ``@lena`` @lena", &members(), MENTION),
            format!("`@lena` and ``@lena`` {MARKED_LENA}"),
        );
        // An address is not a mention of Lena either.
        assert_eq!(highlighted("mail@lena", &members(), MENTION), "mail@lena");
    }

    fn badge_of(kind: domain::ConversationKind, unread: u32, mentions: u32) -> (bool, String) {
        let chat = domain::Conversation {
            id: "chat".into(),
            kind,
            name: "Chat".into(),
            topic: String::new(),
            partner_id: None,
            member_ids: vec!["pavel".into(), "lena".into()],
            is_private: false,
            favorite: false,
            muted: false,
            unread,
            mentions,
        };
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
        let mut mine = message("m1", "pavel", NOW.minutes_ago(5));
        mine.recipients = vec!["lena".into()];

        mine.delivered_at = None;
        let row = view.message(&mine, None, [], 0);
        assert_eq!(row.delivery, Delivery::Sending);

        mine.delivered_at = Some(mine.at);
        assert_eq!(view.message(&mine, None, [], 0).delivery, Delivery::Sent);

        mine.read_by = vec!["lena".into()];
        assert_eq!(view.message(&mine, None, [], 0).delivery, Delivery::Read);

        // Somebody else's message is not mine to follow.
        let theirs = message("m2", "lena", NOW.minutes_ago(4));
        assert_eq!(view.message(&theirs, None, [], 0).delivery, Delivery::None);
    }

    #[test]
    fn the_replies_i_have_not_read_are_counted_on_the_root() {
        let members = members();
        let view = seen_by(&members["pavel"], &members);
        let root = message("m1", "lena", NOW.minutes_ago(60));
        let mut reply = message("m2", "timur", NOW.minutes_ago(50));
        reply.thread_root_id = Some("m1".into());

        assert_eq!(view.message(&root, None, [&reply], 1).unread_replies, 1);
        assert_eq!(view.message(&root, None, [], 0).unread_replies, 0);
    }
}
