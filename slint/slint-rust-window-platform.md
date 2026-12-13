---
name: slint-rust-window-platform
description: Справочник Slint по окну и платформе из Rust — slint::Window, trait Platform/WindowAdapter, WindowEvent, ввод (мышь/клавиатура, Key, Keys), accessibility, курсоры, DataTransfer, нативные меню, SystemTrayIcon.
metadata:
  type: reference
---

# Slint: окно, платформа, ввод и системная интеграция (Rust)

**Что здесь**: `slint::Window`, трейты `Platform`/`WindowAdapter`/`WindowAdapterInternal`, события (`WindowEvent`, `MouseEvent`, `KeyEvent`, `Key`, `Keys`), accessibility, курсоры, `DataTransfer`, нативные меню, system tray.
**Когда читать**: пишешь свой бэкенд (headless, тесты, embedded), шлёшь события в окно, работаешь с позицией/размером окна, сочетаниями клавиш, tray, нативным меню. См. [slint-rust-api](slint-rust-api.md), [slint-rust-graphics](slint-rust-graphics.md), [slint-window-layouts](slint-window-layouts.md), [slint-platforms](slint-platforms.md).
Снимок: master `c841fb4` (2026-12-05), 1.20.0-dev; внутренние пути — `i_slint_core` (публично — `slint::…`, `slint::platform::…`).

## LogicalPosition / PhysicalPosition / WindowPosition / размеры

Логические пиксели — до scale factor, физические — после.

```rust
pub struct LogicalPosition { pub x: f32, pub y: f32 }       // const fn new(x, y)
pub struct PhysicalPosition { pub x: i32, pub y: i32 }      // const fn new(x, y)
pub struct LogicalSize { pub width: f32, pub height: f32 }  // const fn new(w, h)
pub struct PhysicalSize { pub width: u32, pub height: u32 } // const fn new(w, h)
```

Конверсии (симметрично для позиций и размеров): `from_physical(…, scale_factor: f32)` / `to_physical(scale_factor)` у логических; `from_logical(…, scale_factor)` / `to_logical(scale_factor)` у физических.

```rust
pub enum WindowPosition { Physical(PhysicalPosition), Logical(LogicalPosition) } // From от обоих
impl WindowPosition { pub fn to_physical(&self, scale_factor: f32) -> PhysicalPosition }
pub enum WindowSize { Physical(PhysicalSize), Logical(LogicalSize) }
impl WindowSize {
    pub fn to_physical(&self, scale_factor: f32) -> PhysicalSize
    pub fn to_logical(&self, scale_factor: f32) -> LogicalSize
}
```

Источник: internal/core/api.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## slint::Window — публичный тип окна

`pub struct Window(pub(crate) WindowInner)`, repr(transparent); из компонента — `ComponentHandle::window()`; создание — только авторами бэкендов (внутри `Rc::new_cyclic`).

```rust
impl Window {
    pub fn new(window_adapter_weak: alloc::rc::Weak<dyn WindowAdapter>) -> Self;
    pub fn show(&self) -> Result<(), PlatformError>;
    pub fn hide(&self) -> Result<(), PlatformError>;
    pub fn set_rendering_notifier(&self,
        callback: impl FnMut(RenderingState, &GraphicsAPI) + 'static)
        -> Result<(), SetRenderingNotifierError>;
    pub fn on_close_requested(&self, callback: impl FnMut() -> CloseRequestResponse + 'static);
    pub fn request_redraw(&self);
    pub fn scale_factor(&self) -> f32;
    pub fn position(&self) -> PhysicalPosition;  // с рамкой; default, если бэкенд не знает
    pub fn set_position(&self, position: impl Into<WindowPosition>); // Wayland может не уметь
    pub fn size(&self) -> PhysicalSize;          // без рамки
    pub fn set_size(&self, size: impl Into<WindowSize>);
    pub fn is_fullscreen(&self) -> bool;  pub fn set_fullscreen(&self, fullscreen: bool);
    pub fn is_maximized(&self) -> bool;   pub fn set_maximized(&self, maximized: bool);
    pub fn is_minimized(&self) -> bool;   pub fn set_minimized(&self, minimized: bool);
    pub fn dispatch_event(&self, event: crate::platform::WindowEvent); // паникует при ошибке
    #[deprecated(note = "use `dispatch_event_with_result` instead")]
    pub fn try_dispatch_event(&self, event: WindowEvent) -> Result<(), PlatformError>;
    pub fn dispatch_event_with_result(&self, event: WindowEvent)
        -> Result<WindowEventDispatchResult, PlatformError>;
    pub fn has_active_animations(&self) -> bool;
    pub fn is_visible(&self) -> bool;  // false даже после show(), если окно свернули
    #[cfg(feature = "raw-window-handle-06")]
    pub fn window_handle(&self) -> WindowHandle; // доступен после 1-й итерации loop после show()
    #[cfg(feature = "std")]
    pub fn take_snapshot(&self) -> Result<SharedPixelBuffer<Rgba8Pixel>, PlatformError>; // медленно
}
```

Пример из doc-комментария `Window::new`:

```rust
use std::rc::Rc;
use slint::platform::{WindowAdapter, Renderer};
use slint::{Window, PhysicalSize};
struct MyWindowAdapter { window: Window /*, ...*/ }
impl WindowAdapter for MyWindowAdapter {
   fn window(&self) -> &Window { &self.window }
   fn size(&self) -> PhysicalSize { unimplemented!() }
   fn renderer(&self) -> &dyn Renderer { unimplemented!() }
}
fn create_window_adapter() -> Rc<dyn WindowAdapter> {
   Rc::<MyWindowAdapter>::new_cyclic(|weak| {
      MyWindowAdapter { window: Window::new(weak.clone()) /*, ...*/ }
   })
}
```

Заголовок/иконка: у `Window` нет сеттеров. Title бэкенд читает в `WindowAdapter::update_window_properties` (`WindowProperties::title()`); иконка — свойство элемента `Window` в .slint (геттера в `WindowProperties` нет).

