mod scenes;

use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{
    ComponentHandle, LogicalPosition, LogicalSize, Rgba8Pixel, SharedPixelBuffer, SharedString,
    WindowSize,
};

use spider::AppWindow;

pub const PAVEL_EMAIL: &str = "pavel@artek.example";
pub const DEMO_PASSWORD: &str = "spider-demo";

/// Long enough for the hover animations to settle.
const TICK: Duration = Duration::from_millis(250);

/// A sign-in takes its time before the first word of it comes.
const WITHOUT_A_WORD: Duration = Duration::from_millis(1200);

/// A chat that was opened is marked read only a moment later, and the scene
/// is to see it plain.
const QUIET: Duration = Duration::from_millis(500);

/// A pixel whose channels add up to less than this is ink: `#e0e0e0` and darker.
const INK_LIMIT: u16 = 3 * 224;

/// In logical pixels: a comfortable window, a 1440p screen and the floor.
const WIDE: Point = (1280.0, 800.0);
const QHD: Point = (2560.0, 1440.0);
const MINIMUM: Point = (1024.0, 768.0);

type Point = (f32, f32);

/// A rectangle of the picture in logical pixels: x, y, width, height.
type Region = (u32, u32, u32, u32);

type Act = Box<dyn Fn(&AppWindow)>;
type Check = Box<dyn Fn(&AppWindow) -> Result<(), String>>;
type Pixels = Box<dyn Fn(&SharedPixelBuffer<Rgba8Pixel>) -> Result<(), String>>;

#[derive(Clone, Copy, PartialEq)]
enum Timing {
    /// A tick after acting, once animations have settled.
    Settled,
    /// Right after acting, in the same tick.
    Immediate,
    /// Like `Settled`, with the action repeated right before the picture: the window
    /// only knows the last pointer position it was told, so that is how hover survives.
    Repeated,
}

#[derive(PartialEq)]
enum Step {
    Act,
    Look,
}

struct Scene {
    name: &'static str,
    /// The next waits until the UI settled after the one before: a chat the user
    /// clicked is not open the moment they did.
    acts: Vec<Act>,
    check: Check,
    /// Judges the picture itself, for what the state cannot tell: hover
    /// effects and popups.
    pixels: Option<Pixels>,
    timing: Timing,
    /// Something the server does on its own, and how long that is waited for.
    until: Option<(Check, Duration)>,
}

fn scene(
    name: &'static str,
    act: impl Fn(&AppWindow) + 'static,
    check: impl Fn(&AppWindow) -> Result<(), String> + 'static,
) -> Scene {
    Scene {
        name,
        acts: vec![Box::new(act)],
        check: Box::new(check),
        pixels: None,
        timing: Timing::Settled,
        until: None,
    }
}

/// The scene does `next` once the UI settled after what it did before.
fn steps(mut scene: Scene, next: impl Fn(&AppWindow) + 'static) -> Scene {
    scene.acts.push(Box::new(next));
    scene
}

/// Looked at once `until` holds, waited for up to `limit`.
fn once(
    mut scene: Scene,
    limit: Duration,
    until: impl Fn(&AppWindow) -> Result<(), String> + 'static,
) -> Scene {
    scene.until = Some((Box::new(until), limit));
    scene
}

fn scene_shown(
    name: &'static str,
    act: impl Fn(&AppWindow) + 'static,
    check: impl Fn(&AppWindow) -> Result<(), String> + 'static,
    pixels: impl Fn(&SharedPixelBuffer<Rgba8Pixel>) -> Result<(), String> + 'static,
    timing: Timing,
) -> Scene {
    Scene {
        pixels: Some(Box::new(pixels)),
        timing,
        ..scene(name, act, check)
    }
}

struct Run {
    ui: slint::Weak<AppWindow>,
    scenes: Vec<Scene>,
    index: usize,
    step: Step,
    /// Which of the things the scene does comes next.
    acted: usize,
    /// When it did the last of them.
    acted_at: Instant,
    out: PathBuf,
    until: Option<String>,
    started: Instant,
}

