---
name: SLINT
description: Хаб знаний по Slint для проекта spider — версии и снимок, индекс
  тематических файлов slint-*.md, рецепты точечного поиска (.md-страницы
  docs.slint.dev, llms.txt, rustdoc, MCP slint-docs, локальная копия
  репозитория), минимальное ядро (сетап Rust, основы .slint, Rust↔UI, проверка
  UI, Windows), карта репозитория, Material, helper_crates, лицензии, что
  применять в чат-клиенте.
metadata:
  node_type: memory
  type: reference
  originSessionId: sess_25606bcc-e44a-4814-aa27-63b7c0bf0cd6
---

# Slint — хаб знаний (проект spider)

**Что здесь:** точка входа во всю базу знаний по Slint. Сам файл — только ориентир: версии, где что искать и минимальное ядро. Подробности — в тематических файлах `slint-*.md` (индекс в §2). Контекст проекта — в [`MEMORY.md`](../MEMORY.md) в корне репозитория.

**Как пользоваться:**
1. По индексу (§2) выбрать файл → `grep -n "^## "` по нему → читать только нужный раздел (Read с offset/limit), а не весь файл целиком.
2. Нет в памяти → точечный lookup по рецептам §3 (никогда не сканировать репозиторий целиком).
3. Узнали новое по Slint → дописывать в соответствующий тематический файл, не сюда. Сюда — только при смене версии Slint в проекте или структуры репозитория.

## 1. Версии и снимок

| Что | Значение |
|---|---|
| Репозиторий | https://github.com/slint-ui/slint (ветка `master`) |
| Снимок, по которому собрана память | коммит `c841fb4` (2026-12-05) = версия в разработке **1.20.0** |
| Последний релиз | **1.19.1** (2026-11-24); `https://docs.slint.dev/latest/` — это 1.19.1 |
| Rust | для master нужен ≥ 1.95 (на машине — 1.100.1, stable x86_64-pc-windows-msvc) |
| Slint в проекте spider | **1.19.1** (подключена 2026-12-06), `default-features = false`, рендерер только `renderer-femtovg` — см. [slint-rust-setup](slint-rust-setup.md), раздел «Сборка только с femtovg». Проверенное на этой версии поведение раскладки и событий — [slint-window-layouts](slint-window-layouts.md), раздел «Правила box-раскладки и доставки событий» |

- Помеченное в файлах как «1.20», `unstable-*`, `experimental-*`, `renderer-vello` может отсутствовать в релизе — сверяться с доками своей версии: `https://releases.slint.dev/<version>/docs/`.
- Официальный skill Slint (`ai-plugins/`) рассчитан на Slint ≥ 1.17; версии у отдельных вещей помечены там как `(1.17+)`, `(1.18+)`.
- Страницы встроенных элементов в памяти сняты с сайта (1.19.1), остальное — из master.

## 2. Индекс тематических файлов

Все тематические файлы лежат рядом с этим файлом, в папке `slint/` проекта (этот файл — `slint/SLINT.md`). Формат каждого: frontmatter → «Что здесь / Когда читать» → разделы по темам → «Источник:» после каждого раздела → «## Источники».

