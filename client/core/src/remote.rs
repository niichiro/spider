use std::error::Error as _;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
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
use uuid::Uuid;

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

    /// From `after_server_sequence_id` on, in order, until the server ends it.
    fn event_stream(
        &self,
        token: &str,
        after_server_sequence_id: u64,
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
        up_to_server_sequence_id: u64,
    ) -> impl Future<Output = Result<(), Failure>> + Send;
}

/// A call's limit; the event stream is no one answer and outlives it.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const KEEP_ALIVE: Duration = Duration::from_secs(30);
const KEEP_ALIVE_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Api {
    channel: Channel,
    /// The run of the program that sends the requests — not the session of the member.
    session_id: Uuid,
    /// How many requests went before; the next one takes the number after them.
    client_sequence_id: AtomicU64,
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
        Ok(Self {
            channel,
            session_id: Uuid::new_v4(),
            client_sequence_id: AtomicU64::new(0),
        })
    }

    /// The request as the client sends it: it says what run of the program
    /// sends it and how many of its requests came before. With the token of the
    /// member when they have one: a token that is no header value goes without,
    /// and the server then says it opens nothing.
    fn stamped<T>(&self, token: Option<&str>, message: T) -> Request<T> {
        let mut request = Request::new(message);
        let metadata = request.metadata_mut();
        if let Some(value) =
            token.and_then(|token| MetadataValue::try_from(format!("Bearer {token}")).ok())
        {
            metadata.insert("authorization", value);
        }
        let number = self.client_sequence_id.fetch_add(1, Ordering::Relaxed) + 1;
        // A uuid and a number are always header values; were one not, the server is merely not told.
        if let (Ok(run), Ok(number)) = (
            MetadataValue::try_from(self.session_id.to_string()),
            MetadataValue::try_from(number.to_string()),
        ) {
            metadata.insert("client-session-id", run);
            metadata.insert("client-sequence-id", number);
        }
        request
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
            .sign_in(self.stamped(None, request))
            .await
            .map(got_to)?
            .into_inner())
    }

    pub async fn list_workspaces(&self) -> Result<Vec<v1::Workspace>, Failure> {
        Ok(AuthClient::new(self.channel.clone())
            .list_workspaces(self.stamped(None, v1::ListWorkspacesRequest {}))
            .await
            .map(got_to)?
            .into_inner()
            .workspaces)
    }

    /// One use only: the old pair is dead from then on.
    pub async fn refresh(&self, refresh_token: &str) -> Result<RefreshResponse, Failure> {
        Ok(AuthClient::new(self.channel.clone())
            .refresh(v1::RefreshRequest {
                refresh_token: refresh_token.to_owned(),
            })
            .await
            .map(got_to)?
            .into_inner())
    }

    pub async fn sign_out(&self, token: &str) -> Result<(), Failure> {
        AuthClient::new(self.channel.clone())
            .sign_out(self.stamped(Some(token), v1::SignOutRequest {}))
            .await
            .map(got_to)?;
        Ok(())
    }

    pub async fn open_stream(
        &self,
        token: &str,
        after_server_sequence_id: u64,
    ) -> Result<Streaming<v1::EventEnvelope>, Failure> {
        let request = self.stamped(
            Some(token),
            v1::StreamEventsRequest {
                after_server_sequence_id,
            },
        );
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
            .send_message(self.stamped(Some(token), request))
            .await
            .map(got_to)?
            .into_inner())
    }

    pub async fn list_messages(
        &self,
        token: &str,
        request: v1::ListMessagesRequest,
    ) -> Result<v1::ListMessagesResponse, Failure> {
        Ok(self
            .messages_client()
            .list_messages(self.stamped(Some(token), request))
            .await
            .map(got_to)?
            .into_inner())
    }

    pub async fn list_replies(
        &self,
        token: &str,
        request: v1::ListRepliesRequest,
    ) -> Result<v1::ListRepliesResponse, Failure> {
        Ok(self
            .messages_client()
            .list_replies(self.stamped(Some(token), request))
            .await
            .map(got_to)?
            .into_inner())
    }

    pub async fn set_reaction(
        &self,
        token: &str,
        request: v1::SetReactionRequest,
    ) -> Result<(), Failure> {
        self.messages_client()
            .set_reaction(self.stamped(Some(token), request))
            .await
            .map(got_to)?;
        Ok(())
    }

    pub async fn set_typing(
        &self,
        token: &str,
        request: v1::SetTypingRequest,
    ) -> Result<(), Failure> {
        self.messages_client()
            .set_typing(self.stamped(Some(token), request))
            .await
            .map(got_to)?;
        Ok(())
    }

    pub async fn set_preference(
        &self,
        token: &str,
        request: v1::SetPreferenceRequest,
    ) -> Result<v1::Conversation, Failure> {
        Ok(self
            .conversations_client()
            .set_preference(self.stamped(Some(token), request))
            .await
            .map(got_to)?
            .into_inner())
    }

    pub async fn open_direct(
        &self,
        token: &str,
        request: v1::OpenDirectRequest,
    ) -> Result<v1::Conversation, Failure> {
        Ok(self
            .conversations_client()
            .open_direct(self.stamped(Some(token), request))
            .await
            .map(got_to)?
            .into_inner())
    }

    pub async fn mark_read(
        &self,
        token: &str,
        request: v1::MarkReadRequest,
    ) -> Result<(), Failure> {
        self.conversations_client()
            .mark_read(self.stamped(Some(token), request))
            .await
            .map(got_to)?;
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
        after_server_sequence_id: u64,
    ) -> Result<impl Stream<Item = Result<v1::EventEnvelope, Failure>> + Send, Failure> {
        use tokio_stream::StreamExt as _;

        let events = self.open_stream(token, after_server_sequence_id).await?;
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
                    before_server_sequence_id: before,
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
                    before_server_sequence_id: before,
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
        up_to_server_sequence_id: u64,
    ) -> Result<(), Failure> {
        Api::mark_read(
            self,
            token,
            v1::MarkReadRequest {
                conversation_id: conversation_id.to_owned(),
                thread_root_id: thread_root_id.unwrap_or_default().to_owned(),
                up_to_server_sequence_id,
            },
        )
        .await
    }
}