impl Run {
    fn tick(&mut self) {
        let Some(ui) = self.ui.upgrade() else {
            slint::quit_event_loop().unwrap();
            return;
        };
        let Some(scene) = self.scenes.get(self.index) else {
            println!(
                "{} screens rendered to {} in {:.1} s",
                self.scenes.len(),
                self.out.display(),
                self.started.elapsed().as_secs_f32()
            );
            slint::quit_event_loop().unwrap();
            return;
        };

        if self.step == Step::Act {
            (scene.acts[self.acted])(&ui);
            self.acted_at = Instant::now();
            if scene.timing == Timing::Immediate {
                self.index += 1;
                self.acted = 0;
            } else {
                self.step = Step::Look;
                return;
            }
        } else {
            let last = self.acted + 1 == scene.acts.len();
            if let Some((until, limit)) = &scene.until
                && last
                && until(&ui).is_err()
                && Instant::now() < self.acted_at + *limit
            {
                return;
            }
            // The picture is of the UI at rest: what the core said since the scene acted
            // has arrived, and it has been quiet since.
            let settled = spider::last_change_at()
                .filter(|heard| *heard >= self.acted_at)
                .map_or(self.acted_at + WITHOUT_A_WORD, |heard| heard + QUIET);
            if Instant::now() < settled {
                return;
            }
            if !last {
                self.step = Step::Act;
                self.acted += 1;
                return;
            }
            if scene.timing == Timing::Repeated {
                (scene.acts[0])(&ui);
            }
            self.step = Step::Act;
            self.index += 1;
            self.acted = 0;
        }
        look(scene, &ui, &self.out, self.until.as_deref());
    }
}

fn look(scene: &Scene, ui: &AppWindow, out: &Path, until: Option<&str>) {
    let shot = ui.window().take_snapshot().expect("snapshot of the window");
    let file = out.join(format!("{}.png", scene.name));
    // The picture goes to disk before it is judged, so that a failed check
    // leaves something to look into.
    save_png(&shot, &file);
    let verdict = (scene.check)(ui).and_then(|()| match &scene.pixels {
        Some(pixels) => pixels(&shot),
        None => Ok(()),
    });
    if let Err(problem) = verdict {
        // Out through the door, not through a panic: unwinding through the
        // event loop could leave the window on screen.
        eprintln!("{}: {problem} (see {})", scene.name, file.display());
        std::process::exit(1);
    }
    println!("{}: ok", scene.name);
    if until == Some(scene.name) {
        slint::quit_event_loop().unwrap();
    }
}

fn main() {
    let (out, until, from) = arguments();
    std::fs::create_dir_all(&out).expect("create the output directory");

    let server = stand_up();
    let data = tempfile::tempdir().expect("a folder of its own for the client");
    let ui = spider::build(spider::Options {
        server: format!("http://{server}"),
        data_dir: data.path().to_path_buf(),
        ..spider::Options::default()
    })
    .expect("the window to come up");
    // The folder outlives the window, which outlives the core.
    std::mem::forget(data);
    ui.show().expect("the window to show");
    ui.window().set_size(window_size(WIDE));

    let mut run = Run {
        ui: ui.as_weak(),
        scenes: scenes::all(),
        index: from,
        step: Step::Act,
        acted: 0,
        acted_at: Instant::now(),
        out,
        until,
        started: Instant::now(),
    };
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, TICK, move || {
        // A panic inside the event loop would leave the window on screen.
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run.tick())).is_err() {
            std::process::exit(1);
        }
    });
    ui.run().unwrap();
}

/// The output directory, and optionally the scenes to stop after and to
/// start at.
fn arguments() -> (PathBuf, Option<String>, usize) {
    let mut out = PathBuf::from("target/screenshots");
    let mut until = None;
    let mut from = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--until" {
            until = args.next();
        } else if arg == "--from" {
            from = args.next();
        } else {
            out = PathBuf::from(arg);
        }
    }
    let from = from.map_or(0, |name| {
        scenes::all()
            .iter()
            .position(|scene| scene.name == name)
            .unwrap_or_else(|| panic!("no scene named {name}"))
    });
    (out, until, from)
}

