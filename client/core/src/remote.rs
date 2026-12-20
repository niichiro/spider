use std::error::Error as _;
use std::future::Future;
use std::time::Duration;

use jiff::Timestamp;
use spider_proto::spider::v1;
use spider_proto::spider::v1::{
    EventEnvelope, RefreshResponse, SignInResponse, auth_client::AuthClient,
    conversations_client::ConversationsClient, events_client::EventsClient,
    messages_client::MessagesClient,
};
use tokio_stream::Stream;
use tonic::Request;
use tonic::Status;
use tonic::codec::Streaming;
use tonic::metadata::MetadataValue;
use tonic::transport::{Channel, Endpoint};

use crate::error::AdapterError;
use crate::model::{Conversation, Member, Message, Preference, Workspace, moment};
use crate::wire;

pub use spider_proto::spider::v1::Reason;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error("the server was not reached: {0}")]
    Unreachable(#[source] AdapterError),
    #[error("the server turned the call down: {message}")]
    TurnedDown {
        reason: Option<Reason>,
        transient: bool,
        message: String,
    },
    #[error("the answer is not whole: {0}")]
    Incomplete(&'static str),
    #[error("the session is over")]
    SessionOver,
}

impl Failure {
    pub fn server_not_reached(&self) -> bool {
        matches!(self, Self::Unreachable(_))
    }

    /// `None` when the server was not reached, or does not say.
    pub fn reason(&self) -> Option<Reason> {
        match self {
            Self::TurnedDown { reason, .. } => *reason,
            _ => None,
        }
    }

    pub fn transient(&self) -> bool {
        match self {
            Self::Unreachable(_) => true,
            Self::TurnedDown { transient, .. } => *transient,
            Self::Incomplete(_) | Self::SessionOver => false,
        }
    }

    pub fn session_over(&self) -> bool {
        matches!(self, Self::SessionOver)
    }
}

pub(crate) struct Tokens {
    pub access_token: String,
    pub access_expires_at: Timestamp,
    pub refresh_token: String,
}

pub(crate) struct Access {
    pub tokens: Tokens,
    pub me: Member,
    pub workspace: Workspace,
}

/// Oldest first. `root` is set for a thread's replies only.
#[derive(Debug)]
pub(crate) struct FetchedPage {
    pub messages: Vec<Message>,
    pub has_older: bool,
    pub root: Option<Message>,
}

pub(crate) trait Remote: Send + Sync + 'static {
    fn workspaces(&self) -> impl Future<Output = Result<Vec<Workspace>, Failure>> + Send;

    fn sign_in(
        &self,
        workspace_id: &str,
        email: &str,
        password: &str,
    ) -> impl Future<Output = Result<Access, Failure>> + Send;

    /// One use only: the old pair is dead from then on.
    fn refresh(&self, refresh_token: &str) -> impl Future<Output = Result<Tokens, Failure>> + Send;

    fn sign_out(&self, token: &str) -> impl Future<Output = Result<(), Failure>> + Send;

    /// From `after_seq` on, in order, until the server ends it.
    fn event_stream(
        &self,
        token: &str,
        after_seq: u64,
    ) -> impl Future<
        Output = Result<impl Stream<Item = Result<EventEnvelope, Failure>> + Send, Failure>,
    > + Send;

    /// Goes under `message.id`, so that a repeat makes no duplicate; gives what the server made of it.
    fn send(
        &self,
        token: &str,
        message: &Message,
    ) -> impl Future<Output = Result<Message, Failure>> + Send;

    /// Up to `limit` messages before `before` (0: from the newest), oldest first.
    fn chat(
        &self,
        token: &str,
        conversation_id: &str,
        before: u64,
        limit: u32,
    ) -> impl Future<Output = Result<FetchedPage, Failure>> + Send;

    /// Up to `limit` replies before `before` (0: from the newest), oldest first.
    fn replies(
        &self,
        token: &str,
        root_id: &str,
        before: u64,
        limit: u32,
    ) -> impl Future<Output = Result<FetchedPage, Failure>> + Send;

    /// Sets, not toggles: whether the member reacts with the emoji.
    fn set_reaction(
        &self,
        token: &str,
        on: &str,
        emoji: &str,
        active: bool,
    ) -> impl Future<Output = Result<(), Failure>> + Send;

    fn set_typing(
        &self,
        token: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        typing: bool,
    ) -> impl Future<Output = Result<(), Failure>> + Send;

    fn set_preference(
        &self,
        token: &str,
        conversation_id: &str,
        preference: Preference,
        value: bool,
    ) -> impl Future<Output = Result<Conversation, Failure>> + Send;

    /// Made on first use.
    fn open_direct(
        &self,
        token: &str,
        partner_id: &str,
    ) -> impl Future<Output = Result<Conversation, Failure>> + Send;

    /// Moves the member's read mark forward; it never moves back.
    fn mark_read(
        &self,
        token: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        up_to_seq: u64,
    ) -> impl Future<Output = Result<(), Failure>> + Send;
}

