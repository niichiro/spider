//! What the core tells, as the UI makes it its own: signed in or out,
//! the lists, the log and the thread that are open.

use std::collections::{HashMap, HashSet};

use slint::{Model, SharedString};

use spider_core::Change;

use super::{Client, Log, Thread, Viewer, data, merged, put};
use crate::model::{self as domain};
use crate::presenter::{self, MessageView};
use crate::{AppWindow, Conversation, ConversationKind, Member, Message, SidePanel, Workspace};
use jiff::Timestamp;

impl Client {
    pub(super) fn changed(&mut self, change: Change) {
        let ui = self.ui();
        let data = data(&ui);
        match change {
            Change::Connection(standing) => data.set_connection(Self::standing(standing)),
            Change::Workspaces(workspaces) => {
                let rows: Vec<Workspace> = workspaces.iter().map(presenter::workspace).collect();
                self.models.workspaces.set_vec(rows);
            }
            Change::SignedIn { me, workspace } => self.enter(&ui, me, workspace),
            Change::SignedOut => self.leave(&ui),
            Change::SignInFailed(error) => {
                data.set_signing_in(false);
                data.set_sign_in_error(presenter::sign_in_error(&error).into());
            }
            Change::MemberList(members) => {
                let Some(viewer) = self.viewer.as_mut() else {
                    return;
                };
                viewer.directory = members
                    .iter()
                    .map(|member| (member.id.clone(), member.clone()))
                    .collect();
                // The member is shown as the server lists them.
                if let Some(me) = members.iter().find(|member| member.id == viewer.me.id) {
                    viewer.me = me.clone();
                    data.set_me(presenter::member(me, &me.id, Timestamp::now()));
                }
                let me = viewer.me.clone();
                let now = Timestamp::now();
                let rows: Vec<Member> = members
                    .iter()
                    .map(|member| presenter::member(member, &me.id, now))
                    .collect();
                // In place, row by row: whoever is still there is not made anew.
                put(&self.models.members, rows, |row| row.id.as_str(), None);
                self.show_conversations(&ui);
            }
            Change::MemberUpdated(member) => {
                let Some(viewer) = self.viewer.as_mut() else {
                    return;
                };
                let row = presenter::member(&member, &viewer.me.id, Timestamp::now());
                // The member is shown as the server tells of them.
                if member.id == viewer.me.id {
                    viewer.me = member.clone();
                    data.set_me(presenter::member(&member, &viewer.me.id, Timestamp::now()));
                }
                viewer.directory.insert(member.id.clone(), member);
                let at = (0..self.models.members.row_count()).find(|at| {
                    self.models
                        .members
                        .row_data(*at)
                        .is_some_and(|old| old.id == row.id)
                });
                match at {
                    Some(at) => self.models.members.set_row_data(at, row),
                    None => self.models.members.push(row),
                }
                self.show_conversations(&ui);
            }
            Change::ConversationList(conversations) => {
                self.conversations = conversations;
                self.show_conversations(&ui);
            }
            Change::ConversationUpdated(conversation) => {
                match self
                    .conversations
                    .iter_mut()
                    .find(|known| known.id == conversation.id)
                {
                    Some(known) => *known = conversation,
                    None => self.conversations.push(conversation),
                }
                self.show_conversations(&ui);
            }
            Change::ConversationRemoved(id) => {
                self.conversations.retain(|known| known.id != id);
                let open = self
                    .log
                    .as_ref()
                    .is_some_and(|log| log.conversation_id == id);
                if open {
                    self.log = None;
                    self.models.messages.clear();
                    data.set_has_older(false);
                    data.set_active_conversation_id(SharedString::new());
                    data.set_active_conversation(Conversation::default());
                }
                if self
                    .thread
                    .as_ref()
                    .is_some_and(|thread| thread.root.conversation_id == id)
                {
                    self.close_side_panel();
                }
                self.show_conversations(&ui);
            }
            Change::Opened(log) => self.show_log(
                &ui,
                Log {
                    conversation_id: log.conversation_id,
                    messages: log.messages,
                    has_older: log.has_older,
                },
            ),
            Change::LogChanged { upserted, removed } => self.log_changed(&ui, upserted, removed),
            Change::Prepended(page) => self.log_prepended(&ui, page.messages, page.has_older),
            Change::ThreadOpened(thread) => self.show_thread(
                &ui,
                Thread {
                    root: thread.root,
                    replies: thread.replies,
                    has_older: thread.has_older,
                },
            ),
            Change::ThreadChanged { upserted, removed } => {
                self.thread_changed(&ui, upserted, removed)
            }
            Change::ThreadPrepended(page) => {
                self.thread_prepended(&ui, page.messages, page.has_older)
            }
            Change::Typing {
                thread_root_id,
                members,
            } => {
                let told = self.thread.as_ref().is_some_and(|thread| {
                    thread_root_id.as_deref() == Some(thread.root.id.as_str())
                });
                match thread_root_id {
                    None => data.set_typing(presenter::typing(&members, "typing")),
                    Some(_) if told => {
                        data.set_thread_typing(presenter::typing(&members, "replying"))
                    }
                    Some(_) => {}
                }
            }
            // Said once, as the core goes: it cannot go on, and says so.
            Change::Failed(why) => data.set_failure(why.into()),
        }
    }

