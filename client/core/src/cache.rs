use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;
#[cfg(test)]
use rusqlite::Transaction;

use crate::error::Error;
use crate::model::{Conversation, Member, Message, Presence};

pub(crate) mod account;
pub(crate) mod conversation;
pub(crate) mod member;
pub(crate) mod message;
pub(crate) mod receipt;
mod schema;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Account {
    pub user_id: String,
    pub workspace_id: String,
    pub workspace_name: String,
    /// The stream position everything up to which is in the cache.
    pub server_sequence_id: u64,
    pub open_conversation_id: Option<String>,
}

pub(crate) trait Cache {
    /// Makes the tables if there are none, and trims every chat to its last page.
    fn open(path: &Path, user_id: &str, workspace_id: &str) -> Result<Self, Error>
    where
        Self: Sized;

    fn account(&self) -> Result<Account, Error>;

    fn set_server_sequence_id(&self, number: u64) -> Result<(), Error>;

    fn set_open_conversation(&self, conversation_id: Option<&str>) -> Result<(), Error>;

    fn set_workspace_name(&self, name: &str) -> Result<(), Error>;

    /// In the order the server lists them.
    fn conversations(&self) -> Result<Vec<Conversation>, Error>;

    fn conversation(&self, id: &str) -> Result<Option<Conversation>, Error>;

    /// The chat as the server has it now; what the cache holds of its messages stays.
    fn keep_conversation(&self, conversation: &Conversation) -> Result<(), Error>;

    /// A chat no longer listed is gone with all it held.
    fn replace_conversations(&self, conversations: &[Conversation]) -> Result<(), Error>;

    fn remove_conversation(&self, id: &str) -> Result<(), Error>;

    /// `false` of a chat the cache does not know yet.
    fn chat_loaded(&self, id: &str) -> Result<bool, Error>;

    fn mark_chat_loaded(&self, id: &str, has_older: bool) -> Result<(), Error>;

    fn set_has_older(&self, id: &str, has_older: bool) -> Result<(), Error>;

    fn unload_chats(&self) -> Result<(), Error>;

    /// In the order the server lists them.
    fn members(&self) -> Result<Vec<Member>, Error>;

    fn member(&self, id: &str) -> Result<Option<Member>, Error>;

    fn keep_member(&self, member: &Member) -> Result<(), Error>;

    fn replace_members(&self, members: &[Member]) -> Result<(), Error>;

    fn set_presence(&self, id: &str, presence: Presence) -> Result<(), Error>;

    /// What the server took, oldest first, then what is still on its way; and whether messages wait before it.
    fn chat(&self, conversation_id: &str) -> Result<(Vec<Message>, bool), Error>;

    /// Oldest first; `None` when the root is not in the cache.
    fn replies(&self, root_id: &str) -> Result<Option<(Vec<Message>, bool)>, Error>;

    fn message(&self, id: &str) -> Result<Option<Message>, Error>;

    /// In the place of what was there under its id; how much of a thread is cached stays.
    fn keep_message(&self, message: &Message) -> Result<(), Error>;

    /// A message as it came from the server: kept only where the cache can show it.
    /// Says whether it was kept.
    fn keep_new(&self, message: &Message) -> Result<bool, Error>;

    /// What the server tells of a message again: takes the place of what was there and adds
    /// nothing. Says whether anything was.
    fn update_message(&self, message: &Message) -> Result<bool, Error>;

    /// The one that waited under `sent_as` is replaced by this one; its id is told for the UI to let go of.
    /// `None` when nothing waited.
    fn accept_message(&self, message: &Message, sent_as: &str) -> Result<Option<String>, Error>;

    /// The oldest that is on its way and was not refused.
    fn next_pending(&self) -> Result<Option<Message>, Error>;

    /// `false` when the server took it already.
    fn set_failed(&self, id: &str, failed: bool) -> Result<bool, Error>;

    /// `false` when the server took it already.
    fn discard_pending(&self, id: &str) -> Result<bool, Error>;

