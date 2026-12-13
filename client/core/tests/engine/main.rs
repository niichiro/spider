//! The core against the real server, in this process, over real gRPC: from
//! the sign-in to a message read, with the network going away and coming
//! back in between.
//!
//! Time is the real one here. Two sides wait on it — the actors of the mock
//! and the timers of the core — and what goes between them is waited on for
//! real too.

use std::time::Duration;

use spider_core::{
    Change, Command, Connection, Options, PAGE, Password,
    api::Api,
    model::{
        Conversation, ConversationKind, Delivery, Member, Message, Preference, SignInError,
        Timestamp,
    },
};
use spider_proto::spider::v1::{EventEnvelope, TypingEvent, event_envelope::Event};
use spider_server::mock::world::ChatKind;
use spider_server::mock::world::now as server_now;
use tokio::{
    sync::mpsc,
    time::{Instant, timeout, timeout_at},
};
use tokio_stream::StreamExt;
use tonic::codec::Streaming;

/// What the core says of itself, when `RUST_LOG` asks for it.
mod support;

use spider_server::Config;
use support::{
    ANSWER_AFTER, Door, EARLY, GENERAL, HEARTBEAT, IDLE, LATE, LENA, LENA_EMAIL, MAIN, ME,
    MY_EMAIL, PASSWORD, RANDOM, READ_AFTER, Running, TYPING_AFTER, WHILE, WITH_LENA,
    conversation_of, conversation_where, conversations, fill, got, heed, ids, log_where, members,
    mine_got, nowhere, offline, online, opened, prepended, said_ids, said_in, sign_in,
    signed_chats_of, signed_in, the_one, thread_opened, thread_prepended, thread_where,
    typing_where,
};

// ---- signing in ----

#[tokio::test]
async fn a_member_signs_in_and_is_put_into_the_workspace() {
    let signed = signed_in().await;

    assert_eq!(signed.me.id, ME);
    let main = signed
        .app
        .list_workspaces()
        .into_iter()
        .find(|space| space.id == MAIN)
        .expect("the space is on the list");
    assert_eq!(signed.workspace, main.name);

    // Everybody of the space, and the chats the member takes part in.
    let (in_space, chats_of_mine) = signed.app.with_world(|world| {
        (
            world
                .members
                .iter()
                .filter(|member| world.in_space(MAIN, &member.id))
                .count(),
            world
                .chats
                .iter()
                .filter(|chat| chat.member_ids.iter().any(|member| member == ME))
                .count(),
        )
    });
    assert_eq!(
        (signed.members.len(), signed.chats.len()),
        (in_space, chats_of_mine)
    );

    // The session lies where the next start finds it.
    assert!(signed.data.path().join("session.json").is_file());
}