- `CloseRequestResponse`: `HideWindow = 0` (default) / `KeepWindowShown = 1` — возврат колбэка `on_close_requested`; `KeepWindowShown` отклоняет закрытие.
- `RenderingState`: `RenderingSetup`, `BeforeRendering`, `AfterRendering`, `RenderingTeardown`. `SetRenderingNotifierError`: `Unsupported`, `AlreadySet`.
- `GraphicsAPI<'a>` (non_exhaustive, Clone): `NativeOpenGL { get_proc_address: &dyn Fn(&CStr) -> *const c_void }`; `WebGL { canvas_element_id: &str, context_type: &str }`; unstable — `WGPU29 { instance, device, queue }` (feature `unstable-wgpu-29`), `WGPU30 { … }` (feature `unstable-wgpu-30`). При OpenGL контекст текущий — сохранять/восстанавливать состояние GL.
- `WindowHandle` (feature `raw-window-handle-06`): persistent-хэндл, `Clone`, реализует `raw_window_handle_06::HasWindowHandle` + `HasDisplayHandle`.
- `pub fn set_xdg_app_id(app_id: impl Into<SharedString>) -> Result<(), PlatformError>` — только Wayland/X11 (xdg), до показа окна.

Источник: internal/core/api.rs, internal/core/platform.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## trait Platform и set_platform

```rust
pub trait Platform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError>; // required
    fn run_event_loop(&self) -> Result<(), PlatformError> { Err(PlatformError::NoEventLoopProvider) }
    #[doc(hidden)] fn process_events(&self, _timeout: Option<core::time::Duration>,
        _: crate::InternalToken) -> Result<core::ops::ControlFlow<()>, PlatformError>;
    // timeout None = ждать; ZERO = peek pending; Continue = loop жив, Break = завершён
    #[doc(hidden)] fn bind_context(&self, _ctx: crate::SlintContextWeak, _: crate::InternalToken) {}
    #[deprecated(note = "i-slint-core takes care of closing behavior…")]
    fn set_event_loop_quit_on_last_window_closed(&self, quit_on_last_window_closed: bool);
    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> { None }
    fn duration_since_start(&self) -> core::time::Duration; // std: default через Instant; no_std: обязателен
    fn click_interval(&self) -> core::time::Duration { /* default 500ms */ }
    fn cursor_flash_cycle(&self) -> core::time::Duration { /* default 1000ms; 0 = без мигания */ }
    fn set_clipboard_text(&self, _text: &str, _clipboard: Clipboard) {}
    fn clipboard_text(&self, _clipboard: Clipboard) -> Option<String> { None }
    fn debug_log(&self, _arguments: core::fmt::Arguments) { /* stderr / console.log */ }
    fn open_url(&self, _url: &str) -> Result<(), PlatformError> { /* default Err(Unsupported) */ }
    #[cfg(target_os = "android")] #[doc(hidden)]
    fn long_press_interval(&self, _: crate::InternalToken) -> core::time::Duration; // default 500ms
}
```

```rust
#[repr(u8)] #[non_exhaustive] pub enum Clipboard {
    DefaultClipboard = 0,   // default; Ctrl+C/V; secondary на X11
    SelectionClipboard = 1, // primary на X11; нет copy-on-select — ничего не делать
}
pub trait EventLoopProxy: Send + Sync {
    fn quit_event_loop(&self) -> Result<(), crate::api::EventLoopError>;
    fn invoke_from_event_loop(&self, event: Box<dyn FnOnce() + Send>) -> Result<(), crate::api::EventLoopError>;
}
```

Без прокси (`None`) `slint::invoke_from_event_loop()` / `slint::quit_event_loop()` паникуют; они нужны для `spawn_local` и live_preview.

```rust
pub fn set_platform(platform: Box<dyn Platform + 'static>) -> Result<(), SetPlatformError>;
pub enum SetPlatformError { AlreadySet }  // non_exhaustive
pub fn update_timers_and_animations();    // в начале каждой итерации своего event loop
pub fn duration_until_next_timer_update() -> Option<core::time::Duration>;
// до сна; анимации не учитывает — спать только если Window::has_active_animations() == false
```

Минимальная платформа (doctest из platform.rs):

```rust
use i_slint_core::platform::*;
struct DummyBackend;
impl Platform for DummyBackend {
    fn create_window_adapter(&self) -> Result<std::rc::Rc<dyn WindowAdapter>, PlatformError> {
        Err(PlatformError::Other("not implemented".into()))
    }
    fn duration_since_start(&self) -> core::time::Duration { core::time::Duration::from_millis(100) }
}
i_slint_core::platform::set_platform(Box::new(DummyBackend{}));
```

Для тестов: `i_slint_backend_testing::init_no_event_loop()`, `i_slint_backend_testing::get_mocked_time()`. Готовый минимальный `WindowAdapter` — `slint::platform::software_renderer::MinimalSoftwareWindow`.

```rust
#[non_exhaustive]
pub enum PlatformError {
    NoPlatform,          // не выбран backend-* фича или не звали set_platform
    NoEventLoopProvider,
    SetPlatformError(crate::platform::SetPlatformError),
    Unsupported,
    Other(String),
    OtherError(Box<dyn core::error::Error + Send + Sync>),
}
impl From<String> for PlatformError; impl From<&str> for PlatformError;
#[non_exhaustive]
pub enum EventLoopError { EventLoopTerminated, NoEventLoopProvider }
// возвращают invoke_from_event_loop() / quit_event_loop() / Weak::upgrade_in_event_loop()
```

Источник: internal/core/platform.rs, internal/core/api.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## WindowEvent — события от бэкенда к Slint

Бэкенд переводит события ОС в `WindowEvent` и доставляет через `Window::dispatch_event_with_result()`. Все position — логические пиксели от левого верхнего угла окна. `#[non_exhaustive]`, `Send + Sync`.

```rust
pub enum WindowEvent {
    PointerPressed  { position: LogicalPosition, button: PointerEventButton },
    PointerReleased { position: LogicalPosition, button: PointerEventButton },
    PointerMoved    { position: LogicalPosition },
    PointerScrolled { position: LogicalPosition, delta_x: f32, delta_y: f32 },
    PointerExited,   // всегда Accepted
    KeyPressed       { text: SharedString },
    KeyPressRepeated { text: SharedString },
    KeyReleased      { text: SharedString },
    ScaleFactorChanged { scale_factor: f32 },  // слать и сразу после создания окна
    Resized          { size: LogicalSize },    // обязателен: ставит width/height корневого Window
    CloseRequested,   // вызовет on_close_requested(), затем скроет окно по результату
    WindowActiveChanged(bool),                 // true = окно получило фокус
    #[doc(hidden)] Internal(InternalEventBox), // не публичный API; через WindowEvent::internal()
}
impl WindowEvent { pub fn position(&self) -> Option<LogicalPosition>; }
```

