//! The open session: who is signed in, to which server, and with which
//! tokens. It lies in the data folder as `session.json`, where it can be
//! looked into and copied from — a token for `grpcurl` is taken there — and
//! the cache of the account lies beside it.

use std::{
    ffi::OsString,
    fs, io,
    iter::once,
    path::{Path, PathBuf},
};

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

/// The file the session lies in.
const FILE: &str = "session.json";
/// What SQLite puts beside a database in `WAL` mode.
const CACHE_SIDECARS: [&str; 2] = ["-wal", "-shm"];

/// A signed-in member and what opens its calls. The tokens are the server's
/// to read: the client only hands them back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// The server the tokens open, as the client was pointed at it.
    pub server: String,
    pub user_id: String,
    pub workspace_id: String,
    pub access_token: String,
    /// When the access token dies. The file keeps it as it keeps every
    /// moment: in milliseconds since the Unix epoch.
    #[serde(
        rename = "access_expires_at_ms",
        with = "jiff::fmt::serde::timestamp::millisecond::required"
    )]
    pub access_expires_at: Timestamp,
    pub refresh_token: String,
}

impl Session {
    /// How long before the access token is to be renewed: `ahead` before it
    /// dies. One that dies sooner — or is dead already — is renewed now.
    pub fn renew_in(&self, now: Timestamp, ahead: SignedDuration) -> SignedDuration {
        self.access_expires_at
            .duration_since(now)
            .checked_sub(ahead)
            .unwrap_or_default()
            .max(SignedDuration::ZERO)
    }

    /// The file the cache of this account lies in.
    pub fn cache(&self, data_dir: &Path) -> PathBuf {
        cache_path(data_dir, &self.user_id, &self.workspace_id)
    }

    /// Takes the cache of this account away; a cache that is not there is
    /// taken away all the same.
    pub fn remove_cache(&self, data_dir: &Path) -> io::Result<()> {
        let cache = self.cache(data_dir);
        for path in once(cache.clone()).chain(sidecars(&cache)) {
            remove(&path)?;
        }
        Ok(())
    }
}

/// The session the data folder holds; `None` when nobody is signed in, or
/// when the file cannot be understood, which signs nobody in either.
pub fn load(data_dir: &Path) -> io::Result<Option<Session>> {
    let text = match fs::read_to_string(data_dir.join(FILE)) {
        Ok(text) => text,
        // No file: nobody signed in here.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    match serde_json::from_str(&text) {
        Ok(session) => Ok(Some(session)),
        Err(error) => {
            tracing::warn!(%error, "the session file cannot be understood");
            Ok(None)
        }
    }
}

/// Puts the session into the data folder, whole or not at all: what is
/// written first is a file beside it, which then takes its place.
pub fn save(data_dir: &Path, session: &Session) -> io::Result<()> {
    fs::create_dir_all(data_dir)?;
    let text = serde_json::to_vec_pretty(session).expect("a session always serializes");
    let staging = data_dir.join(format!("{FILE}.tmp"));
    fs::write(&staging, text)?;
    fs::rename(staging, data_dir.join(FILE))
}

/// Signs out of the data folder; a session that is not there is signed out
/// of all the same.
pub fn clear(data_dir: &Path) -> io::Result<()> {
    remove(&data_dir.join(FILE))
}

/// The file the cache of an account lies in: one per account and workspace,
/// so that two accounts on one machine never see each other's cache. What
/// an id holds beyond letters, digits and `-_.` is written as `%xx`: an id
/// comes from the server and cannot be allowed to name a folder.
pub(crate) fn cache_path(data_dir: &Path, user_id: &str, workspace_id: &str) -> PathBuf {
    data_dir.join(format!(
        "spider-{}@{}.sqlite",
        escaped(user_id),
        escaped(workspace_id)
    ))
}

fn escaped(part: &str) -> String {
    let mut safe = String::with_capacity(part.len());
    for byte in part.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                safe.push(char::from(byte))
            }
            other => safe.push_str(&format!("%{other:02x}")),
        }
    }
    safe
}

