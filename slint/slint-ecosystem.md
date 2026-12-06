---
name: slint-ecosystem
description: Справочник по экосистеме Slint — лицензии, платформы, FAQ, карта репозитория, релизы и CHANGELOG 1.16–1.19.1; читать, когда нужно понять «что такое Slint вокруг API».
metadata:
  type: reference
---

Что здесь: конспект верхнеуровневых документов репозитория slint-ui/slint (master, c841fb4, 2026-12-05; в разработке 1.20.0, последний релиз 1.19.1): позиционирование, лицензирование, платформы, FAQ, карта репозитория, digest CHANGELOG 1.16 → 1.19.1, сборка/тесты/релизы, helper-крейты, безопасность (Slint SC).
Когда читать: выбор лицензии, доступность фич по версии, поиск папки/инструмента в репо, платформы и nightly. Язык и API — [slint-lang-concepts](slint-lang-concepts.md), [slint-rust-api](slint-rust-api.md); платформы подробно — [slint-platforms](slint-platforms.md); внутренности — [slint-internals](slint-internals.md); практика агента — [slint-agent-playbook](slint-agent-playbook.md).

## 1. Позиционирование и возможности

Slint — open-source декларативный GUI-тулкит для нативных UI «любых устройств». UI пишется в `.slint` (DSL), логика — на Rust, C++, JavaScript или Python. Диапазон: десктоп, мобильные (Android/iOS), embedded Linux, МК (STM32, ESP32, RP2040).

Имя = цели: **S**calable (адаптивность, кросс-платформенность, несколько языков), **L**ightweight (минимум памяти/CPU), **I**ntuitive (для дизайнеров и разработчиков), **N**ative (компиляция в машинный код, полный доступ к OS API/CPU/GPU/периферии). Плюс: отделение UI от логики (дизайнеры работают параллельно), тулинг (Live Preview, редакторы, Figma to Slint plugin), стабильный 1.x API.

Архитектура: `.slint` компилируется AOT (lexing → parsing → optimization → code generation); выражения — чистые функции (инлайнинг, удаление константных свойств). Генераторы: C++ (заголовок), Rust (код), интерпретатор для динамики. Компоненты/элементы/свойства лежат в одном регионе памяти (меньше аллокаций). Рендереры (compile-time): `femtovg` (OpenGL ES 2.0), `skia`, `software` (CPU, без зависимостей); `qt` style (QStyle) — если Qt установлен.

Тулинг: LSP (`tools/lsp`; bundled в VS Code extension `editors/vscode`), `slint-viewer` (`--auto-reload`), SlintPad (slintpad.com, `tools/slintpad`), Figma to Slint plugin. Шаблоны: slint-rust/cpp/nodejs/python-template (github.com/slint-ui).

Источник: README.md

## 2. Модель лицензирования

Slint framework — под **любой из трёх лицензий на выбор**:

| Лицензия | Файл | Смысл |
|---|---|---|
| Royalty-free 2.0 | `LICENSES/LicenseRef-Slint-Royalty-free-2.0.md` | Бесплатно для проприетарных **desktop/mobile/web**; embedded исключён |
| GNU GPLv3 | `LICENSES/GPL-3.0-only.txt` | Бесплатно для open source, включая embedded |
| Commercial 3.0 | `LICENSES/LicenseRef-Slint-Software-3.0.md` | Проприетарные приложения, включая embedded; планы: slint.dev/pricing |

Документация и примеры — MIT (можно в любой проект). Лицензия каждого файла — в заголовке (SPDX) или `REUSE.toml` (REUSE-трекинг); полные тексты — в `LICENSES/`. Вклады — под MIT-0, права остаются у автора.

Определения (LICENSE.md): **Embedded System** = «computer system designed to perform a specific task within a larger mechanical or electrical system».

Практика: open-source → GPLv3 бесплатно везде (свои файлы могут быть MIT/Apache-2.0). Проприетарное → Royalty-free (бесплатно при раскрытии использования Slint — виджет `AboutSlint` или бейдж) или Commercial (без раскрытия). Embedded — всегда Commercial.

