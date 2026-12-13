//! What the scenes look at in the window, and how a check says what is
//! wrong.

use slint::{ComponentHandle, Model, SharedString, StyledText};

use spider::{Actions, AppData, AppWindow, Conversation, Message, SidePanel, Typing};

/// The header is filled from the chat the host last described; it must be the
/// open one, or the window is showing one chat under another's name.
pub(super) fn expect_header(ui: &AppWindow, id: &str, members: i32) -> Result<(), String> {
    let chat = data(ui).get_active_conversation();
    expect(
        chat.id == id && chat.member_count == members,
        format!(
            "the header describes {:?} with {} members, not {id:?} with {members}",
            chat.id, chat.member_count
        ),
    )
}

pub(super) fn expect_profile_over_thread(ui: &AppWindow) -> Result<(), String> {
    let data = data(ui);
    expect(data.get_profile_open(), "profile closed")?;
    expect(
        data.get_profile_member().full_name == "Lena Mironova",
        "wrong member",
    )?;
    expect(
        data.get_side_panel() == SidePanel::Thread,
        "the thread went away",
    )
}

pub(super) fn data(ui: &AppWindow) -> AppData<'_> {
    ui.global::<AppData>()
}

/// The direct chat with `name`, as the sidebar lists it.
pub(super) fn direct(ui: &AppWindow, name: &str) -> Result<Conversation, String> {
    data(ui)
        .get_directs()
        .iter()
        .find(|chat| chat.name == name)
        .ok_or_else(|| format!("no direct chat is listed as {name:?}"))
}

/// The channel of that name, as the sidebar lists it.
pub(super) fn channel(ui: &AppWindow, name: &str) -> Result<Conversation, String> {
    data(ui)
        .get_channels()
        .iter()
        .find(|chat| chat.name == name)
        .ok_or_else(|| format!("no channel is listed as {name:?}"))
}

pub(super) fn actions(ui: &AppWindow) -> Actions<'_> {
    ui.global::<Actions>()
}

/// What the composers tell the window: whether the list of names is up.
pub(super) fn typing(ui: &AppWindow) -> Typing<'_> {
    ui.global::<Typing>()
}

pub(super) fn log_message_matching(
    ui: &AppWindow,
    predicate: impl Fn(&Message) -> bool,
) -> Message {
    data(ui)
        .get_messages()
        .iter()
        .find(predicate)
        .expect("no message of the log matches")
}

pub(super) fn log_message(ui: &AppWindow, id: &str) -> Message {
    log_message_matching(ui, |message| message.id == id)
}

pub(super) fn last_message(ui: &AppWindow) -> Message {
    let messages = data(ui).get_messages();
    messages
        .row_data(messages.row_count() - 1)
        .expect("a last message")
}

pub(super) fn root_with_reaction(ui: &AppWindow, emoji: &str) -> SharedString {
    log_message_matching(ui, |message| {
        message
            .reactions
            .iter()
            .any(|reaction| reaction.emoji == emoji)
    })
    .id
}

pub(super) fn expect(condition: bool, problem: impl Into<String>) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(problem.into())
    }
}

/// `text`, which starts with a mention, with that mention marked as the
/// presenter marks one: in the accent of the theme.
/// `text` the way the presenter shows it when nothing in it is marked.
pub(super) fn plain(text: &str) -> StyledText {
    StyledText::from_markdown(text).expect("plain text parses")
}

pub(super) fn marked(text: &str) -> StyledText {
    let (mention, rest) = text.split_once(' ').expect("a mention and words after it");
    StyledText::from_markdown(&format!("<font color=\"#1264a3\">{mention}</font> {rest}"))
        .expect("the expected markup parses")
}