/// A call's limit; the event stream is no one answer and outlives it.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const KEEP_ALIVE: Duration = Duration::from_secs(30);
const KEEP_ALIVE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Api {
    channel: Channel,
}

impl Api {
    /// The connection is made by the first call that needs it, and made again whenever it breaks.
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

    /// One use only: the old pair is dead from then on.
    pub async fn refresh(&self, refresh_token: &str) -> Result<RefreshResponse, Failure> {
        Ok(AuthClient::new(self.channel.clone())
            .refresh(v1::RefreshRequest {
                refresh_token: refresh_token.to_owned(),
            })
            .await?
            .into_inner())
    }

    pub async fn sign_out(&self, token: &str) -> Result<(), Failure> {
        AuthClient::new(self.channel.clone())
            .sign_out(authorized(token, v1::SignOutRequest {}))
            .await?;
        Ok(())
    }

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
            .messages_client()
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
            .messages_client()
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
            .messages_client()
            .list_replies(authorized(token, request))
            .await?
            .into_inner())
    }

    pub async fn set_reaction(
        &self,
        token: &str,
        request: v1::SetReactionRequest,
    ) -> Result<(), Failure> {
        self.messages_client()
            .set_reaction(authorized(token, request))
            .await?;
        Ok(())
    }

    pub async fn set_typing(
        &self,
        token: &str,
        request: v1::SetTypingRequest,
    ) -> Result<(), Failure> {
        self.messages_client()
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
            .conversations_client()
            .set_preference(authorized(token, request))
            .await?
            .into_inner())
    }

    pub async fn open_direct(
        &self,
        token: &str,
        request: v1::OpenDirectRequest,
    ) -> Result<v1::Conversation, Failure> {
        Ok(self
            .conversations_client()
            .open_direct(authorized(token, request))
            .await?
            .into_inner())
    }

    pub async fn mark_read(
        &self,
        token: &str,
        request: v1::MarkReadRequest,
    ) -> Result<(), Failure> {
        self.conversations_client()
            .mark_read(authorized(token, request))
            .await?;
        Ok(())
    }

    fn messages_client(&self) -> MessagesClient<Channel> {
        MessagesClient::new(self.channel.clone())
    }

    fn conversations_client(&self) -> ConversationsClient<Channel> {
        ConversationsClient::new(self.channel.clone())
    }
}

impl Remote for Api {
    async fn workspaces(&self) -> Result<Vec<Workspace>, Failure> {
        let listed = self.list_workspaces().await?;
        Ok(listed.iter().map(wire::workspace).collect())
    }

