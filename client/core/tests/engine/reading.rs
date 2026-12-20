use super::support::{
    GENERAL, LATE, LENA, ME, PAGE, RANDOM, WITH_LENA, chat_where, conversation_of, fill, got, ids,
    is_a_list, nowhere, offline, online, opened, prepended, reply_taken, said_ids, said_in,
    sign_in, signed_in, tells_of, the_one, thread_opened, thread_prepended, thread_where, told,
    typing_where, until_chat,
};
use spider_core::{Change, Command, MessageRow, model::Delivery};
use spider_server::App;
use spider_server::mock::world::now as server_now;
use std::time::Duration;

#[tokio::test]
async fn an_answer_that_comes_into_a_chat_opened_as_the_member_got_back_in_is_read() {
    let mut signed = signed_in().await;
    signed.core.ask(Command::SignOut);
    signed
        .core
        .until(|change| *change == Change::SignedOut)
        .await;
    online(&mut signed.core).await;
    // In again, and into another chat at once, as the UI asks for it.
    signed.core.ask(sign_in());
    signed.core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    signed
        .core
        .until(|change| {
            matches!(change, Change::ChatOpened { conversation_id, ops, .. }
                if conversation_id == WITH_LENA && !told(ops).is_empty())
        })
        .await;
    signed.core.ask(Command::Reading {
        thread_root_id: None,
        reading: true,
    });
    signed.app.with_world(|world| {
        world
            .answer(LENA, WITH_LENA, "", "On it.".into())
            .expect("answered")
    });
    // The chat is open: the answer is shown as it comes, and read at once — the sidebar
    // never comes to say there is something to read in the chat, and the server is told it is read.
    until_chat(&mut signed.core, |came, _| {
        came.iter()
            .any(|row| row.author_id == LENA && row.text == "On it.")
    })
    .await;
    signed
        .core
        .hears_nothing_of(
            |change| {
                tells_of(change, |chat| {
                    chat.id == WITH_LENA && (chat.unread || !chat.badge.is_empty())
                })
            },
            Duration::from_secs(1),
        )
        .await;
    let unread = signed.app.with_world(|world| {
        world
            .conversation_view(world.conversation(WITH_LENA).expect("the chat"), ME)
            .state
            .expect("the state as the member sees it")
            .unread_count
    });
    assert_eq!(unread, 0, "the answer was read");
}

#[tokio::test]
async fn the_open_chat_shows_its_last_page_and_earlier_pages_on_demand() {
    let mut signed = signed_in().await;
    fill(RANDOM, &signed.app);
    let all = said_in(RANDOM, &signed.app);
    assert!(all.len() >= PAGE * 2);
    signed
        .core
        .ask(Command::OpenConversation { id: RANDOM.into() });
    let chat = opened(&mut signed.core).await;
    assert_eq!(chat.conversation_id, RANDOM);
    assert_eq!(chat.rows.len(), PAGE, "{:#?}", chat);
    assert_eq!(
        ids(&chat.rows),
        said_ids(&all[all.len() - PAGE..]),
        "the newest page, oldest first"
    );
    assert!(chat.has_older);
    signed.core.ask(Command::LoadOlder);
    let page = prepended(&mut signed.core).await;
    assert_eq!(page.rows.len(), PAGE);
    assert_eq!(
        ids(&page.rows),
        said_ids(&all[all.len() - PAGE * 2..all.len() - PAGE]),
        "the page before it"
    );
    assert!(page.has_older);
}

#[tokio::test]
async fn a_reply_in_a_thread_of_a_chat_that_is_not_open_does_not_stop_the_core() {
    let mut signed = signed_in().await;
    signed
        .app
        .with_world(|world| world.answer(ME, RANDOM, "", "A note of mine".into()))
        .expect("posted");
    let root = said_in(RANDOM, &signed.app).pop().expect("the note").id;
    signed
        .core
        .hears_nothing_of(|_| true, Duration::from_millis(300))
        .await;
    signed
        .app
        .with_world(|world| world.answer(LENA, RANDOM, &root, "On it.".into()))
        .expect("answered");

    // The reply is of a thread the cache holds nothing of, there being no chat
    // loaded: it is kept all the same, and the core goes on — the chat is opened,
    // and the thread with the reply in it.
    signed
        .core
        .hears_nothing_of(
            |change| matches!(change, Change::CoreFailed(_)),
            Duration::from_millis(300),
        )
        .await;
    signed
        .core
        .ask(Command::OpenConversation { id: RANDOM.into() });
    let seen = signed
        .core
        .until(|change| matches!(change, Change::ChatOpened { .. }))
        .await;
    assert!(
        !seen
            .iter()
            .any(|change| matches!(change, Change::CoreFailed(_))),
        "{seen:?}"
    );
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    let thread = thread_opened(&mut signed.core).await;
    let texts: Vec<_> = thread.rows.iter().map(|row| row.text.as_str()).collect();
    assert_eq!(texts, ["On it."], "the reply was kept");
}

