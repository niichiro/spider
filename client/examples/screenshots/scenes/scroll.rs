//! What is on screen stays there while the member reads: a message that comes
//! does not move the view of one who reads above the end, an older page put
//! before what is shown moves no row, and the end is followed only from the end.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Model};

use spider::AppWindow;

use super::kit::{
    actions, data, expect, last_message, open_chat, reply_in_open_thread, send_to_channel,
    sign_in_as_pavel,
};
use super::{
    ACCENT, CHAT, CHAT_MIDDLE, CHAT_UNDER_TOP, HEADER, JUMP_CHIP, JUMP_CHIP_MID, STATUS_EDGE,
    THREAD_LIST, THREAD_LIST_UNDER_TOP, THREAD_MIDDLE, WHEEL_STEP,
};
use crate::{
    MINIMUM, QHD, Scene, Timing, WIDE, click, flood, flood_replies, hold_server, hover, once,
    pixels_of, put_back_in, region_hash, scene_shown, steps, wheel, window_size,
};

/// One turn of the wheel that carries the view from the end of a page to its top.
const LEAP: f32 = 1500.0;

/// Longer than a page held back on its way ever needs to come.
const WITHIN: Duration = Duration::from_secs(12);

/// In as Pavel, with #general open on its own in the WIDE window.
fn open_general(ui: &AppWindow) {
    ui.window().set_size(window_size(WIDE));
    // A scene before may have taken Pavel out of #general behind the client's back.
    put_back_in("general", "pavel");
    actions(ui).invoke_sign_out();
    sign_in_as_pavel(ui);
    // Asked for at once: the core opens it as soon as Pavel is in.
    open_chat(ui, "general");
}

/// #general with more in it than the screen shows, and a message of Pavel's
/// last: the checks of it at the right edge tell that the end of the chat is
/// on screen.
fn long_chat(ui: &AppWindow) {
    flood("general", 40);
    send_to_channel(ui);
}

/// The picture of the window as it stands, taken while acting.
fn picture(ui: &AppWindow) -> slint::SharedPixelBuffer<slint::Rgba8Pixel> {
    ui.window().take_snapshot().expect("snapshot of the window")
}