Обязательства Royalty-free (FAQ): виджет [`AboutSlint`](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/misc/aboutslint/) в About-экране/диалоге из главного меню (или на splash), ЛИБО бейдж «Made with Slint» на публичной странице загрузки. Ограничения: не распространять Slint отдельно от приложения, не использовать в embedded, не экспонировать API Slint, не убирать лицензионные уведомления.

Для «spider» (проприетарный desktop-чат): Royalty-free подходит бесплатно при выполнении обязательства `AboutSlint`/бейдж.

Источник: README.md, LICENSE.md, FAQ.md

## 3. Платформы и окружения

| Категория | Детали |
|---|---|
| Десктоп | Windows, macOS, Linux (X11/Wayland через winit; опц. Qt-бэкенд) |
| Мобильные | Android, iOS (C++ тоже с 1.19; UIScene lifecycle обязателен для iOS 27+) |
| Web | WebAssembly (C++ через Emscripten с 1.19; WebGL/WebGPU) |
| Embedded Linux | LinuxKMS-бэкенд (DRM/KMS, опц. libseat/libinput, `SLINT_DRM_MODE`); Torizon OS (Docker, GPU-варианты i.MX8/AM62/i.MX95) |
| Микроконтроллеры | STM32, ESP32 (ESP-IDF компонент на components.espressif.com), RP2040; `no_std` software-рендерер |
| Skia-бинарники (prebuilt) | Windows MSVC x86_64; Linux x86_64/aarch64 (Ubuntu 16+, CentOS 7/8); macOS x86_64/aarch64; Android aarch64/x86_64; iOS aarch64/x86_64; wasm32-unknown-emscripten |

Бэкенды (`internal/backends`): winit (дефолт на всех платформах с 1.16), qt, linuxkms, android-activity, testing (headless, встроенный MCP-сервер). Рендереры (`internal/renderers`): femtovg, skia, software, anyrender + экспериментальный vello (с 1.18).

Qt не нужен (docs/install_qt.md) — только для нативного вида виджетов (qt style); Qt ≥ 5.15, `qmake` в PATH или `QMAKE`; отключение — `SLINT_NO_QT=1`. Cross-компиляция: `cross` + образы `ghcr.io/slint-ui/slint/<target>`; у `*-linux-gnu*` целей нужен glibc ≥ 2.35.

Источник: README.md, docs/building.md, docs/install_qt.md, docs/torizon.md, CHANGELOG.md, tree.txt

## 4. FAQ

**General**
- *Why a domain specific language?* — Декларативный DSL лучше всего описывает UI; строго типизированные биндинги позволяют инструментам анализировать и оптимизировать.
- *Bindings for my favorite language?* — Поддерживаются Rust (язык реализации), C++, JavaScript, Python; это основа для биндингов большинства типов языков.

**Licensing**
- *Мой код может остаться MIT?* — Да, свои файлы — MIT/Apache-2.0 при любой лицензии Slint; произведение в целом — GPLv3 (open source) или Royalty-free/Commercial.
- *Кому подходит Royalty-free?* — Desktop/mobile/web-разработчикам без copyleft-компонентов.
- *Обязательства?* — `AboutSlint` или бейдж (см. раздел 2).
- *Ограничения?* — Нет standalone-распространения Slint, нет embedded, нет экспонирования API Slint, не трогать уведомления.
- *Что считается embedded?* — Система, выполняющая конкретную задачу внутри большей механической/электрической системы (экран прибора, POS, панель авто). Приложение на компьютере/телефоне пользователя — НЕ embedded.
- *MIT-приложение форкнули?* — Форкер выбирает любую из трёх лицензий Slint.
- *Модификации Slint?* — Никаких ограничений: любая лицензия или без публикации.
- *Отзыв лицензий?* — Есть открытое обязательство (open-source pledge в CONTRIBUTING.md) держать royalty-free лицензию.
- *GPLv3: моя программа тоже GPLv3?* — Нет, любая GPL-совместимая лицензия.
- *MIT + Slint GPLv3 → проприетарный форк?* — Да, при покупке Slint proprietary-лицензии либо удалении зависимости.
- *Как разрешить проприетарное распространение?* — Заметка в лицензии о покупке Slint proprietary-лицензии или удалении зависимости.
- *Лицензия combined work?* — Модули MIT, произведение целиком — GPL.
- *Commercial options / Support?* — slint.dev/pricing; поддержка — slint.dev/pricing#support.

