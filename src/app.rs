//! Wires the UI to the backend: every `Actions` callback ends up here, and
//! every change is pushed back to the UI through `AppData`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::backend::Backend;
use crate::mentions;
use crate::model::{self as domain, Preference, Timestamp};
use crate::presenter::{self, MessageView};
use crate::{
    Actions, AppData, AppWindow, Conversation, ConversationKind, Emoji, Member, MentionCompletion,
    Message, SidePanel, Theme, Workspace,
};

/// How often the client takes what is new from the backend: what got
/// delivered and read, who is typing, what others wrote.
const SYNC_EVERY: Duration = Duration::from_millis(500);

/// The lists and logs behind the UI, handed to the globals once and then
/// mutated in place.
#[derive(Default)]
struct Models {
    workspaces: Rc<VecModel<Workspace>>,
    hints: Rc<VecModel<SharedString>>,
    emoji: Rc<VecModel<Emoji>>,
    members: Rc<VecModel<Member>>,
    channels: Rc<VecModel<Conversation>>,
    directs: Rc<VecModel<Conversation>>,
    favorites: Rc<VecModel<Conversation>>,
    messages: Rc<VecModel<Message>>,
    thread_replies: Rc<VecModel<Message>>,
}

/// The member who is signed in, with everything the presentation needs to
/// know about them.
struct Viewer {
    session: domain::Session,
    me: domain::Member,
    /// The members of the workspace by id.
    directory: HashMap<String, domain::Member>,
}

/// A thread as the UI shows it.
#[derive(PartialEq)]
struct Thread {
    root: domain::Message,
    replies: Vec<domain::Message>,
}

struct Client {
    /// Held weakly: the window is what keeps the client alive.
    window: slint::Weak<AppWindow>,
    backend: Box<dyn Backend>,
    /// `None` while the sign-in screen is up.
    viewer: Option<Viewer>,
    models: Models,
    /// Who `@` can address in the open chat.
    mention_candidates: Vec<domain::Member>,
    /// The color a mention is shown in, read from the theme once.
    mention_color: Color,
    /// What the UI shows, as the backend had it when it was drawn: the chat
    /// lists, the log of the open chat and the last thread. What did not
    /// change since is not drawn again.
    conversations: Vec<domain::Conversation>,
    log: Option<(String, Vec<domain::Message>)>,
    thread: Option<Thread>,
    /// Takes what is new from the backend every `SYNC_EVERY`.
    sync: Option<slint::Timer>,
}

