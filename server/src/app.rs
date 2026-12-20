use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::routing::get;
use jiff::Timestamp;
use spider_proto::spider::v1::{
    Message, RefreshResponse, SignInRequest, SignInResponse, Workspace,
};
use tokio::sync::watch;
use tokio::time::sleep;
use tonic_reflection::server::Builder as Reflection;

use crate::auth::{Attempts, AuthContext, AuthLayer, Sessions};
use crate::error::Error;
use crate::grpc;
use crate::mock::{DemoAccount, demo_accounts};
use crate::mock::{
    World, passwords,
    world::{FollowUp, Replay, Subscription, now, workspace_view},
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

/// An answer the server can be told to hold back: so a slow way is made for a client that is to go on meanwhile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Message,
    Workspaces,
    SignOut,
}

pub struct State {
    world: Mutex<World>,
    sessions: Arc<Sessions>,
    attempts: Attempts,
    /// The kinds of answer that wait before they go.
    answers_held: watch::Sender<Vec<Held>>,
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
                answers_held: watch::channel(Vec::new()).0,
            }),
        }
    }

    pub fn demo_accounts(&self) -> Vec<DemoAccount> {
        demo_accounts()
    }

    pub fn list_workspaces(&self) -> Vec<Workspace> {
        self.state.with_world(|world| world.list_workspaces())
    }

    pub fn with_world<T>(&self, call: impl FnOnce(&mut World) -> T) -> T {
        self.state.with_world(call)
    }

    /// From now on this kind of answer waits until it is let go. The world is
    /// not held meanwhile: what others do goes on.
    pub fn hold(&self, answer: Held) {
        self.state.answers_held.send_if_modified(|held| {
            if held.contains(&answer) {
                return false;
            }
            held.push(answer);
            true
        });
    }

    pub fn release(&self, answer: Held) {
        self.state.answers_held.send_if_modified(|held| {
            let was = held.contains(&answer);
            held.retain(|one| *one != answer);
            was
        });
    }

    pub(crate) async fn until_released(&self, answer: Held) {
        let mut held = self.state.answers_held.subscribe();
        while held.borrow_and_update().contains(&answer) {
            if held.changed().await.is_err() {
                return;
            }
        }
    }

    pub fn sign_in(&self, request: &SignInRequest) -> Result<SignInResponse, Error> {
        let email = request.email.trim().to_ascii_lowercase();
        if !is_email(&email) {
            return Err(Error::InvalidEmail(request.email.clone()));
        }
        let unknown = || Error::UnknownWorkspace(request.workspace_id.clone());
        let workspace = self
            .state
            .with_world(|world| world.workspace(&request.workspace_id).map(workspace_view))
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
            self.state.attempts.record_failure(&email);
            return Err(Error::InvalidCredentials);
        };
        self.state.attempts.clear_failures(&email);
        // The password may be right and the workspace still not theirs: that
        // is told only to whoever got the password right.
        let in_workspace = self.state.with_world(|world| {
            world.mark_as_human(&member.id);
            world.is_member(&workspace.id, &member.id)
        });
        if !in_workspace {
            return Err(Error::NotMember {
                email,
                workspace: workspace.name.clone(),
            });
        }
        let tokens = self.state.sessions.start_session(&member.id, &workspace.id);
        Ok(SignInResponse {
            access_expires_at_ms: expires_at_ms(self.state.sessions.access_ttl()),
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
            user: Some(member),
            workspace: Some(workspace),
        })
    }

    pub fn refresh(&self, refresh_token: &str) -> Result<RefreshResponse, Error> {
        let tokens = self
            .state
            .sessions
            .refresh(refresh_token)
            .map_err(|_| Error::InvalidRefreshToken)?;
        Ok(RefreshResponse {
            access_expires_at_ms: expires_at_ms(self.state.sessions.access_ttl()),
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
        })
    }

    pub fn sign_out(&self, access_token: &str) {
        self.state.sessions.sign_out(access_token);
    }

    /// …and sets the members who are not at the keyboard playing.
    pub fn send_message(
        &self,
        caller: &AuthContext,
        conversation_id: &str,
        thread_root_id: &str,
        client_message_id: &str,
        text: String,
    ) -> Result<Message, Error> {
        let sent = self.state.with_world(|world| {
            world.send(
                caller,
                conversation_id,
                thread_root_id,
                client_message_id,
                text,
            )
        })?;
        perform_follow_ups(self.state.clone(), sent.follow_ups);
        Ok(sent.message)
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
    pub fn events_after(&self, member: &str, position: u64) -> Replay {
        self.state
            .with_world(|world| world.events_after(member, position))
    }

    /// Tells `member` they are too far behind to catch up by replay; gives the position told.
    pub fn resync_required(&self, member: &str) -> u64 {
        self.state.with_world(|world| world.resync_required(member))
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

fn expires_at_ms(ttl: Duration) -> i64 {
    (Timestamp::now() + ttl).as_millisecond()
}

const READ_AFTER: Duration = Duration::from_millis(2500);
/// Whoever answers starts typing this long after the message, and answers `ANSWER_AFTER` after it.
const TYPING_AFTER: Duration = Duration::from_millis(1000);
const ANSWER_AFTER: Duration = Duration::from_millis(4000);

fn perform_follow_ups(state: Arc<State>, follow_ups: Vec<FollowUp>) {
    for follow_up in follow_ups {
        let state = state.clone();
        tokio::spawn(async move { perform_follow_up(state, follow_up).await });
    }
}

async fn perform_follow_up(state: Arc<State>, follow_up: FollowUp) {
    // Whoever answers types first, and stops the moment the answer lands.
    if let Some(answer) = &follow_up.answer {
        sleep(TYPING_AFTER).await;
        let thread = answer.thread_root_id.clone().unwrap_or_default();
        let until = (Timestamp::now() + (ANSWER_AFTER - TYPING_AFTER)).as_millisecond();
        let _ = state.with_world(|world| {
            world.set_typing(&follow_up.member, &follow_up.conversation, &thread, until)
        });
        sleep(READ_AFTER - TYPING_AFTER).await;
    } else {
        sleep(READ_AFTER).await;
    }
    let _ = state.with_world(|world| {
        world.mark_read(
            &follow_up.member,
            &follow_up.conversation,
            &follow_up.thread_root_id,
            follow_up.up_to_seq,
        )
    });
    let Some(answer) = follow_up.answer else {
        return;
    };
    sleep(ANSWER_AFTER - READ_AFTER).await;
    let thread = answer.thread_root_id.unwrap_or_default();
    let Ok(follow_ups) = state.with_world(|world| {
        world.answer(
            &follow_up.member,
            &follow_up.conversation,
            &thread,
            answer.text,
        )
    }) else {
        return;
    };
    perform_follow_ups(state, follow_ups);
}
