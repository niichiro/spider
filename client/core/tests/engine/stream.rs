use super::support::{
    GENERAL, LATE, LENA, ME, PAGE, RANDOM, Running, TIMUR, WITH_LENA, chat_where, chats_listed,
    fill, ids, members, nowhere, offline, online, opened, prepended, refused_with, said_ids,
    said_in, signed_in, thread_opened, told,
};
use spider_core::{
    Change, Command, ConnectivityStatus, ConversationRow, MemberRow, MessageRow,
    model::{Delivery, SignInError},
};
use spider_server::Config;
use std::time::Duration;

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
    assert_eq!(first.rows.len(), PAGE);
    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    signed.core.stop().await;
    let mut again = Running::at(signed.door.at, signed.data.path()).await;
    let (me, workspace) = match again.next().await {
        Change::SignedIn { me, workspace } => (me, workspace),
        other => panic!("the start begins with the member the session is of: {other:?}"),
    };
    assert_eq!(me.id, ME);
    assert_eq!(workspace, signed.workspace);
    let members = members(&mut again).await;
    assert_eq!(ids_of(&members), ids_of(&signed.members));
    let chats = chats_listed(&mut again).await;
    assert_eq!(chat_ids(&chats), chat_ids(&signed.chats));
    let kept = opened(&mut again).await;
    assert_eq!(kept.conversation_id, RANDOM);
    assert_eq!(kept.rows.len(), PAGE, "a page is kept of a log, not more");
    assert_eq!(ids(&kept.rows), ids(&first.rows));
    assert!(kept.has_older);
    again
        .until(|change| *change == Change::Connectivity(ConnectivityStatus::Connecting))
        .await;
    assert_eq!(
        again.next().await,
        Change::Connectivity(ConnectivityStatus::Offline)
    );
    // The server is back: nothing is shown twice.
    signed.door.opens_to(signed.server);
    online(&mut again).await;
    again
        .hears_nothing_of(
            |change| matches!(change, Change::ChatOpened { .. } | Change::ChatChanged(_)),
            Duration::from_secs(2),
        )
        .await;
}

fn ids_of(members: &[MemberRow]) -> Vec<&str> {
    members.iter().map(|member| member.id.as_str()).collect()
}

fn chat_ids(chats: &[ConversationRow]) -> Vec<&str> {
    chats.iter().map(|chat| chat.id.as_str()).collect()
}

#[tokio::test]
async fn what_comes_under_a_number_past_what_others_were_told_is_applied() {
    let mut signed = signed_in().await;
    signed.core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    opened(&mut signed.core).await;
    // Numbers of their own go to what he is not told: a chat of the others.
    signed.app.with_world(|world| {
        world
            .answer(TIMUR, "dm-lena-timur", "", "To Lena alone.".to_owned())
            .expect("posted");
        world
            .answer(LENA, WITH_LENA, "", "Skipped any numbers?".to_owned())
            .expect("posted");
    });

    // His stream goes on past them: the message is a change of the open chat,
    // not the start of a snapshot.
    let came = |row: &MessageRow| row.text == "Skipped any numbers?";
    let first = signed
        .core
        .next_that(|change| {
            matches!(change, Change::Workspaces(_))
                || matches!(change, Change::ChatChanged(ops) if told(ops).iter().any(came))
        })
        .await;
    assert!(
        matches!(first, Change::ChatChanged(_)),
        "a snapshot came instead: {first:?}"
    );
}