static SERVER: std::sync::OnceLock<spider_server::App> = std::sync::OnceLock::new();

/// A server in this process, on a thread of its own; where it listens.
fn stand_up() -> std::net::SocketAddr {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime for the server");
    let (server, app, _holds) = runtime.block_on(async {
        spider_harness::start_in_background(spider_server::Config::default())
            .await
            .expect("the server starts")
    });
    let _ = SERVER.set(app);
    // It serves for as long as the tool lives.
    std::thread::spawn(move || runtime.block_on(std::future::pending::<()>()));
    server
}

const HELD_FOR: Duration = Duration::from_millis(1500);

/// What is sent from now on stays on its way for `HELD_FOR`: this is how "on its
/// way" gets its picture.
pub fn hold_server() {
    let app = SERVER.get().expect("the server is up");
    std::thread::spawn(move || {
        app.with_world(|_world| std::thread::sleep(HELD_FOR));
    });
}

/// The core asks for everything anew, from a snapshot.
pub fn resync(member: &str) {
    let app = SERVER.get().expect("the server is up");
    app.resync_required(member);
}

/// More than a page comes in the chat, one message after another from Lena.
pub fn flood(channel: &str, lines: usize) {
    let app = SERVER.get().expect("the server is up");
    app.with_world(|world| {
        for number in 1..=lines {
            world
                .answer(
                    "lena",
                    channel,
                    "",
                    format!("Line {number} of what came meanwhile"),
                )
                .expect("posted");
        }
    });
}

/// More than a page of replies comes in the thread hanging on `root`, one reply
/// after another from Lena.
pub fn flood_replies(channel: &str, root: &str, lines: usize) {
    let app = SERVER.get().expect("the server is up");
    app.with_world(|world| {
        for number in 1..=lines {
            world
                .answer(
                    "lena",
                    channel,
                    root,
                    format!("Reply {number} of what came meanwhile"),
                )
                .expect("posted");
        }
    });
}

/// Taken out of the chat behind the client's back: what they send there is not taken.
pub fn take_out_of(chat: &str, member: &str) {
    let app = SERVER.get().expect("the server is up");
    app.with_world(|world| {
        for chat in world.conversations.iter_mut().filter(|one| one.id == chat) {
            chat.member_ids.retain(|one| one != member);
        }
    });
}

/// Back in the chat behind the client's back: what they send there is taken
/// again. Being in it already, they are not put in twice.
pub fn put_back_in(chat: &str, member: &str) {
    let app = SERVER.get().expect("the server is up");
    app.with_world(|world| {
        for chat in world.conversations.iter_mut().filter(|one| one.id == chat) {
            if !chat.member_ids.iter().any(|one| one == member) {
                chat.member_ids.push(member.to_owned());
            }
        }
    });
}