| Файл | Что внутри | Когда читать |
|---|---|---|
| [slint-agent-playbook](slint-agent-playbook.md) | Официальные рекомендации Slint для AI-агентов: рабочий процесс, gotchas, язык и layout, события/оверлеи/меню, иконки и темы, interop с Rust, чек-лист полировки, отладка и MCP, лицензии | **Перед любой правкой `.slint`** — самый практичный файл |
| [slint-lang-core](slint-lang-core.md) | Нормативная спецификация языка: лексика, структура файла, свойства, bindings, `<=>`, callbacks, функции, выражения, инструкции, операторы, конверсии, struct/enum, globals, import/export, разрешение имён, геометрия, `@deprecated` | Точный синтаксис/семантика любой конструкции |
| [slint-lang-concepts](slint-lang-concepts.md) | Guide по языку: реактивность, editions, модели и `for`, states, позиционирование и layout'ы; туториал (Rust-ветка) | Как думать на `.slint`; макеты; первый проект |
| [slint-lang-dynamics](slint-lang-dynamics.md) | `animate` (easing, spring), states/transitions, `for`/`if`, `@children`, оценка и чистота bindings | Анимации, состояния, списки из моделей, «когда пересчитается binding» |
| [slint-lang-types](slint-lang-types.md) | Все типы свойств (числа и единицы, строки и styled-text, цвета и кисти, изображения, массивы/модели), глобальные функции, `Math`, `FontWeight`, `Platform`, встроенные enum/struct | Литералы, цвета, единицы, встроенные функции |
| [slint-builtins](slint-builtins.md) | Встроенные элементы: `Rectangle`, `Image`, `Text`, `StyledText`, `Path`, `TouchArea`, `Flickable`, жесты, `DragArea`/`DropArea`, `FocusScope`, `TextInput`, `Timer` | Свойства/callback'и конкретного элемента |
| [slint-window-layouts](slint-window-layouts.md) | `Window`, `Dialog`, `PopupWindow`, `ContextMenuArea` (+`Menu`/`MenuItem`), `Tooltip`, `SystemTrayIcon`, `WindowMoveArea`; `GridLayout`, `HorizontalLayout`, `VerticalLayout`, `FlexboxLayout` | Окно, попапы, меню, трей, layout-элементы |
| [slint-std-widgets](slint-std-widgets.md) | Виджеты `std-widgets`: `Button`…`Switch`, `RadioGroup`, `Palette`, `StyleMetrics`, `*Box`/`GroupBox`, `LineEdit`, `ListView`, `ScrollView`, `StandardListView`/`StandardTableView`, `TabWidget`, `TextEdit`; стили | Готовые виджеты, темы light/dark |
| [slint-material](slint-material.md) | Material Design 3 библиотека: подключение, все компоненты, struct/enum, темизация, галерея | Material-компоненты |
| [slint-rust-api](slint-rust-api.md) | Крейт `slint`: все Cargo-фичи, `slint!`, `include_modules!`, таблица типов, сгенерированный код (`get_/set_/on_/invoke_`), `ComponentHandle`, `Global`, `Weak`, event loop, потоки, Tokio | Любой Rust-код со Slint |
| [slint-rust-setup](slint-rust-setup.md) | Cargo.toml/build.rs, `slint-build` (`compile`, `CompilerConfiguration`, `EmbedResourcesKind`), `slint-project.json`, шаблоны, сторонние библиотеки | Создание/настройка сборки |
| [slint-rust-data](slint-rust-data.md) | `Model`/`ModelNotify`/`VecModel`/`MapModel`/`FilterModel`/`SortModel`, `Property`, `Callback`, `Timer`, переводы, `SharedString`/`SharedVector`, `StyledText` | Данные из Rust в UI, таймеры |
| [slint-rust-graphics](slint-rust-graphics.md) | `Image`, `SharedPixelBuffer`, `Color`, `Brush`, `PathData`, `BorderRadius`, шрифты | Картинки, цвета, градиенты |
| [slint-rust-window-platform](slint-rust-window-platform.md) | `Window` (методы), `Platform`/`WindowAdapter`, события (`MouseEvent`, `Key`, модификаторы), accessibility, `DataTransfer`, меню, курсоры | Окно и низкоуровневые события со стороны Rust |
| [slint-guide-dev](slint-guide-dev.md) | Best practices, свои контролы (рецепты), отладка, drag-and-drop, фокус, шрифты, переводы, UI-тестирование | Как правильно строить компоненты |
| [slint-experimental](slint-experimental.md) | Экспериментальные фичи: interfaces, shadowable, closures, named-slots, match, custom-mouse-cursor, component-container, new-with-existing-window, testable, internal-types; library-modules | Всё с пометкой `experimental-` |
| [slint-tooling](slint-tooling.md) | `slint-lsp`, `slint-viewer`, live preview, формат `slint-project.json`, настройка редакторов, Figma | Инструменты и формат проекта |
| [slint-platforms](slint-platforms.md) | Desktop (Windows/Linux/macOS), упаковка (MSIX/Flatpak/DMG), Web/Wasm, бэкенды и рендереры, embedded/mobile | Сборка/дистрибуция, выбор backend/renderer |
| [slint-demos-examples](slint-demos-examples.md) | Карта `demos/` и `examples/`: что показывает каждый, ключевые файлы, запуск; подборка «что смотреть для чата» | Искать готовый пример под задачу |
| [slint-internals](slint-internals.md) | Устройство изнутри: компилятор, bindings, layout system, model-repeater, события, текст, рендереры | Производительность, понимание внутренностей |
| [slint-ecosystem](slint-ecosystem.md) | Позиционирование, лицензии, платформы, FAQ, карта репозитория, CHANGELOG 1.16–1.19.1, helper_crates, Slint SC | «Что в какой версии», лицензии, FAQ |