Источник: FAQ.md

## 5. Карта репозитория

| Путь | Назначение |
|---|---|
| `api/` | Языковые API: `rs` (slint, slint-build, slint-macros), `cpp`, `node`, `python`, `slint-sc` (safety), `wasm-interpreter` |
| `internal/` | Реализация: `compiler` (syntax-тесты в `tests/syntax/`), `core` (рантайм), `core-macros`, `interpreter`, `renderers` (femtovg, skia, software, anyrender), `backends` (winit, qt, linuxkms, android-activity, testing, selector), `common`, `editor-preview`, `live-preview` |
| `tools/` | `lsp`, `viewer`, `slintpad`, `compiler` (slint-compiler), `tr-extractor`, `figma-inspector`, `figma_import`, `editor`, `headless`, `slint-sc-coverage` |
| `editors/` | `vscode`, `zed`, `kate`, `sublime`, `tree-sitter-slint` |
| `examples/`, `demos/` | Примеры и демо (printerdemo, energy-monitor, todo, weather-demo…); отдельные Cargo-воркспейсы |
| `tests/` | Интеграционные драйверы (rust/cpp/interpreter/nodejs/typescript/python/screenshots/doctests); отдельный воркспейс |
| `ui-libraries/` | Виджет-библиотеки вне компилятора: `material` |
| `helper_crates/` | `const-field-offset`, `vtable` (раздел 9) |
| `docs/` | Astro-сайт DSL-доков, deep-dive `development/`, процессы `internal/`, `safety/`, доки C++/Node/Python |
| `ai-plugins/` | Slint skill + MCP preview-сервер для AI-ассистентов (Claude Code, Codex, VS Code Agents, Antigravity, Cursor); nightly-зеркало slint-ui/ai-plugins-nightly |
| `scripts/`, `xtask/` | Скрипты (publish.sh, иконки/пакеты) и `cargo xtask` (REUSE, cbindgen-заголовки, npm) |
| `docker/`, `cmake/`, `logo/`, `.github/` | Cross-образы, CMake-модули, логотипы, CI-workflows |
| Корень | `Cargo.toml` (workspace), `AGENTS.md`/`CLAUDE.md` (инструкции AI), `CHANGELOG.md`, `FAQ.md`, `LICENSE.md`, `REUSE.toml`, `Cross.toml`, `CMakeLists.txt` (C++ build), `SECURITY.md` |

Воркспейсы: корневой + `examples/`, `demos/`, `tests/`, `ui-libraries/material/`, `editors/zed/`; общий `target/` (быстрее rust-analyzer); выбор — `--manifest-path <dir>/Cargo.toml`.

Источник: README.md, CONTRIBUTING.md, AGENTS.md, docs/development.md, docs/building.md, docs/readme.md, tree.txt

## 6. Digest CHANGELOG

Unreleased-секции выше 1.19.1 в снапшоте нет — верх файла сразу 1.19.1.

**1.19.1 (2026-11-24, patch)** — AI plugins: Codex inline-preview; в Codex/Claude Code/Copilot агент компилирует и рендерит Slint и видит скриншот; `slint` crate включает Slint agent skill. Фиксы: two-way биндинги к полям моделей с `_`; multiline TextInput не выделяет всё по Tab; ListView; SystemTrayIcon (Windows после перезапуска Explorer); software-рендерер паника на rounded `Clip` > 32767px; FemtoVG текст; SVG `image-fit: cover`; Qt input methods; winit scale-смена; Android колесо. Python: `Window.take_snapshot()`.

