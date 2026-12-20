use super::support::{
    GENERAL, LATE, LENA, ME, WITH_LENA, chat_where, conversation_of, conversation_where, is_a_list,
    member_where, nowhere, offline, online, opened, signed_in, tells_of,
};
use spider_core::{
    AvatarRow, Change, Command, MemberRow, MessageRow,
    model::{ConversationKind, Preference, Presence},
};
use spider_proto::spider::v1::Presence as OnTheWire;
use std::time::Duration;

#[tokio::test]
async fn a_reaction_a_preference_and_a_new_direct_chat_come_back_from_the_server() {
    let mut signed = signed_in().await;
    let chat = signed.landing.clone();
    let on = chat
        .rows
        .iter()
        .rev()
        .find(|row| row.author_id != ME)
        .expect("somebody else's message")
        .id
        .clone();
    let mine_on = |row: &MessageRow| {
        row.id == on
            && row
                .reactions
                .iter()
                .any(|reaction| reaction.emoji == ":tada:" && reaction.mine)
    };
    signed.core.ask(Command::ToggleReaction {
        message_id: on.clone(),
        emoji: ":tada:".into(),
    });
    chat_where(&mut signed.core, |upserted, _| upserted.iter().any(mine_on)).await;
    signed.core.ask(Command::ToggleReaction {
        message_id: on.clone(),
        emoji: ":tada:".into(),
    });
    chat_where(&mut signed.core, |upserted, _| {
        upserted.iter().any(|row| row.id == on && !mine_on(row))
    })
    .await;
    signed.core.ask(Command::TogglePreference {
        conversation_id: GENERAL.into(),
        preference: Preference::Favorite,
    });
    assert!(conversation_of(&mut signed.core, GENERAL).await.favorite);
    signed.core.ask(Command::OpenDirect {
        partner_id: "olga".into(),
    });
    let with = conversation_where(&mut signed.core, |chat| chat.partner_id == "olga").await;
    assert_eq!(with.kind, ConversationKind::Direct);
    let chat = opened(&mut signed.core).await;
    assert_eq!(chat.conversation_id, with.id);
    assert!(chat.rows.is_empty(), "a chat that is new has no log yet");
    assert!(!chat.has_older);
}

#[tokio::test]
async fn nothing_is_set_of_a_reaction_a_preference_or_a_direct_chat_while_the_server_is_away() {
    let mut signed = signed_in().await;
    let on = signed
        .landing
        .rows
        .iter()
        .rev()
        .find(|row| row.author_id != ME)
        .expect("somebody else's message")
        .id
        .clone();
    let chat = signed
        .chats
        .iter()
        .find(|chat| !chat.favorite)
        .expect("a chat that is not starred")
        .id
        .clone();
    let starred: Vec<String> = signed
        .chats
        .iter()
        .filter(|chat| chat.favorite)
        .map(|chat| chat.id.clone())
        .collect();
    let set = |change: &Change| {
        matches!(change, Change::ChatChanged(_) | Change::ChatOpened { .. }) || is_a_list(change)
    };
    signed.core.ask(Command::ToggleReaction {
        message_id: "nowhere".into(),
        emoji: ":tada:".into(),
    });
    signed
        .core
        .hears_nothing_of(set, Duration::from_millis(500))
        .await;

    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    signed.core.ask(Command::ToggleReaction {
        message_id: on.clone(),
        emoji: ":tada:".into(),
    });
    signed.core.ask(Command::TogglePreference {
        conversation_id: chat.clone(),
        preference: Preference::Favorite,
    });
    signed.core.ask(Command::OpenDirect {
        partner_id: "olga".into(),
    });
    signed
        .core
        .hears_nothing_of(set, Duration::from_millis(500))
        .await;
    // Nor kept for later: back on the server, nothing comes of it.
    signed.door.opens_to(signed.server);
    online(&mut signed.core).await;
    let comes_of_it = |change: &Change| {
        matches!(change, Change::ChatOpened { .. })
            || tells_of(change, |chat| {
                chat.partner_id == "olga" || (chat.favorite && !starred.contains(&chat.id))
            })
    };
    signed.core.hears_nothing_of(comes_of_it, LATE).await;
}

#[tokio::test]
async fn a_member_whose_presence_changed_is_told_of_as_they_are_now() {
    let mut signed = signed_in().await;
    // Lena is told of as the cache has her; let it be otherwise.
    let as_kept = |on_the_wire: OnTheWire| match on_the_wire {
        OnTheWire::Active => Presence::Active,
        OnTheWire::Away => Presence::Away,
        _ => Presence::Offline,
    };
    let now = if signed.lena.presence == Presence::Away {
        OnTheWire::Active
    } else {
        OnTheWire::Away
    };
    signed
        .app
        .with_world(|world| world.set_presence(LENA, now, None).expect("Lena is found"));
    let lena = member_where(&mut signed.core, |member| member.id == LENA).await;
    assert_eq!(lena.presence, as_kept(now));
    assert_eq!(
        but_for_presence(&lena),
        but_for_presence(&signed.lena),
        "and nothing else changed"
    );
    // Her chat in the list shows her as she is now too.
    let chat = conversation_where(&mut signed.core, |chat| chat.id == WITH_LENA).await;
    assert_eq!(chat.presence, as_kept(now));
}

#[tokio::test]
async fn a_chat_is_muted_as_it_is_starred() {
    let mut signed = signed_in().await;
    let chat = signed
        .chats
        .iter()
        .find(|chat| !chat.muted)
        .expect("a chat that is not muted")
        .id
        .clone();
    signed.core.ask(Command::TogglePreference {
        conversation_id: chat.clone(),
        preference: Preference::Muted,
    });
    let muted = conversation_where(&mut signed.core, |told| told.id == chat).await;
    assert!(muted.muted);
}

/// What the row shows of a member, but how they are and the time where they are.
fn but_for_presence(member: &MemberRow) -> (String, String, String, String, AvatarRow, bool) {
    (
        member.name.clone(),
        member.full_name.clone(),
        member.title.clone(),
        member.email.clone(),
        member.avatar.clone(),
        member.is_me,
    )
}