    /// How the UI says the core stands with the server.
    fn standing(standing: spider_core::Connection) -> crate::Connection {
        match standing {
            spider_core::Connection::Offline => crate::Connection::Offline,
            spider_core::Connection::Connecting => crate::Connection::Connecting,
            spider_core::Connection::Online => crate::Connection::Online,
        }
    }

    /// The member is in the workspace, as far as the cache knows it. What the
    /// stream brings follows: everybody, the chats, the chat that was open.
    fn enter(&mut self, ui: &AppWindow, me: domain::Member, workspace: String) {
        self.viewer = Some(Viewer {
            me: me.clone(),
            directory: HashMap::new(),
        });
        let data = data(ui);
        data.set_workspace_name(workspace.into());
        data.set_me(presenter::member(&me, &me.id, Timestamp::now()));
        data.set_signing_in(false);
        data.set_sign_in_error(SharedString::new());
        data.set_side_panel(SidePanel::None);
        data.set_profile_open(false);
        data.set_signed_in(true);
    }

    /// The sign-in screen is up again: nothing of the member is shown.
    fn leave(&mut self, ui: &AppWindow) {
        self.viewer = None;
        self.mention_candidates.clear();
        self.conversations.clear();
        self.log = None;
        self.thread = None;
        self.models.members.clear();
        self.models.channels.clear();
        self.models.directs.clear();
        self.models.favorites.clear();
        self.models.messages.clear();
        self.models.thread_replies.clear();

        let data = data(ui);
        data.set_side_panel(SidePanel::None);
        data.set_profile_open(false);
        data.set_active_conversation_id(SharedString::new());
        data.set_active_conversation(Conversation::default());
        data.set_thread_root(Message::default());
        data.set_has_older(false);
        data.set_thread_has_older(false);
        data.set_typing(SharedString::new());
        data.set_thread_typing(SharedString::new());
        data.set_signed_in(false);
    }

