use std::cell::Cell;
use std::rc::Rc;

use slint::{ComponentHandle, Model};

use spider::SidePanel;

use super::kit::{
    actions, add_reaction, chat_message, chat_message_matching, data, expect, expect_header,
    expect_profile_over_thread, last_message, open_busy_screen, open_chat, open_thread,
    reply_in_open_thread, send_to_channel, show_profile, sign_in, sign_in_as_pavel,
};
use super::{
    CHAT, FIRST_EMOJI, HEADER, LAST_MESSAGE, PICKER_AREA, PICKER_FIRST_EMOJI, PROFILE_AVATAR,
    PROFILE_EMPTY, TOOLBAR_EDGE, TOOLBAR_REACTION, WHEEL_STEP,
};
use crate::{
    MINIMUM, QHD, Scene, Timing, click, dark_pixels, hover, press_escape, region_hash, scene,
    scene_shown, steps, wheel,
};

pub(super) fn scenes() -> Vec<Scene> {
    let scenes = vec![
        scene(
            "01-sign-in",
            |_| {},
            |ui| {
                expect(!data(ui).get_signed_in(), "already signed in")?;
                expect(
                    data(ui).get_workspaces().row_count() == 2,
                    "workspaces missing",
                )
            },
        ),
        scene(
            "02-sign-in-refused",
            |ui| sign_in(ui, "guest@artek.example"),
            |ui| {
                expect(!data(ui).get_signed_in(), "an outsider got in")?;
                // The server says no more than that the two do not match:
                // whether an address is known is not for anybody to learn.
                let error = data(ui).get_sign_in_error();
                expect(!error.is_empty(), "a refused sign-in says nothing")?;
                expect(
                    !error.contains("guest@artek.example"),
                    "the error tells that the address is known not to be a member",
                )
            },
        ),
        scene("03-channel", sign_in_as_pavel, |ui| {
            let data = data(ui);
            expect(data.get_signed_in(), "not signed in")?;
            expect(
                data.get_active_conversation_id() == "general",
                "did not land in #general",
            )?;
            expect_header(ui, "general", 9)?;
            expect(
                data.get_channels().row_count() == 5,
                "wrong number of channels",
            )?;
            expect(
                data.get_directs().row_count() == 4,
                "wrong number of direct chats",
            )?;
            expect(
                data.get_favorites().row_count() == 2,
                "wrong number of favorites",
            )?;
            expect(
                data.get_messages().row_count() == 10,
                "wrong number of messages",
            )
        }),
        scene_shown(
            "04-hover-toolbar",
            |ui| hover(ui, LAST_MESSAGE),
            |ui| {
                expect(
                    data(ui).get_side_panel() == SidePanel::None,
                    "a panel opened by itself",
                )
            },
            |shot| {
                expect(
                    dark_pixels(shot, TOOLBAR_EDGE) > 0,
                    "no toolbar over the hovered message",
                )
            },
            Timing::Repeated,
        ),
        scene_shown(
            "05-reaction-picker",
            |ui| {
                hover(ui, LAST_MESSAGE);
                click(ui, TOOLBAR_REACTION);
            },
            |_ui| Ok(()),
            |shot| {
                expect(
                    dark_pixels(shot, PICKER_AREA) > 0,
                    "the picker did not open",
                )
            },
            Timing::Settled,
        ),
        // Its own scene, a tick later: the picker needs a frame to be laid out, as for
        // a person; and the pick is round with the server before it shows.
        scene_shown(
            "06-reaction-picked",
            |ui| click(ui, PICKER_FIRST_EMOJI),
            |ui| {
                expect(
                    last_message(ui)
                        .reactions
                        .iter()
                        .any(|reaction| reaction.emoji == FIRST_EMOJI && reaction.mine),
                    "the picked emoji did not land on the message",
                )
            },
            |shot| {
                expect(
                    dark_pixels(shot, PICKER_AREA) == 0,
                    "the picker stayed open after a pick",
                )
            },
            Timing::Settled,
        ),
        scene_shown(
            "07-pointer-away",
            |ui| hover(ui, HEADER),
            |_ui| Ok(()),
            |shot| {
                expect(
                    dark_pixels(shot, TOOLBAR_EDGE) == 0,
                    "the toolbar outlived the hover",
                )
            },
            Timing::Repeated,
        ),
        scene(
            "08-thread",
            |ui| open_thread(ui, "🎉"),
            |ui| {
                let data = data(ui);
                expect(
                    data.get_side_panel() == SidePanel::Thread,
                    "thread panel closed",
                )?;
                expect(
                    data.get_thread_replies().row_count() == 2,
                    "wrong number of replies",
                )?;
                expect(
                    data.get_thread_root().reply_count == 2,
                    "wrong reply count on the root",
                )
            },
        ),
        scene(
            "09-profile-over-thread",
            |ui| show_profile(ui, "lena"),
            expect_profile_over_thread,
        ),
        scene(
            "10-profile-stays-open",
            |ui| {
                click(ui, PROFILE_AVATAR);
                click(ui, PROFILE_EMPTY);
            },
            |ui| {
                expect(
                    data(ui).get_profile_open(),
                    "a click inside the profile closed it",
                )?;
                expect_profile_over_thread(ui)
            },
        ),
        scene("11-escape-closes-profile", press_escape, |ui| {
            expect(
                !data(ui).get_profile_open(),
                "Esc did not close the profile",
            )?;
            expect(
                data(ui).get_side_panel() == SidePanel::Thread,
                "Esc closed more than the profile",
            )
        }),
        scene("12-escape-closes-thread", press_escape, |ui| {
            expect(
                data(ui).get_side_panel() == SidePanel::None,
                "Esc did not close the thread",
            )
        }),
        // The profile goes over the chat alone here, so that the chat is what
        // lies behind it.
        wheel_over_profile(),
        scene(
            "14-click-outside-closes-profile",
            |ui| click(ui, HEADER),
            |ui| {
                expect(
                    !data(ui).get_profile_open(),
                    "a click outside did not close the profile",
                )?;
                expect_header(ui, "general", 9)
            },
        ),
        scene(
            "15-members",
            |ui| actions(ui).invoke_show_members(),
            |ui| {
                let data = data(ui);
                expect(
                    data.get_side_panel() == SidePanel::Members,
                    "members panel closed",
                )?;
                expect(
                    data.get_members().row_count() == 9,
                    "wrong number of members",
                )
            },
        ),
        scene(
            "16-direct-messages",
            |ui| open_chat(ui, "dm-pavel-lena"),
            |ui| {
                let data = data(ui);
                expect(
                    data.get_active_conversation_id() == "dm-pavel-lena",
                    "chat not opened",
                )?;
                expect_header(ui, "dm-pavel-lena", 2)?;
                expect(
                    data.get_messages().row_count() == 4,
                    "wrong number of messages",
                )?;
                expect(
                    data.get_side_panel() == SidePanel::None,
                    "the panel outlived the chat",
                )
            },
        ),
        steps(
            steps(
                scene(
                    "17-thread-reply",
                    |ui| open_chat(ui, "general"),
                    |ui| {
                        let data = data(ui);
                        expect_header(ui, "general", 9)?;
                        expect(
                            data.get_thread_replies().row_count() == 3,
                            "the reply is not in the thread",
                        )?;
                        let root = data.get_thread_root();
                        expect(
                            root.reply_count == 3,
                            "the root does not know about the reply",
                        )?;
                        expect(
                            chat_message(ui, &root.id).reply_count == 3,
                            "the log does not know either",
                        )
                    },
                ),
                |ui| open_thread(ui, "🎉"),
            ),
            reply_in_open_thread,
        ),
        scene("18-reaction-added", add_reaction, |ui| {
            let message = chat_message_matching(ui, |message| message.author_name == "Lena");
            let reaction = message
                .reactions
                .row_data(0)
                .expect("no reaction was added");
            expect(reaction.emoji == "🚀", "wrong emoji")?;
            expect(reaction.mine, "the reaction is not marked as mine")
        }),
        scene("19-message-sent", send_to_channel, |ui| {
            let count = data(ui).get_messages().row_count();
            expect(
                count == 11,
                format!("the message did not reach the log: {count} rows"),
            )
        }),
        scene(
            "20-favorites",
            |ui| actions(ui).invoke_toggle_favorite("random".into()),
            |ui| {
                expect(
                    data(ui).get_favorites().row_count() == 3,
                    "the chat did not move to favorites",
                )
            },
        ),
        scene(
            "21-minimum-size",
            |ui| open_busy_screen(ui, MINIMUM),
            |ui| expect(data(ui).get_profile_open(), "profile closed"),
        ),
        scene(
            "22-qhd",
            |ui| open_busy_screen(ui, QHD),
            |ui| {
                let data = data(ui);
                expect(
                    data.get_side_panel() == SidePanel::Thread,
                    "thread panel closed",
                )?;
                expect(data.get_profile_open(), "profile closed")?;
                println!("   window asked for {QHD:?}, got {:?}", ui.window().size());
                Ok(())
            },
        ),
        scene(
            "23-own-profile",
            |ui| show_profile(ui, "pavel"),
            |ui| {
                let me = data(ui).get_profile_member();
                expect(me.is_me, "not the own profile")?;
                expect(me.name == "Pavel", "wrong member")
            },
        ),
    ];
    scenes
}

/// A wheel over the profile must stay there: the chat behind it is not what the
/// user is scrolling. The picture from before the wheel is taken while acting.
pub(super) fn wheel_over_profile() -> Scene {
    let chat_before = Rc::new(Cell::new(0));
    let after = chat_before.clone();
    scene_shown(
        "13-wheel-stays-in-profile",
        move |ui| {
            show_profile(ui, "lena");
            let shot = ui.window().take_snapshot().expect("snapshot of the window");
            chat_before.set(region_hash(&shot, CHAT));
            wheel(ui, PROFILE_EMPTY, WHEEL_STEP);
        },
        |_| Ok(()),
        move |shot| {
            expect(
                region_hash(shot, CHAT) == after.get(),
                "the wheel over the profile scrolled the chat",
            )
        },
        Timing::Settled,
    )
}