#[tokio::test]
async fn what_the_member_sees_of_a_chat_is_marked_read_a_moment_later() {
    let mut signed = signed_in().await;
    let chat = signed
        .chats
        .iter()
        .find(|chat| chat.id == WITH_LENA)
        .expect("the chat with Lena");
    assert!(chat.unread, "the seed leaves something to read");
    assert!(!chat.badge.is_empty(), "and says how much");
    signed.core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    opened(&mut signed.core).await;
    // That the chat is open does not read it.
    signed
        .core
        .hears_nothing_of(
            |change| tells_of(change, |chat| chat.id == WITH_LENA),
            Duration::from_secs(1),
        )
        .await;
    signed.core.ask(Command::Reading {
        thread_root_id: None,
        reading: true,
    });
    let read = conversation_of(&mut signed.core, WITH_LENA).await;
    assert!(!read.unread && read.badge.is_empty(), "{read:?}");
    let unread = signed.app.with_world(|world| {
        world
            .conversation_view(world.conversation(WITH_LENA).expect("the chat"), ME)
            .state
            .expect("the state as the member sees it")
            .unread_count
    });
    assert_eq!(unread, 0);
}

#[tokio::test]
async fn a_thread_is_brought_as_it_is_opened_and_a_reply_in_it_goes_the_way_of_a_message() {
    let mut signed = signed_in().await;
    let chat = signed.landing.clone();
    let root = chat
        .rows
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
    let theirs = signed.app.with_world(|world| {
        world
            .list_replies(ME, &root, 0, 100)
            .expect("a member of the chat")
            .replies
    });
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    let thread = thread_opened(&mut signed.core).await;
    assert_eq!(thread.root.id, root);
    assert_eq!(thread.rows.len(), PAGE);
    assert_eq!(
        ids(&thread.rows),
        said_ids(&theirs[theirs.len() - PAGE..]),
        "the newest page, oldest first"
    );
    assert!(thread.has_older);
    signed.core.ask(Command::LoadOlderReplies);
    let page = thread_prepended(&mut signed.core).await;
    assert_eq!(page.rows.len(), 5, "what was before the page");
    assert!(!page.has_older);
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
    // The root hears of the reply: one more than the server listed before it.
    let replies = theirs.len() as u32 + 1;
    let heard = |row: &MessageRow| row.id == root && row.reply_count >= replies;
    let (sent, removed) = reply_taken(&mut signed.core, &key, heard).await;
    assert_eq!(removed, [key]);
    // What else was told of in the same breath is not the reply's: it is found by what it says.
    let sent_as = sent
        .iter()
        .find(|row| row.text == "On it.")
        .expect("the reply the server took");
    assert_eq!(sent_as.delivery, Some(Delivery::Sent));
    signed.app.with_world(|world| {
        world
            .set_typing(LENA, GENERAL, &root, server_now() + 6000)
            .expect("Lena types")
    });
    assert_eq!(
        typing_where(&mut signed.core, Some(&root), |line| !line.is_empty()).await,
        (Some(root.clone()), "Lena is replying…".to_owned())
    );
    signed.app.with_world(|world| {
        world
            .set_typing(LENA, GENERAL, &root, 0)
            .expect("she stopped")
    });
    assert_eq!(
        typing_where(&mut signed.core, Some(&root), |line| line.is_empty()).await,
        (Some(root), String::new())
    );
}

