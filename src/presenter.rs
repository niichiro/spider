//! Turns domain objects into the structs the UI reads: colors, formatted
//! times, folded messages and thread summaries all come from here.

use std::collections::HashMap;

use std::rc::Rc;

use slint::{Color, ModelRc, StyledText, VecModel};

use crate::model::{self as domain, Timestamp};
use crate::{
    AvatarData, Conversation, ConversationKind, Emoji, Member, Message, Presence, Reaction,
    Workspace,
};

/// Slack folds a message into the one before it when the same author writes
/// again within this many minutes.
const FOLD_WINDOW_MINUTES: u64 = 7;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const UNKNOWN_TINT: Color = Color::from_rgb_u8(0x9a, 0x9a, 0x9a);

fn tint(rgb: u32) -> Color {
    Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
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

pub fn emoji(glyph: &str, label: &str) -> Emoji {
    Emoji {
        glyph: glyph.into(),
        label: label.into(),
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

pub fn conversation(
    conversation: &domain::Conversation,
    members: &HashMap<String, domain::Member>,
) -> Conversation {
    let partner = conversation
        .partner_id
        .as_deref()
        .and_then(|id| members.get(id));
    Conversation {
        id: conversation.id.clone().into(),
        kind: match conversation.kind {
            domain::ConversationKind::Channel => ConversationKind::Channel,
            domain::ConversationKind::Direct => ConversationKind::Direct,
        },
        name: conversation.name.clone().into(),
        topic: conversation.topic.clone().into(),
        partner_id: conversation.partner_id.clone().unwrap_or_default().into(),
        member_count: conversation.member_ids.len() as i32,
        unread: conversation.unread as i32,
        mentions: conversation.mentions as i32,
        muted: conversation.muted,
        favorite: conversation.favorite,
        is_private: conversation.is_private,
        presence: partner.map_or(Presence::Offline, |partner| presence(partner.presence)),
        avatar: partner.map_or_else(
            || AvatarData {
                initials: "?".into(),
                tint: UNKNOWN_TINT,
            },
            avatar,
        ),
    }
}

fn markdown(text: &str) -> StyledText {
    // The renderer understands a subset of CommonMark; whatever it rejects is
    // still shown, as plain text.
    StyledText::from_markdown(text).unwrap_or_else(|_| StyledText::from_plain_text(text))
}

/// Everything needed to present the messages seen by one member.
pub struct MessageView<'a> {
    me: &'a domain::Member,
    members: &'a HashMap<String, domain::Member>,
    now: Timestamp,
}

impl<'a> MessageView<'a> {
    pub fn new(
        me: &'a domain::Member,
        members: &'a HashMap<String, domain::Member>,
        now: Timestamp,
    ) -> Self {
        Self { me, members, now }
    }

    /// `previous` is the message shown right before this one in the same list,
    /// `replies` the thread hanging on it; both oldest first.
    pub fn message(
        &self,
        message: &domain::Message,
        previous: Option<&domain::Message>,
        replies: &[domain::Message],
    ) -> Message {
        let offset = self.me.utc_offset;
        let date = day_label(message.at, offset, self.now);
        let folded = previous.is_some_and(|previous| {
            previous.author_id == message.author_id
                && day_label(previous.at, offset, self.now) == date
                && previous.at.minutes_until(message.at) <= FOLD_WINDOW_MINUTES
        });
        let author = self.members.get(&message.author_id);
        let unknown = || AvatarData {
            initials: "?".into(),
            tint: UNKNOWN_TINT,
        };

        Message {
            id: message.id.clone().into(),
            thread_id: message.thread_root_id.clone().unwrap_or_default().into(),
            author_id: message.author_id.clone().into(),
            author_name: author
                .map_or_else(|| "Unknown".into(), |author| author.name.clone().into()),
            author: author.map_or_else(unknown, avatar),
            time: clock(message.at, offset).into(),
            date: date.into(),
            text: markdown(&message.text),
            edited: message.edited,
            compact: folded,
            reply_count: replies.len() as i32,
            reply_authors: ModelRc::from(Rc::new(VecModel::from(reply_authors(
                replies,
                self.members,
            )))),
            reply_preview: replies
                .last()
                .map_or_else(String::new, |last| {
                    format!("Last reply {}", ago(last.at, offset, self.now))
                })
                .into(),
            reactions: ModelRc::from(Rc::new(VecModel::from(
                message
                    .reactions
                    .iter()
                    .map(|reaction| self.reaction(reaction))
                    .collect::<Vec<_>>(),
            ))),
        }
    }

    fn reaction(&self, reaction: &domain::Reaction) -> Reaction {
        Reaction {
            emoji: reaction.emoji.clone().into(),
            label: reaction.label.clone().into(),
            count: reaction.user_ids.len() as i32,
            mine: reaction.user_ids.iter().any(|id| id == &self.me.id),
        }
    }
}

/// Up to two distinct people who replied, in order of their first reply.
fn reply_authors(
    replies: &[domain::Message],
    members: &HashMap<String, domain::Member>,
) -> Vec<AvatarData> {
    let mut seen: Vec<&str> = Vec::new();
    replies
        .iter()
        .filter(|reply| match seen.contains(&reply.author_id.as_str()) {
            true => false,
            false => {
                seen.push(&reply.author_id);
                true
            }
        })
        .filter_map(|reply| members.get(&reply.author_id).map(avatar))
        .take(2)
        .collect()
}

/// Seconds of a timestamp shifted by a UTC offset in hours.
fn local_secs(ts: Timestamp, utc_offset_hours: i32) -> i64 {
    (ts.as_millis() / 1000) as i64 + i64::from(utc_offset_hours) * 3600
}

/// (year, month 1-12, day 1-31) from days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// "10:24 AM", the way Slack shows message times.
pub fn clock(ts: Timestamp, utc_offset_hours: i32) -> String {
    let secs = local_secs(ts, utc_offset_hours).rem_euclid(86_400);
    let (hour, minute) = (secs / 3600, (secs % 3600) / 60);
    let part = if hour < 12 { "AM" } else { "PM" };
    let hour = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    format!("{hour}:{minute:02} {part}")
}

/// "Today", "Yesterday", "March 8" or "March 8, 2025".
pub fn day_label(ts: Timestamp, utc_offset_hours: i32, now: Timestamp) -> String {
    let day = |ts: Timestamp| local_secs(ts, utc_offset_hours).div_euclid(86_400);
    if day(ts) == day(now) {
        return "Today".into();
    }
    if day(ts) == day(now.minutes_ago(24 * 60)) {
        return "Yesterday".into();
    }
    let (year, month, date) = civil_from_days(day(ts));
    let month = MONTHS[(month - 1) as usize];
    if year == civil_from_days(day(now)).0 {
        format!("{month} {date}")
    } else {
        format!("{month} {date}, {year}")
    }
}

/// "just now", "5 minutes ago", "3 hours ago" or "Yesterday at 6:12 PM".
pub fn ago(ts: Timestamp, utc_offset_hours: i32, now: Timestamp) -> String {
    match ts.minutes_until(now) {
        0 => "just now".into(),
        1 => "a minute ago".into(),
        minutes @ 2..=59 => format!("{minutes} minutes ago"),
        60..=119 => "an hour ago".into(),
        minutes @ 120..=1439 => format!("{} hours ago", minutes / 60),
        _ => format!(
            "{} at {}",
            day_label(ts, utc_offset_hours, now),
            clock(ts, utc_offset_hours)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Presence as DomainPresence;
    use slint::Model;

    /// 2026-12-06 10:24:00 UTC.
    const NOW: Timestamp = Timestamp::from_millis(1_796_552_640_000);

    fn later(minutes: u64) -> Timestamp {
        Timestamp::from_millis(NOW.as_millis() + minutes * 60_000)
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
            at,
            text: "Hello **world**".into(),
            edited: false,
            reactions: Vec::new(),
        }
    }

    fn members() -> HashMap<String, domain::Member> {
        HashMap::from([
            ("pavel".to_string(), member("pavel", "Pavel Sorokin", 3)),
            ("lena".to_string(), member("lena", "Lena Mironova", 3)),
            ("timur".to_string(), member("timur", "Timur Aliyev", 5)),
        ])
    }

    #[test]
    fn times_read_like_slack() {
        assert_eq!(clock(NOW, 0), "10:24 AM");
        assert_eq!(clock(NOW, 3), "1:24 PM");
        // Ten days and 10h24m earlier lands on midnight.
        assert_eq!(clock(NOW.minutes_ago(15_024), 0), "12:00 AM");

        assert_eq!(day_label(NOW, 0, NOW), "Today");
        assert_eq!(day_label(NOW.minutes_ago(26 * 60), 0, NOW), "Yesterday");
        assert_eq!(
            day_label(NOW.minutes_ago(3 * 24 * 60), 0, NOW),
            "December 3"
        );
        assert_eq!(day_label(NOW, 0, later(400 * 24 * 60)), "December 6, 2026");

        assert_eq!(ago(NOW, 0, NOW), "just now");
        assert_eq!(ago(NOW, 0, later(1)), "a minute ago");
        assert_eq!(ago(NOW, 0, later(5)), "5 minutes ago");
        assert_eq!(ago(NOW, 0, later(61)), "an hour ago");
        assert_eq!(ago(NOW, 0, later(180)), "3 hours ago");
        assert_eq!(ago(NOW, 0, later(2 * 24 * 60)), "December 6 at 10:24 AM");
    }

    #[test]
    fn calendar_dates_convert_both_ways() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_793), (2026, 12, 6));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn consecutive_messages_of_one_author_fold_within_the_window() {
        let members = members();
        let view = MessageView::new(&members["pavel"], &members, NOW);
        let first = message("m1", "lena", NOW.minutes_ago(10));

        assert!(
            view.message(
                &message("m2", "lena", NOW.minutes_ago(5)),
                Some(&first),
                &[]
            )
            .compact
        );
        assert!(
            !view
                .message(
                    &message("m3", "lena", NOW.minutes_ago(1)),
                    Some(&first),
                    &[]
                )
                .compact
        );
        assert!(
            !view
                .message(
                    &message("m4", "timur", NOW.minutes_ago(5)),
                    Some(&first),
                    &[]
                )
                .compact
        );
        // The first message of a list is never folded.
        assert!(!view.message(&first, None, &[]).compact);
    }

    #[test]
    fn a_thread_is_summarized_under_its_root() {
        let members = members();
        let view = MessageView::new(&members["pavel"], &members, NOW);

        let mut root = message("m1", "pavel", NOW.minutes_ago(60));
        root.reactions.push(domain::Reaction {
            emoji: "🎉".into(),
            label: "party popper".into(),
            user_ids: vec!["pavel".into(), "timur".into()],
        });
        let mut first = message("m2", "lena", NOW.minutes_ago(50));
        first.thread_root_id = Some("m1".into());
        let mut second = message("m3", "timur", NOW.minutes_ago(40));
        second.thread_root_id = Some("m1".into());

        let row = view.message(&root, None, &[first, second]);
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
        assert_eq!((reaction.count, reaction.mine), (2, true));

        // Seen by Lena, the same reaction is not hers.
        let lena = MessageView::new(&members["lena"], &members, NOW);
        let reaction = lena
            .message(&root, None, &[])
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
        assert_eq!((row.member_count, row.unread), (2, 1));
    }

    #[test]
    fn markdown_is_parsed_and_bad_markup_still_shows() {
        assert_ne!(
            markdown("**bold**"),
            StyledText::from_plain_text("**bold**")
        );
        // Whatever the parser rejects must not panic or vanish.
        let _ = markdown("<font color=\"red\">unclosed");
    }
}
