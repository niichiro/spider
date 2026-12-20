use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::{Rc, Weak},
    time::{Duration, Instant},
};

use jiff::Timestamp;
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};
use spider_core::{Change, Command, Core, Options, Password, start};

use crate::mentions;
use crate::model::{self as domain, Preference};
use crate::presenter::{self, MessageView};
use crate::{
    Actions, AppData, AppWindow, Conversation, ConversationKind, Emoji, Member, MentionCompletion,
    Message, SidePanel, Theme, Workspace,
};

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("the window could not be made: {0}")]
    Window(slint::PlatformError),
    #[error(transparent)]
    Core(#[from] spider_core::Error),
}

impl From<slint::PlatformError> for StartError {
    fn from(error: slint::PlatformError) -> Self {
        Self::Window(error)
    }
}

thread_local! {
    static CLIENT: RefCell<Weak<RefCell<Client>>> = const { RefCell::new(Weak::new()) };
    /// When the UI last applied what the core told.
    static LAST_CHANGE_AT: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// For a tool that drives the UI and wants to look once it settled.
pub fn last_change_at() -> Option<Instant> {
    LAST_CHANGE_AT.with(Cell::get)
}

/// The core's end of the channel to the UI: called on the thread of the core.
fn queue_change(change: Change) {
    let _ = slint::invoke_from_event_loop(move || apply_change(change));
}

/// The UI's end of the channel: called on the thread of the UI.
fn apply_change(change: Change) {
    let Some(client) = CLIENT.with(|held| held.borrow().upgrade()) else {
        return;
    };
    client.borrow_mut().on_change(change);
    LAST_CHANGE_AT.with(|last| last.set(Some(Instant::now())));
}

const RELABEL_EVERY: Duration = Duration::from_secs(60);

/// Handed to the globals once, then mutated in place.
#[derive(Default)]
struct Models {
    workspaces: Rc<VecModel<Workspace>>,
    emoji: Rc<VecModel<Emoji>>,
    members: Rc<VecModel<Member>>,
    channels: Rc<VecModel<Conversation>>,
    directs: Rc<VecModel<Conversation>>,
    favorites: Rc<VecModel<Conversation>>,
    messages: Rc<VecModel<Message>>,
    thread_replies: Rc<VecModel<Message>>,
}

struct Viewer {
    me: domain::Member,
    members: HashMap<String, domain::Member>,
}

/// A chat as the UI shows it: the messages the core kept, oldest first.
struct Chat {
    conversation_id: String,
    messages: Vec<domain::Message>,
    has_older: bool,
}

struct Thread {
    root: domain::Message,
    replies: Vec<domain::Message>,
    has_older: bool,
}

struct Client {
    /// Held weakly: the window is what keeps the client alive.
    window: slint::Weak<AppWindow>,
    core: Box<dyn Core>,
    /// `None` while the sign-in screen is up.
    viewer: Option<Viewer>,
    models: Models,
    /// In the order the server lists them.
    mention_candidates: Vec<domain::Member>,
    mention_color: Color,
    conversations: Vec<domain::Conversation>,
    chat: Option<Chat>,
    thread: Option<Thread>,
    relabel_timer: Option<slint::Timer>,
}

pub fn build(options: Options) -> Result<AppWindow, StartError> {
    let ui = AppWindow::new()?;
    let mention_color = ui.global::<Theme>().get_accent();
    let core = start(options, queue_change)?;
    let client = Rc::new(RefCell::new(Client {
        window: ui.as_weak(),
        core,
        viewer: None,
        models: Models::default(),
        mention_candidates: Vec::new(),
        mention_color,
        conversations: Vec::new(),
        chat: None,
        thread: None,
        relabel_timer: None,
    }));
    CLIENT.with(|held| *held.borrow_mut() = Rc::downgrade(&client));

    let data = ui.global::<AppData>();
    {
        let client = client.borrow();
        client.models.emoji.set_vec(presenter::quick_reactions());
        data.set_workspaces(ModelRc::from(client.models.workspaces.clone()));
        data.set_quick_reactions(ModelRc::from(client.models.emoji.clone()));
        data.set_members(ModelRc::from(client.models.members.clone()));
        data.set_channels(ModelRc::from(client.models.channels.clone()));
        data.set_directs(ModelRc::from(client.models.directs.clone()));
        data.set_favorites(ModelRc::from(client.models.favorites.clone()));
        data.set_messages(ModelRc::from(client.models.messages.clone()));
        data.set_thread_replies(ModelRc::from(client.models.thread_replies.clone()));
    }

    let actions = ui.global::<Actions>();
    actions.on_sign_in({
        let client = client.clone();
        move |email, workspace_id, password| {
            client
                .borrow_mut()
                .sign_in(&email, &workspace_id, &password)
        }
    });
    actions.on_sign_out({
        let client = client.clone();
        move || client.borrow_mut().ask(Command::SignOut)
    });
    actions.on_open_conversation({
        let client = client.clone();
        move |id| client.borrow_mut().open_conversation(&id)
    });
    actions.on_toggle_favorite({
        let client = client.clone();
        move |id| {
            client
                .borrow_mut()
                .toggle_preference(&id, Preference::Favorite)
        }
    });
    actions.on_toggle_muted({
        let client = client.clone();
        move |id| {
            client
                .borrow_mut()
                .toggle_preference(&id, Preference::Muted)
        }
    });
    actions.on_send_message({
        let client = client.clone();
        move |conversation_id, thread_root_id, text| {
            client
                .borrow_mut()
                .send_message(&conversation_id, &thread_root_id, &text)
        }
    });
    actions.on_set_typing({
        let client = client.clone();
        move |conversation_id, thread_root_id, typing| {
            client
                .borrow_mut()
                .set_typing(&conversation_id, &thread_root_id, typing)
        }
    });
    actions.on_toggle_reaction({
        let client = client.clone();
        move |message_id, emoji| client.borrow_mut().toggle_reaction(&message_id, &emoji)
    });
    actions.on_show_thread({
        let client = client.clone();
        move |root_id| {
            client.borrow_mut().ask(Command::ShowThread {
                root_id: root_id.to_string(),
            })
        }
    });
    actions.on_show_members({
        let client = client.clone();
        move || {
            client
                .borrow()
                .ui()
                .global::<AppData>()
                .set_side_panel(SidePanel::Members)
        }
    });
    actions.on_close_side_panel({
        let client = client.clone();
        move || client.borrow_mut().close_side_panel()
    });
    actions.on_show_profile({
        let client = client.clone();
        move |member_id| client.borrow_mut().show_profile(&member_id)
    });
    actions.on_close_profile({
        let client = client.clone();
        move || {
            client
                .borrow()
                .ui()
                .global::<AppData>()
                .set_profile_open(false)
        }
    });
    actions.on_message_member({
        let client = client.clone();
        move |member_id| {
            client.borrow_mut().ask(Command::OpenDirect {
                partner_id: member_id.to_string(),
            })
        }
    });
    actions.on_mention_suggestions({
        let client = client.clone();
        move |text| client.borrow().mention_suggestions(&text)
    });
    actions.on_mention_completion(|text, name| completion(&text, &name));
    actions.on_load_older({
        let client = client.clone();
        move || client.borrow_mut().ask(Command::LoadOlder)
    });
    actions.on_load_older_replies({
        let client = client.clone();
        move || client.borrow_mut().ask(Command::LoadOlderReplies)
    });
    actions.on_set_reading({
        let client = client.clone();
        move |thread_root_id, reading| client.borrow_mut().set_reading(&thread_root_id, reading)
    });
    actions.on_retry_message({
        let client = client.clone();
        move |message_id| {
            client.borrow_mut().ask(Command::Retry {
                message_id: message_id.to_string(),
            })
        }
    });
    actions.on_discard_message({
        let client = client.clone();
        move |message_id| {
            client.borrow_mut().ask(Command::Discard {
                message_id: message_id.to_string(),
            })
        }
    });

    let relabel = {
        // Held weakly, as the window is: the client does not keep itself alive.
        let client = Rc::downgrade(&client);
        let relabel = slint::Timer::default();
        relabel.start(slint::TimerMode::Repeated, RELABEL_EVERY, move || {
            client
                .upgrade()
                .inspect(|client| client.borrow_mut().relabel());
        });
        relabel
    };
    client.borrow_mut().relabel_timer = Some(relabel);

    Ok(ui)
}

fn completion(text: &str, name: &str) -> MentionCompletion {
    let completion = mentions::complete(text, name);
    MentionCompletion {
        text: completion.text.into(),
        caret: completion.caret as i32,
    }
}

/// Puts `rows` in `model` in place and in their order. A row that is still
/// there is drawn again only when among `changed` (`None`: any).
fn update_rows<T: Clone + PartialEq + 'static>(
    model: &VecModel<T>,
    rows: Vec<T>,
    id: fn(&T) -> &str,
    changed: Option<&HashSet<String>>,
) {
    let kept: HashSet<String> = rows.iter().map(|row| id(row).to_owned()).collect();
    let mut at = 0;
    for row in rows {
        while model
            .row_data(at)
            .is_some_and(|old| !kept.contains(id(&old)))
        {
            model.remove(at);
        }
        match model.row_data(at) {
            Some(old) if id(&old) == id(&row) => {
                if changed.is_none_or(|changed| changed.contains(id(&row))) && old != row {
                    model.set_row_data(at, row);
                }
            }
            _ => {
                model.insert(at, row);
            }
        }
        at += 1;
    }
    while at < model.row_count() {
        model.remove(at);
    }
}

