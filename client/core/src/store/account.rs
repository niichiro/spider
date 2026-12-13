//! The one row that says whose cache this is and how far it got.

use rusqlite::{Connection, params};

use super::whole;

/// Whose cache it is, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Account {
    pub user_id: String,
    pub workspace_id: String,
    /// As the sign-in screen lists it; shown in the title bar.
    pub workspace_name: String,
    /// The last position of the member's event stream that is in the tables.
    pub stream_seq: u64,
    /// The chat the UI had open.
    pub open_conversation_id: Option<String>,
}

const COLUMNS: &str = "user_id, workspace_id, workspace_name, stream_seq, open_conversation_id";

/// The account of the cache; [`ensure`] puts it there when the cache is new.
pub(crate) fn get(conn: &Connection) -> rusqlite::Result<Account> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM account WHERE id = 1"),
        [],
        |row| {
            Ok(Account {
                user_id: row.get("user_id")?,
                workspace_id: row.get("workspace_id")?,
                workspace_name: row.get("workspace_name")?,
                stream_seq: whole(row.get("stream_seq")?),
                open_conversation_id: row.get("open_conversation_id")?,
            })
        },
    )
}

/// Puts the account into a cache that has none; a cache that has one keeps
/// its own.
pub(crate) fn ensure(conn: &Connection, user_id: &str, workspace_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO account (id, user_id, workspace_id) VALUES (1, ?1, ?2)",
        params![user_id, workspace_id],
    )?;
    Ok(())
}

/// Notes that everything up to `seq` of the stream is in the tables.
pub(crate) fn set_stream_seq(conn: &Connection, seq: u64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE account SET stream_seq = ?1 WHERE id = 1",
        [seq as i64],
    )?;
    Ok(())
}

pub(crate) fn set_open(conn: &Connection, conversation_id: Option<&str>) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE account SET open_conversation_id = ?1 WHERE id = 1",
        [conversation_id],
    )?;
    Ok(())
}

pub(crate) fn set_workspace_name(conn: &Connection, name: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE account SET workspace_name = ?1 WHERE id = 1",
        [name],
    )?;
    Ok(())
}
