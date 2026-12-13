//! What the client has kept of the workspace: one SQLite file per account,
//! beside the session. It is a cache of what the server has — every row in
//! it came from an event or a page the server sent, or is a message of the
//! user's still on its way there — and what it holds is what the UI shows
//! before the server answers.
//!
//! Only the core's own thread touches it, and everything it does goes
//! through [`Store::write`]: what a batch of events changed, and the
//! position of the stream it was changed by, land in the file together or
//! not at all.

pub(crate) mod account;
pub(crate) mod conversation;
pub(crate) mod member;
pub(crate) mod message;
pub(crate) mod receipt;
mod schema;

#[cfg(test)]
mod tests;

use std::{path::Path, time::Duration};

use rusqlite::{Connection, Transaction};

use crate::error::Error;

/// How long the core waits for the file while another process holds it, as
/// a second copy of the client on the same account does.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Store {
    conn: Connection,
}

impl Store {
    /// Opens the cache of an account, making its tables if the file is new,
    /// and leaves no chat in it with more than the last page of its log.
    pub(crate) fn open(path: &Path, user_id: &str, workspace_id: &str) -> Result<Self, Error> {
        let mut conn = Connection::open(path)?;
        Self::prepare(&mut conn, user_id, workspace_id)?;
        Ok(Self { conn })
    }

    /// A cache that is never written anywhere.
    #[cfg(test)]
    pub(crate) fn memory(user_id: &str, workspace_id: &str) -> Result<Self, Error> {
        let mut conn = Connection::open_in_memory()?;
        Self::prepare(&mut conn, user_id, workspace_id)?;
        Ok(Self { conn })
    }

    fn prepare(conn: &mut Connection, user_id: &str, workspace_id: &str) -> Result<(), Error> {
        conn.busy_timeout(BUSY_TIMEOUT)?;
        // The tables change under the foreign keys: they are not checked
        // while they do, only from then on.
        conn.pragma_update(None, "foreign_keys", "OFF")?;
        schema::bring_to_date(conn)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let tx = conn.transaction()?;
        account::ensure(&tx, user_id, workspace_id)?;
        message::trim(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Reads the cache.
    pub(crate) fn read<T>(
        &self,
        call: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<T, Error> {
        call(&self.conn).map_err(Error::from)
    }

    /// Changes the cache: all of `call`, or none of it.
    pub(crate) fn write<T>(
        &mut self,
        call: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
    ) -> Result<T, Error> {
        let tx = self.conn.transaction()?;
        let taken = call(&tx)?;
        tx.commit()?;
        Ok(taken)
    }
}

/// A column that holds a position or a moment, as the model keeps it.
pub(super) fn whole(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

/// A column that holds how many.
pub(super) fn count(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// A column that holds whether.
pub(super) fn flag(value: i64) -> bool {
    value != 0
}

/// Whether, as a column holds it.
pub(super) fn code(value: bool) -> i64 {
    i64::from(value)
}
