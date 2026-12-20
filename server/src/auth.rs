use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use argon2::password_hash::Error as HashError;
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use axum::http::{Request, header::AUTHORIZATION};
use tokio::time::Instant;
use tower::{Layer, Service};
use uuid::Uuid;

use crate::error::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthContext {
    pub user_id: String,
    pub workspace_id: String,
    pub access_token: String,
}

/// What the client stamps every request with: the run of the program that
/// sends it, and where the request stands among the ones it sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestStamp {
    pub session_id: Uuid,
    pub client_sequence_id: u64,
}

/// What the client stamped a request with, when it did.
pub fn stamp<T>(request: &tonic::Request<T>) -> Option<RequestStamp> {
    request.extensions().get::<RequestStamp>().cloned()
}

/// The numbers that came from each run of the program: a number that never
/// comes is worth a line in the log.
#[derive(Default)]
struct Numbers {
    highest: Mutex<HashMap<Uuid, u64>>,
}

impl Numbers {
    /// Notes the request; says how many of its numbers were skipped before it.
    fn came(&self, stamp: &RequestStamp) -> u64 {
        let mut highest = self.highest.lock().unwrap_or_else(PoisonError::into_inner);
        let known = highest.entry(stamp.session_id).or_default();
        let skipped = stamp
            .client_sequence_id
            .saturating_sub(known.saturating_add(1));
        *known = (*known).max(stamp.client_sequence_id);
        skipped
    }
}

/// The stamp of the request, when the client put a whole one on it.
fn stamp_of<B>(request: &Request<B>) -> Option<RequestStamp> {
    let said = |name: &str| request.headers().get(name)?.to_str().ok();
    Some(RequestStamp {
        session_id: Uuid::parse_str(said("client-session-id")?).ok()?,
        client_sequence_id: said("client-sequence-id")?.parse().ok()?,
    })
}

pub const ATTEMPT_WINDOW: Duration = Duration::from_secs(15 * 60);
pub const ATTEMPT_LIMIT: usize = 5;

#[derive(Default)]
struct Failures {
    by_address: HashMap<String, Vec<Instant>>,
}

#[derive(Default)]
pub struct Attempts {
    failures: Mutex<Failures>,
}

impl Attempts {
    pub fn blocked(&self, address: &str) -> bool {
        self.recent_failures(address).len() >= ATTEMPT_LIMIT
    }

    pub fn record_failure(&self, address: &str) {
        self.lock()
            .by_address
            .entry(address.to_owned())
            .or_default()
            .push(Instant::now());
    }

    pub fn clear_failures(&self, address: &str) {
        self.lock().by_address.remove(address);
    }

    fn recent_failures(&self, address: &str) -> Vec<Instant> {
        let since = Instant::now() - ATTEMPT_WINDOW;
        self.lock()
            .by_address
            .get(address)
            .map(|failures| failures.iter().copied().filter(|at| *at > since).collect())
            .unwrap_or_default()
    }

    fn lock(&self) -> MutexGuard<'_, Failures> {
        self.failures.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone)]
pub struct AuthLayer {
    sessions: Arc<Sessions>,
    numbers: Arc<Numbers>,
}

impl AuthLayer {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self {
            sessions,
            numbers: Arc::default(),
        }
    }
}

impl<S> Layer<S> for AuthLayer {
    type Service = AuthService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        AuthService {
            inner,
            sessions: self.sessions.clone(),
            numbers: self.numbers.clone(),
        }
    }
}

#[derive(Clone)]
pub struct AuthService<S> {
    inner: S,
    sessions: Arc<Sessions>,
    numbers: Arc<Numbers>,
}

impl<S, B> Service<Request<B>> for AuthService<S>
where
    S: Service<Request<B>>,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = S::Future;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, mut request: Request<B>) -> Self::Future {
        if let Some(context) =
            bearer_token(&request).and_then(|token| self.sessions.authenticate(token))
        {
            request.extensions_mut().insert(context);
        }
        if let Some(stamp) = stamp_of(&request) {
            let call = request.uri().path().to_owned();
            let skipped = self.numbers.came(&stamp);
            tracing::debug!(
                call,
                session_id = %stamp.session_id,
                client_sequence_id = stamp.client_sequence_id,
                skipped,
                "a stamped call came"
            );
            if skipped > 0 {
                tracing::info!(
                    call,
                    session_id = %stamp.session_id,
                    client_sequence_id = stamp.client_sequence_id,
                    "calls are missing before this one"
                );
            }
            request.extensions_mut().insert(stamp);
        }
        self.inner.call(request)
    }
}

