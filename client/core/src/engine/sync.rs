//! Applying what the server streams to the cache, one event at a time, and
//! taking note of what the UI has to be told of. The caller puts a whole
//! batch through one transaction, with the position of the stream it was
//! applied up to.

use std::time::Duration;

use rusqlite::Connection;
use spider_proto::spider::v1;
use spider_proto::spider::v1::event_envelope::Event;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;

use super::stream::FromStream;
use super::view::{Open, Place, Typing, View};
use super::{Engine, Tell};
use crate::error::Error;
use crate::model::{Conversation, Member, moment};
use crate::store::{account, conversation, member, message, receipt};
use crate::{Change, wire};
use jiff::Timestamp;

/// Whether the stream goes on from here, or the client has to start over.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Flow {
    GoOn,
    StartOver,
}

/// What a batch changed where the UI is looking.
#[derive(Default)]
pub(super) struct Touched {
    /// Messages of the open chat's log whose row changed.
    pub log: Vec<String>,
    /// What waited in the open chat's log and is gone: taken by the server,
    /// or taken back.
    pub log_gone: Vec<String>,
    /// Messages of the open thread whose row changed.
    pub thread: Vec<String>,
    /// What waited in the open thread and is gone.
    pub thread_gone: Vec<String>,
    /// The stream brought the client in step: a snapshot came, or a replay
    /// ended.
    pub synced: bool,
    /// Who is typing where, until when, in milliseconds since the Unix epoch.
    pub typing: Vec<(Place, String, i64)>,
    /// Places where somebody else wrote something new.
    pub fresh: Vec<Place>,
}

/// Applies the event to the cache. Everything it keeps is what the event
/// says, whole: applying it again changes nothing.
pub(super) fn apply(
    view: &View,
    me: &str,
    db: &Connection,
    envelope: &v1::EventEnvelope,
    changes: &mut Vec<Change>,
    touched: &mut Touched,
) -> rusqlite::Result<Flow> {
    match envelope.event.as_ref() {
        Some(Event::Ready(ready)) => snapshot(db, ready, changes, touched)?,
        Some(Event::CaughtUp(_)) => touched.synced = true,
        Some(Event::ResyncRequired(_)) => return Ok(Flow::StartOver),
        Some(Event::MessageNew(new)) => came(view, me, db, new, touched)?,
        Some(Event::MessageUpdated(updated)) => changed(view, db, updated, touched)?,
        Some(Event::MessageDeleted(gone)) => {
            if message::set_deleted(db, &gone.id)? {
                shows(view, db, &gone.id, touched)?;
            }
        }
        Some(Event::ReactionSet(set)) => {
            if message::react(db, &set.message_id, &set.emoji, &set.member_id, set.active)? {
                shows(view, db, &set.message_id, touched)?;
            }
        }
        Some(Event::ReadReceipt(mark)) => read(view, me, db, mark, touched)?,
        Some(Event::ConversationUpdated(told)) => conversation_updated(db, told, changes)?,
        Some(Event::ConversationRemoved(gone)) => {
            conversation::remove(db, &gone.conversation_id)?;
            changes.push(Change::ConversationRemoved(gone.conversation_id.clone()));
        }
        Some(Event::Typing(typing)) => touched.typing.push((
            Place {
                conversation_id: typing.conversation_id.clone(),
                thread_root_id: (!typing.thread_root_id.is_empty())
                    .then(|| typing.thread_root_id.clone()),
            },
            typing.member_id.clone(),
            typing.until_ms,
        )),
        Some(Event::PresenceChanged(presence)) => {
            member::set_presence(db, &presence.member_id, wire::presence(presence.presence))?;
            told_of(db, &presence.member_id, changes)?;
        }
        Some(Event::MemberUpdated(told)) => {
            if let Some(from) = &told.member {
                let member = wire::member(from);
                member::put(db, &member)?;
                changes.push(Change::MemberUpdated(member));
            }
        }
        None => {}
    }
    Ok(Flow::GoOn)
}

