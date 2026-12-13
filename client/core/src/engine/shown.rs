//! What the UI is shown: what the cache holds of the chat and the
//! thread that are open, and what is brought from the server for it.

use spider_proto::spider::v1;
use tokio::time::Instant;

use crate::error::Error;
use crate::model::Message;
use crate::store::{conversation, member, message};
use crate::wire;

use super::sync::Touched;
use super::{Change, Engine, Log, Tell, Thread};

impl Engine {
    pub(super) fn show_log(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let (messages, has_older) = self
            .cache()
            .read(|db| message::log(db, &open.conversation_id))?;
        emit(Change::Opened(Box::new(Log {
            conversation_id: open.conversation_id,
            messages,
            has_older,
        })));
        Ok(())
    }

    pub(super) fn show_thread_as_cached(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        let Some(root) = self
            .view
            .open
            .as_ref()
            .and_then(|open| open.thread_root_id.clone())
        else {
            return Ok(());
        };
        let thread = self.cache().read(|db| {
            let Some(root_row) = message::get(db, &root)? else {
                return Ok(None);
            };
            Ok(
                message::replies(db, &root)?.map(|(replies, has_older)| Thread {
                    root: root_row,
                    replies,
                    has_older,
                }),
            )
        })?;
        if let Some(thread) = thread {
            emit(Change::ThreadOpened(Box::new(thread)));
        }
        Ok(())
    }

    /// Brings the newest page of the chat's log and shows it.
    pub(super) async fn bring_log(
        &mut self,
        conversation_id: &str,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let request = v1::ListMessagesRequest {
            conversation_id: conversation_id.to_owned(),
            before_seq: 0,
            limit: crate::PAGE as u32,
        };
        let page = match self
            .call(async |api, token| api.list_messages(&token, request.clone()).await)
            .await
        {
            Ok(page) => page,
            // Asked for again when the stream is back.
            Err(failure) => {
                tracing::debug!(%failure, chat = conversation_id, "the log was not brought");
                return Ok(());
            }
        };
        let rows: Vec<Message> = page.messages.iter().map(wire::message).collect();
        self.cache_mut().write(|db| {
            message::clear_log(db, conversation_id)?;
            for row in &rows {
                message::put(db, row)?;
            }
            conversation::set_window(db, conversation_id, page.has_more)
        })?;
        self.show_log(emit)
    }

    /// Brings the newest page of the thread's replies and shows the thread.
    pub(super) async fn bring_replies(&mut self, root: &str, emit: Tell<'_>) -> Result<(), Error> {
        let request = v1::ListRepliesRequest {
            root_id: root.to_owned(),
            before_seq: 0,
            limit: crate::PAGE as u32,
        };
        let page = match self
            .call(async |api, token| api.list_replies(&token, request.clone()).await)
            .await
        {
            Ok(page) => page,
            Err(failure) => {
                tracing::debug!(%failure, "the replies were not brought");
                return Ok(());
            }
        };
        let rows: Vec<Message> = page.replies.iter().map(wire::message).collect();
        let told = page.root.as_ref().map(wire::message);
        self.cache_mut().write(|db| {
            // The root is told of as the caller sees it; only if the cache holds it.
            if let Some(told) = &told
                && message::get(db, root)?.is_some()
            {
                message::put(db, told)?;
            }
            message::clear_replies(db, root)?;
            for row in &rows {
                message::put(db, row)?;
            }
            message::set_replies_loaded(db, root)?;
            message::set_has_older_replies(db, root, page.has_more)
        })?;
        self.show_thread_as_cached(emit)
    }

    /// Tells the UI of the messages of the open chat, and of its open
    /// thread, whose rows changed.
    pub(super) fn show_touched(&mut self, touched: &Touched, emit: Tell<'_>) -> Result<(), Error> {
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let in_log = self.shown(&touched.log, |row| {
            row.conversation_id == open.conversation_id && row.thread_root_id.is_none()
        })?;
        if !in_log.is_empty() || !touched.log_gone.is_empty() {
            emit(Change::LogChanged {
                upserted: in_log,
                removed: touched.log_gone.clone(),
            });
        }
        let Some(root) = open.thread_root_id.as_deref() else {
            return Ok(());
        };
        let in_thread = self.shown(&touched.thread, |row| {
            row.conversation_id == open.conversation_id
                && (row.thread_root_id.as_deref() == Some(root) || row.id == root)
        })?;
        if !in_thread.is_empty() || !touched.thread_gone.is_empty() {
            emit(Change::ThreadChanged {
                upserted: in_thread,
                removed: touched.thread_gone.clone(),
            });
        }
        Ok(())
    }

    /// The messages among `ids` that `is_shown`, each once, in the order of
    /// the log.
    fn shown(
        &mut self,
        ids: &[String],
        is_shown: impl Fn(&Message) -> bool,
    ) -> Result<Vec<Message>, Error> {
        let mut rows = Vec::new();
        for id in ids {
            let row = self.cache().read(|db| message::get(db, id))?;
            if let Some(row) = row.filter(|row| is_shown(row)) {
                rows.push(row);
            }
        }
        rows.sort_by_key(|row| row.seq);
        rows.dedup_by(|a, b| a.id == b.id);
        Ok(rows)
    }

    /// Says who is typing in the open chat, and in its open thread.
    pub(super) fn show_typing(&self, emit: Tell<'_>) -> Result<(), Error> {
        let Some(open) = self.view.open.as_ref() else {
            return Ok(());
        };
        let now = Instant::now();
        let mut places = vec![open.chat()];
        places.extend(open.thread());
        for place in places {
            let who = self.view.typing_in(&place, now);
            let members = self.cache().read(|db| {
                who.iter()
                    .filter_map(|id| member::get(db, id).transpose())
                    .collect::<Result<Vec<_>, _>>()
            })?;
            emit(Change::Typing {
                thread_root_id: place.thread_root_id,
                members,
            });
        }
        Ok(())
    }
}