## 3. Поиск: где что лежит

### 3.1 Документация (минимум токенов)

| Нужно | Рецепт |
|---|---|
| Страница документации | raw markdown: `https://docs.slint.dev/latest/docs/slint/<путь>.md` — например `…/reference/property-types/colors-and-brushes.md`. `<путь>` = путь внутри репозитория после `docs/astro/src/content/docs/`. Это сырой MDX: строки `import` пропускать |
| Список всех страниц | `https://docs.slint.dev/latest/docs/slint/llms.txt` |
| Rust API | rustdoc: `https://docs.slint.dev/latest/docs/rust/slint/`, `https://docs.slint.dev/latest/docs/rust/slint_build/` |
| Вопрос по документации через MCP | сервер `slint-docs`: `https://docs.slint.dev/mcp` (конфиг в репозитории: `ai-plugins/mcp_config.json`) |
| Material | `https://material.slint.dev/getting-started/` |
| Под версию проекта | `https://releases.slint.dev/<version>/docs/…` |

### 3.2 Карта репозитория

| Путь | Что там |
|---|---|
| `docs/astro/src/content/docs/guide/` | `getting-started.mdx`; `language/` (concepts, coding); `development/`; `experimental/`; `platforms/`; `backends-and-renderers/`; `tooling/` |
| `docs/astro/src/content/docs/reference/` | `language/` (спецификация), `property-types/`, `std-widgets/`, `global-functions/`, `keyboard-input/`, `common.mdx` |
| `docs/astro/src/content/docs/tutorial/` + `docs/astro/src/content/code/` | туториал (игра memory) и его код для Rust/C++/JS/Python |
| Генерируемые страницы | `reference/elements/*`, `gestures/*`, `drag-and-drop/*`, `window/*`, `layouts/*`, `keyboard-input/focusscope|textinput|textinputinterface`, `timer`, `platform`, `property-types/builtin-enums|builtin-structs` — в репозитории файлами не лежат; генерирует `slint-doc-generator` (`docs/slint-doc-generator/`) из `internal/compiler/builtin_elements.rs`. Брать с сайта (§3.1) |
| `docs/development/` | устройство Slint изнутри (компилятор, bindings, layout, события, LSP, MCP-сервер) |
| `docs/safety/` | Slint SC (safety-critical издание); к обычному проекту не относится |
| `docs/cpp/`, `docs/nodejs/`, `docs/python/` | доки других языков; `docs/building.md`, `docs/testing.md` — сборка и тесты самого Slint |
| `api/rs/slint/` | крейт `slint`: `lib.rs`, `docs.rs`, `type-mappings.md`, `Cargo.toml` (фичи) |
| `api/rs/macros/` | макрос `slint!` |
| `api/rs/build/` | крейт `slint-build` |
| `internal/core/` | рантайм: `api.rs`, `model.rs`, `properties.rs`, `timers.rs`, `graphics/`, `items.rs`, `window.rs`, `input.rs`, `platform.rs` — здесь doc-комментарии rustdoc-типов |
| `internal/compiler/` | компилятор: `builtin_elements.rs`, `project_file.rs`, `experimental_features.rs`, `widgets/{common,fluent,material,cosmic,cupertino,qt,interfaces}.slint` |
| `ui-libraries/material/` | Material 3: `src/material.slint` (точка входа), `src/ui/{components,items,styling}/`, `docs/src/content/docs/components/`, `examples/gallery/` |
| `demos/`, `examples/` | отдельные Cargo workspace; карта — в [slint-demos-examples](slint-demos-examples.md) |
| `ai-plugins/` | `skills/slint/SKILL.md`, `mcp/guidance/` (setup, tools-install, reference/*) |
| `tools/` | `lsp`, `viewer`, `editor` (визуальный редактор), `figma-inspector`, `slintpad`, `headless`, `tr-extractor`; `editors/` — vscode, zed, sublime, kate, tree-sitter-slint |
| `helper_crates/` | `vtable`, `const-field-offset` (см. §7) |
| `AGENTS.md`, `CLAUDE.md` | инструкции для контрибьюторов самого Slint — не для прикладных проектов |

### 3.3 Локальная копия репозитория (временная)

Sparse-checkout снимка §1 лежит в `C:\Users\Pavel\AppData\Local\Temp\slint-src-b3dXCM\slint`, полный список файлов репозитория — рядом в `tree.txt`; скачанные `.md` генерируемых страниц — в `C:\Users\Pavel\AppData\Local\Temp\slint-site\md\`. Каталог временный: перед использованием проверить, что существует (`ls`); если удалён — пользоваться §3.1 или заново склонировать (`git clone --depth 1 --filter=blob:none --no-checkout …` + `sparse-checkout`).

## 4. Ядро: минимум для работы

### 4.1 Сетап Rust (проверено по `api/rs`)

```toml
[package]
build = "build.rs"

[dependencies]
slint = "1.19.0"

[build-dependencies]
slint-build = "1.19.0"
```

```rust
// build.rs
fn main() {
    slint_build::compile("ui/app.slint").unwrap(); // или "." / путь к slint-project.json
}
```

```rust
// src/main.rs
slint::include_modules!();
fn main() {
    AppWindow::new().unwrap().run().unwrap();
}
```

- Шаблон: https://github.com/slint-ui/slint-rust-template (UI в `ui/app-window.slint`).
- Default-фичи крейта `slint`: `std`, `backend-default`, `renderer-femtovg`, `renderer-software`, `accessibility`, `compat-1-2`, `system-tray`. Фича `compat-1-18` обязательна (иначе `compile_error!`; входит в default через `compat-1-2`).
- Стиль виджетов выбирается при компиляции: `SLINT_STYLE` или `slint_build::compile_with_config` + `with_style("material".into())`; без выбора — `fluent`. Стили: `fluent`, `material`, `cupertino`, `cosmic`, `qt`, `native`.
- Подробности: [slint-rust-setup](slint-rust-setup.md), [slint-rust-api](slint-rust-api.md).

### 4.2 `.slint` за минуту

```slint
import { Button, VerticalBox } from "std-widgets.slint";

component Counter inherits Rectangle {     // root element decides fill behavior
    in property <string> label;            // parent/host writes
    out property <int> count;              // component writes
    callback changed(int);                 // notify the outside world

    VerticalBox {
        Text { text: "\{root.label}: \{root.count}"; }   // interpolation
        Button { text: "+"; clicked => { root.count += 1; root.changed(root.count); } }
    }
}
```

- Свойства: `[in|out|in-out|private] property <type> name[: default];`. `name: expr;` — реактивный binding; `name = expr;` в callback — императивная запись. `in` изнутри не пишется.
- `a <=> b` — двусторонняя связь. `callback foo(int) -> int;` объявляет, `foo(arg) => { … }` обрабатывает. `function name(a: type) -> type { … }`; `pure` — чтобы звать из binding.
- `if cond : Elem {}`; `for item[index] in model : Elem {}` (`for i in 5 :` даёт `0..4`). Тернарник `cond ? a : b`.
- `name := Element { … }` — id (свойства `id` нет). `@children` — вставка детей. `export global Foo { … }` — общее состояние и стык с хостом. `init => { … }` — однократно.
- `self` / `root` / `parent`. Голое имя разрешается в ближайшее в области видимости — для явности квалифицировать `root.`.
- В блоках кода: `let` (неизменяемая), `if`/`else`, `return`, присваивания `= += -= *= /=`. Инструкций `for`/`while` нет. `/` — всегда дробное деление; `%` как остатка нет — `Math.mod`.
- Единицы: `px`, `phx`, `%`, `ms`, `s`, `deg`, `rem`; `em` нет. Число ≠ величина с единицей: `value * 1px`, `len / 1px`.

Layout:

- `VerticalLayout`, `HorizontalLayout`, `GridLayout`, обёртки с отступами `VerticalBox`/`HorizontalBox`/`GridBox` (std-widgets); `x`/`y` — для оверлеев и своего рисования.
- Контейнеры и графические элементы (`Rectangle`, `TouchArea`, `FocusScope`, layout'ы) заполняют родителя; `Text`/`Image` — preferred-размер. Растянуть: `width: 100%; height: 100%`. Кастомный компонент наследует поведение своего корня.
- Вне layout элемент без `x`/`y` центрируется в родителе; `x: 0; y: 0;` — левый верхний угол.
- `padding`/`spacing` — только у layout-элементов. Распределение места: `horizontal-stretch`/`vertical-stretch`, `min/preferred/max-width/height`. Поздние siblings рисуются сверху.
- Верхнеуровневый экспортируемый компонент — наследник `Window` или `Dialog`.

### 4.3 Rust ↔ UI

Хост-интероп — через `export global`, не через протаскивание свойств сквозь компоненты:

```slint
export struct Row { id: int, name: string }
export global AppData { in property <[Row]> rows; }   // host pushes state in
export global Logic { callback row-clicked(int); }    // UI calls, host handles
```

```rust
slint::include_modules!();
use std::rc::Rc;
use slint::{Model, ModelRc, VecModel};

let ui = AppWindow::new()?;
let rows = Rc::new(VecModel::from(vec![]));                 // Rc<VecModel<Row>>: мутировать на месте
ui.global::<AppData>().set_rows(ModelRc::from(rows.clone()));
ui.global::<Logic>().on_row_clicked(move |i| { /* … */ });
ui.run()?;
```

- Модель: держать `Rc<VecModel<T>>` и менять её (`push`, `insert`, `remove`, `set_row_data`, `set_vec`) — UI обновится сам; не подменять модель целиком.
- Имена: kebab-case → snake_case (`row-clicked` → `on_row_clicked`, `user-name` → `get_user_name` / `set_user_name`). Public function → `invoke_<name>`.
- Типы: `string` ↔ `SharedString`, `int` ↔ `i32`, `float`/`length` ↔ `f32`, `[T]` ↔ `ModelRc<T>`, `brush`/`color` ↔ `Brush`/`Color`, struct → одноимённый Rust-struct.
- Колбэки: захватывать `Weak`, не сильную ссылку (иначе утечка): `let w = ui.as_weak(); ui.on_x(move || { let Some(ui) = w.upgrade() else { return }; … })`.
- Потоки: event loop и все компоненты — в main-потоке; тяжёлое — в worker-потоки, обратно — `slint::invoke_from_event_loop(f)` или `weak.upgrade_in_event_loop(|ui| …)`. Async на UI-потоке — `slint::spawn_local(fut)`; Tokio — через `async_compat::Compat::new(…)`, `#[tokio::main]` не рекомендуется.
- Логика и источник истины — в Rust; UI только рендерит и форвардит события. Подробности: [slint-rust-api](slint-rust-api.md), [slint-rust-data](slint-rust-data.md).