#[tokio::test]
async fn what_the_server_says_was_missed_is_asked_for_anew() {
    let mut signed = signed_in().await;
    let all = said_in(GENERAL, &signed.app);
    let root = signed
        .landing
        .rows
        .last()
        .expect("a message to hang a thread on")
        .id
        .clone();
    signed.app.with_world(|world| {
        world
            .answer(
                LENA,
                GENERAL,
                &root,
                "A reply to be asked for anew".to_owned(),
            )
            .expect("posted");
    });
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    let thread = thread_opened(&mut signed.core).await;
    signed.app.resync_required(ME);
    // From a snapshot everything comes anew, and what is shown is told of only where it stands
    // differently: everybody and every chat are as they were, and the open chat is told of anew.
    let chat = opened(&mut signed.core).await;
    assert_eq!(chat.conversation_id, GENERAL);
    assert_eq!(signed.core.on_screen.members.len(), signed.members.len());
    assert_eq!(signed.core.on_screen.chats().len(), signed.chats.len());
    let shown = ids(&chat.rows);
    assert_eq!(shown, said_ids(&all[all.len().saturating_sub(PAGE)..]));
    let mut once = shown.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), shown.len(), "and once");
    let told = thread_opened(&mut signed.core).await;
    assert_eq!(told.root.id, root);
    assert_eq!(ids(&told.rows), ids(&thread.rows));
}

#[tokio::test]
async fn a_thread_whose_root_left_the_chat_with_what_came_while_the_stream_was_away_is_closed() {
    let mut signed = signed_in().await;
    let root = signed
        .landing
        .rows
        .last()
        .expect("a message to hang a thread on")
        .id
        .clone();
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    assert_eq!(thread_opened(&mut signed.core).await.root.id, root);
    // More than a page comes in the chat.
    signed.app.with_world(|world| {
        for number in 0..(PAGE + 5) {
            world
                .answer(LENA, GENERAL, "", format!("Later {number}"))
                .expect("posted");
        }
    });
    // The server says too much came without being seen: the chat is asked for
    // anew, and the root is not in its page.
    signed.app.resync_required(ME);
    let seen = signed
        .core
        .until(|change| matches!(change, Change::ThreadClosed))
        .await;
    // The chat as it stands came first: the page has moved past the root.
    let shown = &signed.core.on_screen.chat;
    assert_eq!(shown.len(), PAGE);
    assert_eq!(shown.last().map(|row| row.text.as_str()), Some("Later 34"));
    // Nothing is said of the thread any more: a reply that comes into it is not shown.
    let of_the_thread = |change: &Change| {
        matches!(
            change,
            Change::ThreadOpened { .. }
                | Change::ThreadChanged { .. }
                | Change::ThreadPrepended { .. }
        )
    };
    assert!(!seen.iter().any(&of_the_thread), "{seen:?}");
    signed.app.with_world(|world| {
        world
            .answer(
                LENA,
                GENERAL,
                &root,
                "Into the thread that was closed".to_owned(),
            )
            .expect("posted");
    });
    signed.core.hears_nothing_of(of_the_thread, LATE).await;
}

#[tokio::test]
async fn a_session_the_server_no_longer_knows_ends_in_the_sign_in_screen() {
    let mut signed = signed_in().await;
    // A server that never heard of the session takes the place of the old one.
    let (other, _other, _holds) = spider_harness::start_in_background(Config::default())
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
    assert!(refused_with(
        &signed.core.next().await,
        SignInError::SessionExpired
    ));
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
async fn the_stream_stays_open_while_nothing_comes_for_longer_than_a_call_may_take() {
    let mut signed = signed_in().await;
    // A call gives up after ten seconds. The stream is no call: it waits for
    // as long as it lives, and the connection stands as it was.
    signed
        .core
        .hears_nothing_of(
            |change| matches!(change, Change::Connectivity(_)),
            Duration::from_secs(12),
        )
        .await;
    // What comes after the silence comes all the same.
    let text = "Said after a long silence";
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: text.into(),
    });
    let (read, _) = chat_where(&mut signed.core, |upserted, _| {
        upserted
            .iter()
            .any(|row| row.text == text && row.delivery == Some(Delivery::Read))
    })
    .await;
    assert_eq!(read.iter().filter(|row| row.text == text).count(), 1);
    assert_eq!(
        said_in(GENERAL, &signed.app)
            .iter()
            .filter(|said| said.text == text)
            .count(),
        1
    );
}
