//! Turns domain objects into the structs the UI reads: colors, formatted
//! times, folded messages and thread summaries all come from here.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use slint::{Color, ModelRc, StyledText, VecModel};

use crate::backend::SignInError;
use crate::model::{self as domain, Timestamp};
use crate::{
    AvatarData, Conversation, ConversationKind, Emoji, Member, Message, Presence, Reaction,
    Workspace,
};

mod time;

use time::{ago, clock, day_label};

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
        unread: conversation.unread as i32,
        mentions: conversation.mentions as i32,
        muted: conversation.muted,
        favorite: conversation.favorite,
        is_private: conversation.is_private,
        presence: partner.map_or(Presence::Offline, |partner| presence(partner.presence)),
        avatar: partner.map_or_else(unknown_avatar, avatar),
    }
}

/// The renderer understands a subset of CommonMark; whatever it rejects is
/// still shown, as plain text.
fn markdown(text: &str) -> StyledText {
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
    pub fn message<'m>(
        &self,
        message: &domain::Message,
        previous: Option<&domain::Message>,
        replies: impl IntoIterator<Item = &'m domain::Message>,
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
            thread_id: message.thread_root_id.clone().unwrap_or_default().into(),
            author_id: message.author_id.clone().into(),
            author_name: author
                .map_or_else(|| "Unknown".into(), |author| author.name.clone().into()),
            author: author.map_or_else(unknown_avatar, avatar),
            time: clock(message.at, offset).into(),
            date: date.into(),
            text: markdown(&message.text),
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
            reactions: ModelRc::from(Rc::new(VecModel::from(
                message
                    .reactions
                    .iter()
                    .map(|entry| reaction(entry, &self.me.id))
                    .collect::<Vec<_>>(),
            ))),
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
    fn consecutive_messages_of_one_author_fold_within_the_window() {
        let members = members();
        let view = MessageView::new(&members["pavel"], &members, NOW);
        let first = message("m1", "lena", NOW.minutes_ago(10));

        let row = |id: &str, author: &str, minutes_ago: u64| {
            view.message(
                &message(id, author, NOW.minutes_ago(minutes_ago)),
                Some(&first),
                [],
            )
            .compact
        };
        assert!(row("m2", "lena", 5));
        assert!(!row("m3", "lena", 1));
        assert!(!row("m4", "timur", 5));
        // The first message of a list is never folded.
        assert!(!view.message(&first, None, []).compact);
    }

    #[test]
    fn a_thread_is_summarized_under_its_root() {
        let members = members();
        let view = MessageView::new(&members["pavel"], &members, NOW);

        let mut root = message("m1", "pavel", NOW.minutes_ago(60));
        root.reactions
            .push(domain::Reaction::new("🎉", &["pavel", "timur"]));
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
        assert_eq!(reaction.label, "party popper");
        assert_eq!((reaction.count, reaction.mine), (2, true));

        // Seen by Lena, the same reaction is not hers.
        let lena = MessageView::new(&members["lena"], &members, NOW);
        let reaction = lena
            .message(&root, None, [])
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
