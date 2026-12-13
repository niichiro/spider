//! A server on a free port, and clients signed in to it: what the tests
//! that go over the wire all need.

use std::time::Duration;

use spider_proto::failure::reason_of;
use spider_proto::spider::v1::{
    EventEnvelope, Reason, SignInRequest, StreamEventsRequest, auth_client::AuthClient,
    events_client::EventsClient,
};
use spider_server::auth::AuthContext;
use spider_server::{App, Config};
use tonic::codec::Streaming;
use tonic::metadata::MetadataValue;
use tonic::{Request, Status};

pub mod world;

/// The workspace the demo accounts are mostly of.
pub const MAIN: &str = "artek-2026";
/// The password of every demo account.
pub const PASSWORD: &str = "spider-demo";
/// How long a stream may say nothing before the test gives up on it.
pub const QUIET: Duration = Duration::from_secs(10);

/// A server on a free port, and a client signed in to it.
pub struct Server {
    pub endpoint: String,
    pub app: App,
}

pub async fn server() -> Server {
    let (addr, app) = spider_server::start_in_background(Config::default())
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

pub async fn stream(
    server: &Server,
    who: &AuthContext,
    after_seq: u64,
) -> Streaming<EventEnvelope> {
    EventsClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable")
        .stream_events(authorized(StreamEventsRequest { after_seq }, who))
        .await
        .expect("the stream opens")
        .into_inner()
}

/// The next event of the stream.
pub async fn next(events: &mut Streaming<EventEnvelope>) -> EventEnvelope {
    // A stream that goes quiet is a failure, not a wait.
    tokio::time::timeout(QUIET, events.message())
        .await
        .expect("the stream went quiet")
        .expect("the stream lives")
        .expect("an event")
}

/// The reason the status carries.
pub fn reason(status: &Status) -> Reason {
    reason_of(status).expect("the status says why")
}
