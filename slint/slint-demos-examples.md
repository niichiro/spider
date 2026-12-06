---
name: slint-demos-examples
description: Карта демо и примеров репозитория Slint (demos/, examples/) — что показывает каждый, ключевые файлы и запуск; для быстрого поиска готового приёма под задачу UI чат-клиента.
metadata:
  node_type: memory
  type: reference
  originSessionId: sess_25606bcc-e44a-4814-aa27-63b7c0bf0cd6
---

**Что здесь**: карта всех каталогов `demos/` и `examples/` репозитория slint-ui/slint (master, коммит c841fb4, 1.20.0-dev): суть, приёмы, языки, ключевые файлы, запуск. Плюс подборка «какую задачу чат-приложения каким примером закрыть».
**Когда читать**: перед написанием нетривиального UI-узла (списки/скролл, drag-and-drop, трей, кастомный title bar, асинхронная загрузка, свои виджеты) — найти образец здесь и открыть 1–2 файла точечно. Смежное: [slint-rust-api](slint-rust-api.md), [slint-guide-dev](slint-guide-dev.md), [slint-platforms](slint-platforms.md), [slint-std-widgets](slint-std-widgets.md).

## Как запускать (workspace)

- `examples/` — отдельный Cargo workspace (`examples/Cargo.toml`, 25 members); `demos/` — второй (`demos/Cargo.toml`, 9 members). Оба отделены от корневого workspace, но разделяют его `target/` и `[profile]` (`.cargo/config.toml`) — lib-артефакты не пересобираются.
- Rust: `cd examples/gallery && cargo run --release` (демо с подкаталогом `rust/` — `cd demos/printerdemo/rust`) или по имени бинаря из workspace: `cargo run --release --bin gallery`, `--bin printerdemo`. Имена пакетов = имена каталогов (7guis — пакет `_7guis`, бинари booker/crud/circledraw/cells; launcher — бинарь `slint-demo-launcher`).
- Чистые `.slint` примеры (без Cargo.toml): `cargo run --release --bin slint-viewer -- examples/gallery/gallery.slint` или `cargo run -p slint-viewer -- examples/custom-titlebar/slint-project.json`.
- Wasm: раскомментировать `#wasm#` строки в Cargo.toml (`sed -i "s/^#wasm# //" Cargo.toml`), `wasm-pack build --release --target web --no-default-features --features slint/backend-winit,slint/renderer-femtovg`, затем `python3 -m http.server` (открывает `index.html`).
- C++: `mkdir build && cd build && cmake -GNinja -DCMAKE_PREFIX_PATH="<installed>" .. && cmake --build .`; Node: `cd node && pnpm install && pnpm start`; Python: `uv run main.py`.
- Вне workspace (свой сбор): `safe-ui`, `mcu-board-support`, `mcu-embassy`, `mcu-viewer`, `uefi-demo`, `servo`.
- Внешний пример из README: [cargo-ui](https://github.com/slint-ui/cargo-ui) — Rust-приложение с работой в фоновых потоках.

## Demos (demos/)

| Демо | Что показывает / приёмы | Языки | Ключевые файлы | Запуск |
| --- | --- | --- | --- | --- |
| analogclock | Часы под круглый AMOLED: прозрачное окно, явный круг, тики/стрелки цепочками точек по sin/cos (sw-рендерер не умеет rotate), `Timer` 1 с, `#![no_std]` | Rust (MCU+sim) | `demos/analogclock/ui/clock.slint`, `rust/{main.rs,build.rs}` | `cargo run --manifest-path demos/Cargo.toml -p analogclock --release`; MCU: `--no-default-features --features=mcu-board-support/pico-st7789 --target=thumbv6m-none-eabi` |
| energy-monitor | Kiosk-дашборд энергии + live-погода Open-Meteo (без ключа; env `WEATHER_LAT`/`WEATHER_LONG`). Адаптив 4 размеров `ui/{big,mid,small,mobile}_main.slint`; свои виджеты `ui/widgets/`, страницы `ui/pages/` | Rust, JS, MCU | `demos/energy-monitor/{src/main.rs,src/lib.rs,build.rs}`, `ui/big_main.slint` | `cargo run --manifest-path demos/energy-monitor/Cargo.toml`; MCU-сим: `--no-default-features --features=simulator --release`; Android: `cargo apk2 run --lib` |
| food-processor | Тач-UI комбайна 1024x600: сетка рецептов со скроллом, страницы деталей, таймер; компоненты `ui/components/`, стили `ui/styles.slint` | Rust, wasm | `demos/food-processor/{rust/lib.rs,rust/main.rs}`, `ui/demo.slint` | `cargo run -p food-processor`; wasm: `wasm-pack build --release --target web` в `rust/` |
| home-automation | Умный дом: dial, слайдеры, камеры, плеер + отдельный small-ui набор; `widgetLoader.slint` — переключение виджетов под GPU/software рендерер | Rust, JS, C++ (esp-idf/zephyr) | `demos/home-automation/{rust/main.rs,rust/lib.rs}`, `ui/demo.slint`, `ui/components/mainView/widgetLoader.slint` | desktop `cargo run` в `rust/`; iOS: `xcodegen -s ios-project.yml` |
| launcher | Лаунчер для embedded: каталог бинарей демо, поиск в `PATH`, запуск; пункт `slint-viewer --remote` (live-preview на устройстве) | Rust | `demos/launcher/{main.rs,input_device_monitor.rs,build.rs}`, `ui/launcher.slint` | `cargo run --manifest-path demos/launcher/Cargo.toml` |
| printerdemo | Классический тач-UI принтера: сайдбар + страницы (`ui/pages/`), свои кнопки/спинбокс/попап-меню (`ui/components/`), очередь печати на модели из Rust, i18n gettext | Rust, C++, JS, Python | `demos/printerdemo/{rust/lib.rs,rust/main.rs,build.rs}`, `ui/printerdemo.slint` | `cargo run --release --bin printerdemo` |
| printerdemo_mcu | printerdemo, ужатый под маленький экран/MCU; bench.rs для замеров | Rust (MCU) | `demos/printerdemo_mcu/{main.rs,build.rs}`, `ui/printerdemo.slint` | сим: `cargo run --manifest-path demos/printerdemo_mcu/Cargo.toml --features=simulator --release`; Pico: `--no-default-features --features=mcu-board-support/pico-st7789 --target=thumbv6m-none-eabi` |
| usecases | «Сценарии в одном приложении»: mail-клиент (сайдбар папок + список карточек + письмо), dashboard с бар-чартами, диалоги, виртуальная клавиатура; свои widgets (`card_list_view`, `navigation_list_view`, `extended_line_edit`, `dialog`), i18n | Rust, C++ (Android), MCU | `demos/usecases/rust/src/{main.rs,lib.rs}`, `ui/app.slint`, `ui/views/mail_view.slint`, `ui/widgets.slint` | `cargo run --release --bin usecases`; esp-idf: `SLINT_SCALE_FACTOR=2 idf.py flash monitor` |
| weather-demo | Погода на API Open-Meteo (Desktop/Android/wasm): адаптивные раскладки, кастомные виджеты, стек-навигация `ui/controls/stackview.slint`, **async + Tokio**: `tokio::runtime::Runtime` + `block_on` в `src/weather/openmeteocontroller.rs` | Rust, JS, wasm | `demos/weather-demo/src/{main.rs,lib.rs}`, `src/weather/openmeteocontroller.rs`, `ui/main.slint` | `cargo run` в `demos/weather-demo`; Android: `cargo apk2 run --lib` |
| zephyr-common | Инфраструктура (не демо): конфиги плат Zephyr + клей `slint-zephyr.cpp/.h` | C++ (MCU) | `demos/zephyr-common/slint-zephyr.cpp` | — |

## Examples (examples/)

| Пример | Что показывает / приёмы | Языки | Ключевые файлы | Запуск |
| --- | --- | --- | --- | --- |
| 7guis | 7 задач GUI. CRUD — `VecModel.map().filter()` + `unfiltered_row`; circledraw — undo/redo; cells — вложенные модели таблицы; counter/tempconv/timer — чистый .slint | Rust | `examples/7guis/{crud.rs,circledraw.rs,cells.rs,booker.rs}` + `.slint` | `cargo run -p _7guis --bin crud` |
| async-io | HTTP GET из event loop: `reqwest` + `slint::spawn_local` (через `async_compat::Compat`), обновление `VecModel` из future на UI-потоке | Rust, Python | `examples/async-io/{main.rs,stockticker.slint}` | `cargo run --manifest-path examples/async-io/Cargo.toml` |
| bash | GUI для shell-скриптов через `slint-viewer` (`cargo install --locked slint-viewer`), нужен `jq` | Bash | `examples/bash/{sysinfo.slint,simple_input.sh}` | запустить `.sh` |
| bevy/slint-hosts-bevy | Bevy рендерит 3D в текстуру → показ в Slint (`in property <image>`); `slint_bevy_adapter.rs` | Rust | `examples/bevy/slint-hosts-bevy/main.rs` | `cargo run -p slint-hosts-bevy` |
| bevy/bevy-hosts-slint | Slint внутри Bevy: свой `platform::Platform` + `WindowAdapter`, software renderer в буфер → Bevy `Image`, ввод через raycast | Rust | `examples/bevy/bevy-hosts-slint/main.rs` | `cargo run -p bevy-hosts-slint --release` |
| bevy/bevy-hosts-slint-gpu | То же на GPU: SkiaWGPU30 `render_to_texture()` прямо в Bevy-текстуру; нужны `renderer-skia` + `unstable-wgpu-30` | Rust | `examples/bevy/bevy-hosts-slint-gpu/main.rs` | `cargo run -p bevy_hosts_slint_gpu --release` |
| carousel | Кастомная карусель: управление тач/мышь/клавиатура, анимации; desktop/wasm/MCU | Rust, C++, JS, MCU | `examples/carousel/rust/main.rs`, `ui/{carousel.slint,carousel_demo.slint}` | `cargo run --manifest-path examples/carousel/rust/Cargo.toml`; MCU-сим: `--no-default-features --features=simulator` |
| cpp | C++ platform API: platform_native (WIN32), platform_qt, qt_viewer (динамическая загрузка .slint в Qt) | C++ | `examples/cpp/platform_native/{main.cpp,windowadapter_win.h}` | cmake |
| custom-titlebar | Frameless-окно (`no-frame: true`, прозрачный фон) со своим title bar: `WindowMoveArea` (drag), `resize-border-width` (resize, winit-only), dbl-click maximize, кнопки как `Path`-иконки; радиус 0 при maximize | чистый slint | `examples/custom-titlebar/custom-titlebar.slint` | `cargo run -p slint-viewer -- examples/custom-titlebar/slint-project.json` |
| dial | Поворотная ручка: `Math.atan2` для угла | чистый slint | `examples/dial/dial.slint` | slint-viewer |
| dnd-kanban | Drag-and-drop Kanban: `DragArea` (`data`, `drag-image`, `allow-copy/move`), `DropArea` (`has-drag`, `can-drop`, `dropped`); в Rust `DataTransfer::set_plain_text` (нативый drag между окнами) + `set_user_data(Rc<...>)` + `DropEvent`/`DragAction`, вставка по индексу | Rust, C++, JS, Python | `examples/dnd-kanban/{main.rs,kanban.slint,build.rs}` | `cargo run -p dnd-kanban` |
| fancy_demo | Полный набор кастомных виджетов с нуля (без std-widgets): MdiWindow (drag-окна), Button, CheckBox, Slider, Hyperlink, DragValue, ProgressBar; палитра-глобал, Path-иконки | чистый slint | `examples/fancy_demo/main.slint` | `cargo run --bin slint-viewer -- examples/fancy_demo/slint-project.json` |
| fancy-switches | Анимированные переключатели light/dark (SunMoonSwitch) на state-системе | чистый slint | `examples/fancy-switches/{demo.slint,SunMoonSwitch.slint}` | slint-viewer |
| ffmpeg | Видеоплеер: FFmpeg (audio+video) в Rust, кадры → `SharedPixelBuffer` → `slint::Image`; vcpkg/apt/brew зависимости | Rust | `examples/ffmpeg/{lib.rs,main.rs,player/{audio.rs,video.rs},scene.slint}` | `cargo run -p ffmpeg` (README: VCPKG_ROOT, LIBCLANG_PATH) |
| gallery | Галерея std-widgets: страницы controls/input/selection/list_view/table_view/tab_widget/styled_text/easings; сайдбар; фильтр/сортировка `TableView` через `ModelExt::filter/sort_by`; i18n `slint::init_translations!` | Rust, C++, wasm | `examples/gallery/{main.rs,gallery.slint,build.rs}`, `ui/pages/table_view_page.slint`, `ui/side_bar.slint` | `cargo run --release --bin gallery` |
| gstreamer-player | Видео GStreamer: свой `slint_video_sink` (`slint_video_sink/{mod.rs,egl_integration.rs,software_rendering.rs}`), EGL на Linux, `BackendSelector::require_opengl_es()` | Rust | `examples/gstreamer-player/{main.rs,scene.slint}` | `cargo run -p gstreamer-player` |
| imagefilter | Обработка крейтом `image` → `SharedPixelBuffer` → `slint::Image`; свой `impl slint::Model` | Rust, TS | `examples/imagefilter/rust/main.rs`, `ui/main.slint` | `cargo run -p imagefilter` |
| iot-dashboard | Дашборд IoT (клон QSkinny, чистый перевод в .slint); C++-часть — динамические виджеты интерпретатором | C++ | `examples/iot-dashboard/{main.cpp,main.slint,iot-dashboard.slint}` | cmake |
| layouts | 6 .slint про layout: flexbox-interactive, grid-with-model-in-rows, grid-with-nested-for, grid-with-repeated-rows, vector-as-grid, vertical-layout-with-model | чистый slint | `examples/layouts/*.slint` | slint-viewer по файлу |
| maps | Тайлы OpenStreetMap: асинхронная догрузка картинок (свой Future), `Flickable` + `TouchArea.scroll-event` (pan/zoom), модель тайлов | Rust, JS | `examples/maps/{main.rs,ui/main.slint}` | `cargo run -p maps` |
| mcu-board-support | BSP-крейт: `entry`-макрос, `init()`/`init_with_host_link()` (HostLink по USB), платы ESP32-S3-BOX-3, M5Stack CoreS3, Pico, stm32h735g, stm32u5g9j_dk2 | Rust (MCU) | `examples/mcu-board-support/lib.rs` | README: шаблон no_std main.rs |
| mcu-embassy | Slint + Embassy на stm32u5g9j-dk2: async отрисовка на LCD, тач → LED, кооперативная мультитасковость; PC-симулятор на sdl2 | Rust (MCU) | `examples/mcu-embassy/src/bin/{ui_mcu.rs,ui_simulator.rs}`, `src/slint_backend.rs`, `ui/main.slint` | `cargo run --bin ui_mcu --release --features=mcu`; сим: `--no-default-features --features=simulator` |
| mcu-viewer | Live-preview `.slint` на экране MCU: дизайн приходит от LSP по USB (HostLink) | Rust (MCU) | `examples/mcu-viewer/main.rs` | `cargo run` (симулятор) или `cargo +esp run ...` |
| memory | Memory-игра из туториала: перемешивание/переворот модели в Rust | Rust, C++, JS, Python | `examples/memory/{main.rs,memory.slint}` | `cargo run -p memory` |
| native-gestures | Нативные multi-touch жесты (инфо-панель поворота/масштаба); общий entry для desktop/Android (`slint::android::init`) | Rust | `examples/native-gestures/src/{lib.rs,main.rs}`, `native-gestures.slint` | `cargo run -p native-gestures` |
| opengl_texture | Свой OpenGL-эффект → текстура → `slint::Image` в сцене: `window.set_rendering_notifier()`, `request_redraw()` | Rust, C++, wasm | `examples/opengl_texture/{main.rs,scene.slint}` | `cargo run -p opengl_texture` |
| opengl_underlay | Свой GL-рендер **под** Slint-сценой в тот же back-buffer (`set_rendering_notifier`) | Rust, C++, wasm | `examples/opengl_underlay/{main.rs,scene.slint}` | `cargo run -p opengl_underlay` |
| orbit-animation | Псевдо-орбиты на тригонометрии Slint | чистый slint | `examples/orbit-animation/{demo.slint,orbiter.slint}` | slint-viewer |
| plotter | Графики крейтом `plotters` → `BitMapBackend::with_buffer(SharedPixelBuffer)` → `slint::Image` | Rust | `examples/plotter/{main.rs,plotter.slint}` | `cargo run -p plotter` |
| repeater | Репитер `for`: создание множества компонентов | чистый slint | `examples/repeater/demo.slint` | slint-viewer |
| runtime_key_bindings | Шорткаты в рантайме: `slint::Keys::from_parts`/`to_parts`, захват нажатия → `Keys`, персист в `user_shortcut.conf` (percent-encoding); в .slint — `@keys(...)` | Rust | `examples/runtime_key_bindings/rust/main.rs`, `ui/main_window.slint` | `cargo run --manifest-path examples/runtime_key_bindings/rust/Cargo.toml` |
| safe-ui | Safety-critical: подмножество Slint SC (`Window`+`Image`+`TouchArea`, без текста/Timer/моделей), свой `Platform` (RGB8 framebuffer), FFI в C (`ffi/src/slint-safeui.h`), бэкенды desktop/esp32-s3-box | Rust (no_std) | `examples/safe-ui/app/{src/lib.rs,main.slint}`, `examples/safe-ui/ffi/src/lib.rs` | свой workspace; desktop: `examples/safe-ui/desktop` |
| servo | Servo WebEngine как WebView-компонент (wgpu, Linux/macOS/Windows/Android) | Rust | `examples/servo/src/{main.rs,webview/webview.rs}`, `ui/app.slint` | свой workspace, `cargo run` |
| slide_puzzle | Пятнашки (порт из Flutter): shuffle + проверка решаемости в Rust, анимации; в README сравнение LOC Slint vs Flutter | Rust, JS | `examples/slide_puzzle/{main.rs,slide_puzzle.slint}` | `cargo run -p slide_puzzle` |
| speedometer | Спидометр: conic-gradient, scale/rotation, кастомный шрифт | slint + Rust | `examples/speedometer/demo.slint`, `rust/lib.rs` | `cargo run -p speedometer` |
| sprite-sheet | Спрайтовая анимация из одного PNG | чистый slint | `examples/sprite-sheet/{demo.slint,SpriteSheet.slint}` | slint-viewer |
| system-tray | Трей: builtin `SystemTrayIcon` (icon/title/tooltip/visible), `Menu`/`MenuItem` (`checkable`, `activated`), `clicked`; в Rust проводка свойств между двумя компонентами, `hide()`/`show()`, `quit_event_loop()`; клик по иконке toggles окно | Rust, C++, JS, Python | `examples/system-tray/{main.rs,system-tray.slint}` | `cargo run -p system-tray` |
| todo | Todo: `ListView` + модель `TodoItem` из Rust, сортировка/фильтр, Popup, `@rust-attr(derive(Serialize, Deserialize))` на slint-структе | Rust, C++, JS, TS | `examples/todo/rust/{main.rs,lib.rs}`, `ui/todo.slint` | `cargo run --manifest-path examples/todo/rust/Cargo.toml` |
| todo-mvc | Todo по MVC: models/repositories/controllers в `rust/src/mvc/`, UI-адаптеры | Rust | `examples/todo-mvc/rust/src/{main.rs,ui.rs,mvc/}`, `ui/index.slint` | `cargo run --manifest-path examples/todo-mvc/rust/Cargo.toml` |
| uefi-demo | Slint без ОС в UEFI (`x86_64-unknown-uefi`, QEMU+OVMF) | Rust (no_std) | `examples/uefi-demo/{main.rs,demo.slint}` | `cargo build --manifest-path examples/uefi-demo/Cargo.toml --target x86_64-unknown-uefi` |
| virtual_keyboard | Своя экранная клавиатура: `VirtualKeyboardHandler` global + `Window::dispatch_event(WindowEvent::KeyPressed/KeyReleased)`; видимость по `TextInputInterface.text-input-focused` | Rust, C++, TS | `examples/virtual_keyboard/rust/main.rs`, `ui/{virtual_keyboard.slint,main_window.slint}` | `cargo run -p virtual_keyboard` |
| vtk | Интерактивная VTK-сцена (OpenGL) в текстуре рядом с виджетами; `gl_state.h` сохраняет GL-состояние | C++ | `examples/vtk/{main.cpp,vtk_view.cpp,app.slint}` | cmake; `SLINT_BACKEND=winit-femtovg` |
| wgpu_texture | WGPU-эффект (wgsl-шейдер) → текстура → `slint::Image` через `set_rendering_notifier` | Rust | `examples/wgpu_texture/{lib.rs,main.rs,scene.slint,shader.wgsl}` | `cargo run -p wgpu_texture` |

Паттерн входных точек multi-target примеров: lib+bin — `main.rs` форвардит в `lib.rs` (`printerdemo_lib::main()`, `usecases_lib`, `food_processor_lib`, `home_automation_lib`, `ffmpeg_lib`, `speedometer_lib`); wasm — `#[wasm_bindgen(start)]`, Android — `android_main` + `slint::android::init(app)`.

## Полезно для чат-приложения (Rust, desktop)

- **Список сообщений/скролл**: `examples/gallery/ui/pages/list_view_page.slint`, `examples/gallery/ui/pages/table_view_page.slint` + `examples/gallery/main.rs` (filter/sort), `demos/usecases/ui/widgets/card_list_view.slint` (карточки в ListView — профиль чата), `demos/usecases/ui/views/mail_view.slint` (сайдбар + список + просмотр — ближайший аналог чата), `examples/todo/ui/todo.slint` (ListView + мутации). Модели: `examples/7guis/crud.rs` (`map`/`filter`/`unfiltered_row`), `examples/imagefilter/rust/main.rs` (свой `impl slint::Model`).
- **Drag-and-drop** (перетаскивание файлов/карточек): `examples/dnd-kanban/{main.rs,kanban.slint}` — `DragArea`/`DropArea`/`DataTransfer` (`set_plain_text` для нативного drag, `set_user_data` для типизированного payload, `can-drop`/`dropped`).
- **System tray** (свернуть в трей, меню): `examples/system-tray/{main.rs,system-tray.slint}` — `SystemTrayIcon` + `Menu`, hide/show, `quit_event_loop`.
- **Кастомный title bar**: `examples/custom-titlebar/custom-titlebar.slint` — `no-frame`, `WindowMoveArea`, `resize-border-width`, свои min/max/close.
- **Асинхронность/сеть**: `examples/async-io/main.rs` (`slint::spawn_local` + reqwest — лёгкий вариант), `demos/weather-demo/src/weather/openmeteocontroller.rs` (отдельный Tokio runtime + `block_on` — для тяжёлого клиента), `examples/maps/main.rs` (асинхронная догрузка картинок). Внешний: cargo-ui (потоки).
- **Изображения/своя графика**: `examples/imagefilter/rust/main.rs`, `examples/plotter/main.rs` (Rust-буфер → `slint::Image`), `examples/wgpu_texture/lib.rs`, `examples/opengl_texture/main.rs` (`set_rendering_notifier`, импорт GPU-текстуры).
- **Клавиатурные сочетания**: `examples/runtime_key_bindings/rust/main.rs` (пользовательские шорткаты: `Keys::from_parts`/`to_parts`, персист в файл), `examples/virtual_keyboard/` (+ dispatch_event). В .slint — `@keys(...)`.
- **Сложный составной UI / навигация**: `demos/usecases/ui/` (views+widgets, диалоги, вирт. клавиатура, i18n), `examples/gallery/` (многостраничность + сайдбар), `demos/energy-monitor/ui/` (адаптив под 4 размера окна), `examples/iot-dashboard/main.slint` (дашборд).
- **Кастомные виджеты/визуал**: `examples/fancy_demo/main.slint` (виджеты с нуля, MDI), `examples/fancy-switches/SunMoonSwitch.slint`, `examples/speedometer/demo.slint`, `examples/carousel/ui/carousel.slint`, `examples/dial/dial.slint`, `examples/sprite-sheet/SpriteSheet.slint`, `examples/orbit-animation/orbiter.slint`, `examples/repeater/demo.slint`; layouts — `examples/layouts/*.slint`.
- **Каркас приложения**: multi-target lib+bin — `examples/todo/rust/`, `demos/printerdemo/rust/`; MVC бэкенда — `examples/todo-mvc/rust/src/`; фокус ввода — `examples/todo-mvc/ui/widgets/focus_touch_area.slint`; text input с доп. кнопками — `demos/usecases/ui/widgets/extended_line_edit.slint`.
- **Расширения**: web-движок — `examples/servo/`; встраивание в чужой цикл/движок — `examples/bevy/`; no_std/UEFI — `examples/uefi-demo/`, `examples/safe-ui/`.

MCU/специфика одной строкой: mcu-board-support (BSP плат), mcu-embassy (Embassy async), mcu-viewer (live-preview на устройстве), printerdemo_mcu + analogclock (no_std демо), uefi-demo (UEFI), safe-ui (Slint SC, FreeRTOS/esp-hal), zephyr-common (Zephyr-клей), C++ platform API — examples/cpp.

## Источники

- `demos/README.md`, `examples/README.md`, `demos/Cargo.toml`, `examples/Cargo.toml` (+ Cargo.toml примеров/демо — имена пакетов/бинарей)
- README всех демо (analogclock … weather-demo, incl. usecases/esp-idf) и всех примеров (7guis … wgpu_texture, bevy — все три) — полностью
- Выборочно код: system-tray, custom-titlebar, dnd-kanban, async-io, maps, gallery, native-gestures, runtime_key_bindings, 7guis/crud.rs, virtual_keyboard, todo (ui), layouts, memory, plotter, imagefilter, slide_puzzle, ffmpeg, gstreamer-player, bevy/slint-hosts-bevy, weather-demo (main.rs + grep tokio), usecases (app.slint, mail_view.slint), printerdemo, food-processor, home-automation, energy-monitor, analogclock, launcher — main/lib-файлы и главные .slint; tree.txt