**1.19.0 (2026-11-16)**
- **Editions**: `edition` в `slint-project.json` или настройках сборки (`CompilerConfiguration::with_edition()`); новый файл проекта `slint-project.json` (main file, пути, experimental features). Experimental features — через `SLINT_ENABLE_EXPERIMENTAL_FEATURES` (breaking: C++ `SLINT_FEATURE_EXPERIMENTAL` их больше не включает).
- `Image` играет анимированные GIF/PNG/WebP; reduced-motion (Windows/Android); шрифты в фоне (быстрый старт).
- Layout (edition 1.19): `if`/`for`-элементы и наследники layout учитываются в размере родителя и content-size Flickable/ScrollView; чтение `padding-left`/`spacing-horizontal` возвращает `padding`/`spacing`; фиксированный `width`/`height` отдаёт preferred size.
- Язык: `@deprecated("message")`; `Flickable.scroll-to()`; `ensure-visible()` у любого элемента; `Rectangle.backdrop-blur` (Skia/FemtoVG); `Path.stroke-dash-array/-offset`; `has-selection` у текстовых вводов; `StyledText.selectable` + select/copy; `MenuItem.role` (macOS); `@radial-gradient` c `ellipse`; `angle-interpolation`; `animate *` в transitions; diagnostics уровня info + подсказки имён.
- Рендереры: software — drop shadows, text stroke, градиенты на Path, цветные emoji, rounded `Clip`, дизеринг RGB565; FemtoVG — inset drop shadows, WGPU `require_d3d/vulkan/metal`; Vello на WGPU 30; feature `renderer-skia-software` (CPU-only Skia); LinuxKMS — колесо/тачпад, leased DRM, `SLINT_DRM_MODE`.
- Rust: **MSRV 1.95**; breaking — Skia на Vulkan требует `COPY_SRC|COPY_DST` usage; `Image::from_rgb565/from_gray8`; `unstable-fontique-012`; `slint!` предупреждает без `#[edition = "1.19"]`; меньше кода, быстрее компиляция больших UI.
- C++: web (Emscripten) и iOS поддержка; `slint::select_backend()`; breaking — namespace с префиксом `slint` отвергается.
- Node: breaking — Node ≥ 22.18, без deep imports; `.slint` как ES modules + TS-декларации; `slint-ui/esbuild`; Filter/Sort/ReverseModel, `Model.map()`.
- Python: `slint.loader`; Map/Reverse/Filter/SortModel; breaking — `Color()` парсит как `.slint`.

**1.18.1 (2026-09-21, patch)** — фиксы паник компилятора (nested repeater, удаление своей строки), FlexboxLayout, min-height вложенных layout; Flickable тачпад; iOS: Metal вместо software, 120 Гц; подсветка `@keys`/`@markdown`.