### 4.4 Проверка UI без ручного запуска

- `slint-viewer --check ui/main.slint` (≥ 1.17) — компиляция и диагностика без окна: exit 1 при ошибках.
- `slint-viewer --screenshot out.png ui/main.slint` — рендер в картинку (headless); опции `--component`, `--style`, `--load-data props.json`, `--size WxH` (≥ 1.18).
- `slint-viewer --auto-reload ui/main.slint` — живой предпросмотр.
- Установка: prebuilt `https://github.com/slint-ui/slint/releases/latest/download/slint-viewer-x86_64-pc-windows-msvc.zip` (аналогично `slint-lsp-…`) или `cargo install --locked slint-viewer`.
- На машине (2026-12-06): расширение VS Code `slint.slint` стоит; `slint-viewer` и `slint-lsp` **не** установлены.
- Диагностика в рантайме: `debug("msg", expr)`; `SLINT_DEBUG_PERFORMANCE=refresh_lazy,console`; выбор backend/renderer — `SLINT_BACKEND=winit-skia|winit-femtovg|winit-software`.

### 4.5 Частые ошибки

| Симптом | Причина / фикс |
|---|---|
| `Invalid unit 'em'` | `em` нет; font-relative — `rem` |
| `Cannot convert float to length. Use an unit, or multiply by 1px` | величина ≠ число: `value * 1px`, `len / 1px` |
| `Unknown unqualified identifier 'hsl'` | есть `hsv`, нет `hsl` |
| `padding only has effect on layout elements` | обернуть в layout |
| В UI виден текст `${name}` | интерполяция — `"\{root.name}"` |
| `int` молча обрезался | `/` всегда дробный; явно `.floor()` / `.round()` |
| Элемент «не размерается» | fill vs preferred (§4.2), `width: 100%`, проверить layout |
| Длинный список тормозит | `ListView` виртуализирует; `for` внутри `ScrollView` создаёт все строки |
| Binding loop | свойство зависит от себя — разорвать промежуточным свойством |

