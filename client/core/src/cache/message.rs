// A message the server has not taken has no `server_sequence_id`: those are the queue of what is to be sent, oldest first.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Serialize, de::DeserializeOwned};

use crate::cache::{count, to_bool, to_db_bool, whole};
use crate::model::{Message, moment, set_reaction};

use super::{conversation, receipt};

const COLUMNS: &str = "id, conversation_id, server_sequence_id, thread_root_id, author_id, created_ms, \
     edited, deleted, text, reply_count, reply_authors, last_reply_ms, unread_replies, \
     recipients, reactions, failed, has_older_replies";

pub(crate) fn chat(
    conn: &Connection,
    conversation_id: &str,
) -> rusqlite::Result<(Vec<Message>, bool)> {
    let mut messages = accepted(
        conn,
        "conversation_id = ?1 AND thread_root_id IS NULL",
        conversation_id,
    )?;
    messages.extend(pending(conn, conversation_id, None)?);
    fill_read_by(conn, &mut messages)?;
    let has_older = conversation::has_older(conn, conversation_id)?;
    Ok((messages, has_older))
}

pub(crate) fn replies(
    conn: &Connection,
    root_id: &str,
) -> rusqlite::Result<Option<(Vec<Message>, bool)>> {
    let Some(conversation_id) = conversation_of(conn, root_id)? else {
        return Ok(None);
    };
    let mut messages = accepted(conn, "thread_root_id = ?1", root_id)?;
    messages.extend(pending(conn, &conversation_id, Some(root_id))?);
    fill_read_by(conn, &mut messages)?;
    let has_older = to_bool(int_column(
        conn,
        root_id,
        "SELECT has_older_replies FROM message WHERE id = ?1",
    )?);
    Ok(Some((messages, has_older)))
}

pub(crate) fn get(conn: &Connection, id: &str) -> rusqlite::Result<Option<Message>> {
    let Some(mut message) = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM message WHERE id = ?1"),
            [id],
            of_row,
        )
        .optional()?
    else {
        return Ok(None);
    };
    fill_read_by(conn, std::slice::from_mut(&mut message))?;
    Ok(Some(message))
}

/// `gate` says which row may go in; what is there under its id is replaced.
fn upsert(conn: &Connection, message: &Message, gate: &str) -> rusqlite::Result<usize> {
    conn.execute(
        &format!(
            "INSERT INTO message (id, conversation_id, server_sequence_id, thread_root_id, author_id, created_ms,
                edited, deleted, text, reply_count, reply_authors, last_reply_ms, unread_replies,
                recipients, reactions, failed, has_older_replies)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 0
             {gate}
             ON CONFLICT (id) DO UPDATE SET
                 conversation_id = excluded.conversation_id,
                 server_sequence_id = excluded.server_sequence_id,
                 thread_root_id = excluded.thread_root_id,
                 author_id = excluded.author_id,
                 created_ms = excluded.created_ms,
                 edited = excluded.edited,
                 deleted = excluded.deleted,
                 text = excluded.text,
                 reply_count = excluded.reply_count,
                 reply_authors = excluded.reply_authors,
                 last_reply_ms = excluded.last_reply_ms,
                 unread_replies = excluded.unread_replies,
                 recipients = excluded.recipients,
                 reactions = excluded.reactions,
                 failed = excluded.failed"
        ),
        params![
            message.id,
            message.conversation_id,
            message.server_sequence_id.map(|number| number as i64),
            message.thread_root_id,
            message.author_id,
            message.created_at.as_millisecond(),
            to_db_bool(message.edited),
            to_db_bool(message.deleted),
            message.text,
            message.reply_count,
            packed(&message.reply_authors),
            message.last_reply_at.map(|at| at.as_millisecond()),
            message.unread_replies,
            packed(&message.recipients),
            packed(&message.reactions),
            to_db_bool(message.failed),
        ],
    )
}

pub(crate) fn put(conn: &Connection, message: &Message) -> rusqlite::Result<()> {
    // The `WHERE` is what tells the parser that the `ON` is the upsert's.
    upsert(conn, message, "WHERE true").map(|_| ())
}