/// The state as it stands takes the place of what was kept: everybody, the
/// chats and the marks are what the server lists now.
fn snapshot(
    db: &Connection,
    ready: &v1::ReadyEvent,
    changes: &mut Vec<Change>,
    touched: &mut Touched,
) -> rusqlite::Result<()> {
    let listed: Vec<Member> = ready.members.iter().map(wire::member).collect();
    // The member is in it whatever the list says: the cache belongs to them.
    let members = match &ready.me {
        Some(me) if !listed.iter().any(|member| member.id == me.id) => {
            std::iter::once(wire::member(me)).chain(listed).collect()
        }
        _ => listed,
    };
    member::replace(db, &members)?;
    let conversations: Vec<Conversation> =
        ready.conversations.iter().map(wire::conversation).collect();
    conversation::replace(db, &conversations)?;
    let account = account::get(db)?;
    if let Some(workspace) = ready
        .workspaces
        .iter()
        .find(|workspace| workspace.id == account.workspace_id)
    {
        account::set_workspace_name(db, &workspace.name)?;
    }
    receipt::clear(db)?;
    for mark in &ready.receipts {
        receipt::put(
            db,
            &mark.conversation_id,
            &mark.thread_root_id,
            &mark.member_id,
            mark.up_to_seq,
        )?;
    }
    changes.push(Change::MemberList(members));
    changes.push(Change::ConversationList(conversations));
    touched.synced = true;
    Ok(())
}

/// A message came. Only what the UI can show is kept: the log of a chat
/// whose newest page is cached, and the replies of a thread that was opened
/// — and of them only what comes at the end, for what is older than their
/// oldest came in a page that was not brought. What the member sent is
/// theirs whatever chat it is in.
fn came(
    view: &View,
    me: &str,
    db: &Connection,
    new: &v1::MessageNewEvent,
    touched: &mut Touched,
) -> rusqlite::Result<()> {
    let Some(from) = &new.message else {
        return Ok(());
    };
    let row = wire::message(from);
    if from.client_message_id.is_empty() {
        let thread_root_id = row.thread_root_id.as_deref();
        let kept = match thread_root_id {
            Some(root) => message::replies_loaded(db, root)?,
            None => conversation::is_loaded(db, &row.conversation_id)?,
        };
        if !kept {
            return Ok(());
        }
        let oldest = message::oldest(db, &row.conversation_id, thread_root_id)?;
        if row
            .seq
            .is_some_and(|seq| oldest.is_some_and(|oldest| seq < oldest))
        {
            return Ok(());
        }
        message::put(db, &row)?;
    } else {
        // Of a chat the cache let go — the member left it, or a snapshot came
        // without it — nothing is kept: an echo does not bring the chat back.
        if conversation::get(db, &row.conversation_id)?.is_none() {
            return Ok(());
        }
        // What the server made of a message of the member's takes the place
        // of what waited for it.
        let waited =
            message::get(db, &from.client_message_id)?.filter(|waited| waited.seq.is_none());
        if let Some(waited) = &waited {
            let gone = if waited.is_reply() {
                &mut touched.thread_gone
            } else {
                &mut touched.log_gone
            };
            gone.push(waited.id.clone());
        }
        message::accept(db, &row, &from.client_message_id)?;
    }
    shows(view, db, &row.id, touched)?;
    if row.author_id != me {
        touched.fresh.push(Place {
            conversation_id: row.conversation_id.clone(),
            thread_root_id: row.thread_root_id.clone(),
        });
    }
    Ok(())
}

/// A message changed. What the cache does not hold is not added by it: that
/// came in a chat the client had not opened.
fn changed(
    view: &View,
    db: &Connection,
    updated: &v1::MessageUpdatedEvent,
    touched: &mut Touched,
) -> rusqlite::Result<()> {
    let Some(from) = &updated.message else {
        return Ok(());
    };
    if message::get(db, &from.id)?.is_none() {
        return Ok(());
    }
    let row = wire::message(from);
    message::put(db, &row)?;
    shows(view, db, &row.id, touched)
}