#[tokio::test]
async fn a_sign_in_that_is_turned_away_says_why_and_keeps_no_session() {
    let (server, _app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(server, data.path()).await;
    online(&mut core).await;

    core.ask(Command::SignIn {
        workspace_id: MAIN.into(),
        email: MY_EMAIL.into(),
        password: Password::new("not-the-password".into()),
    });
    assert_eq!(
        core.next().await,
        Change::SignInFailed(SignInError::InvalidCredentials)
    );
    core.hears_nothing_of(|_| true, Duration::from_millis(300))
        .await;
    assert!(!data.path().join("session.json").exists());
}

#[tokio::test]
async fn a_sign_in_that_cannot_reach_the_server_says_so() {
    let (server, _app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    door.opens_to(nowhere().await);
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;

    assert_eq!(core.next().await, Change::SignedOut);
    assert_eq!(
        core.next().await,
        Change::Connection(Connection::Connecting)
    );
    assert_eq!(core.next().await, Change::Connection(Connection::Offline));

    core.ask(sign_in());
    assert_eq!(
        core.next().await,
        Change::SignInFailed(SignInError::Offline)
    );
    assert!(!data.path().join("session.json").exists());
}

// ---- the log of a chat ----

#[tokio::test]
async fn the_open_chat_shows_its_last_page_and_earlier_pages_on_demand() {
    let mut signed = signed_in().await;
    fill(RANDOM, &signed.app);
    let all = said_in(RANDOM, &signed.app);
    assert!(all.len() >= PAGE * 2);

    signed
        .core
        .ask(Command::OpenConversation { id: RANDOM.into() });
    let log = opened(&mut signed.core).await;
    assert_eq!(log.conversation_id, RANDOM);
    assert_eq!(log.messages.len(), PAGE, "{:#?}", log);
    assert_eq!(
        ids(&log.messages),
        said_ids(&all[all.len() - PAGE..]),
        "the newest page, oldest first"
    );
    assert!(log.has_older);

    signed.core.ask(Command::LoadOlder);
    let page = prepended(&mut signed.core).await;
    assert_eq!(page.messages.len(), PAGE);
    assert_eq!(
        ids(&page.messages),
        said_ids(&all[all.len() - PAGE * 2..all.len() - PAGE]),
        "the page before it"
    );
    assert!(page.has_older);
}

// ---- sending ----

#[tokio::test]
async fn a_message_goes_from_sending_to_sent_to_read_as_the_other_member_gets_to_it() {
    let mut signed = signed_in().await;
    signed.core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    opened(&mut signed.core).await;

    let sent_at = Instant::now();
    signed.core.ask(Command::Send {
        conversation_id: WITH_LENA.into(),
        thread_root_id: None,
        text: "The receipts are in.".into(),
    });

    // On its way at once.
    let sending = mine_got(&mut signed.core, Delivery::Sending).await;
    assert_eq!(sending.text, "The receipts are in.");
    assert!(sent_at.elapsed() < TYPING_AFTER - EARLY);
    let key = sending.id;

    // What the server made of it takes the place of what waited for it.
    let (sent, removed) = log_where(&mut signed.core, |_, removed| removed.contains(&key)).await;
    assert_ne!(sent[0].id, key);
    assert_eq!(removed, [key]);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].text, "The receipts are in.");
    assert_eq!(sent[0].delivery(ME), Some(Delivery::Sent));

    // Lena types, reads and answers: each as it happens, not before.
    assert_eq!(
        typing_where(&mut signed.core, None, |who| !who.is_empty()).await,
        (None, vec![signed.lena.clone()])
    );
    assert!(
        sent_at.elapsed() >= TYPING_AFTER - EARLY,
        "she types after a second"
    );
    // Every message of the member's is told of with it.
    log_where(&mut signed.core, |upserted, _| {
        upserted
            .iter()
            .any(|row| row.id == sent[0].id && row.delivery(ME) == Some(Delivery::Read))
    })
    .await;
    assert!(
        sent_at.elapsed() >= READ_AFTER - EARLY,
        "she reads after two and a half"
    );
    // And answers; the moment the answer lands she is typing no more.
    let mut answered = false;
    let mut quiet = false;
    signed
        .core
        .until(|change| {
            answered |= matches!(change, Change::LogChanged { upserted, .. }
                if upserted.iter().any(|row| row.author_id == LENA));
            quiet |= matches!(change, Change::Typing { members, .. } if members.is_empty());
            answered && quiet
        })
        .await;
    assert!(
        sent_at.elapsed() >= ANSWER_AFTER - EARLY,
        "she answers after four"
    );
}

#[tokio::test]
async fn a_message_the_server_will_not_take_is_shown_failed_and_can_be_tried_or_dropped() {
    let mut signed = signed_in().await;
    // The member is taken out of the chat behind the client's back.
    signed.app.with_world(|world| {
        for chat in world.chats.iter_mut().filter(|chat| chat.id == GENERAL) {
            chat.member_ids.retain(|member| member != ME);
        }
    });

    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: "Anybody there?".into(),
    });
    let sending = mine_got(&mut signed.core, Delivery::Sending).await;
    assert_eq!(sending.text, "Anybody there?");
    let key = sending.id;
    assert_eq!(mine_got(&mut signed.core, Delivery::Failed).await.id, key);

    // Tried again: the same way, to the same end.
    signed.core.ask(Command::Retry {
        message_id: key.clone(),
    });
    assert_eq!(mine_got(&mut signed.core, Delivery::Sending).await.id, key);
    assert_eq!(mine_got(&mut signed.core, Delivery::Failed).await.id, key);

    // Dropped: out of the log.
    signed.core.ask(Command::Discard {
        message_id: key.clone(),
    });
    let (left, removed) = log_where(&mut signed.core, |_, removed| !removed.is_empty()).await;
    assert_eq!(removed, [key]);
    assert!(left.is_empty());
}

