//! Messages: the log of a chat and the replies of its threads, each as far
//! as the client loaded it, and the messages of the user's still on their
//! way to the server. A message the server has not taken has no `seq`: those
//! are the queue of what is to be sent, oldest first.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Serialize, de::DeserializeOwned};

use crate::model::{Message, Timestamp, set_reaction};
use crate::store::{code, count, flag, whole};

use super::{conversation, receipt};

const COLUMNS: &str = "id, conversation_id, seq, thread_root_id, author_id, created_ms, \
     edited, deleted, text, reply_count, reply_authors, last_reply_ms, unread_replies, \
     recipients, reactions, failed, has_older_replies";

/// The log of the chat as far as the cache holds it: what the server took,
/// oldest first, then what is still on its way; and whether messages wait
/// before it.
pub(crate) fn log(
    conn: &Connection,
    conversation_id: &str,
) -> rusqlite::Result<(Vec<Message>, bool)> {
    let mut messages = accepted(
        conn,
        "conversation_id = ?1 AND thread_root_id IS NULL",
        conversation_id,
    )?;
    messages.extend(pending(conn, conversation_id, None)?);
    read_by(conn, &mut messages)?;
    let has_older = conversation::has_older(conn, conversation_id)?;
    Ok((messages, has_older))
}

/// The thread hanging on the message: its replies as far as the cache holds
/// them, oldest first; `None` when the root is not in the cache.
pub(crate) fn replies(
    conn: &Connection,
    root_id: &str,
) -> rusqlite::Result<Option<(Vec<Message>, bool)>> {
    let Some(conversation_id) = chat_of(conn, root_id)? else {
        return Ok(None);
    };
    let mut messages = accepted(conn, "thread_root_id = ?1", root_id)?;
    messages.extend(pending(conn, &conversation_id, Some(root_id))?);
    read_by(conn, &mut messages)?;
    let has_older = flag(column(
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
    read_by(conn, std::slice::from_mut(&mut message))?;
    Ok(Some(message))
}

/// Puts the message there as given, in the place of what was there under
/// its id. How much of a thread is cached is not the message's to say and
/// stays as it is.
pub(crate) fn put(conn: &Connection, message: &Message) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO message (id, conversation_id, seq, thread_root_id, author_id, created_ms,
            edited, deleted, text, reply_count, reply_authors, last_reply_ms, unread_replies,
            recipients, reactions, failed, has_older_replies)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 0)
         ON CONFLICT (id) DO UPDATE SET
             conversation_id = excluded.conversation_id,
             seq = excluded.seq,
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
             failed = excluded.failed",
        params![
            message.id,
            message.conversation_id,
            message.seq.map(|seq| seq as i64),
            message.thread_root_id,
            message.author_id,
            message.at.as_millis() as i64,
            code(message.edited),
            code(message.deleted),
            message.text,
            message.reply_count,
            packed(&message.reply_authors),
            message.last_reply_at.map(|at| at.as_millis() as i64),
            message.unread_replies,
            packed(&message.recipients),
            packed(&message.reactions),
            code(message.failed),
        ],
    )?;
    Ok(())
}

/// What the server made of a message that was on its way: the one that
/// waited under `sent_as` goes, this one takes its place. Tells which one
/// that was, for the UI to let go of it; `None` when nothing waited: the
/// stream brought a message the call had already brought.
pub(crate) fn accept(
    conn: &Connection,
    message: &Message,
    sent_as: &str,
) -> rusqlite::Result<Option<String>> {
    let waited = (!sent_as.is_empty())
        .then(|| {
            conn.execute(
                "DELETE FROM message WHERE id = ?1 AND seq IS NULL",
                [sent_as],
            )
        })
        .transpose()?
        .filter(|gone| *gone > 0)
        .map(|_| sent_as.to_owned());
    put(conn, message)?;
    Ok(waited)
}

/// The next message to send: the oldest that is on its way and was not
/// refused.
pub(crate) fn next_to_send(conn: &Connection) -> rusqlite::Result<Option<Message>> {
    conn.query_row(&sql(NEXT_TO_SEND), [], of_row).optional()
}

/// The server would not take the message, or would after all; `false` when
/// the server took it already.
pub(crate) fn set_failed(conn: &Connection, id: &str, failed: bool) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "UPDATE message SET failed = ?2 WHERE id = ?1 AND seq IS NULL",
        params![id, code(failed)],
    )? > 0)
}

/// Takes back a message that is still on its way; `false` when the server
/// took it already.
pub(crate) fn take_back(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    Ok(conn.execute("DELETE FROM message WHERE id = ?1 AND seq IS NULL", [id])? > 0)
}

