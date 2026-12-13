//! Signing in, sessions, the members who are not at the keyboard, and the
//! stream: what a client gets from the server.

use std::time::Duration;

use spider_proto::spider::v1::{
    EventEnvelope, GetUserRequest, ListMembersRequest, Presence, PresenceChangedEvent,
    SendMessageRequest, SetTypingRequest, SignInRequest, StreamEventsRequest,
    auth_client::AuthClient, event_envelope::Event, events_client::EventsClient,
    messages_client::MessagesClient, users_client::UsersClient,
};
use spider_server::auth::{AuthContext, Sessions, sessions::RefreshError};
use spider_server::error::Error;
use spider_server::mock::world::{Subscription, TYPING_WINDOW};
use spider_server::{App, Config};
use tonic::codec::Streaming;
use tonic::metadata::MetadataValue;
use tonic::{Code, Request, Status};
use tonic_types::StatusExt;

const MAIN: &str = "artek-2026";
const LOUNGE: &str = "artek-lounge";
const ME: &str = "pavel";
const LENA: &str = "lena";
const PASSWORD: &str = "spider-demo";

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

// ---- signing in ----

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

    tokio::time::advance(spider_server::auth::attempts::ATTEMPT_WINDOW + SECOND).await;
    assert_eq!(refuse(), Err(Error::InvalidCredentials));
    assert!(sign_in(&app, MAIN, "pavel@artek.example", PASSWORD).is_ok());
    // A sign-in that went through forgives the earlier failures.
    assert_eq!(refuse(), Err(Error::InvalidCredentials));
}

// ---- sessions ----

#[tokio::test(start_paused = true)]
async fn a_refresh_token_is_traded_in_for_a_new_pair_and_dies() {
    let sessions = Sessions::new(SECOND, 10 * SECOND);
    let first = sessions.open(ME, MAIN);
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
    // A replayed token takes its whole session with it.
    assert!(who(&second.access_token).is_none());
    assert!(matches!(
        sessions.refresh(&second.refresh_token),
        Err(RefreshError::Unknown)
    ));
}

#[tokio::test(start_paused = true)]
async fn an_expired_access_token_opens_nothing_but_the_session_lives() {
    let sessions = Sessions::new(SECOND, 10 * SECOND);
    let first = sessions.open(ME, MAIN);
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
    let tokens = sessions.open(ME, MAIN);
    sessions.sign_out(&tokens.access_token);
    assert!(sessions.authenticate(&tokens.access_token).is_none());
    assert!(matches!(
        sessions.refresh(&tokens.refresh_token),
        Err(RefreshError::Unknown)
    ));
    assert!(sessions.authenticate("sat_made-up").is_none());
}

// ---- the members who are not at the keyboard ----

/// Opens Pavel's stream from zero; gives the position after the snapshot.
fn started(app: &App, who: &AuthContext) -> u64 {
    let Subscription {
        start: position, ..
    } = app.subscribe(who, 0);
    let (events, lost) = app.events_after(&who.user_id, position);
    assert!(!lost);
    let ready = events.last().expect("the snapshot").clone();
    assert!(
        matches!(ready.event, Some(Event::Ready(_))),
        "a stream from zero starts with the snapshot: {ready:?}"
    );
    ready.seq
}

