# Spider — память проекта

## Проект

- **Замысел** (со слов пользователя, 2026-12-06): высокопроизводительный чат — альтернатива Slack и клиентам на Electron / Mattermost. Всё на **Rust**: UI на **Slint**, client и backend.
- **Состояние на 2026-12-06**: инициализирован UI на **Slint 1.19.1** (рендерер только `femtovg`), дизайн по образцу Slack, тексты интерфейса на английском, минимум 1024×768. Работает на мок-бэкенде: вход по почте с выбором пространства (`artek-2026`, `artek-lounge`) и проверкой доступа. Слои: `src/model.rs` (домен) → `src/backend.rs` (`trait Backend`) → `src/mock_backend.rs` → `src/app.rs` (контроллер) → `src/presenter.rs` → `ui/state.slint` (`AppData` / `Actions`). Упоминания по `@` (сделаны 2026-12-06): список кому можно написать в чате даёт `Backend::mention_candidates`, синтаксис — `src/mentions.rs`, подсветку набираемых и заготовленных упоминаний делает `presenter` (в данных упоминание — простой текст, без разметки). Текст в сообщениях и полях профиля выделяется мышью. Описание — в `README.md`. Ветка разработки — `ui/v1`. Архитектура client/backend и протокол не обсуждались.
- **Решения по UI** (2026-12-06, со слов пользователя): программный рендер и Skia исключены — `default-features = false` + `renderer-femtovg`; один компонент сообщения для журнала, корня треда и ответов; треды только в каналах; профиль — слой справа (в окне шириной от 1440 px под него уступается место отдельной колонкой). Список имён по `@` — оверлей внутри композера, не `PopupWindow`: попап забирает фокус у поля ввода (см. [slint-window-layouts](slint/slint-window-layouts.md), «Фокус и клавиатура»).
- **Проверка UI**: `cargo run --example screenshots` — 39 сцен (`--until <имя>` — остановиться после сцены), снимки в `target/screenshots`. Инструмент открывает настоящее окно на рабочем столе пользователя на 20–30 секунд: предупреждать перед прогоном и не оставлять его висеть.
- **Окружение машины** (проверено 2026-12-06): Windows, Rust stable 1.100.1 (`x86_64-pc-windows-msvc`); расширение VS Code `slint.slint` установлено; `slint-viewer`, `slint-lsp`, `wasm-pack`, `cargo-generate`, `trunk` не установлены.
- **Где лежит память** (перенесена в репозиторий 2026-12-06, чтобы не зависеть от сессий агента): этот файл — в корне проекта; знания по Slint — в папке `slint/` (хаб `slint/SLINT.md` и 21 тематический файл `slint/slint-*.md`).
- **Как работать**: пользователь пишет по-русски — пояснения в файлах памяти по-русски, идентификаторы и код по-английски. Память наполняется по частям по запросу пользователя (первая часть — Slint). Знания по фреймворку не пересобирать заново: сначала тематический файл, затем точечный поиск по рецептам из [SLINT](slint/SLINT.md) §3.

## Как работать с кодом

Гайдлайны установлены 2026-12-06 при рефакторинге `src/`, `examples/` и `ui/`. Ориентиры — Rust API Guidelines, `clippy` и собственные советы Slint ([slint-agent-playbook](slint/slint-agent-playbook.md)).

### Rust

1. **Модуль — одна ответственность.** Данные отдельно от логики (`src/mock_backend/seed.rs`), движок отдельно от сценария (`examples/screenshots/main.rs` и `scenes.rs`); тесты модуля можно вынести в `<модуль>/tests.rs`. Файлов-тысячников нет.
2. **Минимальный публичный API.** Наружу только то, что нужно потребителю: `lib.rs` держит модули приватными и реэкспортирует `build`, `Backend`, `SignInError`, `MockBackend`.
3. **Неправильные состояния невозможны.** Тип вместо пары флагов и вместо `bool`-параметра: `enum Preference` вместо `favorite: bool`; `Viewer`, где сессия, её участник и каталог участников лежат вместе.
4. **Один источник истины.** Скоуп доступа — это членство в пространстве, без отдельной карты; имя пространства берётся из уже загруженного списка.
5. **Без лишних копирований и повторной работы.** Каталог участников строится один раз при входе; там, где раньше клонировали, — ссылки или `impl IntoIterator`; `Rc` — только когда владение действительно общее.
6. **Именованные константы с единицами** вместо магических чисел (`MILLIS_PER_MINUTE`, `SECONDS_PER_DAY`, `TICK`, `INK_LIMIT`); константы алгоритма — со ссылкой на источник (`civil_from_days`).
7. **Без `unwrap` и `expect` вне тестов и инструментов**, кроме инварианта — и тогда с сообщением, почему это инвариант. Без защиты от невозможного.
8. **Итераторы и `?`** вместо индексов и вложенных `match`; `let else` и ранний выход вместо вложенности.
9. **Документация** — `//!` у модуля и `///` на публичных элементах, только то, чего не видно из сигнатуры: единицы, порядок, для кого значение. В теле — только «почему», одной строкой.
10. **Доменная логика — в домене** (`Message::toggle_reaction` в `src/model.rs`), знания UI — в `presenter`, не в домене.
11. **Макрос — последний вариант.** Если `macro_rules!` требует трюков с гигиеной или спорит с `rustfmt`, — обычные замыкания.
12. **Нет мёртвому.** Неиспользуемые `derive`, функции, параметры, поля на границе с UI и абстракции «на всякий случай» удаляются.
13. **Тесты рядом с кодом**, именуются по поведению. При рефакторинге переносятся вместе с логикой, а не переписываются.

