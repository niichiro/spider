//! The server as the client calls it: the `spider.v1` services over one
//! channel. The calls that need a session carry its access token.

mod failure;

use std::{future::Future, pin::Pin, time::Duration};

use spider_proto::spider::v1;
use spider_proto::spider::v1::{
    RefreshResponse, SignInResponse, auth_client::AuthClient,
    conversations_client::ConversationsClient, events_client::EventsClient,
    messages_client::MessagesClient,
};
use tonic::Request;
use tonic::codec::Streaming;
use tonic::metadata::MetadataValue;
use tonic::transport::{Channel, Endpoint};

pub use failure::{Failure, Reason};

/// How long a call may take to be answered before the client gives up on it.
/// The events of a stream are no answer: they go on for as long as it lives.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// How often the connection says it is still there, so that one that died
/// without a word is noticed.
const KEEP_ALIVE: Duration = Duration::from_secs(30);
const KEEP_ALIVE_TIMEOUT: Duration = Duration::from_secs(10);

/// The answer to a call, as a future that owns what it needs to get it: it
/// outlives the moment it was made in.
pub type Answer<T> = Pin<Box<dyn Future<Output = Result<T, Failure>> + Send>>;

#[derive(Clone)]
pub struct Api {
    channel: Channel,
}

impl Api {
    /// Points the client at `server`, an `http://` address. The connection
    /// is made by the first call that needs it, and made again by the next
    /// one whenever it broke.
    pub fn new(server: &str) -> Result<Self, tonic::transport::Error> {
        let channel = Endpoint::from_shared(server.to_owned())?
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(CALL_TIMEOUT)
            .http2_keep_alive_interval(KEEP_ALIVE)
            .keep_alive_timeout(KEEP_ALIVE_TIMEOUT)
            .keep_alive_while_idle(true)
            .connect_lazy();
        Ok(Self { channel })
    }

    // ---- without a session ----

    pub async fn sign_in(
        &self,
        workspace_id: &str,
        email: &str,
        password: &str,
    ) -> Result<SignInResponse, Failure> {
        let request = v1::SignInRequest {
            workspace_id: workspace_id.to_owned(),
            email: email.to_owned(),
            password: password.to_owned(),
        };
        Ok(AuthClient::new(self.channel.clone())
            .sign_in(request)
            .await?
            .into_inner())
    }

    pub async fn list_workspaces(&self) -> Result<Vec<v1::Workspace>, Failure> {
        Ok(AuthClient::new(self.channel.clone())
            .list_workspaces(v1::ListWorkspacesRequest {})
            .await?
            .into_inner()
            .workspaces)
    }

    /// Trades a refresh token in for a new pair of tokens; the old pair is
    /// dead from then on.
    pub async fn refresh(&self, refresh_token: &str) -> Result<RefreshResponse, Failure> {
        Ok(AuthClient::new(self.channel.clone())
            .refresh(v1::RefreshRequest {
                refresh_token: refresh_token.to_owned(),
            })
            .await?
            .into_inner())
    }

    /// Ends the session the token belongs to.
    pub fn sign_out(self, token: String) -> Answer<()> {
        Box::pin(async move {
            AuthClient::new(self.channel)
                .sign_out(authorized(&token, v1::SignOutRequest {}))
                .await?;
            Ok(())
        })
    }

    /// Everything that happens to the member from `after_seq` on, in order.
    pub async fn open_stream(
        &self,
        token: &str,
        after_seq: u64,
    ) -> Result<Streaming<v1::EventEnvelope>, Failure> {
        let request = authorized(token, v1::StreamEventsRequest { after_seq });
        Ok(EventsClient::new(self.channel.clone())
            .stream_events(request)
            .await?
            .into_inner())
    }

    // ---- of the session ----

    pub fn send_message(
        self,
        token: String,
        request: v1::SendMessageRequest,
    ) -> Answer<v1::Message> {
        Box::pin(async move {
            Ok(self
                .messages()
                .send_message(authorized(&token, request))
                .await?
                .into_inner())
        })
    }

    pub fn list_messages(
        self,
        token: String,
        request: v1::ListMessagesRequest,
    ) -> Answer<v1::ListMessagesResponse> {
        Box::pin(async move {
            Ok(self
                .messages()
                .list_messages(authorized(&token, request))
                .await?
                .into_inner())
        })
    }

    pub fn list_replies(
        self,
        token: String,
        request: v1::ListRepliesRequest,
    ) -> Answer<v1::ListRepliesResponse> {
        Box::pin(async move {
            Ok(self
                .messages()
                .list_replies(authorized(&token, request))
                .await?
                .into_inner())
        })
    }

    /// Sets, not toggles: whether the member reacts with the emoji.
    pub fn set_reaction(self, token: String, request: v1::SetReactionRequest) -> Answer<()> {
        Box::pin(async move {
            self.messages()
                .set_reaction(authorized(&token, request))
                .await?;
            Ok(())
        })
    }

    /// Tells the others that the member is typing; nothing is stored.
    pub fn set_typing(self, token: String, request: v1::SetTypingRequest) -> Answer<()> {
        Box::pin(async move {
            self.messages()
                .set_typing(authorized(&token, request))
                .await?;
            Ok(())
        })
    }

    pub fn set_preference(
        self,
        token: String,
        request: v1::SetPreferenceRequest,
    ) -> Answer<v1::Conversation> {
        Box::pin(async move {
            Ok(self
                .conversations()
                .set_preference(authorized(&token, request))
                .await?
                .into_inner())
        })
    }

    /// The direct chat of the member and the other one, made on first use.
    pub fn open_direct(
        self,
        token: String,
        request: v1::OpenDirectRequest,
    ) -> Answer<v1::Conversation> {
        Box::pin(async move {
            Ok(self
                .conversations()
                .open_direct(authorized(&token, request))
                .await?
                .into_inner())
        })
    }

    /// Moves the member's read mark forward; it never moves back.
    pub fn mark_read(self, token: String, request: v1::MarkReadRequest) -> Answer<()> {
        Box::pin(async move {
            self.conversations()
                .mark_read(authorized(&token, request))
                .await?;
            Ok(())
        })
    }

    fn messages(&self) -> MessagesClient<Channel> {
        MessagesClient::new(self.channel.clone())
    }

    fn conversations(&self) -> ConversationsClient<Channel> {
        ConversationsClient::new(self.channel.clone())
    }
}

/// The message as a request of the session: with its token on it.
fn authorized<T>(token: &str, message: T) -> Request<T> {
    let mut request = Request::new(message);
    // A token of the server is a header value. One that is not goes without,
    // and the server says that it opens nothing.
    if let Ok(value) = MetadataValue::try_from(format!("Bearer {token}")) {
        request.metadata_mut().insert("authorization", value);
    }
    request
}
