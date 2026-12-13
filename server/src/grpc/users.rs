//! The `Users` service.

use spider_proto::spider::v1::{
    GetUserRequest, ListMembersRequest, ListMembersResponse, Member, Presence, SetPresenceRequest,
    SetPresenceResponse, users_server::Users,
};
use tonic::{Request, Response, Status};

use super::caller;
use crate::{App, error::Error};

pub struct UsersApi {
    pub(super) app: App,
}

#[tonic::async_trait]
impl Users for UsersApi {
    async fn get_user(&self, request: Request<GetUserRequest>) -> Result<Response<Member>, Status> {
        let caller = caller(&request)?;
        let id = request.into_inner().user_id;
        self.app
            .with_world(|world| world.get_member(&caller, &id))
            .map(Response::new)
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
        Ok(Response::new(ListMembersResponse { members }))
    }

    async fn set_presence(
        &self,
        request: Request<SetPresenceRequest>,
    ) -> Result<Response<SetPresenceResponse>, Status> {
        let caller = caller(&request)?;
        let presence = Presence::try_from(request.into_inner().presence)
            .map_err(|_| Error::InvalidArgument("unknown presence"))
            .map_err(Status::from)?;
        self.app
            .with_world(|world| world.set_presence(&caller.user_id, presence))
            .map_err(Status::from)?;
        Ok(Response::new(SetPresenceResponse {}))
    }
}