### Ошибки

- Ошибки библиотечного API — типизированные: `#[derive(Debug, thiserror::Error)]` и `#[error("…")]` у вариантов (`SignInError` в `src/backend.rs`).
- `anyhow` — только в приложении: `main.rs` делает `spider::run().context("…")`. Внутри библиотеки и в трейте `Backend` — без `anyhow`.
- Паниковать можно в тестах и в инструментах (`examples/`); на пути пользователя — `Result`.

### UI (`.slint`)

UI менять можно, когда это нужно. Каждое изменение проверяется (см. «Проверка изменений»).

1. **Токены — в `Theme`** (`ui/theme.slint`): цвета и всё, что повторяется или должно быть согласованным — шрифты, размеры контролов, иконок и аватаров, отступ панели, длительность hover-анимации. Число, которое что-то значит только внутри компонента, — именованное `private property` рядом с пояснением (`headroom`, `toolbar-gap`, `tail-slack`). Обычные `padding`, `spacing` и `border-width` литералами допустимы.
2. **Нет мёртвому коду**: неиспользуемые компоненты, свойства, callback'и, импорты и токены удаляются; неиспользуемое поле struct'а на границе с Rust (`ui/model.slint`) — вместе с его заполнением в `presenter`.
3. **Ассеты — исключение**: файлы в `ui/assets/` не удаляются как неиспользуемые, пользователь держит их для будущего UI; каждая иконка объявлена в `Icons` (со слов пользователя, 2026-12-06).
4. **Один источник истины**: путь к иконке написан один раз — в `Icons`; повторяющийся элемент — компонент (`Rule`, `VerticalRule`, `ChatList`); повторяющиеся условия — `private property` (`is-channel`).
5. **`export` — только тому, что используется в других файлах.**
6. **Комментарии — только «почему»**, одной–тремя строками, там, где без них код выглядит ошибочным: правила раскладки и доставки событий Slint, центрирование по умолчанию, заполняющие `Rectangle { horizontal-stretch: 1; }`. Что делает элемент — не комментируется.
7. Перед правкой раскладки или обработки событий — [slint-window-layouts](slint/slint-window-layouts.md), раздел «Правила box-раскладки и доставки событий».

### Проверка изменений

Перед сдачей работы:

1. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo build --release --all-targets` — без предупреждений.
2. `cargo run --example screenshots` — 39 сцен: состояние после каждого шага и пиксели для hover, попапов, списков, выделения и прокрутки. Указатель нельзя ставить в той же сцене, где менялся размер окна: новое окно появляется только на следующем такте.
3. **После рефакторинга или правки UI — пиксельное сравнение с прежней сборкой.** Сохранить прежний `screenshots.exe`, прогнать прежнюю и новую сборки подряд в одну минуту часов (иначе расходятся метки времени), сравнить PNG попиксельно. Это ловит то, что пропускают тесты и проверки состояния: так найдены потерянный счётчик непрочитанных в сид-данных и исчезнувший счётчик ответов у корня треда. Скрипты были в `target/tools/` (`diffshots.ps1` — сравнение, `compare_seed.py` — сверка литералов сид-данных); папка игнорируется git, при необходимости написать заново.
4. Новую сцену сначала гонять на неисправленном коде — она должна упасть. Сцена проходит вхолостую, когда проверяемое условие выполнено само собой (колесо над профилем с открытым тредом не может ничего прокрутить — за профилем нет чата).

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
