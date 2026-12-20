---
name: slint-rust-api
description: Справочник по Rust API крейта slint 1.20 — Cargo-фичи, макрос slint!, type mappings, ComponentHandle/Global/Weak, event loop и потоки; читать при написании любого Rust-кода со Slint.
metadata:
  type: reference
---

**Что здесь:** полный конспект публичного Rust API крейта `slint` (ветка master, коммит c841fb4, в разработке 1.20.0): все Cargo-фичи и бэкенды, макрос `slint!` и `include_modules!`, соответствие типов .slint ↔ Rust, сгенерированный код компонентов и глобов (`get_/set_/on_/invoke_`, `global`, `as_weak`), владение (`Weak`/`StrongHandle`), event loop и потоки (`run_event_loop`, `invoke_from_event_loop`, `spawn_local`), ошибки, `slint::docs`, обзор `slint::platform` и unstable-модулей.
**Когда читать:** перед написанием/правкой любого Rust-файла проекта «spider», использующего Slint. Смежное: [slint-rust-data](slint-rust-data.md) (Property, Timer, SharedString, модели), [slint-rust-graphics](slint-rust-graphics.md) (Image/Color/Brush), [slint-rust-window-platform](slint-rust-window-platform.md) (Window, Platform, события), [slint-rust-setup](slint-rust-setup.md) (Cargo/build.rs/slint-build), [slint-lang-core](slint-lang-core.md), [slint-lang-concepts](slint-lang-concepts.md).

# Крейт slint: подключение

```toml
[package]
build = "build.rs"
edition = "2021"

[dependencies]
slint = "1.19.0"

[build-dependencies]
slint-build = "1.19.0"
```

Крейт `slint` — `#![no_std]` по умолчанию + `extern crate alloc`; `std` включается фичей. Для unstable-фич рекомендуется tilde-requirement: `slint = { version = "~1.20", features = ["unstable-wgpu-30"] }`.

Обязательное требование: фича `compat-1-18` должна быть включена, иначе `compile_error!` («The feature `compat-1-18` must be enabled to ensure forward compatibility»). Она в default-наборе через `compat-1-2`.