#[tokio::test]
async fn a_reply_that_waited_in_a_thread_is_read_as_the_thread_is_opened() {
    let mut signed = signed_in().await;
    let root = signed
        .landing
        .rows
        .last()
        .expect("a message to hang a thread on")
        .id
        .clone();
    // A reply by Lena while the thread is not open: the root says so.
    signed
        .app
        .with_world(|world| world.answer(LENA, GENERAL, &root, "On my way.".into()))
        .expect("posted");
    chat_where(&mut signed.core, |upserted, _| {
        upserted
            .iter()
            .any(|row| row.id == root && row.unread_replies == 1)
    })
    .await;
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    assert_eq!(thread_opened(&mut signed.core).await.root.id, root);
    signed.core.ask(Command::Reading {
        thread_root_id: Some(root.clone()),
        reading: true,
    });
    // A moment later the reply is read, and the root in the chat says so.
    let (cleared, _) = chat_where(&mut signed.core, |upserted, _| {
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

#[tokio::test]
async fn what_is_open_is_not_opened_again_and_a_thread_is_shown_only_from_a_root_of_the_open_chat()
{
    let mut signed = signed_in().await;
    let root = signed
        .landing
        .rows
        .last()
        .expect("a message to hang a thread on")
        .id
        .clone();
    let shown = |change: &Change| {
        matches!(
            change,
            Change::ChatOpened { .. } | Change::ThreadOpened { .. } | Change::Typing { .. }
        )
    };

    // The chat that is open is not opened again.
    signed
        .core
        .ask(Command::OpenConversation { id: GENERAL.into() });
    // A thread is shown from a root of the open chat: not from a message
    // that is not there, nor one of another chat, nor a reply.
    let elsewhere = said_in(RANDOM, &signed.app)[0].id.clone();
    signed.app.with_world(|world| {
        world
            .answer(LENA, GENERAL, &root, "A reply".into())
            .expect("posted")
    });
    let replies = signed.app.with_world(|world| {
        world
            .list_replies(ME, &root, 0, 100)
            .expect("a member of the chat")
            .replies
    });
    for not_a_root in ["nowhere".to_owned(), elsewhere, replies[0].id.clone()] {
        signed.core.ask(Command::ShowThread {
            root_id: not_a_root,
        });
    }
    signed
        .core
        .hears_nothing_of(shown, Duration::from_millis(500))
        .await;

    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    assert_eq!(thread_opened(&mut signed.core).await.root.id, root);
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    signed
        .core
        .hears_nothing_of(
            |change| matches!(change, Change::ThreadOpened { .. }),
            Duration::from_millis(500),
        )
        .await;
}

#[tokio::test]
async fn a_hidden_thread_is_shown_no_longer_though_its_replies_keep_coming() {
    let mut signed = signed_in().await;
    let root = signed
        .landing
        .rows
        .last()
        .expect("a message to hang a thread on")
        .id
        .clone();
    let before = signed
        .landing
        .rows
        .last()
        .map(|row| row.reply_count)
        .unwrap_or_default();
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    assert_eq!(thread_opened(&mut signed.core).await.root.id, root);
    // Up to what was said of the thread as it was shown; from here on, the
    // queue is the UI closing it.
    typing_where(&mut signed.core, Some(&root), |_| true).await;
    signed.core.ask(Command::HideThread);
    // What was shown of the thread goes, and who types in the chat is said of anew: nobody.
    assert_eq!(signed.core.next().await, Change::ThreadClosed);
    assert_eq!(
        signed.core.next().await,
        Change::Typing {
            thread_root_id: None,
            line: String::new()
        }
    );
    assert!(
        signed.core.on_screen.thread.is_empty(),
        "and the UI shows none of it"
    );
    signed
        .core
        .hears_nothing_of(
            |change| {
                !matches!(
                    change,
                    Change::Typing {
                        thread_root_id: None,
                        ..
                    }
                )
            },
            LATE,
        )
        .await;
    // A reply comes meanwhile: kept, and shown nowhere — the root in the chat
    // hears of it all the same.
    signed.app.with_world(|world| {
        world
            .answer(LENA, GENERAL, &root, "While it was closed".into())
            .expect("posted")
    });
    chat_where(&mut signed.core, |upserted, _| {
        upserted
            .iter()
            .any(|row| row.id == root && row.reply_count == before + 1)
    })
    .await;
    signed
        .core
        .hears_nothing_of(
            |change| {
                matches!(
                    change,
                    Change::ThreadChanged { .. } | Change::ThreadOpened { .. }
                )
            },
            LATE,
        )
        .await;

    // Shown again: from what was kept, the reply that came while it was
    // closed is in it.
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    let again = thread_opened(&mut signed.core).await;
    let texts: Vec<_> = again.rows.iter().map(|row| row.text.as_str()).collect();
    assert_eq!(texts[texts.len() - 1..], ["While it was closed"]);
}

#[tokio::test]
async fn an_older_page_is_not_asked_for_where_nothing_is_cached_or_while_the_server_is_away() {
    let mut signed = signed_in().await;
    let older = |change: &Change| {
        matches!(
            change,
            Change::ChatPrepended { .. } | Change::ThreadPrepended { .. }
        )
    };

    // No thread is shown: no page of replies is asked for.
    signed.core.ask(Command::LoadOlderReplies);
    // A thread nothing hangs on: there is nothing before the page it shows.
    signed
        .core
        .ask(Command::OpenConversation { id: RANDOM.into() });
    opened(&mut signed.core).await;
    signed.app.with_world(|world| {
        world
            .answer(ME, RANDOM, "", "A note of mine".into())
            .expect("posted")
    });
    let note = said_in(RANDOM, &signed.app)
        .last()
        .expect("the note")
        .id
        .clone();
    chat_where(&mut signed.core, |upserted, _| {
        upserted.iter().any(|row| row.id == note)
    })
    .await;
    signed.core.ask(Command::ShowThread {
        root_id: note.clone(),
    });
    assert!(thread_opened(&mut signed.core).await.rows.is_empty());
    signed.core.ask(Command::LoadOlderReplies);
    // A conversation with nothing in it: there is nothing before its chat.
    signed.core.ask(Command::OpenDirect {
        partner_id: "olga".into(),
    });
    assert!(opened(&mut signed.core).await.rows.is_empty());
    signed.core.ask(Command::LoadOlder);
    signed
        .core
        .hears_nothing_of(older, Duration::from_millis(500))
        .await;

    // With something to ask for, and the server away: nothing is brought,
    // and nothing is said of it.
    let root = signed
        .landing
        .rows
        .last()
        .expect("a message to hang a thread on")
        .id
        .clone();
    signed.app.with_world(|world| {
        world
            .answer(LENA, GENERAL, &root, "On it.".into())
            .expect("posted")
    });
    signed
        .core
        .ask(Command::OpenConversation { id: GENERAL.into() });
    opened(&mut signed.core).await;
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    assert_eq!(thread_opened(&mut signed.core).await.rows.len(), 1);
    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    signed.core.ask(Command::LoadOlder);
    signed.core.ask(Command::LoadOlderReplies);
    signed
        .core
        .hears_nothing_of(older, Duration::from_secs(1))
        .await;
    signed.door.opens_to(signed.server);
    online(&mut signed.core).await;
    signed.core.ask(Command::LoadOlder);
    prepended(&mut signed.core).await;
}

#[tokio::test]
async fn what_was_read_while_the_server_was_away_is_told_of_once_it_is_back() {
    let mut signed = signed_in().await;
    let unread = |app: &App| {
        app.with_world(|world| {
            world
                .conversation_view(world.conversation(WITH_LENA).expect("the chat"), ME)
                .state
                .expect("the state as the member sees it")
                .unread_count
        })
    };
    assert!(unread(&signed.app) > 0, "the seed leaves something to read");
    signed.core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    opened(&mut signed.core).await;
    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    // Seen to the end while the server is away: it is not told yet.
    signed.core.ask(Command::Reading {
        thread_root_id: None,
        reading: true,
    });
    signed.core.hears_nothing_of(is_a_list, LATE).await;
    assert!(unread(&signed.app) > 0, "the server was not told");
    signed.door.opens_to(signed.server);
    online(&mut signed.core).await;
    let read = conversation_of(&mut signed.core, WITH_LENA).await;
    assert!(!read.unread && read.badge.is_empty(), "{read:?}");
    assert_eq!(unread(&signed.app), 0);
}

#[tokio::test]
async fn a_thread_opened_while_the_server_was_away_is_brought_once_it_is_back() {
    let mut signed = signed_in().await;
    let root = signed
        .landing
        .rows
        .last()
        .expect("a message to hang a thread on")
        .id
        .clone();
    for text in ["First", "Second"] {
        signed.app.with_world(|world| {
            world
                .answer(LENA, GENERAL, &root, text.into())
                .expect("posted")
        });
    }
    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    // Shown as the cache has it: the root, and none of what hangs on it.
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    assert!(thread_opened(&mut signed.core).await.rows.is_empty());
    signed.door.opens_to(signed.server);
    online(&mut signed.core).await;
    let brought = thread_opened(&mut signed.core).await;
    let texts: Vec<_> = brought.rows.iter().map(|row| row.text.clone()).collect();
    assert_eq!(texts, ["First", "Second"]);
}

#[tokio::test]
async fn a_chat_opened_while_the_server_was_away_shows_what_is_kept_and_the_rest_once_it_is_back() {
    let mut signed = signed_in().await;
    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    // A chat nothing of which is kept: shown empty, and no word of an error.
    signed.core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    let kept = opened(&mut signed.core).await;
    assert_eq!(kept.conversation_id, WITH_LENA);
    assert!(kept.rows.is_empty());
    signed.door.opens_to(signed.server);
    online(&mut signed.core).await;
    let brought = opened(&mut signed.core).await;
    assert_eq!(brought.conversation_id, WITH_LENA);
    assert!(!brought.rows.is_empty());
}