/// Returns the ids of the messages whose rows may look different now.
fn merge_messages(
    messages: &mut Vec<domain::Message>,
    upserted: Vec<domain::Message>,
    removed: Vec<String>,
) -> HashSet<String> {
    let mut dirty: HashSet<String> = upserted.iter().map(|message| message.id.clone()).collect();
    for id in &removed {
        if let Some(at) = messages.iter().position(|message| &message.id == id) {
            messages.remove(at);
            // What follows may now be folded into another one.
            dirty.extend(messages.get(at).map(|next| next.id.clone()));
        }
    }
    for message in upserted {
        match messages.iter().position(|kept| kept.id == message.id) {
            Some(at) => messages[at] = message,
            None => messages.push(message),
        }
    }
    messages.sort_by_key(sort_key);
    dirty
}

fn sort_key(message: &domain::Message) -> (bool, u64, Timestamp) {
    (
        message.seq.is_none(),
        message.seq.unwrap_or(0),
        message.created_at,
    )
}

impl Client {
    /// The window is alive while one of its callbacks runs and while a change is applied.
    fn ui(&self) -> AppWindow {
        self.window
            .upgrade()
            .expect("the window outlives its own callbacks")
    }

    fn ask(&self, command: Command) {
        self.core.ask(command);
    }