Полная таблица (с дословными сообщениями компилятора) — [slint-agent-playbook](slint-agent-playbook.md) §5.

### 4.6 Windows-специфика

- Консольное окно при запуске: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` в начале `main.rs` (консоль остаётся в debug).
- `STATUS_STACK_OVERFLOW` в debug-сборках — увеличить стек линкером в `.cargo/config.toml`: `rustflags = ["-C", "link-arg=/STACK:8000000"]` для `x86_64-pc-windows-msvc` и `aarch64-pc-windows-msvc`.
- Протестированные ОС: Windows 10 (x86-64), Windows 11 (x86-64, aarch64). Упаковка — MSIX. Подробности: [slint-platforms](slint-platforms.md).

## 5. Виджеты и библиотеки

- **std-widgets** — встроенный набор (`import { … } from "std-widgets.slint"`), стили `fluent` (default), `material`, `cupertino`, `cosmic`, `qt`, `native` (на Windows = `fluent`), варианты `-light`/`-dark`; цвета и метрики — глобалы `Palette`, `StyleMetrics`. Справочник — [slint-std-widgets](slint-std-widgets.md).
- **Material Components** (официальная библиотека Material Design 3) — распространяется ZIP-релизами (актуальный 1.1.0, требует Slint ≥ 1.18; в master — edition 1.20). Подключение: распаковать в проект, добавить в `slint-project.json` `"library-paths": { "material": "material-1.1.0/slint-project.json" }`, в `build.rs` — `slint_build::compile(".")`, в `.slint` — `import { FilledButton } from "@material";`. Шаблон: https://github.com/slint-ui/material-rust-template. Справочник — [slint-material](slint-material.md).
- Сторонние UI-библиотеки (из доки): SurrealismUI, Vivi, Sleek-ui — [slint-rust-setup](slint-rust-setup.md).

## 6. Примеры и демо — куда смотреть

Карта со всеми путями — [slint-demos-examples](slint-demos-examples.md). Ближайшие к чату: `demos/usecases` (сайдбар + список + просмотр), `examples/gallery` (все виджеты, фильтр/сортировка моделей), `examples/todo` и `examples/todo-mvc` (ListView + модель, MVC), `examples/async-io` (сеть + `spawn_local`), `demos/weather-demo` (Tokio), `examples/maps` (асинхронная подгрузка картинок), `examples/dnd-kanban`, `examples/system-tray`, `examples/custom-titlebar`, `examples/runtime_key_bindings`.

## 7. `helper_crates` — вердикт

В `helper_crates/` всего два крейта, оба — внутренние строительные блоки рантайма Slint, применяются в `internal/core` и `api/rs/slint`:

| Крейт | Назначение |
|---|---|
| `vtable` 0.5.2 | генерация FFI-friendly виртуальных таблиц (`#[vtable]`, `VRef`/`VRc`/`VWeak`) — на нём устроены vtable компонентов в сгенерированном коде |
| `const-field-offset` 0.2.1 | derive-макрос `FieldOffsets` для константных смещений полей `#[repr(C)]`-структур; зависимость `vtable` |

