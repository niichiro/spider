//! Wires the UI to the backend. Every `Actions` callback ends up in this
//! module, and every change is pushed back to the UI through `AppData`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::backend::{Backend, SignInError};
use crate::model::{self as domain, Timestamp};
use crate::presenter::{self, MessageView};
use crate::{
    Actions, AppData, AppWindow, Conversation, Emoji, Member, Message, SidePanel, Workspace,
};

/// The UI's models: handed to the globals once, then mutated in place.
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

struct State {
    ui: slint::Weak<AppWindow>,
    backend: Box<dyn Backend>,
    session: Option<domain::Session>,
    /// Times in the message lists are presented relative to this instant.
    now: Timestamp,
}

/// Creates the window and connects it to `backend`.
pub fn build(backend: Box<dyn Backend>) -> Result<AppWindow, slint::PlatformError> {
    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(State {
        ui: ui.as_weak(),
        backend,
        session: None,
        now: Timestamp::now(),
    }));
    let models = Rc::new(Models::default());

    {
        let backend = &state.borrow().backend;
        let workspaces: Vec<Workspace> = backend
            .workspaces()
            .iter()
            .map(presenter::workspace)
            .collect();
        let hints: Vec<SharedString> = backend
            .sign_in_hints()
            .into_iter()
            .map(Into::into)
            .collect();
        let emoji: Vec<Emoji> = domain::REACTION_PALETTE
            .iter()
            .map(|(glyph, label)| presenter::emoji(glyph, label))
            .collect();
        models.workspaces.set_vec(workspaces);
        models.hints.set_vec(hints);
        models.emoji.set_vec(emoji);
    }

    let data = ui.global::<AppData>();
    data.set_workspaces(ModelRc::from(models.workspaces.clone()));
    data.set_demo_accounts(ModelRc::from(models.hints.clone()));
    data.set_quick_reactions(ModelRc::from(models.emoji.clone()));
    data.set_members(ModelRc::from(models.members.clone()));
    data.set_channels(ModelRc::from(models.channels.clone()));
    data.set_directs(ModelRc::from(models.directs.clone()));
    data.set_favorites(ModelRc::from(models.favorites.clone()));
    data.set_messages(ModelRc::from(models.messages.clone()));
    data.set_thread_replies(ModelRc::from(models.thread_replies.clone()));

    // Binds an `Actions` callback to a use case. The parameter names come from
    // the call site because macro hygiene hides names introduced in here.
    macro_rules! bind {
        ($register:ident, ($($arg:ident),*), |$state:ident, $models:ident, $ui:ident| $body:expr) => {{
            let state = state.clone();
            let models = models.clone();
            ui.global::<Actions>().$register(move |$($arg),*| {
                run(&state, &models, |$state, $models, $ui| {
                    // Touch every parameter so actions that need a subset stay warning-free.
                    let _ = (&*$state, $models);
                    $body
                })
            });
        }};
    }

    bind!(on_sign_in, (email, workspace_id), |state, models, ui| {
        sign_in(state, models, ui, &email, &workspace_id)
    });
    bind!(on_sign_out, (), |state, models, ui| sign_out(
        state, models, ui
    ));
    bind!(on_open_conversation, (id), |state, models, ui| {
        open_conversation(state, models, ui, &id)
    });
    bind!(on_toggle_favorite, (id), |state, models, ui| toggle(
        state, models, ui, &id, true
    ));
    bind!(on_toggle_muted, (id), |state, models, ui| toggle(
        state, models, ui, &id, false
    ));
    bind!(
        on_send_message,
        (conversation_id, thread_root_id, text),
        |state, models, ui| send_message(
            state,
            models,
            ui,
            &conversation_id,
            &thread_root_id,
            &text
        )
    );
    bind!(
        on_toggle_reaction,
        (message_id, emoji),
        |state, models, ui| toggle_reaction(state, models, ui, &message_id, &emoji)
    );
    bind!(on_show_thread, (root_id), |state, models, ui| show_thread(
        state, models, ui, &root_id
    ));
    bind!(on_show_members, (), |state, models, ui| show_members(ui));
    bind!(on_close_side_panel, (), |state, models, ui| {
        close_side_panel(ui)
    });
    bind!(on_show_profile, (member_id), |state, models, ui| {
        show_profile(state, models, ui, &member_id)
    });
    bind!(on_close_profile, (), |state, models, ui| close_profile(ui));
    bind!(on_message_member, (member_id), |state, models, ui| {
        message_member(state, models, ui, &member_id)
    });

    Ok(ui)
}

