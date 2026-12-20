use std::{
    pin::Pin,
    task::{Context, Poll},
};

use spider_proto::spider::v1::{
    Conversation, DeleteMessageRequest, DeleteMessageResponse, EditMessageRequest, EventEnvelope,
    GetUserRequest, LeaveConversationRequest, LeaveConversationResponse, ListConversationsRequest,
    ListConversationsResponse, ListMembersRequest, ListMembersResponse, ListMessagesRequest,
    ListMessagesResponse, ListRepliesRequest, ListRepliesResponse, ListWorkspacesRequest,
    ListWorkspacesResponse, MarkReadRequest, MarkReadResponse, Member, Message, OpenDirectRequest,
    Preference, Presence, RefreshRequest, RefreshResponse, SendMessageRequest,
    SetPreferenceRequest, SetPresenceRequest, SetPresenceResponse, SetReactionRequest,
    SetReactionResponse, SetTypingRequest, SetTypingResponse, SignInRequest, SignInResponse,
    SignOutRequest, SignOutResponse, StreamEventsRequest,
    auth_server::{Auth, AuthServer},
    conversations_server::{Conversations, ConversationsServer},
    events_server::{Events, EventsServer},
    messages_server::{Messages, MessagesServer},
    users_server::{Users, UsersServer},
};
use tokio::sync::{mpsc, watch};
use tokio_stream::{Stream, wrappers::ReceiverStream};
use tonic::metadata::MetadataValue;
use tonic::service::RoutesBuilder;
use tonic::{Request, Response, Status};

use crate::App;
use crate::auth::{AuthContext, require_auth, stamp};
use crate::error::Error;
use crate::mock::world::{Subscription, TYPING_WINDOW, now};

pub(super) fn services(app: &App) -> RoutesBuilder {
    let mut routes = RoutesBuilder::default();
    routes
        .add_service(AuthServer::new(AuthApi { app: app.clone() }))
        .add_service(UsersServer::new(UsersApi { app: app.clone() }))
        .add_service(ConversationsServer::new(ConversationsApi {
            app: app.clone(),
        }))
        .add_service(MessagesServer::new(MessagesApi { app: app.clone() }))
        .add_service(EventsServer::new(EventsApi { app: app.clone() }));
    routes
}

fn caller<T>(request: &Request<T>) -> Result<AuthContext, Status> {
    require_auth(request).cloned().map_err(Status::from)
}

/// The header that says how far the server got when it answered.
const GOT_TO: &str = "server-sequence-id";

/// The answer, saying how far the server got when it was made: everything
/// numbered up to it was decided by then.
fn answered<T>(app: &App, answer: T) -> Response<T> {
    let mut response = Response::new(answer);
    // A number is always a header value; were it not, the client is merely not told.
    if let Ok(number) = MetadataValue::try_from(app.got_to().to_string()) {
        response.metadata_mut().insert(GOT_TO, number);
    }
    response
}

struct AuthApi {
    app: App,
}

#[tonic::async_trait]
impl Auth for AuthApi {
    async fn list_workspaces(
        &self,
        _request: Request<ListWorkspacesRequest>,
    ) -> Result<Response<ListWorkspacesResponse>, Status> {
        Ok(answered(
            &self.app,
            ListWorkspacesResponse {
                workspaces: self.app.list_workspaces(),
            },
        ))
    }

    async fn sign_in(
        &self,
        request: Request<SignInRequest>,
    ) -> Result<Response<SignInResponse>, Status> {
        self.app
            .sign_in(&request.into_inner())
            .map(|answer| answered(&self.app, answer))
            .map_err(Status::from)
    }

    async fn refresh(
        &self,
        request: Request<RefreshRequest>,
    ) -> Result<Response<RefreshResponse>, Status> {
        self.app
            .refresh(&request.into_inner().refresh_token)
            .map(|answer| answered(&self.app, answer))
            .map_err(Status::from)
    }

    async fn sign_out(
        &self,
        request: Request<SignOutRequest>,
    ) -> Result<Response<SignOutResponse>, Status> {
        let caller = caller(&request)?;
        self.app.sign_out(&caller.access_token);
        Ok(answered(&self.app, SignOutResponse {}))
    }
}

struct UsersApi {
    app: App,
}

#[tonic::async_trait]
impl Users for UsersApi {
    async fn get_user(&self, request: Request<GetUserRequest>) -> Result<Response<Member>, Status> {
        let caller = caller(&request)?;
        let id = request.into_inner().user_id;
        self.app
            .with_world(|world| world.member_in(&caller, &id))
            .map(|answer| answered(&self.app, answer))
            .map_err(Status::from)
    }

    async fn list_members(
        &self,
        request: Request<ListMembersRequest>,
    ) -> Result<Response<ListMembersResponse>, Status> {
        let caller = caller(&request)?;
        let members = self
            .app
            .with_world(|world| world.list_members(&caller))
            .map_err(Status::from)?;
        Ok(answered(&self.app, ListMembersResponse { members }))
    }

