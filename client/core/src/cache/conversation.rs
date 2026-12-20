use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::cache::{count, to_bool, to_db_bool, whole};
use crate::model::{Conversation, ConversationKind};

const COLUMNS: &str = "id, kind, name, topic, partner_id, is_private, last_server_sequence_id, last_message_ms, \
     favorite, muted, last_read_server_sequence_id, unread, mentions, tail_loaded, has_older";

pub(crate) fn all(conn: &Connection) -> rusqlite::Result<Vec<Conversation>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM conversation ORDER BY rowid"
    ))?;
    let mut all = Vec::new();
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let mut conversation = conversation_of(row)?;
        conversation.member_ids = members(conn, &conversation.id)?;
        all.push(conversation);
    }
    Ok(all)
}

pub(crate) fn get(conn: &Connection, id: &str) -> rusqlite::Result<Option<Conversation>> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM conversation WHERE id = ?1"),
        [id],
        conversation_of,
    )
    .optional()?
    .map(|mut conversation| {
        conversation.member_ids = members(conn, &conversation.id)?;
        Ok(conversation)
    })
    .transpose()
}

pub(crate) fn put(conn: &Connection, conversation: &Conversation) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO conversation (id, kind, name, topic, partner_id, is_private, last_server_sequence_id,
            last_message_ms, favorite, muted, last_read_server_sequence_id, unread, mentions)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT (id) DO UPDATE SET
             kind = excluded.kind,
             name = excluded.name,
             topic = excluded.topic,
             partner_id = excluded.partner_id,
             is_private = excluded.is_private,
             last_server_sequence_id = excluded.last_server_sequence_id,
             last_message_ms = excluded.last_message_ms,
             favorite = excluded.favorite,
             muted = excluded.muted,
             last_read_server_sequence_id = excluded.last_read_server_sequence_id,
             unread = excluded.unread,
             mentions = excluded.mentions",
        params![
            conversation.id,
            kind_code(conversation.kind),
            conversation.name,
            conversation.topic,
            conversation.partner_id,
            to_db_bool(conversation.is_private),
            conversation.last_server_sequence_id as i64,
            conversation.last_message_at.map(|at| at.as_millisecond()),
            to_db_bool(conversation.favorite),
            to_db_bool(conversation.muted),
            conversation.last_read_server_sequence_id as i64,
            conversation.unread,
            conversation.mentions,
        ],
    )?;
    conn.execute(
        "DELETE FROM conversation_member WHERE conversation_id = ?1",
        [&conversation.id],
    )?;
    let mut stmt = conn.prepare(
        "INSERT INTO conversation_member (conversation_id, position, member_id) VALUES (?1, ?2, ?3)",
    )?;
    for (position, member_id) in conversation.member_ids.iter().enumerate() {
        stmt.execute(params![conversation.id, position as i64, member_id])?;
    }
    Ok(())
}

pub(crate) fn replace(conn: &Connection, conversations: &[Conversation]) -> rusqlite::Result<()> {
    let gone: Vec<String> = all(conn)?
        .into_iter()
        .map(|conversation| conversation.id)
        .filter(|id| {
            !conversations
                .iter()
                .any(|conversation| &conversation.id == id)
        })
        .collect();
    for id in gone {
        remove(conn, &id)?;
    }
    for conversation in conversations {
        put(conn, conversation)?;
    }
    Ok(())
}

pub(crate) fn remove(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM conversation WHERE id = ?1", [id])?;
    Ok(())
}

pub(crate) fn is_loaded(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT tail_loaded FROM conversation WHERE id = ?1",
        [id],
        |row| row.get::<_, i64>(0),
    )
    .optional()
    .map(|kept| kept.is_some_and(to_bool))
}

pub(crate) fn mark_chat_loaded(
    conn: &Connection,
    id: &str,
    has_older: bool,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE conversation SET tail_loaded = 1, has_older = ?2 WHERE id = ?1",
        params![id, to_db_bool(has_older)],
    )?;
    Ok(())
}

pub(crate) fn set_has_older(conn: &Connection, id: &str, has_older: bool) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE conversation SET has_older = ?2 WHERE id = ?1",
        params![id, to_db_bool(has_older)],
    )?;
    Ok(())
}

pub(crate) fn has_older(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT has_older FROM conversation WHERE id = ?1",
        [id],
        |row| row.get::<_, i64>(0),
    )
    .optional()
    .map(|kept| kept.is_some_and(to_bool))
}

pub(crate) fn unload_all(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("UPDATE conversation SET tail_loaded = 0, has_older = 0", [])?;
    Ok(())
}

fn members(conn: &Connection, conversation_id: &str) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT member_id FROM conversation_member WHERE conversation_id = ?1 ORDER BY position",
    )?;
    let members = stmt
        .query_map([conversation_id], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(members)
}

fn conversation_of(row: &Row<'_>) -> rusqlite::Result<Conversation> {
    let last_message_ms: Option<i64> = row.get("last_message_ms")?;
    Ok(Conversation {
        id: row.get("id")?,
        kind: kind_of(row.get("kind")?),
        name: row.get("name")?,
        topic: row.get("topic")?,
        partner_id: row.get("partner_id")?,
        is_private: to_bool(row.get("is_private")?),
        last_server_sequence_id: whole(row.get("last_server_sequence_id")?),
        last_message_at: last_message_ms.map(crate::model::moment),
        member_ids: Vec::new(),
        favorite: to_bool(row.get("favorite")?),
        muted: to_bool(row.get("muted")?),
        last_read_server_sequence_id: whole(row.get("last_read_server_sequence_id")?),
        unread: count(row.get("unread")?),
        mentions: count(row.get("mentions")?),
    })
}

fn kind_code(kind: ConversationKind) -> i64 {
    match kind {
        ConversationKind::Channel => 1,
        ConversationKind::Direct => 2,
    }
}

fn kind_of(code: i64) -> ConversationKind {
    match code {
        2 => ConversationKind::Direct,
        _ => ConversationKind::Channel,
    }
}
