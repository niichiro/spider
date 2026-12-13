//! The scenes: what is done in each one and what must be true afterwards.
//! They run one after another, every one starting where the previous ended.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use slint::platform::Key;
use slint::{ComponentHandle, Model, SharedString, StyledText};

use spider::{Actions, AppData, AppWindow, Conversation, Delivery, Message, SidePanel, Typing};

use super::{
    DEMO_PASSWORD, MINIMUM, PAVEL_EMAIL, Point, QHD, Region, Scene, Timing, WIDE, click,
    dark_pixels, drag, hold_server, hover, once, pixels_of, press, press_escape, region_hash,
    scene, scene_shown, steps, type_text, wheel, window_size,
};

const WORKSPACE: &str = "artek-2026";

// Where things are in the WIDE window while #general is open on its own and
// scrolled to the end.
/// Somewhere on the text of the last message of the log, a folded one.
const LAST_MESSAGE: Point = (520.0, 660.0);
/// The "Add reaction" button of the toolbar that shows up in that message.
const TOOLBAR_REACTION: Point = (1180.0, 658.0);
/// The top of the toolbar: the icon of its first button.
const TOOLBAR_EDGE: Region = (1170, 646, 50, 8);
/// A strip of the composer that the reaction picker covers when it is open.
const PICKER_AREA: Region = (1100, 714, 100, 12);
/// The first emoji of the picker, and the emoji on it.
const PICKER_FIRST_EMOJI: Point = (1046.0, 724.0);
const FIRST_EMOJI: &str = "👍";
/// A neutral spot to park the pointer: the header of the chat.
const HEADER: Point = (700.0, 25.0);

// Where things are in the WIDE window with a profile lying over the right of
// it, alone or on top of a thread.
/// The avatar of the profile.
const PROFILE_AVATAR: Point = (976.0, 105.0);
/// The profile under its fields: bare background inside its scroll area.
const PROFILE_EMPTY: Point = (1100.0, 600.0);
/// The log of the chat, clear of the profile's shadow and of the scrollbar.
const LOG: Region = (300, 60, 590, 616);
/// Two lines of a mouse wheel, at the 60 logical pixels a line that the
/// platform backend reports.
const WHEEL_STEP: f32 = 2.0 * 60.0;

// Where things are in the WIDE window while #general is open on its own, for
// the list of names that `@` opens over the composer.
/// Somewhere in the text of the composer, and the same spot in the composer
/// of the thread panel.
const COMPOSER: Point = (600.0, 740.0);
const THREAD_COMPOSER: Point = (1060.0, 740.0);
/// The list with all of #general in it: nine names, six in view. Its first
/// row, and the band the whole list covers.
const MENTION_FIRST_ROW: Region = (254, 502, 274, 28);
const MENTION_LIST: Region = (252, 497, 278, 210);
/// The list with its last name in view: the first row has scrolled away,
/// and the sixth row is the last one.
const MENTION_LAST_ROW: Region = (254, 672, 274, 28);
/// The list narrowed down to Lena: one row hanging over the composer.
const MENTION_ONE_ROW: Region = (252, 669, 278, 38);
/// Lena's row in the list over the composer of the thread panel: the second one.
const THREAD_ROW_LENA: Point = (1060.0, 550.0);
/// The text of a message folded under the last one of the log.
const SENT_TEXT: Region = (302, 656, 200, 16);
const SENT_TEXT_START: Point = (303.0, 663.0);
const SENT_TEXT_END: Point = (440.0, 663.0);
/// The text of the reply the tool adds to the thread, folded under the last
/// seeded one. The thread is short, so it sits where it was written, not at
/// the bottom.
const THREAD_SENT_TEXT: Region = (981, 458, 90, 14);
/// The email on a profile that lies over the chat alone.
const EMAIL: Region = (980, 531, 140, 17);
const EMAIL_START: Point = (982.0, 539.0);
const EMAIL_END: Point = (1112.0, 539.0);

/// Avatar tints from the seed data.
const PAVEL_TINT: u32 = 0x4ec0d4;
const LENA_TINT: u32 = 0xe8a33d;
const ILYA_TINT: u32 = 0x2b689c;
/// `#1264a3`, the accent of the theme: the color of a mention; and the row
/// the highlight is on, `accent-soft`.
const ACCENT: u32 = 0x1264a3;
const HIGHLIGHT: u32 = 0xe8f5fa;
/// The accent at 30% over white: the background of selected text.
const SELECTION: u32 = 0xb8d0e3;
/// White: the badges of the sidebar.
const WHITE: u32 = 0xffffff;

// Where things are in the WIDE window while a chat is open on its own, for
// what the backend does on its own once given time.
/// The right edge of the log from below the date rule on: where the status
/// of my own messages sits, and nothing else.
const STATUS_EDGE: Region = (1240, 84, 22, 600);
/// The line of who is typing, under the log of the chat at its left. Nothing
/// else is ever written there.
const TYPING_NOTICE: Region = (252, 682, 160, 17);
/// The badge of the unread reply under the last message of #eng.
const THREAD_BADGE: Region = (496, 348, 98, 20);
/// The badge of the direct chat with Lena, the first of the list.
const LENA_BADGE: Region = (198, 316, 22, 17);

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
    scenes.extend(typing_scenes());
    scenes.extend(delivery_scenes());
    scenes
}

