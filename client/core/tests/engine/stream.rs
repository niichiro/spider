use super::support::{
    GENERAL, LATE, LENA, ME, RANDOM, Running, chat_where, conversations, fill, ids, members,
    nowhere, offline, online, opened, prepended, said_ids, said_in, signed_in, thread_opened,
};
use spider_core::{
    Change, Command, ConnectivityStatus, PAGE,
    model::{Conversation, Delivery, Member, SignInError},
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
    assert_eq!(first.messages.len(), PAGE);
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
    let chats = conversations(&mut again).await;
    assert_eq!(chat_ids(&chats), chat_ids(&signed.chats));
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
        Change::Connectivity(ConnectivityStatus::Connecting)
    );
    assert_eq!(
        again.next().await,
        Change::Connectivity(ConnectivityStatus::Offline)
    );
    // The server is back: nothing is shown twice.
    signed.door.opens_to(signed.server);
    online(&mut again).await;
    again
        .hears_nothing_of(
            |change| matches!(change, Change::ChatOpened(_) | Change::ChatChanged { .. }),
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
    let root = signed
        .landing
        .messages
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
    // From a snapshot: everybody and every conversation again, and the open
    // chat anew.
    assert_eq!(members(&mut signed.core).await.len(), signed.members.len());
    assert_eq!(
        conversations(&mut signed.core).await.len(),
        signed.chats.len()
    );
    let chat = opened(&mut signed.core).await;
    assert_eq!(chat.conversation_id, GENERAL);
    assert_eq!(
        ids(&chat.messages),
        said_ids(&all[all.len().saturating_sub(PAGE)..])
    );
    let mut once = ids(&chat.messages);
    once.sort();
    once.dedup();
    assert_eq!(once.len(), chat.messages.len(), "and once");
    let told = thread_opened(&mut signed.core).await;
    assert_eq!(told.root.id, root);
    assert_eq!(ids(&told.replies), ids(&thread.replies));
}

#[tokio::test]
async fn a_thread_whose_root_left_the_chat_with_what_came_while_the_stream_was_away_is_closed() {
    let mut signed = signed_in().await;
    let root = signed
        .landing
        .messages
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
    // The chat as it stands came first.
    let told = seen
        .iter()
        .rev()
        .find_map(|change| match change {
            Change::ChatOpened(chat) => Some(&**chat),
            _ => None,
        })
        .expect("the log is asked for anew");
    assert_eq!(told.messages.len(), PAGE);
    assert_eq!(
        told.messages.last().map(|row| row.text.as_str()),
        Some("Later 34")
    );
    // Nothing is said of the thread any more: a reply that comes into it is not shown.
    let of_the_thread = |change: &Change| {
        matches!(
            change,
            Change::ThreadOpened(_) | Change::ThreadChanged { .. } | Change::ThreadPrepended(_)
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
            .any(|row| row.text == text && row.delivery(ME) == Some(Delivery::Read))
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
