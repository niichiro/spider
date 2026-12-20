use std::time::Duration;

use spider_proto::failure::reason_of;
use spider_proto::spider::v1::{
    EventEnvelope, GetUserRequest, LeaveConversationRequest, ListConversationsRequest,
    ListMembersRequest, Presence, PresenceChangedEvent, Reason, SendMessageRequest,
    SetTypingRequest, SignInRequest, conversations_client::ConversationsClient,
    event_envelope::Event, messages_client::MessagesClient, users_client::UsersClient,
};
use spider_server::auth::{AuthContext, RefreshError, Sessions};
use spider_server::error::Error;
use spider_server::mock::world::{Subscription, TYPING_WINDOW};
use spider_server::{App, Config};
use tonic::Code;

const LOUNGE: &str = "artek-lounge";
const ME: &str = "pavel";
const LENA: &str = "lena";

const SECOND: Duration = Duration::from_secs(1);
const HALF_SECOND: Duration = Duration::from_millis(500);

fn app() -> App {
    App::new(&Config::default())
}

fn sign_in(app: &App, workspace: &str, email: &str, password: &str) -> Result<AuthContext, Error> {
    let request = SignInRequest {
        workspace_id: workspace.into(),
        email: email.into(),
        password: password.into(),
    };
    let opened = app.sign_in(&request)?;
    Ok(AuthContext {
        user_id: opened.user.expect("the member").id,
        workspace_id: opened.workspace.expect("the workspace").id,
        access_token: opened.access_token,
    })
}

fn pavel(app: &App) -> AuthContext {
    sign_in(app, MAIN, "pavel@artek.example", PASSWORD).expect("Pavel signs in")
}

#[test]
fn a_member_signs_in_with_the_right_password() {
    let app = app();
    let opened = app
        .sign_in(&SignInRequest {
            workspace_id: MAIN.into(),
            // The case of the address does not matter.
            email: "Pavel@artek.example".into(),
            password: PASSWORD.into(),
        })
        .expect("the password is right");
    assert_eq!(opened.user.expect("the member").id, ME);
    assert_eq!(opened.workspace.expect("the workspace").id, MAIN);
    assert!(opened.access_token.starts_with("sat_"));
    assert!(opened.refresh_token.starts_with("srt_"));
    assert!(opened.access_expires_at_ms > 0);
}

#[test]
fn a_wrong_password_and_an_unknown_address_are_refused_the_same_way() {
    let app = app();
    let wrong = sign_in(&app, MAIN, "pavel@artek.example", "not-the-password");
    let unknown = sign_in(&app, MAIN, "nobody@artek.example", PASSWORD);
    assert_eq!(wrong, Err(Error::InvalidCredentials));
    assert_eq!(unknown, Err(Error::InvalidCredentials));
}

#[test]
fn only_the_right_password_hears_that_it_is_not_a_member() {
    let app = app();
    // Pavel is of the main workspace only.
    let right = sign_in(&app, LOUNGE, "pavel@artek.example", PASSWORD);
    assert_eq!(
        right,
        Err(Error::NotMember {
            email: "pavel@artek.example".into(),
            workspace: LOUNGE.into(),
        })
    );
    // With the wrong password he hears nothing of the sort.
    let wrong = sign_in(&app, LOUNGE, "pavel@artek.example", "not-the-password");
    assert_eq!(wrong, Err(Error::InvalidCredentials));
    // Lena is of both.
    assert!(sign_in(&app, LOUNGE, "lena@artek.example", PASSWORD).is_ok());
}

#[test]
fn unknown_workspaces_and_malformed_addresses_are_rejected() {
    let app = app();
    assert_eq!(
        sign_in(&app, "nowhere", "pavel@artek.example", PASSWORD),
        Err(Error::UnknownWorkspace("nowhere".into()))
    );
    assert_eq!(
        sign_in(&app, MAIN, "pavel.artek.example", PASSWORD),
        Err(Error::InvalidEmail("pavel.artek.example".into()))
    );
    assert_eq!(
        sign_in(&app, MAIN, "@artek.example", PASSWORD),
        Err(Error::InvalidEmail("@artek.example".into()))
    );
}