#[tokio::test]
async fn a_message_written_while_the_server_is_away_waits_and_goes_once_it_is_back() {
    let mut signed = signed_in().await;
    let text = "Said while the server was away";

    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;

    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: text.into(),
    });
    let waiting = mine_got(&mut signed.core, Delivery::Sending).await;
    assert_eq!(waiting.text, text);
    let key = waiting.id;

    // It goes nowhere as long as the server cannot be reached, and nobody is
    // told otherwise.
    signed
        .core
        .hears_nothing_of(
            |change| {
                matches!(
                    change,
                    Change::LogChanged { .. } | Change::Connection(Connection::Online)
                )
            },
            Duration::from_secs(2),
        )
        .await;

    signed.door.opens_to(signed.server);
    online(&mut signed.core).await;
    let (sent, removed) = log_where(&mut signed.core, |_, removed| removed.contains(&key)).await;
    assert_eq!(removed, [key]);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].text, text);
    assert_eq!(sent[0].delivery(ME), Some(Delivery::Sent));

    // And it went once.
    let said = said_in(GENERAL, &signed.app);
    assert_eq!(said.iter().filter(|row| row.text == text).count(), 1);
}

// ---- reading ----

#[tokio::test]
async fn what_the_member_sees_of_a_chat_is_marked_read_a_moment_later() {
    let mut signed = signed_in().await;
    let chat = signed
        .chats
        .iter()
        .find(|chat| chat.id == WITH_LENA)
        .expect("the chat with Lena");
    assert!(chat.unread > 0, "the seed leaves something to read");
    signed.core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    opened(&mut signed.core).await;

    // That the chat is open does not read it.
    signed
        .core
        .hears_nothing_of(
            |change| matches!(change, Change::ConversationUpdated(chat) if chat.id == WITH_LENA),
            Duration::from_secs(1),
        )
        .await;

    // Seen to the end: read.
    signed.core.ask(Command::Reading {
        thread_root_id: None,
        reading: true,
    });
    assert_eq!(conversation_of(&mut signed.core, WITH_LENA).await.unread, 0);
    // The server knows it too.
    let unread = signed.app.with_world(|world| {
        world
            .conversation(world.chat(WITH_LENA).expect("the chat"), ME)
            .state
            .expect("the state as the member sees it")
            .unread_count
    });
    assert_eq!(unread, 0);
}

// ---- the stream ----

#[tokio::test]
async fn the_next_start_shows_what_was_kept_before_the_server_is_heard() {
    let mut signed = signed_in().await;
    fill(RANDOM, &signed.app);
    signed
        .core
        .ask(Command::OpenConversation { id: RANDOM.into() });
    let first = opened(&mut signed.core).await;
    signed.core.ask(Command::LoadOlder);
    prepended(&mut signed.core).await;
    assert_eq!(first.messages.len(), PAGE);

    // The client is closed with the server away.
    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    signed.core.stop().await;

    // Started again, with the server still away.
    let mut again = Running::at(signed.door.at, signed.data.path()).await;
    let (me, workspace) = match again.next().await {
        Change::SignedIn { me, workspace } => (me, workspace),
        other => panic!("the start begins with the member the session is of: {other:?}"),
    };
    assert_eq!(me.id, ME);
    assert_eq!(workspace, signed.workspace);
    let members = members(&mut again).await;
    assert_eq!(ids_of(&members), ids_of(&signed.members));
    let chats = conversations(&mut again).await;
    assert_eq!(chat_ids(&chats), chat_ids(&signed.chats));
    // The open chat with what was kept of its log: a page, the newest.
    let kept = opened(&mut again).await;
    assert_eq!(kept.conversation_id, RANDOM);
    assert_eq!(
        kept.messages.len(),
        PAGE,
        "a page is kept of a log, not more"
    );
    assert_eq!(ids(&kept.messages), ids(&first.messages));
    assert!(kept.has_older);
    assert_eq!(
        again.next().await,
        Change::Connection(Connection::Connecting)
    );
    assert_eq!(again.next().await, Change::Connection(Connection::Offline));

    // The server is back: nothing is shown twice.
    signed.door.opens_to(signed.server);
    online(&mut again).await;
    again
        .hears_nothing_of(
            |change| matches!(change, Change::Opened(_) | Change::LogChanged { .. }),
            Duration::from_secs(2),
        )
        .await;
}

