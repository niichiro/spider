use spider_proto::spider::v1;
use spider_proto::spider::v1::event_envelope::Event;

use crate::cache::Cache;
use crate::error::Error;
use crate::model::{Conversation, Member, Message, Presence};
use crate::view::{ChatOrThread, View};
use crate::wire;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Flow {
    GoOn,
    StartOver,
}

/// What an event says of the workspace as a whole, beyond what it does to the open chat.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Told {
    /// The whole list: it takes the place of whoever was known.
    MemberList(Vec<Member>),
    MemberUpdated(Member),
    /// One is where they are now; who they are, the directory of members knows.
    PresenceChanged {
        member_id: String,
        presence: Presence,
    },
    /// The whole list: it takes the place of whatever was known.
    ConversationList(Vec<Conversation>),
    /// A chat as it stands now, one that is new included.
    ConversationUpdated(Conversation),
    ConversationRemoved(String),
}

#[derive(Default)]
pub(crate) struct Touched {
    /// What is shown now, as it stands.
    pub chat: Vec<Message>,
    /// What waited there and is gone: taken by the server, or taken back.
    pub chat_gone: Vec<String>,
    pub thread: Vec<Message>,
    pub thread_gone: Vec<String>,
    /// The stream brought the client in step: a snapshot came, or a replay ended.
    pub in_step: bool,
    /// Who is typing where, until when, in milliseconds since the Unix epoch.
    pub typing: Vec<(ChatOrThread, String, i64)>,
    pub new_messages: Vec<ChatOrThread>,
}

/// Of a row touched again before it is told of, the last is what stands.
fn touch(shown: &mut Vec<Message>, row: &Message) {
    match shown.iter_mut().find(|kept| kept.id == row.id) {
        Some(kept) => *kept = row.clone(),
        None => shown.push(row.clone()),
    }
}

/// Applying an event again changes nothing.
pub(crate) fn apply(
    view: &View,
    me: &str,
    cache: &dyn Cache,
    envelope: &v1::EventEnvelope,
    changes: &mut Vec<Told>,
    touched: &mut Touched,
) -> Result<Flow, Error> {
    match envelope.event.as_ref() {
        Some(Event::Ready(snapshot)) => ready(cache, snapshot, changes, touched)?,
        Some(Event::CaughtUp(_)) => touched.in_step = true,
        Some(Event::ResyncRequired(_)) => return Ok(Flow::StartOver),
        Some(Event::MessageNew(new)) => message_new(view, me, cache, new, touched)?,
        Some(Event::MessageUpdated(updated)) => message_updated(view, me, cache, updated, touched)?,
        Some(Event::MessageDeleted(gone)) => {
            if let Some(row) = cache.set_deleted(&gone.id)? {
                show_if_open(view, &row, touched);
            }
        }
        Some(Event::ReactionSet(set)) => {
            if let Some(row) =
                cache.react(&set.message_id, &set.emoji, &set.member_id, set.active)?
            {
                show_if_open(view, &row, touched);
            }
        }
        Some(Event::ReadReceipt(mark)) => read_receipt(view, me, cache, mark, touched)?,
        Some(Event::ConversationUpdated(told)) => conversation_updated(cache, told, changes)?,
        Some(Event::ConversationRemoved(gone)) => {
            cache.remove_conversation(&gone.conversation_id)?;
            changes.push(Told::ConversationRemoved(gone.conversation_id.clone()));
        }
        Some(Event::Typing(typing)) => touched.typing.push((
            ChatOrThread {
                conversation_id: typing.conversation_id.clone(),
                thread_root_id: (!typing.thread_root_id.is_empty())
                    .then(|| typing.thread_root_id.clone()),
            },
            typing.member_id.clone(),
            typing.until_ms,
        )),
        Some(Event::PresenceChanged(told)) => {
            let presence = wire::presence(told.presence);
            cache.set_presence(&told.member_id, presence)?;
            changes.push(Told::PresenceChanged {
                member_id: told.member_id.clone(),
                presence,
            });
        }
        Some(Event::MemberUpdated(told)) => {
            if let Some(from) = &told.member {
                let member = wire::member(from);
                cache.keep_member(&member)?;
                changes.push(Told::MemberUpdated(member));
            }
        }
        None => {}
    }
    Ok(Flow::GoOn)
}

