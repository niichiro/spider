//! What the member does, as the UI asks for it: where they look, what
//! they write, and what comes of it in the cache.

use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;
use uuid::Uuid;

use crate::error::Error;
use crate::model::{Message, Preference};
use crate::port::{Cache, Change, Command, Page, Remote};
use jiff::Timestamp;

use super::stream::FromStream;
use super::sync::Touched;
use super::view::{Open, Place, Told};
use super::{Engine, Tell};

impl<R: Remote, C: Cache> Engine<R, C> {
    pub(super) async fn on_command(
        &mut self,
        command: Command,
        events: &mut UnboundedReceiver<FromStream>,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        // Nothing of the workspace is asked of a client that is signed out.
        if self.signed_in.is_none() && !matches!(command, Command::SignIn { .. }) {
            return Ok(());
        }
        match command {
            Command::SignIn {
                workspace_id,
                email,
                password,
            } => {
                self.sign_in(workspace_id, email, password, events, emit)
                    .await?
            }
            Command::SignOut => self.sign_out(emit).await?,
            Command::OpenConversation { id } => self.open_conversation(&id, emit).await?,
            Command::ShowThread { root_id } => self.show_thread(&root_id, emit).await?,
            Command::HideThread => self.hide_thread(emit).await?,
            Command::LoadOlder => self.load_older(emit).await?,
            Command::LoadOlderReplies => self.load_older_replies(emit).await?,
            Command::Send {
                conversation_id,
                thread_root_id,
                text,
            } => {
                self.send(conversation_id, thread_root_id, text, emit)
                    .await?
            }
            Command::Retry { message_id } => self.retry(&message_id, emit).await?,
            Command::Discard { message_id } => self.discard(&message_id, emit)?,
            Command::SetReaction {
                message_id,
                emoji,
                active,
            } => self.react(message_id, emoji, active).await,
            Command::SetPreference {
                conversation_id,
                preference,
                value,
            } => {
                self.set_preference(&conversation_id, preference, value, emit)
                    .await?
            }
            Command::OpenDirect { partner_id } => self.open_direct(&partner_id, emit).await?,
            Command::Reading {
                thread_root_id,
                reading,
            } => {
                if let Some(place) = self.view.place(thread_root_id) {
                    self.view.reading(place, reading, Instant::now());
                }
            }
            Command::Typing {
                thread_root_id,
                typing,
            } => self.typing(thread_root_id, typing).await,
        }
        Ok(())
    }

    pub(super) async fn open_conversation(
        &mut self,
        id: &str,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let same = self
            .view
            .open
            .as_ref()
            .is_some_and(|open| open.conversation_id == id && open.thread_root_id.is_none());
        if same {
            return Ok(());
        }
        let stopped = self.view.moved_to(Open {
            conversation_id: id.to_owned(),
            thread_root_id: None,
        });
        if let Some(place) = stopped {
            self.tell_typing(&place, false).await;
        }
        self.cache_mut().set_open(Some(id))?;
        // Offline, or not yet in step, the log is what the cache holds; the
        // server is asked for it once the stream is back.
        let loaded = self.cache().log_loaded(id)?;
        if self.link.in_step() && !loaded {
            self.bring_log(id, emit).await?;
        } else {
            self.show_log(emit)?;
        }
        self.show_typing(emit)
    }

    async fn show_thread(&mut self, root: &str, emit: Tell<'_>) -> Result<(), Error> {
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        if open.thread_root_id.as_deref() == Some(root) {
            return Ok(());
        }
        // A thread is opened from its root, which the log of the open chat
        // shows.
        let shown = self.cache().message(root)?.is_some_and(|row| {
            row.thread_root_id.is_none() && row.conversation_id == open.conversation_id
        });
        if !shown {
            return Ok(());
        }
        let stopped = self.view.moved_to(Open {
            conversation_id: open.conversation_id,
            thread_root_id: Some(root.to_owned()),
        });
        if let Some(place) = stopped {
            self.tell_typing(&place, false).await;
        }
        let loaded = self.cache().replies_loaded(root)?;
        if self.link.in_step() && !loaded {
            self.bring_replies(root, emit).await?;
        } else {
            self.show_thread_as_cached(emit)?;
        }
        self.show_typing(emit)
    }

    async fn hide_thread(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if let Some(place) = self.view.thread_closed() {
            self.tell_typing(&place, false).await;
        }
        self.show_typing(emit)
    }

