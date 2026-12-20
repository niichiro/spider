use std::collections::HashMap;

use rusqlite::{Connection, params};

use super::whole;

/// By thread (`""` is the chat itself), then by member: the position read up to.
pub(crate) type ReadMarks = HashMap<String, HashMap<String, u64>>;

pub(crate) fn put_mark(
    conn: &Connection,
    conversation_id: &str,
    thread_root_id: &str,
    member_id: &str,
    up_to_server_sequence_id: u64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO read_receipt (conversation_id, thread_root_id, member_id, up_to_server_sequence_id)
         SELECT ?1, ?2, ?3, ?4
         WHERE EXISTS (SELECT 1 FROM conversation WHERE id = ?1)
         ON CONFLICT (conversation_id, thread_root_id, member_id) DO UPDATE SET
             up_to_server_sequence_id = MAX(up_to_server_sequence_id, excluded.up_to_server_sequence_id)",
        params![conversation_id, thread_root_id, member_id, up_to_server_sequence_id as i64],
    )?;
    Ok(())
}

pub(crate) fn clear_marks(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM read_receipt", [])?;
    Ok(())
}

pub(crate) fn marks_of_chat(
    conn: &Connection,
    conversation_id: &str,
) -> rusqlite::Result<ReadMarks> {
    let mut stmt = conn.prepare(
        "SELECT thread_root_id, member_id, up_to_server_sequence_id FROM read_receipt WHERE conversation_id = ?1",
    )?;
    let marks = stmt
        .query_map([conversation_id], |row| {
            let thread: String = row.get(0)?;
            let member: String = row.get(1)?;
            Ok((thread, member, whole(row.get(2)?)))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut reads = ReadMarks::new();
    for (thread, member, up_to) in marks {
        reads.entry(thread).or_default().insert(member, up_to);
    }
    Ok(reads)
}