pub fn build(backend: Box<dyn Backend>) -> Result<AppWindow, slint::PlatformError> {
    let ui = AppWindow::new()?;
    let client = Client {
        window: ui.as_weak(),
        backend,
        viewer: None,
        models: Models::default(),
        mention_candidates: Vec::new(),
        mention_color: ui.global::<Theme>().get_accent(),
        conversations: Vec::new(),
        log: None,
        thread: None,
        sync: None,
    };
    let workspaces: Vec<Workspace> = client
        .backend
        .workspaces()
        .iter()
        .map(presenter::workspace)
        .collect();
    let hints: Vec<SharedString> = client
        .backend
        .sign_in_hints()
        .into_iter()
        .map(Into::into)
        .collect();
    client.models.workspaces.set_vec(workspaces);
    client.models.hints.set_vec(hints);
    client.models.emoji.set_vec(presenter::quick_reactions());

    let data = ui.global::<AppData>();
    data.set_workspaces(ModelRc::from(client.models.workspaces.clone()));
    data.set_demo_accounts(ModelRc::from(client.models.hints.clone()));
    data.set_quick_reactions(ModelRc::from(client.models.emoji.clone()));
    data.set_members(ModelRc::from(client.models.members.clone()));
    data.set_channels(ModelRc::from(client.models.channels.clone()));
    data.set_directs(ModelRc::from(client.models.directs.clone()));
    data.set_favorites(ModelRc::from(client.models.favorites.clone()));
    data.set_messages(ModelRc::from(client.models.messages.clone()));
    data.set_thread_replies(ModelRc::from(client.models.thread_replies.clone()));

    let client = Rc::new(RefCell::new(client));
    let actions = ui.global::<Actions>();
    actions.on_sign_in({
        let client = client.clone();
        move |email, workspace_id| client.borrow_mut().sign_in(&email, &workspace_id)
    });
    actions.on_sign_out({
        let client = client.clone();
        move || client.borrow_mut().sign_out()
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
        move |root_id| client.borrow_mut().show_thread(&root_id)
    });
    actions.on_show_members({
        let client = client.clone();
        move || client.borrow().show_members()
    });
    actions.on_close_side_panel({
        let client = client.clone();
        move || client.borrow().close_side_panel()
    });
    actions.on_show_profile({
        let client = client.clone();
        move |member_id| client.borrow_mut().show_profile(&member_id)
    });
    actions.on_close_profile({
        let client = client.clone();
        move || client.borrow().close_profile()
    });
    actions.on_message_member({
        let client = client.clone();
        move |member_id| client.borrow_mut().message_member(&member_id)
    });
    actions.on_mention_suggestions({
        let client = client.clone();
        move |text| client.borrow().mention_suggestions(&text)
    });
    actions.on_mention_completion(|text, name| completion(&text, &name));

    let sync = {
        // Held weakly, as the window is: the client does not keep itself alive.
        let client = Rc::downgrade(&client);
        let sync = slint::Timer::default();
        sync.start(slint::TimerMode::Repeated, SYNC_EVERY, move || {
            client
                .upgrade()
                .inspect(|client| client.borrow_mut().sync());
        });
        sync
    };
    client.borrow_mut().sync = Some(sync);

    Ok(ui)
}

/// The text of the composer after the `@` at its end grew into `name`.
fn completion(text: &str, name: &str) -> MentionCompletion {
    let completion = mentions::complete(text, name);
    MentionCompletion {
        text: completion.text.into(),
        caret: completion.caret as i32,
    }
}

impl Client {
    /// The window is alive for as long as one of its callbacks runs.
    fn ui(&self) -> AppWindow {
        self.window
            .upgrade()
            .expect("the window outlives its own callbacks")
    }

    fn sign_in(&mut self, email: &str, workspace_id: &str) {
        let ui = self.ui();
        let data = data(&ui);
        match self.backend.sign_in(workspace_id, email) {
            Ok(session) => {
                data.set_sign_in_error("".into());
                self.enter_workspace(&ui, session);
                data.set_signed_in(true);
            }
            Err(error) => data.set_sign_in_error(presenter::sign_in_error(&error).into()),
        }
    }

    fn sign_out(&mut self) {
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

        let ui = self.ui();
        let data = data(&ui);
        data.set_side_panel(SidePanel::None);
        data.set_profile_open(false);
        data.set_active_conversation_id("".into());
        data.set_active_conversation(Conversation::default());
        data.set_typing("".into());
        data.set_thread_typing("".into());
        data.set_sign_in_error("".into());
        data.set_signed_in(false);
    }

    fn enter_workspace(&mut self, ui: &AppWindow, session: domain::Session) {
        let Some(me) = self.backend.member(&session.user_id) else {
            return;
        };
        let now = Timestamp::now();
        let members = self.backend.members(&session.workspace_id);
        self.viewer = Some(Viewer {
            session: session.clone(),
            me: me.clone(),
            directory: members
                .iter()
                .map(|member| (member.id.clone(), member.clone()))
                .collect(),
        });

        let data = data(ui);
        data.set_workspace_name(self.workspace_name(&session.workspace_id));
        data.set_me(presenter::member(&me, &me.id, now));
        let rows: Vec<Member> = members
            .iter()
            .map(|member| presenter::member(member, &me.id, now))
            .collect();
        self.models.members.set_vec(rows);
        data.set_side_panel(SidePanel::None);
        data.set_profile_open(false);
        self.refresh_conversations(ui);

        // Pick up where the user left off, or land in the first channel.
        let known = |id: &str| {
            [
                &self.models.channels,
                &self.models.directs,
                &self.models.favorites,
            ]
            .iter()
            .any(|list| {
                list.iter()
                    .any(|conversation| conversation.id.as_str() == id)
            })
        };
        let landing = session
            .resume_at
            .as_deref()
            .filter(|id| known(id))
            .map(SharedString::from)
            .or_else(|| self.models.channels.row_data(0).map(|channel| channel.id));
        match landing {
            Some(id) if !id.is_empty() => self.open_conversation(id.as_str()),
            _ => data.set_active_conversation_id("".into()),
        }
    }