/// Runs an action with the live window, or does nothing once it is gone.
fn run(
    state: &Rc<RefCell<State>>,
    models: &Rc<Models>,
    action: impl FnOnce(&mut State, &Models, &AppWindow),
) {
    let ui = state.borrow().ui.upgrade();
    if let Some(ui) = ui {
        action(&mut state.borrow_mut(), models, &ui);
    }
}

fn sign_in_message(error: &SignInError) -> String {
    match error {
        SignInError::NotMember { email, workspace } => {
            format!("Hmm… {email} isn’t a member of {workspace}.")
        }
        SignInError::UnknownWorkspace(_) => "That workspace doesn’t exist.".into(),
        SignInError::InvalidEmail(_) => "That doesn’t look like an email address.".into(),
    }
}

/// The signed-in member and the directory of the workspace, as far as the
/// backend knows them.
fn viewer(
    state: &State,
) -> Option<(
    domain::Session,
    domain::Member,
    HashMap<String, domain::Member>,
)> {
    let session = state.session.clone()?;
    let me = state.backend.member(&session.user_id)?;
    let directory = state
        .backend
        .members(&session.workspace_id)
        .into_iter()
        .map(|member| (member.id.clone(), member))
        .collect();
    Some((session, me, directory))
}

fn sign_in(state: &mut State, models: &Models, ui: &AppWindow, email: &str, workspace_id: &str) {
    let data = ui.global::<AppData>();
    match state.backend.sign_in(workspace_id, email) {
        Ok(session) => {
            state.session = Some(session.clone());
            data.set_sign_in_error("".into());
            enter_workspace(state, models, ui, &session);
            data.set_signed_in(true);
        }
        Err(error) => data.set_sign_in_error(sign_in_message(&error).into()),
    }
}

fn enter_workspace(state: &mut State, models: &Models, ui: &AppWindow, session: &domain::Session) {
    let data = ui.global::<AppData>();
    let Some(me) = state.backend.member(&session.user_id) else {
        return;
    };
    let members: Vec<Member> = state
        .backend
        .members(&session.workspace_id)
        .iter()
        .map(|member| presenter::member(member, &me.id, state.now))
        .collect();
    let name = state
        .backend
        .workspaces()
        .into_iter()
        .find(|workspace| workspace.id == session.workspace_id)
        .map_or_else(String::new, |workspace| workspace.name);

    data.set_workspace_name(name.into());
    data.set_me(presenter::member(&me, &me.id, state.now));
    models.members.set_vec(members);
    data.set_side_panel(SidePanel::None);
    data.set_profile_open(false);
    refresh_conversations(state, models, ui);

    // Pick up where the user left off, or land in the first channel.
    let known = |id: &str| {
        [&models.channels, &models.directs, &models.favorites]
            .iter()
            .any(|list| {
                list.iter()
                    .any(|conversation| conversation.id.as_str() == id)
            })
    };
    let resume = session.resume_at.as_deref().filter(|id| known(id));
    let landing = resume
        .map(SharedString::from)
        .or_else(|| models.channels.row_data(0).map(|channel| channel.id));
    match landing {
        Some(id) if !id.is_empty() => open_conversation(state, models, ui, id.as_str()),
        _ => data.set_active_conversation_id("".into()),
    }
}