#[tokio::test(start_paused = true)]
async fn after_five_failures_the_address_waits_a_while() {
    let app = app();
    let refuse = || sign_in(&app, MAIN, "pavel@artek.example", "not-the-password");
    for _ in 0..5 {
        assert_eq!(refuse(), Err(Error::InvalidCredentials));
    }
    // Even the right password waits now.
    assert_eq!(
        sign_in(&app, MAIN, "pavel@artek.example", PASSWORD),
        Err(Error::TooManyAttempts)
    );

    tokio::time::advance(spider_server::auth::ATTEMPT_WINDOW + SECOND).await;
    assert_eq!(refuse(), Err(Error::InvalidCredentials));
    assert!(sign_in(&app, MAIN, "pavel@artek.example", PASSWORD).is_ok());
    // A sign-in that went through forgives the earlier failures.
    assert_eq!(refuse(), Err(Error::InvalidCredentials));
}

#[tokio::test(start_paused = true)]
async fn a_refresh_token_is_traded_in_for_a_new_pair_and_dies() {
    let sessions = Sessions::new(SECOND, 10 * SECOND);
    let first = sessions.start_session(ME, MAIN);
    let who = |token: &str| {
        sessions
            .authenticate(token)
            .map(|who| (who.user_id, who.workspace_id))
    };
    assert_eq!(who(&first.access_token), Some((ME.into(), MAIN.into())));

    let second = sessions
        .refresh(&first.refresh_token)
        .expect("a live token");
    assert_ne!(second.refresh_token, first.refresh_token);
    assert_ne!(second.access_token, first.access_token);
    assert!(who(&second.access_token).is_some());
    assert!(matches!(
        sessions.refresh(&first.refresh_token),
        Err(RefreshError::Reused)
    ));
    assert!(who(&second.access_token).is_none());
    assert!(matches!(
        sessions.refresh(&second.refresh_token),
        Err(RefreshError::Unknown)
    ));
}

#[tokio::test(start_paused = true)]
async fn an_expired_access_token_opens_nothing_but_the_session_lives() {
    let sessions = Sessions::new(SECOND, 10 * SECOND);
    let first = sessions.start_session(ME, MAIN);
    tokio::time::advance(2 * SECOND).await;
    assert!(sessions.authenticate(&first.access_token).is_none());
    let second = sessions
        .refresh(&first.refresh_token)
        .expect("the session lives on");
    assert!(sessions.authenticate(&second.access_token).is_some());

    tokio::time::advance(11 * SECOND).await;
    assert!(sessions.authenticate(&second.access_token).is_none());
    assert!(matches!(
        sessions.refresh(&second.refresh_token),
        Err(RefreshError::Unknown)
    ));
}

#[tokio::test(start_paused = true)]
async fn a_signed_out_session_opens_nothing() {
    let sessions = Sessions::new(SECOND, 10 * SECOND);
    let tokens = sessions.start_session(ME, MAIN);
    sessions.sign_out(&tokens.access_token);
    assert!(sessions.authenticate(&tokens.access_token).is_none());
    assert!(matches!(
        sessions.refresh(&tokens.refresh_token),
        Err(RefreshError::Unknown)
    ));
    assert!(sessions.authenticate("sat_made-up").is_none());
}

/// Opens Pavel's stream from zero; gives the position after the snapshot.
fn started(app: &App, who: &AuthContext) -> u64 {
    let Subscription {
        start: position, ..
    } = app.subscribe(who, 0);
    let replay = app.events_after(&who.user_id, position);
    assert!(!replay.lost);
    let ready = replay.events.last().expect("the snapshot").clone();
    assert!(
        matches!(ready.event, Some(Event::Ready(_))),
        "a stream from zero starts with the snapshot: {ready:?}"
    );
    ready.server_sequence_id
}

/// What Pavel was told since `position`, which moves to the newest.
fn told(app: &App, position: &mut u64) -> Vec<Event> {
    let replay = app.events_after(ME, *position);
    assert!(!replay.lost, "nothing was missed");
    if let Some(newest) = replay.events.last() {
        *position = newest.server_sequence_id;
    }
    replay
        .events
        .iter()
        .filter_map(|event| event.event.clone())
        .collect()
}

