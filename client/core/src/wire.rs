//! What the server sends, turned into what the client keeps. The shapes of
//! the wire stop here: beyond it everything is the model's.

use spider_proto::spider::v1;

use crate::model::{
    Conversation, ConversationKind, Member, Message, Preference, Presence, Reaction, Timestamp,
    Workspace,
};

pub(crate) fn workspace(from: &v1::Workspace) -> Workspace {
    Workspace {
        id: from.id.clone(),
        name: from.name.clone(),
        member_count: from.member_count,
    }
}

pub(crate) fn member(from: &v1::Member) -> Member {
    Member {
        id: from.id.clone(),
        name: from.name.clone(),
        full_name: from.full_name.clone(),
        title: from.title.clone(),
        email: from.email.clone(),
        presence: presence(from.presence),
        color: from.color,
        utc_offset: from.utc_offset,
    }
}

pub(crate) fn conversation(from: &v1::Conversation) -> Conversation {
    // What the server gives for the caller; none of it is all zeros.
    let state = from.state.unwrap_or_default();
    Conversation {
        id: from.id.clone(),
        kind: match v1::ConversationKind::try_from(from.kind) {
            Ok(v1::ConversationKind::Direct) => ConversationKind::Direct,
            _ => ConversationKind::Channel,
        },
        name: from.name.clone(),
        topic: from.topic.clone(),
        partner_id: (!from.partner_id.is_empty()).then(|| from.partner_id.clone()),
        member_ids: from.member_ids.clone(),
        is_private: from.is_private,
        last_seq: from.last_seq,
        last_message_at: optional(from.last_message_at_ms),
        favorite: state.favorite,
        muted: state.muted,
        last_read_seq: state.last_read_seq,
        unread: state.unread_count,
        mentions: state.mention_count,
    }
}

pub(crate) fn message(from: &v1::Message) -> Message {
    Message {
        id: from.id.clone(),
        conversation_id: from.conversation_id.clone(),
        thread_root_id: (!from.thread_root_id.is_empty()).then(|| from.thread_root_id.clone()),
        author_id: from.author_id.clone(),
        // What the server sends is taken; its position says where.
        seq: Some(from.seq),
        at: Timestamp::from_millis(whole(from.created_ms)),
        text: from.text.clone(),
        edited: from.edited_ms > 0,
        deleted: from.deleted,
        reactions: from.reactions.iter().map(reaction).collect(),
        reply_count: from.reply_count,
        reply_authors: from.reply_author_ids.clone(),
        last_reply_at: optional(from.thread_last_reply_at_ms),
        unread_replies: from.unread_replies,
        // Filled in for the author only.
        recipients: from.recipient_ids.clone(),
        read_by: Vec::new(),
        failed: false,
    }
}

pub(crate) fn preference(preference: Preference) -> v1::Preference {
    match preference {
        Preference::Favorite => v1::Preference::Favorite,
        Preference::Muted => v1::Preference::Muted,
    }
}

fn reaction(from: &v1::Reaction) -> Reaction {
    Reaction {
        emoji: from.emoji.clone(),
        user_ids: from.user_ids.clone(),
    }
}

pub(crate) fn presence(code: i32) -> Presence {
    match v1::Presence::try_from(code) {
        Ok(v1::Presence::Active) => Presence::Active,
        Ok(v1::Presence::Away) => Presence::Away,
        _ => Presence::Offline,
    }
}

/// A moment the server gives; before the epoch, or unknown, is the epoch.
fn whole(ms: i64) -> u64 {
    u64::try_from(ms).unwrap_or(0)
}

/// A moment the server gives, where zero means none.
fn optional(ms: i64) -> Option<Timestamp> {
    (ms > 0).then(|| Timestamp::from_millis(whole(ms)))
}

#[cfg(test)]
mod tests {
    use spider_proto::spider::v1::{Conversation, ConversationState, Member, Message};

    use super::{conversation, member, message};
    use crate::model::{ConversationKind, Presence, Timestamp};

    #[test]
    fn a_member_comes_with_their_presence_whatever_the_server_numbers_it() {
        let from = |presence: i32| Member {
            id: "pavel".into(),
            name: "Pavel".into(),
            full_name: "Pavel Sorokin".into(),
            title: "Engineer".into(),
            email: "pavel@artek.example".into(),
            presence,
            color: 0x11_22_33,
            utc_offset: 3,
        };
        assert_eq!(member(&from(1)).presence, Presence::Active);
        assert_eq!(member(&from(2)).presence, Presence::Away);
        // Offline, and whatever number was not known when the client was built.
        assert_eq!(member(&from(3)).presence, Presence::Offline);
        assert_eq!(member(&from(9)).presence, Presence::Offline);
        assert_eq!(member(&from(1)).initials(), "PS");
    }

    #[test]
    fn what_the_server_leaves_empty_is_none_and_zero() {
        let chat = conversation(&Conversation {
            id: "general".into(),
            kind: 1,
            name: "general".into(),
            topic: String::new(),
            partner_id: String::new(),
            member_ids: vec!["pavel".into()],
            is_private: false,
            last_seq: 0,
            last_message_at_ms: 0,
            state: Some(ConversationState::default()),
        });
        assert_eq!(chat.partner_id, None);
        assert_eq!(chat.last_message_at, None);
        assert_eq!((chat.unread, chat.mentions), (0, 0));

        let row = message(&Message {
            id: "m1".into(),
            conversation_id: "general".into(),
            seq: 7,
            ..Default::default()
        });
        assert_eq!(row.thread_root_id, None);
        assert_eq!(row.seq, Some(7));
        assert_eq!(row.last_reply_at, None);
        assert!(!row.edited);
    }

    #[test]
    fn a_direct_chat_is_a_direct_chat_and_a_reply_a_reply() {
        let chat = conversation(&Conversation {
            kind: 2,
            partner_id: "lena".into(),
            state: Some(ConversationState {
                favorite: true,
                last_read_seq: 4,
                unread_count: 2,
                ..Default::default()
            }),
            ..Default::default()
        });
        assert_eq!(chat.kind, ConversationKind::Direct);
        assert_eq!(chat.partner_id.as_deref(), Some("lena"));
        assert!(chat.favorite);
        assert_eq!((chat.last_read_seq, chat.unread), (4, 2));

        let reply = message(&Message {
            thread_root_id: "m1".into(),
            edited_ms: 5,
            thread_last_reply_at_ms: 9,
            reply_author_ids: vec!["lena".into()],
            ..Default::default()
        });
        assert!(reply.is_reply());
        assert_eq!(reply.thread_root_id.as_deref(), Some("m1"));
        assert!(reply.edited);
        assert_eq!(reply.last_reply_at, Some(Timestamp::from_millis(9)));
        assert_eq!(reply.reply_authors, ["lena"]);
    }
}