    /// Puts the member's text into the log, on its way, and sends what waits.
    pub(super) async fn send(
        &mut self,
        conversation_id: String,
        thread_root_id: Option<String>,
        text: String,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        let text = text.trim().to_owned();
        let Some(me) = self.user().filter(|_| !text.is_empty()) else {
            return Ok(());
        };
        // Only a chat the member takes part in is written in.
        let known = self.cache().conversation(&conversation_id)?.is_some();
        if !known {
            if self.link.in_step() {
                tracing::debug!(chat = %conversation_id, "a message is asked for in a chat the member is not in");
                return Ok(());
            }
            // Not in step yet: the stream may be on its way with the chat.
            self.early.push((conversation_id, thread_root_id, text));
            return Ok(());
        }
        // The key the message is sent under is its id until the server
        // gives it one.
        let id = Uuid::new_v4().simple().to_string();
        let pending = Message::pending(
            &id,
            &conversation_id,
            thread_root_id,
            &me,
            Timestamp::now(),
            text,
        );
        self.cache_mut().keep_message(&pending)?;
        let touched = Touched {
            log: vec![id.clone()],
            thread: vec![id],
            ..Touched::default()
        };
        self.show_touched(&touched, emit)?;
        self.send_what_waits(emit).await
    }

    /// Sends what waits, oldest first, until nothing waits or the server
    /// cannot be asked.
    pub(super) async fn send_what_waits(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        loop {
            let Some(next) = self.cache().next_to_send()? else {
                return Ok(());
            };
            let key = next.id.clone();
            let sent = self
                .call(async |remote, token| remote.send(token, &next).await)
                .await;
            match sent {
                Ok(row) => {
                    self.retry_after.reset();
                    self.taken(row, &key, emit)?;
                }
                Err(failure) if failure.session_over() => return Ok(()),
                Err(failure) if failure.transient() => {
                    self.retry = Some(Instant::now() + self.retry_after.next());
                    return Ok(());
                }
                Err(failure) => {
                    tracing::info!(reason = ?failure.reason(), message = %key, "the server would not take a message");
                    self.cache_mut().set_failed(&key, true)?;
                    let touched = Touched {
                        log: vec![key.clone()],
                        thread: vec![key],
                        ..Touched::default()
                    };
                    self.show_touched(&touched, emit)?;
                }
            }
        }
    }

    /// The server took the message sent under `key`: what it made of it
    /// takes the place of what waited for it.
    fn taken(&mut self, row: Message, key: &str, emit: Tell<'_>) -> Result<(), Error> {
        let mut touched = Touched::default();
        let (was_reply, waited) = self.cache_mut().together(|cache| {
            let was_reply = cache
                .message(key)?
                .is_some_and(|waited| waited.seq.is_none() && waited.is_reply());
            Ok((was_reply, cache.accept(&row, key)?.is_some()))
        })?;
        if waited {
            let gone = if was_reply {
                &mut touched.thread_gone
            } else {
                &mut touched.log_gone
            };
            gone.push(key.to_owned());
        }
        touched.log.push(row.id.clone());
        touched.thread.push(row.id);
        self.show_touched(&touched, emit)
    }

    async fn retry(&mut self, message_id: &str, emit: Tell<'_>) -> Result<(), Error> {
        self.cache_mut().set_failed(message_id, false)?;
        let touched = Touched {
            log: vec![message_id.to_owned()],
            thread: vec![message_id.to_owned()],
            ..Touched::default()
        };
        self.show_touched(&touched, emit)?;
        self.send_what_waits(emit).await
    }

    fn discard(&mut self, message_id: &str, emit: Tell<'_>) -> Result<(), Error> {
        let mut touched = Touched::default();
        self.cache_mut().together(|cache| {
            let reply = cache.message(message_id)?.is_some_and(|row| row.is_reply());
            // What the server took meanwhile stays.
            if cache.take_back(message_id)? {
                let gone = if reply {
                    &mut touched.thread_gone
                } else {
                    &mut touched.log_gone
                };
                gone.push(message_id.to_owned());
            }
            Ok(())
        })?;
        self.show_touched(&touched, emit)
    }

    async fn load_older(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let Some(before_seq) = self.cache().oldest(&open.conversation_id, None)? else {
            return Ok(());
        };
        let Ok(page) = self
            .call(async |remote, token| {
                remote
                    .log(token, &open.conversation_id, before_seq, crate::PAGE as u32)
                    .await
            })
            .await
            .inspect_err(|failure| tracing::debug!(%failure, "no older messages were brought"))
        else {
            return Ok(());
        };
        let messages = page.messages;
        self.cache_mut().together(|cache| {
            for row in &messages {
                cache.keep_message(row)?;
            }
            cache.set_has_older(&open.conversation_id, page.has_older)
        })?;
        emit(Change::Prepended(Box::new(Page {
            messages,
            has_older: page.has_older,
        })));
        Ok(())
    }