Пример отправки клавиши (doc-комментарий Key):

```rust
use slint::platform::{WindowEvent, Key};
fn send_tab_pressed(window: &slint::Window) {
    window.dispatch_event(WindowEvent::KeyPressed { text: Key::Tab.into() });
}
```

`pub enum WindowEventDispatchResult { Accepted, Rejected }` — `Rejected`, например, при отказе `close-requested`; `PointerExited`/`ScaleFactorChanged`/`Resized`/`WindowActiveChanged` — всегда Accepted.

**Активность окна (проект Spider, Slint 1.19.1, 2026-12-12).** В языке `.slint` свойства «окно активно» нет — проверено поиском по языку. `WindowActiveChanged` — событие на границе `platform` (бэкенд шлёт его ядру); как узнать активность из Rust-кода обычного приложения на winit — не исследовалось. Решение в Spider без активности окна: «читаю» = конец журнала на экране (`follow-tail` обёртки прокрутки, `Actions.set-reading` при смене чата и при уходе от конца) — см. «Практика: журнал сообщений» в [slint-builtins](slint-builtins.md).

`#[doc(hidden)] pub enum InternalEvent` (не публичный API): `Mouse(BackendMouseEvent)`, `Key(InternalKeyEvent)`, `Touch { id: i32, position: LogicalPoint, phase: TouchPhase, event_time: Option<Instant>, history: TouchHistory }`; обёртка `WindowEvent::internal(event)`, ящик — `InternalEventBox` (repr(transparent)).

Источник: internal/core/platform.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## trait WindowAdapter — контракт бэкенда окна

Двусторонний мост Slint ↔ оконная система: события ОС → `WindowEvent` → `dispatch_event_with_result()`; запросы Slint → переопределяемые методы. Адаптер обязан хранить рендерер (`SoftwareRenderer`, `FemtoVGRenderer`, …) и свой `Window`.

```rust
pub trait WindowAdapter {
    fn window(&self) -> &Window;                            // required
    fn set_visible(&self, _visible: bool) -> Result<(), PlatformError> { Ok(()) }
    fn position(&self) -> Option<PhysicalPosition> { None } // с рамкой
    fn set_position(&self, _position: WindowPosition) {}
    fn set_size(&self, _size: WindowSize) {}  // при фактическом изменении — WindowEvent::Resized
    fn size(&self) -> PhysicalSize;                            // required
    fn request_redraw(&self) {}  // асинхронно; не читать Slint-свойства внутри; троттлить до vsync
    fn renderer(&self) -> &dyn Renderer;  // required; Renderer — внутренний trait, не имплементировать
    fn update_window_properties(&self, _properties: WindowProperties<'_>) {}
    // вызывается до set_visible(true) и повторно при изменении запрошенных свойств
    #[doc(hidden)] fn internal(&self, _: crate::InternalToken) -> Option<&dyn WindowAdapterInternal> { None }
    #[cfg(feature = "raw-window-handle-06")]
    fn window_handle_06(&self) -> Result<raw_window_handle_06::WindowHandle<'_>, raw_window_handle_06::HandleError>;
    #[cfg(feature = "raw-window-handle-06")]
    fn display_handle_06(&self) -> Result<raw_window_handle_06::DisplayHandle<'_>, raw_window_handle_06::HandleError>;
    // дефолт двух последних: Err(HandleError::NotSupported)
}
```

### WindowProperties (аргумент update_window_properties)

```rust
impl WindowProperties<'_> {
    pub fn title(&self) -> SharedString;
    pub fn background(&self) -> crate::Brush;
    pub fn layout_constraints(&self) -> LayoutConstraints;
    #[deprecated(note = "Please use `is_fullscreen` instead")] pub fn fullscreen(&self) -> bool;
    pub fn is_fullscreen(&self) -> bool;
    pub fn is_maximized(&self) -> bool;
    pub fn is_minimized(&self) -> bool;
}
#[non_exhaustive]
pub struct LayoutConstraints {
    pub min: Option<LogicalSize>, pub max: Option<LogicalSize>, pub preferred: LogicalSize,
}
```

### WindowAdapterInternal (#[doc(hidden)], реализуют бэкенды Slint)

`pub trait WindowAdapterInternal: core::any::Any`, все методы с дефолтами:
`register_item_tree(ItemTreeRefPin)`; `unregister_item_tree(ItemTreeRef, &mut dyn Iterator<Item = Pin<ItemRef>>)` (освободить GPU-ресурсы); `create_child_window_adapter(WindowKind) -> Option<Rc<dyn WindowAdapter>>` (None → popup внутри окна); `set_mouse_cursor(MouseCursorInner) -> MouseCursorHandling` (default `Platform`); `input_method_request(InputMethodRequest)`; `handle_focus_change(Option<ItemRc>, Option<ItemRc>)`; `supports_native_menu_bar() -> bool` (false); `setup_menubar(vtable::VRc<MenuVTable>)`; `supports_application_menu_roles() -> bool` (false); `show_native_popup_menu(VRc<MenuVTable>, LogicalPosition) -> bool` (false); `bring_to_front() -> Result<(), PlatformError>`; `safe_area_inset() -> PhysicalEdges` (физ. px, вырезы/бары); `start_drag(&DragRequest) -> bool` (true = нативный DnD взят; завершение — `WindowInner::report_drag_finished`, неудача — `start_in_window_drag`); `start_window_move()`; `window_handle_06_rc`/`display_handle_06_rc` (feature `std` + `raw-window-handle-06`).

`pub enum WindowKind { ToolTip, Popup, Menu }` + `is_popup(self) -> bool` (всегда true).
`#[doc(hidden)] pub struct DragRequest`: `data() -> &DataTransfer`, `allowed_actions() -> AllowedDragActions`, `drag_image() -> &Image`, `drag_image_offset() -> euclid::default::Vector2D<i32>`.