fn window_size(size: Point) -> WindowSize {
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

fn rows(
    shot: &SharedPixelBuffer<Rgba8Pixel>,
    region: Region,
) -> impl Iterator<Item = &[Rgba8Pixel]> {
    let (x0, y0, width, height) = region;
    (y0..y0 + height).map(move |y| {
        let start = y as usize * shot.width() as usize + x0 as usize;
        &shot.as_slice()[start..start + width as usize]
    })
}

/// Hover effects and popups are outlined boxes on a white chat, so a handful
/// means the box is there and none means it is not.
fn dark_pixels(shot: &SharedPixelBuffer<Rgba8Pixel>, region: Region) -> usize {
    rows(shot, region)
        .flatten()
        .filter(|pixel| u16::from(pixel.r) + u16::from(pixel.g) + u16::from(pixel.b) < INK_LIMIT)
        .count()
}

/// A fingerprint of the pixels of the region: the same picture gives the same
/// number, a scrolled one gives another.
fn region_hash(shot: &SharedPixelBuffer<Rgba8Pixel>, region: Region) -> u64 {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for pixel in rows(shot, region).flatten() {
        hash.write(&[pixel.r, pixel.g, pixel.b, pixel.a]);
    }
    hash.finish()
}

fn point(at: Point) -> LogicalPosition {
    LogicalPosition::new(at.0, at.1)
}

fn hover(ui: &AppWindow, at: Point) {
    ui.window().dispatch_event(WindowEvent::PointerMoved {
        position: point(at),
    });
}

fn click(ui: &AppWindow, at: Point) {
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

fn wheel(ui: &AppWindow, at: Point, delta_y: f32) {
    ui.window().dispatch_event(WindowEvent::PointerScrolled {
        position: point(at),
        delta_x: 0.0,
        delta_y,
    });
}

/// Presses and releases a key; `text` is what the platform reports for it.
fn press(ui: &AppWindow, text: impl Into<SharedString>) {
    let text = text.into();
    for event in [
        WindowEvent::KeyPressed { text: text.clone() },
        WindowEvent::KeyReleased { text },
    ] {
        ui.window().dispatch_event(event);
    }
}

fn press_escape(ui: &AppWindow) {
    press(ui, Key::Escape);
}

fn type_text(ui: &AppWindow, text: &str) {
    for c in text.chars() {
        press(ui, c.to_string());
    }
}

fn drag(ui: &AppWindow, from: Point, to: Point) {
    for event in [
        WindowEvent::PointerMoved {
            position: point(from),
        },
        WindowEvent::PointerPressed {
            position: point(from),
            button: PointerEventButton::Left,
        },
        WindowEvent::PointerMoved {
            position: point(to),
        },
        WindowEvent::PointerReleased {
            position: point(to),
            button: PointerEventButton::Left,
        },
    ] {
        ui.window().dispatch_event(event);
    }
}

/// A color channel this far from the one looked for still counts as it.
const COLOR_TOLERANCE: u8 = 3;
/// The same for the stroke of an icon: thinner than a pixel, so its pixels
/// are blends with the background. This admits the ones that are mostly the color.
const STROKE_TOLERANCE: u8 = 64;

/// `color` is `0xRRGGBB`.
fn pixels_of(shot: &SharedPixelBuffer<Rgba8Pixel>, region: Region, color: u32) -> usize {
    let (r, g, b) = ((color >> 16) as u8, (color >> 8) as u8, color as u8);
    let near = |found: u8, wanted: u8| found.abs_diff(wanted) <= COLOR_TOLERANCE;
    rows(shot, region)
        .flatten()
        .filter(|pixel| near(pixel.r, r) && near(pixel.g, g) && near(pixel.b, b))
        .count()
}

/// The middle of what is drawn in `color` inside `region`: `None` when
/// nothing of the color is there.
fn ink_center(shot: &SharedPixelBuffer<Rgba8Pixel>, region: Region, color: u32) -> Option<Point> {
    let (left0, top0, _, _) = region;
    let (r, g, b) = ((color >> 16) as u8, (color >> 8) as u8, color as u8);
    let near = |found: u8, wanted: u8| found.abs_diff(wanted) <= STROKE_TOLERANCE;
    let mut left = u32::MAX;
    let mut right = 0;
    let mut top = u32::MAX;
    let mut bottom = 0;
    for (dy, row) in rows(shot, region).enumerate() {
        for (dx, pixel) in row.iter().enumerate() {
            if near(pixel.r, r) && near(pixel.g, g) && near(pixel.b, b) {
                left = left.min(left0 + dx as u32);
                right = right.max(left0 + dx as u32);
                top = top.min(top0 + dy as u32);
                bottom = bottom.max(top0 + dy as u32);
            }
        }
    }
    (right >= left && bottom >= top)
        .then(|| ((left + right) as f32 / 2.0, (top + bottom) as f32 / 2.0))
}
