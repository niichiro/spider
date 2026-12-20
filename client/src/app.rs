use crate::{
    Actions, AppData, AppWindow, Conversation, Emoji, Member, MentionCompletion, Message,
    SidePanel, Theme, Workspace,
};
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};
use spider_core::{
    Change, Command, Core, MemberRow, MessageRow, Options, Password, RowOp, model::Preference,
    start,
};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};
use tokio::sync::mpsc::UnboundedReceiver;

#[cfg(feature = "test-hooks")]
use std::time::Instant;

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("the window could not be made: {0}")]
    Window(slint::PlatformError),
    #[error("the event loop would take no task that shows what the core says: {0}")]
    EventLoop(slint::EventLoopError),
    #[error(transparent)]
    Core(#[from] spider_core::Error),
}

impl From<slint::PlatformError> for StartError {
    fn from(error: slint::PlatformError) -> Self {
        Self::Window(error)
    }
}

/// The UI's end of the channel: one change wakes the event loop once, and an empty channel
/// costs nothing. Ends when the core does (the channel closes) or when the window is gone.
async fn show_changes(client: Weak<RefCell<Client>>, mut changes: UnboundedReceiver<Change>) {
    while let Some(change) = changes.recv().await {
        let Some(client) = client.upgrade() else {
            return;
        };
        client.borrow_mut().apply_change(change);
        #[cfg(feature = "test-hooks")]
        LAST_CHANGE_AT.with(|last| last.set(Some(Instant::now())));
    }
}

/// Handed to the globals once, then told of row by row.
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

struct Client {
    /// Held weakly: the window is what keeps the client alive.
    window: slint::Weak<AppWindow>,
    core: Box<dyn Core>,
    models: Models,
    /// The chat shown, by id: the view starts over when it changes.
    chat_id: Option<String>,
    /// The root of the thread shown beside the chat, by id.
    thread_root_id: Option<String>,
    /// Who a `@` can address in the open chat, in the order the core lists them.
    mention_candidates: Vec<MemberRow>,
}

pub fn build(mut options: Options) -> Result<AppWindow, StartError> {
    let ui = AppWindow::new()?;
    // The core sets mentions in the color of the theme.
    options.mention_color = rgb(ui.global::<Theme>().get_accent());
    let (core, changes) = start(options)?;
    let client = Rc::new(RefCell::new(Client {
        window: ui.as_weak(),
        core,
        models: Models::default(),
        chat_id: None,
        thread_root_id: None,
        mention_candidates: Vec::new(),
    }));

    let data = ui.global::<AppData>();
    {
        let client = client.borrow();
        client
            .models
            .emoji
            .set_vec(rows_of(spider_core::quick_reactions()));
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

    slint::spawn_local(show_changes(Rc::downgrade(&client), changes))
        .map_err(StartError::EventLoop)?;

    Ok(ui)
}

/// The color as the core marks a mention with it: `0xRRGGBB`.
fn rgb(color: Color) -> u32 {
    (u32::from(color.red()) << 16) | (u32::from(color.green()) << 8) | u32::from(color.blue())
}

fn completion(text: &str, name: &str) -> MentionCompletion {
    let completion = spider_core::complete(text, name);
    MentionCompletion {
        text: completion.text.into(),
        caret: completion.caret as i32,
    }
}

/// Does with a list what the core says of it, one row at a time: a row that
/// came in is put where it goes, and one that went is taken out.
fn shown<T: Clone + 'static>(model: &VecModel<T>, ops: &[RowOp<impl Into<T> + Clone>]) {
    for op in ops {
        match op {
            RowOp::Insert { at, row } => model.insert(*at, row.clone().into()),
            RowOp::Set { at, row } => model.set_row_data(*at, row.clone().into()),
            RowOp::Remove { at } => {
                model.remove(*at);
            }
        }
    }
}