```rust
#[non_exhaustive]
pub enum InputMethodRequest { Enable(InputMethodProperties), Update(InputMethodProperties), Disable }
#[non_exhaustive] #[derive(Clone, Default, Debug)]
pub struct InputMethodProperties {
    pub text: SharedString,             // без pre-edit
    pub cursor_position: usize,         // байты в text
    pub anchor_position: Option<usize>, pub preedit_text: SharedString, pub preedit_offset: usize,
    pub cursor_rect_origin: LogicalPosition, pub cursor_rect_size: LogicalSize,
    pub anchor_point: LogicalPosition, pub input_type: InputType,
    pub input_method_hints: InputMethodHints, pub single_line: bool,
    pub clip_rect: Option<LogicalRect>,
}
```

Popup-типы: `pub enum PopupWindowLocation { TopLevel(Rc<dyn WindowAdapter>), ChildWindow(LogicalPoint) }`; `pub struct PopupWindow { pub popup_id: NonZeroU32, pub location: PopupWindowLocation, pub component: ItemTreeRc, pub close_policy: PopupClosePolicy, pub parent_item: ItemWeak, pub window_kind: WindowKind }`.

Источник: internal/core/window.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## Ввод: MouseEvent и связанные

```rust
pub enum MouseEvent {
    Pressed  { position: LogicalPoint, button: PointerEventButton, click_count: u8, touch_finger_id: i32,
               event_time: Option<crate::animations::Instant> },
    Released { position: LogicalPoint, button: PointerEventButton, click_count: u8, touch_finger_id: i32,
               event_time: Option<crate::animations::Instant> },
    Moved    { position: LogicalPoint, touch_finger_id: i32, event_time: Option<crate::animations::Instant>,
               history: TouchHistory },
    Wheel    { position: LogicalPoint, delta_x: Coord, delta_y: Coord, phase: TouchPhase },
    DragMove { event: DropEvent, allowed: AllowedDragActions }, // ignored = item не берёт drag
    Drop     { event: DropEvent, allowed: AllowedDragActions },
    PinchGesture    { position: LogicalPoint, delta: f32, phase: TouchPhase }, // масштаб
    RotationGesture { position: LogicalPoint, delta: f32, phase: TouchPhase }, // градусы, + = по часовой
    Exit,
}
impl MouseEvent {
    pub fn touch_finger_id(&self) -> i32;   // 0 = мышь
    pub fn is_from_touch(&self) -> bool;
    pub fn position(&self) -> Option<LogicalPoint>;
    pub fn translate(&mut self, vec: LogicalVector);
    pub fn transform(&mut self, transform: ItemTransform);
}
pub struct TouchHistory { pub history: Vec<(LogicalPoint, crate::animations::Instant)> }
```

Бэкенд-версия `pub enum BackendMouseEvent` (repr(C,u8), Copy) — те же варианты без `event_time`/`history`: `Pressed{position,button,click_count,touch_finger_id}`, `Released{…}`, `Moved{position,touch_finger_id}`, `Wheel{position,delta_x:Coord,delta_y:Coord,phase}`, `PinchGesture{position,delta:f32,phase}`, `RotationGesture{position,delta:f32,phase}`, `Exit`. DnD: `pub enum BackendDragEvent { Move{event: DropEvent, allowed: AllowedDragActions}, Drop{…}, Leave }` — через `WindowInner::process_drag_event`.

```rust
pub enum TouchPhase { Started, Moved, Ended, Cancelled }  // Cancelled также для колеса
pub enum InputEventResult { EventAccepted, EventIgnored /*default*/, GrabMouse, StartDrag }
pub enum InputEventFilterResult { ForwardEvent /*default*/, ForwardAndIgnore, ForwardAndInterceptGrab,
    Intercept, DelayForwarding(u64) /* мс; только Press; как Flickable */, ForwardAndObserve }
```

### PointerEventButton, KeyboardModifiers, KeyEvent (публичные, re-export из slint)

```rust
#[non_exhaustive]
pub enum PointerEventButton { Other, Left, Right, Middle, Back, Forward }
#[non_exhaustive] pub struct KeyboardModifiers {
    pub alt: bool,
    pub control: bool, // на macOS это Command (⌘)
    pub shift: bool,
    pub meta: bool,    // на macOS Control, на Windows клавиша Windows
}
#[non_exhaustive] pub struct KeyEvent {  // аргумент key-колбэков FocusScope
    pub text: SharedString,
    pub modifiers: KeyboardModifiers,
    pub repeat: bool,                    // true у авто-повтора press; false у release
}
#[non_exhaustive] pub enum FocusReason {
    Programmatic, TabNavigation, PointerClick, PopupActivation, WindowActivation,
}
```

### KeyEventType / InternalKeyEvent / шорткаты

```rust
pub enum KeyEventType { KeyPressed /*default*/, KeyReleased, UpdateComposition, CommitComposition }
pub struct InternalKeyEvent {
    pub key_event: KeyEvent,
    pub event_type: KeyEventType,
    #[cfg(target_os = "windows")] pub text_without_modifiers: SharedString, // AltGr vs Ctrl+Alt
    pub replacement_range: Option<core::ops::Range<i32>>,  // композиции IME
    pub preedit_text: SharedString,
    pub preedit_selection: Option<core::ops::Range<i32>>,
    pub cursor_position: Option<i32>,
    pub anchor_position: Option<i32>,
}
impl InternalKeyEvent {
    pub fn shortcut(&self) -> Option<StandardShortcut>;
    pub fn text_shortcut(&self) -> Option<TextShortcut>;
}
pub enum StandardShortcut { Copy, Cut, Paste, SelectAll, Find, Save, Print, Undo, Redo, Refresh }
// Ctrl+C/X/V (не wasm), Ctrl+A/F/S/P/R, Ctrl+Z=Undo; Redo: Windows Ctrl+Y, иначе Ctrl+Shift+Z
pub enum TextShortcut {
    Move(TextCursorDirection),
    DeleteForward,           // Delete
    DeleteBackward,          // Backspace
    DeleteWordForward, DeleteWordBackward, // Ctrl+Arrows (macOS: Alt) / Ctrl+Backspace
    DeleteToStartOfLine,
}
pub enum KeyEventResult { EventAccepted, EventIgnored /*default*/ }
pub enum FocusEventResult { FocusAccepted, FocusIgnored /*default*/ }
pub enum FocusEvent { FocusIn(FocusReason), FocusOut(FocusReason) }
pub const DEFAULT_CLICK_INTERVAL: core::time::Duration = Duration::from_millis(500);
```

