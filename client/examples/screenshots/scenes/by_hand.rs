//! What the scenes do: each one is something a user could do by hand.

use slint::ComponentHandle;

use spider::AppWindow;

use super::WORKSPACE;
use super::look::{actions, data, log_message_matching, root_with_reaction};
use super::{DEMO_PASSWORD, PAVEL_EMAIL, Point, window_size};

pub(super) fn sign_in(ui: &AppWindow, email: &str) {
    actions(ui).invoke_sign_in(email.into(), WORKSPACE.into(), DEMO_PASSWORD.into());
}

/// Signs in as the one the scenes are mostly about.
pub(super) fn sign_in_as_pavel(ui: &AppWindow) {
    sign_in(ui, PAVEL_EMAIL);
}

pub(super) fn open_chat(ui: &AppWindow, id: &str) {
    actions(ui).invoke_open_conversation(id.into());
}

pub(super) fn show_profile(ui: &AppWindow, id: &str) {
    actions(ui).invoke_show_profile(id.into());
}

/// Opens the thread hanging on the first message of the log with `emoji`.
pub(super) fn open_thread(ui: &AppWindow, emoji: &str) {
    actions(ui).invoke_show_thread(root_with_reaction(ui, emoji));
}

/// Writes a reply in the thread that is open.
pub(super) fn reply_in_open_thread(ui: &AppWindow) {
    actions(ui).invoke_send_message(
        "general".into(),
        data(ui).get_thread_root().id,
        "Typed by the screenshot tool.".into(),
    );
}

pub(super) fn add_reaction(ui: &AppWindow) {
    open_chat(ui, "general");
    let id = log_message_matching(ui, |message| message.author_name == "Lena").id;
    actions(ui).invoke_toggle_reaction(id, "🚀".into());
}

pub(super) fn send_to_channel(ui: &AppWindow) {
    actions(ui).invoke_send_message(
        "general".into(),
        "".into(),
        "Sent by the screenshot tool, with **markdown** and `code`.".into(),
    );
}

/// The busiest screen at the given size: a thread and, on top of it, a profile.
pub(super) fn open_busy_screen(ui: &AppWindow, size: Point) {
    ui.window().set_size(window_size(size));
    open_thread(ui, "🎉");
    show_profile(ui, "marina");
}