/// A message as it came from the server: kept only where the cache can show it — the tail of
/// its chat or the page of its thread is there, and it is not before what they hold.
/// Says whether it was kept; of a chat or a thread the cache does not hold, nothing is.
pub(crate) fn keep_new(conn: &Connection, message: &Message) -> rusqlite::Result<bool> {
    let shown = match message.thread_root_id.as_deref() {
        None => "EXISTS (SELECT 1 FROM conversation WHERE id = ?2 AND tail_loaded = 1)",
        Some(_) => "EXISTS (SELECT 1 FROM message WHERE id = ?4 AND replies_loaded = 1)",
    };
    let oldest = "SELECT MIN(server_sequence_id) FROM message
        WHERE conversation_id = ?2 AND thread_root_id IS ?4 AND server_sequence_id IS NOT NULL";
    let gate = format!("WHERE {shown} AND (?3 IS NULL OR ?3 >= COALESCE(({oldest}), 0))");
    Ok(upsert(conn, message, &gate)? > 0)
}

/// What the server tells of a message again: takes the place of what the cache held and adds
/// nothing. Says whether anything was there.
pub(crate) fn update_message(conn: &Connection, message: &Message) -> rusqlite::Result<bool> {
    Ok(upsert(
        conn,
        message,
        "WHERE EXISTS (SELECT 1 FROM message WHERE id = ?1)",
    )? > 0)
}

pub(crate) fn accept_message(
    conn: &Connection,
    message: &Message,
    sent_as: &str,
) -> rusqlite::Result<Option<String>> {
    let waited = (!sent_as.is_empty())
        .then(|| {
            conn.execute(
                "DELETE FROM message WHERE id = ?1 AND server_sequence_id IS NULL",
                [sent_as],
            )
        })
        .transpose()?
        .filter(|gone| *gone > 0)
        .map(|_| sent_as.to_owned());
    put(conn, message)?;
    Ok(waited)
}

pub(crate) fn next_pending(conn: &Connection) -> rusqlite::Result<Option<Message>> {
    conn.query_row(&sql(NEXT_PENDING), [], of_row).optional()
}

pub(crate) fn set_failed(conn: &Connection, id: &str, failed: bool) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "UPDATE message SET failed = ?2 WHERE id = ?1 AND server_sequence_id IS NULL",
        params![id, to_db_bool(failed)],
    )? > 0)
}

pub(crate) fn discard_pending(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "DELETE FROM message WHERE id = ?1 AND server_sequence_id IS NULL",
        [id],
    )? > 0)
}

/// The message as it stands now; `None` when the cache does not hold it.
pub(crate) fn set_deleted(conn: &Connection, id: &str) -> rusqlite::Result<Option<Message>> {
    let gone = conn.execute(
        "UPDATE message SET deleted = 1, text = '', reactions = '[]' WHERE id = ?1",
        [id],
    )?;
    if gone == 0 {
        return Ok(None);
    }
    get(conn, id)
}

/// The message as it stands now; `None` when the cache does not hold it.
pub(crate) fn react(
    conn: &Connection,
    id: &str,
    emoji: &str,
    member: &str,
    active: bool,
) -> rusqlite::Result<Option<Message>> {
    let Some(mut message) = get(conn, id)? else {
        return Ok(None);
    };
    set_reaction(&mut message.reactions, emoji, member, active);
    put(conn, &message)?;
    Ok(Some(message))
}

pub(crate) fn oldest_server_sequence_id(
    conn: &Connection,
    conversation_id: &str,
    thread_root_id: Option<&str>,
) -> rusqlite::Result<Option<u64>> {
    edge_server_sequence_id(
        conn,
        "MIN(server_sequence_id)",
        conversation_id,
        thread_root_id,
    )
}

pub(crate) fn newest_server_sequence_id(
    conn: &Connection,
    conversation_id: &str,
    thread_root_id: Option<&str>,
) -> rusqlite::Result<Option<u64>> {
    edge_server_sequence_id(
        conn,
        "MAX(server_sequence_id)",
        conversation_id,
        thread_root_id,
    )
}

/// SQLite counts to `i64`: what lies beyond is as good as everything.
fn in_sql(number: u64) -> i64 {
    number.min(i64::MAX as u64) as i64
}

/// Up to `up_to_server_sequence_id`: what came later than the page stays.
pub(crate) fn clear_chat(
    conn: &Connection,
    conversation_id: &str,
    up_to_server_sequence_id: u64,
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM message
         WHERE conversation_id = ?1 AND thread_root_id IS NULL AND server_sequence_id IS NOT NULL AND server_sequence_id <= ?2",
        params![conversation_id, in_sql(up_to_server_sequence_id)],
    )?;
    Ok(())
}