fn ids_of(members: &[Member]) -> Vec<&str> {
    members.iter().map(|member| member.id.as_str()).collect()
}

fn chat_ids(chats: &[Conversation]) -> Vec<&str> {
    chats.iter().map(|chat| chat.id.as_str()).collect()
}

#[tokio::test]
async fn what_the_server_says_was_missed_is_asked_for_anew() {
    let mut signed = signed_in().await;
    let all = said_in(GENERAL, &signed.app);

    signed.app.resync(ME);

    // From a snapshot: everybody and every chat again, and the open chat's
    // log anew.
    assert_eq!(members(&mut signed.core).await.len(), signed.members.len());
    assert_eq!(
        conversations(&mut signed.core).await.len(),
        signed.chats.len()
    );
    let log = opened(&mut signed.core).await;
    assert_eq!(
        ids(&log.messages),
        said_ids(&all[all.len().saturating_sub(PAGE)..])
    );
    let mut once = ids(&log.messages);
    once.sort();
    once.dedup();
    assert_eq!(once.len(), log.messages.len(), "and once");
}

#[tokio::test]
async fn a_session_the_server_no_longer_knows_ends_in_the_sign_in_screen() {
    let mut signed = signed_in().await;
    // A server that never heard of the session takes the place of the old one.
    let (other, _other) = spider_server::start_in_background(Config::default())
        .await
        .expect("another server starts");

    signed.door.opens_to(other);
    assert_eq!(
        signed
            .core
            .next_that(|change| change == &Change::SignedOut)
            .await,
        Change::SignedOut
    );
    assert_eq!(
        signed.core.next().await,
        Change::SignInFailed(SignInError::SessionExpired)
    );
    // The sign-in screen is put together again from what that server says.
    assert!(
        matches!(
            signed
                .core
                .next_that(|change| matches!(change, Change::Workspaces(_)))
                .await,
            Change::Workspaces(_)
        ),
        "the spaces are listed again"
    );
    assert!(!signed.data.path().join("session.json").exists());
}

#[tokio::test]
async fn the_others_are_told_of_the_typing_as_long_as_it_goes_on_and_of_its_end() {
    let mut signed = signed_in().await;
    // Lena, on a client of her own: the stream as the server gives it to her.
    let api = Api::new(&format!("http://{}", signed.server)).expect("the server is an address");
    let hers = api
        .sign_in(MAIN, LENA_EMAIL, PASSWORD)
        .await
        .expect("Lena signs in");
    let mut events = api
        .open_stream(&hers.access_token, 0)
        .await
        .expect("Lena's stream opens");

    signed.core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    opened(&mut signed.core).await;

    let started = Instant::now();
    signed.core.ask(Command::Typing {
        thread_root_id: None,
        typing: true,
    });

    let first = typing_of(&mut events).await;
    assert!(
        first.until_ms > Timestamp::now().as_millis() as i64,
        "said to last into the future"
    );
    assert!(started.elapsed() < HEARTBEAT - EARLY, "said at once");

    // Said of again while it goes on.
    let second = typing_of(&mut events).await;
    assert!(second.until_ms > Timestamp::now().as_millis() as i64);
    let beat = started.elapsed();
    assert!(
        (HEARTBEAT - EARLY..IDLE - EARLY).contains(&beat),
        "said again after {beat:?}"
    );

    // Left alone: said to have stopped, and nothing more comes of it.
    let third = typing_of(&mut events).await;
    assert_eq!(third.until_ms, 0, "nothing is left of it");
    let stopped = started.elapsed();
    assert!(
        (IDLE - EARLY..IDLE + LATE).contains(&stopped),
        "stopped after {stopped:?}"
    );
    let until = Instant::now() + Duration::from_secs(3);
    assert!(typing_till(&mut events, until).await.is_none());
}

