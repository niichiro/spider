use super::support::{
    ANSWER_AFTER, EARLY, GENERAL, HEARTBEAT, IDLE, LATE, LENA, LENA_EMAIL, MAIN, ME, PASSWORD,
    RANDOM, READ_AFTER, SignedIn, TYPING_AFTER, WHILE, WITH_LENA, chat_where, got, mine_got,
    nowhere, offline, online, opened, reply_taken, said_in, signed_in, the_one, thread_opened,
    thread_where, typing_where,
};
use jiff::Timestamp;
use spider_core::{
    Api, Change, Command, ConnectivityStatus,
    model::{Delivery, Message},
};
use spider_proto::spider::v1::{EventEnvelope, TypingEvent, event_envelope::Event};
use spider_server::Held;
use std::time::Duration;
use tokio::time::{Instant, timeout, timeout_at};
use tokio_stream::StreamExt;
use tonic::codec::Streaming;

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
    let sending = mine_got(&mut signed.core, Delivery::Sending).await;
    assert_eq!(sending.text, "The receipts are in.");
    assert!(sent_at.elapsed() < TYPING_AFTER - EARLY);
    let key = sending.id;
    let (sent, removed) = chat_where(&mut signed.core, |_, removed| removed.contains(&key)).await;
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
    chat_where(&mut signed.core, |upserted, _| {
        upserted
            .iter()
            .any(|row| row.id == sent[0].id && row.delivery(ME) == Some(Delivery::Read))
    })
    .await;
    assert!(
        sent_at.elapsed() >= READ_AFTER - EARLY,
        "she reads after two and a half"
    );
    let mut answered = false;
    let mut quiet = false;
    signed
        .core
        .until(|change| {
            answered |= matches!(change, Change::ChatChanged { upserted, .. }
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
        for chat in world
            .conversations
            .iter_mut()
            .filter(|chat| chat.id == GENERAL)
        {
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
    signed.core.ask(Command::Retry {
        message_id: key.clone(),
    });
    assert_eq!(mine_got(&mut signed.core, Delivery::Sending).await.id, key);
    assert_eq!(mine_got(&mut signed.core, Delivery::Failed).await.id, key);
    signed.core.ask(Command::Discard {
        message_id: key.clone(),
    });
    let (left, removed) = chat_where(&mut signed.core, |_, removed| !removed.is_empty()).await;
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
                    Change::ChatChanged { .. } | Change::Connectivity(ConnectivityStatus::Online)
                )
            },
            Duration::from_secs(2),
        )
        .await;
    signed.door.opens_to(signed.server);
    online(&mut signed.core).await;
    let (sent, removed) = chat_where(&mut signed.core, |_, removed| removed.contains(&key)).await;
    assert_eq!(removed, [key]);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].text, text);
    assert_eq!(sent[0].delivery(ME), Some(Delivery::Sent));
    let said = said_in(GENERAL, &signed.app);
    assert_eq!(said.iter().filter(|row| row.text == text).count(), 1);
}

#[tokio::test]
async fn a_message_sent_as_the_server_goes_waits_like_any_other_and_goes_once() {
    let mut signed = signed_in().await;
    let text = "Said as the server went";
    // The member sends, and the server goes that very moment.
    signed.door.opens_to(nowhere().await);
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: text.into(),
    });
    // Which of the two the core sees first is not its to choose.
    let mut gone = false;
    let mut mine = false;
    signed
        .core
        .until(|change| {
            match change {
                Change::Connectivity(ConnectivityStatus::Offline) => gone = true,
                Change::ChatChanged { upserted, .. } => {
                    mine |= upserted
                        .iter()
                        .any(|row| row.text == text && row.delivery(ME).is_some());
                }
                _ => {}
            }
            gone && mine
        })
        .await;
    // Nothing says it was not taken: it waits for the server, as a message
    // written while the server is away does.
    signed
        .core
        .hears_nothing_of(
            |change| {
                matches!(
                    change,
                    Change::ChatChanged { upserted, .. }
                        if upserted.iter().any(|row| {
                            row.text == text && row.delivery(ME) == Some(Delivery::Failed)
                        })
                )
            },
            Duration::from_millis(1500),
        )
        .await;
    signed.door.opens_to(signed.server);
    online(&mut signed.core).await;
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
            .filter(|row| row.text == text)
            .count(),
        1
    );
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
        first.until_ms > Timestamp::now().as_millisecond(),
        "said to last into the future"
    );
    assert!(started.elapsed() < HEARTBEAT - EARLY, "said at once");
    let second = typing_of(&mut events).await;
    assert!(second.until_ms > Timestamp::now().as_millisecond());
    let beat = started.elapsed();
    assert!(
        (HEARTBEAT - EARLY..IDLE - EARLY).contains(&beat),
        "said again after {beat:?}"
    );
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

/// The next time Lena's stream says the member is typing, before `until`; `None` when it does not.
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

