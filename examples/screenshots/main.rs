//! Walks the client through its screens with the real femtovg renderer,
//! checks the state after every step and saves a PNG of each screen:
//!
//! ```text
//! cargo run --example screenshots -- [output-dir] [--until 05-reaction-picker] [--from 40-dm-sending]
//! ```
//!
//! The default output directory is `target/screenshots`. `--until` stops
//! after a scene, `--from` starts at one: the scenes before it do not run, so
//! a scene that is to start a run has to set up its own state. Every scene drives
//! the UI through the same `Actions` callbacks, key presses and pointer events
//! a user has, so a failing check means the wiring broke, and a check that
//! passes with a wrong picture means the layout did. The scenes themselves
//! are in `scenes.rs`.

mod scenes;

use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{
    ComponentHandle, LogicalPosition, LogicalSize, Rgba8Pixel, SharedPixelBuffer, SharedString,
    WindowSize,
};

use spider::{AppWindow, MockBackend};

/// The time between two steps of a scene: enough for the hover animations
/// to settle.
const TICK: Duration = Duration::from_millis(250);

/// A pixel whose red, green and blue add up to less than this counts as ink:
/// `#e0e0e0` and darker.
const INK_LIMIT: u16 = 3 * 224;

/// Window sizes the layout is checked at, in logical pixels: a comfortable
/// one, a 1440p screen and the floor.
const WIDE: Point = (1280.0, 800.0);
const QHD: Point = (2560.0, 1440.0);
const MINIMUM: Point = (1024.0, 768.0);

type Point = (f32, f32);

/// A rectangle of the picture in logical pixels: x, y, width, height.
type Region = (u32, u32, u32, u32);

type Act = Box<dyn Fn(&AppWindow)>;
type Check = Box<dyn Fn(&AppWindow) -> Result<(), String>>;
type Pixels = Box<dyn Fn(&SharedPixelBuffer<Rgba8Pixel>) -> Result<(), String>>;

/// When the picture of a scene is taken.
#[derive(Clone, Copy, PartialEq)]
enum Timing {
    /// A tick after acting, once animations have settled.
    Settled,
    /// Right after acting, in the same tick.
    Immediate,
    /// Like `Settled`, with the action repeated right before the picture. The
    /// window only knows the last pointer position it was told about, so this
    /// is how hover survives the pause.
    Repeated,
}

#[derive(PartialEq)]
enum Step {
    /// Run the action of the scene.
    Act,
    /// Take the picture and judge the scene on it.
    Look,
}

struct Scene {
    name: &'static str,
    act: Act,
    check: Check,
    /// Judges the picture itself, for what the state cannot tell: hover
    /// effects and popups.
    pixels: Option<Pixels>,
    timing: Timing,
    /// How long the scene is given to develop before the picture is taken,
    /// on top of the tick the animations get: for what happens on its own,
    /// like a message being read.
    wait: Duration,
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
        timing: Timing::Settled,
        wait: Duration::ZERO,
    }
}

/// The scene, given `millis` to develop before it is looked at.
fn waiting(mut scene: Scene, millis: u64) -> Scene {
    scene.wait = Duration::from_millis(millis);
    scene
}

/// A scene that judges the picture as well as the state.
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

/// One run of all the scenes, moved along by a timer.
struct Run {
    ui: slint::Weak<AppWindow>,
    scenes: Vec<Scene>,
    index: usize,
    step: Step,
    /// When the scene that was acted on is to be looked at.
    ready_at: Instant,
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
            (scene.act)(&ui);
            if scene.timing == Timing::Immediate {
                self.index += 1;
            } else {
                self.step = Step::Look;
                self.ready_at = Instant::now() + scene.wait;
                return;
            }
        } else {
            if Instant::now() < self.ready_at {
                return;
            }
            if scene.timing == Timing::Repeated {
                (scene.act)(&ui);
            }
            self.step = Step::Act;
            self.index += 1;
        }
        look(scene, &ui, &self.out, self.until.as_deref());
    }
}

/// Saves the picture, then judges the scene on it.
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

    let ui = spider::build(Box::new(MockBackend::new())).expect("the window to come up");
    ui.show().expect("the window to show");
    ui.window().set_size(window_size(WIDE));

    let mut run = Run {
        ui: ui.as_weak(),
        scenes: scenes::all(),
        index: from,
        step: Step::Act,
        ready_at: Instant::now(),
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

/// The rows of the region, as slices of the picture.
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

/// Counts the inked pixels of the region. Hover effects and popups are
/// outlined boxes on a white log, so a handful means the box is there and none
/// means it is not.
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

/// Types into whatever has focus, one key press a character.
fn type_text(ui: &AppWindow, text: &str) {
    for c in text.chars() {
        press(ui, c.to_string());
    }
}

/// Presses at `from`, moves to `to` while pressed, and lets go: what makes a
/// selection.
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

/// How many pixels of the region are `color` (`0xRRGGBB`).
fn pixels_of(shot: &SharedPixelBuffer<Rgba8Pixel>, region: Region, color: u32) -> usize {
    let (r, g, b) = ((color >> 16) as u8, (color >> 8) as u8, color as u8);
    let near = |found: u8, wanted: u8| found.abs_diff(wanted) <= COLOR_TOLERANCE;
    rows(shot, region)
        .flatten()
        .filter(|pixel| near(pixel.r, r) && near(pixel.g, g) && near(pixel.b, b))
        .count()
}