    async fn load_older_replies(&mut self, emit: Tell<'_>) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        let Some(open) = self.view.open.clone() else {
            return Ok(());
        };
        let Some(root) = open.thread_root_id.clone() else {
            return Ok(());
        };
        let Some(before_seq) = self.cache().oldest(&open.conversation_id, Some(&root))? else {
            return Ok(());
        };
        let Ok(page) = self
            .call(async |remote, token| {
                remote
                    .replies(token, &root, before_seq, crate::PAGE as u32)
                    .await
            })
            .await
            .inspect_err(|failure| tracing::debug!(%failure, "no older replies were brought"))
        else {
            return Ok(());
        };
        let messages = page.messages;
        self.cache_mut().together(|cache| {
            for row in &messages {
                cache.keep_message(row)?;
            }
            cache.set_has_older_replies(&root, page.has_older)
        })?;
        emit(Change::ThreadPrepended(Box::new(Page {
            messages,
            has_older: page.has_older,
        })));
        Ok(())
    }

    /// Sets a reaction. What comes of it is told by the server, like every
    /// reaction: the event is what the UI sees.
    async fn react(&mut self, message_id: String, emoji: String, active: bool) {
        if !self.link.in_step() {
            tracing::debug!("offline: the reaction is not told of");
            return;
        }
        let _ = self
            .call(async |remote, token| remote.react(token, &message_id, &emoji, active).await)
            .await
            .inspect_err(|failure| tracing::debug!(%failure, "the reaction was not set"));
    }

    async fn set_preference(
        &mut self,
        conversation_id: &str,
        preference: Preference,
        value: bool,
        emit: Tell<'_>,
    ) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        match self
            .call(async |remote, token| {
                remote
                    .preference(token, conversation_id, preference, value)
                    .await
            })
            .await
        {
            Ok(conversation) => {
                self.cache_mut().keep_conversation(&conversation)?;
                // The server tells of it in the stream as well; telling now
                // is only sooner.
                emit(Change::ConversationUpdated(conversation));
            }
            Err(failure) => tracing::debug!(%failure, "the preference was not set"),
        }
        Ok(())
    }

    async fn open_direct(&mut self, partner_id: &str, emit: Tell<'_>) -> Result<(), Error> {
        if !self.link.in_step() {
            return Ok(());
        }
        match self
            .call(async |remote, token| remote.direct(token, partner_id).await)
            .await
        {
            Ok(conversation) => {
                let id = conversation.id.clone();
                self.cache_mut().keep_conversation(&conversation)?;
                // The server tells of the chat only when it made it.
                emit(Change::ConversationUpdated(conversation));
                self.open_conversation(&id, emit).await?;
            }
            Err(failure) => tracing::debug!(%failure, "the direct chat was not opened"),
        }
        Ok(())
    }

    /// Tells the others that the member types in the place, or stopped.
    async fn typing(&mut self, thread_root_id: Option<String>, typing: bool) {
        let Some(place) = self.view.place(thread_root_id) else {
            return;
        };
        if typing {
            match self.view.keystroke(place, Instant::now()) {
                Told::Nothing => {}
                Told::Started { stopped, at } => {
                    if let Some(from) = stopped {
                        self.tell_typing(&from, false).await;
                    }
                    self.tell_typing(&at, true).await;
                }
            }
        } else if let Some(from) = self.view.typing_stopped(&place) {
            self.tell_typing(&from, false).await;
        }
    }

    /// Says of the place what the server is to tell the others. What cannot
    /// be said now is said the next moment.
    pub(super) async fn tell_typing(&mut self, place: &Place, typing: bool) {
        if !self.link.in_step() {
            if typing {
                self.view.typing_untold();
            }
            return;
        }
        let told = self
            .call(async |remote, token| {
                remote
                    .typing(
                        token,
                        &place.conversation_id,
                        place.thread_root_id.as_deref(),
                        typing,
                    )
                    .await
            })
            .await;
        if let Err(failure) = told {
            tracing::debug!(%failure, typing, "the others are not told of typing");
            if typing {
                self.view.typing_untold();
            }
        }
    }

    /// Tells the server what the member read up to in the place: everything
    /// the cache holds there, for the UI saw the end of it.
    pub(super) async fn mark_read(&mut self, place: &Place) {
        if !self.link.in_step() {
            return;
        }
        let read = self
            .cache()
            .newest(&place.conversation_id, place.thread_root_id.as_deref());
        let Ok(Some(up_to_seq)) = read else {
            return;
        };
        let _ = self
            .call(async |remote, token| {
                remote
                    .read(
                        token,
                        &place.conversation_id,
                        place.thread_root_id.as_deref(),
                        up_to_seq,
                    )
                    .await
            })
            .await
            .inspect_err(
                |failure| tracing::debug!(%failure, "the server is not told what was read"),
            );
    }
}