**Приложению они не нужны** — в `Cargo.toml` проекта не добавлять, в память детально не сохранять. Знать о них стоит только для понимания внутренностей ([slint-ecosystem](slint-ecosystem.md) §9).

## 8. Лицензирование (кратко)

Slint открыт; лицензия на выбор (проверено по `README.md` и `ai-plugins/mcp/guidance/reference/licensing.md`):

| Вариант | Для чего | Условие |
|---|---|---|
| GNU GPLv3 | open-source приложения на любой платформе | приложение при распространении — под GPL |
| Royalty-free License | **закрытые** desktop/mobile/web приложения, бесплатно | показать использование Slint (`AboutSlint` в приложении или значок на сайте); embedded не покрывает |
| Commercial license | закрытые приложения на любой платформе, включая embedded | платно, https://slint.dev/pricing |

Собственный код приложения может оставаться под permissive-лицензией (MIT/Apache-2.0). Для чат-клиента с закрытым исходником подходит Royalty-free. Подробности и FAQ — [slint-ecosystem](slint-ecosystem.md), [slint-agent-playbook](slint-agent-playbook.md) §14.

## 9. Что из Slint применять в чат-клиенте

Оценка по документации Slint (моя, не из источника); по каждой строке открывать указанный файл и пример.

| Задача чата | Чем в Slint | Смотреть |
|---|---|---|
| Лента сообщений | `ListView` (виртуализация) из std-widgets; строки разной высоты — проверять на своей версии (в 1.19.1 правили скролл по строкам разной высоты) | [slint-std-widgets](slint-std-widgets.md), `examples/gallery` |
| Форматирование сообщений (markdown, ссылки) | элемент `StyledText` (CommonMark + `<u>`, `<font color>`, ссылки); из Rust — `StyledText::from_markdown` | [slint-builtins](slint-builtins.md), [slint-rust-data](slint-rust-data.md) |
| Ввод текста | `TextEdit`/`LineEdit` (std-widgets) или `TextInput` (builtin); клавиши — `FocusScope`, `capture-key-pressed` для шорткатов поверх поля ввода | [slint-std-widgets](slint-std-widgets.md), [slint-builtins](slint-builtins.md), [slint-agent-playbook](slint-agent-playbook.md) §6 |
| Аватары, вложения-картинки | элемент `Image`; из Rust — `Image::load_from_path`, `SharedPixelBuffer` → `Image::from_rgba8`; асинхронная подгрузка | [slint-rust-graphics](slint-rust-graphics.md), `examples/maps`, `examples/imagefilter` |
| Сеть и фоновая работа | worker-потоки + `invoke_from_event_loop` / `upgrade_in_event_loop`; async — `spawn_local`, Tokio через `async_compat` | [slint-rust-api](slint-rust-api.md), `examples/async-io`, `demos/weather-demo` |
| Свернуть в трей, меню трея | `SystemTrayIcon` + `Menu`/`MenuItem` (фича `system-tray` в default); `run_event_loop` живёт, пока видна иконка | [slint-window-layouts](slint-window-layouts.md), `examples/system-tray` |
| Контекстные меню, попапы | `ContextMenuArea` (правый клик + клавиша меню + accessibility), `PopupWindow` | [slint-window-layouts](slint-window-layouts.md), [slint-agent-playbook](slint-agent-playbook.md) §6 |
| Перетаскивание файлов | `DragArea` / `DropArea`, `data-transfer`; из Rust `DataTransfer::set_plain_text` / `set_user_data` | [slint-builtins](slint-builtins.md), [slint-guide-dev](slint-guide-dev.md), `examples/dnd-kanban` |
| Своё окно без рамки | `no-frame`, `WindowMoveArea`, `resize-border-width` | [slint-window-layouts](slint-window-layouts.md), `examples/custom-titlebar` |
| Шорткаты | `FocusScope` + `Key`, `@keys(…)`; настраиваемые — `slint::Keys::from_parts`/`to_parts` | [slint-rust-window-platform](slint-rust-window-platform.md), `examples/runtime_key_bindings` |
| Тема light/dark | `Palette` (std-widgets) или свой `export global Theme`; `ColorScheme` | [slint-std-widgets](slint-std-widgets.md), [slint-agent-playbook](slint-agent-playbook.md) §7 |
| Состояние приложения | `export global` для данных и для действий; модели `VecModel` (+ `map`/`filter`/`sort`) | [slint-rust-data](slint-rust-data.md), `examples/todo-mvc` |
| Сборка и дистрибуция | MSIX для Windows; размеры стека и подсистема окна — §4.6 | [slint-platforms](slint-platforms.md) |