/// Up to `up_to_server_sequence_id`: what came later than the page stays.
pub(crate) fn clear_replies(
    conn: &Connection,
    root_id: &str,
    up_to_server_sequence_id: u64,
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM message WHERE thread_root_id = ?1 AND server_sequence_id IS NOT NULL AND server_sequence_id <= ?2",
        params![root_id, in_sql(up_to_server_sequence_id)],
    )?;
    Ok(())
}

/// Of a root the cache does not hold, nothing is.
pub(crate) fn replies_loaded(conn: &Connection, root_id: &str) -> rusqlite::Result<bool> {
    int_column(
        conn,
        root_id,
        "SELECT replies_loaded FROM message WHERE id = ?1",
    )
    .optional()
    .map(|kept| kept.is_some_and(to_bool))
}

pub(crate) fn set_replies_loaded(conn: &Connection, root_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE message SET replies_loaded = 1 WHERE id = ?1",
        [root_id],
    )?;
    Ok(())
}

/// The member's own messages there, as they stand, oldest first.
pub(crate) fn own_messages(
    conn: &Connection,
    conversation_id: &str,
    thread_root_id: Option<&str>,
    me: &str,
) -> rusqlite::Result<Vec<Message>> {
    let mut stmt = conn.prepare(&sql("SELECT {COLUMNS} FROM message
         WHERE conversation_id = ?1 AND thread_root_id IS ?2 AND author_id = ?3
             AND server_sequence_id IS NOT NULL
         ORDER BY server_sequence_id"))?;
    let mut own: Vec<Message> = stmt
        .query_map(params![conversation_id, thread_root_id, me], of_row)?
        .collect::<Result<_, _>>()?;
    fill_read_by(conn, &mut own)?;
    Ok(own)
}

pub(crate) fn set_has_older_replies(
    conn: &Connection,
    root_id: &str,
    has_older: bool,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE message SET has_older_replies = ?2 WHERE id = ?1",
        params![root_id, to_db_bool(has_older)],
    )?;
    Ok(())
}

pub(crate) fn drop_accepted(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM message WHERE server_sequence_id IS NOT NULL",
        [],
    )?;
    Ok(())
}

/// Leaves no chat or thread with more than its last page.
pub(crate) fn trim(conn: &Connection) -> rusqlite::Result<()> {
    // What loses something gains older messages to ask for.
    conn.execute(
        "UPDATE conversation SET has_older = 1
         WHERE id IN (
             SELECT conversation_id FROM message
             WHERE thread_root_id IS NULL AND server_sequence_id IS NOT NULL
             GROUP BY conversation_id HAVING COUNT(*) > ?1)",
        [PAGE],
    )?;
    conn.execute(
        "DELETE FROM message WHERE id IN (
            SELECT id FROM (
                SELECT id,
                       ROW_NUMBER() OVER (
                           PARTITION BY conversation_id ORDER BY server_sequence_id DESC) AS rank
                FROM message
                WHERE thread_root_id IS NULL AND server_sequence_id IS NOT NULL)
            WHERE rank > ?1)",
        [PAGE],
    )?;
    conn.execute(
        "UPDATE message SET has_older_replies = 1
         WHERE id IN (
             SELECT thread_root_id FROM message
             WHERE thread_root_id IS NOT NULL AND server_sequence_id IS NOT NULL
             GROUP BY thread_root_id HAVING COUNT(*) > ?1)",
        [PAGE],
    )?;
    conn.execute(
        "DELETE FROM message WHERE id IN (
            SELECT id FROM (
                SELECT id,
                       ROW_NUMBER() OVER (
                           PARTITION BY thread_root_id ORDER BY server_sequence_id DESC) AS rank
                FROM message
                WHERE thread_root_id IS NOT NULL AND server_sequence_id IS NOT NULL)
            WHERE rank > ?1)",
        [PAGE],
    )?;
    // A thread whose root went with the tail of its chat can no longer be
    // opened from the chat.
    conn.execute(
        "DELETE FROM message
         WHERE thread_root_id IS NOT NULL
           AND thread_root_id NOT IN (SELECT id FROM message WHERE thread_root_id IS NULL)",
        [],
    )?;
    Ok(())
}

const PAGE: i64 = crate::core::PAGE as i64;

pub(super) const ACCEPTED: &str = "SELECT {COLUMNS} FROM message WHERE {where_is} AND server_sequence_id IS NOT NULL ORDER BY server_sequence_id";
pub(super) const PENDING: &str = "SELECT {COLUMNS} FROM message
     WHERE conversation_id = ?1 AND thread_root_id IS ?2 AND server_sequence_id IS NULL
     ORDER BY created_ms, rowid";
