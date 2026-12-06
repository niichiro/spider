//! Walks the client through its screens with the real femtovg renderer,
//! checks the state after every step and saves a PNG of each screen:
//!
//! ```text
//! cargo run --example screenshots -- [output-dir] [--until 05-reaction-picker]
//! ```
//!
//! The default output directory is `target/screenshots`. Every scene drives
//! the UI through the same `Actions` callbacks, key presses and pointer events
//! a user has, so a failing check means the wiring broke, and a check that
//! passes with a wrong picture means the layout did.

use std::cell::Cell;
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{
    ComponentHandle, LogicalPosition, LogicalSize, Model, Rgba8Pixel, SharedPixelBuffer,
    SharedString, WindowSize,
};

use spider::{Actions, AppData, AppWindow, Message, MockBackend, SidePanel};

/// Window sizes the layout is checked at: a comfortable one, a 1440p screen
/// and the floor.
const WIDE: (f32, f32) = (1280.0, 800.0);
const QHD: (f32, f32) = (2560.0, 1440.0);
const MINIMUM: (f32, f32) = (1024.0, 768.0);
const WORKSPACE: &str = "artek-2026";

// Where things are in the WIDE window while #general is open on its own and
// scrolled to the end. The pointer scenes aim at these points.
/// Somewhere on the text of the last message of the log, a folded one.
const LAST_MESSAGE: (f32, f32) = (520.0, 676.0);
/// The "Add reaction" button of the toolbar that shows up in that message.
const TOOLBAR_REACTION: (f32, f32) = (1180.0, 674.0);
/// The top of the toolbar: the icon of its first button.
const TOOLBAR_EDGE: Region = (1170, 662, 50, 8);
/// A strip of the composer that the reaction picker covers when it is open.
const PICKER_AREA: Region = (1100, 730, 100, 12);
/// The first emoji of the picker.
const PICKER_FIRST_EMOJI: (f32, f32) = (1046.0, 740.0);
/// A neutral spot to park the pointer: the header of the chat.
const HEADER: (f32, f32) = (700.0, 25.0);

// Where things are in the WIDE window with a profile lying over the right of
// it, alone or on top of a thread.
/// The avatar of the profile.
const PROFILE_AVATAR: (f32, f32) = (976.0, 105.0);
/// The profile under its fields: bare background inside its scroll area.
const PROFILE_EMPTY: (f32, f32) = (1100.0, 600.0);
/// The log of the chat, clear of the profile's shadow and of the scrollbar.
const LOG: Region = (300, 60, 590, 620);

type Act = Box<dyn Fn(&AppWindow)>;
type Check = Box<dyn Fn(&AppWindow) -> Result<(), String>>;
type Pixels = Box<dyn Fn(&SharedPixelBuffer<Rgba8Pixel>) -> Result<(), String>>;

struct Scene {
    name: &'static str,
    act: Act,
    check: Check,
    // Looks at the picture itself, for what the state cannot tell: hover
    // effects and popups.
    pixels: Option<Pixels>,
    // Pictures right after acting, in the same tick.
    immediate: bool,
    // Runs again right before the picture. The window only knows the last
    // pointer position it was told about, so this is how hover is refreshed
    // after the pause that lets animations settle.
    keep: Option<Act>,
}

fn scene(
    name: &'static str,
    act: impl Fn(&AppWindow) + 'static,
    check: impl Fn(&AppWindow) -> Result<(), String> + 'static,
) -> Scene {
    Scene {
        name,
        act: Box::new(act),
        check: Box::new(check),
        pixels: None,
        immediate: false,
        keep: None,
    }
}

/// A scene whose pointer moves have to be the last thing before the picture:
/// hover and popups.
fn scene_now(
    name: &'static str,
    act: impl Fn(&AppWindow) + 'static,
    check: impl Fn(&AppWindow) -> Result<(), String> + 'static,
    pixels: impl Fn(&SharedPixelBuffer<Rgba8Pixel>) -> Result<(), String> + 'static,
) -> Scene {
    Scene {
        pixels: Some(Box::new(pixels)),
        immediate: true,
        ..scene(name, act, check)
    }
}