fn sidecars(cache: &Path) -> impl Iterator<Item = PathBuf> {
    CACHE_SIDECARS.iter().map(|tail| {
        let mut sidecar: OsString = cache.as_os_str().to_owned();
        sidecar.push(tail);
        PathBuf::from(sidecar)
    })
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use jiff::{SignedDuration, Timestamp, ToSpan};
    use tempfile::TempDir;

    use super::{Session, cache_path, clear, load, save};

    fn session() -> Session {
        Session {
            server: "http://127.0.0.1:50051".into(),
            user_id: "pavel".into(),
            workspace_id: "artek-2026".into(),
            access_token: "sat_1".into(),
            access_expires_at: Timestamp::constant(1_765_500_000, 0),
            refresh_token: "srt_1".into(),
        }
    }

    #[test]
    fn a_saved_session_is_loaded_back_whole() {
        let folder = TempDir::new().expect("a folder of its own");
        assert_eq!(load(folder.path()).expect("an empty folder"), None);

        save(folder.path(), &session()).expect("the session is written");
        assert_eq!(
            load(folder.path()).expect("the file is read"),
            Some(session())
        );
    }

    #[test]
    fn a_session_that_cannot_be_understood_signs_nobody_in() {
        let folder = TempDir::new().expect("a folder of its own");
        std::fs::write(folder.path().join("session.json"), "{not json").expect("a broken file");
        assert_eq!(
            load(folder.path()).expect("a broken file is no failure"),
            None
        );
    }

    #[test]
    fn a_cleared_session_is_gone_and_clearing_again_is_no_failure() {
        let folder = TempDir::new().expect("a folder of its own");
        clear(folder.path()).expect("nothing to clear");

        save(folder.path(), &session()).expect("the session is written");
        clear(folder.path()).expect("the session is removed");
        assert_eq!(load(folder.path()).expect("the file is read"), None);
    }

    #[test]
    fn the_cache_is_named_after_the_account_and_its_workspace() {
        let folder = Path::new("/data");
        assert_eq!(
            cache_path(folder, "pavel", "artek-2026"),
            folder.join("spider-pavel@artek-2026.sqlite")
        );
        // An id cannot be allowed to name a folder, or another file.
        assert_eq!(
            cache_path(folder, "../evil", "a b"),
            folder.join("spider-..%2fevil@a%20b.sqlite")
        );
    }

    #[test]
    fn a_removed_cache_takes_its_sidecars_and_needs_none_to_exist() {
        let folder = TempDir::new().expect("a folder of its own");
        let session = session();
        session.remove_cache(folder.path()).expect("no cache yet");

        let cache = session.cache(folder.path());
        std::fs::write(&cache, "").expect("a cache");
        std::fs::write(format!("{}-wal", cache.display()), "").expect("its write-ahead log");
        session
            .remove_cache(folder.path())
            .expect("the cache is removed");
        assert!(!cache.exists());
    }

    #[test]
    fn the_access_token_is_renewed_ahead_of_its_end_and_never_later_than_now() {
        let session = session();
        let ends = session.access_expires_at;
        let minute = SignedDuration::from_secs(60);
        // An hour to go: a minute before the end.
        assert_eq!(
            session.renew_in(ends - 1.hours(), minute),
            SignedDuration::from_secs(59 * 60)
        );
        // Dying within the minute, or dead already: now.
        assert_eq!(
            session.renew_in(ends - 30.seconds(), minute),
            SignedDuration::ZERO
        );
        assert_eq!(
            session.renew_in(ends + 30.seconds(), minute),
            SignedDuration::ZERO
        );
    }

    #[test]
    fn the_file_keeps_the_end_of_the_token_in_milliseconds() {
        let folder = TempDir::new().expect("a folder of its own");
        save(folder.path(), &session()).expect("the session is written");
        let text = std::fs::read_to_string(folder.path().join("session.json")).expect("the file");
        assert!(
            text.contains(r#""access_expires_at_ms": 1765500000000"#),
            "{text}"
        );
    }
}