/// The window back at its comfortable size, then what is typed into a
/// composer: the list of names behind `@`, taken with Enter, Tab and the
/// mouse; Esc with a list up; and selecting text with the mouse.
fn typing_scenes() -> Vec<Scene> {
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
fn expect_sent(ui: &AppWindow, rows: usize, text: Option<&str>) -> Result<(), String> {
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

/// `text`, which starts with a mention, with that mention marked as the
/// presenter marks one: in the accent of the theme.
/// `text` the way the presenter shows it when nothing in it is marked.
fn plain(text: &str) -> StyledText {
    StyledText::from_markdown(text).expect("plain text parses")
}

fn marked(text: &str) -> StyledText {
    let (mention, rest) = text.split_once(' ').expect("a mention and words after it");
    StyledText::from_markdown(&format!("<font color=\"#1264a3\">{mention}</font> {rest}"))
        .expect("the expected markup parses")
}

/// A wheel over the profile must stay there: the chat behind it is not what
/// the user is scrolling. The picture from before the wheel is taken while
/// acting, the one after it a tick later.
fn wheel_over_profile() -> Scene {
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

/// What the server does on its own once given time: a message of mine is
/// taken, read and answered; who was addressed types; a thread gets a badge
/// for its new reply; and eleven unread messages show as "9+". The scenes
/// before them do not have to have run. The actors keep their own time —
/// they type a second after a message reached them, read it at two and a
/// half, answer at four — so a scene waits for what it is to show, not for
/// a number of milliseconds.
fn delivery_scenes() -> Vec<Scene> {
    // The checks the log showed before anything was sent, and once the
    // single check came.
    let checks_before = Rc::new(Cell::new(0));
    let single_check = Rc::new(Cell::new(0));
    // Longer than the actors ever need for a message.
    const WITHIN: Duration = Duration::from_secs(12);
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
        scene(
            "53-signed-out",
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

// What the scenes do. Each one is something a user could do by hand.

fn sign_in(ui: &AppWindow, email: &str) {
    actions(ui).invoke_sign_in(email.into(), WORKSPACE.into(), DEMO_PASSWORD.into());
}

/// Signs in as the one the scenes are mostly about.
fn sign_in_as_pavel(ui: &AppWindow) {
    sign_in(ui, PAVEL_EMAIL);
}

fn open_chat(ui: &AppWindow, id: &str) {
    actions(ui).invoke_open_conversation(id.into());
}

fn show_profile(ui: &AppWindow, id: &str) {
    actions(ui).invoke_show_profile(id.into());
}

/// Opens the thread hanging on the first message of the log with `emoji`.
fn open_thread(ui: &AppWindow, emoji: &str) {
    actions(ui).invoke_show_thread(root_with_reaction(ui, emoji));
}

/// Writes a reply in the thread that is open.
fn reply_in_open_thread(ui: &AppWindow) {
    actions(ui).invoke_send_message(
        "general".into(),
        data(ui).get_thread_root().id,
        "Typed by the screenshot tool.".into(),
    );
}

fn add_reaction(ui: &AppWindow) {
    open_chat(ui, "general");
    let id = log_message_matching(ui, |message| message.author_name == "Lena").id;
    actions(ui).invoke_toggle_reaction(id, "🚀".into());
}

fn send_to_channel(ui: &AppWindow) {
    actions(ui).invoke_send_message(
        "general".into(),
        "".into(),
        "Sent by the screenshot tool, with **markdown** and `code`.".into(),
    );
}

/// The busiest screen at the given size: a thread and, on top of it, a profile.
fn open_busy_screen(ui: &AppWindow, size: Point) {
    ui.window().set_size(window_size(size));
    open_thread(ui, "🎉");
    show_profile(ui, "marina");
}

// Reading the UI's state.

/// The header is filled from the chat the host last described; it must be the
/// open one, or the window is showing one chat under another's name.
fn expect_header(ui: &AppWindow, id: &str, members: i32) -> Result<(), String> {
    let chat = data(ui).get_active_conversation();
    expect(
        chat.id == id && chat.member_count == members,
        format!(
            "the header describes {:?} with {} members, not {id:?} with {members}",
            chat.id, chat.member_count
        ),
    )
}

fn expect_profile_over_thread(ui: &AppWindow) -> Result<(), String> {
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

fn data(ui: &AppWindow) -> AppData<'_> {
    ui.global::<AppData>()
}

/// The direct chat with `name`, as the sidebar lists it.
fn direct(ui: &AppWindow, name: &str) -> Result<Conversation, String> {
    data(ui)
        .get_directs()
        .iter()
        .find(|chat| chat.name == name)
        .ok_or_else(|| format!("no direct chat is listed as {name:?}"))
}

/// The channel of that name, as the sidebar lists it.
fn channel(ui: &AppWindow, name: &str) -> Result<Conversation, String> {
    data(ui)
        .get_channels()
        .iter()
        .find(|chat| chat.name == name)
        .ok_or_else(|| format!("no channel is listed as {name:?}"))
}

fn actions(ui: &AppWindow) -> Actions<'_> {
    ui.global::<Actions>()
}

/// What the composers tell the window: whether the list of names is up.
fn typing(ui: &AppWindow) -> Typing<'_> {
    ui.global::<Typing>()
}

fn log_message_matching(ui: &AppWindow, predicate: impl Fn(&Message) -> bool) -> Message {
    data(ui)
        .get_messages()
        .iter()
        .find(predicate)
        .expect("no message of the log matches")
}

fn log_message(ui: &AppWindow, id: &str) -> Message {
    log_message_matching(ui, |message| message.id == id)
}

fn last_message(ui: &AppWindow) -> Message {
    let messages = data(ui).get_messages();
    messages
        .row_data(messages.row_count() - 1)
        .expect("a last message")
}

fn root_with_reaction(ui: &AppWindow, emoji: &str) -> SharedString {
    log_message_matching(ui, |message| {
        message
            .reactions
            .iter()
            .any(|reaction| reaction.emoji == emoji)
    })
    .id
}

fn expect(condition: bool, problem: impl Into<String>) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(problem.into())
    }
}
