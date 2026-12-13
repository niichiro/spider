//! Wires the UI to the core: every `Actions` callback becomes a `Command`,
//! and every `Change` the core tells of is pushed into the UI through
//! `AppData`. The thread of the UI holds the models and nothing else; the
//! cache and the server are the core's, on a thread of its own.
//!
//! The threads talk over channels and nothing else. Into the core:
//! [`Core::ask`]. Out of it: the queue of the event loop — the core hands
//! every change to [`told`], which puts it there for the thread of the UI to
//! take, one change to a turn. The window goes on answering however much the
//! core has to say: there is nothing on this thread that waits or goes round.
//!
//! What comes over it is made the UI's in [`heard`].

mod heard;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};

use spider_core::{Change, Command, Core, Options, Password, start};

use crate::mentions;
use crate::model::{self as domain, Preference};
use crate::presenter::{self};
use crate::{
    Actions, AppData, AppWindow, Conversation, Emoji, Member, MentionCompletion, Message,
    SidePanel, Theme, Workspace,
};
use jiff::Timestamp;

/// Why the client could not be started.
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
    /// The client behind the window, where a change finds the models.
    static CLIENT: RefCell<Weak<RefCell<Client>>> = const { RefCell::new(Weak::new()) };
    /// When the UI last applied what the core told.
    static HEARD: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// When the UI last applied what the core told; for a tool that drives the
/// UI and wants to look once it settled.
pub fn heard_last() -> Option<Instant> {
    HEARD.with(Cell::get)
}

/// The core's end of the channel to the UI, called from the thread of the
/// core with every change: the change goes into the queue of the event loop.
fn told(change: Change) {
    let _ = slint::invoke_from_event_loop(move || hear(change));
}

/// The UI's end of it, on the thread of the UI: the change goes into the
/// models.
fn hear(change: Change) {
    let Some(client) = CLIENT.with(|held| held.borrow().upgrade()) else {
        return;
    };
    client.borrow_mut().changed(change);
    HEARD.with(|heard| heard.set(Some(Instant::now())));
}

/// How often the relative times under messages are said anew: they are said
/// as of when their row was made.
const RELABEL_EVERY: Duration = Duration::from_secs(60);

/// The lists and logs behind the UI, handed to the globals once and then
/// mutated in place.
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

/// The member who is signed in, and everybody of the workspace as the core
/// last told of them.
struct Viewer {
    me: domain::Member,
    directory: HashMap<String, domain::Member>,
}

/// A log as the UI shows it: the messages the core kept, oldest first.
struct Log {
    conversation_id: String,
    messages: Vec<domain::Message>,
    has_older: bool,
}

/// A thread as the UI shows it.
struct Thread {
    root: domain::Message,
    replies: Vec<domain::Message>,
    has_older: bool,
}

struct Client {
    /// Held weakly: the window is what keeps the client alive.
    window: slint::Weak<AppWindow>,
    /// What the core is asked through. The core is known by nothing else
    /// here.
    core: Box<dyn Core>,
    /// `None` while the sign-in screen is up.
    viewer: Option<Viewer>,
    models: Models,
    /// Who `@` can address in the open chat, in the order the server lists
    /// them.
    mention_candidates: Vec<domain::Member>,
    /// The color a mention is shown in, read from the theme once.
    mention_color: Color,
    /// The chats as the core last told of them, in its order.
    conversations: Vec<domain::Conversation>,
    log: Option<Log>,
    thread: Option<Thread>,
    /// Says the relative times anew every now and then.
    relabel: Option<slint::Timer>,
}

pub fn build(options: Options) -> Result<AppWindow, StartError> {
    let ui = AppWindow::new()?;
    let mention_color = ui.global::<Theme>().get_accent();
    let core = start(options, told)?;
    let client = Rc::new(RefCell::new(Client {
        window: ui.as_weak(),
        core,
        viewer: None,
        models: Models::default(),
        mention_candidates: Vec::new(),
        mention_color,
        conversations: Vec::new(),
        log: None,
        thread: None,
        relabel: None,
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
    client.borrow_mut().relabel = Some(relabel);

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

/// Puts `rows` in `model` as they stand, in place and in their order. A row
/// that is still there is drawn again only when its message is among
/// `changed` (`None`: whichever changed); one that is new is put where it
/// belongs; one that is gone is taken out.
fn put<T: Clone + PartialEq + 'static>(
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

/// Puts what changed into the messages as the UI holds them, in the order of
/// the log; gives whose rows may look different now.
fn merged(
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
    messages.sort_by_key(place);
    dirty
}

/// Where a message stands in a log: by its position, and what is still on
/// its way after all that arrived.
fn place(message: &domain::Message) -> (bool, u64, Timestamp) {
    (message.seq.is_none(), message.seq.unwrap_or(0), message.at)
}

impl Client {
    /// The window is alive for as long as one of its callbacks runs, and
    /// while a change is applied.
    fn ui(&self) -> AppWindow {
        self.window
            .upgrade()
            .expect("the window outlives its own callbacks")
    }

    /// Asks the core. A core that is gone is asked in vain, and that is all.
    fn ask(&self, command: Command) {
        self.core.ask(command);
    }

    fn sign_in(&mut self, email: &str, workspace_id: &str, password: &str) {
        let ui = self.ui();
        let data = data(&ui);
        data.set_signing_in(true);
        data.set_sign_in_error(SharedString::new());
        self.ask(Command::SignIn {
            workspace_id: workspace_id.to_owned(),
            email: email.trim().to_owned(),
            password: Password::new(password.to_owned()),
        });
    }

    /// Asks for the chat to be the open one, on its own. A thread that was
    /// open beside it gives way — here, and the core closes it as it opens
    /// the chat — and so does the profile over it. What the core tells of
    /// the chat afterwards changes nothing else ([`heard`]).
    fn open_conversation(&mut self, conversation_id: &str) {
        let ui = self.ui();
        if self.thread.take().is_some() {
            self.models.thread_replies.clear();
            let data = data(&ui);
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
        // What reads as an address of a member goes out as their token.
        let text = match self.viewer.as_ref() {
            Some(viewer) => mentions::tokenized(text, &viewer.directory),
            None => return,
        };
        self.ask(Command::Send {
            conversation_id: conversation_id.to_owned(),
            thread_root_id: (!thread_root_id.is_empty()).then(|| thread_root_id.to_owned()),
            text,
        });
    }

    fn set_typing(&mut self, conversation_id: &str, thread_root_id: &str, typing: bool) {
        if conversation_id != data(&self.ui()).get_active_conversation_id().as_str() {
            return;
        }
        self.ask(Command::Typing {
            thread_root_id: (!thread_root_id.is_empty()).then(|| thread_root_id.to_owned()),
            typing,
        });
    }

    /// Whether the end of the log, or of the open thread, is on screen.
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
        let in_log = self.log.iter().flat_map(|log| log.messages.iter());
        let in_thread = self
            .thread
            .iter()
            .flat_map(|thread| thread.replies.iter().chain(std::iter::once(&thread.root)));
        let message = in_log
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
        if data(&ui).get_side_panel() == SidePanel::Thread {
            // The core reads and types there no more.
            self.ask(Command::HideThread);
            self.thread = None;
            data(&ui).set_thread_typing(SharedString::new());
        }
        data(&ui).set_side_panel(SidePanel::None);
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
}

fn data(ui: &AppWindow) -> AppData<'_> {
    ui.global::<AppData>()
}