#[tokio::test]
async fn nothing_is_sent_of_no_text_or_into_a_chat_the_member_is_not_in() {
    let mut signed = signed_in().await;
    let before = said_in(GENERAL, &signed.app).len();
    let of_the_chat = |change: &Change| {
        matches!(
            change,
            Change::ChatChanged { .. } | Change::ChatOpened(_) | Change::CoreFailed(_)
        )
    };
    // No text, or none but space.
    for text in [String::new(), "  \n\t ".to_owned()] {
        signed.core.ask(Command::Send {
            conversation_id: GENERAL.into(),
            thread_root_id: None,
            text,
        });
    }
    // A conversation the member is not in, in the chat or in a thread of it.
    for thread_root_id in [None, Some("m1".to_owned())] {
        signed.core.ask(Command::Send {
            conversation_id: "nowhere".into(),
            thread_root_id,
            text: "Anybody there?".into(),
        });
    }
    signed
        .core
        .hears_nothing_of(of_the_chat, Duration::from_millis(500))
        .await;
    assert_eq!(said_in(GENERAL, &signed.app).len(), before);
}

#[tokio::test]
async fn typing_that_stops_at_once_is_taken_back_at_once_and_moves_with_the_member() {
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
    let chat = opened(&mut signed.core).await;
    let root = chat
        .messages
        .last()
        .expect("a message to hang a thread on")
        .id
        .clone();
    let key = |thread_root_id: Option<&str>, typing| Command::Typing {
        thread_root_id: thread_root_id.map(str::to_owned),
        typing,
    };
    let soon = Instant::now() + Duration::from_secs(3);

    // A key, and the member thinks better of it: said, and taken back, at once.
    signed.core.ask(key(None, true));
    let started = typing_of(&mut events).await;
    assert!(started.until_ms > 0, "{started:?}");
    signed.core.ask(key(None, false));
    let stopped = typing_of(&mut events).await;
    assert_eq!(stopped.until_ms, 0, "taken back at once");
    assert!(typing_till(&mut events, soon).await.is_none());

    // From the chat into the thread beside it: taken back from the chat, and
    // said of in the thread.
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    thread_opened(&mut signed.core).await;
    signed.core.ask(key(None, true));
    let in_the_chat = typing_of(&mut events).await;
    assert!(in_the_chat.until_ms > 0 && in_the_chat.thread_root_id.is_empty());
    signed.core.ask(key(Some(&root), true));
    let taken_back = typing_of(&mut events).await;
    assert!(
        taken_back.until_ms == 0 && taken_back.thread_root_id.is_empty(),
        "from the log: {taken_back:?}"
    );
    let in_the_thread = typing_of(&mut events).await;
    assert!(
        in_the_thread.until_ms > 0 && in_the_thread.thread_root_id == root,
        "{in_the_thread:?}"
    );

    signed
        .core
        .ask(Command::OpenConversation { id: GENERAL.into() });
    opened(&mut signed.core).await;
    let taken_back = typing_of(&mut events).await;
    assert!(
        taken_back.until_ms == 0 && taken_back.thread_root_id == root,
        "from the thread: {taken_back:?}"
    );
    let soon = Instant::now() + Duration::from_secs(3);
    assert!(typing_till(&mut events, soon).await.is_none());
}

#[tokio::test]
async fn typing_the_others_were_not_told_of_is_told_once_the_server_is_back() {
    let mut signed = signed_in().await;
    // Lena, on a client of her own.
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

    // A key while the server is away: the others are not told.
    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    let typed = Instant::now();
    signed.core.ask(Command::Typing {
        thread_root_id: None,
        typing: true,
    });
    assert!(
        typing_till(&mut events, Instant::now() + Duration::from_millis(500))
            .await
            .is_none()
    );

    // Told of as the stream is back — not a beat later.
    signed.door.opens_to(signed.server);
    online(&mut signed.core).await;
    let back = Instant::now();
    let told = typing_of(&mut events).await;
    assert!(
        told.until_ms > Timestamp::now().as_millisecond(),
        "{told:?}"
    );
    assert!(
        back.elapsed() < TYPING_AFTER - EARLY,
        "told at once, after {:?}",
        back.elapsed()
    );
    // No key came since: said of again on the beat, and by itself two
    // heartbeats after the one there was, it ends.
    loop {
        let told = typing_of(&mut events).await;
        if told.until_ms == 0 {
            break;
        }
        assert!(
            typed.elapsed() < IDLE + LATE,
            "still told of after {:?}",
            typed.elapsed()
        );
    }
    assert!(
        (IDLE - EARLY..IDLE + LATE).contains(&typed.elapsed()),
        "ended after {:?}",
        typed.elapsed()
    );
}