    fn workspace_name(&self, id: &str) -> SharedString {
        self.models
            .workspaces
            .iter()
            .find(|workspace| workspace.id.as_str() == id)
            .map_or_else(SharedString::new, |workspace| workspace.name.clone())
    }

    /// Shows the chat lists as the backend has them now, and with them the
    /// header of the open chat. Nothing is drawn again when nothing changed.
    fn refresh_conversations(&mut self, ui: &AppWindow) {
        let conversations = match self.viewer.as_ref() {
            Some(viewer) => self
                .backend
                .conversations(&viewer.session.workspace_id, &viewer.me.id),
            None => return,
        };
        if conversations == self.conversations {
            return;
        }
        self.conversations = conversations;
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let rows: Vec<Conversation> = self
            .conversations
            .iter()
            .map(|conversation| presenter::conversation(conversation, &viewer.directory))
            .collect();
        let of_kind = |kind| -> Vec<Conversation> {
            rows.iter()
                .filter(|row| row.kind == kind)
                .cloned()
                .collect()
        };
        self.models
            .channels
            .set_vec(of_kind(ConversationKind::Channel));
        self.models
            .directs
            .set_vec(of_kind(ConversationKind::Direct));
        let favorites: Vec<Conversation> =
            rows.iter().filter(|row| row.favorite).cloned().collect();
        self.models.favorites.set_vec(favorites);
        self.show_active_chat(ui);
    }

    /// Puts the open chat into the header, from the lists as they are shown.
    fn show_active_chat(&self, ui: &AppWindow) {
        let active = data(ui).get_active_conversation_id();
        let shown = [
            &self.models.channels,
            &self.models.directs,
            &self.models.favorites,
        ]
        .into_iter()
        .flat_map(|list| list.iter())
        .find(|conversation| conversation.id == active);
        if let Some(shown) = shown {
            data(ui).set_active_conversation(shown);
        }
    }

    fn open_conversation(&mut self, conversation_id: &str) {
        if self.viewer.is_none() {
            return;
        }
        let ui = self.ui();
        let data = data(&ui);
        // The id goes first: the header is filled from the lists by it.
        data.set_active_conversation_id(conversation_id.into());
        data.set_side_panel(SidePanel::None);
        data.set_profile_open(false);
        self.mention_candidates = self.backend.mention_candidates(conversation_id);
        // The chat is read first: the lists then show it read, and the header
        // tells it whether or not they changed.
        self.refresh_log(&ui);
        self.refresh_conversations(&ui);
        self.show_active_chat(&ui);
        self.show_typing(&ui);
    }