/// A mark moved. Only the fate of the member's own messages moves with it,
/// and only in the place the mark is for.
fn read(
    view: &View,
    me: &str,
    db: &Connection,
    mark: &v1::ReadReceiptEvent,
    touched: &mut Touched,
) -> rusqlite::Result<()> {
    receipt::put(
        db,
        &mark.conversation_id,
        &mark.thread_root_id,
        &mark.member_id,
        mark.up_to_seq,
    )?;
    let thread = (!mark.thread_root_id.is_empty()).then(|| mark.thread_root_id.clone());
    let Some(place) = view
        .open
        .as_ref()
        .filter(|open| open.conversation_id == mark.conversation_id)
        .and_then(|open| open.place(thread))
    else {
        return Ok(());
    };
    let own = message::own_in(
        db,
        &place.conversation_id,
        place.thread_root_id.as_deref(),
        me,
    )?;
    let shown = if place.thread_root_id.is_some() {
        &mut touched.thread
    } else {
        &mut touched.log
    };
    shown.extend(own);
    Ok(())
}

/// Notes that the row of the message changed, for wherever the UI shows it.
fn shows(view: &View, db: &Connection, id: &str, touched: &mut Touched) -> rusqlite::Result<()> {
    let Some(row) = message::get(db, id)? else {
        return Ok(());
    };
    let Some(open) = &view.open else {
        return Ok(());
    };
    if open.conversation_id != row.conversation_id {
        return Ok(());
    }
    if let Some(root) = &row.thread_root_id {
        if open.thread_root_id.as_ref() == Some(root) {
            touched.thread.push(id.to_owned());
        }
    } else {
        touched.log.push(id.to_owned());
        // The root of the open thread is shown beside the log as well.
        if open.thread_root_id.as_deref() == Some(id) {
            touched.thread.push(id.to_owned());
        }
    }
    Ok(())
}

fn conversation_updated(
    db: &Connection,
    told: &v1::ConversationUpdatedEvent,
    changes: &mut Vec<Change>,
) -> rusqlite::Result<()> {
    if let Some(from) = &told.conversation {
        let conversation = wire::conversation(from);
        conversation::put(db, &conversation)?;
        changes.push(Change::ConversationUpdated(conversation));
    }
    Ok(())
}

