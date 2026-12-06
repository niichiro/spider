# Spider — память проекта

## Проект

- **Замысел** (со слов пользователя, 2026-12-06): высокопроизводительный чат — альтернатива Slack и клиентам на Electron / Mattermost. Всё на **Rust**: UI на **Slint**, client и backend.
- **Состояние на 2026-12-06**: инициализирован UI на **Slint 1.19.1** (рендерер только `femtovg`), дизайн по образцу Slack, тексты интерфейса на английском, минимум 1024×768. Работает на мок-бэкенде: вход по почте с выбором пространства (`artek-2026`, `artek-lounge`) и проверкой доступа. Слои: `src/model.rs` (домен) → `src/backend.rs` (`trait Backend`) → `src/mock_backend.rs` → `src/app.rs` (контроллер) → `src/presenter.rs` → `ui/state.slint` (`AppData` / `Actions`). Описание — в `README.md`. Ветка `ui/v1`, изменения не закоммичены. Архитектура client/backend и протокол не обсуждались.
- **Решения по UI** (2026-12-06, со слов пользователя): программный рендер и Skia исключены — `default-features = false` + `renderer-femtovg`; один компонент сообщения для журнала, корня треда и ответов; треды только в каналах; профиль — слой справа (в окне шириной от 1440 px под него уступается место отдельной колонкой).
- **Проверка UI**: `cargo run --example screenshots` — 21 сцена (`--until <имя>` — остановиться после сцены), снимки в `target/screenshots`. Инструмент открывает настоящее окно на рабочем столе пользователя на 10–20 секунд: предупреждать перед прогоном и не оставлять его висеть.
- **Окружение машины** (проверено 2026-12-06): Windows, Rust stable 1.100.1 (`x86_64-pc-windows-msvc`); расширение VS Code `slint.slint` установлено; `slint-viewer`, `slint-lsp`, `wasm-pack`, `cargo-generate`, `trunk` не установлены.
- **Где лежит память** (перенесена в репозиторий 2026-12-06, чтобы не зависеть от сессий агента): этот файл — в корне проекта; знания по Slint — в папке `slint/` (хаб `slint/SLINT.md` и 21 тематический файл `slint/slint-*.md`).
- **Как работать**: пользователь пишет по-русски — пояснения в файлах памяти по-русски, идентификаторы и код по-английски. Память наполняется по частям по запросу пользователя (первая часть — Slint). Знания по фреймворку не пересобирать заново: сначала тематический файл, затем точечный поиск по рецептам из [SLINT](slint/SLINT.md) §3.

## Указатель памяти

- [SLINT](slint/SLINT.md) — хаб знаний по Slint: версии, индекс файлов, рецепты поиска, минимальное ядро (сетап Rust, основы `.slint`, Rust↔UI, проверка UI, Windows), что применять в чате. Начинать с него для любой задачи по UI
- [slint-agent-playbook](slint/slint-agent-playbook.md) — официальные рекомендации Slint для AI-агентов: рабочий процесс, частые ошибки, события и меню, темы, interop, отладка и MCP, лицензии
- [slint-lang-core](slint/slint-lang-core.md) — нормативная спецификация языка `.slint`: свойства, bindings, callbacks, функции, операторы, struct/enum, globals, import/export, разрешение имён
- [slint-lang-concepts](slint/slint-lang-concepts.md) — guide по языку: реактивность, editions, модели и `for`, states, макеты; туториал на Rust
- [slint-lang-dynamics](slint/slint-lang-dynamics.md) — анимации, states/transitions, `for`/`if`, `@children`, когда пересчитывается binding
- [slint-lang-types](slint/slint-lang-types.md) — типы свойств, единицы, цвета, строки, изображения, массивы; `Math`, встроенные функции, enum и struct
- [slint-builtins](slint/slint-builtins.md) — встроенные элементы: Rectangle, Image, Text, StyledText, Path, TouchArea, Flickable, жесты, DragArea/DropArea, FocusScope, TextInput, Timer
- [slint-window-layouts](slint/slint-window-layouts.md) — Window, Dialog, PopupWindow, ContextMenuArea, Tooltip, SystemTrayIcon, WindowMoveArea; GridLayout и другие layout-элементы
- [slint-std-widgets](slint/slint-std-widgets.md) — виджеты std-widgets (Button, ListView, ScrollView, LineEdit, TextEdit, …), `Palette`, `StyleMetrics`, стили
- [slint-material](slint/slint-material.md) — Material Design 3 для Slint: подключение, все компоненты, темизация, галерея
- [slint-rust-api](slint/slint-rust-api.md) — крейт `slint`: Cargo-фичи, `slint!`, типы, сгенерированный код, ComponentHandle, Global, Weak, event loop, потоки
- [slint-rust-setup](slint/slint-rust-setup.md) — Cargo.toml и build.rs, `slint-build`, `slint-project.json`, шаблоны, сторонние библиотеки
- [slint-rust-data](slint/slint-rust-data.md) — модели (VecModel, Filter/Map/SortModel), Property, Callback, Timer, SharedString, StyledText
- [slint-rust-graphics](slint/slint-rust-graphics.md) — Image, SharedPixelBuffer, Color, Brush, PathData, шрифты
- [slint-rust-window-platform](slint/slint-rust-window-platform.md) — Window, Platform/WindowAdapter, события мыши и клавиатуры, Key, accessibility, DataTransfer, меню
- [slint-guide-dev](slint/slint-guide-dev.md) — лучшие практики, свои контролы, отладка, drag-and-drop, фокус, шрифты, переводы, UI-тестирование
- [slint-experimental](slint/slint-experimental.md) — экспериментальные фичи языка и способ их включения
- [slint-tooling](slint/slint-tooling.md) — slint-lsp, slint-viewer, live preview, `slint-project.json`, настройка редакторов, Figma
- [slint-platforms](slint/slint-platforms.md) — Windows/Linux/macOS, упаковка (MSIX/Flatpak/DMG), Web/Wasm, бэкенды и рендереры
- [slint-demos-examples](slint/slint-demos-examples.md) — карта `demos/` и `examples/` репозитория Slint и подборка «что смотреть для чата»
- [slint-internals](slint/slint-internals.md) — устройство Slint изнутри: компилятор, bindings, layout, события, текст
- [slint-ecosystem](slint/slint-ecosystem.md) — лицензии, платформы, FAQ, карта репозитория, CHANGELOG 1.16–1.19.1, helper_crates