/// Lets whoever was set playing start waiting for their moment.
async fn settle() {
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
}

/// Lets the clock run for `duration`, and whoever was waiting for it move.
async fn after(duration: Duration) {
    settle().await;
    tokio::time::advance(duration).await;
    settle().await;
}

#[tokio::test(start_paused = true)]
async fn the_partner_of_a_direct_chat_types_then_reads_then_answers() {
    let app = app();
    let pavel = pavel(&app);
    let mut position = started(&app, &pavel);
    let before = spider_server::mock::world::now();

    let sent = app
        .send_message(
            &pavel,
            "dm-pavel-lena",
            "",
            "k1",
            "Are the receipts in?".into(),
        )
        .expect("Pavel is in the chat");
    assert_eq!(sent.recipient_ids, [LENA]);
    // The author gets the echo at once: what tells the client the server
    // took the message.
    let echo = told(&app, &mut position);
    let [Event::MessageNew(echo)] = echo.as_slice() else {
        panic!("the echo comes first: {echo:?}");
    };
    let echo = echo.message.as_ref().expect("the message");
    assert_eq!(echo.id, sent.id);
    assert_eq!(echo.client_message_id, "k1");

    // A second in: she starts typing.
    after(SECOND).await;
    let events = told(&app, &mut position);
    let [Event::Typing(typing)] = events.as_slice() else {
        panic!("Lena types: {events:?}");
    };
    assert_eq!(typing.member_id, LENA);
    assert!(typing.thread_root_id.is_empty());
    // Until the moment her answer lands.
    assert!(
        typing.until_ms >= before + 3000,
        "{} {}",
        typing.until_ms,
        before
    );

    // Two and a half in: she has read it.
    after(HALF_SECOND + SECOND + SECOND).await;
    let events = told(&app, &mut position);
    let [Event::ReadReceipt(receipt)] = events.as_slice() else {
        panic!("Lena reads: {events:?}");
    };
    assert_eq!(receipt.member_id, LENA);
    assert_eq!(receipt.up_to_server_sequence_id, sent.server_sequence_id);

    // Four in: she answers, where the question was asked.
    after(HALF_SECOND + SECOND).await;
    let events = told(&app, &mut position);
    let [Event::MessageNew(answer), Event::ConversationUpdated(_)] = events.as_slice() else {
        panic!("Lena answers: {events:?}");
    };
    let answer = answer.message.as_ref().expect("the answer");
    assert_eq!(answer.author_id, LENA);
    assert_eq!(answer.conversation_id, "dm-pavel-lena");
    assert!(answer.thread_root_id.is_empty());
    assert!(answer.client_message_id.is_empty());
}

