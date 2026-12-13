//! What goes to the server and comes back told of on the stream: a
//! reaction, a preference, a direct chat.

use super::support::{
    GENERAL, LATE, LENA, ME, conversation_of, conversation_where, log_where, nowhere, offline,
    online, opened, signed_in,
};
use spider_core::{
    Change, Command,
    model::{ConversationKind, Message, Preference, Presence},
};
use spider_proto::spider::v1::Presence as OnTheWire;
use std::time::Duration;

#[tokio::test]
async fn a_reaction_a_preference_and_a_new_direct_chat_come_back_from_the_server() {
    let mut signed = signed_in().await;
    let log = signed.landing.clone();
    let on = log
        .messages
        .iter()
        .rev()
        .find(|row| row.author_id != ME)
        .expect("somebody else's message")
        .id
        .clone();
    let mine_on = |row: &Message| {
        row.id == on
            && row.reactions.iter().any(|reaction| {
                reaction.emoji == ":tada:" && reaction.user_ids.iter().any(|who| who == ME)
            })
    };
    signed.core.ask(Command::SetReaction {
        message_id: on.clone(),
        emoji: ":tada:".into(),
        active: true,
    });
    log_where(&mut signed.core, |upserted, _| upserted.iter().any(mine_on)).await;
    // And off again.
    signed.core.ask(Command::SetReaction {
        message_id: on.clone(),
        emoji: ":tada:".into(),
        active: false,
    });
    log_where(&mut signed.core, |upserted, _| {
        upserted.iter().any(|row| row.id == on && !mine_on(row))
    })
    .await;
    signed.core.ask(Command::SetPreference {
        conversation_id: GENERAL.into(),
        preference: Preference::Favorite,
        value: true,
    });
    assert!(conversation_of(&mut signed.core, GENERAL).await.favorite);
    // A direct chat that was not there before.
    signed.core.ask(Command::OpenDirect {
        partner_id: "olga".into(),
    });
    let with = conversation_where(&mut signed.core, |chat| {
        chat.partner_id.as_deref() == Some("olga")
    })
    .await;
    assert_eq!(with.kind, ConversationKind::Direct);
    let log = opened(&mut signed.core).await;
    assert_eq!(log.conversation_id, with.id);
    assert!(log.messages.is_empty(), "a chat that is new has no log yet");
    assert!(!log.has_older);
}

#[tokio::test]
async fn nothing_is_set_of_a_reaction_a_preference_or_a_direct_chat_while_the_server_is_away() {
    let mut signed = signed_in().await;
    let on = signed
        .landing
        .messages
        .iter()
        .rev()
        .find(|row| row.author_id != ME)
        .expect("somebody else's message")
        .id
        .clone();
    // A chat that is not starred yet.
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
        matches!(
            change,
            Change::LogChanged { .. } | Change::Opened(_) | Change::ConversationUpdated(_)
        )
    };
    // A reaction to what is not there is not set, and changes nothing.
    signed.core.ask(Command::SetReaction {
        message_id: "nowhere".into(),
        emoji: ":tada:".into(),
        active: true,
    });
    signed
        .core
        .hears_nothing_of(set, Duration::from_millis(500))
        .await;

    // The server away: none of it goes through, and nothing is said of it.
    // (A connection nobody answers takes its time to be refused.)
    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    signed.core.ask(Command::SetReaction {
        message_id: on.clone(),
        emoji: ":tada:".into(),
        active: true,
    });
    signed.core.ask(Command::SetPreference {
        conversation_id: chat.clone(),
        preference: Preference::Favorite,
        value: true,
    });
    signed.core.ask(Command::OpenDirect {
        partner_id: "olga".into(),
    });
    signed
        .core
        .hears_nothing_of(set, Duration::from_secs(3))
        .await;
    // Nor kept for later: back on the server, nothing comes of it.
    signed.door.opens_to(signed.server);
    online(&mut signed.core).await;
    let comes_of_it = |change: &Change| match change {
        Change::Opened(_) => true,
        Change::ConversationUpdated(told) => {
            (told.favorite && !starred.contains(&told.id))
                || told.partner_id.as_deref() == Some("olga")
        }
        Change::ConversationList(told) => {
            let now: Vec<String> = told
                .iter()
                .filter(|told| told.favorite)
                .map(|told| told.id.clone())
                .collect();
            now != starred
                || told
                    .iter()
                    .any(|told| told.partner_id.as_deref() == Some("olga"))
        }
        _ => false,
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
        .with_world(|world| world.set_presence(LENA, now).expect("Lena is found"));
    let told = signed
        .core
        .next_that(|change| matches!(change, Change::MemberUpdated(member) if member.id == LENA))
        .await;
    let Change::MemberUpdated(lena) = told else {
        unreachable!("waited for it")
    };
    assert_eq!(lena.presence, as_kept(now));
    assert_eq!(lena.name, signed.lena.name, "and nothing else changed");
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
    signed.core.ask(Command::SetPreference {
        conversation_id: chat.clone(),
        preference: Preference::Muted,
        value: true,
    });
    let muted = conversation_where(&mut signed.core, |told| told.id == chat).await;
    assert!(muted.muted);
}