    /// Shows the chat lists as the core told of them last, and with them the
    /// header of the open chat.
    fn show_conversations(&mut self, ui: &AppWindow) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let rows: Vec<Conversation> = self
            .conversations
            .iter()
            .map(|conversation| presenter::conversation(conversation, &viewer.directory))
            .collect();
        let of = |kept: fn(&Conversation) -> bool| -> Vec<Conversation> {
            rows.iter().filter(|row| kept(row)).cloned().collect()
        };
        put(
            &self.models.channels,
            of(|row| row.kind == ConversationKind::Channel),
            |row| row.id.as_str(),
            None,
        );
        put(
            &self.models.directs,
            of(|row| row.kind == ConversationKind::Direct),
            |row| row.id.as_str(),
            None,
        );
        put(
            &self.models.favorites,
            of(|row| row.favorite),
            |row| row.id.as_str(),
            None,
        );
        self.show_active_chat(ui);
    }

    /// Puts the open chat into the header.
    fn show_active_chat(&self, ui: &AppWindow) {
        let (Some(viewer), Some(log)) = (self.viewer.as_ref(), self.log.as_ref()) else {
            return;
        };
        let Some(conversation) = self
            .conversations
            .iter()
            .find(|conversation| conversation.id == log.conversation_id)
        else {
            return;
        };
        data(ui).set_active_conversation(presenter::conversation(conversation, &viewer.directory));
    }

    /// Who `@` can address in the chat: its members, as the directory knows
    /// them.
    fn candidates_of(&self, conversation_id: &str) -> Vec<domain::Member> {
        let Some(viewer) = self.viewer.as_ref() else {
            return Vec::new();
        };
        self.conversations
            .iter()
            .filter(|conversation| conversation.id == conversation_id)
            .flat_map(|conversation| &conversation.member_ids)
            .filter_map(|id| viewer.directory.get(id).cloned())
            .collect()
    }

    /// What the UI makes of the messages, each as it stands after the one
    /// before it.
    fn rows_of(&self, messages: Option<&Vec<domain::Message>>) -> Vec<Message> {
        let (Some(viewer), Some(messages)) = (self.viewer.as_ref(), messages) else {
            return Vec::new();
        };
        let view = MessageView::new(
            &viewer.me,
            &viewer.directory,
            Timestamp::now(),
            self.mention_color,
        );
        messages
            .iter()
            .enumerate()
            .map(|(index, message)| {
                let previous = index.checked_sub(1).and_then(|before| messages.get(before));
                view.message(message, previous)
            })
            .collect()
    }

    fn thread_root_row(&self) -> Message {
        let (Some(viewer), Some(thread)) = (self.viewer.as_ref(), self.thread.as_ref()) else {
            return Message::default();
        };
        MessageView::new(
            &viewer.me,
            &viewer.directory,
            Timestamp::now(),
            self.mention_color,
        )
        .message(&thread.root, None)
    }

    /// A chat the core brought, or had, becomes the open one. The chat that
    /// is open already stays as it is: its log is put in place, row by row,
    /// and the thread, the profile and the scroll stay.
    fn show_log(&mut self, ui: &AppWindow, log: Log) {
        // Told of again, as it stands now after a snapshot.
        let same_chat = self
            .log
            .as_ref()
            .is_some_and(|shown| shown.conversation_id == log.conversation_id);
        self.mention_candidates = self.candidates_of(&log.conversation_id);
        let has_older = log.has_older;
        self.log = Some(log);
        let rows = self.rows_of(self.log.as_ref().map(|log| &log.messages));
        if same_chat {
            put(&self.models.messages, rows, |row| row.id.as_str(), None);
            data(ui).set_has_older(has_older);
            self.show_active_chat(ui);
            return;
        }
        self.models.messages.set_vec(rows);
        // The thread beside the log belonged to the chat that was open.
        self.thread = None;
        self.models.thread_replies.clear();

        let data = data(ui);
        data.set_thread_root(Message::default());
        data.set_thread_has_older(false);
        data.set_has_older(has_older);
        data.set_typing(SharedString::new());
        data.set_thread_typing(SharedString::new());
        data.set_side_panel(SidePanel::None);
        data.set_profile_open(false);
        // The id goes last: the chat view starts over when it changes.
        data.set_active_conversation_id(
            self.log
                .as_ref()
                .map_or_else(SharedString::new, |log| log.conversation_id.clone().into()),
        );
        self.show_active_chat(ui);
    }

    fn log_changed(
        &mut self,
        ui: &AppWindow,
        upserted: Vec<domain::Message>,
        removed: Vec<String>,
    ) {
        let Some(log) = self.log.as_mut() else {
            return;
        };
        let dirty = merged(&mut log.messages, upserted, removed);
        let rows = self.rows_of(self.log.as_ref().map(|log| &log.messages));
        put(
            &self.models.messages,
            rows,
            |row| row.id.as_str(),
            Some(&dirty),
        );
        // The root of the open thread is a message of the log as well.
        if self
            .thread
            .as_ref()
            .is_some_and(|thread| dirty.contains(&thread.root.id))
        {
            data(ui).set_thread_root(self.thread_root_row());
        }
    }

    fn log_prepended(&mut self, ui: &AppWindow, mut older: Vec<domain::Message>, has_older: bool) {
        let Some(log) = self.log.as_mut() else {
            return;
        };
        // The log keeps what is on screen where it is while they are put on top.
        data(ui).set_anchoring(true);
        older.append(&mut log.messages);
        log.messages = older;
        log.has_older = has_older;
        let rows = self.rows_of(self.log.as_ref().map(|log| &log.messages));
        put(
            &self.models.messages,
            rows,
            |row| row.id.as_str(),
            Some(&HashSet::new()),
        );
        data(ui).set_has_older(has_older);
    }

    /// A thread the core brought, or had, becomes the one beside the log.
    /// The thread that is there already stays as it is: its replies are put
    /// in place, row by row, and whoever was typing goes on being said of.
    fn show_thread(&mut self, ui: &AppWindow, thread: Thread) {
        // Told of again, as it stands now after a snapshot.
        let same_thread = self
            .thread
            .as_ref()
            .is_some_and(|shown| shown.root.id == thread.root.id);
        self.thread = Some(thread);
        let root = self.thread_root_row();
        let rows = self.rows_of(self.thread.as_ref().map(|thread| &thread.replies));
        let data = data(ui);
        let has_older = self.thread.as_ref().is_some_and(|thread| thread.has_older);
        if same_thread {
            put(
                &self.models.thread_replies,
                rows,
                |row| row.id.as_str(),
                None,
            );
            data.set_thread_root(root);
            data.set_thread_has_older(has_older);
            return;
        }
        self.models.thread_replies.set_vec(rows);

        data.set_thread_root(root);
        data.set_thread_has_older(has_older);
        data.set_thread_typing(SharedString::new());
        data.set_side_panel(SidePanel::Thread);
    }

    fn thread_changed(
        &mut self,
        ui: &AppWindow,
        upserted: Vec<domain::Message>,
        removed: Vec<String>,
    ) {
        let Some(thread) = self.thread.as_mut() else {
            return;
        };
        let mut root_told = false;
        let mut replies = Vec::new();
        for message in upserted {
            if message.id == thread.root.id {
                thread.root = message;
                root_told = true;
            } else {
                replies.push(message);
            }
        }
        let gone: Vec<String> = removed
            .into_iter()
            .filter(|id| *id != thread.root.id)
            .collect();
        let dirty = merged(&mut thread.replies, replies, gone);
        let rows = self.rows_of(self.thread.as_ref().map(|thread| &thread.replies));
        put(
            &self.models.thread_replies,
            rows,
            |row| row.id.as_str(),
            Some(&dirty),
        );
        if root_told {
            data(ui).set_thread_root(self.thread_root_row());
        }
    }

    fn thread_prepended(
        &mut self,
        ui: &AppWindow,
        mut older: Vec<domain::Message>,
        has_older: bool,
    ) {
        let Some(thread) = self.thread.as_mut() else {
            return;
        };
        data(ui).set_thread_anchoring(true);
        older.append(&mut thread.replies);
        thread.replies = older;
        thread.has_older = has_older;
        let rows = self.rows_of(self.thread.as_ref().map(|thread| &thread.replies));
        put(
            &self.models.thread_replies,
            rows,
            |row| row.id.as_str(),
            Some(&HashSet::new()),
        );
        data(ui).set_thread_has_older(has_older);
    }

    /// Says the relative times anew.
    pub(super) fn relabel(&mut self) {
        let ui = self.ui();
        let rows = self.rows_of(self.log.as_ref().map(|log| &log.messages));
        put(&self.models.messages, rows, |row| row.id.as_str(), None);
        let rows = self.rows_of(self.thread.as_ref().map(|thread| &thread.replies));
        put(
            &self.models.thread_replies,
            rows,
            |row| row.id.as_str(),
            None,
        );
        if self.thread.is_some() {
            data(&ui).set_thread_root(self.thread_root_row());
        }
    }
}