fn ready(
    cache: &dyn Cache,
    ready: &v1::ReadyEvent,
    changes: &mut Vec<Told>,
    touched: &mut Touched,
) -> Result<(), Error> {
    let listed: Vec<Member> = ready.members.iter().map(wire::member).collect();
    // The member is in it whatever the list says: the cache belongs to them.
    let members = match &ready.me {
        Some(me) if !listed.iter().any(|member| member.id == me.id) => {
            std::iter::once(wire::member(me)).chain(listed).collect()
        }
        _ => listed,
    };
    cache.replace_members(&members)?;
    let conversations: Vec<Conversation> =
        ready.conversations.iter().map(wire::conversation).collect();
    cache.replace_conversations(&conversations)?;
    let account = cache.account()?;
    if let Some(workspace) = ready
        .workspaces
        .iter()
        .find(|workspace| workspace.id == account.workspace_id)
    {
        cache.set_workspace_name(&workspace.name)?;
    }
    cache.drop_read_marks()?;
    for mark in &ready.receipts {
        cache.keep_read_mark(
            &mark.conversation_id,
            &mark.thread_root_id,
            &mark.member_id,
            mark.up_to_server_sequence_id,
        )?;
    }
    changes.push(Told::MemberList(members));
    changes.push(Told::ConversationList(conversations));
    touched.in_step = true;
    Ok(())
}

/// Only what the UI can show is kept: the end of a loaded chat or of an opened thread.
/// What the member sent is theirs whatever chat it is in.
fn message_new(
    view: &View,
    me: &str,
    cache: &dyn Cache,
    new: &v1::MessageNewEvent,
    touched: &mut Touched,
) -> Result<(), Error> {
    let Some(from) = &new.message else {
        return Ok(());
    };
    let row = wire::message(from);
    if from.client_message_id.is_empty() {
        if !cache.keep_new(&row)? {
            return Ok(());
        }
    } else {
        // Of a chat the cache let go — the member left it, or a snapshot came
        // without it — nothing is kept: an echo does not bring the chat back.
        if cache.conversation(&row.conversation_id)?.is_none() {
            return Ok(());
        }
        // What the server made of a message of the member's takes the place
        // of what waited for it.
        let waited = cache
            .message(&from.client_message_id)?
            .filter(|waited| waited.server_sequence_id.is_none());
        if let Some(waited) = &waited {
            let gone = if waited.is_reply() {
                &mut touched.thread_gone
            } else {
                &mut touched.chat_gone
            };
            gone.push(waited.id.clone());
        }
        cache.accept_message(&row, &from.client_message_id)?;
    }
    show_if_open(view, &row, touched);
    if row.author_id != me {
        touched.new_messages.push(ChatOrThread {
            conversation_id: row.conversation_id.clone(),
            thread_root_id: row.thread_root_id.clone(),
        });
    }
    Ok(())
}

/// What the cache does not hold is not added by it.
fn message_updated(
    view: &View,
    me: &str,
    cache: &dyn Cache,
    updated: &v1::MessageUpdatedEvent,
    touched: &mut Touched,
) -> Result<(), Error> {
    let Some(from) = &updated.message else {
        return Ok(());
    };
    let told = wire::message(from);
    if !cache.update_message(&told)? {
        return Ok(());
    }
    // How far the member's own got is read off the marks, which the event does not carry.
    let row = match told.author_id == me {
        true => cache.message(&told.id)?,
        false => Some(told),
    };
    if let Some(row) = row {
        show_if_open(view, &row, touched);
    }
    Ok(())
}

/// Only the fate of the member's own messages moves, and only in the place the mark is for.
fn read_receipt(
    view: &View,
    me: &str,
    cache: &dyn Cache,
    mark: &v1::ReadReceiptEvent,
    touched: &mut Touched,
) -> Result<(), Error> {
    cache.keep_read_mark(
        &mark.conversation_id,
        &mark.thread_root_id,
        &mark.member_id,
        mark.up_to_server_sequence_id,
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
    let own = cache.own_messages(&place.conversation_id, place.thread_root_id.as_deref(), me)?;
    let shown = if place.thread_root_id.is_some() {
        &mut touched.thread
    } else {
        &mut touched.chat
    };
    for row in own {
        touch(shown, &row);
    }
    Ok(())
}

fn show_if_open(view: &View, row: &Message, touched: &mut Touched) {
    let Some(open) = &view.open else {
        return;
    };
    if open.conversation_id != row.conversation_id {
        return;
    }
    if let Some(root) = &row.thread_root_id {
        if open.thread_root_id.as_ref() == Some(root) {
            touch(&mut touched.thread, row);
        }
    } else {
        touch(&mut touched.chat, row);
        // The root of the open thread is shown beside the chat as well.
        if open.thread_root_id.as_deref() == Some(row.id.as_str()) {
            touch(&mut touched.thread, row);
        }
    }
}

fn conversation_updated(
    cache: &dyn Cache,
    told: &v1::ConversationUpdatedEvent,
    changes: &mut Vec<Told>,
) -> Result<(), Error> {
    if let Some(from) = &told.conversation {
        let conversation = wire::conversation(from);
        cache.keep_conversation(&conversation)?;
        changes.push(Told::ConversationUpdated(conversation));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