/// The header of every answer: how far the server got when it made it.
const GOT_TO: &str = "server-sequence-id";

/// The answer, with how far the server got by it said in the log.
fn got_to<T>(answer: tonic::Response<T>) -> tonic::Response<T> {
    let number = answer
        .metadata()
        .get(GOT_TO)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    if let Some(number) = number {
        tracing::debug!(
            server_sequence_id = number,
            "the server got this far by its answer"
        );
    }
    answer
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
    use spider_proto::spider::v1;
    use tonic::{Code, Status};

    use super::{Api, Failure, Reason, Remote};

    #[test]
    fn an_address_that_is_no_address_is_not_an_api() {
        let error = Api::new("not an address")
            .err()
            .expect("no address, no api");
        assert!(error.to_string().contains("invalid URI"), "{error}");
    }

    #[tokio::test]
    async fn every_request_says_what_run_of_the_program_sends_it_and_how_many_came_before() {
        let api = Api::new("http://127.0.0.1:1").expect("an address");
        let requests = [
            api.stamped(Some("sat_one"), v1::SignOutRequest {}),
            api.stamped(None, v1::SignOutRequest {}),
            api.stamped(Some("sat_two"), v1::SignOutRequest {}),
        ];
        let headers = requests.each_ref().map(|request| {
            let header = |name: &str| {
                request
                    .metadata()
                    .get(name)
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_owned)
            };
            (
                header("client-session-id"),
                header("client-sequence-id"),
                header("authorization"),
            )
        });

        let run = headers[0]
            .0
            .clone()
            .expect("the run of the program is said");
        assert!(
            headers
                .iter()
                .all(|(said, ..)| said.as_deref() == Some(run.as_str())),
            "one run sends them all: {headers:?}"
        );
        let numbers: Vec<u64> = headers
            .iter()
            .map(|(_, number, _)| {
                number
                    .as_deref()
                    .and_then(|number| number.parse().ok())
                    .expect("the number of the request is said")
            })
            .collect();
        assert_eq!(numbers, [1, 2, 3]);
        assert_eq!(headers[0].2.as_deref(), Some("Bearer sat_one"));
        assert_eq!(
            headers[1].2, None,
            "a call without a token goes without one"
        );
    }

    #[tokio::test]
    async fn a_token_that_is_no_header_value_goes_without_and_the_server_says_so() {
        let (address, _app, _holds) =
            spider_harness::start_in_background(spider_server::Config::default())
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