    fn sign_in(&mut self, email: &str, workspace_id: &str, password: &str) {
        let ui = self.ui();
        let data = get_app_data(&ui);
        data.set_signing_in(true);
        data.set_sign_in_error(SharedString::new());
        self.ask(Command::SignIn {
            workspace_id: workspace_id.to_owned(),
            email: email.trim().to_owned(),
            password: Password::new(password.to_owned()),
        });
    }

    /// Asks for the chat to be the open one, on its own: a thread that was open
    /// beside it gives way, and so does the profile over it.
    fn open_conversation(&mut self, conversation_id: &str) {
        let ui = self.ui();
        if self.thread.take().is_some() {
            self.models.thread_replies.clear();
            let data = get_app_data(&ui);
            data.set_thread_root(Message::default());
            data.set_thread_has_older(false);
            data.set_thread_typing(SharedString::new());
            if data.get_side_panel() == SidePanel::Thread {
                data.set_side_panel(SidePanel::None);
            }
            data.set_profile_open(false);
        }
        self.ask(Command::OpenConversation {
            id: conversation_id.to_owned(),
        });
    }

    fn toggle_preference(&mut self, conversation_id: &str, preference: Preference) {
        let Some(known) = self
            .conversations
            .iter()
            .find(|conversation| conversation.id == conversation_id)
        else {
            return;
        };
        self.ask(Command::SetPreference {
            conversation_id: conversation_id.to_owned(),
            preference,
            value: !known.preference(preference),
        });
    }

