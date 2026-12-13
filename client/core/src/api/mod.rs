//! The server over gRPC: the `spider.v1` services on one channel. The calls
//! that need a session carry its access token. The core reaches the server
//! through [`Remote`], which speaks of the workspace as the model does.

mod failure;

use std::time::Duration;

use spider_proto::spider::v1;
use spider_proto::spider::v1::{
    RefreshResponse, SignInResponse, auth_client::AuthClient,
    conversations_client::ConversationsClient, events_client::EventsClient,
    messages_client::MessagesClient,
};
use tokio_stream::Stream;
use tonic::Request;
use tonic::codec::Streaming;
use tonic::metadata::MetadataValue;
use tonic::transport::{Channel, Endpoint};

use crate::model::{Conversation, Message, Preference, Workspace, moment};
use crate::port::{Brought, Failure, LetIn, Remote, Tokens};
use crate::wire;

/// How long a call may take to be answered before the client gives up on it.
/// The events of a stream are no answer: they go on for as long as it lives.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// How often the connection says it is still there, so that one that died
/// without a word is noticed.
const KEEP_ALIVE: Duration = Duration::from_secs(30);
const KEEP_ALIVE_TIMEOUT: Duration = Duration::from_secs(10);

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

    // ---- of the session ----

    /// Ends the session the token belongs to.
    pub async fn sign_out(&self, token: &str) -> Result<(), Failure> {
        AuthClient::new(self.channel.clone())
            .sign_out(authorized(token, v1::SignOutRequest {}))
            .await?;
        Ok(())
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

    pub async fn send_message(
        &self,
        token: &str,
        request: v1::SendMessageRequest,
    ) -> Result<v1::Message, Failure> {
        Ok(self
            .messages()
            .send_message(authorized(token, request))
            .await?
            .into_inner())
    }

    pub async fn list_messages(
        &self,
        token: &str,
        request: v1::ListMessagesRequest,
    ) -> Result<v1::ListMessagesResponse, Failure> {
        Ok(self
            .messages()
            .list_messages(authorized(token, request))
            .await?
            .into_inner())
    }

    pub async fn list_replies(
        &self,
        token: &str,
        request: v1::ListRepliesRequest,
    ) -> Result<v1::ListRepliesResponse, Failure> {
        Ok(self
            .messages()
            .list_replies(authorized(token, request))
            .await?
            .into_inner())
    }

    /// Sets, not toggles: whether the member reacts with the emoji.
    pub async fn set_reaction(
        &self,
        token: &str,
        request: v1::SetReactionRequest,
    ) -> Result<(), Failure> {
        self.messages()
            .set_reaction(authorized(token, request))
            .await?;
        Ok(())
    }

    /// Tells the others that the member is typing; nothing is stored.
    pub async fn set_typing(
        &self,
        token: &str,
        request: v1::SetTypingRequest,
    ) -> Result<(), Failure> {
        self.messages()
            .set_typing(authorized(token, request))
            .await?;
        Ok(())
    }

    pub async fn set_preference(
        &self,
        token: &str,
        request: v1::SetPreferenceRequest,
    ) -> Result<v1::Conversation, Failure> {
        Ok(self
            .conversations()
            .set_preference(authorized(token, request))
            .await?
            .into_inner())
    }

    /// The direct chat of the member and the other one, made on first use.
    pub async fn open_direct(
        &self,
        token: &str,
        request: v1::OpenDirectRequest,
    ) -> Result<v1::Conversation, Failure> {
        Ok(self
            .conversations()
            .open_direct(authorized(token, request))
            .await?
            .into_inner())
    }

    /// Moves the member's read mark forward; it never moves back.
    pub async fn mark_read(
        &self,
        token: &str,
        request: v1::MarkReadRequest,
    ) -> Result<(), Failure> {
        self.conversations()
            .mark_read(authorized(token, request))
            .await?;
        Ok(())
    }

    fn messages(&self) -> MessagesClient<Channel> {
        MessagesClient::new(self.channel.clone())
    }

    fn conversations(&self) -> ConversationsClient<Channel> {
        ConversationsClient::new(self.channel.clone())
    }
}

impl Remote for Api {
    async fn spaces(&self) -> Result<Vec<Workspace>, Failure> {
        let listed = self.list_workspaces().await?;
        Ok(listed.iter().map(wire::workspace).collect())
    }

    async fn sign_in(
        &self,
        workspace_id: &str,
        email: &str,
        password: &str,
    ) -> Result<LetIn, Failure> {
        let opened = Api::sign_in(self, workspace_id, email, password).await?;
        // The answer is made of the member and their workspace; without both
        // there is nobody to sign in as.
        let (Some(user), Some(workspace)) = (opened.user, opened.workspace) else {
            return Err(Failure::Incomplete("the sign-in answer"));
        };
        Ok(LetIn {
            tokens: Tokens {
                access_token: opened.access_token,
                access_expires_at: moment(opened.access_expires_at_ms),
                refresh_token: opened.refresh_token,
            },
            me: wire::member(&user),
            workspace: wire::workspace(&workspace),
        })
    }

