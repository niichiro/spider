//! The `Messages` service.

use spider_proto::spider::v1::{
    DeleteMessageRequest, DeleteMessageResponse, EditMessageRequest, ListMessagesRequest,
    ListMessagesResponse, ListRepliesRequest, ListRepliesResponse, Message, SendMessageRequest,
    SetReactionRequest, SetReactionResponse, SetTypingRequest, SetTypingResponse,
    messages_server::Messages,
};
use tonic::{Request, Response, Status};

use super::caller;
use crate::App;
use crate::mock::world::{TYPING_WINDOW, now};

pub struct MessagesApi {
    pub(super) app: App,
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
            .post(
                &caller,
                &request.conversation_id,
                &request.thread_root_id,
                &request.client_message_id,
                request.text,
            )
            .map(Response::new)
            .map_err(Status::from)
    }

    async fn list_messages(
        &self,
        request: Request<ListMessagesRequest>,
    ) -> Result<Response<ListMessagesResponse>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        let (messages, has_more) = self
            .app
            .with_world(|world| {
                let limit = usize::try_from(request.limit).unwrap_or(usize::MAX);
                world.list_messages(
                    &caller.user_id,
                    &request.conversation_id,
                    request.before_seq,
                    limit,
                )
            })
            .map_err(Status::from)?;
        Ok(Response::new(ListMessagesResponse { messages, has_more }))
    }

    async fn list_replies(
        &self,
        request: Request<ListRepliesRequest>,
    ) -> Result<Response<ListRepliesResponse>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        let (root, replies, has_more) = self
            .app
            .with_world(|world| {
                let limit = usize::try_from(request.limit).unwrap_or(usize::MAX);
                world.list_replies(&caller.user_id, &request.root_id, request.before_seq, limit)
            })
            .map_err(Status::from)?;
        Ok(Response::new(ListRepliesResponse {
            root: Some(root),
            replies,
            has_more,
        }))
    }

    async fn edit_message(
        &self,
        request: Request<EditMessageRequest>,
    ) -> Result<Response<Message>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        self.app
            .with_world(|world| world.edit_message(&caller, &request.message_id, request.text))
            .map(Response::new)
            .map_err(Status::from)
    }

    async fn delete_message(
        &self,
        request: Request<DeleteMessageRequest>,
    ) -> Result<Response<DeleteMessageResponse>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        self.app
            .with_world(|world| world.delete_message(&caller, &request.message_id))
            .map_err(Status::from)?;
        Ok(Response::new(DeleteMessageResponse {}))
    }

    async fn set_reaction(
        &self,
        request: Request<SetReactionRequest>,
    ) -> Result<Response<SetReactionResponse>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        self.app
            .with_world(|world| {
                world.set_reaction(
                    &caller.user_id,
                    &request.message_id,
                    &request.emoji,
                    request.active,
                )
            })
            .map_err(Status::from)?;
        Ok(Response::new(SetReactionResponse {}))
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
                world.typing(
                    &caller.user_id,
                    &request.conversation_id,
                    &request.thread_root_id,
                    until,
                )
            })
            .map_err(Status::from)?;
        Ok(Response::new(SetTypingResponse {}))
    }
}
