//! The members of the workspace, as the server last told of them.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::model::{Member, Presence};

const COLUMNS: &str = "id, name, full_name, title, email, presence, color, utc_offset";

/// Every member, in the order the server lists them.
pub(crate) fn all(conn: &Connection) -> rusqlite::Result<Vec<Member>> {
    let mut stmt = conn.prepare(&format!("SELECT {COLUMNS} FROM member ORDER BY rowid"))?;
    let members = stmt.query_map([], of_row)?.collect::<Result<_, _>>()?;
    Ok(members)
}

pub(crate) fn get(conn: &Connection, id: &str) -> rusqlite::Result<Option<Member>> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM member WHERE id = ?1"),
        [id],
        of_row,
    )
    .optional()
}

pub(crate) fn put(conn: &Connection, member: &Member) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO member (id, name, full_name, title, email, presence, color, utc_offset)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (id) DO UPDATE SET
             name = excluded.name,
             full_name = excluded.full_name,
             title = excluded.title,
             email = excluded.email,
             presence = excluded.presence,
             color = excluded.color,
             utc_offset = excluded.utc_offset",
        params![
            member.id,
            member.name,
            member.full_name,
            member.title,
            member.email,
            presence_code(member.presence),
            member.color as i64,
            member.utc_offset,
        ],
    )?;
    Ok(())
}

/// Makes the members what the server lists now; whoever is no longer in the
/// list is gone from the cache.
pub(crate) fn replace(conn: &Connection, members: &[Member]) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare("DELETE FROM member WHERE id = ?1")?;
    for gone in all(conn)?
        .into_iter()
        .map(|member| member.id)
        .filter(|id| !members.iter().any(|member| &member.id == id))
    {
        stmt.execute([gone])?;
    }
    for member in members {
        put(conn, member)?;
    }
    Ok(())
}

pub(crate) fn set_presence(
    conn: &Connection,
    id: &str,
    presence: Presence,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE member SET presence = ?2 WHERE id = ?1",
        params![id, presence_code(presence)],
    )?;
    Ok(())
}

fn of_row(row: &Row<'_>) -> rusqlite::Result<Member> {
    Ok(Member {
        id: row.get("id")?,
        name: row.get("name")?,
        full_name: row.get("full_name")?,
        title: row.get("title")?,
        email: row.get("email")?,
        presence: presence_of(row.get("presence")?),
        color: row.get::<_, i64>("color")? as u32,
        utc_offset: row.get("utc_offset")?,
    })
}

fn presence_code(presence: Presence) -> i64 {
    match presence {
        Presence::Active => 1,
        Presence::Away => 2,
        Presence::Offline => 0,
    }
}

fn presence_of(code: i64) -> Presence {
    match code {
        1 => Presence::Active,
        2 => Presence::Away,
        _ => Presence::Offline,
    }
}