**1.18.0 (2026-09-16)**
- FemtoVG WGPU на WGPU 30 и на WebAssembly (WebGPU + WebGL fallback); **экспериментальный Vello-рендерер** (`renderer-vello`, `SLINT_BACKEND=winit-vello|linuxkms-vello`).
- WASM: картинки декодирует браузер (меньше бинарник; `.svgz` не поддерживается), CSP без `unsafe-eval`. Qt: нативный drag-and-drop между приложениями (DragArea).
- Язык: **`FlexboxLayout`** (с переносом); per-item `cross-axis-self-alignment`, `layout-order`; default-значения полей структур (`struct Player { name: string = "unknown" }`); `push/remove/insert` на массивах/моделях (+ Model API во всех языках); `string.starts-with()/ends-with()/replace-all()`; **`spring` easing**; `WindowMoveArea`; `window-title-bar` accessible role; `Path.point-at()/angle-at()`; `input-method-hints`; `max-lines`, `line-height-factor`; `Platform.uses-mock-data`; `Flickable.mouse-drag-pan-enabled`; **`viewport-*` → `content-*`** (старые имена — deprecated aliases); динамический `z`; вывод enum/color литералов из типа; `Window.close()` возвращает bool, `x`/`y` deprecated.
- Rust: `unstable-wgpu-30` (+`slint::wgpu_30`), `unstable-wgpu-28` удалён; fontique 0.11; `slint::update_all_translations()`; `Window::dispatch_event_with_result()`; `Image::load_from_data()`; `SharedVector::remove/insert`; `Keys::to_parts()`; `SkiaWGPU29/30Renderer` (deprecated `SkiaWGPURenderer`); `renderer-skia-vulkan` на macOS (MoltenVK); `backend-linuxkms-libseat/-libinput`; `DataTransfer` несёт пути файлов; slint-build: эмбеддинг ресурсов за feature `renderer-software`, доп. форматы — `image-default-formats`.
- C++: `Image::load_from_data()`, `Keys::to_parts()`, `SLINT_FEATURE_SYSTEM_TRAY`. Node: `Window.dispatchEvent`, интеграция event loop на Windows, musl. Python: SIGINT прерывает event loop, musl-колёса.
- Tooling: LSP rename с заменой Rust/C++ аксессоров; MCP (scroll/pointer-инструменты, стабильные handles); `cargo install slint-compiler` (crates.io и npm); Antigravity.

**1.17.1 (2026-07-07, patch)** — фиксы: паника на `Palette.color-scheme` при init глобала; text elision; GridLayout вне диапазона; winit Wayland стартовый размер; Skia мерцание WGPU-текстур macOS; iOS фокус по release тапа.

**1.17.0 (2026-06-24)**
- WGPU 29 (`unstable-wgpu-29` вместо `-27`/`-28`, `slint::wgpu_29`); fontique/parley 0.10; `for`/`if` инстанцируются eagerly; iOS dark/light theme; дефолтный шрифт из системных настроек (Windows/Linux).
- Язык: **`SystemTrayIcon`**; **`DragArea`/`DropArea`** + `data-transfer`; **`Tooltip`**; `Window.minimized/maximized`, `close()`, `hide()`; `drop-shadow-spread`, `inner-shadow-*` (только Skia); `cross-axis-alignment` у боксовых layout; **two-way биндинги к строкам моделей**; глобал реализует callback другого глобала (two-way alias); `accessible-orientation/live-region`; `animate: enabled`; float↔string по локали (`Platform.decimal-separator`); `InputType.search`; градиенты с `at <x> <y>`; `TextInput.undo()/redo()`; deprecated явный `init()`.
- Widgets: **`RadioGroup`**.
- Rust: MSRV 1.92; `SkiaWGPURenderer`; `StyledText`-структура (runtime markdown); публичный API `keys`; кэш expansion `slint!` для rust-analyzer.
- Tooling: **MCP-сервер**; `slint-viewer --remote/--screenshot/--check` (viewer на iOS/Android).

**1.16.1 (2026-04-23, patch)** — фиксы eliding, ComboBox, macOS нативное меню (muda), LinuxKMS+wgpu. Rust breaking: `KeyEvent`/`KeyboardModifiers` — `#[non_exhaustive]`.

**1.16.0 (2026-04-16)**
- **winit — дефолтный бэкенд везде** (Qt больше не дефолт на Linux); **Fluent — дефолтный стиль везде**.
- Язык: **шорткаты** (`KeyBinding`, тип `keys`, `@keys(...)`, `MenuItem.shortcut`, printable keys); **`StyledText`** (элемент/тип/`@markdown(...)`); **`ScaleRotateGestureHandler`** (pinch); `Path::fit`; `TextHorizontalAlignment.start/end`; `Platform.open-url`; `FontWeight`; `data:`-URL в `@image-url()`.
- Рендереры: LinuxKMS + WGPU; software: `software-renderer-path` (Path в no_std), swash-глифы; Skia subpixel positioning. WASM: буфер обмена по умолчанию, шрифт Inter. ContextMenuArea — нативное меню на macOS.
- Rust: `FemtoVGWGPURenderer`; serde для `ModelRc`; `slint::Weak` для глобалов; `open_url` в `Platform`; fontique 0.8. C++: `slint::language`, key-константы. Node: napi-rs 3.0. Python: `slint.language`.