#[tokio::test(start_paused = true)]
async fn in_a_channel_only_who_is_addressed_answers_in_the_thread() {
    let app = app();
    let pavel = pavel(&app);
    let mut position = started(&app, &pavel);

    let sent = app
        .send_message(
            &pavel,
            "general",
            "",
            "k1",
            "<@timur> the build is red again".into(),
        )
        .expect("Pavel is in the channel");
    assert_eq!(told(&app, &mut position).len(), 1, "only the echo");

    // A second in: Timur, and Timur alone, starts typing.
    after(SECOND).await;
    let events = told(&app, &mut position);
    let [Event::Typing(typing)] = events.as_slice() else {
        panic!("Timur types: {events:?}");
    };
    assert_eq!(typing.member_id, "timur");

    // Two and a half in: everybody who is not at the keyboard has read.
    after(HALF_SECOND * 3).await;
    let events = told(&app, &mut position);
    let mut readers: Vec<String> = events
        .iter()
        .filter_map(|event| match event {
            Event::ReadReceipt(receipt) => Some(receipt.member_id.clone()),
            _ => None,
        })
        .collect();
    readers.sort();
    assert_eq!(
        readers,
        [
            "denis", "ilya", "katya", "lena", "marina", "olga", "sasha", "timur"
        ]
    );

    // Four in: Timur answers in the thread of the message.
    after(HALF_SECOND * 3).await;
    let events = told(&app, &mut position);
    let answers: Vec<(&str, &str)> = events
        .iter()
        .filter_map(|event| match event {
            Event::MessageNew(new) => new
                .message
                .as_ref()
                .map(|message| (message.author_id.as_str(), message.thread_root_id.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(answers, [("timur", sent.id.as_str())]);
}

#[tokio::test(start_paused = true)]
async fn nobody_is_played_who_is_at_the_keyboard() {
    let app = app();
    let pavel = pavel(&app);
    // Lena, too, came in from a real client.
    sign_in(&app, MAIN, "lena@artek.example", PASSWORD).expect("Lena signs in");
    let mut position = started(&app, &pavel);

    app.send_message(&pavel, "dm-pavel-lena", "", "k1", "Anyone there?".into())
        .expect("Pavel is in the chat");
    assert_eq!(told(&app, &mut position).len(), 1, "only the echo");
    after(10 * SECOND).await;
    assert!(
        told(&app, &mut position).is_empty(),
        "Lena answers for herself"
    );
}

#[tokio::test(start_paused = true)]
async fn events_come_in_order_without_gaps() {
    let app = app();
    // The history takes the numbers before anything that comes.
    let history = app.with_world(|world| u64::try_from(world.messages.len()).unwrap_or(u64::MAX));
    let pavel = pavel(&app);
    let position = started(&app, &pavel);
    app.send_message(
        &pavel,
        "dm-pavel-lena",
        "",
        "k1",
        "Are the receipts in?".into(),
    )
    .expect("Pavel is in the chat");
    after(5 * SECOND).await;

    let replay = app.events_after(ME, 0);
    assert!(!replay.lost);
    let numbers: Vec<u64> = replay
        .events
        .iter()
        .map(|event| event.server_sequence_id)
        .collect();
    assert_eq!(numbers.first(), Some(&(history + 1)));
    assert!(numbers.last().is_some_and(|last| last > &position));
    // In order; numbers of what others are told lie between his.
    assert!(numbers.windows(2).all(|pair| pair[0] < pair[1]));
}

// Each test binary takes a part of the support; the rest is another's.
#[allow(dead_code)]
mod support;
use support::{MAIN, PASSWORD};
use support::{authorized, next, reason, server, sign_in_on, stream, up_to};

#[tokio::test]
async fn a_call_without_a_token_is_refused_with_a_reason() {
    let server = server().await;
    let mut users = UsersClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");
    let status = users
        .list_members(ListMembersRequest {})
        .await
        .expect_err("nobody is signed in");
    assert_eq!(status.code(), Code::Unauthenticated);
    assert_eq!(reason(&status), Reason::Unauthenticated);

    // A made-up token is nobody, too.
    let nobody = AuthContext {
        user_id: ME.into(),
        workspace_id: MAIN.into(),
        access_token: "sat_made-up".into(),
    };
    let status = users
        .list_members(authorized(ListMembersRequest {}, &nobody))
        .await
        .expect_err("a made-up token");
    assert_eq!(status.code(), Code::Unauthenticated);
}

#[tokio::test]
async fn what_is_not_ones_to_do_is_refused_with_a_reason() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;

    // Pavel is not in #cafe of the lounge.
    let mut messages = MessagesClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");
    let status = messages
        .set_typing(authorized(
            SetTypingRequest {
                conversation_id: "cafe".into(),
                thread_root_id: String::new(),
                typing: true,
            },
            &pavel,
        ))
        .await
        .expect_err("not his chat");
    assert_eq!(status.code(), Code::PermissionDenied);
    assert_eq!(reason(&status), Reason::Forbidden);

    // Nobody who is not of his workspace is found in it.
    let mut users = UsersClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");
    let status = users
        .get_user(authorized(
            GetUserRequest {
                user_id: "nobody".into(),
            },
            &pavel,
        ))
        .await
        .expect_err("no such member");
    assert_eq!(status.code(), Code::NotFound);
    assert_eq!(reason(&status), Reason::NotFound);
}

#[tokio::test]
async fn a_stream_from_zero_starts_with_a_snapshot() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;
    let mut events = stream(&server, &pavel, 0).await;

    let first = next(&mut events).await;
    let Some(Event::Ready(ready)) = first.event else {
        panic!("the snapshot comes first: {first:?}");
    };
    // The history took the numbers before it.
    let history = server
        .app
        .with_world(|world| u64::try_from(world.messages.len()).unwrap_or(u64::MAX));
    assert_eq!(first.server_sequence_id, history + 1);
    assert_eq!(ready.me.expect("me").id, ME);
    assert_eq!(ready.workspaces.len(), 2);
    assert_eq!(ready.members.len(), 9);
    assert_eq!(ready.conversations.len(), 9);
    // How far the others read in his chats: what tells him how far his own
    // messages got.
    assert!(
        ready
            .receipts
            .iter()
            .any(|receipt| receipt.member_id == LENA)
    );

    // Then nothing, until something happens.
    assert!(
        tokio::time::timeout(SECOND, events.message())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_message_sent_over_the_wire_reaches_the_other_end_through_the_stream() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;
    let lena = sign_in_on(&server, "lena@artek.example", MAIN).await;
    let mut events = stream(&server, &pavel, 0).await;
    next(&mut events).await;

    let mut messages = MessagesClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");
    let sent = messages
        .send_message(authorized(
            SendMessageRequest {
                conversation_id: "dm-pavel-lena".into(),
                thread_root_id: String::new(),
                client_message_id: "k1".into(),
                text: "The receipts are in.".into(),
            },
            &lena,
        ))
        .await
        .expect("Lena is in the chat")
        .into_inner();
    assert_eq!(sent.client_message_id, "k1");

    let told = next(&mut events).await;
    let Some(Event::MessageNew(new)) = told.event else {
        panic!("Pavel is told: {told:?}");
    };
    let new = new.message.expect("the message");
    assert_eq!(new.id, sent.id);
    assert_eq!(new.author_id, LENA);
    assert_eq!(new.text, "The receipts are in.");
    // Who a message is for is its author's business.
    assert!(new.recipient_ids.is_empty());
    assert!(new.client_message_id.is_empty());

    // And his counter moved.
    let counter = next(&mut events).await;
    assert!(matches!(counter.event, Some(Event::ConversationUpdated(_))));
}

#[tokio::test]
async fn a_stream_resumes_after_the_last_applied_position() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;
    let mut events = stream(&server, &pavel, 0).await;
    let ready = next(&mut events).await;
    server.app.with_world(|world| {
        world
            .answer(LENA, "dm-pavel-lena", "", "Are you there?".into())
            .expect("Lena is in the chat")
    });
    let missed = next(&mut events).await;
    assert!(missed.server_sequence_id > ready.server_sequence_id);
    let counter = next(&mut events).await;
    assert!(matches!(counter.event, Some(Event::ConversationUpdated(_))));
    assert!(
        tokio::time::timeout(SECOND, events.message())
            .await
            .is_err()
    );
    drop(events);
    gone(&server.app).await;

    let mut again = stream(&server, &pavel, missed.server_sequence_id).await;
    server.app.with_world(|world| {
        world
            .answer(LENA, "dm-pavel-lena", "", "Still there?".into())
            .expect("Lena is in the chat")
    });
    // Nothing twice: what comes picks up where he left off — with what he
    // had not taken yet — up to the mark; then what is new follows.
    let replayed = next(&mut again).await;
    assert!(replayed.server_sequence_id > missed.server_sequence_id);
    assert!(matches!(
        replayed.event,
        Some(Event::ConversationUpdated(_))
    ));
    let away = next(&mut again).await;
    assert!(matches!(away.event, Some(Event::PresenceChanged(_))));
    let back = next(&mut again).await;
    assert!(matches!(
        back.event,
        Some(Event::PresenceChanged(PresenceChangedEvent { presence, .. }))
            if presence == i32::from(Presence::Active)
    ));
    let mark = next(&mut again).await;
    assert!(
        matches!(mark.event, Some(Event::CaughtUp(_))),
        "the end of the replay: {mark:?}"
    );
    let told = next(&mut again).await;
    assert!(matches!(told.event, Some(Event::MessageNew(_))));
}

#[tokio::test]
async fn a_stream_with_nothing_to_replay_still_says_it_is_caught_up() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;
    let mut events = stream(&server, &pavel, 0).await;
    let ready = next(&mut events).await;
    drop(events);
    gone(&server.app).await;

    let mut again = stream(&server, &pavel, ready.server_sequence_id).await;
    // That he went away and came back is all that came before the mark.
    for _ in 0..2 {
        assert!(matches!(
            next(&mut again).await.event,
            Some(Event::PresenceChanged(_))
        ));
    }
    let mark = next(&mut again).await;
    assert!(
        matches!(mark.event, Some(Event::CaughtUp(_))),
        "the mark without a replay: {mark:?}"
    );
    assert!(tokio::time::timeout(SECOND, again.message()).await.is_err());
}

/// Waits until the server noticed that Pavel's stream is gone.
async fn gone(app: &App) {
    for _ in 0..1000 {
        let away = app.with_world(|world| {
            world
                .member(ME)
                .is_some_and(|member| member.presence == i32::from(Presence::Away))
        });
        if away {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("the server did not notice that the stream was gone");
}

#[tokio::test]
async fn a_position_too_far_back_asks_to_start_over() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;
    let left_at = server.app.resync_required(ME);
    for _ in 0..spider_server::mock::world::EVENT_BUFFER + 1 {
        server.app.resync_required(ME);
    }
    let mut events = stream(&server, &pavel, left_at).await;
    let told = next(&mut events).await;
    assert!(
        matches!(told.event, Some(Event::ResyncRequired(_))),
        "told to start over: {told:?}"
    );
}

#[tokio::test]
async fn the_events_of_each_member_come_under_numbers_that_only_grow() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;
    let lena = sign_in_on(&server, "lena@artek.example", MAIN).await;
    let mut mine = stream(&server, &pavel, 0).await;
    let mut hers = stream(&server, &lena, 0).await;
    next(&mut mine).await;
    next(&mut hers).await;
    // What they are both told; what only Lena is told; what they are both told again.
    server.app.with_world(|world| {
        world
            .answer("timur", "general", "", "To everybody.".into())
            .expect("Timur is in #general");
        world
            .answer("timur", "dm-lena-timur", "", "To Lena alone.".into())
            .expect("Timur is in the chat");
        world
            .answer("timur", "general", "", "To everybody again.".into())
            .expect("Timur is in #general");
    });
    let mine = up_to(&mut mine, "general", "To everybody again.").await;
    let hers = up_to(&mut hers, "general", "To everybody again.").await;

    // One event, one number — whoever it is told to.
    let number_of = |told: &[EventEnvelope], text: &str| {
        told.iter().find_map(|envelope| match &envelope.event {
            Some(Event::MessageNew(new))
                if new
                    .message
                    .as_ref()
                    .is_some_and(|message| message.text == text) =>
            {
                Some(envelope.server_sequence_id)
            }
            _ => None,
        })
    };
    for text in ["To everybody.", "To everybody again."] {
        assert_eq!(
            number_of(&mine, text),
            number_of(&hers, text),
            "{text} comes under one number"
        );
    }
    // In a stream a number never comes twice, and never after a greater one.
    for told in [&mine, &hers] {
        let numbers: Vec<u64> = told.iter().map(|told| told.server_sequence_id).collect();
        assert!(
            numbers.windows(2).all(|pair| pair[0] < pair[1]),
            "the numbers go back: {numbers:?}"
        );
    }
    // What he was not told took numbers of its own: his stream skips them.
    let numbers: Vec<u64> = mine.iter().map(|told| told.server_sequence_id).collect();
    assert!(
        numbers.windows(2).any(|pair| pair[0] + 1 < pair[1]),
        "his numbers have no gap: {numbers:?}"
    );
}

#[tokio::test]
async fn a_message_carries_the_number_of_the_event_that_tells_of_it() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;
    let mut events = stream(&server, &pavel, 0).await;
    let snapshot = next(&mut events).await.server_sequence_id;

    let sent = MessagesClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable")
        .send_message(authorized(
            SendMessageRequest {
                conversation_id: "general".into(),
                thread_root_id: String::new(),
                client_message_id: "once".into(),
                text: "Numbered once.".into(),
            },
            &pavel,
        ))
        .await
        .expect("the message is taken")
        .into_inner();
    let told = next(&mut events).await;
    let Some(Event::MessageNew(new)) = told.event else {
        panic!("the message comes first: {told:?}");
    };
    assert_eq!(new.message.expect("the message"), sent);
    assert_eq!(told.server_sequence_id, sent.server_sequence_id);
    // The history took the numbers before it.
    assert!(sent.server_sequence_id > snapshot);
}

