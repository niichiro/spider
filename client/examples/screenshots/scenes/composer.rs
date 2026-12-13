//! What is typed into the composer, and the list of names that comes up
//! under `@`.

use std::cell::Cell;
use std::rc::Rc;

use slint::platform::Key;
use slint::{ComponentHandle, Model};

use spider::{AppWindow, SidePanel};

use super::by_hand::{open_chat, open_thread, show_profile};
use super::look::{actions, data, expect, last_message, marked, typing};
use super::{
    ACCENT, COMPOSER, EMAIL, EMAIL_END, EMAIL_START, HIGHLIGHT, ILYA_TINT, LENA_TINT,
    MENTION_FIRST_ROW, MENTION_LAST_ROW, MENTION_LIST, MENTION_ONE_ROW, PAVEL_TINT, SELECTION,
    SENT_TEXT, SENT_TEXT_END, SENT_TEXT_START, Scene, THREAD_COMPOSER, THREAD_ROW_LENA,
    THREAD_SENT_TEXT, Timing, WIDE, click, drag, pixels_of, press, press_escape, region_hash,
    scene, scene_shown, steps, type_text, window_size,
};

/// The window back at its comfortable size, then what is typed into a
/// composer: the list of names behind `@`, taken with Enter, Tab and the
/// mouse; Esc with a list up; and selecting text with the mouse.
pub(super) fn scenes() -> Vec<Scene> {
    // Fingerprints taken while the scenes act: the log under where the list
    // comes up, before and with the long list.
    let bare_log = Rc::new(Cell::new(0));
    let long_list = Rc::new(Cell::new(0));
    // The window only has a new size a tick after it was asked for, so the
    // pointer waits for the scene after the resize.
    vec![
        scene(
            "24-back-to-wide",
            |ui| {
                ui.window().set_size(window_size(WIDE));
                open_chat(ui, "general");
            },
            |ui| {
                let data = data(ui);
                expect(!data.get_profile_open(), "the profile outlived the chat")?;
                expect(
                    data.get_side_panel() == SidePanel::None,
                    "the thread panel outlived the chat",
                )
            },
        ),
        scene_shown(
            "25-mention-list",
            {
                let bare_log = bare_log.clone();
                move |ui| {
                    click(ui, COMPOSER);
                    let shot = ui.window().take_snapshot().expect("snapshot of the window");
                    bare_log.set(region_hash(&shot, MENTION_LIST));
                    type_text(ui, "@");
                }
            },
            |ui| {
                expect(
                    typing(ui).get_chat_mention_open(),
                    "the list of names did not open",
                )
            },
            {
                let long_list = long_list.clone();
                move |shot| {
                    expect(
                        pixels_of(shot, MENTION_FIRST_ROW, PAVEL_TINT) > 20,
                        "no names over the composer",
                    )?;
                    long_list.set(region_hash(shot, MENTION_LIST));
                    Ok(())
                }
            },
            Timing::Settled,
        ),
        scene_shown(
            "26-mention-highlight-moves",
            |ui| (0..6).for_each(|_| press(ui, Key::DownArrow)),
            |ui| {
                expect(
                    typing(ui).get_chat_mention_open(),
                    "the arrows closed the list",
                )
            },
            |shot| {
                // Six down from the first of nine names: the highlight is on
                // the seventh, and the list scrolled just enough to show it.
                expect(
                    pixels_of(shot, MENTION_FIRST_ROW, LENA_TINT) > 20,
                    "the list did not scroll",
                )?;
                expect(
                    pixels_of(shot, MENTION_LAST_ROW, ILYA_TINT) > 20,
                    "the seventh name is not the last in view",
                )?;
                expect(
                    pixels_of(shot, MENTION_LAST_ROW, HIGHLIGHT) > 100,
                    "the highlight is not on the seventh name",
                )
            },
            Timing::Settled,
        ),
        scene_shown(
            "27-mention-narrowed",
            |ui| type_text(ui, "le"),
            |ui| {
                expect(
                    typing(ui).get_chat_mention_open(),
                    "the list closed while typing",
                )
            },
            move |shot| {
                expect(
                    pixels_of(shot, MENTION_ONE_ROW, LENA_TINT) > 20,
                    "Lena is not offered for “le”",
                )?;
                expect(
                    pixels_of(shot, MENTION_ONE_ROW, PAVEL_TINT) == 0,
                    "Pavel is still offered for “le”",
                )?;
                expect(
                    region_hash(shot, MENTION_LIST) != long_list.get(),
                    "the list did not shrink",
                )
            },
            Timing::Settled,
        ),
        scene_shown(
            "28-mention-taken",
            |ui| press(ui, Key::Return),
            |ui| expect_sent(ui, 11, None),
            move |shot| {
                expect(
                    region_hash(shot, MENTION_LIST) == bare_log.get(),
                    "the list did not go away without a trace",
                )
            },
            Timing::Settled,
        ),
        scene_shown(
            "29-mention-sent",
            |ui| {
                type_text(ui, "check this");
                press(ui, Key::Return);
            },
            |ui| expect_sent(ui, 12, Some("@Lena check this")),
            |shot| {
                expect(
                    pixels_of(shot, SENT_TEXT, ACCENT) > 10,
                    "the mention is not highlighted in the log",
                )
            },
            Timing::Settled,
        ),
        scene(
            "30-mention-tabbed",
            |ui| {
                type_text(ui, "@le");
                press(ui, Key::Tab);
            },
            |ui| {
                let data = data(ui);
                expect(
                    !typing(ui).get_chat_mention_open(),
                    "Tab did not take the name",
                )?;
                expect(
                    data.get_messages().row_count() == 12,
                    "Tab sent the message",
                )
            },
        ),
        scene_shown(
            "31-mention-thanked",
            |ui| {
                type_text(ui, "thanks");
                press(ui, Key::Return);
            },
            |ui| expect_sent(ui, 13, Some("@Lena thanks")),
            |shot| {
                expect(
                    pixels_of(shot, SENT_TEXT, ACCENT) > 10,
                    "the mention is not highlighted in the log",
                )
            },
            Timing::Settled,
        ),
        scene_shown(
            "32-text-selected",
            |ui| drag(ui, SENT_TEXT_START, SENT_TEXT_END),
            |ui| {
                expect(
                    data(ui).get_messages().row_count() == 13,
                    "selecting text changed the log",
                )
            },
            |shot| {
                expect(
                    pixels_of(shot, SENT_TEXT, SELECTION) > 40,
                    "dragging over a message selected nothing",
                )
            },
            Timing::Immediate,
        ),
        steps(
            scene(
                "33-thread-mention-list",
                |ui| open_thread(ui, "🎉"),
                |ui| {
                    let data = data(ui);
                    expect(
                        data.get_side_panel() == SidePanel::Thread,
                        "thread panel closed",
                    )?;
                    expect(
                        typing(ui).get_thread_mention_open(),
                        "the list did not open in the thread",
                    )
                },
            ),
            |ui| {
                click(ui, THREAD_COMPOSER);
                type_text(ui, "@");
            },
        ),
        scene("34-escape-puts-the-list-away-first", press_escape, |ui| {
            let data = data(ui);
            expect(
                !typing(ui).get_thread_mention_open(),
                "Esc did not put the list away",
            )?;
            expect(
                data.get_side_panel() == SidePanel::Thread,
                "Esc closed more than the list",
            )
        }),
        scene_shown(
            "35-thread-mention-clicked",
            |ui| {
                press(ui, Key::Backspace);
                type_text(ui, "@");
                click(ui, THREAD_ROW_LENA);
                type_text(ui, "look");
                press(ui, Key::Return);
            },
            |ui| {
                let data = data(ui);
                expect(
                    !typing(ui).get_thread_mention_open(),
                    "the list stayed up after a click",
                )?;
                let replies = data.get_thread_replies();
                expect(replies.row_count() == 4, "the reply is not in the thread")?;
                let last = replies.row_data(3).expect("a fourth reply");
                expect(
                    last.text == marked("@Lena look"),
                    "the click did not put “@Lena ” in the reply",
                )
            },
            |shot| {
                expect(
                    pixels_of(shot, THREAD_SENT_TEXT, ACCENT) > 10,
                    "the mention is not highlighted in the thread",
                )
            },
            Timing::Settled,
        ),
        scene(
            "36-list-outlives-its-panel",
            |ui| {
                type_text(ui, "@");
                actions(ui).invoke_close_side_panel();
                show_profile(ui, "lena");
            },
            |ui| {
                let data = data(ui);
                expect(
                    data.get_side_panel() == SidePanel::None,
                    "the thread panel is still up",
                )?;
                expect(data.get_profile_open(), "profile did not open")
            },
        ),
        scene("37-escape-closes-the-profile", press_escape, |ui| {
            expect(
                !data(ui).get_profile_open(),
                "Esc closes nothing any more after a panel went away with its composer",
            )
        }),
        scene_shown(
            "38-profile-text-selects",
            |ui| {
                show_profile(ui, "lena");
                drag(ui, EMAIL_START, EMAIL_END);
            },
            |ui| {
                expect(
                    data(ui).get_profile_open(),
                    "selecting text closed the profile",
                )
            },
            |shot| {
                expect(
                    pixels_of(shot, EMAIL, SELECTION) > 40,
                    "the email on the profile cannot be selected",
                )
            },
            Timing::Immediate,
        ),
    ]
}

/// The log ends with a message by Pavel, after `rows` messages in all; with
/// `text`, it is that message, its mention marked the way the presenter
/// marks one.
pub(super) fn expect_sent(ui: &AppWindow, rows: usize, text: Option<&str>) -> Result<(), String> {
    let data = data(ui);
    let count = data.get_messages().row_count();
    expect(
        count == rows,
        format!("the log has {count} rows, not {rows}"),
    )?;
    expect(
        !typing(ui).get_chat_mention_open(),
        "the list came back after sending",
    )?;
    let last = last_message(ui);
    expect(last.author_name == "Pavel", "somebody else sent it")?;
    match text {
        None => Ok(()),
        Some(text) => expect(
            last.text == marked(text),
            format!("the sent message is not “{text}” with its mention marked"),
        ),
    }
}