/// The next time Lena's stream says the member is typing in the chat with
/// her, before `until`; `None` when it does not.
async fn typing_till(events: &mut Streaming<EventEnvelope>, until: Instant) -> Option<TypingEvent> {
    loop {
        let envelope = match timeout_at(until, events.next()).await {
            Ok(Some(Ok(envelope))) => envelope,
            Ok(Some(Err(status))) => panic!("Lena's stream broke: {status}"),
            Ok(None) => panic!("Lena's stream ended"),
            Err(_elapsed) => return None,
        };
        if let Some(Event::Typing(typing)) = envelope.event
            && typing.member_id == ME
            && typing.conversation_id == WITH_LENA
        {
            return Some(typing);
        }
    }
}

async fn typing_of(events: &mut Streaming<EventEnvelope>) -> TypingEvent {
    let until = Instant::now() + WHILE;
    typing_till(events, until)
        .await
        .expect("the member is said to be typing")
}

// ---- a thread ----

#[tokio::test]
async fn a_thread_is_brought_as_it_is_opened_and_a_reply_in_it_goes_the_way_of_a_message() {
    let mut signed = signed_in().await;
    let log = signed.landing.clone();
    let root = log
        .messages
        .last()
        .expect("a message to hang a thread on")
        .id
        .clone();
    // More than a page of replies, by Lena.
    signed.app.with_world(|world| {
        for number in 0..(PAGE + 5) {
            world
                .answer(LENA, GENERAL, &root, format!("Reply {number}"))
                .expect("posted");
        }
    });
    let (_, theirs, _) = signed.app.with_world(|world| {
        world
            .list_replies(ME, &root, 0, 100)
            .expect("a member of the chat")
    });

    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    let thread = thread_opened(&mut signed.core).await;
    assert_eq!(thread.root.id, root);
    assert_eq!(thread.replies.len(), PAGE);
    assert_eq!(
        ids(&thread.replies),
        said_ids(&theirs[theirs.len() - PAGE..]),
        "the newest page, oldest first"
    );
    assert!(thread.has_older);

    signed.core.ask(Command::LoadOlderReplies);
    let page = thread_prepended(&mut signed.core).await;
    assert_eq!(page.messages.len(), 5, "what was before the page");
    assert!(!page.has_older);

    // A reply goes the way a message does.
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: Some(root.clone()),
        text: "On it.".into(),
    });
    let sending = thread_where(&mut signed.core, |upserted, _| {
        got(upserted, Delivery::Sending)
    })
    .await
    .0;
    let key = the_one(sending, Delivery::Sending).id;
    let (sent, removed) = thread_where(&mut signed.core, |_, removed| removed.contains(&key)).await;
    assert_eq!(removed, [key]);
    assert_eq!(the_one(sent, Delivery::Sent).text, "On it.");

    // The root heard of it, there where the log shows it and in the thread.
    let replies = signed
        .app
        .with_world(|world| world.presented(&root, ME).expect("the root").reply_count);
    let heard = |row: &Message| row.id == root && row.reply_count >= replies;
    log_where(&mut signed.core, |upserted, _| upserted.iter().any(heard)).await;
    thread_where(&mut signed.core, |upserted, _| upserted.iter().any(heard)).await;

    // Typing in the thread is told of as of the thread.
    signed.app.with_world(|world| {
        world
            .typing(LENA, GENERAL, &root, server_now() + 6000)
            .expect("Lena types")
    });
    assert_eq!(
        typing_where(&mut signed.core, Some(&root), |who| !who.is_empty()).await,
        (Some(root.clone()), vec![signed.lena.clone()])
    );
    signed
        .app
        .with_world(|world| world.typing(LENA, GENERAL, &root, 0).expect("she stopped"));
    assert_eq!(
        typing_where(&mut signed.core, Some(&root), |who| who.is_empty()).await,
        (Some(root), vec![])
    );
}