    fn send_message(&mut self, conversation_id: &str, thread_root_id: &str, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let text = match self.viewer.as_ref() {
            Some(viewer) => mentions::tokenized(text, &viewer.members),
            None => return,
        };
        self.ask(Command::Send {
            conversation_id: conversation_id.to_owned(),
            thread_root_id: (!thread_root_id.is_empty()).then(|| thread_root_id.to_owned()),
            text,
        });
    }

    fn set_typing(&mut self, conversation_id: &str, thread_root_id: &str, typing: bool) {
        if conversation_id
            != get_app_data(&self.ui())
                .get_active_conversation_id()
                .as_str()
        {
            return;
        }
        self.ask(Command::Typing {
            thread_root_id: (!thread_root_id.is_empty()).then(|| thread_root_id.to_owned()),
            typing,
        });
    }

    fn set_reading(&mut self, thread_root_id: &str, reading: bool) {
        self.ask(Command::Reading {
            thread_root_id: (!thread_root_id.is_empty()).then(|| thread_root_id.to_owned()),
            reading,
        });
    }

    fn toggle_reaction(&mut self, message_id: &str, emoji: &str) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let mine = |message: &domain::Message| {
            message.reactions.iter().any(|reaction| {
                reaction.emoji == emoji && reaction.user_ids.iter().any(|who| who == &viewer.me.id)
            })
        };
        let in_chat = self.chat.iter().flat_map(|chat| chat.messages.iter());
        let in_thread = self
            .thread
            .iter()
            .flat_map(|thread| thread.replies.iter().chain(std::iter::once(&thread.root)));
        let message = in_chat
            .chain(in_thread)
            .find(|message| message.id == message_id);
        let Some(active) = message.map(|message| !mine(message)) else {
            return;
        };
        self.ask(Command::SetReaction {
            message_id: message_id.to_owned(),
            emoji: emoji.to_owned(),
            active,
        });
    }

    fn close_side_panel(&mut self) {
        let ui = self.ui();
        if get_app_data(&ui).get_side_panel() == SidePanel::Thread {
            // The core reads and types there no more.
            self.ask(Command::HideThread);
            self.thread = None;
            get_app_data(&ui).set_thread_typing(SharedString::new());
        }
        get_app_data(&ui).set_side_panel(SidePanel::None);
    }

    fn show_profile(&mut self, member_id: &str) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let Some(member) = viewer.members.get(member_id) else {
            return;
        };
        let ui = self.ui();
        let data = get_app_data(&ui);
        data.set_profile_member(presenter::member(member, &viewer.me.id, Timestamp::now()));
        data.set_profile_open(true);
    }

    fn mention_suggestions(&self, text: &str) -> ModelRc<Member> {
        let Some(viewer) = self.viewer.as_ref() else {
            return ModelRc::default();
        };
        let Some(query) = mentions::query(text) else {
            return ModelRc::default();
        };
        let now = Timestamp::now();
        let rows: Vec<Member> = mentions::suggestions(&self.mention_candidates, query.typed)
            .into_iter()
            .map(|member| presenter::member(member, &viewer.me.id, now))
            .collect();
        ModelRc::from(Rc::new(VecModel::from(rows)))
    }
}