Источник: internal/core/input.rs, internal/common/enums.rs, internal/common/builtin_structs.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## Перечисление Key — полный список клавиш

`slint::platform::Key` (`i_slint_core::input::key_codes::Key`), `#[non_exhaustive]`, `Copy`; генерируется макросом `for_each_keys!` из internal/common/key_codes.rs (коды — Apple CORPCHAR.TXT, имена — W3C uievents-key / MDN keyCode). Конверсии: `From<Key> for char`, `From<Key> for SharedString`.

```rust
use slint::platform::{WindowEvent, Key};
window.dispatch_event(WindowEvent::KeyPressed { text: Key::Tab.into() });
```

Управление и модификаторы (левые: `Shift` `Control` `Alt` `Meta`; правые: `ShiftR` `ControlR` `MetaR`):

| Key | Код | | Key | Код | | Key | Код |
|---|---|---|---|---|---|---|---|
| `Backspace` | U+0008 | | `Shift` | U+0010 | | `MetaR` | U+0018 |
| `Tab` | U+0009 | | `Control` | U+0011 | | `Space` | U+0020 |
| `Return` | U+000A | | `Alt` | U+0012 | | `ShiftR` | U+0015 |
| `Escape` | U+001B | | `AltGr` | U+0013 | | `ControlR` | U+0016 |
| `Backtab` | U+0019 | | `CapsLock` | U+0014 | | `Meta` | U+0017 |
| `Delete` | U+007F | | | | | | |

Навигация и функции:

| Key | Код | | Key | Код | | Key | Код |
|---|---|---|---|---|---|---|---|
| `UpArrow` | U+F700 | | `LeftArrow` | U+F702 | | `Home` | U+F729 |
| `DownArrow` | U+F701 | | `RightArrow` | U+F703 | | `End` | U+F72B |
| `F1`…`F11` | U+F704…U+F70E | | `Insert` | U+F727 | | `PageUp` | U+F72C |
| `F12` | U+F70F | | `PageDown` | U+F72D | | `ScrollLock` | U+F72F |
| `F13` | U+F710 | | `Pause` | U+F730 | | `Stop` | U+F734 |
| `F14` | U+F711 | | `SysReq` | U+F731 | | `Menu` | U+F735 |
| `F15`…`F24` | U+F712…U+F71B | | `Back` | U+F748 | | | |

Буквы: `A`–`Z` (коды `'a'`…`'z'`). Цифры (Shifted — раскладко-зависимый shifted-вариант, для `@keys` даёт `Shift?`): `Digit0`=`'0'`→CloseParen, `Digit1`=`'1'`→Exclamation, `Digit2`=`'2'`→At, `Digit3`=`'3'`→Hash, `Digit4`=`'4'`→Dollar, `Digit5`=`'5'`→Percent, `Digit6`=`'6'`→Circumflex, `Digit7`=`'7'`→Ampersand, `Digit8`=`'8'`→Asterisk, `Digit9`=`'9'`→OpenParen.

Символы (Key = несдвинутый; Shifted = shifted-имя):

| Key | Shifted | | Key | Shifted | | Key | Shifted |
|---|---|---|---|---|---|---|---|
| `Circumflex` | Digit6 | | `Ampersand` | Digit7 | | `Colon` | Semicolon |
| `Exclamation` | Digit1 | | `Underscore` | HyphenMinus | | `Semicolon` | Colon |
| `DoubleQuote` | Quote | | `OpenParen` | Digit9 | | `LessThan` | Comma |
| `Hash` | Digit3 | | `CloseParen` | Digit0 | | `Equals` | Plus |
| `Dollar` | Digit4 | | `Asterisk` | Digit8 | | `GreaterThan` | Period |
| `Percent` | Digit5 | | `Plus` | Equals | | `QuestionMark` | Slash |
| `At` | Digit2 | | `Pipe` | BackSlash | | `Comma` | LessThan |
| `HyphenMinus` | Underscore | | `Tilde` | BackQuote | | `Period` | GreaterThan |
| `OpenCurlyBracket` | OpenBracket | | `BackQuote` | Tilde | | `Slash` | QuestionMark |
| `CloseCurlyBracket` | CloseBracket | | `OpenBracket` | OpenCurlyBracket | | `BackSlash` | Pipe |
| `Quote` | DoubleQuote | | `CloseBracket` | CloseCurlyBracket | | | |

Также в key_codes.rs (не публичный enum, используется `Keys`): `pub enum ShiftBehavior { LocalizedShiftable { shifted_hint: &'static str }, Unshiftable }`; `pub fn lookup_key_name(name: &str) -> Option<(char, ShiftBehavior)>`.

Источник: internal/common/key_codes.rs, internal/core/input.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## Keys — сочетания клавиш (@keys)

`slint::Keys` — Rust-представление примитива `keys` Slint (в .slint — макрос `@keys(...)`); `Clone, Eq, PartialEq, Default`, repr(C).

```rust
use slint::Keys;
let save = Keys::from_parts(["Control", "S"])?;
let undo = Keys::from_parts(["Control", "Shift?", "Z"])?;
let f5 = Keys::from_parts(["F5"])?;
let zoom_in = Keys::from_parts(["Control", "Plus"])?;
let euro = Keys::from_parts(["Control", "€"])?;
let empty = Keys::from_parts([])?;  // same as Keys::default()
```

Формат parts (case-sensitive, как `@keys`; не тримятся): модификаторы `Control` `Alt` `Shift` `Meta`; необязательные `Shift?` `Alt?`; ровно один ключ — именованный (`Return`, `Tab`, `F1`, `Plus`, `Space`, `A`–`Z`, …) либо строковый литерал — одиночный lowercase-кластер графем (`"€"`). `" "`, `"\t"`, `"\n"` — литеральные `Space`/`Tab`/`Return`. Раскладко-зависимые клавиши (`Digit0`–`Digit9`, `Plus`, `Comma`, …) получают `Shift?` автоматически. Только одиночный шорткат.