/// Notes that the author took their text back.
pub(crate) fn set_deleted(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "UPDATE message SET deleted = 1, text = '', reactions = '[]' WHERE id = ?1",
        [id],
    )? > 0)
}

/// Sets whether `member` reacts with `emoji`; `false` when the message is
/// not in the cache.
pub(crate) fn react(
    conn: &Connection,
    id: &str,
    emoji: &str,
    member: &str,
    active: bool,
) -> rusqlite::Result<bool> {
    let Some(mut message) = get(conn, id)? else {
        return Ok(false);
    };
    set_reaction(&mut message.reactions, emoji, member, active);
    put(conn, &message)?;
    Ok(true)
}

/// The position of the oldest message the cache holds there: where a page
/// of older ones ends.
pub(crate) fn oldest(
    conn: &Connection,
    conversation_id: &str,
    thread_root_id: Option<&str>,
) -> rusqlite::Result<Option<u64>> {
    edge(conn, "MIN(seq)", conversation_id, thread_root_id)
}

/// The position of the newest message the cache holds there.
pub(crate) fn newest(
    conn: &Connection,
    conversation_id: &str,
    thread_root_id: Option<&str>,
) -> rusqlite::Result<Option<u64>> {
    edge(conn, "MAX(seq)", conversation_id, thread_root_id)
}

/// Takes what the server sent out of the log of the chat, as is done before
/// its newest page is put in; what is still on its way stays.
pub(crate) fn clear_log(conn: &Connection, conversation_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM message
         WHERE conversation_id = ?1 AND thread_root_id IS NULL AND seq IS NOT NULL",
        [conversation_id],
    )?;
    Ok(())
}

/// Takes what the server sent out of the thread, as is done before its
/// newest page of replies is put in.
pub(crate) fn clear_replies(conn: &Connection, root_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM message WHERE thread_root_id = ?1 AND seq IS NOT NULL",
        [root_id],
    )?;
    Ok(())
}

/// Whether the newest page of the thread's replies is in the cache.
pub(crate) fn replies_loaded(conn: &Connection, root_id: &str) -> rusqlite::Result<bool> {
    column(
        conn,
        root_id,
        "SELECT replies_loaded FROM message WHERE id = ?1",
    )
    .map(flag)
}

/// Notes that the newest page of the thread's replies is in the cache.
pub(crate) fn set_replies_loaded(conn: &Connection, root_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE message SET replies_loaded = 1 WHERE id = ?1",
        [root_id],
    )?;
    Ok(())
}

/// What the member's own messages are in the chat, or in the thread: the
/// ones whose fate the marks of the others decide.
pub(crate) fn own_in(
    conn: &Connection,
    conversation_id: &str,
    thread_root_id: Option<&str>,
    me: &str,
) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT id FROM message
         WHERE conversation_id = ?1 AND thread_root_id IS ?2 AND author_id = ?3
             AND seq IS NOT NULL
         ORDER BY seq",
    )?;
    let own = stmt
        .query_map(params![conversation_id, thread_root_id, me], |row| {
            row.get(0)
        })?
        .collect::<Result<_, _>>()?;
    Ok(own)
}

/// Notes whether replies wait before the ones the cache holds.
pub(crate) fn set_has_older_replies(
    conn: &Connection,
    root_id: &str,
    has_older: bool,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE message SET has_older_replies = ?2 WHERE id = ?1",
        params![root_id, code(has_older)],
    )?;
    Ok(())
}

/// Takes every message the server sent out of the cache: what is kept is
/// no longer known to be whole, and the server will be asked again. What is
/// still on its way is the user's and stays.
pub(crate) fn forget_taken(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM message WHERE seq IS NOT NULL", [])?;
    Ok(())
}

/// Leaves no chat with more than the last page of its log, and no thread
/// with more than the last page of its replies: what was scrolled back to
/// is asked for again when it is wanted again.
pub(crate) fn trim(conn: &Connection) -> rusqlite::Result<()> {
    // What loses something gains older messages to ask for.
    conn.execute(
        "UPDATE conversation SET has_older = 1
         WHERE id IN (
             SELECT conversation_id FROM message
             WHERE thread_root_id IS NULL AND seq IS NOT NULL
             GROUP BY conversation_id HAVING COUNT(*) > ?1)",
        [PAGE],
    )?;
    conn.execute(
        "DELETE FROM message WHERE id IN (
            SELECT id FROM (
                SELECT id,
                       ROW_NUMBER() OVER (
                           PARTITION BY conversation_id ORDER BY seq DESC) AS rank
                FROM message
                WHERE thread_root_id IS NULL AND seq IS NOT NULL)
            WHERE rank > ?1)",
        [PAGE],
    )?;
    conn.execute(
        "UPDATE message SET has_older_replies = 1
         WHERE id IN (
             SELECT thread_root_id FROM message
             WHERE thread_root_id IS NOT NULL AND seq IS NOT NULL
             GROUP BY thread_root_id HAVING COUNT(*) > ?1)",
        [PAGE],
    )?;
    conn.execute(
        "DELETE FROM message WHERE id IN (
            SELECT id FROM (
                SELECT id,
                       ROW_NUMBER() OVER (
                           PARTITION BY thread_root_id ORDER BY seq DESC) AS rank
                FROM message
                WHERE thread_root_id IS NOT NULL AND seq IS NOT NULL)
            WHERE rank > ?1)",
        [PAGE],
    )?;
    // A thread whose root went with the tail of its chat can no longer be
    // opened from the log.
    conn.execute(
        "DELETE FROM message
         WHERE thread_root_id IS NOT NULL
           AND thread_root_id NOT IN (SELECT id FROM message WHERE thread_root_id IS NULL)",
        [],
    )?;
    Ok(())
}

