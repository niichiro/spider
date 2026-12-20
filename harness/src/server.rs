use std::net::{Ipv4Addr, SocketAddr};

use spider_proto::spider::v1::{
    EventEnvelope, ListMessagesRequest, SignInRequest, StreamEventsRequest,
    auth_client::AuthClient, events_client::EventsClient, messages_client::MessagesClient,
};
use spider_server::{App, Config, StartError, build};
use tonic::{Request, Status, codec::Streaming, metadata::MetadataValue};

use crate::Holds;

/// The server on a free port of this process: where it listens, its `App`, and what can be held back.
pub async fn start_in_background(config: Config) -> Result<(SocketAddr, App, Holds), StartError> {
    let (app, router) = build(&config)?;
    let holds = Holds::default();
    let router = router.layer(holds.clone());
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, router.into_make_service()).await {
            tracing::error!(%error, "the server stopped");
        }
    });
    Ok((address, app, holds))
}

/// Signed in over the wire: the access token of `email`.
pub async fn sign_in(
    server: SocketAddr,
    workspace_id: &str,
    email: &str,
    password: &str,
) -> Result<String, Status> {
    let mut auth = AuthClient::connect(format!("http://{server}"))
        .await
        .expect("the server is reached: it was started in this process");
    let opened = auth
        .sign_in(SignInRequest {
            workspace_id: workspace_id.to_owned(),
            email: email.to_owned(),
            password: password.to_owned(),
        })
        .await?
        .into_inner();
    Ok(opened.access_token)
}

/// The stream of events as a client of the protocol opens it.
pub async fn stream_of(
    server: SocketAddr,
    token: &str,
    after_server_sequence_id: u64,
) -> Result<Streaming<EventEnvelope>, Status> {
    let mut events = EventsClient::connect(format!("http://{server}"))
        .await
        .expect("the server is reached: it was started in this process");
    let request = authorized(
        StreamEventsRequest {
            after_server_sequence_id,
        },
        token,
    );
    Ok(events.stream_events(request).await?.into_inner())
}

/// Whether the server still knows `token` as the session of a member.
pub async fn still_open(server: SocketAddr, token: &str) -> bool {
    let Ok(mut messages) = MessagesClient::connect(format!("http://{server}")).await else {
        return false;
    };
    let request = authorized(
        ListMessagesRequest {
            conversation_id: "general".into(),
            before_server_sequence_id: 0,
            limit: 1,
        },
        token,
    );
    messages.list_messages(request).await.is_ok()
}

fn authorized<T>(message: T, token: &str) -> Request<T> {
    let mut request = Request::new(message);
    request.metadata_mut().insert(
        "authorization",
        MetadataValue::try_from(format!("Bearer {token}")).expect("a header value"),
    );
    request
}