/// A scene with hover that keeps the pause for animations: the pointer move
/// is repeated right before the picture.
fn scene_hovered(
    name: &'static str,
    hover: impl Fn(&AppWindow) + 'static,
    check: impl Fn(&AppWindow) -> Result<(), String> + 'static,
    pixels: impl Fn(&SharedPixelBuffer<Rgba8Pixel>) -> Result<(), String> + 'static,
) -> Scene {
    let hover = Rc::new(hover);
    let again = hover.clone();
    Scene {
        pixels: Some(Box::new(pixels)),
        keep: Some(Box::new(move |ui| again(ui))),
        ..scene(name, move |ui| hover(ui), check)
    }
}

fn main() {
    // The arguments are the output directory and, optionally, the name of the
    // scene to stop after: `--until 05-reaction-picker`.
    let mut out = PathBuf::from("target/screenshots");
    let mut until = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--until" {
            until = args.next();
        } else {
            out = PathBuf::from(arg);
        }
    }
    std::fs::create_dir_all(&out).expect("create the output directory");

    let ui = spider::build(Box::new(MockBackend::new())).expect("the window to come up");
    ui.show().expect("the window to show");
    ui.window().set_size(window_size(WIDE));

    let started = std::time::Instant::now();
    let scenes = Rc::new(scenes());
    let weak = ui.as_weak();
    let index = Rc::new(Cell::new(0usize));
    let acted = Rc::new(Cell::new(false));
    let timer = slint::Timer::default();
    {
        let (scenes, weak, index, acted, out, until) = (
            scenes.clone(),
            weak.clone(),
            index.clone(),
            acted.clone(),
            out.clone(),
            until.clone(),
        );
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(250),
            move || {
                let Some(ui) = weak.upgrade() else {
                    slint::quit_event_loop().unwrap();
                    return;
                };
                let Some(scene) = scenes.get(index.get()) else {
                    println!(
                        "{} screens rendered to {} in {:.1} s",
                        scenes.len(),
                        out.display(),
                        started.elapsed().as_secs_f32()
                    );
                    slint::quit_event_loop().unwrap();
                    return;
                };
                // One tick for the action and the next one for the check and the
                // picture, so animations settle in between.
                if !acted.get() {
                    (scene.act)(&ui);
                    acted.set(true);
                    if !scene.immediate {
                        return;
                    }
                }
                acted.set(false);
                index.set(index.get() + 1);
                if let Some(keep) = &scene.keep {
                    keep(&ui);
                }
                let shot = ui.window().take_snapshot().expect("snapshot of the window");
                let file = out.join(format!("{}.png", scene.name));
                // The picture goes to disk before it is judged, so that a failed
                // check leaves something to look into.
                save_png(&shot, &file);
                let verdict = (scene.check)(&ui).and_then(|()| match &scene.pixels {
                    Some(pixels) => pixels(&shot),
                    None => Ok(()),
                });
                if let Err(problem) = verdict {
                    // Out through the door, not through a panic: unwinding
                    // through the event loop could leave the window on screen.
                    eprintln!("{}: {problem} (see {})", scene.name, file.display());
                    std::process::exit(1);
                }
                println!("{}: ok", scene.name);
                if until.as_deref() == Some(scene.name) {
                    slint::quit_event_loop().unwrap();
                }
            },
        );
    }
    ui.run().unwrap();
}

fn window_size(size: (f32, f32)) -> WindowSize {
    WindowSize::Logical(LogicalSize::new(size.0, size.1))
}

fn save_png(buffer: &SharedPixelBuffer<Rgba8Pixel>, path: &Path) {
    let file = std::fs::File::create(path).expect("create the screenshot");
    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(file),
        buffer.width(),
        buffer.height(),
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .expect("write the PNG header")
        .write_image_data(buffer.as_bytes())
        .expect("write the PNG pixels");
}