fn refresh_conversations(state: &mut State, models: &Models, ui: &AppWindow) {
    let Some((session, _, directory)) = viewer(state) else {
        return;
    };
    let rows: Vec<(domain::ConversationKind, bool, Conversation)> = state
        .backend
        .conversations(&session.workspace_id, &session.user_id)
        .into_iter()
        .map(|conversation| {
            let row = presenter::conversation(&conversation, &directory);
            (conversation.kind, conversation.favorite, row)
        })
        .collect();
    let pick = |wanted: domain::ConversationKind| -> Vec<Conversation> {
        rows.iter()
            .filter(|(kind, _, _)| *kind == wanted)
            .map(|(_, _, row)| row.clone())
            .collect()
    };
    models
        .channels
        .set_vec(pick(domain::ConversationKind::Channel));
    models
        .directs
        .set_vec(pick(domain::ConversationKind::Direct));
    let favorites: Vec<Conversation> = rows
        .iter()
        .filter(|(_, favorite, _)| *favorite)
        .map(|(_, _, row)| row.clone())
        .collect();
    models.favorites.set_vec(favorites);

    // The open chat may have changed its unread counts or flags.
    let data = ui.global::<AppData>();
    let active = data.get_active_conversation_id();
    if let Some((_, _, row)) = rows.iter().find(|(_, _, row)| row.id == active) {
        data.set_active_conversation(row.clone());
    }
}

fn open_conversation(state: &mut State, models: &Models, ui: &AppWindow, conversation_id: &str) {
    let Some(session) = state.session.clone() else {
        return;
    };
    let data = ui.global::<AppData>();
    // The id goes first: the refresh below copies the newly opened chat into the
    // header.
    data.set_active_conversation_id(conversation_id.into());
    // Another chat means another context.
    data.set_side_panel(SidePanel::None);
    data.set_profile_open(false);
    state.backend.mark_read(&session.user_id, conversation_id);
    refresh_conversations(state, models, ui);
    reload_log(state, models, conversation_id);
}

/// Refills the log of the active chat from the backend.
fn reload_log(state: &State, models: &Models, conversation_id: &str) {
    let Some((_, me, directory)) = viewer(state) else {
        return;
    };
    let view = MessageView::new(&me, &directory, state.now);
    let history = state.backend.history(conversation_id);

    let mut threads: HashMap<&str, Vec<domain::Message>> = HashMap::new();
    for reply in history
        .iter()
        .filter(|message| message.thread_root_id.is_some())
    {
        threads
            .entry(reply.thread_root_id.as_deref().unwrap_or_default())
            .or_default()
            .push(reply.clone());
    }
    let log: Vec<&domain::Message> = history
        .iter()
        .filter(|message| message.thread_root_id.is_none())
        .collect();
    let rows: Vec<Message> = log
        .iter()
        .enumerate()
        .map(|(index, message)| {
            let previous = index.checked_sub(1).map(|index| log[index]);
            let replies = threads
                .get(message.id.as_str())
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            view.message(message, previous, replies)
        })
        .collect();
    models.messages.set_vec(rows);
}

/// Refills the thread panel from the backend; false when the root is gone.
fn reload_thread(state: &State, models: &Models, ui: &AppWindow, root_id: &str) -> bool {
    let Some(root) = state.backend.message(root_id) else {
        return false;
    };
    let Some((_, me, directory)) = viewer(state) else {
        return false;
    };
    let view = MessageView::new(&me, &directory, state.now);
    let replies = state.backend.thread(root_id);
    let rows: Vec<Message> = replies
        .iter()
        .enumerate()
        .map(|(index, reply)| {
            view.message(
                reply,
                index.checked_sub(1).map(|index| &replies[index]),
                &[],
            )
        })
        .collect();

    let data = ui.global::<AppData>();
    data.set_thread_root(view.message(&root, None, &replies));
    models.thread_replies.set_vec(rows);
    true
}

