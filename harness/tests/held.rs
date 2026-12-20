use std::net::SocketAddr;
use std::time::Duration;

use spider_harness::{Held, Holds, sign_in, start_in_background, still_open};
use spider_proto::spider::v1::{
    SendMessageRequest, SignOutRequest, auth_client::AuthClient, messages_client::MessagesClient,
};
use spider_server::{App, Config};
use tokio::time::{sleep, timeout};
use tonic::{Request, metadata::MetadataValue};

const MAIN: &str = "artek-2026";
const MY_EMAIL: &str = "pavel@artek.example";
const PASSWORD: &str = "spider-demo";
/// Longer than the server needs to answer when nothing is held, short enough to fail by.
const A_MOMENT: Duration = Duration::from_millis(500);
const GENERAL: &str = "general";

fn authorized<T>(message: T, token: &str) -> Request<T> {
    let mut request = Request::new(message);
    request.metadata_mut().insert(
        "authorization",
        MetadataValue::try_from(format!("Bearer {token}")).expect("a header value"),
    );
    request
}

async fn stand() -> (SocketAddr, App, Holds, String) {
    let (server, app, holds) = start_in_background(Config::default())
        .await
        .expect("the server starts");
    let mine = sign_in(server, MAIN, MY_EMAIL, PASSWORD)
        .await
        .expect("Pavel signs in");
    (server, app, holds, mine)
}

#[tokio::test]
async fn a_held_message_is_taken_by_the_world_long_before_its_author_hears_of_it() {
    let (server, app, holds, mine) = stand().await;
    holds.hold(Held::Message);
    let mut messages = MessagesClient::connect(format!("http://{server}"))
        .await
        .expect("the server is reachable");
    let token = mine.clone();
    let mut sending = tokio::spawn(async move {
        messages
            .send_message(authorized(
                SendMessageRequest {
                    conversation_id: GENERAL.into(),
                    thread_root_id: String::new(),
                    client_message_id: "held".into(),
                    text: "Held back".to_owned(),
                },
                &token,
            ))
            .await
            .map(|answer| answer.into_inner().text)
    });

    // The world has the message while its author is kept waiting.
    timeout(A_MOMENT, async {
        loop {
            let taken = app
                .with_world(|world| world.list_messages("pavel", GENERAL, 0, 1))
                .is_ok_and(|page| {
                    page.messages
                        .iter()
                        .any(|message| message.text == "Held back")
                });
            if taken {
                break;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the world takes the message while the answer is held");
    assert!(
        timeout(A_MOMENT, &mut sending).await.is_err(),
        "the author was answered while the message was held"
    );

    // Let go, the answer comes.
    holds.release(Held::Message);
    assert_eq!(
        sending.await.expect("the call lives").expect("answered"),
        "Held back"
    );
}

#[tokio::test]
async fn while_a_sign_out_is_held_the_session_lives_until_the_answer_goes() {
    let (server, _app, holds, mine) = stand().await;
    holds.hold(Held::SignOut);
    let mut auth = AuthClient::connect(format!("http://{server}"))
        .await
        .expect("the server is reachable");
    let token = mine.clone();
    let signing_out = tokio::spawn(async move {
        auth.sign_out(authorized(SignOutRequest {}, &token))
            .await
            .map(|_| ())
    });

    sleep(A_MOMENT).await;
    assert!(
        !signing_out.is_finished(),
        "the sign-out was answered while it was held"
    );
    assert!(
        still_open(server, &mine).await,
        "the session ended before the answer went"
    );

    holds.release(Held::SignOut);
    signing_out
        .await
        .expect("the call lives")
        .expect("signed out");
    assert!(
        !still_open(server, &mine).await,
        "the session lives on after the answer went"
    );
}
