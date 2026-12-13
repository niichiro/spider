//! Sessions: what a sign-in opens. An access token opens the calls and lives
//! briefly; a refresh token opens a new pair, lives long, and is used up in
//! the trade. A refresh token that comes back after it was traded in ends its
//! whole session: somebody is replaying it.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

use super::AuthContext;

/// Random bytes in a token; it is hex on the way out.
const TOKEN_BYTES: usize = 32;
const ACCESS_PREFIX: &str = "sat_";
const REFRESH_PREFIX: &str = "srt_";
const SESSION_PREFIX: &str = "ses_";

/// A fresh pair. The tokens are opaque: the client keeps them and shows them,
/// and never reads them.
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

/// What a token opens, until when.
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

    /// How long the access token still opens the calls.
    pub fn access_ttl(&self) -> Duration {
        self.access_ttl
    }

    fn lock(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Opens a session and gives its first pair of tokens.
    pub fn open(&self, user_id: &str, workspace_id: &str) -> Tokens {
        let session_id = token(SESSION_PREFIX);
        let session = Session {
            user_id: user_id.to_owned(),
            workspace_id: workspace_id.to_owned(),
        };
        let mut store = self.lock();
        store.sessions.insert(session_id.clone(), session);
        Self::issue(&mut store, &session_id, self.access_ttl, self.refresh_ttl)
    }

    /// Who stands behind the access token, while it lives.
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

    /// Trades a refresh token for a new pair. The traded-in token dies; if it
    /// was already dead, its session goes with it.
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

    /// Ends the session the access token belongs to, with every token of it.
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
        let (access_token, refresh_token) = (token(ACCESS_PREFIX), token(REFRESH_PREFIX));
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

fn token(prefix: &str) -> String {
    let mut bytes = [0u8; TOKEN_BYTES];
    rand::fill(&mut bytes);
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{prefix}{hex}")
}

#[cfg(test)]
mod tests {
    use super::{RefreshError, Sessions};
    use std::time::Duration;

    #[tokio::test(start_paused = true)]
    async fn a_refresh_token_that_died_takes_its_session_with_it() {
        let sessions = Sessions::new(Duration::from_secs(10), Duration::from_secs(100));
        let first = sessions.open("pavel", "artek-2026");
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
