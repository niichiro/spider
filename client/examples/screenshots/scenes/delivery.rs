use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Model};

use spider::{Delivery, SidePanel};

use super::kit::{
    actions, channel, data, direct, expect, expect_header, last_message, open_chat, open_thread,
    plain, show_profile, sign_in,
};
use super::{
    ACCENT, CHAT_AREA, DANGER, HIGHLIGHT, LENA_BADGE, STATUS_EDGE, THREAD_BADGE, TOOLBAR_DISCARD_X,
    TYPING_NOTICE, WHITE,
};
use crate::{
    PAVEL_EMAIL, Scene, Timing, WIDE, click, dark_pixels, flood, hold_server, hover, ink_center,
    once, pixels_of, press_escape, put_back_in, resync, scene, scene_shown, steps, take_out_of,
    window_size,
};

/// What the server does on its own once given time, so a scene waits for what
/// it is to show, not for a number of milliseconds.
pub(super) fn scenes() -> Vec<Scene> {
    // The checks the chat showed before anything was sent, and once the
    // single check came.
    let checks_before = Rc::new(Cell::new(0));
    let single_check = Rc::new(Cell::new(0));
    // Where the sign of the message that was not sent is on the picture: the
    // scenes that click by it read it there.
    let sign = Rc::new(Cell::new((0.0, 0.0)));
    // The rows of the chat before one of them was discarded.
    let rows_before = Rc::new(Cell::new(0));
    // Longer than the actors ever need for a message.
    const WITHIN: Duration = Duration::from_secs(12);
    // What was on screen before the chat that is open was asked for again.
    struct Shown {
        root: String,
        rows: usize,
    }
    let shown = Rc::new(RefCell::new(Shown {
        root: String::new(),
        rows: 0,
    }));
    let kept = shown.clone();
    let noted = shown;
    vec![
        scene(
            "39-back-as-pavel",
            |ui| {
                actions(ui).invoke_sign_out();
                sign_in(ui, PAVEL_EMAIL);
                // Asked for at once: the core opens it as soon as it is in.
                open_chat(ui, "dm-pavel-timur");
            },
            |ui| {
                let data = data(ui);
                expect(data.get_signed_in(), "not signed in")?;
                expect(data.get_me().name == "Pavel", "in as somebody else")?;
                // What the scenes before this one wrote there is not held against it.
                expect(
                    data.get_active_conversation_id() == "dm-pavel-timur",
                    "not in the chat with Timur",
                )?;
                expect_header(ui, "dm-pavel-timur", 2)?;
                expect(
                    data.get_messages().row_count() == 2,
                    "wrong number of messages",
                )
            },
        ),
        once(
            scene_shown(
                "40-dm-sending",
                {
                    let checks_before = checks_before.clone();
                    move |ui| {
                        // The messages of mine that are already in the chat carry
                        // their checks: what counts is what comes on top.
                        let shot = ui.window().take_snapshot().expect("snapshot of the window");
                        checks_before.set(pixels_of(&shot, STATUS_EDGE, ACCENT));
                        hold_server();
                        actions(ui).invoke_send_message(
                            "dm-pavel-timur".into(),
                            "".into(),
                            "Could you look at this?".into(),
                        );
                    }
                },
                |ui| {
                    let last = last_message(ui);
                    expect(
                        last.author_name == "Pavel",
                        "the message did not reach the log",
                    )?;
                    expect_header(ui, "dm-pavel-timur", 2)?;
                    expect(
                        last.delivery == Delivery::Sending,
                        "a message on its way is not shown as sending",
                    )?;
                    expect(
                        data(ui).get_typing() == "",
                        "somebody types before the message reached them",
                    )
                },
                {
                    let checks_before = checks_before.clone();
                    move |shot| {
                        expect(
                            pixels_of(shot, STATUS_EDGE, ACCENT) == checks_before.get(),
                            "a message on its way already shows a check",
                        )?;
                        expect(
                            dark_pixels(shot, TYPING_NOTICE) == 0,
                            "somebody is shown typing before the message reached them",
                        )
                    }
                },
                Timing::Settled,
            ),
            WITHIN,
            |ui| {
                expect(
                    last_message(ui).author_name == "Pavel",
                    "nothing of mine is on its way",
                )
            },
        ),
        once(
            scene_shown(
                "41-dm-sent-typing",
                |_| {},
                |ui| {
                    expect(
                        last_message(ui).delivery == Delivery::Sent,
                        "a message that was taken is not shown as sent",
                    )?;
                    expect(
                        data(ui).get_typing() == "Timur is typing…",
                        "the host does not know that Timur is typing",
                    )
                },
                {
                    let single_check = single_check.clone();
                    let checks_before = checks_before.clone();
                    move |shot| {
                        let ink = pixels_of(shot, STATUS_EDGE, ACCENT);
                        expect(ink > checks_before.get(), "a sent message shows no check")?;
                        single_check.set(ink);
                        expect(
                            dark_pixels(shot, TYPING_NOTICE) > 30,
                            "the messages do not say that Timur is typing",
                        )
                    }
                },
                Timing::Settled,
            ),
            // The message is taken as soon as the server is free again; Timur
            // starts typing a second after it came.
            WITHIN,
            |ui| {
                expect(
                    data(ui).get_typing() == "Timur is typing…",
                    "Timur did not start typing",
                )
            },
        ),
        once(
            scene_shown(
                "42-dm-read",
                |_| {},
                |ui| {
                    expect(
                        last_message(ui).delivery == Delivery::Read,
                        "a message Timur read is not shown as read",
                    )?;
                    expect(
                        data(ui).get_typing() == "Timur is typing…",
                        "Timur stopped typing before his answer came",
                    )
                },
                {
                    let single_check = single_check.clone();
                    move |shot| {
                        expect(
                            pixels_of(shot, STATUS_EDGE, ACCENT) > single_check.get(),
                            "the second check of a read message is missing",
                        )
                    }
                },
                Timing::Settled,
            ),
            WITHIN,
            |ui| {
                expect(
                    last_message(ui).delivery == Delivery::Read,
                    "the message was not read",
                )
            },
        ),
        once(
            scene_shown(
                "43-dm-answered",
                |_| {},
                |ui| {
                    expect(
                        last_message(ui).author_name == "Timur",
                        "Timur did not answer",
                    )?;
                    expect(data(ui).get_typing() == "", "Timur is still typing")?;
                    expect(
                        data(ui).get_messages().row_count() == 4,
                        "the answer is not a message of the chat",
                    )?;
                    // The chat is open, so the answer is read as it comes.
                    let chat = direct(ui, "Timur Aliyev")?;
                    expect(
                        !chat.unread && chat.badge.is_empty(),
                        "the answer that came into the open chat counts as unread",
                    )
                },
                |shot| {
                    expect(
                        dark_pixels(shot, TYPING_NOTICE) == 0,
                        "the typing notice did not go",
                    )
                },
                Timing::Settled,
            ),
            WITHIN,
            |ui| {
                expect(
                    last_message(ui).author_name == "Timur",
                    "Timur has not answered yet",
                )
            },
        ),
        once(
            scene_shown(
                "44-channel-mentioned-sent",
                |ui| {
                    open_chat(ui, "eng");
                    actions(ui).invoke_send_message(
                        "eng".into(),
                        "".into(),
                        "@timur could you review this?".into(),
                    );
                },
                |ui| {
                    expect_header(ui, "eng", 3)?;
                    let last = last_message(ui);
                    expect(last.delivery == Delivery::Sent, "not shown as sent")?;
                    expect(
                        last.unread_replies == 0,
                        "the thread shows replies before any came",
                    )?;
                    expect(
                        data(ui).get_typing() == "",
                        "who was addressed types in the channel, not in its thread",
                    )
                },
                |shot| {
                    expect(
                        pixels_of(shot, THREAD_BADGE, HIGHLIGHT) == 0,
                        "the thread is badged before any reply came",
                    )
                },
                Timing::Settled,
            ),
            WITHIN,
            |ui| {
                expect(
                    last_message(ui).delivery == Delivery::Sent,
                    "the message was not taken",
                )
            },
        ),
        once(
            scene_shown(
                "45-channel-read",
                |_| {},
                |ui| {
                    expect(
                        last_message(ui).delivery == Delivery::Read,
                        "a channel message both members read is not shown as read",
                    )
                },
                |shot| {
                    expect(
                        pixels_of(shot, THREAD_BADGE, HIGHLIGHT) == 0,
                        "the thread is badged before the answer came",
                    )
                },
                Timing::Settled,
            ),
            WITHIN,
            |ui| {
                expect(
                    last_message(ui).delivery == Delivery::Read,
                    "the message was not read",
                )
            },
        ),
        once(
            scene_shown(
                "46-thread-badge",
                |_| {},
                |ui| {
                    let last = last_message(ui);
                    expect(last.reply_count == 1, "Timur did not answer in the thread")?;
                    expect(last.unread_replies == 1, "the new reply is not badged")?;
                    expect(data(ui).get_typing() == "", "Timur is still typing")?;
                    let eng = channel(ui, "eng")?;
                    expect(
                        !eng.unread && eng.badge.is_empty(),
                        "a reply in a thread counts as unread in the channel",
                    )
                },
                |shot| {
                    expect(
                        pixels_of(shot, THREAD_BADGE, HIGHLIGHT) > 800,
                        "the badge of the unread reply is not on screen",
                    )
                },
                Timing::Settled,
            ),
            WITHIN,
            |ui| {
                expect(
                    last_message(ui).reply_count == 1,
                    "Timur has not answered in the thread yet",
                )
            },
        ),
        scene_shown(
            "47-thread-opened-clears-badge",
            |ui| actions(ui).invoke_show_thread(last_message(ui).id),
            |ui| {
                let data = data(ui);
                expect(
                    data.get_side_panel() == SidePanel::Thread,
                    "no thread panel",
                )?;
                let replies = data.get_thread_replies();
                expect(replies.row_count() == 1, "the reply is not in the thread")?;
                let reply = replies.row_data(0).expect("the reply");
                expect(reply.author_name == "Timur", "somebody else replied")?;
                expect(
                    last_message(ui).unread_replies == 0,
                    "the badge stayed on a thread that is open",
                )
            },
            |shot| {
                expect(
                    pixels_of(shot, THREAD_BADGE, HIGHLIGHT) == 0,
                    "the badge of the reply is still on screen",
                )
            },
            Timing::Settled,
        ),
        once(
            scene(
                "48-thread-mention-typing",
                |ui| {
                    let root = last_message(ui).id;
                    actions(ui).invoke_send_message(
                        "eng".into(),
                        root,
                        "@timur could you look again?".into(),
                    );
                },
                |ui| {
                    let data = data(ui);
                    expect(
                        data.get_thread_typing() == "Timur is replying…",
                        "the thread does not say that Timur is replying",
                    )?;
                    expect(
                        data.get_typing() == "",
                        "a reply being typed shows in the channel",
                    )?;
                    expect(
                        data.get_thread_replies().row_count() == 2,
                        "the reply is not in the thread",
                    )
                },
            ),
            WITHIN,
            |ui| {
                expect(
                    data(ui).get_thread_typing() == "Timur is replying…",
                    "Timur has not started replying yet",
                )
            },
        ),
        once(
            scene(
                "49-thread-answered",
                |_| {},
                |ui| {
                    let data = data(ui);
                    expect(data.get_thread_typing() == "", "Timur is still replying")?;
                    let replies = data.get_thread_replies();
                    expect(
                        replies.row_count() == 3,
                        "Timur did not answer in the thread",
                    )?;
                    let last = replies.row_data(2).expect("a third reply");
                    expect(last.author_name == "Timur", "somebody else replied")?;
                    // The thread is open: its new reply is read as it comes.
                    expect(
                        last_message(ui).unread_replies == 0,
                        "the reply that came into the open thread is badged",
                    )
                },
            ),
            WITHIN,
            |ui| {
                expect(
                    data(ui).get_thread_replies().row_count() == 3,
                    "Timur has not answered in the thread yet",
                )
            },
        ),
        steps(
            scene(
                "50-ten-unread-as-lena",
                |ui| {
                    actions(ui).invoke_sign_out();
                    sign_in(ui, "lena@artek.example");
                },
                |ui| {
                    expect(data(ui).get_me().name == "Lena", "not in as Lena")?;
                    let chat = direct(ui, "Pavel Sorokin")?;
                    expect(
                        !chat.unread && chat.badge.is_empty(),
                        "my own messages count as unread for me",
                    )
                },
            ),
            // In first, as anybody has to be before they write.
            |ui| {
                open_chat(ui, "dm-pavel-lena");
                for line in 1..=10 {
                    actions(ui).invoke_send_message(
                        "dm-pavel-lena".into(),
                        "".into(),
                        format!("Line {line} of the list").into(),
                    );
                }
            },
        ),
        scene_shown(
            "51-unread-nine-plus",
            |ui| {
                actions(ui).invoke_sign_out();
                sign_in(ui, PAVEL_EMAIL);
            },
            |ui| {
                // The seeded one and the ten Lena wrote.
                let lena = direct(ui, "Lena Mironova")?;
                expect(lena.unread, "the direct chat with Lena is not in bold")?;
                expect(lena.badge == "9+", "eleven unread do not show as 9+")?;
                let denis = direct(ui, "Denis Orlov")?;
                expect(
                    !denis.unread && denis.badge.is_empty(),
                    "a chat nothing came into shows a badge",
                )?;
                expect(
                    channel(ui, "random")?.badge == "1",
                    "the mention of #random is lost",
                )?;
                let general = channel(ui, "general")?;
                expect(
                    !general.unread && general.badge.is_empty(),
                    "a channel with no mention and nothing new is not plain",
                )
            },
            |shot| {
                expect(
                    pixels_of(shot, LENA_BADGE, WHITE) > 100,
                    "the badge is not where the direct chat with Lena is",
                )
            },
            Timing::Settled,
        ),
        scene(
            "52-unread-opened",
            |ui| open_chat(ui, "dm-pavel-lena"),
            |ui| {
                let chat = direct(ui, "Lena Mironova")?;
                expect(
                    !chat.unread && chat.badge.is_empty(),
                    "the badge stayed on a chat that was opened",
                )?;
                expect(
                    data(ui).get_messages().row_count() == 14,
                    "not all ten messages reached the chat",
                )?;
                expect(
                    last_message(ui).text == plain("Line 10 of the list"),
                    "the last of the ten is not the last message",
                )
            },
        ),
        // The server says too much came without being seen, and the core is told of
        // the open chat again: nothing on screen is to be made anew.
        steps(
            steps(
                steps(
                    scene(
                        "53-same-chat-again",
                        |ui| {
                            ui.window().set_size(window_size(WIDE));
                            // In first, as anybody has to be before they open a
                            // chat.
                            actions(ui).invoke_sign_out();
                            sign_in(ui, PAVEL_EMAIL);
                            // Asked for at once: the core opens it as soon as
                            // it is in.
                            open_chat(ui, "general");
                        },
                        move |ui| {
                            let data = data(ui);
                            expect(
                                data.get_active_conversation_id() == "general",
                                "not in #general",
                            )?;
                            expect(
                                data.get_side_panel() == SidePanel::Thread,
                                "the thread closed",
                            )?;
                            expect(data.get_profile_open(), "the profile closed")?;
                            let shown = kept.borrow();
                            expect(
                                data.get_thread_root().id.as_str() == shown.root,
                                "another thread is open",
                            )?;
                            expect(
                                data.get_messages().row_count() == shown.rows,
                                "the log is not what it was",
                            )
                        },
                    ),
                    |ui| open_thread(ui, "🎉"),
                ),
                |ui| show_profile(ui, "marina"),
            ),
            move |ui| {
                let data = data(ui);
                *noted.borrow_mut() = Shown {
                    root: data.get_thread_root().id.to_string(),
                    rows: data.get_messages().row_count(),
                };
                resync("pavel");
            },
        ),
        // More than a page came in the chat while the stream was away, and the
        // server says so: the chat is asked for anew, and the root of the open
        // thread is no longer in it. The core lets the thread go; the profile
        // over it stays, as when the thread is closed by hand.
        once(
            steps(
                steps(
                    steps(
                        scene(
                            "54-thread-out-of-the-log",
                            |ui| {
                                ui.window().set_size(window_size(WIDE));
                                actions(ui).invoke_sign_out();
                                sign_in(ui, PAVEL_EMAIL);
                                // Asked for at once: the core opens it as soon as
                                // it is in.
                                open_chat(ui, "general");
                            },
                            |ui| {
                                let data = data(ui);
                                expect(
                                    data.get_active_conversation_id() == "general",
                                    "not in #general",
                                )?;
                                expect(
                                    data.get_side_panel() == SidePanel::None,
                                    "the thread is still open though its root left the log",
                                )?;
                                expect(
                                    data.get_thread_replies().row_count() == 0,
                                    "the replies of the thread that was let go of are still shown",
                                )?;
                                expect(data.get_profile_open(), "the profile was closed with it")?;
                                expect(
                                    data.get_messages().row_count() == 30,
                                    "the log is not the page that was asked for anew",
                                )?;
                                // What came last is in it: so it is the newest page, whatever came after.
                                let newest = plain("Line 35 of what came meanwhile");
                                expect(
                                    data.get_messages().iter().any(|row| row.text == newest),
                                    "the page that was asked for anew is not the newest one",
                                )
                            },
                        ),
                        |ui| open_thread(ui, "🎉"),
                    ),
                    |ui| show_profile(ui, "marina"),
                ),
                |_| {
                    flood("general", 35);
                    resync("pavel");
                },
            ),
            WITHIN,
            |ui| {
                expect(
                    data(ui).get_side_panel() == SidePanel::None,
                    "the thread is still open",
                )
            },
        ),
        // The server would not take it: a red sign sits where the checks would,
        // and nothing else in the chat is red.
        once(
            scene_shown(
                "55-not-sent-sign",
                |ui| {
                    press_escape(ui);
                    take_out_of("general", "pavel");
                    actions(ui).invoke_send_message(
                        "general".into(),
                        "".into(),
                        "Anybody there?".into(),
                    );
                },
                |ui| {
                    expect(!data(ui).get_profile_open(), "the profile is still open")?;
                    let last = last_message(ui);
                    expect(
                        last.delivery == Delivery::Failed,
                        "a message the server would not take is not shown as not sent",
                    )?;
                    expect(
                        last.text == plain("Anybody there?"),
                        "another message is the last one",
                    )
                },
                {
                    let sign = sign.clone();
                    move |shot| {
                        let center = ink_center(shot, CHAT_AREA, DANGER)
                            .ok_or("the sign of a message that was not sent is not on screen")?;
                        expect(
                            center.0 > STATUS_EDGE.0 as f32,
                            "something in the chat is red but the sign",
                        )?;
                        sign.set(center);
                        Ok(())
                    }
                },
                Timing::Settled,
            ),
            WITHIN,
            |ui| {
                expect(
                    last_message(ui).delivery == Delivery::Failed,
                    "the message is not shown as not sent",
                )
            },
        ),
        // Clicked on its sign, the message goes again and is taken.
        once(
            scene_shown(
                "56-not-sent-again-taken",
                {
                    let sign = sign.clone();
                    move |ui| {
                        put_back_in("general", "pavel");
                        click(ui, sign.get());
                    }
                },
                |ui| {
                    let last = last_message(ui);
                    expect(
                        last.text == plain("Anybody there?"),
                        "another message is the last one",
                    )?;
                    expect(
                        last.delivery == Delivery::Sent,
                        "a message sent again from its sign is not shown as sent",
                    )
                },
                |shot| {
                    expect(
                        ink_center(shot, CHAT_AREA, DANGER).is_none(),
                        "the sign stayed on a message that was sent",
                    )
                },
                Timing::Settled,
            ),
            WITHIN,
            |ui| {
                expect(
                    last_message(ui).delivery == Delivery::Sent,
                    "the message was not taken again",
                )
            },
        ),
        // A second one the server would not take, for the toolbar over it.
        once(
            scene_shown(
                "57-not-sent-twice",
                |ui| {
                    take_out_of("general", "pavel");
                    actions(ui).invoke_send_message(
                        "general".into(),
                        "".into(),
                        "Still there?".into(),
                    );
                },
                {
                    let rows_before = rows_before.clone();
                    move |ui| {
                        let last = last_message(ui);
                        expect(
                            last.text == plain("Still there?"),
                            "another message is the last one",
                        )?;
                        expect(
                            last.delivery == Delivery::Failed,
                            "the second message is not shown as not sent",
                        )?;
                        rows_before.set(data(ui).get_messages().row_count());
                        Ok(())
                    }
                },
                {
                    let sign = sign.clone();
                    move |shot| {
                        let center = ink_center(shot, STATUS_EDGE, DANGER)
                            .ok_or("the sign of the second message is not on screen")?;
                        sign.set(center);
                        Ok(())
                    }
                },
                Timing::Settled,
            ),
            WITHIN,
            |ui| {
                expect(
                    last_message(ui).delivery == Delivery::Failed,
                    "the second message is not shown as not sent",
                )
            },
        ),
        // "Discard" is in the toolbar over the message, ahead of the two every
        // message has: the row is gone, and the sign with it.
        steps(
            scene_shown(
                "58-not-sent-discarded",
                {
                    let sign = sign.clone();
                    move |ui| hover(ui, (TOOLBAR_DISCARD_X, sign.get().1 - 5.0))
                },
                {
                    let rows_before = rows_before.clone();
                    move |ui| {
                        let rows = data(ui).get_messages().row_count();
                        expect(
                            rows + 1 == rows_before.get(),
                            "the discarded message is still in the chat",
                        )?;
                        expect(
                            last_message(ui).text == plain("Anybody there?"),
                            "another message went with the discarded one",
                        )
                    }
                },
                |shot| {
                    expect(
                        ink_center(shot, CHAT_AREA, DANGER).is_none(),
                        "the sign stayed on a discarded message",
                    )
                },
                Timing::Settled,
            ),
            {
                let sign = sign.clone();
                move |ui| click(ui, (TOOLBAR_DISCARD_X, sign.get().1 - 5.0))
            },
        ),
        scene(
            "59-signed-out",
            |ui| {
                ui.window().set_size(window_size(WIDE));
                actions(ui).invoke_sign_out();
            },
            |ui| {
                expect(!data(ui).get_signed_in(), "still signed in")?;
                expect(
                    data(ui).get_messages().row_count() == 0,
                    "the log outlived the session",
                )
            },
        ),
    ]
}
