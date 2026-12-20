// A version is added below the last one and never changed: an older cache is brought up to date when it is opened.

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

pub(super) fn bring_to_date(conn: &mut Connection) -> Result<(), rusqlite_migration::Error> {
    Migrations::new(vec![M::up(V1), M::up(V2)]).to_latest(conn)
}

pub(super) const V1: &str = r#"
-- Whose cache this is, and how far it got.
CREATE TABLE account (
    id                   INTEGER PRIMARY KEY CHECK (id = 1),
    user_id              TEXT NOT NULL,
    workspace_id         TEXT NOT NULL,
    workspace_name       TEXT NOT NULL DEFAULT '',
    -- The last position of the member's event stream that is in the tables.
    stream_seq           INTEGER NOT NULL DEFAULT 0,
    -- The chat the UI had open; it is opened again.
    open_conversation_id TEXT
);

-- The members of the workspace, in the order the server lists them: the row
-- number of a plain table keeps it.
CREATE TABLE member (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    full_name  TEXT NOT NULL,
    title      TEXT NOT NULL,
    email      TEXT NOT NULL,
    presence   INTEGER NOT NULL,
    color      INTEGER NOT NULL,
    utc_offset INTEGER NOT NULL
);

-- The chats the member takes part in, as they see them; the order of the
-- server again.
CREATE TABLE conversation (
    id              TEXT PRIMARY KEY,
    kind            INTEGER NOT NULL,
    name            TEXT NOT NULL,
    topic           TEXT NOT NULL,
    partner_id      TEXT,
    is_private      INTEGER NOT NULL,
    last_seq        INTEGER NOT NULL DEFAULT 0,
    last_message_ms INTEGER,
    favorite        INTEGER NOT NULL DEFAULT 0,
    muted           INTEGER NOT NULL DEFAULT 0,
    last_read_seq   INTEGER NOT NULL DEFAULT 0,
    unread          INTEGER NOT NULL DEFAULT 0,
    mentions        INTEGER NOT NULL DEFAULT 0,
    -- What of the chat the `message` table holds: `tail_loaded` once the
    -- newest page of its log is there, `has_older` while messages wait
    -- before what is there.
    tail_loaded     INTEGER NOT NULL DEFAULT 0,
    has_older       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE conversation_member (
    conversation_id TEXT NOT NULL REFERENCES conversation(id) ON DELETE CASCADE,
    -- Where the server lists them.
    position        INTEGER NOT NULL,
    member_id       TEXT NOT NULL,
    PRIMARY KEY (conversation_id, position)
) WITHOUT ROWID;

CREATE TABLE message (
    id                TEXT PRIMARY KEY,
    conversation_id   TEXT NOT NULL REFERENCES conversation(id) ON DELETE CASCADE,
    -- NULL until the server has taken the message: those are what is to be
    -- sent, oldest first.
    seq               INTEGER,
    -- NULL for a top-level message.
    thread_root_id    TEXT,
    -- No reference to a member: what whoever left the workspace wrote stays.
    author_id         TEXT NOT NULL,
    created_ms        INTEGER NOT NULL,
    edited            INTEGER NOT NULL DEFAULT 0,
    deleted           INTEGER NOT NULL DEFAULT 0,
    text              TEXT NOT NULL,
    reply_count       INTEGER NOT NULL DEFAULT 0,
    reply_authors     TEXT NOT NULL DEFAULT '[]',
    last_reply_ms     INTEGER,
    unread_replies    INTEGER NOT NULL DEFAULT 0,
    -- Who the message is for; the author's own only.
    recipients        TEXT NOT NULL DEFAULT '[]',
    -- In the order to show them in.
    reactions         TEXT NOT NULL DEFAULT '[]',
    -- The server would not take it.
    failed            INTEGER NOT NULL DEFAULT 0,
    -- Whether replies wait before the ones the table holds, and whether the
    -- newest page of them is in the table: replies of a thread are kept only
    -- from when its panel was opened.
    has_older_replies INTEGER NOT NULL DEFAULT 0,
    replies_loaded    INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX message_tail
    ON message (conversation_id, seq) WHERE thread_root_id IS NULL;
CREATE INDEX message_replies
    ON message (thread_root_id, seq) WHERE thread_root_id IS NOT NULL;
CREATE INDEX message_pending
    ON message (created_ms) WHERE seq IS NULL;

-- How far each member has read in each chat, and in each thread of it.
CREATE TABLE read_receipt (
    conversation_id TEXT NOT NULL REFERENCES conversation(id) ON DELETE CASCADE,
    -- Empty for the chat itself.
    thread_root_id  TEXT NOT NULL,
    member_id       TEXT NOT NULL,
    up_to_seq       INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, thread_root_id, member_id)
) WITHOUT ROWID;
"#;

const V2: &str = r#"
-- The server numbers all it sends from one counter: the numbers mean the same in every table.
ALTER TABLE account RENAME COLUMN stream_seq TO server_sequence_id;
ALTER TABLE conversation RENAME COLUMN last_seq TO last_server_sequence_id;
ALTER TABLE conversation RENAME COLUMN last_read_seq TO last_read_server_sequence_id;
ALTER TABLE message RENAME COLUMN seq TO server_sequence_id;
ALTER TABLE read_receipt RENAME COLUMN up_to_seq TO up_to_server_sequence_id;

-- The old numbers counted in each chat apart, and for each member apart: they
-- cannot be told over. What was numbered is let go — the server sends it again
-- from a snapshot — while what is still on its way is the member's and stays.
DELETE FROM message WHERE server_sequence_id IS NOT NULL;
DELETE FROM read_receipt;
UPDATE conversation
   SET last_server_sequence_id = 0, last_read_server_sequence_id = 0,
       unread = 0, mentions = 0, tail_loaded = 0, has_older = 0;
UPDATE account SET server_sequence_id = 0;
"#;
