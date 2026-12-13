//! How far each member has read in each chat, and in each thread of it:
//! what tells the author how far their own messages got.

use std::collections::HashMap;

use rusqlite::{Connection, params};

use super::whole;

/// Who has read how far in one chat: by thread (`""` for the chat itself)
/// and member, the position they read up to.
pub(crate) type Reads = HashMap<String, HashMap<String, u64>>;

/// Moves a member's mark forward; a mark never moves back. Of a chat the
/// cache does not keep nothing is kept: the mark belongs to the chat.
pub(crate) fn put(
    conn: &Connection,
    conversation_id: &str,
    thread_root_id: &str,
    member_id: &str,
    up_to_seq: u64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO read_receipt (conversation_id, thread_root_id, member_id, up_to_seq)
         SELECT ?1, ?2, ?3, ?4
         WHERE EXISTS (SELECT 1 FROM conversation WHERE id = ?1)
         ON CONFLICT (conversation_id, thread_root_id, member_id) DO UPDATE SET
             up_to_seq = MAX(up_to_seq, excluded.up_to_seq)",
        params![conversation_id, thread_root_id, member_id, up_to_seq as i64],
    )?;
    Ok(())
}

/// Forgets every mark: what the server gives whole takes its place.
pub(crate) fn clear(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM read_receipt", [])?;
    Ok(())
}

/// How far everybody has read in the chat.
pub(crate) fn of_chat(conn: &Connection, conversation_id: &str) -> rusqlite::Result<Reads> {
    let mut stmt = conn.prepare(
        "SELECT thread_root_id, member_id, up_to_seq FROM read_receipt WHERE conversation_id = ?1",
    )?;
    let marks = stmt
        .query_map([conversation_id], |row| {
            let thread: String = row.get(0)?;
            let member: String = row.get(1)?;
            Ok((thread, member, whole(row.get(2)?)))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut reads = Reads::new();
    for (thread, member, up_to) in marks {
        reads.entry(thread).or_default().insert(member, up_to);
    }
    Ok(reads)
}