Три способа включить `.slint`-код в Rust:
1. Инлайн в макросе [`slint!`](#макрос-slint).
2. Внешние файлы, компилируемые `build.rs` через крейт `slint-build` + [`include_modules!`](#макрос-include_modules).
3. Динамическая загрузка в рантайме через API крейта `slint-interpreter`.

`build.rs`:
```rust
fn main() {
    slint_build::compile("ui/hello.slint").unwrap();
}
```
`main.rs`:
```rust,ignore
slint::include_modules!();
fn main() {
    HelloWorld::new().unwrap().run().unwrap();
}
```

Источник: api/rs/slint/lib.rs, api/rs/slint/README.md, api/rs/slint/Cargo.toml. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Cargo-фичи крейта slint

Default-набор: `default = ["std", "backend-default", "renderer-femtovg", "renderer-software", "accessibility", "compat-1-2", "system-tray"]`.

## Compat-фичи (обязательные/версионные)

| Фича | Включает | Примечание |
| --- | --- | --- |
| `compat-1-18` | `[]` | Обязательна (compile_error без неё); гарантирует forward-совместимость с 1.18 |
| `compat-1-2` | `compat-1-18`, `i-slint-backend-linuxkms?/libseat`, `.../libinput` | В default |
| `compat-1-0` | `compat-1-2`, `renderer-software` | |

## Базовые фичи

| Фича | Что делает / включает |
| --- | --- |
| `std` | `i-slint-core/std`, `i-slint-renderer-software?/std` — Rust standard library |
| `gettext` | `i-slint-core/gettext-rs`; `@tr(...)` → `dgettext` с именем крейта как доменом; translations включаются макросом `init_translations!` |
| `libm` | Эмуляция float-арифметики через `libm` (для MCU без FPU) |
| `log` | `debug()` в .slint использует `log::debug!()` вместо `println!()` |
| `serde` | `Serialize`/`Deserialize` для базовых типов (`SharedString`, `SharedVector`) |
| `software-renderer-systemfonts` | Deprecated, alias на `renderer-software` |
| `software-renderer-path` | Рендеринг Path-элементов софтверным рендерером; неявно включается `std`, можно без `std` |
| `unsafe-single-threaded` | Замена `thread_local` статиками без Send/Sync-безопасности для `no_std`. **Safety:** только один поток вызывает Slint API |
| `accessibility` | Экспозиция дерева UI в OS accessibility API (screen readers); в default |
| `system-tray` | Элемент `SystemTrayIcon`; на Linux/BSD тянет `ksni`; в default — чтобы убрать зависимость, выключите default features и включите нужное без `system-tray` (сохранив обязательный `compat-1-2`) |
| `raw-window-handle-06` | `Window::window_handle()`, реализует `HasWindowHandle`/`HasDisplayHandle` (raw-window-handle 0.6) |
| `image-default-formats` | Доп. форматы изображений в `Image::load_from_path` и `@image-url`: AVIF, BMP, DDS, Farbfeld, GIF, HDR, ICO, JPEG, EXR, PNG, PNM, QOI, TGA, TIFF, WebP. Без неё — только PNG и JPEG. На web не влияет (браузер декодирует сам) |
| `image-pixel-format-rgb565` | `Image::from_rgb565`; софтверный рендерер рисует без конверсии, если target тоже RGB565 |
| `image-pixel-format-gray8` | `Image::from_gray8` — 8-битный grayscale |
| `live-preview` | Перезагрузка .slint-файлов при изменении на диске; требует env `SLINT_LIVE_PREVIEW` при компиляции. Только для разработки: `SLINT_LIVE_PREVIEW=1 cargo build --features slint/live-preview` |
| `mcp` | Встроенный MCP-сервер (Streamable HTTP); активируется env `SLINT_MCP_PORT` в рантайме; dev-фича, не для production. Включает `std` |
| `system-testing` | Управление приложением из system testing tool; env `SLINT_TEST_SERVER` в рантайме; dev/testing-фича. Включает `std` |

## Backends

Slint нужен бэкенд-посредник с OS. По умолчанию — Winit + FemtoVG. Разные бэкенды: выключите default features и включите нужный. Можно вообще без бэкенда — свой `platform::set_platform()`. Выбор в рантайме — env `SLINT_BACKEND`.

| Фича | Что включает |
| --- | --- |
| `backend-default` | Платформозависимый бэкенд+рендерер (в default) |
| `backend-qt` | Qt для windowing + рендеринга; даёт стиль `native`; требует установленный Qt 5.15+ |
| `backend-winit` | winit: Windows, macOS, web, X11 и Wayland (Unix) |
| `backend-winit-x11` | Только X11 |
| `backend-winit-wayland` | Только Wayland |
| `backend-linuxkms` | KMS + Vulkan/EGL на Linux, fullscreen без windowing system; с `compat-1-2` тянет libseat/libinput, с `compat-1-18` — минимальный набор |
| `backend-linuxkms-libseat` | libseat: GPU/ввод без root |
| `backend-linuxkms-libinput` | libinput: mouse/touch/keyboard |
| `backend-linuxkms-noseat` | Deprecated → `backend-linuxkms-libinput` |
| `backend-linuxkms-libdlmclient` | libdlmclient: DRM lease по имени из AGL drm-lease-manager; включает бэкенд сам |
| `backend-android-activity-06` | Крейт `android-activity` (native activity, aa-06) |
| `backend-android-activity-05` | Deprecated, предыдущая версия android-activity; взаимоисключаема с -06 |

Deprecated-алиасы рендереров: `renderer-winit-femtovg`→`renderer-femtovg`, `renderer-winit-skia`→`renderer-skia`, `renderer-winit-skia-opengl`→`renderer-skia-opengl`, `renderer-winit-skia-vulkan`→`renderer-skia-vulkan`, `renderer-winit-software`→`renderer-software`.

## Renderers

Если включён winit-бэкенд — нужен рендерер; `renderer-femtovg` — дефолтный.

| Фича | Что делает |
| --- | --- |
| `renderer-femtovg` | Рендер через FemtoVG (OpenGL) |
| `renderer-femtovg-wgpu` | FemtoVG поверх WGPU |
| `renderer-skia` | Skia (на iOS — Metal) |
| `renderer-skia-opengl` | Skia всегда с OpenGL (не поддерживается на iOS) |
| `renderer-skia-vulkan` | Skia предпочитает Vulkan |
| `renderer-skia-software` | Только CPU-путь Skia, без GPU |
| `renderer-software` | Софтверный рендерер (в default) |
| `renderer-vello` | Vello на WGPU; экспериментальный, никогда не выбирается автоматически; выбор: `SLINT_BACKEND=winit-vello`, `SLINT_BACKEND=linuxkms-vello` или `BackendSelector::renderer_name()` |

## Unstable-фичи

Не подпадают под Slint API stability guarantees; suffix — мажорная версия стороннего крейта; в будущих минорных релизах могут измениться/удалиться (обычно заменяются фичей с бампнутым suffix). Использовать с `~1.20`.

| Фича | Что включает |
| --- | --- |
| `unstable-wgpu-29` | WGPU 29.x API: `i-slint-core/unstable-wgpu-29`, `dep:wgpu-29` |
| `unstable-wgpu-30` | WGPU 30.x API: `i-slint-core/unstable-wgpu-30`, `dep:wgpu-30` |
| `unstable-winit-030` | winit 0.30.x API в winit-бэкенде; тянет `backend-winit`; модуль `slint::winit_030` |
| `unstable-libinput-09` | libinput API в LinuxKMS-бэкенде |
| `unstable-fontique-013` | fontique API (регистрация шрифтов в рантайме); модуль `slint::fontique_013` |

Источник: api/rs/slint/Cargo.toml ([features]). rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Выбор бэкенда/рендерера в рантайме: SLINT_BACKEND

```
SLINT_BACKEND=Qt              # Qt backend
SLINT_BACKEND=winit           # winit backend
SLINT_BACKEND=winit-femtovg   # winit + FemtoVG
SLINT_BACKEND=winit-skia      # winit + skia
SLINT_BACKEND=winit-software  # winit + software renderer
```
Если выбранный бэкенд недоступен — используется default. Также `BackendSelector` (реэкспортируется из `i_slint_backend_selector::api::*`): `BackendSelector::new().backend_name("winit".into()).select()?`, `.require_wgpu_30(...)`, `.renderer_name()`, `.with_winit_event_loop_builder()`, `.with_winit_window_attributes_hook()`.

Источник: api/rs/slint/Cargo.toml, api/rs/slint/lib.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Макрос slint!

`slint::slint!{...}` (реэкспорт `slint_macros::slint`) — Slint-разметка инлайн в Rust. Именованные экспортированные компоненты становятся доступными для инстанцирования в месте вызова макроса.

```rust,no_run
slint::slint!{
    #[edition = "1.20"]
    export component HelloWorld inherits Window {
        Text {
            text: "hello world";
            color: green;
        }
    }
}
fn main() {
    HelloWorld::new().unwrap().run().unwrap();
}
```

## Атрибуты в начале тела макроса

| Атрибут | Значение |
| --- | --- |
| `#[edition = "1.20"]` | Задаёт [edition] языка Slint. Без атрибута behavior-changes изданий НЕ применяются, макрос выдаёт warning (review changes, затем добавить `#[edition = "..."]`) |
| `#[include_path = "path"]` | Добавляет путь в `include_paths` компилятора |
| `#[library_path(name) = "path"]` | Маппит имя библиотеки на путь (`library_paths`) |
| `#[style = "style-name"]` | Задаёт стиль |

## Пути

При Rust 1.88+ пути `@image-url` и импорта `.slint`-файлов отсчитываются от `.rs`-файла, содержащего макрос. Для совместимости со старыми Rust файлы дополнительно ищутся в manifest-каталоге (`CARGO_MANIFEST_DIR`). Перекомпиляция срабатывает при изменении любого загруженного внешнего файла.

## Ограничения (из-за Rust-токенайзера)

- Строковая интерполяция `\{...}` — недоступна (Rust парсит тело как Rust-строки).
- Цветовые литералы, начинающиеся с `#0b` (напр. `#0bf707`) — Rust видит binary-литерал.
- Цвета вида `#<digits>e<не-hex-цифра>…` (напр. `#10ea4c`) — Rust пытается парсить float с экспонентой.
- Обходные пути: переписать литерал (`rgb(11, 247, 7)`) или вынести код в `.slint`-файл и компилировать через `slint-build`.

`export component` в `main.rs` — просто объявить `export component Name inherits Window {...}` внутри макроса; сгенерированный struct появляется в месте вызова. Компоненты, наследующие `Window` или `Dialog`, маппятся в Rust-структуры с именем компонента.

Под rust-analyzer макрос генерирует только API (live-preview вариант) — оптимизация скорости/памяти; включён expansion cache.

Источник: api/rs/macros/lib.rs, api/rs/macros/README.md, api/rs/slint/lib.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Макрос include_modules!

```rust
#[macro_export]
macro_rules! include_modules {
    () => { include!(env!("SLINT_INCLUDE_GENERATED")); };
}
```
Включает код, сгенерированный `slint-build` (после `slint_build::compile` в `build.rs`). См. [slint-rust-setup](slint-rust-setup.md).

Источник: api/rs/slint/lib.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Переводы: init_translations! и update_all_translations

`init_translations!` — только с фичей `gettext`. Вызывать в начале `main` до запуска других потоков (вызывает gettext `bindtextdomain` + выставляет `LC_MESSAGES` из окружения — не thread-safe). Первый аргумент — expr: `Into<std::path::PathBuf>`, каталог с переводами; ищутся `<dirname>/<locale>/LC_MESSAGES/<crate>.mo`, где `<crate>` = `CARGO_PKG_NAME`.

```rust
fn main() {
   slint::init_translations!(concat!(env!("CARGO_MANIFEST_DIR"), "/translations/"));
   // ...
}
```
Относительно исполняемого файла:
```rust
slint::init_translations!(std::env::current_exe().unwrap().parent().unwrap().join("translations"));
```

`slint::update_all_translations()` — форсирует re-evaluation всех строк `@tr(...)`; вызывать после смены языка в рантайме при gettext или кастомном translator. Для bundled translations не нужно.

Также реэкспортируются `select_bundled_translation` и `SelectBundledTranslationError`.

Источник: api/rs/slint/lib.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Соответствие типов .slint ↔ Rust

| `.slint` Type | Rust Type | Note |
| --- | --- | --- |
| `angle` | `f32` | Градусы |
| `array` | `ModelRc` | Массивы = модели (динамическое содержимое) |
| `bool` | `bool` | |
| `brush` | `Brush` | |
| `color` | `Color` | |
| `duration` | `i64` | Всегда signed 64-bit, миллисекунды |
| `float` | `f32` | |
| `image` | `Image` | |
| `int` | `i32` | |
| `length` | `f32` | Логические длины переводятся в физические пиксели через device pixel ratio |
| `physical-length` | `f32` | Физические пиксели |
| `Point` | `LogicalPosition` | struct с полями `x`, `y` в логических координатах |
| `relative-font-size` | `f32` | Множитель `Window.default-font-size` |
| `string` | `SharedString` | Reference-counted строка, легко конвертируется в `&str` |
| `styled-text` | `StyledText` | Создание в Rust: `StyledText::from_markdown` / `StyledText::from_plain_text` |
| anonymous struct | tuple | Поля в алфавитном порядке |
| enumeration | `enum` того же имени | Значения → CamelCase |
| structure | `struct` того же имени | |

**Колбэк, возвращающий значение** (проверено на 1.19.1 в spider): `callback ask(text: string) -> [Member];` даёт в Rust `on_ask(|text| ModelRc<Member>)`, а в `.slint` результат — обычное выражение: `root.items = Actions.ask(input.text);`. Вызов синхронный, поэтому поле ввода получает список без глобального состояния и без записи в модель. То же с struct: `-> MentionCompletion` ↔ Rust-структура `MentionCompletion { text, caret }`; массивы остаются моделями и в возвращаемой позиции. Число байт строки `.slint` так не узнать (только `character-count`), поэтому байтовые смещения для `set-selection-offsets` считает Rust.

**`Color` в строку:** `to_string()` (`Display`) даёт `argb(255, 18, 100, 163)`, а не hex. Для разметки — явный `format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())`.

Пользовательские структуры: для
```slint,ignore
export struct MyStruct {
    foo: int,
    bar: string,
    names: [string],
}
```
генерируется
```rust
#[derive(Default, Clone, Debug, PartialEq)]
struct MyStruct {
    foo: i32,
    bar: slint::SharedString,
    names: slint::ModelRc<slint::SharedString>,
}
```

Анонимная структура → tuple в алфавитном порядке полей:
```slint,ignore
export component Example {
    in-out property <{score: int, name: string}> player;
}
```
```rust,ignore
example.set_player(("Foo".into(), 100));
let (name, score) = example.get_player();
// name идёт первым, хотя в объявлении первым был score
```

Кастомизация генерируемой структуры — директива `@rust-attr()`:
```slint,ignore
@rust-attr(derive(serde::Serialize, serde::Deserialize))
@rust-attr(serde(rename_all = "camelCase"))
struct MyStruct {
    foo-bar: int,
}
```
Атрибуты добавляются поверх базовых `#[derive(Default, Clone, Debug, PartialEq)]`.

Источник: api/rs/slint/type-mappings.md. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Сгенерированный код: компонент

Для `export component SampleComponent inherits Window { ... }` с
```slint,no-preview
export component SampleComponent inherits Window {
    in-out property<int> counter;
    // dashes заменяются на underscores
    in-out property<string> user-name;
    callback hello;
    public function do-something(x: int) -> bool { return x > 0; }
}
```
генерируется struct:

```rust
#[derive(Clone)]
struct SampleComponent { /*...*/ }
impl SampleComponent {
    pub fn new() -> Result<Self, PlatformError>;          // instance, reference counted + pinned in memory
    pub fn get_counter(&self) -> i32;
    pub fn set_counter(&self, value: i32);
    pub fn get_user_name(&self) -> SharedString;
    pub fn set_user_name(&self, value: SharedString);
    pub fn invoke_hello(&self);                            // синхронный вызов callback
    pub fn on_hello(&self, f: impl Fn() + 'static);        // установка handler'а
    pub fn invoke_do_something(&self, d: i32) -> bool;     // вызов public function
}
```

Правила генерации (для корня компонента, без унаследованных):
- Каждое свойство → `get_<name>() -> T` / `set_<name>(value: T)`.
- Каждая callback → `invoke_<name>(args...)` и `on_<name>(f: impl Fn(args) + 'static)`.
- Каждая public function → `invoke_<name>(args...) -> Ret`.
- Дефисы `-` в именах → `_`. Rust-ключевые слова → raw identifiers (`r#type`). `self`, `Self`, `super`, `crate` raw identifier'ами быть не могут — добавляется `_` на конце (`self_`).

Идиоматичный паттерн callback (weak + upgrade):
```rust,ignore
let sample = SampleComponent::new().unwrap();
let sample_weak = sample.as_weak();
sample.on_hello(move || {
    let sample = sample_weak.unwrap();
    sample.set_counter(42);
});
```

Источник: api/rs/slint/docs.rs, api/rs/slint/lib.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# trait ComponentHandle

Общий публичный API сильно-ссылочного handle'а компонента; реализуется сгенерированными компонентами.

| Метод | Сигнатура | Назначение |
| --- | --- | --- |
| `as_weak` | `fn as_weak(&self) -> Weak<Self> where Self: Sized` | Новый weak-указатель |
| `clone_strong` | `#[must_use] fn clone_strong(&self) -> Self` | Клон-handle, сильная ссылка |
| `show` | `fn show(&self) -> Result<(), PlatformError>` | Показ окна; держит дополнительную strong-ссылку, пока окно видимо |
| `hide` | `fn hide(&self) -> Result<(), PlatformError>` | Скрыть окно, снять доп. strong-ссылку |
| `window` | `fn window(&self) -> &Window` | Окно компонента (позиция, размер и пр.) |
| `run` | `fn run(&self) -> Result<(), PlatformError>` | `show()` + `run_event_loop()` + `hide()` |
| `global` | `fn global<'a, T: Global<'a, Self>>(&'a self) -> T where Self: Sized` | Доступ к global-синглтонам |

`Clone` у сгенерированного struct реализован (derive Clone), но «сильная» копия делается явно через `clone_strong`/`as_weak`; struct — handle, держащий strong reference (аналог `Rc`).

Запуск нескольких компонентов одновременно: `show()` на каждом + `run_event_loop()`.

Источник: internal/core/api.rs, api/rs/slint/docs.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Глобальные синглтоны: trait Global

Экспортированный `export global Palette { ... }` генерирует struct с теми же `get_/set_/on_/invoke_`-методами. Доступ: `component.global::<T>()` или `T::get(&component)`.

```rust
slint::slint!{
#[edition = "1.20"]
export global Palette {
    in property<color> foreground-color;
    in property<color> background-color;
}
export component App inherits Window {
   background: Palette.background-color;
   Text { text: "Hello"; color: Palette.foreground-color; }
}
}
let app = App::new().unwrap();
app.global::<Palette>().set_background_color(slint::Color::from_rgb_u8(0, 0, 0));
// альтернативно:
Palette::get(&app).set_foreground_color(slint::Color::from_rgb_u8(255, 255, 255));
```

```rust
pub trait Global<'a, Component> {
    type StaticSelf: 'static + StrongHandle;
    fn get(component: &'a Component) -> Self;
    fn as_weak(&self) -> Weak<Self::StaticSelf>;
}
```

Правила:
- Доступны только глобалы, экспортированные (или re-exported) из корневого .slint-файла / макроса `slint!`.
- Global инстанцируется один раз **на компонент**: при экспорте нескольких компонентов у каждого свой экземпляр глобала.
- Global — сильная ссылка на окно: сохранённый глобал держит всё окно живым. Поэтому ссылка на глобал изначально привязана к lifetime окна (`'a`), что мешает случайно захватить его в callback.
- Для хранения в callback/struct используйте `Global::as_weak()` — это также расширяет lifetime до `'static` (`Weak<Palette<'static>>`). После drop окна `upgrade()` вернёт `None`.

```rust
struct PaletteBackend { global: slint::Weak<Palette<'static>> }
let palette_backend = PaletteBackend { global: app.global::<Palette>().as_weak() };
// использование: palette_backend.global.upgrade() -> None после drop окна
```

Важно: для `Weak` использовать именно `'static`-вариант глобала (`Weak<MyGlobal<'static>>`), а не `Weak<MyGlobal<'a>>` — иначе E0106/incompatible lifetime.

Источник: internal/core/api.rs, api/rs/slint/lib.rs, api/rs/slint/docs.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Слабые ссылки: Weak<T> и trait StrongHandle

```rust
pub trait StrongHandle {
    #[doc(hidden)] type WeakInner: Clone + Default;
    #[doc(hidden)] fn upgrade_from_weak_inner(_: &Self::WeakInner) -> Option<Self> where Self: Sized;
}
```
Реализуется компилятором для сгенерированных компонентов и `'static`-вариантов глобов. Не реализовывать вручную. Все `StrongHandle`-типы можно класть в `Weak`.

```rust
pub struct Weak<T: StrongHandle> { /* inner: T::WeakInner, thread: ThreadId (std) */ }
impl<T: StrongHandle> Clone for Weak<T>
impl<T: StrongHandle> Default for Weak<T>
```

| Метод | Сигнатура | Поведение |
| --- | --- | --- |
| `upgrade` | `pub fn upgrade(&self) -> Option<T>` | `None`, если strong-ссылок не осталось ИЛИ текущий поток не тот, где создан компонент |
| `unwrap` | `#[track_caller] pub fn unwrap(&self) -> T` | Паника, если не тот поток или компонент удалён |
| `upgrade_in_event_loop` | `#[cfg(any(feature = "std", feature = "unsafe-single-threaded"))] pub fn upgrade_in_event_loop(&self, func: impl FnOnce(T) + Send + 'static) -> Result<(), EventLoopError> where T: 'static` | Комбинация `invoke_from_event_loop` + `upgrade`: functor ставится в очередь, исполняется на следующей итерации event loop; если компонент удалён — не вызывается |

`Weak` — `Send + Sync` (`#[cfg(any(feature = "std", feature = "unsafe-single-threaded"))]`); можно передавать в другой поток, но `upgrade()` валиден только в породившем потоке. Полезно с `invoke_from_event_loop()` / `upgrade_in_event_loop()`.

Правило владения: **сильные ссылки нельзя захватывать в замыкания callback'ов** — цикл ссылок, утечка компонента. Захватывать `Weak`:

```rust
let app = App::new().unwrap();
// Неправильно: clone_strong в замыкании — утечка
app.on_do_something({ let app = app.clone_strong(); move || { /* ... */ } });
// Правильно: weak
app.on_do_something({
    let app = app.as_weak();
    move || {
        let Some(app) = app.upgrade() else { return };
        app.set_counter(app.get_counter() + 1);
    }
});
```

Источник: internal/core/api.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Потоки и event loop

Правила: event loop должен работать в main-потоке (в большинстве бэкендов); все компоненты создаются в том же потоке, где event loop работает или будет запущен. Минимум работы в main-потоке, логика — в worker-потоках, чтобы не блокировать анимации. Задержки/интервалы — `Timer` ([slint-rust-data](slint-rust-data.md)), async — `spawn_local()`.

| Функция | Сигнатура | Поведение |
| --- | --- | --- |
| `run_event_loop` | `pub fn run_event_loop() -> Result<(), PlatformError>` | Входит в main event loop; работает до закрытия последнего окна И скрытия последнего видимого system tray icon, либо до `quit_event_loop()`. Видимый `SystemTrayIcon` сам держит цикл живым |
| `run_event_loop_until_quit` | `pub fn run_event_loop_until_quit() -> Result<(), PlatformError>` | Как `run_event_loop`, но продолжает работать без видимых окон/tray-иконок до `quit_event_loop()` (daemon-style) |
| `quit_event_loop` | `pub fn quit_event_loop() -> Result<(), EventLoopError>` | Планирует завершение цикла; можно из любого потока; возвращает управление сразу, `run_event_loop` вернётся после передачи управления циклу. Очередь событий может быть или не быть обработана до завершения (platform-dependent) |
| `invoke_from_event_loop` | `pub fn invoke_from_event_loop(func: impl FnOnce() + Send + 'static) -> Result<(), EventLoopError>` | Thread-safe, из любого потока; функции исполняются в потоке event loop. Канал worker → UI. Для не-Send типов — `spawn_local` |
| `spawn_local` | `#[cfg(target_has_atomic = "ptr")] pub fn spawn_local<F: core::future::Future + 'static>(fut: F) -> Result<JoinHandle<F::Output>, EventLoopError>` | Запускает Future в Slint event loop. Только из main Slint-потока (обычно из UI-callback). Для Send-future из другого потока — обернуть в closure `invoke_from_event_loop()` |

**Практика: канал «фоновый поток → UI» (проект Spider, проверено на 1.19.1, winit; 2026-12-20).** Фоновый поток шлёт в канал (`tokio::sync::mpsc`), на UI одна задача `slint::spawn_local(async move { while let Some(x) = rx.recv().await { применить(x) } })`: у future в `spawn_local` нет требования `Send`, поэтому она держит состояние UI (`Weak<RefCell<…>>`, `Rc`) напрямую, без `thread_local!`. Пробуждение — одно сообщение в цикл событий (`FutureRunner::wake` в `future.rs` крейта `i-slint-core` внутри зовёт `invoke_from_event_loop`); пока канал пуст, future не опрашивается — цикл событий просыпается от отправки. Конец канала (фоновый поток умер) — конец задачи. Задача, как и колбэк, держит состояние слабой ссылкой. **Не** делать на потоке UI «слушателя» с синхронным опросом вида `while let Ok(x) = rx.try_recv() { … }`: когда канал закрывается (фоновый поток умер), такой цикл не имеет конца, и окно перестаёт отвечать («not responding»). `invoke_from_event_loop` и `Weak::upgrade_in_event_loop` — для `Send`-замыканий без состояния UI (`Rc` в них не захватить); состояние ради них в `thread_local!` не прячут. Смерть фонового потока — одно последнее сообщение, а не флаг, который опрашивают.

```rust
slint::spawn_local(async move {
    // your async code goes here
}).unwrap();
```

Worker → UI через weak:
```rust
let handle_weak = handle.as_weak();
let thread = std::thread::spawn(move || {
    let foo = 42;
    handle_weak.upgrade_in_event_loop(move |handle| handle.set_foo(foo));
});
handle.run().unwrap();
```

## Совместимость с Tokio и другими рантаймами

Рантайм, исполняющий future на main-потоке, platform-dependent (например winit event loop) — future'ы, предполагающие конкретный рантайм, могут не работать. Это о будущих из `tokio::net`, `tokio::time` и `tokio::task::spawn`; приёмник `tokio::sync::mpsc` контекста рантайма не требует и в `spawn_local` работает как есть (проверено по исходникам tokio 1.54.1: `task::coop::poll_proceed` без контекста даёт неограниченный бюджет; проект Spider, 2026-12-20). Ограничения Tokio: требуют входа в контекст глобального Tokio runtime; не гарантированно отдают работу отдельным потокам (могут не завершиться — Slint не драйвит Tokio runtime); требуют регулярного yielding для fairness; current-thread scheduler нельзя использовать в Slint main-потоке. Решение: `async_compat::Compat::new(...)` — неявно выделяет shared multi-threaded Tokio runtime:

```rust
slint::spawn_local(async_compat::Compat::new(slint_future)).unwrap();
slint::run_event_loop_until_quit().unwrap();
```

`#[tokio::main]` не рекомендуется. Если необходимо:
```rust
tokio::task::block_in_place(slint::run_event_loop).unwrap();
```
Futures из `smol` всегда отдают работу отдельным I/O-потокам и совместимы напрямую.

**Практика Spider (2026-12-20):** рантайм tokio — один на приложение и живёт в корне. `main` делает `tokio::runtime::Runtime::new()` (multi-thread: воркеры крутят задачи сами, без `block_on`) и передаёт `runtime.handle()` ядру, ядро — `runtime.spawn(..)`. Главный поток остаётся за циклом событий Slint: `#[tokio::main]` и `block_in_place` не нужны. Библиотечный код рантайтов не строит, а берёт `Handle`. `current_thread`-рантайм здесь не годится — его некому крутить, пока главный поток в Slint.

Источник: api/rs/slint/lib.rs, internal/core/api.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Ошибки: PlatformError и EventLoopError

```rust
#[non_exhaustive]
pub enum PlatformError {
    NoPlatform,                    // платформа не выбрана/не инициализирована
    NoEventLoopProvider,           // Platform::run_event_loop не реализован
    SetPlatformError(crate::platform::SetPlatformError), // платформа уже установлена из другого потока
    Unsupported,
    Other(String),
    OtherError(Box<dyn core::error::Error + Send + Sync>),
}
```
`From<String>`, `From<&str>`, (std) `From<Box<dyn Error + Send + Sync>>`; реализует `Display`, `Debug`, `std::error::Error` (std).

```rust
#[non_exhaustive]
pub enum EventLoopError {
    EventLoopTerminated,   // event loop уже завершён
    NoEventLoopProvider,   // платформа не инициализирована или не поддерживает event loop
}
```
Возвращается из `invoke_from_event_loop`, `quit_event_loop`, `spawn_local`, `Weak::upgrade_in_event_loop`.

Источник: internal/core/api.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Координаты и размеры: Logical/Physical

| Тип | Поля / варианты | Методы |
| --- | --- | --- |
| `LogicalPosition` | `x: f32, y: f32` | `const new(x,y)`, `from_physical(PhysicalPosition, scale_factor) -> Self`, `to_physical(&self, scale_factor) -> PhysicalPosition` |
| `PhysicalPosition` | `x: i32, y: i32` | `const new(x,y)`, `from_logical(LogicalPosition, scale_factor) -> Self`, `to_logical(&self, scale_factor) -> LogicalPosition` |
| `LogicalSize` | `width: f32, height: f32` | `const new(w,h)`, `from_physical`, `to_physical` |
| `PhysicalSize` | `width: u32, height: u32` | `const new(w,h)`, `from_logical`, `to_logical` |
| `WindowPosition` | `enum { Physical(PhysicalPosition), Logical(LogicalPosition) }` | `to_physical(&self, scale_factor) -> PhysicalPosition`; `From` для use с `Window::set_position` |
| `WindowSize` | `enum { Physical(PhysicalSize), Logical(LogicalSize) }` | `to_physical`, `to_logical`; use с `Window::set_size` |

Логические пиксели — до применения device scale factor; физические — после.

Источник: internal/core/api.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Окно компонента: Window (указатель)

`component.window() -> &Window` (trait `ComponentHandle`). Базовое: `show()/hide() -> Result<(), PlatformError>` (show держит доп. strong-ссылку на компонент), `scale_factor() -> f32`. Полный разбор методов Window (set_size/set_position, on_close_requested, fullscreen, rendering notifier, snapshot, события) и Platform — в [slint-rust-window-platform](slint-rust-window-platform.md).

Функция корня крейта: `pub fn set_xdg_app_id(app_id: impl Into<SharedString>) -> Result<(), PlatformError>` — app id для Wayland / X11 с xdg-compliant WM; выставлять **до** показа окна; действует только на Wayland/X11.

Источник: internal/core/api.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# GraphicsAPI, RenderingState, WindowHandle

```rust
#[non_exhaustive]
pub enum GraphicsAPI<'a> {
    NativeOpenGL { get_proc_address: &'a dyn Fn(&core::ffi::CStr) -> *const core::ffi::c_void },
    WebGL { canvas_element_id: &'a str, context_type: &'a str },
    #[cfg(feature = "unstable-wgpu-29")] WGPU29 { instance: wgpu_29::Instance, device: wgpu_29::Device, queue: wgpu_29::Queue },
    #[cfg(feature = "unstable-wgpu-30")] WGPU30 { instance: wgpu_30::Instance, device: wgpu_30::Device, queue: wgpu_30::Queue },
}
```

```rust
#[non_exhaustive]
pub enum RenderingState { RenderingSetup, BeforeRendering, AfterRendering, RenderingTeardown }
#[non_exhaustive]
pub enum SetRenderingNotifierError { Unsupported, AlreadySet }
```
При OpenGL-рендеринге контекст current в callback'ах; обязательно сохранять/восстанавливать состояние (`TEXTURE_BINDING_2D`, `ARRAY_BUFFER_BINDING`).

`WindowHandle` (`#[cfg(feature = "raw-window-handle-06")]`, `Clone`): реализует `raw_window_handle_06::HasWindowHandle` и `HasDisplayHandle`; получается через `Window::window_handle()`.

Источник: internal/core/api.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Модуль slint::docs

`slint::docs` — **pseudo-модуль, существующий только для rustdoc** (`#![cfg(doc)]`); в скомпилированном крейте его нет, это НЕ runtime-документация. Разделы:
- `docs::generated_code` — примеры API сгенерированного кода: `SampleComponent`, `SampleGlobal` (описанные выше структуры не компилируются — они иллюстративные).
- `docs::type_mappings` — таблица соответствия типов (см. выше).
- `docs::cargo_features` — фичи и выбор бэкенда.
- `docs::mcu` — Slint на микроконтроллерах (содержимое `api/rs/slint/mcu.md`).

Источник: api/rs/slint/docs.rs.

# Модуль slint::platform (обзор)

Назначение: использование Slint в окружении без штатных бэкендов. Главный интерфейс — trait `Platform`; передаётся через `platform::set_platform()` **до создания любых Slint-компонентов**. Детали Platform/WindowAdapter/Renderer/событий — [slint-rust-window-platform](slint-rust-window-platform.md).

```rust
pub fn set_platform(platform: alloc::boxed::Box<dyn Platform + 'static>) -> Result<(), SetPlatformError>
```
Если платформа уже установлена — `Err`. При кастомной платформе тестовые/MCP-бэкенды (`mcp`, `system-testing`) инициализируются здесь же.

Содержимое модуля:
- `pub use i_slint_core::platform::*` — Platform, WindowAdapter, Renderer, WindowEvent, PlatformError (платформенный), SetPlatformError и пр.
- `platform::femtovg_renderer` — `#[cfg(any(feature = "renderer-femtovg", feature = "renderer-femtovg-wgpu"))]`: `FemtoVGRenderer` (= `FemtoVGOpenGLRenderer`, `#[cfg(feature = "renderer-femtovg")]`), `FemtoVGWGPURenderer` (`#[cfg(feature = "unstable-wgpu-30")]`), `OpenGLInterface` (`renderer-femtovg`).
- `platform::skia_renderer` — `#[cfg(all(any(feature = "unstable-wgpu-29", feature = "unstable-wgpu-30"), any(feature = "renderer-skia", "renderer-skia-opengl", "renderer-skia-vulkan")))`: `SkiaWGPU29Renderer`, `SkiaWGPU30Renderer`, (deprecated) `SkiaWGPURenderer`.
- `platform::software_renderer` — `#[cfg(feature = "renderer-software")]`: `SoftwareRenderer` и связанные типы (`i_slint_renderer_software::api::*`).

Пример создания окна из кастомного `WindowAdapter` (через `Rc::new_cyclic`, т.к. adapter должен владеть Window):
```rust
Rc::<MyWindowAdapter>::new_cyclic(|weak| MyWindowAdapter { window: Window::new(weak.clone()) })
```

Источник: api/rs/slint/lib.rs, internal/core/api.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Модули slint::language и slint::android

- `slint::language` — «some of the enums and structs from the Slint language»: все builtin-структуры и enum'ы языка (реэкспорт из `i_slint_core::items`). Сюда мигрировали deprecated `StandardListViewItem` и `TableColumn`.
- `slint::android` — `#[cfg(any(doc, all(target_os = "android", any(feature = "backend-android-activity-05", feature = "backend-android-activity-06"))))]`.

Источник: api/rs/slint/lib.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Unstable-модули крейта slint

## slint::wgpu_29 / slint::wgpu_30

`#[cfg(feature = "unstable-wgpu-29")]` / `#[cfg(feature = "unstable-wgpu-30")]`; реэкспорт `i_slint_core::graphics::wgpu_29(30)::api::*`. Могут быть изменены/удалены в будущих минорных релизах. `wgpu_29` — для экосистем на WGPU 29.x (например bevy 0.19).

Схема интеграции WGPU-рендеринга:
1. `slint::BackendSelector::new().require_wgpu_30(slint::wgpu_30::WGPUConfiguration::default()).select()?` (принимает готовый WGPU setup или хинты).
2. Использовать те же `wgpu::Device`/`Queue`, что и Slint: либо `WGPUConfiguration::Manual`, либо `window().set_rendering_notifier(...)` с `GraphicsAPI::WGPU30 { device, queue, .. }`.
3. Overlay/underlay — через `set_rendering_notifier`; внешние текстуры — `slint::Image::try_from(wgpu_texture)`.

```rust,no_run
slint::BackendSelector::new()
    .require_wgpu_30(slint::wgpu_30::WGPUConfiguration::default())
    .select()?;
let app = HelloWorld::new()?;
let app_weak = app.as_weak();
app.window().set_rendering_notifier(move |state, graphics_api| {
    let (Some(app), slint::RenderingState::RenderingSetup, slint::GraphicsAPI::WGPU30{ device, queue, ..}) =
        (app_weak.upgrade(), state, graphics_api) else { return };
    let imported_image = slint::Image::try_from(texture).unwrap(); // texture: wgpu::Texture
    app.set_app_texture(imported_image);
})?;
app.run()?;
```
При оффскрин-рендеринге со Skia выбирать рендерер явно: `slint::platform::skia_renderer::SkiaWGPU29Renderer`/`SkiaWGPU30Renderer`.

## slint::winit_030

`#[cfg(feature = "unstable-winit-030")]`; реэкспорт: `CustomApplicationHandler`, `EventLoopBuilder`, `EventResult`, `SlintEvent`, `WinitWindowAccessor`, `invoke_from_active_event_loop`, `winit`; deprecated alias `WinitWindowEventResult = EventResult`. Для доступа к underlying `winit::window::Window`, кастомных окон, hook'ов в winit event loop. Slint продолжает управлять окном и может перезаписывать state, который контролирует сам (cursor, size, IME).

```rust
use slint::winit_030::{WinitWindowAccessor, winit};
slint::BackendSelector::new().backend_name("winit".into()).select()?;
let app = HelloWorld::new()?;
let app_weak = app.as_weak();
app.on_clicked(move || {
    let app = app_weak.unwrap();
    app.window().with_winit_window(|w: &winit::window::Window| { eprintln!("window id = {:#?}", w.id()); });
});
app.run()?;
```

## slint::fontique_013

`#[cfg(feature = "unstable-fontique-013")]`; регистрация кастомных шрифтов в рантайме. Функции:
- `shared_collection() -> fontique::Collection` — клон коллекции шрифтов текущего потока (shared storage: Slint видит зарегистрированные шрифты и fallbacks).
- `set_shared_collection(collection: fontique::Collection) -> Result<(), PlatformError>` — заменить коллекцию; вызывать **до** инициализации платформы (до создания компонента или `set_platform()`), иначе `Err`.

```rust,no_run
use slint::fontique_013::fontique;
let mut collection = fontique::Collection::new(fontique::CollectionOptions {
    system_fonts: false, ..Default::default()
});
let font_data = std::fs::read("fonts/MyFont.ttf")?;
let fonts = collection.register_fonts(fontique::Blob::new(std::sync::Arc::new(font_data)), None);
collection.set_generic_families(fontique::GenericFamily::SansSerif, fonts.iter().map(|(family_id, _)| *family_id));
slint::fontique_013::set_shared_collection(collection)?;
```
Регистрация скачанного шрифта в рантайме (пример из docs использует `shared_collection()` + `register_fonts` + `append_fallbacks` для `Script::from_bytes(*b"Hira")` и т.п.). Рекомендуемый способ подключения шрифтов — compile-time (см. `FontHandling`).

Источник: api/rs/slint/lib.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Реэкспорты корня крейта slint

| Путь | Примечание |
| --- | --- |
| `slint::slint!` | Реэкспорт `slint_macros::slint` |
| `i_slint_backend_selector::api::*` | `BackendSelector` и пр. |
| `i_slint_core::api::*` | `Window`, `ComponentHandle`, `Weak`, `LogicalPosition` и пр. |
| `graphics::{BorrowedOpenGLTextureBuilder, BorrowedOpenGLTextureOrigin}` | |
| `input::{Keys, KeysParseError}` | |
| `model::{FilterModel, MapModel, Model, ModelError, ModelExt, ModelNotify, ModelPeer, ModelRc, ModelTracker, ReverseModel, SortModel, VecModel}` | См. [slint-rust-data](slint-rust-data.md) |
| `styled_text::StyledText` (+ `#[cfg(feature = "std")] StyledTextFromMarkdownError`) | |
| `timers::{Timer, TimerMode}` | См. [slint-rust-data](slint-rust-data.md) |
| `translations::{select_bundled_translation, SelectBundledTranslationError}` | |
| `component_factory::ComponentFactory` | `#[doc(hidden)]`, deprecated («Experimental type was made public by mistake») |
| `items::{StandardListViewItem, TableColumn}` | `#[doc(hidden)]`, deprecated → `slint::language::{StandardListViewItem, TableColumn}` |
| `slint::private_unstable_api` | Служебный |
| `slint::VersionCheck_1_20_0` | `#[doc(hidden)]`-маркер версии генерации |

`Send + Sync`-гарантии (compile-time assert в крейте): `Image`, `LoadImageError`, `SharedPixelBuffer<Rgba8Pixel>`, `SharedString`, `SharedVector<SharedString>`, `StyledText`, `Brush`, `Color`, `Keys`, `StandardListViewItem`, `LogicalPosition`, `LogicalSize`, `PhysicalPosition`, `PhysicalSize`, `WindowPosition`, `WindowSize`, `PlatformError` — можно строить в других потоках и отправлять в event loop.

Источник: api/rs/slint/lib.rs. rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Внутренние типы (i_slint_core) — не публичный API крейта slint

## Callback<Arg, Ret> (internal/core/callbacks.rs)

```rust
#[repr(C)]
pub struct Callback<Arg: ?Sized, Ret = ()> {
    handler: Cell<Option<Box<dyn FnMut(&Arg, &mut Ret)>>>,
}
```
Callback с **одним** handler'ом (`set_handler` перезаписывает). Методы: `call(&self, a: &Arg) -> Ret` (Ret: Default), `has_handler(&self) -> bool`, `set_handler(&self, f: impl FnMut(&Arg) -> Ret + 'static)`. Установка handler'а во время вызова (`set_handler` из handler'а) — паника «Callback Handler set while called». Именно этот механизм лежит под `on_<name>`/`invoke_<name>` сгенерированного кода. Есть ffi-обвязка (`slint_callback_init/call/set_handler/drop`, `#[cfg(feature = "ffi")]`).

## JoinHandle и исполнение futures (internal/core/future.rs)

`#![cfg(target_has_atomic = "ptr")]`. `spawn_local` создаёт `FutureRunner` (Arc) с event-loop proxy; wake через `Wake` перепланирует poll в event loop. Публичный тип:

```rust
pub struct JoinHandle<T>(...);
impl<T> Future for JoinHandle<T> { type Output = T; }   // polling после завершения/abort — паника
impl<T> JoinHandle<T> {
    pub fn abort(self);            // останавливает polling, future будет dropped
    pub fn is_finished(&self) -> bool;
}
```
`Send for JoinHandle<T>` только при `T: Send` (std). Polling future выполняется только в main-потоке (assert).

## Типы длин (internal/core/lengths.rs)

Внутренние euclid-типы с unit-тегами: `PhysicalPx`, `LogicalPx`; алиасы `LogicalLength = euclid::Length<Coord, LogicalPx>`, `LogicalRect`, `LogicalPoint`, `LogicalSize`, `LogicalVector`, `LogicalBorderRadius`, `PhysicalBorderRadius`, `ItemTransform`, `ScaleFactor = euclid::Scale<f32, LogicalPx, PhysicalPx>`; трейты `SizeLengths`, `PointLengths`, `RectLengths`; `LogicalEdges { top, bottom, left, right: f32 }`, `PhysicalEdges { top, bottom, left, right: i32 }` с `*_to_logical(scale_factor)`; конверсии `logical_size_from_api`/`logical_point_from_api`/`logical_position_to_api`/`logical_size_to_api`. Публичный API использует `LogicalPosition`/`LogicalSize` и т.п. (см. выше), а не эти типы.

## Графические абстракции (internal/core/graphics.rs)

Модуль-обвязка: алиасы `Rect`, `IntRect`, `Point`, `Size`, `IntSize`, `Transform` (euclid, `Coord`); подмодули `color`, `brush`, `image`, `path` (`#[cfg(feature = "path")]`), `bitmapfont`, `border_radius`, `wgpu_29`/`wgpu_30` (`#[cfg(feature = "wgpu-29|30")]`) — публичные Image/Color/Brush описаны в [slint-rust-graphics](slint-rust-graphics.md). Прочее:
- `CachedGraphicsData<T> { data: T, dependency_tracker: Option<Pin<Box<PropertyTracker>>> }` — кэш данных элемента с lazy-пересчётом.
- `FontRequest { family: Option<SharedString>, weight: Option<i32>, pixel_size: Option<LogicalLength>, letter_spacing: Option<LogicalLength>, italic: bool }` — запрос к платформенной фонт-системе.
- `RequestedGraphicsAPI { OpenGL(RequestedOpenGLVersion), Metal, Vulkan, Direct3D, WGPU29(...), WGPU30(...) }`, `RequestedOpenGLVersion { OpenGL(Option<(u8,u8)>), OpenGLES(Option<(u8,u8)>) }`.
- `adjust_rect_and_border_for_inner_drawing(rect, border_width)` — inset прямоугольника на полтолщины border.

Источник: internal/core/callbacks.rs, internal/core/future.rs, internal/core/lengths.rs, internal/core/graphics.rs.

## Источники

- api/rs/slint/lib.rs
- api/rs/slint/docs.rs
- api/rs/slint/type-mappings.md
- api/rs/slint/README.md
- api/rs/slint/Cargo.toml
- api/rs/macros/lib.rs
- api/rs/macros/README.md
- internal/core/api.rs
- internal/core/callbacks.rs
- internal/core/future.rs
- internal/core/lengths.rs
- internal/core/graphics.rs
