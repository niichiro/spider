use std::rc::Rc;

use slint::{Color, ModelRc, StyledText, VecModel};
use spider_core::model::{ConversationKind, Delivery, Presence};
use spider_core::{
    AvatarRow, ConversationRow, EmojiRow, MemberRow, MessageRow, ReactionRow, WorkspaceRow,
};

use crate::{
    AvatarData, Conversation, ConversationKind as ShownKind, Delivery as ShownDelivery, Emoji,
    Member, Message, Presence as ShownPresence, Reaction, Workspace,
};

impl From<AvatarRow> for AvatarData {
    fn from(row: AvatarRow) -> Self {
        Self {
            initials: row.initials.into(),
            tint: Color::from_rgb_u8(
                (row.tint >> 16) as u8,
                (row.tint >> 8) as u8,
                row.tint as u8,
            ),
        }
    }
}

impl From<WorkspaceRow> for Workspace {
    fn from(row: WorkspaceRow) -> Self {
        Self {
            id: row.id.into(),
            name: row.name.into(),
            member_count: row.member_count as i32,
        }
    }
}

impl From<MemberRow> for Member {
    fn from(row: MemberRow) -> Self {
        Self {
            id: row.id.into(),
            name: row.name.into(),
            full_name: row.full_name.into(),
            title: row.title.into(),
            email: row.email.into(),
            local_time: row.local_time.into(),
            presence: match row.presence {
                Presence::Active => ShownPresence::Active,
                Presence::Away => ShownPresence::Away,
                Presence::Offline => ShownPresence::Offline,
            },
            is_me: row.is_me,
            avatar: row.avatar.into(),
        }
    }
}

impl From<ConversationRow> for Conversation {
    fn from(row: ConversationRow) -> Self {
        Self {
            id: row.id.into(),
            kind: match row.kind {
                ConversationKind::Channel => ShownKind::Channel,
                ConversationKind::Direct => ShownKind::Direct,
            },
            name: row.name.into(),
            topic: row.topic.into(),
            partner_id: row.partner_id.into(),
            member_count: row.member_count as i32,
            unread: row.unread,
            badge: row.badge.into(),
            muted: row.muted,
            favorite: row.favorite,
            is_private: row.is_private,
            presence: match row.presence {
                Presence::Active => ShownPresence::Active,
                Presence::Away => ShownPresence::Away,
                Presence::Offline => ShownPresence::Offline,
            },
            avatar: row.avatar.into(),
        }
    }
}

impl From<ReactionRow> for Reaction {
    fn from(row: ReactionRow) -> Self {
        Self {
            emoji: row.emoji.into(),
            label: row.label.into(),
            count: row.count as i32,
            mine: row.mine,
        }
    }
}

impl From<EmojiRow> for Emoji {
    fn from(row: EmojiRow) -> Self {
        Self {
            glyph: row.glyph.into(),
            label: row.label.into(),
        }
    }
}

impl From<MessageRow> for Message {
    fn from(row: MessageRow) -> Self {
        Self {
            id: row.id.into(),
            author_id: row.author_id.into(),
            author_name: row.author_name.into(),
            author: row.author.into(),
            time: row.time.into(),
            date: row.date.into(),
            text: styled_text(&row.text, &row.marked_text),
            edited: row.edited,
            deleted: row.deleted,
            compact: row.compact,
            reply_count: row.reply_count as i32,
            reply_authors: ModelRc::from(Rc::new(VecModel::from(
                row.reply_authors
                    .into_iter()
                    .map(AvatarData::from)
                    .collect::<Vec<_>>(),
            ))),
            reply_preview: row.reply_preview.into(),
            unread_replies: row.unread_replies as i32,
            reactions: ModelRc::from(Rc::new(VecModel::from(
                row.reactions
                    .into_iter()
                    .map(Reaction::from)
                    .collect::<Vec<_>>(),
            ))),
            delivery: match row.delivery {
                None => ShownDelivery::None,
                Some(Delivery::Sending) => ShownDelivery::Sending,
                Some(Delivery::Sent) => ShownDelivery::Sent,
                Some(Delivery::Read) => ShownDelivery::Read,
                Some(Delivery::Failed) => ShownDelivery::Failed,
            },
        }
    }
}

/// Whatever the renderer rejects is still shown: first without the highlighting, then as plain text.
fn styled_text(source: &str, marked: &str) -> StyledText {
    StyledText::from_markdown(marked)
        .or_else(|_| StyledText::from_markdown(source))
        .unwrap_or_else(|_| StyledText::from_plain_text(source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_is_parsed_and_bad_markup_still_shows() {
        assert_ne!(
            styled_text("**bold**", "**bold**"),
            StyledText::from_plain_text("**bold**")
        );
        // Whatever the parser rejects must not panic or vanish: the text is shown unmarked.
        let fallen_back = styled_text(
            "Thanks @Lena, look",
            "Thanks <font color=\"#1264a3\">@Lena, look",
        );
        assert_eq!(
            fallen_back,
            StyledText::from_markdown("Thanks @Lena, look").expect("markdown that parses")
        );
    }
}
