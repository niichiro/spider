//! The Spider server: the `spider.v1` API over gRPC, with plain HTTP beside
//! it on the same port. The state lives in memory.

pub mod auth;
pub mod error;
pub mod grpc;
pub mod mock;

use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::routing::get;
use spider_proto::spider::v1::{
    EventEnvelope, Message, RefreshResponse, SignInRequest, SignInResponse, Workspace,
};
use tonic_reflection::server::Builder as Reflection;

use auth::{Attempts, AuthContext, AuthLayer, Sessions};
use error::Error;
use mock::{World, actors, passwords, world::Subscription};

/// Where the server listens unless told otherwise.
pub const DEFAULT_ADDR: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 50051);

/// How the server is run.
#[derive(Clone, Debug)]
pub struct Config {
    pub addr: SocketAddr,
    /// How long an access token opens the calls.
    pub access_ttl: Duration,
    /// How long a session can be kept alive by refreshing it.
    pub refresh_ttl: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            addr: DEFAULT_ADDR,
            access_ttl: Duration::from_secs(60 * 60),
            refresh_ttl: Duration::from_secs(30 * 24 * 60 * 60),
        }
    }
}

/// Why the server could not be put together.
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("the API could not be prepared for reflection: {0}")]
    Reflection(#[from] tonic_reflection::server::Error),
}

