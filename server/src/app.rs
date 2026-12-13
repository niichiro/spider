use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::routing::get;
use jiff::Timestamp;
use spider_proto::spider::v1::{
    EventEnvelope, Message, RefreshResponse, SignInRequest, SignInResponse, Workspace,
};
use tokio::time::sleep;
use tonic_reflection::server::Builder as Reflection;

use crate::auth::{Attempts, AuthContext, AuthLayer, Sessions};
use crate::error::Error;
use crate::grpc;
use crate::mock::demo_accounts;
use crate::mock::{
    World, passwords,
    world::{Play, Subscription, now, space_view},
};

pub const DEFAULT_ADDR: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 50051);

#[derive(Clone, Debug)]
pub struct Config {
    pub addr: SocketAddr,
    pub access_ttl: Duration,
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

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("the API could not be prepared for reflection: {0}")]
    Reflection(#[from] tonic_reflection::server::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(transparent)]
    Build(#[from] BuildError),
    #[error("the address could not be served: {0}")]
    Serve(#[from] io::Error),
}

pub struct State {
    world: Mutex<World>,
    sessions: Arc<Sessions>,
    attempts: Attempts,
}

impl State {
    /// The lock is held only for the call, and nothing in it waits.
    pub fn with_world<T>(&self, call: impl FnOnce(&mut World) -> T) -> T {
        let mut world = self.world.lock().unwrap_or_else(PoisonError::into_inner);
        call(&mut world)
    }
}

#[derive(Clone)]
pub struct App {
    state: Arc<State>,
}

impl App {
    pub fn new(config: &Config) -> Self {
        Self {
            state: Arc::new(State {
                world: Mutex::new(World::seeded(now())),
                sessions: Arc::new(Sessions::new(config.access_ttl, config.refresh_ttl)),
                attempts: Attempts::default(),
            }),
        }
    }

    pub fn demo_accounts(&self) -> Vec<(String, String)> {
        demo_accounts()
    }

    pub fn list_workspaces(&self) -> Vec<Workspace> {
        self.state.with_world(|world| world.list_workspaces())
    }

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
            .with_world(|world| world.space(&request.workspace_id).map(space_view))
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
            access_expires_at_ms: dies_in(self.state.sessions.access_ttl()),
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
            access_expires_at_ms: dies_in(self.state.sessions.access_ttl()),
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
        })
    }

    pub fn sign_out(&self, access_token: &str) {
        self.state.sessions.sign_out(access_token);
    }

    /// …and sets the members who are not at the keyboard playing.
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
        perform(self.state.clone(), plays);
        Ok(message)
    }

    pub fn subscribe(&self, caller: &AuthContext, after_seq: u64) -> Subscription {
        self.state
            .with_world(|world| world.subscribe(caller, after_seq))
    }

    /// Ends the replay in `member`'s stream with a mark.
    pub fn caught_up(&self, member: &str) -> u64 {
        self.state.with_world(|world| world.caught_up(member))
    }

    /// …and whether some of it was lost.
    pub fn events_after(&self, member: &str, position: u64) -> (Vec<Arc<EventEnvelope>>, bool) {
        self.state
            .with_world(|world| world.events_after(member, position))
    }

    /// Tells `member` they are too far behind to catch up by replay; gives the position told.
    pub fn resync(&self, member: &str) -> u64 {
        self.state.with_world(|world| world.resync(member))
    }

    pub fn stream_closed(&self, member: &str, stream: u64) {
        self.state
            .with_world(|world| world.stream_closed(member, stream));
    }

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

pub fn build(config: &Config) -> Result<(App, Router), BuildError> {
    let app = App::new(config);
    let router = app.clone().router()?;
    Ok((app, router))
}

pub async fn serve(config: Config) -> Result<(), StartError> {
    let (_app, router) = build(&config)?;
    let listener = tokio::net::TcpListener::bind(config.addr).await?;
    axum::serve(listener, router.into_make_service())
        .await
        .map_err(StartError::Serve)
}

/// On a free port of this process; for tests and tools.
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

fn dies_in(ttl: Duration) -> i64 {
    (Timestamp::now() + ttl).as_millisecond()
}

const READ_AFTER: Duration = Duration::from_millis(2500);
/// Whoever answers starts typing this long after the message, and answers `ANSWER_AFTER` after it.
const TYPING_AFTER: Duration = Duration::from_millis(1000);
const ANSWER_AFTER: Duration = Duration::from_millis(4000);

fn perform(state: Arc<State>, plays: Vec<Play>) {
    for play in plays {
        let state = state.clone();
        tokio::spawn(async move { play_out(state, play).await });
    }
}

async fn play_out(state: Arc<State>, play: Play) {
    // Whoever answers types first, and stops the moment the answer lands.
    if let Some(answer) = &play.answer {
        sleep(TYPING_AFTER).await;
        let thread = answer.thread_root_id.clone().unwrap_or_default();
        let until = (Timestamp::now() + (ANSWER_AFTER - TYPING_AFTER)).as_millisecond();
        let _ = state.with_world(|world| world.typing(&play.member, &play.chat, &thread, until));
        sleep(READ_AFTER - TYPING_AFTER).await;
    } else {
        sleep(READ_AFTER).await;
    }
    let _ = state.with_world(|world| {
        world.mark_read(
            &play.member,
            &play.chat,
            &play.thread_root_id,
            play.up_to_seq,
        )
    });
    let Some(answer) = play.answer else {
        return;
    };
    sleep(ANSWER_AFTER - READ_AFTER).await;
    let thread = answer.thread_root_id.unwrap_or_default();
    let Ok(plays) =
        state.with_world(|world| world.answer(&play.member, &play.chat, &thread, answer.text))
    else {
        return;
    };
    perform(state, plays);
}