#[tokio::test]
async fn a_reply_that_waited_in_a_thread_is_read_as_the_thread_is_opened() {
    let mut signed = signed_in().await;
    let root = signed
        .landing
        .messages
        .last()
        .expect("a message to hang a thread on")
        .id
        .clone();
    // A reply by Lena while the thread is not open: the root says so.
    signed
        .app
        .with_world(|world| world.answer(LENA, GENERAL, &root, "On my way.".into()))
        .expect("posted");
    log_where(&mut signed.core, |upserted, _| {
        upserted
            .iter()
            .any(|row| row.id == root && row.unread_replies == 1)
    })
    .await;

    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    assert_eq!(thread_opened(&mut signed.core).await.root.id, root);
    // The UI reads the thread as it shows it.
    signed.core.ask(Command::Reading {
        thread_root_id: Some(root.clone()),
        reading: true,
    });
    // A moment later the reply is read, and the root in the log says so.
    let (cleared, _) = log_where(&mut signed.core, |upserted, _| {
        upserted.iter().any(|row| row.id == root)
    })
    .await;
    let shown = cleared.iter().find(|row| row.id == root);
    assert_eq!(
        shown.map(|row| row.unread_replies),
        Some(0),
        "the badge stayed on a thread that is open"
    );
}

// ---- a reaction, a preference, a direct chat ----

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

// ---- signing out ----

#[tokio::test]
async fn signing_out_ends_the_session_on_the_server_and_forgets_it_on_the_disk() {
    let mut signed = signed_in().await;
    let token = spider_core::session::load(signed.data.path())
        .expect("the folder is read")
        .expect("the session was kept")
        .access_token;

    signed.core.ask(Command::SignOut);
    assert_eq!(signed.core.next().await, Change::SignedOut);
    // Back on the sign-in screen, with what there is to choose from.
    online(&mut signed.core).await;

    // Nothing of the account is left on the disk.
    let left: Vec<_> = std::fs::read_dir(signed.data.path())
        .expect("the folder is there")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert!(left.is_empty(), "{left:?}");

    // And the token opens nothing any more.
    let api = Api::new(&format!("http://{}", signed.server)).expect("the server is an address");
    let refused = api
        .open_stream(&token, 0)
        .await
        .expect_err("the session is over");
    assert_eq!(
        refused.reason(),
        Some(spider_core::api::Reason::Unauthenticated)
    );
}

#[tokio::test]
async fn a_sign_in_again_after_a_sign_out_lands_where_the_first_one_did() {
    let (server, _app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;
    online(&mut core).await;
    core.ask(sign_in());
    let first = opened(&mut core).await;

    core.ask(Command::SignOut);
    assert_eq!(core.next().await, Change::SignedOut);
    online(&mut core).await;

    // The cache that was forgotten is made anew, and the member is put
    // where they were.
    core.ask(sign_in());
    let again = opened(&mut core).await;
    assert_eq!(again.conversation_id, first.conversation_id);
    assert_eq!(ids(&again.messages), ids(&first.messages));
    // The core went on as before: a chat opens, and is shown.
    core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    let with_lena = opened(&mut core).await;
    assert_eq!(with_lena.conversation_id, WITH_LENA);
    assert!(!with_lena.messages.is_empty());
    core.stop().await;
}

#[tokio::test]
async fn a_chat_asked_for_before_its_list_came_is_shown_once_it_is() {
    let (server, _app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;
    online(&mut core).await;
    core.ask(sign_in());
    // Asked for at once, while the cache is new and lists nothing.
    core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });

    // Nothing is held of it yet: an empty log, and no word of an error.
    let early = opened(&mut core).await;
    assert_eq!(early.conversation_id, WITH_LENA);
    assert!(early.messages.is_empty());
    assert!(!early.has_older);
    // The stream lists it: its last page is brought and shown.
    let shown = opened(&mut core).await;
    assert_eq!(shown.conversation_id, WITH_LENA);
    assert!(!shown.messages.is_empty());
    core.stop().await;
}