    async fn refresh(&self, refresh_token: &str) -> Result<Tokens, Failure> {
        let tokens = Api::refresh(self, refresh_token).await?;
        Ok(Tokens {
            access_token: tokens.access_token,
            access_expires_at: moment(tokens.access_expires_at_ms),
            refresh_token: tokens.refresh_token,
        })
    }

    async fn sign_out(&self, token: &str) -> Result<(), Failure> {
        Api::sign_out(self, token).await
    }

    async fn events(
        &self,
        token: &str,
        after_seq: u64,
    ) -> Result<impl Stream<Item = Result<v1::EventEnvelope, Failure>> + Send, Failure> {
        use tokio_stream::StreamExt as _;

        let events = self.open_stream(token, after_seq).await?;
        Ok(events.map(|next| next.map_err(Failure::from)))
    }

    async fn send(&self, token: &str, message: &Message) -> Result<Message, Failure> {
        let request = v1::SendMessageRequest {
            conversation_id: message.conversation_id.clone(),
            thread_root_id: message.thread_root_id.clone().unwrap_or_default(),
            client_message_id: message.id.clone(),
            text: message.text.clone(),
        };
        self.send_message(token, request)
            .await
            .map(|from| wire::message(&from))
    }

    async fn log(
        &self,
        token: &str,
        conversation_id: &str,
        before: u64,
        limit: u32,
    ) -> Result<Brought, Failure> {
        let page = self
            .list_messages(
                token,
                v1::ListMessagesRequest {
                    conversation_id: conversation_id.to_owned(),
                    before_seq: before,
                    limit,
                },
            )
            .await?;
        Ok(Brought {
            messages: page.messages.iter().map(wire::message).collect(),
            has_older: page.has_more,
            root: None,
        })
    }

    async fn replies(
        &self,
        token: &str,
        root_id: &str,
        before: u64,
        limit: u32,
    ) -> Result<Brought, Failure> {
        let page = self
            .list_replies(
                token,
                v1::ListRepliesRequest {
                    root_id: root_id.to_owned(),
                    before_seq: before,
                    limit,
                },
            )
            .await?;
        Ok(Brought {
            messages: page.replies.iter().map(wire::message).collect(),
            has_older: page.has_more,
            root: page.root.as_ref().map(wire::message),
        })
    }

    async fn react(&self, token: &str, on: &str, emoji: &str, active: bool) -> Result<(), Failure> {
        self.set_reaction(
            token,
            v1::SetReactionRequest {
                message_id: on.to_owned(),
                emoji: emoji.to_owned(),
                active,
            },
        )
        .await
    }

    async fn typing(
        &self,
        token: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        typing: bool,
    ) -> Result<(), Failure> {
        self.set_typing(
            token,
            v1::SetTypingRequest {
                conversation_id: conversation_id.to_owned(),
                thread_root_id: thread_root_id.unwrap_or_default().to_owned(),
                typing,
            },
        )
        .await
    }

    async fn preference(
        &self,
        token: &str,
        conversation_id: &str,
        preference: Preference,
        value: bool,
    ) -> Result<Conversation, Failure> {
        let request = v1::SetPreferenceRequest {
            conversation_id: conversation_id.to_owned(),
            preference: i32::from(wire::preference(preference)),
            value,
        };
        self.set_preference(token, request)
            .await
            .map(|from| wire::conversation(&from))
    }

    async fn direct(&self, token: &str, partner_id: &str) -> Result<Conversation, Failure> {
        self.open_direct(
            token,
            v1::OpenDirectRequest {
                user_id: partner_id.to_owned(),
            },
        )
        .await
        .map(|from| wire::conversation(&from))
    }

    async fn read(
        &self,
        token: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        up_to_seq: u64,
    ) -> Result<(), Failure> {
        self.mark_read(
            token,
            v1::MarkReadRequest {
                conversation_id: conversation_id.to_owned(),
                thread_root_id: thread_root_id.unwrap_or_default().to_owned(),
                up_to_seq,
            },
        )
        .await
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

#[cfg(test)]
mod tests {
    use super::Api;
    use crate::port::{Reason, Remote};

    #[test]
    fn an_address_that_is_no_address_is_not_an_api() {
        let error = Api::new("not an address")
            .err()
            .expect("no address, no api");
        assert!(error.to_string().contains("invalid URI"), "{error}");
    }

    #[tokio::test]
    async fn a_token_that_is_no_header_value_goes_without_and_the_server_says_so() {
        let (address, _app) = spider_server::start_in_background(spider_server::Config::default())
            .await
            .expect("the server starts");
        let api = Api::new(&format!("http://{address}")).expect("an address");
        // A newline is not allowed in a header value: the call is made all
        // the same, with no token on it.
        let failure = api
            .log("sat_\n", "general", 0, 1)
            .await
            .expect_err("a token that is not on the call opens nothing");
        assert!(!failure.not_reached(), "{failure}");
        assert_eq!(failure.reason(), Some(Reason::Unauthenticated));
    }
}