    /// Shows the log of the open chat as the backend has it now. The chat is
    /// open, so what came into it is read.
    fn refresh_log(&mut self, ui: &AppWindow) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let conversation_id = data(ui).get_active_conversation_id();
        if conversation_id.is_empty() {
            return;
        }
        let history = self.backend.history(&conversation_id);
        let shown = self.log.as_ref().is_some_and(|(shown, messages)| {
            *shown == conversation_id.as_str() && *messages == history
        });
        if shown {
            return;
        }
        self.backend.mark_read(&viewer.me.id, &conversation_id);
        // Reading shows on the messages of everybody else.
        let history = self.backend.history(&conversation_id);
        self.show_log(&conversation_id, history);
    }

    /// Lays `history` out in the log, the replies under their roots.
    fn show_log(&mut self, conversation_id: &str, history: Vec<domain::Message>) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        self.log = Some((conversation_id.into(), history.clone()));

        let mut replies: HashMap<&str, Vec<&domain::Message>> = HashMap::new();
        for message in &history {
            if let Some(root) = message.thread_root_id.as_deref() {
                replies.entry(root).or_default().push(message);
            }
        }
        let log: Vec<&domain::Message> = history
            .iter()
            .filter(|message| message.thread_root_id.is_none())
            .collect();
        let view = MessageView::new(
            &viewer.me,
            &viewer.directory,
            Timestamp::now(),
            self.mention_color,
        );
        let rows: Vec<Message> = log
            .iter()
            .enumerate()
            .map(|(index, message)| {
                let previous = index
                    .checked_sub(1)
                    .and_then(|previous| log.get(previous).copied());
                let thread = replies
                    .get(message.id.as_str())
                    .into_iter()
                    .flatten()
                    .copied();
                let unread = self.backend.unread_replies(&viewer.me.id, &message.id);
                view.message(message, previous, thread, unread)
            })
            .collect();
        self.models.messages.set_vec(rows);
    }

    /// Shows the thread hanging on `root_id` as the backend has it now;
    /// `false` when the root message is gone. A thread that is open is read.
    fn refresh_thread(&mut self, ui: &AppWindow, root_id: &str) -> bool {
        let Some(viewer) = self.viewer.as_ref() else {
            return false;
        };
        let Some(root) = self.backend.message(root_id) else {
            return false;
        };
        let thread = Thread {
            root,
            replies: self.backend.thread(root_id),
        };
        if self.thread.as_ref() == Some(&thread) {
            return true;
        }
        self.backend.mark_thread_read(&viewer.me.id, root_id);
        // Reading shows on the replies of everybody else.
        let Some(root) = self.backend.message(root_id) else {
            return false;
        };
        self.render_thread(
            ui,
            Thread {
                root,
                replies: self.backend.thread(root_id),
            },
        );
        true
    }

    /// Fills the thread panel.
    fn render_thread(&mut self, ui: &AppWindow, thread: Thread) {
        let Thread { root, replies } = thread;
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let view = MessageView::new(
            &viewer.me,
            &viewer.directory,
            Timestamp::now(),
            self.mention_color,
        );
        let rows: Vec<Message> = replies
            .iter()
            .enumerate()
            .map(|(index, reply)| {
                let previous = index
                    .checked_sub(1)
                    .and_then(|previous| replies.get(previous));
                view.message(reply, previous, std::iter::empty(), 0)
            })
            .collect();
        // The thread is on screen: nothing in it is left unread.
        data(ui).set_thread_root(view.message(&root, None, &replies, 0));
        self.models.thread_replies.set_vec(rows);
        self.thread = Some(Thread { root, replies });
    }

    /// Who is typing in the open chat, and in its open thread.
    fn show_typing(&mut self, ui: &AppWindow) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let data = data(ui);
        let conversation_id = data.get_active_conversation_id();
        if conversation_id.is_empty() {
            return;
        }
        let in_thread = (data.get_side_panel() == SidePanel::Thread)
            .then(|| data.get_thread_root().id.to_string())
            .filter(|root| !root.is_empty());
        let typing = |thread: Option<&str>| -> SharedString {
            let verb = if thread.is_some() {
                "replying"
            } else {
                "typing"
            };
            presenter::typing(
                &self.backend.typing(&viewer.me.id, &conversation_id, thread),
                verb,
            )
        };
        let chat = typing(None);
        let thread = typing(in_thread.as_deref());
        if data.get_typing() != chat {
            data.set_typing(chat);
        }
        if data.get_thread_typing() != thread {
            data.set_thread_typing(thread);
        }
    }

    /// Takes what is new from the backend and shows it. A thread is read
    /// before the log is drawn, so that no badge shows for what was just read.
    fn sync(&mut self) {
        if self.viewer.is_none() {
            return;
        }
        self.backend.sync();
        let ui = self.ui();
        if data(&ui).get_side_panel() == SidePanel::Thread {
            let root = data(&ui).get_thread_root().id.to_string();
            self.refresh_thread(&ui, &root);
        }
        self.refresh_log(&ui);
        self.refresh_conversations(&ui);
        self.show_typing(&ui);
    }

    /// Who the `@` being typed at the end of `text` can become.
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

    fn toggle_preference(&mut self, conversation_id: &str, preference: Preference) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let conversation = self
            .backend
            .conversations(&viewer.session.workspace_id, &viewer.me.id)
            .into_iter()
            .find(|conversation| conversation.id == conversation_id);
        let Some(conversation) = conversation else {
            return;
        };
        let value = !conversation.preference(preference);
        self.backend
            .set_preference(&viewer.me.id, conversation_id, preference, value);
        self.refresh_conversations(&self.ui());
    }

    fn send_message(&mut self, conversation_id: &str, thread_root_id: &str, text: &str) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let in_thread = (!thread_root_id.is_empty()).then_some(thread_root_id);
        self.backend
            .send(conversation_id, in_thread, &viewer.me.id, text.to_string());

        let ui = self.ui();
        if conversation_id != data(&ui).get_active_conversation_id().as_str() {
            return;
        }
        // A reply also changes the thread panel and the footer of its root.
        if let Some(root) = in_thread {
            self.refresh_thread(&ui, root);
        }
        self.refresh_log(&ui);
    }

    /// Tells the others whether I am typing in the chat, or in its thread.
    fn set_typing(&mut self, conversation_id: &str, thread_root_id: &str, typing: bool) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let in_thread = (!thread_root_id.is_empty()).then_some(thread_root_id);
        self.backend
            .set_typing(&viewer.me.id, conversation_id, in_thread, typing);
    }

    fn toggle_reaction(&mut self, message_id: &str, emoji: &str) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        if self
            .backend
            .toggle_reaction(message_id, emoji, &viewer.me.id)
            .is_none()
        {
            return;
        }

        let ui = self.ui();
        let data = data(&ui);
        let root = data.get_thread_root().id;
        let in_thread = message_id == root.as_str()
            || self
                .models
                .thread_replies
                .iter()
                .any(|reply| reply.id == message_id);
        if in_thread {
            self.refresh_thread(&ui, root.as_str());
        }
        self.refresh_log(&ui);
    }

    fn show_thread(&mut self, root_id: &str) {
        let ui = self.ui();
        if self.refresh_thread(&ui, root_id) {
            // The root is read now: its badge out in the log goes.
            self.refresh_log(&ui);
            data(&ui).set_side_panel(SidePanel::Thread);
        }
    }

    fn show_profile(&mut self, member_id: &str) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let Some(member) = viewer.directory.get(member_id) else {
            return;
        };
        let ui = self.ui();
        let data = data(&ui);
        data.set_profile_member(presenter::member(member, &viewer.me.id, Timestamp::now()));
        data.set_profile_open(true);
    }

    /// "Message" on a profile: opens the direct chat with that member.
    fn message_member(&mut self, member_id: &str) {
        let Some(viewer) = self.viewer.as_ref() else {
            return;
        };
        let conversation =
            self.backend
                .open_direct(&viewer.session.workspace_id, &viewer.me.id, member_id);
        self.refresh_conversations(&self.ui());
        self.open_conversation(&conversation.id);
    }

    fn show_members(&self) {
        data(&self.ui()).set_side_panel(SidePanel::Members);
    }

    fn close_side_panel(&self) {
        data(&self.ui()).set_side_panel(SidePanel::None);
    }

    fn close_profile(&self) {
        data(&self.ui()).set_profile_open(false);
    }
}

fn data(ui: &AppWindow) -> AppData<'_> {
    ui.global::<AppData>()
}