pub(super) fn scenes() -> Vec<Scene> {
    // The chat while the member reads above its end, and its rows before a message came.
    let reading = Rc::new(Cell::new(0));
    let look_reading = reading.clone();
    let rows = Rc::new(Cell::new(0));
    let count_rows = rows.clone();
    // Whether the chip of the way back to the end was on screen while the
    // member read above the end, and the chat as it looked then.
    let offered = Rc::new(Cell::new(false));
    let note_offered = offered.clone();
    let check_offered = offered;
    let reading_again = Rc::new(Cell::new(0));
    let look_reading_again = reading_again.clone();
    // What the chat was when its top was reached — the newest page, with older
    // messages waiting — and how it looked there.
    let at_top = Rc::new(Cell::new((0, false)));
    let note_top = at_top.clone();
    let check_top = at_top;
    let wait_top = check_top.clone();
    let before = Rc::new(Cell::new(0));
    let look_before = before.clone();
    // The same of the thread, and the message it hangs on.
    let root = Rc::new(RefCell::new(String::new()));
    let keep_root = root.clone();
    let take_root = root;
    let reading_thread = Rc::new(Cell::new(0));
    let look_reading_thread = reading_thread.clone();
    let arrived = Rc::new(Cell::new(0));
    let look_arrived = arrived.clone();
    let at_top_thread = Rc::new(Cell::new((0, false)));
    let note_top_thread = at_top_thread.clone();
    let check_top_thread = at_top_thread.clone();
    let wait_top_thread = at_top_thread;
    let before_thread = Rc::new(Cell::new(0));
    let look_before_thread = before_thread.clone();
    // The chat as it stands at its end, before the window is resized.
    let at_end = Rc::new(Cell::new(0));
    let look_at_end = at_end.clone();
    vec![
        steps(
            steps(
                steps(
                    scene_shown(
                        "60-reading-stays",
                        open_general,
                        move |ui| {
                            expect(
                                last_message(ui).author_name == "Lena",
                                "the message that came is not the last of the chat",
                            )?;
                            expect(
                                data(ui).get_messages().row_count() == rows.get() + 1,
                                "not one message came",
                            )
                        },
                        move |shot| {
                            expect(
                                region_hash(shot, CHAT) == reading.get(),
                                "a message that came moved the view while the member reads above the end",
                            )?;
                            expect(
                                pixels_of(shot, JUMP_CHIP, ACCENT) > 40,
                                "the way back to the end is not offered",
                            )
                        },
                        Timing::Settled,
                    ),
                    long_chat,
                ),
                // One turn of the wheel up from the end: the member reads above it now.
                |ui| wheel(ui, CHAT_MIDDLE, WHEEL_STEP),
            ),
            {
                move |ui| {
                    look_reading.set(region_hash(&picture(ui), CHAT));
                    count_rows.set(data(ui).get_messages().row_count());
                    flood("general", 1);
                }
            },
        ),
        steps(
            steps(
                steps(
                    scene_shown(
                        "61-back-to-the-end",
                        open_general,
                        |_| Ok(()),
                        move |shot| {
                            expect(
                                check_offered.get(),
                                "the way back to the end was not offered while the member read above it",
                            )?;
                            expect(
                                region_hash(shot, CHAT) != reading_again.get(),
                                "the view stayed where the member read",
                            )?;
                            expect(
                                pixels_of(shot, JUMP_CHIP, ACCENT) == 0,
                                "the way back to the end is offered at the end",
                            )?;
                            expect(
                                pixels_of(shot, STATUS_EDGE, ACCENT) > 0,
                                "the end of the chat is not on screen",
                            )
                        },
                        Timing::Settled,
                    ),
                    long_chat,
                ),
                |ui| wheel(ui, CHAT_MIDDLE, WHEEL_STEP),
            ),
            {
                move |ui| {
                    let shot = picture(ui);
                    look_reading_again.set(region_hash(&shot, CHAT));
                    note_offered.set(pixels_of(&shot, JUMP_CHIP, ACCENT) > 40);
                    click(ui, JUMP_CHIP_MID);
                    // Nothing is hovered once the pointer is off the chat: the
                    // picture is of the chat alone.
                    hover(ui, HEADER);
                    // What comes next is followed only from the end.
                    flood("general", 1);
                }
            },
        ),
        once(
            steps(
                steps(
                    steps(
                        scene_shown(
                            "62-older-page-stays-put",
                            |ui| {
                                ui.window().set_size(window_size(WIDE));
                                actions(ui).invoke_sign_out();
                                // As in `open_general`.
                                put_back_in("general", "pavel");
                                // More comes than a page holds before the chat is
                                // opened: what it shows then has older messages
                                // waiting.
                                flood("general", 35);
                            },
                            move |ui| {
                                let (rows, has_older) = check_top.get();
                                expect(
                                    rows >= 30 && has_older,
                                    format!(
                                        "the chat had {rows} rows and older messages waiting = {has_older} when its top was reached, not a list with older messages waiting",
                                    ),
                                )?;
                                let now = data(ui).get_messages().row_count();
                                expect(
                                    now > rows,
                                    format!(
                                        "the older page was not asked for: {rows} rows before, {now} after"
                                    ),
                                )
                            },
                            move |shot| {
                                expect(
                                    region_hash(shot, CHAT_UNDER_TOP) == before.get(),
                                    "what was on screen moved as the older page was put before it",
                                )
                            },
                            Timing::Settled,
                        ),
                        |ui| {
                            // Asked for at once: the core opens it as soon as Pavel is in.
                            sign_in_as_pavel(ui);
                            open_chat(ui, "general");
                        },
                    ),
                    {
                        move |ui| {
                            let data = data(ui);
                            note_top.set((data.get_messages().row_count(), data.get_has_older()));
                            // The older page, once asked for, is kept on its way a
                            // while: the picture from before it comes is taken
                            // while it is still away.
                            hold_server();
                            hold_server();
                            wheel(ui, CHAT_MIDDLE, LEAP);
                        }
                    },
                ),
                move |ui| look_before.set(region_hash(&picture(ui), CHAT_UNDER_TOP)),
            ),
            WITHIN,
            move |ui| {
                expect(
                    data(ui).get_messages().row_count() > wait_top.get().0,
                    "the older page did not come",
                )
            },
        ),
        once(
            steps(
                steps(
                    steps(
                        steps(
                            steps(
                                steps(
                                    steps(
                                        scene_shown(
                                            "63-thread-stays-put",
                                            open_general,
                                            move |ui| {
                                                let (rows, has_older) = check_top_thread.get();
                                                expect(
                                                    rows > 30 && has_older,
                                                    format!(
                                                        "the thread had {rows} replies and older ones waiting = {has_older} when its top was reached, not the newest page with older replies waiting",
                                                    ),
                                                )?;
                                                let now = data(ui).get_thread_replies().row_count();
                                                expect(
                                                    now > rows,
                                                    format!(
                                                        "the older replies were not asked for: {rows} replies before, {now} after"
                                                    ),
                                                )
                                            },
                                            move |shot| {
                                                expect(
                                                    arrived.get() == reading_thread.get(),
                                                    "a reply that came moved the view while the member reads above the end",
                                                )?;
                                                expect(
                                                    region_hash(shot, THREAD_LIST_UNDER_TOP)
                                                        == before_thread.get(),
                                                    "what was on screen moved as the older replies were put before it",
                                                )
                                            },
                                            Timing::Settled,
                                        ),
                                        // The message the thread hangs on.
                                        send_to_channel,
                                    ),
                                    {
                                        move |ui| {
                                            // More replies come in it than a page holds, and it is opened.
                                            let root = last_message(ui).id.to_string();
                                            flood_replies("general", &root, 40);
                                            actions(ui).invoke_show_thread(root.as_str().into());
                                            *keep_root.borrow_mut() = root;
                                        }
                                    },
                                ),
                                // A reply of Pavel's: the checks of it tell that the
                                // end of the thread is on screen.
                                reply_in_open_thread,
                            ),
                            |ui| wheel(ui, THREAD_MIDDLE, WHEEL_STEP),
                        ),
                        {
                            move |ui| {
                                let shot = picture(ui);
                                look_reading_thread.set(region_hash(&shot, THREAD_LIST));
                                flood_replies("general", &take_root.borrow(), 1);
                            }
                        },
                    ),
                    {
                        move |ui| {
                            look_arrived.set(region_hash(&picture(ui), THREAD_LIST));
                            let data = data(ui);
                            note_top_thread.set((
                                data.get_thread_replies().row_count(),
                                data.get_thread_has_older(),
                            ));
                            hold_server();
                            hold_server();
                            wheel(ui, THREAD_MIDDLE, LEAP);
                        }
                    },
                ),
                move |ui| look_before_thread.set(region_hash(&picture(ui), THREAD_LIST_UNDER_TOP)),
            ),
            WITHIN,
            move |ui| {
                expect(
                    data(ui).get_thread_replies().row_count() > wait_top_thread.get().0,
                    "the older replies did not come",
                )
            },
        ),
        steps(
            steps(
                steps(
                    steps(
                        steps(
                            scene_shown(
                                "64-resize-keeps-the-end",
                                open_general,
                                |_| Ok(()),
                                move |shot| {
                                    expect(
                                        region_hash(shot, CHAT) == at_end.get(),
                                        "the end of the chat was not kept as the window was resized",
                                    )
                                },
                                Timing::Settled,
                            ),
                            long_chat,
                        ),
                        move |ui| look_at_end.set(region_hash(&picture(ui), CHAT)),
                    ),
                    |ui| ui.window().set_size(window_size(MINIMUM)),
                ),
                |ui| ui.window().set_size(window_size(QHD)),
            ),
            // Back to where it started: the end is to be shown as it was.
            |ui: &AppWindow| ui.window().set_size(window_size(WIDE)),
        ),
    ]
}
