//! The `Conversations` service.

use spider_proto::spider::v1::{
    Conversation, LeaveConversationRequest, LeaveConversationResponse, ListConversationsRequest,
    ListConversationsResponse, MarkReadRequest, MarkReadResponse, OpenDirectRequest, Preference,
    SetPreferenceRequest, conversations_server::Conversations,
};
use tonic::{Request, Response, Status};

use super::caller;
use crate::{App, error::Error};

pub struct ConversationsApi {
    pub(super) app: App,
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
        Ok(Response::new(ListConversationsResponse { conversations }))
    }

    async fn open_direct(
        &self,
        request: Request<OpenDirectRequest>,
    ) -> Result<Response<Conversation>, Status> {
        let caller = caller(&request)?;
        self.app
            .with_world(|world| world.open_direct(&caller, &request.into_inner().user_id))
            .map(Response::new)
            .map_err(Status::from)
    }

    async fn set_preference(
        &self,
        request: Request<SetPreferenceRequest>,
    ) -> Result<Response<Conversation>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        let preference = Preference::try_from(request.preference)
            .map_err(|_| Error::InvalidArgument("unknown preference"))
            .map_err(Status::from)?;
        self.app
            .with_world(|world| {
                world.set_preference(&caller, &request.conversation_id, preference, request.value)
            })
            .map(Response::new)
            .map_err(Status::from)
    }

    async fn mark_read(
        &self,
        request: Request<MarkReadRequest>,
    ) -> Result<Response<MarkReadResponse>, Status> {
        let caller = caller(&request)?;
        let request = request.into_inner();
        self.app
            .with_world(|world| {
                world.mark_read(
                    &caller.user_id,
                    &request.conversation_id,
                    &request.thread_root_id,
                    request.up_to_seq,
                )
            })
            .map_err(Status::from)?;
        Ok(Response::new(MarkReadResponse {}))
    }

    async fn leave_conversation(
        &self,
        request: Request<LeaveConversationRequest>,
    ) -> Result<Response<LeaveConversationResponse>, Status> {
        let caller = caller(&request)?;
        self.app
            .with_world(|world| world.leave(&caller, &request.into_inner().conversation_id))
            .map_err(Status::from)?;
        Ok(Response::new(LeaveConversationResponse {}))
    }
}