/// Tells the UI of the member as the cache has them now.
fn told_of(db: &Connection, id: &str, changes: &mut Vec<Change>) -> rusqlite::Result<()> {
    if let Some(member) = member::get(db, id)? {
        changes.push(Change::MemberUpdated(member));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

/// What the stream brought, as the engine takes it: applied to the
/// cache, and what could not be asked for until now asked for.
impl Engine {
    /// Applies a batch of events to the cache, in one transaction with the
    /// position of the stream, and tells the UI of what changed.
    pub(super) async fn apply(
        &mut self,
        batch: Vec<v1::EventEnvelope>,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let me = self.user().unwrap_or_default();
        let mut changes = Vec::new();
        let mut touched = Touched::default();
        let mut over = false;
        if let Some(signed) = self.signed_in.as_mut() {
            signed.store.write(|db| {
                let mut position = account::get(db)?.stream_seq;
                for envelope in &batch {
                    // A snapshot is where a stream from zero starts, wherever
                    // the member's events stand.
                    if matches!(envelope.event, Some(Event::Ready(_))) {
                        position = envelope.seq.saturating_sub(1);
                    }
                    // The stream has no gaps: one means the client does not
                    // have what came before it.
                    let flow = if envelope.seq == position + 1 {
                        apply(&self.view, &me, db, envelope, &mut changes, &mut touched)?
                    } else {
                        Flow::StartOver
                    };
                    if flow == Flow::StartOver {
                        // What is kept is no longer known to be whole. The
                        // server is asked for it again, from a snapshot; what
                        // is still on its way is the member's and stays.
                        message::forget_taken(db)?;
                        conversation::unload_all(db)?;
                        account::set_stream_seq(db, 0)?;
                        over = true;
                        return Ok(());
                    }
                    position = envelope.seq;
                }
                account::set_stream_seq(db, position)
            })?;
        }
        let open = self
            .view
            .open
            .as_ref()
            .map(|open| open.conversation_id.as_str());
        let took_the_open = changes.iter().any(
            |change| matches!(change, Change::ConversationRemoved(id) if Some(id.as_str()) == open),
        );
        for change in changes {
            emit(change);
        }
        if over {
            tracing::info!("too much came without being seen: the cache is asked for anew");
            return self.connect(events, emit);
        }
        if let Some(ready) = batch.iter().find_map(|envelope| match &envelope.event {
            Some(Event::Ready(ready)) => Some(ready),
            _ => None,
        }) {
            self.workspaces = ready.workspaces.iter().map(wire::workspace).collect();
            emit(Change::Workspaces(self.workspaces.clone()));
        }
        self.show_touched(&touched, emit)?;
        let now = Instant::now();
        let seen_at = Timestamp::now();
        let typing = !touched.typing.is_empty();
        for (place, who, until_ms) in touched.typing {
            // The server says until when on the clock. How long that is from
            // now is what the core keeps, and it counts it on its own clock.
            let left =
                Duration::try_from(moment(until_ms).duration_since(seen_at)).unwrap_or_default();
            // An end too far off to be counted is one that never comes.
            let Some(until) = now.checked_add(left) else {
                continue;
            };
            self.view.typing_came(place, who, until);
        }
        if typing {
            self.show_typing(emit)?;
        }
        for place in &touched.fresh {
            self.view.something_new(place, now);
        }
        // The member came in with nothing open: the first channel is.
        if self.view.open.is_none()
            && let Some(first) = self.landing()?
        {
            self.view.open = Some(Open {
                conversation_id: first.clone(),
                thread_root_id: None,
            });
            self.cache_mut()
                .write(|db| account::set_open(db, Some(&first)))?;
        }
        // The chat that was open went with what came.
        if took_the_open {
            self.settle(emit).await?;
        }
        if touched.synced {
            self.synched = true;
            self.catch_up(emit).await?;
        }
        Ok(())
    }

    /// The chat to land in when none was open: the first channel there is.
    fn landing(&self) -> Result<Option<String>, Error> {
        let first = self.cache().read(|db| {
            Ok::<_, rusqlite::Error>(
                conversation::all(db)?
                    .into_iter()
                    .find(|chat| chat.kind == crate::model::ConversationKind::Channel)
                    .map(|chat| chat.id),
            )
        })?;
        Ok(first)
    }

    /// A chat the cache does not list is not open any more, whatever was
    /// open in it: left, or taken out while it was. The first channel there
    /// is takes its place; with none, nothing is open.
    async fn settle(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let Some(id) = self
            .view
            .open
            .as_ref()
            .map(|open| open.conversation_id.clone())
        else {
            return Ok(());
        };
        let listed = self
            .cache()
            .read(|db| conversation::get(db, &id))?
            .is_some();
        if listed {
            return Ok(());
        }
        tracing::debug!(chat = %id, "the open chat is gone");
        self.view.open = None;
        match self.landing()? {
            Some(first) => self.open_conversation(&first, emit).await,
            None => Ok(()),
        }
    }

    /// The stream brought the client in step: what could not be asked for
    /// until now is — the log of the open chat, what waits to be sent, and
    /// the reading marks.
    async fn catch_up(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        self.settle(emit).await?;
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        if !self
            .cache()
            .read(|db| conversation::is_loaded(db, &open.conversation_id))?
        {
            self.bring_log(&open.conversation_id, emit).await?;
        }
        if let Some(root) = &open.thread_root_id
            && !self.cache().read(|db| message::replies_loaded(db, root))?
        {
            self.bring_replies(root, emit).await?;
        }
        // What was asked for before the chats were listed goes now, in the
        // order it came.
        for (conversation_id, thread_root_id, text) in std::mem::take(&mut self.early) {
            self.send(conversation_id, thread_root_id, text, emit)
                .await?;
        }
        self.send_what_waits(emit).await?;
        // What is read is told of, now that the server listens again.
        self.view.mark_all(Instant::now());
        // And so is the member's typing, if the others were not told of it.
        if let Some(Typing::Still(place)) = self.view.typing_tick(Instant::now()) {
            self.tell_typing(&place, true).await;
        }
        Ok(())
    }
}