fn rows_of<T: Clone + 'static>(rows: Vec<impl Into<T>>) -> Vec<T> {
    rows.into_iter().map(Into::into).collect()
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
        let data = ui.global::<AppData>();
        data.set_signing_in(true);
        data.set_sign_in_error(SharedString::new());
        self.ask(Command::SignIn {
            workspace_id: workspace_id.to_owned(),
            email: email.trim().to_owned(),
            password: Password::new(password.to_owned()),
        });
    }

    /// Asks for the chat to be the open one, on its own: a thread that is open
    /// beside it gives way, and so does the profile over it.
    fn open_conversation(&mut self, conversation_id: &str) {
        if self.thread_root_id.is_some() {
            self.ui().global::<AppData>().set_profile_open(false);
        }
        self.ask(Command::OpenConversation {
            id: conversation_id.to_owned(),
        });
    }

    fn toggle_preference(&mut self, conversation_id: &str, preference: Preference) {
        self.ask(Command::TogglePreference {
            conversation_id: conversation_id.to_owned(),
            preference,
        });
    }

    /// The text goes as the composer shows it: the core knows whom a `@` names.
    fn send_message(&mut self, conversation_id: &str, thread_root_id: &str, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.ask(Command::Send {
            conversation_id: conversation_id.to_owned(),
            thread_root_id: (!thread_root_id.is_empty()).then(|| thread_root_id.to_owned()),
            text: text.to_owned(),
        });
    }

    fn set_typing(&mut self, conversation_id: &str, thread_root_id: &str, typing: bool) {
        if conversation_id
            != self
                .ui()
                .global::<AppData>()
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
        self.ask(Command::ToggleReaction {
            message_id: message_id.to_owned(),
            emoji: emoji.to_owned(),
        });
    }

    fn close_side_panel(&mut self) {
        let ui = self.ui();
        if ui.global::<AppData>().get_side_panel() == SidePanel::Thread {
            // The core is done with the thread; it says so, and what was shown of it goes.
            self.ask(Command::HideThread);
        }
        ui.global::<AppData>().set_side_panel(SidePanel::None);
    }

    /// The member as the list of members shows them.
    fn show_profile(&mut self, member_id: &str) {
        let members = &self.models.members;
        let member = (0..members.row_count()).find_map(|at| {
            members
                .row_data(at)
                .filter(|member| member.id.as_str() == member_id)
        });
        let Some(member) = member else {
            return;
        };
        let ui = self.ui();
        let data = ui.global::<AppData>();
        data.set_profile_member(member);
        data.set_profile_open(true);
    }

    /// Who a typed `@` may be naming, the best matches first.
    fn mention_suggestions(&self, text: &str) -> ModelRc<Member> {
        let Some(query) = spider_core::query(text) else {
            return ModelRc::default();
        };
        let rows: Vec<Member> = spider_core::suggestions(&self.mention_candidates, query.typed)
            .into_iter()
            .map(|member| member.clone().into())
            .collect();
        ModelRc::from(Rc::new(VecModel::from(rows)))
    }

    fn apply_change(&mut self, change: Change) {
        let ui = self.ui();
        let data = ui.global::<AppData>();
        match change {
            Change::Connectivity(status) => {
                data.set_connectivity_status(Self::connectivity_status(status))
            }
            Change::Workspaces(rows) => self.models.workspaces.set_vec(rows_of(rows)),
            Change::SignedIn { me, workspace } => {
                data.set_workspace_name(workspace.into());
                data.set_me(me.into());
                data.set_signing_in(false);
                data.set_sign_in_error(SharedString::new());
                data.set_side_panel(SidePanel::None);
                data.set_profile_open(false);
                data.set_signed_in(true);
            }
            Change::SignedOut => self.signed_out(&ui),
            Change::SignInFailed { text, .. } => {
                data.set_signing_in(false);
                data.set_sign_in_error(text.into());
            }
            Change::Me(me) => data.set_me(me.into()),
            Change::Members(ops) => shown(&self.models.members, &ops),
            Change::Channels(ops) => shown(&self.models.channels, &ops),
            Change::Directs(ops) => shown(&self.models.directs, &ops),
            Change::Favorites(ops) => shown(&self.models.favorites, &ops),
            Change::ActiveConversation(chat) => data.set_active_conversation(chat.into()),
            Change::MentionCandidates(members) => self.mention_candidates = members,
            Change::ChatOpened {
                conversation_id,
                ops,
                has_older,
            } => self.chat_opened(&ui, &conversation_id, &ops, has_older),
            Change::ChatChanged(ops) => shown(&self.models.messages, &ops),
            Change::ChatPrepended { ops, has_older } => {
                // The chat keeps what is on screen where it is while the page is put on top.
                data.set_anchoring(true);
                shown(&self.models.messages, &ops);
                data.set_has_older(has_older);
            }
            Change::ChatClosed => self.chat_closed(&ui),
            Change::ThreadOpened {
                root,
                ops,
                has_older,
            } => self.thread_opened(&ui, root, &ops, has_older),
            Change::ThreadChanged { root, ops } => {
                shown(&self.models.thread_replies, &ops);
                if let Some(root) = root {
                    data.set_thread_root(root.into());
                }
            }
            Change::ThreadPrepended { ops, has_older } => {
                data.set_thread_anchoring(true);
                shown(&self.models.thread_replies, &ops);
                data.set_thread_has_older(has_older);
            }
            Change::ThreadClosed => self.thread_closed(&ui),
            Change::Typing {
                thread_root_id,
                line,
            } => {
                // Of a thread, only while that thread is the one shown.
                let shown = thread_root_id.is_some() && thread_root_id == self.thread_root_id;
                match thread_root_id {
                    None => data.set_typing(line.into()),
                    Some(_) if shown => data.set_thread_typing(line.into()),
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

    /// Nothing of the workspace is shown any more.
    fn signed_out(&mut self, ui: &AppWindow) {
        self.chat_id = None;
        self.thread_root_id = None;
        self.mention_candidates.clear();
        self.models.members.clear();
        self.models.channels.clear();
        self.models.directs.clear();
        self.models.favorites.clear();
        self.models.messages.clear();
        self.models.thread_replies.clear();

        let data = ui.global::<AppData>();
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

    /// The chat that is open already stays as it is: its rows are told of on
    /// top of what is shown, and the thread, the profile and the scroll stay.
    fn chat_opened(
        &mut self,
        ui: &AppWindow,
        conversation_id: &str,
        ops: &[RowOp<MessageRow>],
        has_older: bool,
    ) {
        let same_chat = self.chat_id.as_deref() == Some(conversation_id);
        self.chat_id = Some(conversation_id.to_owned());
        // Of another chat the operations are counted from an empty list.
        if !same_chat {
            self.models.messages.clear();
        }
        shown(&self.models.messages, ops);
        ui.global::<AppData>().set_has_older(has_older);
        if same_chat {
            return;
        }
        // The thread beside the chat belonged to the conversation that was open.
        self.thread_root_id = None;
        self.models.thread_replies.clear();

        let data = ui.global::<AppData>();
        data.set_thread_root(Message::default());
        data.set_thread_has_older(false);
        data.set_typing(SharedString::new());
        data.set_thread_typing(SharedString::new());
        data.set_side_panel(SidePanel::None);
        data.set_profile_open(false);
        // The id goes last: the chat view starts over when it changes.
        data.set_active_conversation_id(conversation_id.into());
    }

    /// The chat that was open is open no more, and nothing took its place.
    fn chat_closed(&mut self, ui: &AppWindow) {
        self.chat_id = None;
        self.models.messages.clear();
        self.thread_closed(ui);
        let data = ui.global::<AppData>();
        data.set_has_older(false);
        data.set_typing(SharedString::new());
        data.set_active_conversation_id(SharedString::new());
        data.set_active_conversation(Conversation::default());
    }

    /// The thread that is there already stays as it is: its replies are told of
    /// on top of what is shown, and whoever was typing goes on being said of.
    fn thread_opened(
        &mut self,
        ui: &AppWindow,
        root: MessageRow,
        ops: &[RowOp<MessageRow>],
        has_older: bool,
    ) {
        let same_thread = self.thread_root_id.as_deref() == Some(root.id.as_str());
        self.thread_root_id = Some(root.id.clone());
        // Of another thread the operations are counted from an empty list.
        if !same_thread {
            self.models.thread_replies.clear();
        }
        shown(&self.models.thread_replies, ops);
        let data = ui.global::<AppData>();
        data.set_thread_root(root.into());
        data.set_thread_has_older(has_older);
        if same_thread {
            return;
        }
        data.set_thread_typing(SharedString::new());
        data.set_side_panel(SidePanel::Thread);
    }

    /// What was shown of the thread goes; the profile over it stays, as when
    /// the thread is closed by hand.
    fn thread_closed(&mut self, ui: &AppWindow) {
        self.thread_root_id = None;
        self.models.thread_replies.clear();
        let data = ui.global::<AppData>();
        data.set_thread_root(Message::default());
        data.set_thread_has_older(false);
        data.set_thread_typing(SharedString::new());
        if data.get_side_panel() == SidePanel::Thread {
            data.set_side_panel(SidePanel::None);
        }
    }
}

#[cfg(feature = "test-hooks")]
thread_local! {
    static LAST_CHANGE_AT: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// For a tool that drives the UI and wants to look once it settled.
#[cfg(feature = "test-hooks")]
pub fn last_change_at() -> Option<Instant> {
    LAST_CHANGE_AT.with(std::cell::Cell::get)
}