Источник: CHANGELOG.md (строки 1–1030, до версии 1.15)

## 7. Сборка, тестирование, релизы

Сборка: Rust ≥ 1.95; `cargo build`/`cargo test`. Windows — MSVC-тулчейн + Build Tools; symlinks ⇒ `git clone -c core.symlinks=true`. Linux — xcb, xkbcommon, fontconfig, openssl (опц. Qt/FFmpeg/GStreamer). C++ — cmake ≥ 3.21, C++20; Node — pnpm, Node ≥ 22.18. Tooling разработчика — `mise`; хуки pre-commit/pre-push. 5 воркспейсов с общим `target/` — помнить про `--manifest-path`.

Тесты (docs/testing.md): syntax-тесты (ошибки аннотируются `> <error` в комментариях `.slint`; обновление `SLINT_SYNTAX_TEST_UPDATE=1`); driver-тесты — один набор кейсов `tests/cases` через rust/cpp/interpreter/nodejs/typescript/python драйверы, вход `tests/run_tests.sh <driver> [<filter>]`, фильтры `SLINT_TEST_FILTER`/`SLINT_TEST_STYLES`, проверка `out property <bool> test`; screenshot-тесты (software/skia vs эталоны, `SLINT_CREATE_SCREENSHOTS=1`); doctests; testing-бэкенд содержит MCP-сервер (feature `mcp`, `SLINT_MCP_PORT`).

Релизы (processes/release/nightly-release-notes/release-artifacts.md):
- Minor каждые пару месяцев; за неделю — ветка `pre-release/<x.y>` + «Call for testing» через nightly; только недестабилизирующие багфиксы (`git cherry-pick -x`); патчи по тегу `candidate-for-bugfix-release`.
- **Nightly**: ежедневный GitHub Action → release `nightly` + docs/wasm на snapshots.slint.dev/master. Rust: `[patch.crates-io] slint = { git = "https://github.com/slint-ui/slint", branch = "master" }` (все Slint-зависимости на одной ревизии); npm `slint-ui@nightly`; VS Code «Slint (Nightly)»; AI-плагины — slint-ui/ai-plugins-nightly.
- Артефакты: C++ SDK (Linux x86-64/arm64/armhf, Windows MSVC x64/arm64), шаблоны STM32 (H747I-DISCO, H735G-DK), slint-lsp/slint-viewer (Linux x86-64/aarch64/armv7, Windows x64/aarch64, macOS universal), VS Code extension (+open-vsx), Android viewer (Google Play, F-Droid воспроизводимая сборка), PyPI (slint/briefcase/slint-compiler, ручной approve), npm, ESP-IDF, ветки `release/x`/`release/x.y`.
- CHANGELOG в PR не правится: пишется из git log, значимое помечается трейлером `ChangeLog: <text>`. Helper-крейты бампаются перед релизом, публикуются `scripts/publish.sh` (trusted publishing).

Источник: docs/building.md, docs/testing.md, docs/development.md, docs/internal/processes.md, docs/internal/release.md, docs/nightly-release-notes.md, docs/release-notes.md, docs/release-artifacts.md, docs/internal/writing-style-guide.md

## 8. Прочие docs-файлы (кратко)