// A rectangle of the picture in logical pixels: x, y, width, height.
type Region = (u32, u32, u32, u32);

/// Counts the pixels of the region that are clearly darker than paper white.
/// Hover effects and popups are outlined boxes on a white log, so a handful of
/// dark pixels means the box is there and none means it is not.
fn dark_pixels(shot: &SharedPixelBuffer<Rgba8Pixel>, region: Region) -> usize {
    let (x0, y0, width, height) = region;
    let ink =
        |pixel: &Rgba8Pixel| u16::from(pixel.r) + u16::from(pixel.g) + u16::from(pixel.b) < 672;
    let (stride, pixels) = (shot.width() as usize, shot.as_slice());
    (y0..y0 + height)
        .flat_map(|y| {
            let start = y as usize * stride + x0 as usize;
            pixels[start..start + width as usize].iter()
        })
        .filter(|pixel| ink(pixel))
        .count()
}

/// A fingerprint of the pixels of the region: the same picture gives the same
/// number, a scrolled one gives another.
fn region_hash(shot: &SharedPixelBuffer<Rgba8Pixel>, region: Region) -> u64 {
    let (x0, y0, width, height) = region;
    let (stride, pixels) = (shot.width() as usize, shot.as_slice());
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for y in y0..y0 + height {
        let start = y as usize * stride + x0 as usize;
        for pixel in &pixels[start..start + width as usize] {
            hash.write(&[pixel.r, pixel.g, pixel.b, pixel.a]);
        }
    }
    hash.finish()
}

fn point(at: (f32, f32)) -> LogicalPosition {
    LogicalPosition::new(at.0, at.1)
}

fn hover(ui: &AppWindow, at: (f32, f32)) {
    ui.window().dispatch_event(WindowEvent::PointerMoved {
        position: point(at),
    });
}

fn click(ui: &AppWindow, at: (f32, f32)) {
    for event in [
        WindowEvent::PointerMoved {
            position: point(at),
        },
        WindowEvent::PointerPressed {
            position: point(at),
            button: PointerEventButton::Left,
        },
        WindowEvent::PointerReleased {
            position: point(at),
            button: PointerEventButton::Left,
        },
    ] {
        ui.window().dispatch_event(event);
    }
}

fn wheel(ui: &AppWindow, at: (f32, f32), delta_y: f32) {
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: point(at),
        delta_x: 0.0,
        delta_y,
    });
}

fn press_escape(ui: &AppWindow) {
    for event in [
        WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        },
        WindowEvent::KeyReleased {
            text: Key::Escape.into(),
        },
    ] {
        ui.window().dispatch_event(event);
    }
}