    async fn set_presence(
        &self,
        request: Request<SetPresenceRequest>,
    ) -> Result<Response<SetPresenceResponse>, Status> {
        let caller = caller(&request)?;
        let stamp = stamp(&request);
        let presence = Presence::try_from(request.into_inner().presence)
            .map_err(|_| Error::InvalidArgument("unknown presence"))
            .map_err(Status::from)?;
        self.app
            .with_world(|world| world.set_presence(&caller.user_id, presence, stamp.as_ref()))
            .map_err(Status::from)?;
        Ok(answered(&self.app, SetPresenceResponse {}))
    }
}

struct ConversationsApi {
    app: App,
}

#[tonic::async_trait]
impl Conversations for ConversationsApi {
    async fn list_conversations(
        &self,
        request: Request<ListConversationsRequest>,
    ) -> Result<Response<ListConversationsResponse>, Status> {
        let caller = caller(&request)?;
        let conversations = self
            .app
            .with_world(|world| world.list_conversations(&caller))
            .map_err(Status::from)?;
        Ok(answered(
            &self.app,
            ListConversationsResponse { conversations },
        ))
    }

    async fn open_direct(
        &self,
        request: Request<OpenDirectRequest>,
    ) -> Result<Response<Conversation>, Status> {
        let caller = caller(&request)?;
        self.app
            .with_world(|world| world.open_direct(&caller, &request.into_inner().user_id))
            .map(|answer| answered(&self.app, answer))
            .map_err(Status::from)
    }

    async fn set_preference(
        &self,
        request: Request<SetPreferenceRequest>,
    ) -> Result<Response<Conversation>, Status> {
        let caller = caller(&request)?;
        let stamp = stamp(&request);
        let request = request.into_inner();
        let preference = Preference::try_from(request.preference)
            .map_err(|_| Error::InvalidArgument("unknown preference"))
            .map_err(Status::from)?;
        self.app
            .with_world(|world| {
                world.set_preference(
                    &caller,
                    &request.conversation_id,
                    preference,
                    request.value,
                    stamp.as_ref(),
                )
            })
            .map(|answer| answered(&self.app, answer))
            .map_err(Status::from)
    }

    async fn mark_read(
        &self,
        request: Request<MarkReadRequest>,
    ) -> Result<Response<MarkReadResponse>, Status> {
        let caller = caller(&request)?;
        let stamp = stamp(&request);
        let request = request.into_inner();
        self.app
            .with_world(|world| {
                world.mark_read(
                    &caller.user_id,
                    &request.conversation_id,
                    &request.thread_root_id,
                    request.up_to_server_sequence_id,
                    stamp.as_ref(),
                )
            })
            .map_err(Status::from)?;
        Ok(answered(&self.app, MarkReadResponse {}))
    }

    async fn leave_conversation(
        &self,
        request: Request<LeaveConversationRequest>,
    ) -> Result<Response<LeaveConversationResponse>, Status> {
        let caller = caller(&request)?;
        self.app
            .with_world(|world| {
                world.leave_conversation(&caller, &request.into_inner().conversation_id)
            })
            .map_err(Status::from)?;
        Ok(answered(&self.app, LeaveConversationResponse {}))
    }
}

struct MessagesApi {
    app: App,
}