    /// The message as it stands now; `None` when the cache does not hold it.
    fn set_deleted(&self, id: &str) -> Result<Option<Message>, Error>;

    /// The message as it stands now; `None` when the cache does not hold it.
    fn react(
        &self,
        id: &str,
        emoji: &str,
        member: &str,
        active: bool,
    ) -> Result<Option<Message>, Error>;

    fn oldest_server_sequence_id(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
    ) -> Result<Option<u64>, Error>;

    fn newest_server_sequence_id(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
    ) -> Result<Option<u64>, Error>;

    /// What the page covers goes, up to `up_to_server_sequence_id`; what is still on its way and what came later stays.
    fn clear_chat(&self, conversation_id: &str, up_to_server_sequence_id: u64)
    -> Result<(), Error>;

    fn clear_replies(&self, root_id: &str, up_to_server_sequence_id: u64) -> Result<(), Error>;

    fn replies_loaded(&self, root_id: &str) -> Result<bool, Error>;

    fn set_replies_loaded(&self, root_id: &str) -> Result<(), Error>;

    /// The member's own messages there, as they stand: the ones whose fate the marks of the others decide.
    fn own_messages(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        me: &str,
    ) -> Result<Vec<Message>, Error>;

    fn set_has_older_replies(&self, root_id: &str, has_older: bool) -> Result<(), Error>;

    /// Everything the server sent goes; what is still on its way stays.
    fn drop_accepted(&self) -> Result<(), Error>;

    /// A mark never moves back; of a chat the cache does not keep, nothing is kept.
    fn keep_read_mark(
        &self,
        conversation_id: &str,
        thread_root_id: &str,
        member_id: &str,
        up_to_server_sequence_id: u64,
    ) -> Result<(), Error>;

    fn drop_read_marks(&self) -> Result<(), Error>;