    async fn sign_in(
        &self,
        workspace_id: &str,
        email: &str,
        password: &str,
    ) -> Result<Access, Failure> {
        let opened = Api::sign_in(self, workspace_id, email, password).await?;
        let (Some(user), Some(workspace)) = (opened.user, opened.workspace) else {
            return Err(Failure::Incomplete("the sign-in answer"));
        };
        Ok(Access {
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

    async fn event_stream(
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

    async fn chat(
        &self,
        token: &str,
        conversation_id: &str,
        before: u64,
        limit: u32,
    ) -> Result<FetchedPage, Failure> {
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
        Ok(FetchedPage {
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
    ) -> Result<FetchedPage, Failure> {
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
        Ok(FetchedPage {
            messages: page.replies.iter().map(wire::message).collect(),
            has_older: page.has_more,
            root: page.root.as_ref().map(wire::message),
        })
    }

    async fn set_reaction(
        &self,
        token: &str,
        on: &str,
        emoji: &str,
        active: bool,
    ) -> Result<(), Failure> {
        Api::set_reaction(
            self,
            token,
            v1::SetReactionRequest {
                message_id: on.to_owned(),
                emoji: emoji.to_owned(),
                active,
            },
        )
        .await
    }

    async fn set_typing(
        &self,
        token: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        typing: bool,
    ) -> Result<(), Failure> {
        Api::set_typing(
            self,
            token,
            v1::SetTypingRequest {
                conversation_id: conversation_id.to_owned(),
                thread_root_id: thread_root_id.unwrap_or_default().to_owned(),
                typing,
            },
        )
        .await
    }

    async fn set_preference(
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
        Api::set_preference(self, token, request)
            .await
            .map(|from| wire::conversation(&from))
    }

    async fn open_direct(&self, token: &str, partner_id: &str) -> Result<Conversation, Failure> {
        Api::open_direct(
            self,
            token,
            v1::OpenDirectRequest {
                user_id: partner_id.to_owned(),
            },
        )
        .await
        .map(|from| wire::conversation(&from))
    }

    async fn mark_read(
        &self,
        token: &str,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        up_to_seq: u64,
    ) -> Result<(), Failure> {
        Api::mark_read(
            self,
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

fn authorized<T>(token: &str, message: T) -> Request<T> {
    let mut request = Request::new(message);
    // A token that is no header value goes without: the server then says it opens nothing.
    if let Ok(value) = MetadataValue::try_from(format!("Bearer {token}")) {
        request.metadata_mut().insert("authorization", value);
    }
    request
}

impl From<Status> for Failure {
    fn from(status: Status) -> Self {
        // A status with a source was made by the client on the way; what the server sends has none.
        if status.source().is_some() {
            return Self::Unreachable(Box::new(status));
        }
        let reason = spider_proto::failure::reason_of(&status);
        Self::TurnedDown {
            reason,
            transient: is_transient(&status, reason),
            message: status.message().to_owned(),
        }
    }
}

fn is_transient(status: &Status, reason: Option<Reason>) -> bool {
    match status.code() {
        tonic::Code::Unavailable | tonic::Code::DeadlineExceeded => true,
        // Out of breath is worth asking again — except when it is the address made to wait.
        tonic::Code::ResourceExhausted => reason != Some(Reason::TooManyAttempts),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use tonic::{Code, Status};

    use super::{Api, Remote};
    use crate::{Failure, Reason};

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
        let failure = api
            .chat("sat_\n", "general", 0, 1)
            .await
            .expect_err("a token that is not on the call opens nothing");
        assert!(!failure.server_not_reached(), "{failure}");
        assert_eq!(failure.reason(), Some(Reason::Unauthenticated));
    }

    fn turned_down(code: Code, reason: Reason) -> Failure {
        let status = spider_proto::failure::turned_down(reason, "turned down");
        assert_eq!(status.code(), code, "the reason and the code agree");
        status.into()
    }

    #[test]
    fn the_reason_of_a_status_is_read_typed() {
        assert_eq!(
            turned_down(Code::NotFound, Reason::NotFound).reason(),
            Some(Reason::NotFound)
        );
        assert_eq!(
            turned_down(Code::PermissionDenied, Reason::NotMember).reason(),
            Some(Reason::NotMember)
        );
        assert_eq!(Failure::from(Status::unknown("x")).reason(), None);
        assert_eq!(Failure::Incomplete("user").reason(), None);
    }

    #[test]
    fn only_what_the_client_made_itself_says_the_server_was_not_reached() {
        let refused = std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "no connection");
        let made = Failure::from(Status::from_error(Box::new(refused)));
        assert!(made.server_not_reached());
        assert!(made.transient());
        let sent = turned_down(Code::ResourceExhausted, Reason::TooManyAttempts);
        assert!(!sent.server_not_reached());
        assert!(!Failure::Incomplete("user").server_not_reached());
    }

    #[test]
    fn what_the_server_did_not_answer_may_be_tried_again() {
        assert!(Failure::from(Status::unavailable("unavailable")).transient());
        assert!(Failure::from(Status::deadline_exceeded("slow")).transient());
        assert!(Failure::from(Status::resource_exhausted("busy")).transient());
    }

    #[test]
    fn what_the_server_turned_down_for_good_may_not() {
        assert!(!turned_down(Code::NotFound, Reason::NotFound).transient());
        assert!(!turned_down(Code::InvalidArgument, Reason::InvalidArgument).transient());
        assert!(!turned_down(Code::ResourceExhausted, Reason::TooManyAttempts).transient());
        assert!(!Failure::SessionOver.transient());
    }

    #[test]
    fn only_a_dead_session_is_over() {
        assert!(Failure::SessionOver.session_over());
        assert!(!turned_down(Code::Unauthenticated, Reason::Unauthenticated).session_over());
    }
}