#[tokio::test]
async fn every_answer_says_the_number_the_server_got_to() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;
    let lena = sign_in_on(&server, "lena@artek.example", MAIN).await;
    let mut events = stream(&server, &pavel, 0).await;
    let mut hers = stream(&server, &lena, 0).await;
    next(&mut events).await;
    next(&mut hers).await;
    let mut messages = MessagesClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");

    let answered = messages
        .send_message(authorized(
            SendMessageRequest {
                conversation_id: "general".into(),
                thread_root_id: String::new(),
                client_message_id: "once".into(),
                text: "Numbered once.".into(),
            },
            &pavel,
        ))
        .await
        .expect("the message is taken");
    let got_to: u64 = answered
        .metadata()
        .get("server-sequence-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
        .expect("the answer says how far the server got");
    let sent = answered.into_inner();
    assert!(got_to >= sent.server_sequence_id);

    // The event of the call is numbered within what the answer says, and so
    // is what the call brought the others to.
    let told = next(&mut events).await;
    assert_eq!(told.server_sequence_id, sent.server_sequence_id);
    up_to(&mut hers, "general", "Numbered once.").await;
    let counter = next(&mut hers).await;
    assert!(
        matches!(counter.event, Some(Event::ConversationUpdated(_)))
            && counter.server_sequence_id <= got_to,
        "what the call brought Lena to is numbered past the answer: {counter:?}"
    );
}