fn get_app_data(ui: &AppWindow) -> AppData<'_> {
    ui.global::<AppData>()
}

impl Client {
    pub(super) fn on_change(&mut self, change: Change) {
        let ui = self.ui();
        let data = get_app_data(&ui);
        match change {
            Change::Connectivity(status) => {
                data.set_connectivity_status(Self::connectivity_status(status))
            }
            Change::Workspaces(workspaces) => {
                let rows: Vec<Workspace> = workspaces.iter().map(presenter::workspace).collect();
                self.models.workspaces.set_vec(rows);
            }
            Change::SignedIn { me, workspace } => self.on_signed_in(&ui, me, workspace),
            Change::SignedOut => self.on_signed_out(&ui),
            Change::SignInFailed(error) => {
                data.set_signing_in(false);
                data.set_sign_in_error(presenter::sign_in_error(&error).into());
            }
            Change::MemberList(members) => {
                let Some(viewer) = self.viewer.as_mut() else {
                    return;
                };
                viewer.members = members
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
                update_rows(&self.models.members, rows, |row| row.id.as_str(), None);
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
                viewer.members.insert(member.id.clone(), member);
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
                    .chat
                    .as_ref()
                    .is_some_and(|chat| chat.conversation_id == id);
                if open {
                    self.chat = None;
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
            Change::ChatOpened(chat) => self.chat_opened(
                &ui,
                Chat {
                    conversation_id: chat.conversation_id,
                    messages: chat.messages,
                    has_older: chat.has_older,
                },
            ),
            Change::ChatChanged { upserted, removed } => self.chat_changed(&ui, upserted, removed),
            Change::ChatPrepended(page) => self.chat_prepended(&ui, page.messages, page.has_older),
            Change::ThreadOpened(thread) => self.thread_opened(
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
            Change::ThreadClosed => self.thread_closed(&ui),
            Change::Typing {
                thread_root_id,
                members,
            } => {
                let told = self.thread.as_ref().is_some_and(|thread| {
                    thread_root_id.as_deref() == Some(thread.root.id.as_str())
                });
                match thread_root_id {
                    None => data.set_typing(presenter::typing_line(&members, "typing")),
                    Some(_) if told => {
                        data.set_thread_typing(presenter::typing_line(&members, "replying"))
                    }
                    Some(_) => {}
                }
            }
            // Said once, as the core goes: it cannot go on, and says so.
            Change::CoreFailed(why) => data.set_failure(why.into()),
        }
    }

    fn connectivity_status(status: spider_core::ConnectivityStatus) -> crate::ConnectivityStatus {
        match status {
            spider_core::ConnectivityStatus::Offline => crate::ConnectivityStatus::Offline,
            spider_core::ConnectivityStatus::Connecting => crate::ConnectivityStatus::Connecting,
            spider_core::ConnectivityStatus::Online => crate::ConnectivityStatus::Online,
        }
    }

    /// As far as the cache knows it: everybody, the chats and the open chat follow from the stream.
    fn on_signed_in(&mut self, ui: &AppWindow, me: domain::Member, workspace: String) {
        self.viewer = Some(Viewer {
            me: me.clone(),
            members: HashMap::new(),
        });
        let data = get_app_data(ui);
        data.set_workspace_name(workspace.into());
        data.set_me(presenter::member(&me, &me.id, Timestamp::now()));
        data.set_signing_in(false);
        data.set_sign_in_error(SharedString::new());
        data.set_side_panel(SidePanel::None);
        data.set_profile_open(false);
        data.set_signed_in(true);
    }

    fn on_signed_out(&mut self, ui: &AppWindow) {
        self.viewer = None;
        self.mention_candidates.clear();
        self.conversations.clear();
        self.chat = None;
        self.thread = None;
        self.models.members.clear();
        self.models.channels.clear();
        self.models.directs.clear();
        self.models.favorites.clear();
        self.models.messages.clear();
        self.models.thread_replies.clear();

        let data = get_app_data(ui);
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

    fn show_conversations(&mut self, ui: &AppWindow) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let rows: Vec<Conversation> = self
            .conversations
            .iter()
            .map(|conversation| presenter::conversation(conversation, &viewer.members))
            .collect();
        let of = |kept: fn(&Conversation) -> bool| -> Vec<Conversation> {
            rows.iter().filter(|row| kept(row)).cloned().collect()
        };
        update_rows(
            &self.models.channels,
            of(|row| row.kind == ConversationKind::Channel),
            |row| row.id.as_str(),
            None,
        );
        update_rows(
            &self.models.directs,
            of(|row| row.kind == ConversationKind::Direct),
            |row| row.id.as_str(),
            None,
        );
        update_rows(
            &self.models.favorites,
            of(|row| row.favorite),
            |row| row.id.as_str(),
            None,
        );
        self.show_active_conversation(ui);
    }

    fn show_active_conversation(&self, ui: &AppWindow) {
        let (Some(viewer), Some(chat)) = (self.viewer.as_ref(), self.chat.as_ref()) else {
            return;
        };
        let Some(conversation) = self
            .conversations
            .iter()
            .find(|conversation| conversation.id == chat.conversation_id)
        else {
            return;
        };
        get_app_data(ui)
            .set_active_conversation(presenter::conversation(conversation, &viewer.members));
    }

    fn mention_candidates_of(&self, conversation_id: &str) -> Vec<domain::Member> {
        let Some(viewer) = self.viewer.as_ref() else {
            return Vec::new();
        };
        self.conversations
            .iter()
            .filter(|conversation| conversation.id == conversation_id)
            .flat_map(|conversation| &conversation.member_ids)
            .filter_map(|id| viewer.members.get(id).cloned())
            .collect()
    }

    fn message_rows(&self, messages: Option<&Vec<domain::Message>>) -> Vec<Message> {
        let (Some(viewer), Some(messages)) = (self.viewer.as_ref(), messages) else {
            return Vec::new();
        };
        let view = MessageView::new(
            &viewer.me,
            &viewer.members,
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
            &viewer.members,
            Timestamp::now(),
            self.mention_color,
        )
        .message(&thread.root, None)
    }

    /// The chat that is open already stays as it is: its messages are put in place,
    /// row by row, and the thread, the profile and the scroll stay.
    fn chat_opened(&mut self, ui: &AppWindow, chat: Chat) {
        let same_chat = self
            .chat
            .as_ref()
            .is_some_and(|shown| shown.conversation_id == chat.conversation_id);
        self.mention_candidates = self.mention_candidates_of(&chat.conversation_id);
        let has_older = chat.has_older;
        self.chat = Some(chat);
        let rows = self.message_rows(self.chat.as_ref().map(|chat| &chat.messages));
        if same_chat {
            update_rows(&self.models.messages, rows, |row| row.id.as_str(), None);
            get_app_data(ui).set_has_older(has_older);
            self.show_active_conversation(ui);
            return;
        }
        self.models.messages.set_vec(rows);
        // The thread beside the chat belonged to the conversation that was open.
        self.thread = None;
        self.models.thread_replies.clear();

        let data = get_app_data(ui);
        data.set_thread_root(Message::default());
        data.set_thread_has_older(false);
        data.set_has_older(has_older);
        data.set_typing(SharedString::new());
        data.set_thread_typing(SharedString::new());
        data.set_side_panel(SidePanel::None);
        data.set_profile_open(false);
        // The id goes last: the chat view starts over when it changes.
        data.set_active_conversation_id(
            self.chat.as_ref().map_or_else(SharedString::new, |chat| {
                chat.conversation_id.clone().into()
            }),
        );
        self.show_active_conversation(ui);
    }

    fn chat_changed(
        &mut self,
        ui: &AppWindow,
        upserted: Vec<domain::Message>,
        removed: Vec<String>,
    ) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        let dirty = merge_messages(&mut chat.messages, upserted, removed);
        let rows = self.message_rows(self.chat.as_ref().map(|chat| &chat.messages));
        update_rows(
            &self.models.messages,
            rows,
            |row| row.id.as_str(),
            Some(&dirty),
        );
        // The root of the open thread is a message of the chat as well.
        if self
            .thread
            .as_ref()
            .is_some_and(|thread| dirty.contains(&thread.root.id))
        {
            get_app_data(ui).set_thread_root(self.thread_root_row());
        }
    }

    fn chat_prepended(&mut self, ui: &AppWindow, mut older: Vec<domain::Message>, has_older: bool) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        // The chat keeps what is on screen where it is while they are put on top.
        get_app_data(ui).set_anchoring(true);
        older.append(&mut chat.messages);
        chat.messages = older;
        chat.has_older = has_older;
        let rows = self.message_rows(self.chat.as_ref().map(|chat| &chat.messages));
        update_rows(
            &self.models.messages,
            rows,
            |row| row.id.as_str(),
            Some(&HashSet::new()),
        );
        get_app_data(ui).set_has_older(has_older);
    }

    /// The thread that is there already stays as it is: its replies are put in
    /// place, row by row, and whoever was typing goes on being said of.
    fn thread_opened(&mut self, ui: &AppWindow, thread: Thread) {
        let same_thread = self
            .thread
            .as_ref()
            .is_some_and(|shown| shown.root.id == thread.root.id);
        self.thread = Some(thread);
        let root = self.thread_root_row();
        let rows = self.message_rows(self.thread.as_ref().map(|thread| &thread.replies));
        let data = get_app_data(ui);
        let has_older = self.thread.as_ref().is_some_and(|thread| thread.has_older);
        if same_thread {
            update_rows(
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

    /// The core let go of the thread — its root is no longer in the chat. What
    /// was shown of it goes; the profile over it stays, as when the thread is
    /// closed by hand.
    fn thread_closed(&mut self, ui: &AppWindow) {
        self.thread = None;
        self.models.thread_replies.clear();
        let data = get_app_data(ui);
        data.set_thread_root(Message::default());
        data.set_thread_has_older(false);
        data.set_thread_typing(SharedString::new());
        if data.get_side_panel() == SidePanel::Thread {
            data.set_side_panel(SidePanel::None);
        }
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
        let dirty = merge_messages(&mut thread.replies, replies, gone);
        let rows = self.message_rows(self.thread.as_ref().map(|thread| &thread.replies));
        update_rows(
            &self.models.thread_replies,
            rows,
            |row| row.id.as_str(),
            Some(&dirty),
        );
        if root_told {
            get_app_data(ui).set_thread_root(self.thread_root_row());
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
        get_app_data(ui).set_thread_anchoring(true);
        older.append(&mut thread.replies);
        thread.replies = older;
        thread.has_older = has_older;
        let rows = self.message_rows(self.thread.as_ref().map(|thread| &thread.replies));
        update_rows(
            &self.models.thread_replies,
            rows,
            |row| row.id.as_str(),
            Some(&HashSet::new()),
        );
        get_app_data(ui).set_thread_has_older(has_older);
    }

    pub(super) fn relabel(&mut self) {
        let ui = self.ui();
        let rows = self.message_rows(self.chat.as_ref().map(|chat| &chat.messages));
        update_rows(&self.models.messages, rows, |row| row.id.as_str(), None);
        let rows = self.message_rows(self.thread.as_ref().map(|thread| &thread.replies));
        update_rows(
            &self.models.thread_replies,
            rows,
            |row| row.id.as_str(),
            None,
        );
        if self.thread.is_some() {
            get_app_data(&ui).set_thread_root(self.thread_root_row());
        }
    }
}
