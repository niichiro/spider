//! What the client has kept of the workspace: one SQLite file per account,
//! beside the session. It is a cache of what the server has — every row in
//! it came from an event or a page the server sent, or is a message of the
//! user's still on its way there — and what it holds is what the UI shows
//! before the server answers.
//!
//! Only the core's own thread touches it, and the core reaches it only
//! through [`Cache`](crate::port::Cache): what a batch of events changed,
//! and the position of the stream it was changed by, land in the file
//! together or not at all.

pub(crate) mod account;
pub(crate) mod conversation;
pub(crate) mod member;
pub(crate) mod message;
pub(crate) mod receipt;
mod schema;

#[cfg(test)]
mod tests;

use std::{path::Path, time::Duration};

use rusqlite::Connection;
#[cfg(test)]
use rusqlite::Transaction;

use crate::error::Error;
use crate::model::{Conversation, Member, Message, Presence};
use crate::port::{Account, Cache};

/// How long the core waits for the file while another process holds it, as
/// a second copy of the client on the same account does.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Store {
    conn: Connection,
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Cache(Box::new(error))
    }
}

impl From<rusqlite_migration::Error> for Error {
    fn from(error: rusqlite_migration::Error) -> Self {
        Self::Schema(Box::new(error))
    }
}

impl Store {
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