#[tokio::test]
async fn typing_lives_as_long_as_the_server_says() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;
    let before = spider_server::mock::world::now();
    let mut messages = MessagesClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");
    messages
        .set_typing(authorized(
            SetTypingRequest {
                conversation_id: "dm-pavel-lena".into(),
                thread_root_id: String::new(),
                typing: true,
            },
            &pavel,
        ))
        .await
        .expect("Pavel is in the chat");

    let events = server.app.events_after(LENA, 0).events;
    let typing = events
        .iter()
        .filter_map(|envelope| match &envelope.event {
            Some(Event::Typing(typing)) => Some(typing),
            _ => None,
        })
        .next_back()
        .expect("Lena is told");
    assert!(typing.until_ms >= before + TYPING_WINDOW);
}

#[tokio::test]
async fn a_member_who_leaves_a_chat_is_told_it_is_gone_on_their_stream() {
    let server = server().await;
    let pavel = sign_in_on(&server, "pavel@artek.example", MAIN).await;
    let mut events = stream(&server, &pavel, 0).await;
    assert!(matches!(
        next(&mut events).await.event,
        Some(Event::Ready(_))
    ));
    let mut conversations = ConversationsClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");

    conversations
        .leave_conversation(authorized(
            LeaveConversationRequest {
                conversation_id: "random".into(),
            },
            &pavel,
        ))
        .await
        .expect("Pavel leaves #random");

    // His stream says so, and his list no longer has it.
    let told = next(&mut events).await;
    assert!(
        matches!(&told.event, Some(Event::ConversationRemoved(gone)) if gone.conversation_id == "random"),
        "{told:?}"
    );
    let listed = conversations
        .list_conversations(authorized(ListConversationsRequest {}, &pavel))
        .await
        .expect("the chats are listed")
        .into_inner()
        .conversations;
    assert!(!listed.iter().any(|chat| chat.id == "random"));
    assert!(listed.iter().any(|chat| chat.id == "general"));

    // A chat of two is not left.
    let status = conversations
        .leave_conversation(authorized(
            LeaveConversationRequest {
                conversation_id: "dm-pavel-lena".into(),
            },
            &pavel,
        ))
        .await
        .expect_err("a direct chat is not left");
    assert_eq!(status.code(), Code::InvalidArgument);
    assert_eq!(reason_of(&status), Some(Reason::InvalidArgument));
}