/// What Pavel was told since `position`, which moves to the newest.
fn told(app: &App, position: &mut u64) -> Vec<Event> {
    let (events, lost) = app.events_after(ME, *position);
    assert!(!lost, "nothing was missed");
    if let Some(newest) = events.last() {
        *position = newest.seq;
    }
    events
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
        .post(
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
    assert_eq!(receipt.up_to_seq, sent.seq);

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
        .post(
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

    app.post(&pavel, "dm-pavel-lena", "", "k1", "Anyone there?".into())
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
    let pavel = pavel(&app);
    let position = started(&app, &pavel);
    app.post(
        &pavel,
        "dm-pavel-lena",
        "",
        "k1",
        "Are the receipts in?".into(),
    )
    .expect("Pavel is in the chat");
    after(5 * SECOND).await;

    let (events, lost) = app.events_after(ME, 0);
    assert!(!lost);
    let positions: Vec<u64> = events.iter().map(|event| event.seq).collect();
    assert_eq!(positions.first(), Some(&1));
    assert!(positions.last().is_some_and(|last| last > &position));
    assert!(positions.windows(2).all(|pair| pair[0] + 1 == pair[1]));
}

// ---- over the wire ----

/// A server on a free port, and a client signed in to it.
struct Server {
    endpoint: String,
    app: App,
}

async fn server() -> Server {
    let (addr, app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    Server {
        endpoint: format!("http://{addr}"),
        app,
    }
}

async fn sign_in_on(server: &Server, email: &str, workspace: &str) -> AuthContext {
    let mut auth = AuthClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");
    let opened = auth
        .sign_in(SignInRequest {
            workspace_id: workspace.into(),
            email: email.into(),
            password: PASSWORD.into(),
        })
        .await
        .expect("signed in")
        .into_inner();
    AuthContext {
        user_id: opened.user.expect("the member").id,
        workspace_id: opened.workspace.expect("the workspace").id,
        access_token: opened.access_token,
    }
}

fn authorized<T>(message: T, who: &AuthContext) -> Request<T> {
    let mut request = Request::new(message);
    request.metadata_mut().insert(
        "authorization",
        MetadataValue::try_from(format!("Bearer {}", who.access_token)).expect("a header value"),
    );
    request
}

async fn stream(server: &Server, who: &AuthContext, after_seq: u64) -> Streaming<EventEnvelope> {
    EventsClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable")
        .stream_events(authorized(StreamEventsRequest { after_seq }, who))
        .await
        .expect("the stream opens")
        .into_inner()
}

/// The next event of the stream.
async fn next(events: &mut Streaming<EventEnvelope>) -> EventEnvelope {
    events
        .message()
        .await
        .expect("the stream lives")
        .expect("an event")
}

/// The reason the status carries.
fn reason(status: &Status) -> String {
    status
        .get_error_details()
        .error_info()
        .expect("the status says why")
        .reason
        .clone()
}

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
    assert_eq!(reason(&status), "unauthenticated");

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
    assert_eq!(reason(&status), "forbidden");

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
    assert_eq!(reason(&status), "not_found");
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
    assert_eq!(first.seq, 1);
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
    assert_eq!(missed.seq, ready.seq + 1);
    let counter = next(&mut events).await;
    assert!(matches!(counter.event, Some(Event::ConversationUpdated(_))));
    assert!(
        tokio::time::timeout(SECOND, events.message())
            .await
            .is_err()
    );
    drop(events);
    gone(&server.app).await;

    let mut again = stream(&server, &pavel, missed.seq).await;
    server.app.with_world(|world| {
        world
            .answer(LENA, "dm-pavel-lena", "", "Still there?".into())
            .expect("Lena is in the chat")
    });
    // Nothing twice: what comes picks up where he left off — with what he
    // had not taken yet — up to the mark; then what is new follows.
    let replayed = next(&mut again).await;
    assert_eq!(replayed.seq, missed.seq + 1);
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

    let mut again = stream(&server, &pavel, ready.seq).await;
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

/// Waits until the server noticed that Pavel's stream is gone: he is away
/// from the keyboard then.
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
    let left_at = server.app.resync(ME);
    for _ in 0..spider_server::mock::world::EVENT_BUFFER + 1 {
        server.app.resync(ME);
    }
    let mut events = stream(&server, &pavel, left_at).await;
    let told = next(&mut events).await;
    assert!(
        matches!(told.event, Some(Event::ResyncRequired(_))),
        "told to start over: {told:?}"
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

    let (events, _) = server.app.events_after(LENA, 0);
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
