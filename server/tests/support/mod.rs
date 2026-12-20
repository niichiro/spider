use std::time::Duration;

use spider_proto::failure::reason_of;
use spider_proto::spider::v1::event_envelope::Event;
use spider_proto::spider::v1::{
    EventEnvelope, Reason, SignInRequest, StreamEventsRequest, auth_client::AuthClient,
    events_client::EventsClient,
};
use spider_server::auth::AuthContext;
use spider_server::{App, Config};
use tonic::codec::Streaming;
use tonic::metadata::MetadataValue;
use tonic::{Request, Status};
use uuid::Uuid;

pub mod world;

pub const MAIN: &str = "artek-2026";
pub const PASSWORD: &str = "spider-demo";
/// How long a stream may say nothing before the test gives up on it.
pub const QUIET: Duration = Duration::from_secs(10);

pub struct Server {
    pub endpoint: String,
    pub app: App,
}

pub async fn server() -> Server {
    let (addr, app, _holds) = spider_harness::start_in_background(Config::default())
        .await
        .expect("the server starts");
    Server {
        endpoint: format!("http://{addr}"),
        app,
    }
}

pub async fn sign_in_on(server: &Server, email: &str, workspace: &str) -> AuthContext {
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

pub fn authorized<T>(message: T, who: &AuthContext) -> Request<T> {
    let mut request = Request::new(message);
    request.metadata_mut().insert(
        "authorization",
        MetadataValue::try_from(format!("Bearer {}", who.access_token)).expect("a header value"),
    );
    request
}

/// The request of a member with what the client stamps every request with:
/// the `number`-th request of the `session`-th run of the program.
pub fn stamped<T>(message: T, who: &AuthContext, session: u128, number: u64) -> Request<T> {
    let mut request = authorized(message, who);
    request.metadata_mut().insert(
        "client-session-id",
        MetadataValue::try_from(Uuid::from_u128(session).to_string()).expect("a header value"),
    );
    request.metadata_mut().insert(
        "client-sequence-id",
        MetadataValue::try_from(number.to_string()).expect("a header value"),
    );
    request
}

pub async fn stream(
    server: &Server,
    who: &AuthContext,
    after_server_sequence_id: u64,
) -> Streaming<EventEnvelope> {
    EventsClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable")
        .stream_events(authorized(
            StreamEventsRequest {
                after_server_sequence_id,
            },
            who,
        ))
        .await
        .expect("the stream opens")
        .into_inner()
}

pub async fn next(events: &mut Streaming<EventEnvelope>) -> EventEnvelope {
    // A stream that goes quiet is a failure, not a wait.
    tokio::time::timeout(QUIET, events.message())
        .await
        .expect("the stream went quiet")
        .expect("the stream lives")
        .expect("an event")
}

/// What comes on the stream up to the message `text` in `chat`, it included.
pub async fn up_to(
    events: &mut Streaming<EventEnvelope>,
    chat: &str,
    text: &str,
) -> Vec<EventEnvelope> {
    let mut told = Vec::new();
    loop {
        let envelope = next(events).await;
        let arrived = matches!(
            &envelope.event,
            Some(Event::MessageNew(new))
                if new.message.as_ref().is_some_and(|message| {
                    message.conversation_id == chat && message.text == text
                })
        );
        told.push(envelope);
        if arrived {
            return told;
        }
    }
}

pub fn reason(status: &Status) -> Reason {
    reason_of(status).expect("the status says why")
}