fn scenes() -> Vec<Scene> {
    vec![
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
        scene("02-sign-in-refused", sign_in("guest@artek.example"), |ui| {
            expect(!data(ui).get_signed_in(), "an outsider got in")?;
            expect(
                data(ui).get_sign_in_error().contains("guest@artek.example"),
                "the error does not name the address",
            )
        }),
        scene("03-channel", sign_in("pavel@artek.example"), |ui| {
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
        // The pointer scenes take the route a user takes to react to the last
        // message: hover it, open the picker from the toolbar, pick an emoji.
        scene_hovered(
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
        ),
        scene_now(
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
        ),
        // A tick later: the picker needs a frame to be laid out before it can
        // be clicked in, the same as for a person.
        scene_now(
            "06-reaction-picked",
            |ui| click(ui, PICKER_FIRST_EMOJI),
            |ui| {
                let (emoji, _) = spider::model::REACTION_PALETTE[0];
                expect(
                    last_message(ui)
                        .reactions
                        .iter()
                        .any(|reaction| reaction.emoji == emoji && reaction.mine),
                    "the picked emoji did not land on the message",
                )
            },
            |shot| {
                expect(
                    dark_pixels(shot, PICKER_AREA) == 0,
                    "the picker stayed open after a pick",
                )
            },
        ),
        scene_hovered(
            "07-pointer-away",
            |ui| hover(ui, HEADER),
            |_ui| Ok(()),
            |shot| {
                expect(
                    dark_pixels(shot, TOOLBAR_EDGE) == 0,
                    "the toolbar outlived the hover",
                )
            },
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
            |ui| {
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
            },
        ),
        // The panel is an overlay over a backdrop that closes it on any click.
        // Clicks on the panel itself must stay there.
        scene(
            "10-profile-stays-open",
            |ui| {
                click(ui, PROFILE_AVATAR);
                click(ui, PROFILE_EMPTY);
            },
            |ui| {
                let data = data(ui);
                expect(
                    data.get_profile_open(),
                    "a click inside the profile closed it",
                )?;
                expect(
                    data.get_profile_member().full_name == "Lena Mironova",
                    "wrong member",
                )?;
                expect(
                    data.get_side_panel() == SidePanel::Thread,
                    "the thread went away",
                )
            },
        ),
        scene("11-escape-closes-profile", press_escape, |ui| {
            let data = data(ui);
            expect(!data.get_profile_open(), "Esc did not close the profile")?;
            expect(
                data.get_side_panel() == SidePanel::Thread,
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
        wheel_scene(Rc::new(Cell::new(0))),
        scene(
            "14-click-outside-closes-profile",
            |ui| click(ui, HEADER),
            |ui| {
                let data = data(ui);
                expect(
                    !data.get_profile_open(),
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
        scene("17-thread-reply", reply_in_thread, |ui| {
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
        }),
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
        scene("21-minimum-size", open_busy_screen(MINIMUM), |ui| {
            expect(data(ui).get_profile_open(), "profile closed")
        }),
        scene("22-qhd", open_busy_screen(QHD), |ui| {
            let data = data(ui);
            expect(
                data.get_side_panel() == SidePanel::Thread,
                "thread panel closed",
            )?;
            expect(data.get_profile_open(), "profile closed")?;
            println!("   window asked for {QHD:?}, got {:?}", ui.window().size());
            Ok(())
        }),
        scene(
            "23-own-profile",
            |ui| show_profile(ui, "pavel"),
            |ui| {
                let me = data(ui).get_profile_member();
                expect(me.is_me, "not the own profile")?;
                expect(me.name == "Pavel", "wrong member")
            },
        ),
        scene(
            "24-signed-out",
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

/// A wheel over the profile must stay there: the chat behind it is not what
/// the user is scrolling. The picture from before the wheel is taken in the
/// act, the one after it a tick later.
fn wheel_scene(log_before: Rc<Cell<u64>>) -> Scene {
    let after = log_before.clone();
    Scene {
        pixels: Some(Box::new(move |shot| {
            expect(
                region_hash(shot, LOG) == after.get(),
                "the wheel over the profile scrolled the chat",
            )
        })),
        ..scene(
            "13-wheel-stays-in-profile",
            move |ui| {
                show_profile(ui, "lena");
                let shot = ui.window().take_snapshot().expect("snapshot of the window");
                log_before.set(region_hash(&shot, LOG));
                wheel(ui, PROFILE_EMPTY, 120.0);
            },
            |_| Ok(()),
        )
    }
}

// What the scenes do. Each one is something a user could do by hand.

fn sign_in(email: &'static str) -> Act {
    Box::new(move |ui| actions(ui).invoke_sign_in(email.into(), WORKSPACE.into()))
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

fn reply_in_thread(ui: &AppWindow) {
    open_chat(ui, "general");
    let root = root_with_reaction(ui, "🎉");
    actions(ui).invoke_show_thread(root.clone());
    actions(ui).invoke_send_message(
        "general".into(),
        root,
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
fn open_busy_screen(size: (f32, f32)) -> Act {
    Box::new(move |ui| {
        ui.window().set_size(window_size(size));
        open_thread(ui, "🎉");
        show_profile(ui, "marina");
    })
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

fn data(ui: &AppWindow) -> AppData<'_> {
    ui.global::<AppData>()
}

fn actions(ui: &AppWindow) -> Actions<'_> {
    ui.global::<Actions>()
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
