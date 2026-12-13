//! The scenes: what is done in each one and what must be true afterwards.
//! They run one after another, every one starting where the previous ended.

use std::cell::Cell;
use std::rc::Rc;

use slint::{ComponentHandle, Model};

use spider::SidePanel;

use super::{
    DEMO_PASSWORD, MINIMUM, PAVEL_EMAIL, Point, QHD, Region, Scene, Timing, WIDE, click,
    dark_pixels, drag, hold_server, hover, once, pixels_of, press, press_escape, region_hash,
    resync, scene, scene_shown, steps, type_text, wheel, window_size,
};
use by_hand::{
    add_reaction, open_busy_screen, open_chat, open_thread, reply_in_open_thread, send_to_channel,
    show_profile, sign_in, sign_in_as_pavel,
};
use look::{
    actions, data, expect, expect_header, expect_profile_over_thread, last_message, log_message,
    log_message_matching,
};
mod by_hand;
mod composer;
mod delivery;
mod look;

pub(super) const WORKSPACE: &str = "artek-2026";

// Where things are in the WIDE window while #general is open on its own and
// scrolled to the end.
/// Somewhere on the text of the last message of the log, a folded one.
pub(super) const LAST_MESSAGE: Point = (520.0, 660.0);
/// The "Add reaction" button of the toolbar that shows up in that message.
pub(super) const TOOLBAR_REACTION: Point = (1180.0, 658.0);
/// The top of the toolbar: the icon of its first button.
pub(super) const TOOLBAR_EDGE: Region = (1170, 646, 50, 8);
/// A strip of the composer that the reaction picker covers when it is open.
pub(super) const PICKER_AREA: Region = (1100, 714, 100, 12);
/// The first emoji of the picker, and the emoji on it.
pub(super) const PICKER_FIRST_EMOJI: Point = (1046.0, 724.0);
pub(super) const FIRST_EMOJI: &str = "👍";
/// A neutral spot to park the pointer: the header of the chat.
pub(super) const HEADER: Point = (700.0, 25.0);

// Where things are in the WIDE window with a profile lying over the right of
// it, alone or on top of a thread.
/// The avatar of the profile.
pub(super) const PROFILE_AVATAR: Point = (976.0, 105.0);
/// The profile under its fields: bare background inside its scroll area.
pub(super) const PROFILE_EMPTY: Point = (1100.0, 600.0);
/// The log of the chat, clear of the profile's shadow and of the scrollbar.
pub(super) const LOG: Region = (300, 60, 590, 616);
/// Two lines of a mouse wheel, at the 60 logical pixels a line that the
/// platform backend reports.
pub(super) const WHEEL_STEP: f32 = 2.0 * 60.0;

// Where things are in the WIDE window while #general is open on its own, for
// the list of names that `@` opens over the composer.
/// Somewhere in the text of the composer, and the same spot in the composer
/// of the thread panel.
pub(super) const COMPOSER: Point = (600.0, 740.0);
pub(super) const THREAD_COMPOSER: Point = (1060.0, 740.0);
/// The list with all of #general in it: nine names, six in view. Its first
/// row, and the band the whole list covers.
pub(super) const MENTION_FIRST_ROW: Region = (254, 502, 274, 28);
pub(super) const MENTION_LIST: Region = (252, 497, 278, 210);
/// The list with its last name in view: the first row has scrolled away,
/// and the sixth row is the last one.
pub(super) const MENTION_LAST_ROW: Region = (254, 672, 274, 28);
/// The list narrowed down to Lena: one row hanging over the composer.
pub(super) const MENTION_ONE_ROW: Region = (252, 669, 278, 38);
/// Lena's row in the list over the composer of the thread panel: the second one.
pub(super) const THREAD_ROW_LENA: Point = (1060.0, 550.0);
/// The text of a message folded under the last one of the log.
pub(super) const SENT_TEXT: Region = (302, 656, 200, 16);
pub(super) const SENT_TEXT_START: Point = (303.0, 663.0);
pub(super) const SENT_TEXT_END: Point = (440.0, 663.0);
/// The text of the reply the tool adds to the thread, folded under the last
/// seeded one. The thread is short, so it sits where it was written, not at
/// the bottom.
pub(super) const THREAD_SENT_TEXT: Region = (981, 458, 90, 14);
/// The email on a profile that lies over the chat alone.
pub(super) const EMAIL: Region = (980, 531, 140, 17);
pub(super) const EMAIL_START: Point = (982.0, 539.0);
pub(super) const EMAIL_END: Point = (1112.0, 539.0);

/// Avatar tints from the seed data.
pub(super) const PAVEL_TINT: u32 = 0x4ec0d4;
pub(super) const LENA_TINT: u32 = 0xe8a33d;
pub(super) const ILYA_TINT: u32 = 0x2b689c;
/// `#1264a3`, the accent of the theme: the color of a mention; and the row
/// the highlight is on, `accent-soft`.
pub(super) const ACCENT: u32 = 0x1264a3;
pub(super) const HIGHLIGHT: u32 = 0xe8f5fa;
/// The accent at 30% over white: the background of selected text.
pub(super) const SELECTION: u32 = 0xb8d0e3;
/// White: the badges of the sidebar.
pub(super) const WHITE: u32 = 0xffffff;

// Where things are in the WIDE window while a chat is open on its own, for
// what the backend does on its own once given time.
/// The right edge of the log from below the date rule on: where the status
/// of my own messages sits, and nothing else.
pub(super) const STATUS_EDGE: Region = (1240, 84, 22, 600);
/// The line of who is typing, under the log of the chat at its left. Nothing
/// else is ever written there.
pub(super) const TYPING_NOTICE: Region = (252, 682, 160, 17);
/// The badge of the unread reply under the last message of #eng.
pub(super) const THREAD_BADGE: Region = (496, 348, 98, 20);
/// The badge of the direct chat with Lena, the first of the list.
pub(super) const LENA_BADGE: Region = (198, 316, 22, 17);

pub fn all() -> Vec<Scene> {
    let mut scenes = vec![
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
        // Its own scene, a tick later: the picker needs a frame to be laid
        // out before it can be clicked in, the same as for a person. The pick
        // is round with the server before it shows.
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
                            log_message(ui, &root.id).reply_count == 3,
                            "the log does not know either",
                        )
                    },
                ),
                |ui| open_thread(ui, "🎉"),
            ),
            reply_in_open_thread,
        ),
        scene("18-reaction-added", add_reaction, |ui| {
            let message = log_message_matching(ui, |message| message.author_name == "Lena");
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
    scenes.extend(composer::scenes());
    scenes.extend(delivery::scenes());
    scenes
}

/// A wheel over the profile must stay there: the chat behind it is not what
/// the user is scrolling. The picture from before the wheel is taken while
/// acting, the one after it a tick later.
pub(super) fn wheel_over_profile() -> Scene {
    let log_before = Rc::new(Cell::new(0));
    let after = log_before.clone();
    scene_shown(
        "13-wheel-stays-in-profile",
        move |ui| {
            show_profile(ui, "lena");
            let shot = ui.window().take_snapshot().expect("snapshot of the window");
            log_before.set(region_hash(&shot, LOG));
            wheel(ui, PROFILE_EMPTY, WHEEL_STEP);
        },
        |_| Ok(()),
        move |shot| {
            expect(
                region_hash(shot, LOG) == after.get(),
                "the wheel over the profile scrolled the chat",
            )
        },
        Timing::Settled,
    )
}
