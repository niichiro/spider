//! The `Auth` service.

use spider_proto::spider::v1::{
    ListWorkspacesRequest, ListWorkspacesResponse, RefreshRequest, RefreshResponse, SignInRequest,
    SignInResponse, SignOutRequest, SignOutResponse, auth_server::Auth,
};
use tonic::{Request, Response, Status};

use super::caller;
use crate::App;

pub struct AuthApi {
    pub(super) app: App,
}

#[tonic::async_trait]
impl Auth for AuthApi {
    async fn list_workspaces(
        &self,
        _request: Request<ListWorkspacesRequest>,
    ) -> Result<Response<ListWorkspacesResponse>, Status> {
        Ok(Response::new(ListWorkspacesResponse {
            workspaces: self.app.list_workspaces(),
        }))
    }

    async fn sign_in(
        &self,
        request: Request<SignInRequest>,
    ) -> Result<Response<SignInResponse>, Status> {
        self.app
            .sign_in(&request.into_inner())
            .map(Response::new)
            .map_err(Status::from)
    }

    async fn refresh(
        &self,
        request: Request<RefreshRequest>,
    ) -> Result<Response<RefreshResponse>, Status> {
        self.app
            .refresh(&request.into_inner().refresh_token)
            .map(Response::new)
            .map_err(Status::from)
    }

    async fn sign_out(
        &self,
        request: Request<SignOutRequest>,
    ) -> Result<Response<SignOutResponse>, Status> {
        let caller = caller(&request)?;
        self.app.sign_out(&caller.access_token);
        Ok(Response::new(SignOutResponse {}))
    }
}