#[tokio::test]
async fn a_message_asked_for_before_its_chat_is_listed_waits_for_it_and_goes() {
    let (server, _app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;
    online(&mut core).await;
    core.ask(Command::SignIn {
        workspace_id: MAIN.into(),
        email: LENA_EMAIL.into(),
        password: Password::new(PASSWORD.into()),
    });
    // All at once, while the cache is new and lists nothing.
    core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    for line in 1..=3 {
        core.ask(Command::Send {
            conversation_id: WITH_LENA.into(),
            thread_root_id: None,
            text: format!("Line {line}"),
        });
    }
    assert!(opened(&mut core).await.messages.is_empty());

    // The stream listed the chat: the lines are in its log, on their way in
    // the order they came.
    assert_eq!(opened(&mut core).await.conversation_id, WITH_LENA);
    let gone = |row: &Message| matches!(row.delivery(LENA), Some(Delivery::Sent | Delivery::Read));
    let mut sent: Vec<Message> = Vec::new();
    while sent.len() < 3 {
        let (upserted, _) = log_where(&mut core, |rows, _| rows.iter().any(gone)).await;
        for row in upserted {
            if gone(&row) && !sent.iter().any(|kept| kept.id == row.id) {
                sent.push(row);
            }
        }
    }
    sent.sort_by_key(|row| row.seq);
    let lines: Vec<&str> = sent.iter().map(|row| row.text.as_str()).collect();
    assert_eq!(lines, ["Line 1", "Line 2", "Line 3"]);
    core.stop().await;
}

#[tokio::test]
async fn a_chat_that_is_not_there_to_open_is_left_for_the_first_channel() {
    let (server, app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;
    online(&mut core).await;
    core.ask(sign_in());
    core.ask(Command::OpenConversation {
        id: "nowhere".into(),
    });
    assert_eq!(opened(&mut core).await.conversation_id, "nowhere");

    // The stream says what there is to open, and that is not one of it: the
    // member is put into the first channel instead.
    let first = signed_chats_of(&app)
        .into_iter()
        .find(|chat| matches!(chat.kind, ChatKind::Channel))
        .expect("a channel");
    let landed = opened(&mut core).await;
    assert_eq!(landed.conversation_id, first.id);
    assert!(!landed.messages.is_empty());
    core.stop().await;
}

// ---- the thread of the core ----

#[tokio::test]
async fn the_core_runs_on_its_own_thread_and_hands_every_change_over_to_the_ui() {
    let (server, _app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let data = tempfile::tempdir().expect("a folder of its own");
    // The UI's end of the channel, as the UI has it.
    let (told, mut changes) = mpsc::unbounded_channel::<Change>();
    let core = spider_core::Core::start(
        Options {
            server: format!("http://{server}"),
            data_dir: data.path().to_path_buf(),
        },
        move |change| {
            let _ = told.send(change);
        },
    )
    .expect("the core starts");

    // The sign-in screen is up once the server answered.
    let change = heed(&mut changes, |change| {
        matches!(change, Change::Connection(Connection::Online))
    })
    .await;
    assert_eq!(change, Change::Connection(Connection::Online));

    core.commands.send(sign_in()).expect("the core listens");

    // Up to the member being in the workspace, in the order of the core.
    let mut let_in = false;
    heed(&mut changes, |change| {
        let_in |= matches!(change, Change::SignedIn { .. });
        let_in && matches!(change, Change::Workspaces(_))
    })
    .await;
    assert!(data.path().join("session.json").is_file());

    // The UI letting go of the core ends it: what was told before is still
    // there to be taken, and then the channel closes, and nothing more comes.
    drop(core);
    let ended = timeout(WHILE, async { while changes.recv().await.is_some() {} }).await;
    assert!(ended.is_ok(), "the core ends and tells nothing more");
}