pub fn require_auth<T>(request: &tonic::Request<T>) -> Result<&AuthContext, Error> {
    request
        .extensions()
        .get::<AuthContext>()
        .ok_or(Error::Unauthenticated)
}

fn bearer_token<B>(request: &Request<B>) -> Option<&str> {
    request
        .headers()
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

const SALT_BYTES: usize = 16;

#[derive(Clone, Debug)]
pub struct PasswordHash(String);

impl PasswordHash {
    pub fn new(password: &str) -> Result<Self, HashError> {
        let mut salt = [0u8; SALT_BYTES];
        rand::fill(&mut salt);
        let hash = Argon2::default()
            .hash_password_with_salt(password.as_bytes(), &salt)?
            .to_string();
        Ok(Self(hash))
    }

    pub fn verify(&self, password: &str) -> bool {
        Argon2::default()
            .verify_password(password.as_bytes(), self.0.as_str())
            .is_ok()
    }
}

#[derive(Debug, Default)]
pub struct Passwords {
    hashes: Vec<(String, PasswordHash)>,
    /// What an unknown address is checked against.
    dummy_hash: Option<PasswordHash>,
}

impl Passwords {
    /// Gives `password` to every address.
    pub fn same_password(addresses: impl IntoIterator<Item = String>, password: &str) -> Self {
        let hash = PasswordHash::new(password).expect("argon2id with a random salt never fails");
        Self {
            hashes: addresses
                .into_iter()
                .map(|address| (address, hash.clone()))
                .collect(),
            dummy_hash: Some(hash),
        }
    }

    pub fn check(&self, address: &str, password: &str) -> bool {
        match self.hashes.iter().find(|(known, _)| known == address) {
            Some((_, hash)) => hash.verify(password),
            None => {
                let dummy = self
                    .dummy_hash
                    .as_ref()
                    .expect("the dummy hash is set beside the hashes");
                // Verified for the time it takes, and for nothing else.
                let _ = dummy.verify(password);
                false
            }
        }
    }
}

const TOKEN_BYTES: usize = 32;
const ACCESS_PREFIX: &str = "sat_";
const REFRESH_PREFIX: &str = "srt_";
const SESSION_PREFIX: &str = "ses_";

/// Opaque: the client keeps them and shows them, and never reads them.
pub struct Tokens {
    pub access_token: String,
    pub access_expires_at: Instant,
    pub refresh_token: String,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum RefreshError {
    #[error("unknown or expired refresh token")]
    Unknown,
    #[error("a used refresh token came back; its session was ended")]
    Reused,
}

#[derive(Clone)]
struct Session {
    user_id: String,
    workspace_id: String,
}

struct Access {
    session: String,
    expires: Instant,
}

#[derive(Default)]
struct Store {
    sessions: HashMap<String, Session>,
    access: HashMap<String, Access>,
    /// The refresh tokens that can still be traded in.
    refresh: HashMap<String, Access>,
    /// Traded-in refresh tokens → the session they belonged to.
    used: HashMap<String, String>,
}

pub struct Sessions {
    access_ttl: Duration,
    refresh_ttl: Duration,
    store: Mutex<Store>,
}

impl Sessions {
    pub fn new(access_ttl: Duration, refresh_ttl: Duration) -> Self {
        Self {
            access_ttl,
            refresh_ttl,
            store: Mutex::new(Store::default()),
        }
    }

    pub fn access_ttl(&self) -> Duration {
        self.access_ttl
    }

    fn lock(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn start_session(&self, user_id: &str, workspace_id: &str) -> Tokens {
        let session_id = new_token(SESSION_PREFIX);
        let session = Session {
            user_id: user_id.to_owned(),
            workspace_id: workspace_id.to_owned(),
        };
        let mut store = self.lock();
        store.sessions.insert(session_id.clone(), session);
        Self::issue(&mut store, &session_id, self.access_ttl, self.refresh_ttl)
    }

    pub fn authenticate(&self, token: &str) -> Option<AuthContext> {
        let store = self.lock();
        let access = store.access.get(token)?;
        if access.expires <= Instant::now() {
            return None;
        }
        let session = store.sessions.get(&access.session)?;
        Some(AuthContext {
            user_id: session.user_id.clone(),
            workspace_id: session.workspace_id.clone(),
            access_token: token.to_owned(),
        })
    }

    /// The traded-in token dies; if it was already dead, its session goes with it.
    pub fn refresh(&self, token: &str) -> Result<Tokens, RefreshError> {
        let mut store = self.lock();
        if let Some(session_id) = store.used.remove(token) {
            revoke(&mut store, &session_id);
            return Err(RefreshError::Reused);
        }
        let access = store.refresh.remove(token).ok_or(RefreshError::Unknown)?;
        if !store.sessions.contains_key(&access.session) {
            return Err(RefreshError::Unknown);
        }
        if access.expires <= Instant::now() {
            revoke(&mut store, &access.session);
            return Err(RefreshError::Unknown);
        }
        store.used.insert(token.to_owned(), access.session.clone());
        Ok(Self::issue(
            &mut store,
            &access.session,
            self.access_ttl,
            self.refresh_ttl,
        ))
    }

    pub fn sign_out(&self, token: &str) {
        let mut store = self.lock();
        if let Some(access) = store.access.remove(token) {
            revoke(&mut store, &access.session);
        }
    }

    fn issue(
        store: &mut Store,
        session_id: &str,
        access_ttl: Duration,
        refresh_ttl: Duration,
    ) -> Tokens {
        let now = Instant::now();
        let (access_token, refresh_token) = (new_token(ACCESS_PREFIX), new_token(REFRESH_PREFIX));
        let access_expires_at = now + access_ttl;
        store.access.insert(
            access_token.clone(),
            Access {
                session: session_id.to_owned(),
                expires: access_expires_at,
            },
        );
        store.refresh.insert(
            refresh_token.clone(),
            Access {
                session: session_id.to_owned(),
                expires: now + refresh_ttl,
            },
        );
        Tokens {
            access_token,
            access_expires_at,
            refresh_token,
        }
    }
}

fn revoke(store: &mut Store, session_id: &str) {
    store.sessions.remove(session_id);
    store
        .access
        .retain(|_, access| access.session != session_id);
    store
        .refresh
        .retain(|_, access| access.session != session_id);
}

fn new_token(prefix: &str) -> String {
    let mut bytes = [0u8; TOKEN_BYTES];
    rand::fill(&mut bytes);
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{prefix}{hex}")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::http::{HeaderValue, Request};

    use super::{Passwords, RefreshError, Sessions, bearer_token};
    fn request(value: Option<&[u8]>) -> Request<()> {
        let mut request = Request::builder();
        if let Some(value) = value {
            request = request.header(
                "authorization",
                HeaderValue::from_bytes(value).expect("a header value"),
            );
        }
        request.body(()).expect("a request")
    }

    #[test]
    fn only_what_says_bearer_is_a_token() {
        assert_eq!(bearer_token(&request(Some(b"Bearer sat_1"))), Some("sat_1"));
        assert_eq!(bearer_token(&request(Some(b"bearer sat_1"))), None);
        assert_eq!(bearer_token(&request(Some(b"Basic sat_1"))), None);
        assert_eq!(bearer_token(&request(None)), None);
    }

    #[test]
    fn a_header_that_is_no_text_is_no_token() {
        assert_eq!(bearer_token(&request(Some(b"Bearer \xff"))), None);
    }

    #[test]
    fn only_the_right_password_passes() {
        let passwords = Passwords::same_password(["lena@artek.example".to_owned()], "hunter2");
        assert!(passwords.check("lena@artek.example", "hunter2"));
        assert!(!passwords.check("lena@artek.example", "hunter3"));
    }

    #[test]
    fn an_unknown_address_is_refused() {
        let passwords = Passwords::same_password(["lena@artek.example".to_owned()], "hunter2");
        assert!(!passwords.check("nobody@artek.example", "hunter2"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_refresh_token_that_died_takes_its_session_with_it() {
        let sessions = Sessions::new(Duration::from_secs(10), Duration::from_secs(100));
        let first = sessions.start_session("pavel", "artek-2026");
        let renewed = sessions.refresh(&first.refresh_token).expect("renewed");

        // Long after everything of the session died.
        tokio::time::advance(Duration::from_secs(1000)).await;
        assert_eq!(sessions.authenticate(&renewed.access_token), None);
        assert_eq!(
            sessions.refresh(&renewed.refresh_token).err(),
            Some(RefreshError::Unknown)
        );
        // The session went with its last token: the traded-in one is no way
        // back either.
        assert_eq!(
            sessions.refresh(&first.refresh_token).err(),
            Some(RefreshError::Reused)
        );
    }
}