pub(super) const NEXT_PENDING: &str = "SELECT {COLUMNS} FROM message
     WHERE server_sequence_id IS NULL AND failed = 0
     ORDER BY created_ms, rowid LIMIT 1";

pub(super) fn sql(statement: &str) -> String {
    statement.replace("{COLUMNS}", COLUMNS)
}

fn accepted(conn: &Connection, where_is: &str, key: &str) -> rusqlite::Result<Vec<Message>> {
    let mut stmt = conn.prepare(&sql(&ACCEPTED.replace("{where_is}", where_is)))?;
    let messages = stmt.query_map([key], of_row)?.collect::<Result<_, _>>()?;
    Ok(messages)
}

fn pending(
    conn: &Connection,
    conversation_id: &str,
    thread_root_id: Option<&str>,
) -> rusqlite::Result<Vec<Message>> {
    let mut stmt = conn.prepare(&sql(PENDING))?;
    let messages = stmt
        .query_map(params![conversation_id, thread_root_id], of_row)?
        .collect::<Result<_, _>>()?;
    Ok(messages)
}

fn edge_server_sequence_id(
    conn: &Connection,
    what: &str,
    conversation_id: &str,
    thread_root_id: Option<&str>,
) -> rusqlite::Result<Option<u64>> {
    conn.query_row(
        &format!(
            "SELECT {what} FROM message
             WHERE conversation_id = ?1 AND thread_root_id IS ?2 AND server_sequence_id IS NOT NULL"
        ),
        params![conversation_id, thread_root_id],
        |row| row.get::<_, Option<i64>>(0),
    )
    .map(|edge| edge.map(whole))
}

fn conversation_of(conn: &Connection, message_id: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT conversation_id FROM message WHERE id = ?1",
        [message_id],
        |row| row.get(0),
    )
    .optional()
}

fn int_column(conn: &Connection, key: &str, sql: &str) -> rusqlite::Result<i64> {
    conn.query_row(sql, [key], |row| row.get(0))
}

/// All of them are of one chat.
fn fill_read_by(conn: &Connection, messages: &mut [Message]) -> rusqlite::Result<()> {
    if !messages
        .iter()
        .any(|message| !message.recipients.is_empty())
    {
        return Ok(());
    }
    let reads = receipt::marks_of_chat(conn, &messages[0].conversation_id)?;
    for message in messages {
        let thread = message.thread_root_id.clone().unwrap_or_default();
        let number = message.server_sequence_id.unwrap_or(0);
        message.read_by = message
            .recipients
            .iter()
            .filter(|member| {
                reads
                    .get(&thread)
                    .and_then(|marks| marks.get(*member))
                    .is_some_and(|up_to| *up_to >= number)
            })
            .cloned()
            .collect();
    }
    Ok(())
}

fn of_row(row: &Row<'_>) -> rusqlite::Result<Message> {
    let last_reply_ms: Option<i64> = row.get("last_reply_ms")?;
    Ok(Message {
        id: row.get("id")?,
        conversation_id: row.get("conversation_id")?,
        thread_root_id: row.get("thread_root_id")?,
        author_id: row.get("author_id")?,
        server_sequence_id: row.get::<_, Option<i64>>("server_sequence_id")?.map(whole),
        created_at: moment(row.get("created_ms")?),
        text: row.get("text")?,
        edited: to_bool(row.get("edited")?),
        deleted: to_bool(row.get("deleted")?),
        reactions: unpacked(&row.get::<_, String>("reactions")?),
        reply_count: count(row.get("reply_count")?),
        reply_authors: unpacked(&row.get::<_, String>("reply_authors")?),
        last_reply_at: last_reply_ms.filter(|ms| *ms > 0).map(moment),
        unread_replies: count(row.get("unread_replies")?),
        recipients: unpacked(&row.get::<_, String>("recipients")?),
        read_by: Vec::new(),
        failed: to_bool(row.get("failed")?),
    })
}

fn packed<T: Serialize>(list: &[T]) -> String {
    serde_json::to_string(list).unwrap_or_else(|error| {
        tracing::error!(%error, "a list could not be packed");
        "[]".into()
    })
}

/// What cannot be understood is read as nothing.
fn unpacked<T: DeserializeOwned + Default>(text: &str) -> T {
    serde_json::from_str(text).unwrap_or_else(|error| {
        tracing::warn!(%error, "a column holds what cannot be understood");
        T::default()
    })
}