- `docs/development.md` — гайд разработчика: mise-окружение, хуки; карта `internal/`/`api/`/`tools/`/`editors/` — в AGENTS.md; описаны `helper_crates`, `tests`, `examples`/`demos`, `ui-libraries`, `xtask`, `ai-plugins` (skill + MCP preview, nightly/release зеркала); Rust→C++ биндинги (cbindgen по `ffi`-модулям `#[cfg(feature = "ffi")]`, corrosion); линейная история, rebase/squash.
- `docs/building.md` — сборка: зависимости по ОС, таблица Skia-бинарников, воркспейсы, C++/Node сборки, cross через `cross` + ghcr-образы, slint-viewer, генерация доков (rustdoc с RUSTDOCFLAGS, Astro/Starlight, Doxygen).
- `docs/readme.md` — карта папки docs; `docs/development/` — deep-dive по подсистемам.
- `docs/release-notes.md` — шаблон заметок patch-релиза (как обновиться: cargo update / GIT_TAG / npm update / idf.py / uv lock).
- `docs/nightly-release-notes.md` — шаблон nightly: подключение master для всех языков, VS Code nightly, AI-плагины, ссылки на snapshots.
- `docs/release-artifacts.md` — шаблон списка артефактов (C++ SDK, STM32-шаблоны, slint-lsp/slint-viewer).
- `docs/embedded-tutorials.md` — пустой шаблон embedded-туториала (limitations/prerequisites/develop/debugging/conclusion; Wayland, X-Windows, glibc, d-bus).
- `docs/install_qt.md` — Qt не нужен кроме qt style; см. раздел 3.
- `docs/ios.md` — slint-viewer для TestFlight: CI даёт unsigned `.xcarchive` (workflow `slint_tool_binary.yaml`, input `ios`), подписание локально (`xcodebuild -exportArchive` + API key `.p8`); App ID `dev.slint.slint-viewer`.
- `docs/torizon.md` — демо на Torizon OS в Docker (arm64/imx8/am62/imx95; linux/kms без Weston); автозапуск через `/var/sota/storage/docker-compose/`; демо: energy-monitor (дефолт), printerdemo, todo, home-automation и др.
- `docs/internal/processes.md` — mono-repo (весь продукт здесь); REUSE-лицензии; коммиты `area: что`, без `feat:`/`fix:`; ветки `<dev>/<feature>`, защищённые master/`feature/*`, trusted-with-git; squash/rebase merge; CI на PR и push; nightly; планирование — Initiatives + Project Boards.
- `docs/internal/triage.md` — area-лейблы `a:` с кодами (mX,bY); bug/enhancement/good first issue/needs info/need triaging; ответ ~1 рабочий день; задачи < 1 часа — сразу.
- `docs/internal/release.md` — чек-лист релиза: зависимости, версии в доках, pre-release ветка, артефакты, PyPI/Google Play/ESP-IDF/zed/Figma, post-release (docs.rs, F-Droid, versions.json).
- `docs/internal/writing-style-guide.md` — стиль всех текстов: кратко/ясно/прямо, American English, ≤ ~25 слов, предложение — строка; комментарии в коде — только внешняя информация; диагностики actionable, без точки; `ChangeLog:`-трейлер вместо правок CHANGELOG.md в PR; порядок табов: Rust, C++, NodeJS, Python / Windows, macOS, Linux, Android, iOS.

Источник: перечисленные файлы в docs/ и docs/internal/

## 9. helper_crates: const-field-offset и vtable

Оба — MIT OR Apache-2.0, `no_std`, на crates.io (const-field-offset 0.2.1, vtable 0.5.2), в корневом workspace, но «не строго Slint» (docs/development.md) — могли бы переехать в свои репозитории.

**const-field-offset**: derive `FieldOffsets` для `#[repr(C)]`-структур — ZST `FIELD_OFFSETS` с `const fn`-методом на поле, возвращающим `FieldOffset<T, field>` (реэкспорт из крейта `field-offset`). `#[pin]` — проекция pinned-полей (запрещает `Unpin`/`Drop`; `#[pin_drop]` + trait `PinnedDrop`); `compose_field_offsets` — const-композиция. Смысл — константные смещения полей pinned-компонентов.

