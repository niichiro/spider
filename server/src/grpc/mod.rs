//! The gRPC services of `spider.v1`.

pub mod auth;
pub mod conversations;
pub mod events;
pub mod messages;
pub mod users;

use spider_proto::spider::v1::{
    auth_server::AuthServer, conversations_server::ConversationsServer,
    events_server::EventsServer, messages_server::MessagesServer, users_server::UsersServer,
};
use tonic::service::RoutesBuilder;
use tonic::{Request, Status};

use crate::App;
use crate::auth::{AuthContext, require};

/// Every service, over the same app.
pub fn services(app: &App) -> RoutesBuilder {
    let mut routes = RoutesBuilder::default();
    routes
        .add_service(AuthServer::new(auth::AuthApi { app: app.clone() }))
        .add_service(UsersServer::new(users::UsersApi { app: app.clone() }))
        .add_service(ConversationsServer::new(conversations::ConversationsApi {
            app: app.clone(),
        }))
        .add_service(MessagesServer::new(messages::MessagesApi {
            app: app.clone(),
        }))
        .add_service(EventsServer::new(events::EventsApi { app: app.clone() }));
    routes
}

/// Who makes the call; a call without a live session does not get further.
pub(super) fn caller<T>(request: &Request<T>) -> Result<AuthContext, Status> {
    require(request).cloned().map_err(Status::from)
}