#[tonic::async_trait]
impl Messages for MessagesApi {
    async fn send_message(
        &self,
        request: Request<SendMessageRequest>,
    ) -> Result<Response<Message>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        self.app
            .send_message(
                &caller,
                &request.conversation_id,
                &request.thread_root_id,
                &request.client_message_id,
                request.text,
            )
            .map(|answer| answered(&self.app, answer))
            .map_err(Status::from)
    }

    async fn list_messages(
        &self,
        request: Request<ListMessagesRequest>,
    ) -> Result<Response<ListMessagesResponse>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        let page = self
            .app
            .with_world(|world| {
                let limit = usize::try_from(request.limit).unwrap_or(usize::MAX);
                world.list_messages(
                    &caller.user_id,
                    &request.conversation_id,
                    request.before_server_sequence_id,
                    limit,
                )
            })
            .map_err(Status::from)?;
        Ok(answered(
            &self.app,
            ListMessagesResponse {
                messages: page.messages,
                has_more: page.has_older,
            },
        ))
    }

    async fn list_replies(
        &self,
        request: Request<ListRepliesRequest>,
    ) -> Result<Response<ListRepliesResponse>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        let page = self
            .app
            .with_world(|world| {
                let limit = usize::try_from(request.limit).unwrap_or(usize::MAX);
                world.list_replies(
                    &caller.user_id,
                    &request.root_id,
                    request.before_server_sequence_id,
                    limit,
                )
            })
            .map_err(Status::from)?;
        Ok(answered(
            &self.app,
            ListRepliesResponse {
                root: Some(page.root),
                replies: page.replies,
                has_more: page.has_older,
            },
        ))
    }

    async fn edit_message(
        &self,
        request: Request<EditMessageRequest>,
    ) -> Result<Response<Message>, Status> {
        let caller = caller(&request)?;
        let stamp = stamp(&request);
        let request = request.into_inner();
        self.app
            .with_world(|world| {
                world.edit_message(&caller, &request.message_id, request.text, stamp.as_ref())
            })
            .map(|answer| answered(&self.app, answer))
            .map_err(Status::from)
    }

    async fn delete_message(
        &self,
        request: Request<DeleteMessageRequest>,
    ) -> Result<Response<DeleteMessageResponse>, Status> {
        let caller = caller(&request)?;
        let stamp = stamp(&request);
        let request = request.into_inner();
        self.app
            .with_world(|world| world.delete_message(&caller, &request.message_id, stamp.as_ref()))
            .map_err(Status::from)?;
        Ok(answered(&self.app, DeleteMessageResponse {}))
    }

    async fn set_reaction(
        &self,
        request: Request<SetReactionRequest>,
    ) -> Result<Response<SetReactionResponse>, Status> {
        let caller = caller(&request)?;
        let stamp = stamp(&request);
        let request = request.into_inner();
        self.app
            .with_world(|world| {
                world.set_reaction(
                    &caller.user_id,
                    &request.message_id,
                    &request.emoji,
                    request.active,
                    stamp.as_ref(),
                )
            })
            .map_err(Status::from)?;
        Ok(answered(&self.app, SetReactionResponse {}))
    }

    async fn set_typing(
        &self,
        request: Request<SetTypingRequest>,
    ) -> Result<Response<SetTypingResponse>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        // Typing stops by itself at `until`; a call that says it stopped
        // brings that moment forward.
        let until = match request.typing {
            true => now() + TYPING_WINDOW,
            false => 0,
        };
        self.app
            .with_world(|world| {
                world.set_typing(
                    &caller.user_id,
                    &request.conversation_id,
                    &request.thread_root_id,
                    until,
                )
            })
            .map_err(Status::from)?;
        Ok(answered(&self.app, SetTypingResponse {}))
    }
}

const QUEUE: usize = 64;

struct EventsApi {
    app: App,
}

#[tonic::async_trait]
impl Events for EventsApi {
    type StreamEventsStream = EventStream;

    async fn stream_events(
        &self,
        request: Request<StreamEventsRequest>,
    ) -> Result<Response<Self::StreamEventsStream>, Status> {
        let caller = caller(&request)?;
        let after_server_sequence_id = request.into_inner().after_server_sequence_id;
        let Subscription {
            changed,
            start,
            from_snapshot,
            id,
        } = self.app.subscribe(&caller, after_server_sequence_id);
        if !from_snapshot {
            // The replay ends with a mark: a stream that has nothing to
            // replay would otherwise not say so.
            self.app.caught_up(&caller.user_id);
        }
        let (sender, receiver) = mpsc::channel(QUEUE);
        let forwarder = tokio::spawn(forward_events(
            self.app.clone(),
            caller.user_id.clone(),
            start,
            changed,
            sender,
        ));
        // The stream is what is sent, as it is: the generated trait asks for
        // a type of its own, not for a box.
        let stream = EventStream {
            events: ReceiverStream::new(receiver),
            app: self.app.clone(),
            member: caller.user_id,
            id,
            forward_task: forwarder.abort_handle(),
        };
        Ok(Response::new(stream))
    }
}

/// It only waits for something to come; that nobody reads any more is noticed by [`EventStream`].
async fn forward_events(
    app: App,
    member: String,
    mut position: u64,
    mut changed: watch::Receiver<u64>,
    sender: mpsc::Sender<Result<EventEnvelope, Status>>,
) {
    loop {
        let replay = app.events_after(&member, position);
        if replay.lost {
            // Told in the stream itself, so that the client has one way
            // back: start over.
            position = app.resync_required(&member) - 1;
            continue;
        }
        let mut open = true;
        for event in replay.events {
            open = sender.send(Ok((*event).clone())).await.is_ok();
            if !open {
                break;
            }
            position = event.server_sequence_id;
        }
        if !open || changed.changed().await.is_err() {
            break;
        }
    }
}

/// However it ends, the member is away from the keyboard from then on, and nothing is read for it.
struct EventStream {
    events: ReceiverStream<Result<EventEnvelope, Status>>,
    app: App,
    member: String,
    id: u64,
    forward_task: tokio::task::AbortHandle,
}

impl Stream for EventStream {
    type Item = Result<EventEnvelope, Status>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.events).poll_next(cx)
    }
}

impl Drop for EventStream {
    fn drop(&mut self) {
        self.app.stream_closed(&self.member, self.id);
        self.forward_task.abort();
    }
}