```rust
impl Keys {
    pub fn from_parts<'a>(parts: impl IntoIterator<Item = &'a str>) -> Result<Self, KeysParseError>;
    pub fn to_parts(&self) -> impl Iterator<Item = &str>;  // round-trip: from_parts(to_parts(k)) == k
}
impl Display for Keys { /* натуральный для ОС вид: @keys(Meta+Control+A) →
   macOS "⌃⌘A", Windows "Win+Ctrl+A", Linux "Super+Ctrl+A"; best-effort, не стабильно */ }
impl Debug for Keys { /* вид, принимаемый @keys: `Meta+Control+Alt?+Shift?+"a"` */ }
```

`pub struct KeysParseError` — opaque; причины (Display): нет ключа (только модификаторы), >1 ключа, >1 кластера графем, не lowercase, конфликт модификаторов (`Shift` + `Shift?`). Внутр. `KeysInner { key: SharedString /* lowercase */, modifiers: KeyboardModifiers, ignore_shift: bool, ignore_alt: bool }` — semver-exempt, для нативных меню бэкендов (`Keys::from_pub`). `Keys::matches(&KeyEvent) -> bool` — pub(crate). `pub fn make_keys(key: SharedString, modifiers: KeyboardModifiers, ignore_shift: bool, ignore_alt: bool) -> Keys` — реэкспорт в private_unstable_api.

Источник: internal/core/input.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## Accessibility

Feature `accessibility-text` включает submodule `accesskit_tree` (accesskit).

```rust
#[repr(u32)] pub enum AccessibleStringProperty {  // имена accessible-*-свойств (kebab-case)
    Checkable, Checked, DelegateFocus, Description, Enabled, Expandable, Expanded, Id,
    ItemCount, ItemIndex, ItemSelectable, ItemSelected, Label, LiveRegion, Orientation,
    PlaceholderText, ReadOnly, Value, ValueMaximum, ValueMinimum, ValueStep,
}
#[repr(u32)] pub enum AccessibilityAction {  // зеркала accessible-action-* колбэков
    Default, Decrement, Increment, Expand,
    ReplaceSelectedText(SharedString),  // сейчас не используется
    SetValue(SharedString),
    SetSelectionOffsets(i32, i32),      // UTF-8 offsets: anchor, focus
}
bitflags! { pub struct SupportedAccessibilityAction: u32 {
    const Default = 1; const Decrement = 1 << 1; const Increment = 1 << 2; const Expand = 1 << 3;
    const ReplaceSelectedText = 1 << 4; const SetValue = 1 << 5; const SetSelectionOffsets = 1 << 6; } }
```

Функции: `accessible_descendents(root_item: &ItemRc) -> impl Iterator<Item = ItemRc>`; `accessible_focus_delegate_position(&ItemRc) -> Option<usize>` (делегат `accessible-delegate-focus`, учитывает `accessible-item-index`); `nearest_accessible_item(ItemRc) -> ItemRc`; `find_text_input(&ItemRc) -> Option<VRcMapped<ItemTreeVTable, TextInput>>`; `find_exposed_text_input(&ItemRc) -> Option<(ItemRc, VRcMapped<…>)>`; `find_text_input_with_rc(&ItemRc) -> Option<(ItemRc, VRcMapped<…>)>`.

Источник: internal/core/accessibility.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## Курсоры мыши

`MouseCursorInner` — внутренний тип для `WindowAdapterInternal::set_mouse_cursor` (не публичный API); публичное подмножество .slint — `MouseCursor`/`BuiltInMouseCursor`.

```rust
#[non_exhaustive]
pub enum MouseCursorInner {
    BuiltIn(BuiltInMouseCursor),
    CustomMouseCursor { image: crate::graphics::Image, hotspot_x: i32, hotspot_y: i32 }, // клампятся
} // Default = BuiltIn(BuiltInMouseCursor::Default)
#[non_exhaustive]
pub enum MouseCursorHandling {  // возврат set_mouse_cursor
    Platform,  // default: курсор показывает оконная система
    Render { image: crate::graphics::Image, hotspot_x: i32, hotspot_y: i32 },
    // рендерер рисует картинку в последней позиции PointerMoved
}
impl MouseCursorHandling {
    pub fn render_with_default_image(cursor: &MouseCursorInner,
        default_image: impl FnOnce() -> crate::graphics::Image) -> Self;
}
pub fn scaled_hotspot(hotspot: i32, source_size: u32, rendered_size: u32) -> u32;
```

`BuiltInMouseCursor` (non_exhaustive; CSS-подмножество, MDN): `Default`, `None`, `Help`, `Pointer`, `Progress`, `Wait`, `Crosshair`, `Text`, `Alias`, `Copy`, `Move`, `NoDrop`, `NotAllowed`, `Grab`, `Grabbing`, `ColResize`, `RowResize`, `NResize`, `EResize`, `SResize`, `WResize`, `NeResize`, `NwResize`, `SeResize`, `SwResize`, `EwResize`, `NsResize`, `NeswResize`, `NwseResize`.

Источник: internal/core/cursor.rs, internal/common/enums.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## DataTransfer — данные drag-and-drop и буфера обмена

`slint::DataTransfer` — типо-индексированный перенос данных внутри приложения и между приложениями. `Clone` — клоны шарят данные (дёшево); `Default` — пустой; `From<SharedString>`, `From<Image>`.

```rust
let message = "Hello, world!";
let data = DataTransfer::from(message.to_shared_string());
assert_eq!(data.plain_text().unwrap(), message);
```

```rust
impl DataTransfer {
    pub fn set_image(&mut self, image: Image) -> &mut Self;      // перезапись; Image::default() очищает
    pub fn set_plain_text(&mut self, plain_text: SharedString) -> &mut Self; // "" очищает
    #[cfg(feature = "std")]
    pub fn set_file_paths<I>(&mut self, file_paths: I) -> &mut Self
        where I: IntoIterator, I::Item: AsRef<std::path::Path>;
    pub fn has_image(&self) -> bool;
    pub fn has_plain_text(&self) -> bool;
    #[cfg(feature = "std")] pub fn has_file_paths(&self) -> bool;
    pub fn is_empty(&self) -> bool;
    pub fn set_user_data(&mut self, value: Rc<dyn Any>) -> &mut Self; // intra-app, без сериализации
    pub fn plain_text(&self) -> Result<SharedString, DataTransferError>; // может I/O
    pub fn image(&self) -> Result<Image, DataTransferError>;             // может I/O
    #[cfg(feature = "std")]
    pub fn file_paths(&self) -> Result<impl Iterator<Item = &std::path::Path> + '_, DataTransferError>;
    pub fn user_data(&self) -> Option<Rc<dyn Any>>;
}
#[non_exhaustive]
pub enum DataTransferError { TypeNotFound }
```