    /// Reads the tables straight off the connection, as the tests of them do.
    #[cfg(test)]
    pub(crate) fn read<T>(
        &self,
        call: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<T, Error> {
        call(&self.conn).map_err(Error::from)
    }

    /// Changes the tables straight through the connection, as the tests of
    /// them do: all of `call`, or none of it.
    #[cfg(test)]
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

impl Cache for Store {
    fn open(path: &Path, user_id: &str, workspace_id: &str) -> Result<Self, Error> {
        let mut conn = Connection::open(path)?;
        Self::prepare(&mut conn, user_id, workspace_id)?;
        Ok(Self { conn })
    }

    fn account(&self) -> Result<Account, Error> {
        Ok(account::get(&self.conn)?)
    }

    fn set_stream_seq(&self, seq: u64) -> Result<(), Error> {
        Ok(account::set_stream_seq(&self.conn, seq)?)
    }

    fn set_open(&self, conversation_id: Option<&str>) -> Result<(), Error> {
        Ok(account::set_open(&self.conn, conversation_id)?)
    }

    fn set_workspace_name(&self, name: &str) -> Result<(), Error> {
        Ok(account::set_workspace_name(&self.conn, name)?)
    }

    fn conversations(&self) -> Result<Vec<Conversation>, Error> {
        Ok(conversation::all(&self.conn)?)
    }

    fn conversation(&self, id: &str) -> Result<Option<Conversation>, Error> {
        Ok(conversation::get(&self.conn, id)?)
    }

    fn keep_conversation(&self, conversation: &Conversation) -> Result<(), Error> {
        Ok(conversation::put(&self.conn, conversation)?)
    }

    fn replace_conversations(&self, conversations: &[Conversation]) -> Result<(), Error> {
        Ok(conversation::replace(&self.conn, conversations)?)
    }

    fn remove_conversation(&self, id: &str) -> Result<(), Error> {
        Ok(conversation::remove(&self.conn, id)?)
    }

    fn log_loaded(&self, id: &str) -> Result<bool, Error> {
        Ok(conversation::is_loaded(&self.conn, id)?)
    }

    fn set_log_window(&self, id: &str, has_older: bool) -> Result<(), Error> {
        Ok(conversation::set_window(&self.conn, id, has_older)?)
    }

    fn set_has_older(&self, id: &str, has_older: bool) -> Result<(), Error> {
        Ok(conversation::set_has_older(&self.conn, id, has_older)?)
    }

    fn unload_logs(&self) -> Result<(), Error> {
        Ok(conversation::unload_all(&self.conn)?)
    }

    fn members(&self) -> Result<Vec<Member>, Error> {
        Ok(member::all(&self.conn)?)
    }

    fn member(&self, id: &str) -> Result<Option<Member>, Error> {
        Ok(member::get(&self.conn, id)?)
    }

    fn keep_member(&self, member: &Member) -> Result<(), Error> {
        Ok(member::put(&self.conn, member)?)
    }

    fn replace_members(&self, members: &[Member]) -> Result<(), Error> {
        Ok(member::replace(&self.conn, members)?)
    }

    fn set_presence(&self, id: &str, presence: Presence) -> Result<(), Error> {
        Ok(member::set_presence(&self.conn, id, presence)?)
    }

    fn log(&self, conversation_id: &str) -> Result<(Vec<Message>, bool), Error> {
        Ok(message::log(&self.conn, conversation_id)?)
    }

    fn replies(&self, root_id: &str) -> Result<Option<(Vec<Message>, bool)>, Error> {
        Ok(message::replies(&self.conn, root_id)?)
    }

    fn message(&self, id: &str) -> Result<Option<Message>, Error> {
        Ok(message::get(&self.conn, id)?)
    }

    fn keep_message(&self, message: &Message) -> Result<(), Error> {
        Ok(message::put(&self.conn, message)?)
    }

    fn accept(&self, message: &Message, sent_as: &str) -> Result<Option<String>, Error> {
        Ok(message::accept(&self.conn, message, sent_as)?)
    }

    fn next_to_send(&self) -> Result<Option<Message>, Error> {
        Ok(message::next_to_send(&self.conn)?)
    }

    fn set_failed(&self, id: &str, failed: bool) -> Result<bool, Error> {
        Ok(message::set_failed(&self.conn, id, failed)?)
    }

    fn take_back(&self, id: &str) -> Result<bool, Error> {
        Ok(message::take_back(&self.conn, id)?)
    }

    fn set_deleted(&self, id: &str) -> Result<bool, Error> {
        Ok(message::set_deleted(&self.conn, id)?)
    }

    fn react(&self, id: &str, emoji: &str, member: &str, active: bool) -> Result<bool, Error> {
        Ok(message::react(&self.conn, id, emoji, member, active)?)
    }

    fn oldest(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
    ) -> Result<Option<u64>, Error> {
        Ok(message::oldest(
            &self.conn,
            conversation_id,
            thread_root_id,
        )?)
    }

    fn newest(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
    ) -> Result<Option<u64>, Error> {
        Ok(message::newest(
            &self.conn,
            conversation_id,
            thread_root_id,
        )?)
    }

    fn clear_log(&self, conversation_id: &str) -> Result<(), Error> {
        Ok(message::clear_log(&self.conn, conversation_id)?)
    }

    fn clear_replies(&self, root_id: &str) -> Result<(), Error> {
        Ok(message::clear_replies(&self.conn, root_id)?)
    }

    fn replies_loaded(&self, root_id: &str) -> Result<bool, Error> {
        Ok(message::replies_loaded(&self.conn, root_id)?)
    }

    fn set_replies_loaded(&self, root_id: &str) -> Result<(), Error> {
        Ok(message::set_replies_loaded(&self.conn, root_id)?)
    }

    fn own_in(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        me: &str,
    ) -> Result<Vec<String>, Error> {
        Ok(message::own_in(
            &self.conn,
            conversation_id,
            thread_root_id,
            me,
        )?)
    }

    fn set_has_older_replies(&self, root_id: &str, has_older: bool) -> Result<(), Error> {
        Ok(message::set_has_older_replies(
            &self.conn, root_id, has_older,
        )?)
    }

    fn forget_taken(&self) -> Result<(), Error> {
        Ok(message::forget_taken(&self.conn)?)
    }

    fn keep_mark(
        &self,
        conversation_id: &str,
        thread_root_id: &str,
        member_id: &str,
        up_to_seq: u64,
    ) -> Result<(), Error> {
        Ok(receipt::put(
            &self.conn,
            conversation_id,
            thread_root_id,
            member_id,
            up_to_seq,
        )?)
    }

    fn forget_marks(&self) -> Result<(), Error> {
        Ok(receipt::clear(&self.conn)?)
    }

    /// The transaction is opened on the connection itself and stays open
    /// while `work` goes through this very cache: everything it does lands
    /// in it, and nothing does if it does not end well.
    fn together<R>(
        &mut self,
        work: impl FnOnce(&dyn Cache) -> Result<R, Error>,
    ) -> Result<R, Error> {
        let tx = self.conn.unchecked_transaction()?;
        let taken = work(self)?;
        tx.commit()?;
        Ok(taken)
    }
}

/// A column that holds a position, as the model keeps it.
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