/// Why the server could not be started.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(transparent)]
    Build(#[from] BuildError),
    #[error("the address could not be served: {0}")]
    Serve(#[from] io::Error),
}

/// The server's state: the world behind one lock, and who is signed in.
pub struct State {
    world: Mutex<World>,
    sessions: Arc<Sessions>,
    attempts: Attempts,
}

impl State {
    /// Runs a call against the world. The lock is held only for the call, and
    /// nothing in it waits.
    pub fn with_world<T>(&self, call: impl FnOnce(&mut World) -> T) -> T {
        let mut world = self.world.lock().unwrap_or_else(PoisonError::into_inner);
        call(&mut world)
    }
}

/// The server as the services reach it.
#[derive(Clone)]
pub struct App {
    state: Arc<State>,
}

impl App {
    pub fn new(config: &Config) -> Self {
        Self {
            state: Arc::new(State {
                world: Mutex::new(World::seeded(mock::world::now())),
                sessions: Arc::new(Sessions::new(config.access_ttl, config.refresh_ttl)),
                attempts: Attempts::default(),
            }),
        }
    }

    /// The addresses that can sign in, with what they sign in with.
    pub fn demo_accounts(&self) -> Vec<(String, String)> {
        mock::demo_accounts()
    }

    pub fn list_workspaces(&self) -> Vec<Workspace> {
        self.state.with_world(|world| world.list_workspaces())
    }

    /// Runs a call against the world.
    pub fn with_world<T>(&self, call: impl FnOnce(&mut World) -> T) -> T {
        self.state.with_world(call)
    }

    pub fn sign_in(&self, request: &SignInRequest) -> Result<SignInResponse, Error> {
        let email = request.email.trim().to_ascii_lowercase();
        if !is_email(&email) {
            return Err(Error::InvalidEmail(request.email.clone()));
        }
        let unknown = || Error::UnknownWorkspace(request.workspace_id.clone());
        let space = self
            .state
            .with_world(|world| {
                world
                    .space(&request.workspace_id)
                    .map(mock::world::space_view)
            })
            .ok_or_else(unknown)?;
        // Counted before the password is checked, so that nobody can try
        // forever.
        if self.state.attempts.blocked(&email) {
            return Err(Error::TooManyAttempts);
        }
        // An address that is not known goes through the same slow check, so
        // that the time does not give it away.
        let account = self
            .state
            .with_world(|world| world.member_by_email(&email).cloned());
        let Some(member) = account.filter(|_| passwords().check(&email, &request.password)) else {
            self.state.attempts.record(&email);
            return Err(Error::InvalidCredentials);
        };
        self.state.attempts.forgive(&email);
        // The password may be right and the workspace still not theirs: that
        // is told only to whoever got the password right.
        let in_workspace = self.state.with_world(|world| {
            world.humanize(&member.id);
            world.in_space(&space.id, &member.id)
        });
        if !in_workspace {
            return Err(Error::NotMember {
                email,
                workspace: space.name.clone(),
            });
        }
        let tokens = self.state.sessions.open(&member.id, &space.id);
        Ok(SignInResponse {
            access_expires_at_ms: now_ms() + millis(self.state.sessions.access_ttl()),
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
            user: Some(member),
            workspace: Some(space),
        })
    }

    pub fn refresh(&self, refresh_token: &str) -> Result<RefreshResponse, Error> {
        let tokens = self
            .state
            .sessions
            .refresh(refresh_token)
            .map_err(|_| Error::InvalidRefreshToken)?;
        Ok(RefreshResponse {
            access_expires_at_ms: now_ms() + millis(self.state.sessions.access_ttl()),
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
        })
    }

    /// Ends the session the token belongs to.
    pub fn sign_out(&self, access_token: &str) {
        self.state.sessions.sign_out(access_token);
    }

    /// Posts a message for the caller, and sets the members who are not at
    /// the keyboard playing.
    pub fn post(
        &self,
        caller: &AuthContext,
        chat_id: &str,
        thread_root_id: &str,
        client_message_id: &str,
        text: String,
    ) -> Result<Message, Error> {
        let (message, plays) = self.state.with_world(|world| {
            world.send(caller, chat_id, thread_root_id, client_message_id, text)
        })?;
        actors::perform(self.state.clone(), plays);
        Ok(message)
    }

    /// Starts streaming the caller's events; see [`World::subscribe`].
    pub fn subscribe(&self, caller: &AuthContext, after_seq: u64) -> Subscription {
        self.state
            .with_world(|world| world.subscribe(caller, after_seq))
    }

    /// Ends the replay in `member`'s stream with a mark; gives its position.
    pub fn caught_up(&self, member: &str) -> u64 {
        self.state.with_world(|world| world.caught_up(member))
    }

    /// What came after `position` in `member`'s log, and whether some was lost.
    pub fn events_after(&self, member: &str, position: u64) -> (Vec<Arc<EventEnvelope>>, bool) {
        self.state
            .with_world(|world| world.events_after(member, position))
    }

    /// Tells `member` in their stream that they are too far behind to catch up
    /// by replay; gives the position it was told at.
    pub fn resync(&self, member: &str) -> u64 {
        self.state.with_world(|world| world.resync(member))
    }

    /// Notes that the stream of `member` ended; see [`World::stream_closed`].
    pub fn stream_closed(&self, member: &str, stream: u64) {
        self.state
            .with_world(|world| world.stream_closed(member, stream));
    }

    /// The whole server: HTTP routes and gRPC services on one port.
    pub fn router(self) -> Result<Router, BuildError> {
        let reflection = Reflection::configure()
            .register_encoded_file_descriptor_set(spider_proto::FILE_DESCRIPTOR_SET)
            .build_v1()?;
        let mut grpc = grpc::services(&self);
        grpc.add_service(reflection);
        let grpc = grpc.routes().prepare().into_axum_router();
        Ok(Router::new()
            .route("/healthz", get(|| async { "ok" }))
            .route("/readyz", get(|| async { "ready" }))
            .route("/v1/version", get(|| async { env!("CARGO_PKG_VERSION") }))
            .merge(grpc)
            .layer(AuthLayer::new(self.state.sessions.clone())))
    }
}

/// Builds the server as it is run.
pub fn build(config: &Config) -> Result<(App, Router), BuildError> {
    let app = App::new(config);
    let router = app.clone().router()?;
    Ok((app, router))
}

/// Serves the app on the configured address until the process is stopped.
pub async fn serve(config: Config) -> Result<(), StartError> {
    let (_app, router) = build(&config)?;
    let listener = tokio::net::TcpListener::bind(config.addr).await?;
    axum::serve(listener, router.into_make_service())
        .await
        .map_err(StartError::Serve)
}

/// Serves the app on a free port of this process, in the background; gives
/// the address and the app, for tests and tools.
pub async fn start_in_background(config: Config) -> Result<(SocketAddr, App), StartError> {
    let (app, router) = build(&config)?;
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, router.into_make_service()).await {
            tracing::error!(%error, "the server stopped");
        }
    });
    Ok((addr, app))
}

/// Whether the text looks like an address: something, an `@`, a host with a
/// dot in it.
fn is_email(text: &str) -> bool {
    let mut parts = text.splitn(2, '@');
    let local = parts.next().unwrap_or_default();
    let host = parts.next().unwrap_or_default();
    !local.is_empty()
        && host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && !text.chars().any(char::is_whitespace)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn millis(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}