`user_data` — одно кастомное in-memory значение без MIME-диспетчеризации (несколько — свой enum). Поддержаны plain text, image, file paths (локальные пути; платформы переносят их как URL или path lists); API расширяется (tracking issue slint#1967). `PartialEq` — best-effort (true для некогда клонированного без изменений).

```rust
#[non_exhaustive] pub struct DropEvent {  // аргумент колбэков DropArea
    pub data: DataTransfer,
    pub position: LogicalPosition,        // локальные координаты DropArea
    pub proposed_action: DragAction,      // из модификаторов, clamped к allowed
}
#[non_exhaustive] pub enum DragAction { None, Copy, Move, Link }  // None = drag отклонён
pub struct AllowedDragActions { pub copy: bool, pub move_: bool, pub link: bool }
impl AllowedDragActions { pub fn any(self) -> bool }
```

Источник: internal/core/data_transfer.rs, internal/common/builtin_structs.rs, internal/core/items/drag_n_drop.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## Нативные меню

Интерфейс нативного menubar/context-menu — vtable `MenuVTable` (элементы `MenuBar`/`ContextMenu` .slint; поддержка бэкендом — `WindowAdapterInternal::supports_native_menu_bar` / `setup_menubar` / `show_native_popup_menu`):

```rust
#[vtable::vtable] #[repr(C)]
pub struct MenuVTable {
    sub_menu: extern "C" fn(VRef<MenuVTable>, Option<&MenuEntry>, &mut SharedVector<MenuEntry>),
    activate: extern "C" fn(VRef<MenuVTable>, &MenuEntry),
    visible: extern "C" fn(VRef<MenuVTable>) -> bool,
    drop_in_place: extern "C" fn(VRefMut<MenuVTable>) -> Layout,
    dealloc: extern "C" fn(&MenuVTable, ptr: *mut u8, layout: Layout),
}
```

`MenuEntry` (builtin struct): `title: SharedString`, `icon: Image`, `id: SharedString` (opaque), `enabled: bool`, `checkable: bool`, `checked: bool`, `has_sub_menu: bool`, `is_separator: bool`, `shortcut: Keys`, `role: MenuItemRole`.

`MenuItemRole` (non_exhaustive): `None`, `About`, `Preferences` (Command+, macOS), `Quit` (Command+Q), `Services`, `Hide`, `HideOthers`, `ShowAll` — последние четыре это «application menu roles» macOS; `MenuItemRole::is_application_menu_role(self) -> bool`; бэкенд без их поддержки такие пункты скрывает.

Элемент `MenuItem`: свойства `title: Property<SharedString>`, `activated: Callback<VoidArg>`, `enabled: Property<bool>`, `checkable: Property<bool>`, `checked: Property<bool>`, `icon: Property<Image>`, `shortcut: Property<Keys>`, `role: Property<MenuItemRole>`. Активация checkable-пункта тогглит `checked` и зовёт `activated`.

`MenuFromItemTree` — реализация `Menu` поверх дерева элементов: `pub fn new(item_tree: ItemTreeRc) -> Self`; `pub fn new_with_condition_and_visible(item_tree: ItemTreeRc, condition: impl Fn() -> bool + 'static, visible: impl Fn() -> bool + 'static) -> Self`. Строит теневое дерево записей (separator — title равен `MENU_SEPARATOR_PLACEHOLDER_TITLE`; двойные/крайние сепараторы убираются), следит через PropertyTracker.

Источник: internal/core/menus.rs, internal/common/enums.rs, internal/common/builtin_structs.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

## SystemTrayIcon (system tray)

Нативный элемент `SystemTrayIcon` (бэкенды: `ksni` — Linux/BSD, AppKit `NSStatusBar`/`NSStatusItem` — macOS, `Shell_NotifyIconW` — Windows; cargo feature `system-tray`). Со стороны Rust свойства элемента:

```rust
pub struct SystemTrayIcon {  // #[pin] SlintElement
    pub icon: Property<Image>,
    pub tooltip: Property<SharedString>,
    pub title: Property<SharedString>,   // macOS
    pub visible: Property<bool>,
    pub color_scheme: Property<ColorScheme>,
    pub clicked: Callback<VoidArg>,
    pub cached_rendering_data: CachedRenderingData,
}
impl SystemTrayIcon {
    pub fn set_menu(self: Pin<&Self>, self_rc: &ItemRc, menu_vrc: vtable::VRc<MenuVTable>);
    // зовёт генерированный код (builtin SetupSystemTrayIcon); изменения свойств внутри
    // меню-дерева автоматически перестраивают платформенное меню
    pub fn set_color_scheme(self: Pin<&Self>, scheme: ColorScheme);
}
```

Хэндл платформенного tray (для бэкендов):

```rust
pub struct Params<'a> {
    pub icon: &'a Image, pub tooltip: &'a str, pub title: &'a str,
    pub visible: bool, pub menu: TrayMenu<'a>,
}
pub type TrayMenu<'a> = Option<(vtable::VRef<'a, MenuVTable>, &'a mut alloc::vec::Vec<MenuEntry>)>;
pub struct SystemTrayIconHandle(/* платформенный tray; Drop удаляет иконку */);
impl SystemTrayIconHandle {
    pub fn new(params: Params, self_weak: crate::item_tree::ItemWeak, context: &crate::SlintContext)
        -> Result<Self, Error>;  // создаёт и показывает иконку
    pub fn rebuild_menu(&self, menu: vtable::VRef<'_, MenuVTable>, entries_out: &mut Vec<MenuEntry>);
    pub fn set_visible(&self, visible: bool);
    pub fn set_icon(&self, icon: &Image);
    pub fn set_tooltip(&self, tooltip: &str);
    pub fn set_title(&self, title: &str);
}
pub enum Error {  // derive(Debug, Display)
    Rgba8,        // не удалось получить rgba8-буфер иконки
    PlatformError(crate::platform::PlatformError),
    EventLoopError(crate::api::EventLoopError),
    Unsupported,  // нет `system-tray` фичи или платформа не поддерживается
}
```

Источник: internal/core/items/system_tray.rs
rustdoc: https://docs.slint.dev/latest/docs/rust/slint/


## Синтетический ввод и снимки окна на практике (1.19.1, winit)

Проверено в `examples/screenshots/` проекта spider — без настоящей мыши и клавиатуры.

- `window.dispatch_event(WindowEvent::PointerMoved { position })`, `PointerPressed { position, button: PointerEventButton::Left }`, `PointerReleased { .. }`. Координаты логические: `LogicalPosition::new(x, y)`, тип не дженерик. Клик — `Moved`, `Pressed`, `Released` в одной точке: доходит до `TouchArea`, `clicked` срабатывает. `dispatch_event_with_result` возвращает `Ok(Accepted | Rejected)`.
- Клавиши: `KeyPressed` / `KeyReleased { text }`; Enter — `Key::Return`, синонима `Enter` нет.
- Hover с `animate` виден только после длительности анимации: снимок делайте тиком позже либо повторите `PointerMoved` прямо перед снимком.
- Только что показанный `PopupWindow.show()` нельзя кликнуть в том же тике — нужна рамка; клик в следующем тике работает.
- `Window::take_snapshot()` рендерит окно вне экрана и **включает попапы**. Вызывать из `Timer`, а не из `set_rendering_notifier` (там паника «RefCell already borrowed»). У `SharedPixelBuffer<Rgba8Pixel>` есть `as_slice()`, поля пикселя — `r`, `g`, `b`, `a` (тип `rgb::Rgba<u8>`).
- `slint::quit_event_loop()` из `Timer` закрывает окно сам: `run()` возвращается через миллисекунды, ввод не нужен. При провале проверки внутри цикла событий — `std::process::exit(1)`, а не `panic!`.
- Настоящий `CursorMoved` бэкенд буферизует и досылает в `about_to_wait` (`buffer_mouse_move` / `flush_pending_mouse_move` в `i-slint-backend-winit`); `dispatch_event` идёт напрямую.
- Колесо: `WindowEvent::PointerScrolled { position, delta_x, delta_y }` (логические пиксели; бэкенд winit переводит `LineDelta` по 60 px за строку). Событие обходит только элементы, геометрия которых содержит точку: до журнала за оверлеем оно доходит, лишь когда тот лежит под этой точкой. Положительный `delta_y` прокручивает к началу (`new_pos = content_pos + delta`). Проверено сценой `13-wheel-stays-in-profile` в spider: снимок до колеса берётся в действии сцены, снимок после — тиком позже, сравнивается хеш области журнала (`region_hash`). Про проваливание событий сквозь оверлей — в [slint-window-layouts](slint-window-layouts.md).
- Состояние, которое меняется само (сообщение принято сервером, прочитано, пришёл ответ), проверяется выжиданием: движок инструмента держит сцену `wait` миллисекунд (`waiting(scene, millis)` в spider) и делает снимок на первом тике после срока. Таймер инструмента (250 мс) и опрос бэкенда приложением (500 мс) не синхронизированы, поэтому срок ставится с запасом не меньше периода каждого. В spider: «отправлено, печатает» смотрят на 2,25 с после отправки (окно 0,5–2,5 с), «прочитано» — на 3,25 с, «пришёл ответ» — на 4,75 с.
- Тонкий окрашенный значок (`Image` с `colorize`, SVG с ходом 2 из 24 при размере 14 px) не даёт ни одного пикселя точного цвета — весь растушёван, и `pixels_of` с допуском 3 видит ноль. Значок 18 px даёт достаточно точных пикселей; иначе считайте чернила (`dark_pixels`), а не цвет.
- `expect` внутри `check`-замыкания сцены — та же паника в цикле событий: окно остаётся на экране, процесс не выходит. В spider тик инструмента обёрнут в `catch_unwind` с выходом через `process::exit(1)`, а проверки, которым есть чем упасть, возвращают `Result`.
- `--from <сцена>` начинает набор с середины, чтобы не гонять всё окно ради одной сцены; годится только для сцен, которые сами готовят себе состояние (в spider — с 39-й).
- Снимки разных прогонов нельзя сравнивать целиком: часы у сообщений, «N minutes ago» и локальное время профиля зависят от минуты запуска. В spider сравнение идёт с фильтром колонок (`target/tools/unexplained.ps1`: сайдбар, правый край, метки времени в шапках строк), остаток изучается вручную.

Порядок обхода элементов при hit-testing — в [slint-window-layouts](slint-window-layouts.md).

Источник: `i-slint-core-1.19.1/api.rs`, `window.rs`, `items/input_items.rs`; `i-slint-backend-winit-1.19.1/lib.rs`, `event_loop.rs`; прогоны в проекте spider.

## Источники

- internal/core/platform.rs — Platform, set_platform, Clipboard, EventLoopProxy, WindowEvent, WindowEventDispatchResult, InternalEvent
- internal/core/api.rs — Window и все методы, позиции/размеры, CloseRequestResponse, RenderingState/GraphicsAPI, WindowHandle, PlatformError, EventLoopError, set_xdg_app_id
- internal/core/window.rs — WindowAdapter, WindowAdapterInternal, DragRequest, InputMethodRequest/Properties, LayoutConstraints, WindowProperties, WindowKind, PopupWindow
- internal/core/input.rs — MouseEvent и связанные, KeyEventType, InternalKeyEvent, шорткаты, Keys/KeysParseError, DEFAULT_CLICK_INTERVAL
- internal/common/key_codes.rs — полный список клавиш (for_each_keys!), ShiftBehavior, lookup_key_name
- internal/common/enums.rs — PointerEventButton, FocusReason, BuiltInMouseCursor, DragAction, MenuItemRole
- internal/common/builtin_structs.rs — KeyboardModifiers, KeyEvent, DropEvent, MenuEntry
- internal/core/accessibility.rs — AccessibleStringProperty, AccessibilityAction, SupportedAccessibilityAction
- internal/core/cursor.rs — MouseCursorInner, MouseCursorHandling, scaled_hotspot
- internal/core/data_transfer.rs — DataTransfer, DataTransferError
- internal/core/items/drag_n_drop.rs — AllowedDragActions
- internal/core/menus.rs — MenuVTable, MenuFromItemTree, MenuItem
- internal/core/items/system_tray.rs — SystemTrayIcon, SystemTrayIconHandle, Params, TrayMenu, Error