fn sign_out(state: &mut State, models: &Models, ui: &AppWindow) {
    state.session = None;
    models.members.clear();
    models.channels.clear();
    models.directs.clear();
    models.favorites.clear();
    models.messages.clear();
    models.thread_replies.clear();

    let data = ui.global::<AppData>();
    data.set_side_panel(SidePanel::None);
    data.set_profile_open(false);
    data.set_active_conversation_id("".into());
    data.set_sign_in_error("".into());
    data.set_signed_in(false);
}

fn toggle(
    state: &mut State,
    models: &Models,
    ui: &AppWindow,
    conversation_id: &str,
    favorite: bool,
) {
    let Some(session) = state.session.clone() else {
        return;
    };
    let Some(conversation) = state
        .backend
        .conversations(&session.workspace_id, &session.user_id)
        .into_iter()
        .find(|conversation| conversation.id == conversation_id)
    else {
        return;
    };
    if favorite {
        state
            .backend
            .set_favorite(&session.user_id, conversation_id, !conversation.favorite);
    } else {
        state
            .backend
            .set_muted(&session.user_id, conversation_id, !conversation.muted);
    }
    refresh_conversations(state, models, ui);
}

fn send_message(
    state: &mut State,
    models: &Models,
    ui: &AppWindow,
    conversation_id: &str,
    thread_root_id: &str,
    text: &str,
) {
    let Some(session) = state.session.clone() else {
        return;
    };
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    let in_thread = (!thread_root_id.is_empty()).then_some(thread_root_id);
    state.backend.send(
        conversation_id,
        in_thread,
        &session.user_id,
        text.to_string(),
    );

    let data = ui.global::<AppData>();
    if conversation_id != data.get_active_conversation_id().as_str() {
        return;
    }
    reload_log(state, models, conversation_id);
    // A reply also changes the footer of the root out in the log.
    if in_thread.is_some() {
        reload_thread(state, models, ui, thread_root_id);
    }
}

fn toggle_reaction(
    state: &mut State,
    models: &Models,
    ui: &AppWindow,
    message_id: &str,
    emoji: &str,
) {
    let Some(session) = state.session.clone() else {
        return;
    };
    let label = domain::Reaction::label_of(emoji);
    if state
        .backend
        .toggle_reaction(message_id, emoji, label, &session.user_id)
        .is_none()
    {
        return;
    }

    let data = ui.global::<AppData>();
    let active = data.get_active_conversation_id();
    reload_log(state, models, active.as_str());
    let root = data.get_thread_root().id;
    let in_thread = message_id == root.as_str()
        || models
            .thread_replies
            .iter()
            .any(|reply| reply.id == message_id);
    if in_thread {
        reload_thread(state, models, ui, root.as_str());
    }
}

fn show_thread(state: &mut State, models: &Models, ui: &AppWindow, root_id: &str) {
    if reload_thread(state, models, ui, root_id) {
        ui.global::<AppData>().set_side_panel(SidePanel::Thread);
    }
}

fn show_members(ui: &AppWindow) {
    ui.global::<AppData>().set_side_panel(SidePanel::Members);
}

fn close_side_panel(ui: &AppWindow) {
    ui.global::<AppData>().set_side_panel(SidePanel::None);
}

fn show_profile(state: &mut State, _models: &Models, ui: &AppWindow, member_id: &str) {
    let Some(session) = state.session.clone() else {
        return;
    };
    let Some(member) = state.backend.member(member_id) else {
        return;
    };
    let data = ui.global::<AppData>();
    data.set_profile_member(presenter::member(
        &member,
        &session.user_id,
        Timestamp::now(),
    ));
    data.set_profile_open(true);
}

fn close_profile(ui: &AppWindow) {
    ui.global::<AppData>().set_profile_open(false);
}

/// "Message" on a profile: opens the direct chat with that member.
fn message_member(state: &mut State, models: &Models, ui: &AppWindow, member_id: &str) {
    let Some(session) = state.session.clone() else {
        return;
    };
    let id = state.backend.open_direct(&session.user_id, member_id).id;
    refresh_conversations(state, models, ui);
    open_conversation(state, models, ui, &id);
}