#[tokio::test]
async fn a_discarded_message_is_taken_out_of_its_thread_and_what_the_server_took_stays() {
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
    thread_opened(&mut signed.core).await;
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: Some(root.clone()),
        text: "Goes.".into(),
    });
    // A thread nobody else is in: the reply has nobody to wait for, so it is
    // waited for by the key it goes under.
    let sending = thread_where(&mut signed.core, |upserted, _| {
        got(upserted, Delivery::Sending)
    })
    .await
    .0;
    let on_its_way = the_one(sending, Delivery::Sending).id;
    // What the stream says of the reply is waited for, so that nothing of
    // it is taken for what the dropping does.
    let heard = |row: &Message| row.id == root && row.reply_count >= 1;
    let (went, removed) = reply_taken(&mut signed.core, &on_its_way, heard).await;
    assert_eq!(removed, [on_its_way]);
    // What else was told of in the same breath is not the reply's: it is found by what it says.
    let taken = went
        .iter()
        .find(|row| row.text == "Goes.")
        .expect("the reply the server took");
    assert_eq!(taken.delivery(ME), Some(Delivery::Read));
    let taken = taken.id.clone();
    // The member is taken out of the chat behind the client's back: the next
    // reply is refused.
    signed.app.with_world(|world| {
        for chat in world
            .conversations
            .iter_mut()
            .filter(|chat| chat.id == GENERAL)
        {
            chat.member_ids.retain(|member| member != ME);
        }
    });
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: Some(root.clone()),
        text: "Anyone?".into(),
    });
    let refused = thread_where(&mut signed.core, |upserted, _| {
        got(upserted, Delivery::Failed)
    })
    .await
    .0;
    let key = the_one(refused, Delivery::Failed).id;
    let of_the_thread = |change: &Change| {
        matches!(
            change,
            Change::ThreadChanged { .. } | Change::ChatChanged { .. }
        )
    };

    // Dropping what the server took already changes nothing.
    signed.core.ask(Command::Discard {
        message_id: taken.clone(),
    });
    signed
        .core
        .hears_nothing_of(of_the_thread, Duration::from_millis(500))
        .await;
    signed.core.ask(Command::Discard {
        message_id: key.clone(),
    });
    let (left, removed) = thread_where(&mut signed.core, |_, removed| !removed.is_empty()).await;
    assert_eq!(removed, [key]);
    assert!(left.is_empty());
    signed.core.ask(Command::HideThread);
    signed.core.ask(Command::ShowThread {
        root_id: root.clone(),
    });
    let again = thread_opened(&mut signed.core).await;
    let texts: Vec<_> = again.replies.iter().map(|row| row.text.as_str()).collect();
    assert_eq!(texts, ["Goes."]);
}

/// The answer to the member's own message is held by the server meanwhile.
async fn send_held(signed: &mut SignedIn) -> Message {
    signed.app.hold(Held::Message);
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: "On its way".into(),
    });
    let sending = mine_got(&mut signed.core, Delivery::Sending).await;
    assert_eq!(sending.text, "On its way");
    sending
}

#[tokio::test]
async fn a_message_that_comes_while_another_is_on_its_way_is_shown_without_waiting_for_it() {
    let mut signed = signed_in().await;
    let own = send_held(&mut signed).await;
    // Lena writes meanwhile: the member sees it at once, their own message still on its way.
    signed.app.with_world(|world| {
        world
            .answer(LENA, GENERAL, "", "Meanwhile".into())
            .expect("posted");
    });
    let (shown, removed) = timeout(
        LATE,
        chat_where(&mut signed.core, |rows, _| {
            rows.iter().any(|row| row.text == "Meanwhile")
        }),
    )
    .await
    .expect("shown while the answer is held");
    assert!(
        shown
            .iter()
            .any(|row| row.author_id == LENA && row.text == "Meanwhile"),
        "{shown:?}"
    );
    assert!(removed.is_empty(), "{removed:?}");
    // Let go, the answer comes: the server took the member's message.
    signed.app.release(Held::Message);
    let (_, removed) = chat_where(&mut signed.core, |_, removed| removed.contains(&own.id)).await;
    assert_eq!(removed, [own.id]);
    signed.core.stop().await;
}

#[tokio::test]
async fn a_chat_is_opened_while_a_message_is_on_its_way() {
    let mut signed = signed_in().await;
    let own = send_held(&mut signed).await;
    // Opening a chat does not wait behind the message.
    signed
        .core
        .ask(Command::OpenConversation { id: RANDOM.into() });
    let shown = timeout(LATE, opened(&mut signed.core))
        .await
        .expect("opened while the answer is held");
    assert_eq!(shown.conversation_id, RANDOM);
    // Back in the chat, the message is the server's by then or as the answer comes.
    signed.app.release(Held::Message);
    signed
        .core
        .ask(Command::OpenConversation { id: GENERAL.into() });
    signed
        .core
        .until(|change| match change {
            Change::ChatOpened(chat) => chat
                .messages
                .iter()
                .any(|row| row.text == "On its way" && row.id != own.id),
            Change::ChatChanged { upserted, removed } => {
                removed.contains(&own.id) && upserted.iter().any(|row| row.text == "On its way")
            }
            _ => false,
        })
        .await;
    signed.core.stop().await;
}