**vtable**: макрос `#[vtable]` по структуре `<Trait>VTable` (repr(C); член `drop` — деструктор) генерирует трейт и: `VRef`/`VRefMut`/`VBox` — fat-указатели «(vtable, object)» (аналоги `&dyn`/`Box<dyn>`); `VRc`/`VWeak` — `Rc`/`Weak` через vtable; константы в vtable, включая `VOffset<Base, T>` (offset+vtable, применение к базе даёт `VRef` на поле); `new_vref!`, `downcast` по адресу статической vtable, `XxxVTable_static!`. Зависимости: vtable-macro, const-field-offset, stable_deref_trait, portable-atomic. Макрос применяется к VTable-структуре, чтобы `cbindgen` видел раскладку — основа Rust↔C++ FFI (docs/development.md).

Использование в репо (grep): почти всё `internal/core` — `item_tree.rs`, `items.rs`, `window.rs`, `properties.rs`, `rtti.rs`, `accessibility.rs`, `component_factory.rs`, `menus.rs`, `graphics/image.rs` (+wgpu_29/30), `model/repeater.rs` и др.; плюс `api/rs/slint/private_unstable_api.rs` (doc-hidden, используется сгенерированным кодом).

**Вердикт для прикладного Rust-разработчика («spider»)**: крейты НЕ нужны. Это внутренняя инфраструктура (pinned-компоненты, FFI для C++, erased-биндинги); в публичном API `slint` не фигурируют — только через `#[doc(hidden)] private_unstable_api` без гарантий стабильности. Для кастомных платформенных абстракций есть публичный `slint::platform` ([slint-platforms](slint-platforms.md)).

Источник: helper_crates/const-field-offset/{Cargo.toml,src/lib.rs}, helper_crates/vtable/{Cargo.toml,src/lib.rs,README.md}, docs/development.md, api/rs/slint/private_unstable_api.rs, Cargo.toml

## 10. Функциональная безопасность (Slint SC)

Slint SC — подмножество Slint для safety-relevant ПО по ISO 26262 до ASIL B; ещё не выпущено и не сертифицировано, документы — work in progress. Пакет квалификации: User Manual, Reference (язык/элементы/API кода с `\sc`), Safety Plan, Tool Evaluation Report (компилятор и `slint-sc-coverage`), Runtime Safety Documentation, Qualification Report (тесты, traceability, coverage без исключений), Norm Mapping на ISO 26262. Сайт — Astro Starlight в `docs/safety/`; offline-пакет `pnpm package`; крейт — `api/slint-sc`.

Источник: docs/safety/README.md, docs/safety/src/content/docs/index.mdx, AGENTS.md

## Связанные файлы

[slint-platforms](slint-platforms.md) — платформы/бэкенды/рендереры детально; [slint-internals](slint-internals.md) — устройство компилятора и рантайма; [slint-agent-playbook](slint-agent-playbook.md) — приёмы работы AI-агента; [slint-rust-setup](slint-rust-setup.md), [slint-tooling](slint-tooling.md) — настройка проекта и тулинг.

## Источники

- README.md, LICENSE.md, FAQ.md, CONTRIBUTING.md, AGENTS.md
- CHANGELOG.md (строки 1–1030: 1.19.1 … 1.15.1)
- docs/readme.md, docs/development.md, docs/building.md, docs/testing.md
- docs/release-notes.md, docs/nightly-release-notes.md, docs/release-artifacts.md
- docs/embedded-tutorials.md, docs/install_qt.md, docs/ios.md, docs/torizon.md
- docs/internal/processes.md, docs/internal/triage.md, docs/internal/release.md, docs/internal/writing-style-guide.md
- docs/safety/README.md, docs/safety/src/content/docs/index.mdx
- helper_crates/const-field-offset/{Cargo.toml,src/lib.rs}
- helper_crates/vtable/{Cargo.toml,src/lib.rs,README.md}
- api/rs/slint/private_unstable_api.rs (точечно), tree.txt (карта репо)