    /// Does all of `work` against the cache, or none of it.
    fn in_transaction<R>(
        &mut self,
        work: impl FnOnce(&dyn Cache) -> Result<R, Error>,
    ) -> Result<R, Error>
    where
        Self: Sized;
}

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
    fn prepare(conn: &mut Connection, user_id: &str, workspace_id: &str) -> Result<(), Error> {
        conn.busy_timeout(BUSY_TIMEOUT)?;
        // The migration changes tables under the foreign keys: they are checked only from then on.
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

    #[cfg(test)]
    pub(crate) fn memory(user_id: &str, workspace_id: &str) -> Result<Self, Error> {
        let mut conn = Connection::open_in_memory()?;
        Self::prepare(&mut conn, user_id, workspace_id)?;
        Ok(Self { conn })
    }

    #[cfg(test)]
    pub(crate) fn read<T>(
        &self,
        call: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<T, Error> {
        call(&self.conn).map_err(Error::from)
    }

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

    fn set_server_sequence_id(&self, number: u64) -> Result<(), Error> {
        Ok(account::set_server_sequence_id(&self.conn, number)?)
    }

    fn set_open_conversation(&self, conversation_id: Option<&str>) -> Result<(), Error> {
        Ok(account::set_open_conversation(&self.conn, conversation_id)?)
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

    fn chat_loaded(&self, id: &str) -> Result<bool, Error> {
        Ok(conversation::is_loaded(&self.conn, id)?)
    }

    fn mark_chat_loaded(&self, id: &str, has_older: bool) -> Result<(), Error> {
        Ok(conversation::mark_chat_loaded(&self.conn, id, has_older)?)
    }

    fn set_has_older(&self, id: &str, has_older: bool) -> Result<(), Error> {
        Ok(conversation::set_has_older(&self.conn, id, has_older)?)
    }

    fn unload_chats(&self) -> Result<(), Error> {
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

    fn chat(&self, conversation_id: &str) -> Result<(Vec<Message>, bool), Error> {
        Ok(message::chat(&self.conn, conversation_id)?)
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

    fn keep_new(&self, message: &Message) -> Result<bool, Error> {
        Ok(message::keep_new(&self.conn, message)?)
    }

    fn update_message(&self, message: &Message) -> Result<bool, Error> {
        Ok(message::update_message(&self.conn, message)?)
    }

    fn accept_message(&self, message: &Message, sent_as: &str) -> Result<Option<String>, Error> {
        Ok(message::accept_message(&self.conn, message, sent_as)?)
    }

    fn next_pending(&self) -> Result<Option<Message>, Error> {
        Ok(message::next_pending(&self.conn)?)
    }

    fn set_failed(&self, id: &str, failed: bool) -> Result<bool, Error> {
        Ok(message::set_failed(&self.conn, id, failed)?)
    }

    fn discard_pending(&self, id: &str) -> Result<bool, Error> {
        Ok(message::discard_pending(&self.conn, id)?)
    }

    fn set_deleted(&self, id: &str) -> Result<Option<Message>, Error> {
        Ok(message::set_deleted(&self.conn, id)?)
    }

    fn react(
        &self,
        id: &str,
        emoji: &str,
        member: &str,
        active: bool,
    ) -> Result<Option<Message>, Error> {
        Ok(message::react(&self.conn, id, emoji, member, active)?)
    }

    fn oldest_server_sequence_id(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
    ) -> Result<Option<u64>, Error> {
        Ok(message::oldest_server_sequence_id(
            &self.conn,
            conversation_id,
            thread_root_id,
        )?)
    }

    fn newest_server_sequence_id(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
    ) -> Result<Option<u64>, Error> {
        Ok(message::newest_server_sequence_id(
            &self.conn,
            conversation_id,
            thread_root_id,
        )?)
    }

    fn clear_chat(
        &self,
        conversation_id: &str,
        up_to_server_sequence_id: u64,
    ) -> Result<(), Error> {
        Ok(message::clear_chat(
            &self.conn,
            conversation_id,
            up_to_server_sequence_id,
        )?)
    }

    fn clear_replies(&self, root_id: &str, up_to_server_sequence_id: u64) -> Result<(), Error> {
        Ok(message::clear_replies(
            &self.conn,
            root_id,
            up_to_server_sequence_id,
        )?)
    }

    fn replies_loaded(&self, root_id: &str) -> Result<bool, Error> {
        Ok(message::replies_loaded(&self.conn, root_id)?)
    }

    fn set_replies_loaded(&self, root_id: &str) -> Result<(), Error> {
        Ok(message::set_replies_loaded(&self.conn, root_id)?)
    }

    fn own_messages(
        &self,
        conversation_id: &str,
        thread_root_id: Option<&str>,
        me: &str,
    ) -> Result<Vec<Message>, Error> {
        Ok(message::own_messages(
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

    fn drop_accepted(&self) -> Result<(), Error> {
        Ok(message::drop_accepted(&self.conn)?)
    }

    fn keep_read_mark(
        &self,
        conversation_id: &str,
        thread_root_id: &str,
        member_id: &str,
        up_to_server_sequence_id: u64,
    ) -> Result<(), Error> {
        Ok(receipt::put_mark(
            &self.conn,
            conversation_id,
            thread_root_id,
            member_id,
            up_to_server_sequence_id,
        )?)
    }

    fn drop_read_marks(&self) -> Result<(), Error> {
        Ok(receipt::clear_marks(&self.conn)?)
    }

    // Opened on the connection itself, so that `work` goes through this cache inside it.
    fn in_transaction<R>(
        &mut self,
        work: impl FnOnce(&dyn Cache) -> Result<R, Error>,
    ) -> Result<R, Error> {
        let tx = self.conn.unchecked_transaction()?;
        let taken = work(self)?;
        tx.commit()?;
        Ok(taken)
    }
}

pub(super) fn whole(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

pub(super) fn count(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

pub(super) fn to_bool(value: i64) -> bool {
    value != 0
}

pub(super) fn to_db_bool(value: bool) -> i64 {
    i64::from(value)
}