const PAGE: i64 = crate::PAGE as i64;

/// What the server took, wherever `where_is` says, oldest first.
pub(super) const ACCEPTED: &str =
    "SELECT {COLUMNS} FROM message WHERE {where_is} AND seq IS NOT NULL ORDER BY seq";
/// What is on its way in the chat, or in the thread, oldest first.
pub(super) const PENDING: &str = "SELECT {COLUMNS} FROM message
     WHERE conversation_id = ?1 AND thread_root_id IS ?2 AND seq IS NULL
     ORDER BY created_ms, rowid";
pub(super) const NEXT_TO_SEND: &str = "SELECT {COLUMNS} FROM message
     WHERE seq IS NULL AND failed = 0
     ORDER BY created_ms, rowid LIMIT 1";

/// The statement with its columns filled in.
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

fn edge(
    conn: &Connection,
    what: &str,
    conversation_id: &str,
    thread_root_id: Option<&str>,
) -> rusqlite::Result<Option<u64>> {
    conn.query_row(
        &format!(
            "SELECT {what} FROM message
             WHERE conversation_id = ?1 AND thread_root_id IS ?2 AND seq IS NOT NULL"
        ),
        params![conversation_id, thread_root_id],
        |row| row.get::<_, Option<i64>>(0),
    )
    .map(|edge| edge.map(whole))
}

fn chat_of(conn: &Connection, message_id: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT conversation_id FROM message WHERE id = ?1",
        [message_id],
        |row| row.get(0),
    )
    .optional()
}

fn column(conn: &Connection, key: &str, sql: &str) -> rusqlite::Result<i64> {
    conn.query_row(sql, [key], |row| row.get(0))
}

/// Fills in who has read the messages of the author's own; all of them are
/// of one chat.
fn read_by(conn: &Connection, messages: &mut [Message]) -> rusqlite::Result<()> {
    if !messages
        .iter()
        .any(|message| !message.recipients.is_empty())
    {
        return Ok(());
    }
    let reads = receipt::of_chat(conn, &messages[0].conversation_id)?;
    for message in messages {
        let thread = message.thread_root_id.clone().unwrap_or_default();
        let seq = message.seq.unwrap_or(0);
        message.read_by = message
            .recipients
            .iter()
            .filter(|member| {
                reads
                    .get(&thread)
                    .and_then(|marks| marks.get(*member))
                    .is_some_and(|up_to| *up_to >= seq)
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
        seq: row.get::<_, Option<i64>>("seq")?.map(whole),
        at: Timestamp::from_millis(whole(row.get("created_ms")?)),
        text: row.get("text")?,
        edited: flag(row.get("edited")?),
        deleted: flag(row.get("deleted")?),
        reactions: unpacked(&row.get::<_, String>("reactions")?),
        reply_count: count(row.get("reply_count")?),
        reply_authors: unpacked(&row.get::<_, String>("reply_authors")?),
        last_reply_at: last_reply_ms
            .filter(|ms| *ms > 0)
            .map(|ms| Timestamp::from_millis(whole(ms))),
        unread_replies: count(row.get("unread_replies")?),
        recipients: unpacked(&row.get::<_, String>("recipients")?),
        read_by: Vec::new(),
        failed: flag(row.get("failed")?),
    })
}

/// A list as one column keeps it.
fn packed<T: Serialize>(list: &[T]) -> String {
    serde_json::to_string(list).unwrap_or_else(|error| {
        tracing::error!(%error, "a list could not be packed");
        "[]".into()
    })
}

/// The list a column keeps; what cannot be understood is read as nothing.
fn unpacked<T: DeserializeOwned + Default>(text: &str) -> T {
    serde_json::from_str(text).unwrap_or_else(|error| {
        tracing::warn!(%error, "a column holds what cannot be understood");
        T::default()
    })
}
