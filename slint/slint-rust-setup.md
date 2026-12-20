---
name: slint-rust-setup
description: Настройка Rust-проекта со Slint — Cargo.toml, build.rs с slint-build, CompilerConfiguration, встраивание ресурсов, шаблоны проектов и сторонние библиотеки.
metadata:
  type: reference
---

**Что здесь:** справочник по подключению Slint к Rust-проекту: зависимость `slint` + `slint-build`, `build.rs`, все поля/методы `CompilerConfiguration`, встраивание ресурсов и переводов, фичи крейта `slint-build`, шаблоны и сторонние UI-библиотеки.

**Когда читать:** при создании нового Rust-проекта со Slint или при изменении компиляции `.slint`-файлов (стиль, пути библиотек, ресурсы, переводы). Детали runtime-API и макроса `slint!` — в [slint-rust-api](slint-rust-api.md); инструменты (LSP, VS Code, live-preview) — в [slint-tooling](slint-tooling.md); платформы (Android/iOS/embedded) — в [slint-platforms](slint-platforms.md); общий порядок работы агента — в скилле `slint` (глобальный, `~/.agents/skills/slint/`).

Контекст источников: Slint master, коммит c841fb4 (2026-12-05), версия в разработке 1.20.0, последний релиз 1.19.1. Slint требует **Rust 1.95 или новее** (`rustc --version`). Крейт `slint-build` собран с Rust edition **2024**.

## Slint: обзор (главная страница документации)

Slint — фреймворк для «seamlessly build elegant GUIs for Embedded, Desktop, and Mobile». Приложение Slint — это UI, написанный в `.slint`-файлах, подключённый к бизнес-логике на Rust, C++, JavaScript или Python.

Разделы документации:

| Раздел | Содержимое |
|---|---|
| Guide | тулинг для разработки: IDE-интеграция через Slint Language Server (LSP) и Slint Viewer; ключевые концепции языка Slint |
| Reference | API-справочник языка: elements, properties, functions, callbacks, namespaces, а также библиотека `std-widgets` — набор кроссплатформенных компонентов для desktop-приложений |
| Tutorial | пошаговый туториал — создание простой игры memory (быстрейший путь изучения языка: `/tutorial/quickstart/`) |
| Language Integrations | API-справочник для Rust, C++, JavaScript и Python |

Фичи документации: языковая подсказка у сниппетов; интерактивные сниппеты с кнопкой `run` — запускаются в веб-инструменте живого редактирования [SlintPad](https://slintpad.com); кнопка copy; подсветка строк (только фича документации). Контакты: чат <https://chat.slint.dev/>, Discussions и Issues на GitHub (`slint-ui/slint`), email `info@slint.dev`.

Источник: docs/astro/src/content/docs/index.mdx — https://docs.slint.dev/latest/docs/slint/index.md

## Установка инструментов и шаблон проекта

- **Редактор:** расширение Slint для Visual Studio Code — syntax highlighting, completion, diagnostics, live-preview UI при наборе. Для других редакторов — Manual Setup (см. [slint-tooling](slint-tooling.md)).
- **AI-ассистент (опционально):** Slint skill учит агента языку `.slint` и позволяет инспектировать запущенное приложение; установлен глобально (`~/.agents/skills/slint/`).
- **Rust:** ставится по rust-lang.org/learn/get-started; нужен **Rust 1.95+**. Крейт Slint собирается как часть проекта — отдельная установка Slint не нужна. Рекомендуется [rust-analyzer](https://rust-analyzer.github.io).

### Шаблон Rust-проекта (slint-rust-template)

Два пути:

1. VS Code: палитра команд → **Slint: Create New Project from Template** — скачивает шаблон выбранного языка в указанную папку.
2. Вручную: скачать ZIP <https://github.com/slint-ui/slint-rust-template/archive/refs/heads/main.zip> репозитория [slint-rust-template](https://github.com/slint-ui/slint-rust-template), затем:

```sh
mv slint-rust-template-main my-project
cd my-project
cargo run
```

Поле `name` в `Cargo.toml` переименовать под своё имя проекта. Результат: окно с counter и кнопкой. **UI лежит в `ui/app-window.slint`; логика — в соседнем файле `src/`.**

### Мобильные и embedded-платформы

Шаблоны собирают desktop-приложение. Также поддерживаются: Android (project setup для Rust/C++), iOS (adding iOS support to an existing application), Embedded Linux и микроконтроллеры (embedded guide; MCU-доки Rust и C++ на ESP-IDF/STM32). Подробности — [slint-platforms](slint-platforms.md).

Источник: docs/astro/src/content/docs/guide/getting-started.mdx — https://docs.slint.dev/latest/docs/slint/guide/getting-started.md

## Стандартная настройка Rust-проекта (по докам slint-build)

Идиоматический минимум — три файла.

**Cargo.toml** (пример из док крейта `slint-build`):

```toml
[package]
...
build = "build.rs"

[dependencies]
slint = "1.19.0"
...

[build-dependencies]
slint-build = "1.19.0"
```

**build.rs**:

```rust
fn main() {
    slint_build::compile("ui/hello.slint").unwrap();
}
```

**main.rs** (генерированный код включается макросом `slint::include_modules!()`):

```rust
slint::include_modules!();
fn main() {
    HelloWorld::new().run();
}
```

Выбор бэкенда/рендерера рантайм-крейта `slint` делается cargo-фичами зависимости `slint` (полный перечень фич крейта `slint` вне этих источников — см. [slint-rust-api](slint-rust-api.md)). Фичи крейта `slint-build` (renderer-software, sdf-fonts и др.) влияют на компиляцию ресурсов — см. ниже.

### slint-project.json (project file)

`slint_build::compile` принимает не только `.slint`-файл:

| Вход | Поведение |
|---|---|
| путь к `.slint`-файлу | компилируется без загрузки project file |
| `slint-project.json` или каталог с ним | загружается project file; обязан содержать поле `main` — компилируемый `.slint`-файл |

Project file даёт настройки, не заданные через `CompilerConfiguration`; явные настройки через API имеют приоритет. Ключи project file (видны в тестах и доке): `"edition"` (например `"1.20"`), `"main"`, `"include-paths"` (массив), `"library-paths"` (map имя→путь). Правила смешивания (из тестов):

- `with_include_paths` **добавляется** к путям project file (пути API идут первыми, затем пути project file);
- `with_library_paths` **заменяет** библиотеку project file с тем же именем; остальные библиотеки project file остаются доступны;
- явные значения сохраняются как есть, включая пустые строки, `false`, `0.` и пустые коллекции;
- относительные `include_paths`/`library_paths` преобразуются к абсолютным относительно `CARGO_MANIFEST_DIR` (для путей project file базой служит каталог project file);
- у `.slint`-файла project file игнорируется даже если лежит рядом.

### Отслеживание изменений (что печатает compile в cargo)

`slint_build::compile*` печатает:

- `cargo:rerun-if-changed=` для каждого path-зависимого `.slint`-файла, встроенного ресурса и каталога bundled translations;
- `cargo:rerun-if-env-changed=` для переменных: `SLINT_STYLE`, `SLINT_FONT_SIZES`, `SLINT_SCALE_FACTOR`, `SLINT_ASSET_SECTION`, `SLINT_EMBED_RESOURCES`, `SLINT_EMIT_DEBUG_INFO`, `SLINT_LIVE_PREVIEW`, `SLINT_BUNDLE_TRANSLATIONS`, `SLINT_ENABLE_EXPERIMENTAL_FEATURES`;
- `cargo:rustc-env=SLINT_INCLUDE_GENERATED=<абсолютный путь>` — путь к сгенерированному `.rs` (его подхватывает `include_modules!`);
- предупреждения компилятора — как `cargo:warning=`.

Генерированный код пишется в `OUT_DIR` под именем `<file-stem>.rs` (для не-нативного пути — `slint_out.rs`). Переменная `SLINT_COMPILER_DENY_WARNINGS`: если задана, любое предупреждение компилятора Slint превращает сборку в ошибку.

Источник: api/rs/build/lib.rs — rustdoc: https://docs.slint.dev/latest/docs/rust/slint_build/

## Крейт slint-build

`slint-build` — companion-крейт крейта `slint`: компилирует `.slint`-файлы из `build.rs`. Точка входа — функция `compile()`. Cargo.toml: `description = "Compile .slint UI files to Rust code from a Cargo build script"`, `edition = "2024"`, keywords `["gui", "ui", "build-script", "codegen"]`.

### Функции

| Функция | Описание |
|---|---|
| `compile(path: impl AsRef<Path>) -> Result<(), CompileError>` | компилирует `.slint` и генерирует Rust-код в `OUT_DIR`. Путь относителен `CARGO_MANIFEST_DIR`. Можно вызывать только внутри build script под cargo. Результат нужно `unwrap()`, чтобы ошибка компиляции Slint уронила сборку (ошибки печатаются в stderr и возвращаются в `CompileError`) |
| `compile_with_config(path, config: CompilerConfiguration)` | то же + конфигурация. Project file даёт настройки, которые `config` не задал. Пример: |
| `compile_with_output_path(input_slint_file_path, output_rust_file_path, config) -> Result<Vec<PathBuf>, CompileError>` | компиляция вне cargo: оба пути абсолютные, результат пишется в указанный файл, cargo-сообщения не печатаются, возвращает список всех входных файлов (dependencies) |
| `print_rustc_flags() -> std::io::Result<()>` | для build script приложения: печатает device-specific флаги линковки от бэкенда. Читает `DEP_MCU_BOARD_SUPPORT_BOARD_CONFIG_PATH`; из TOML-конфига платы берёт массивы `link_args` (→ `cargo:rustc-link-arg=`) и `link_search_path` (→ `cargo:rustc-link-search=`, относительные пути резолвятся относительно конфига) |

Пример `compile_with_config` — стиль "material":

```rust
let config =
    slint_build::CompilerConfiguration::new()
    .with_style("material".into());
slint_build::compile_with_config("ui/hello.slint", config).unwrap();
```

### CompileError

`#[non_exhaustive] pub enum CompileError`:

| Вариант | Смысл |
|---|---|
| `NotRunViaCargo` | не прочитались `CARGO_MANIFEST_DIR` или `OUT_DIR` — build script запущен не через cargo |
| `CompileError(Vec<String>)` | ошибки парсинга; напечатаны в stderr и продублированы в векторе |
| `SaveError(std::io::Error)` | не удалось записать сгенерированный файл |

### CompilerConfiguration

`#[derive(Clone, Default)] pub struct CompilerConfiguration`; создаётся `CompilerConfiguration::new()` (= `Default`). Все методы — builder-стиль (`#[must_use]`, chain). Полный список методов:

| Метод | Флаг/условие | Что делает |
|---|---|---|
| `new()` | — | конфигурация по умолчанию |
| `with_include_paths(Vec<PathBuf>)` | — | пути поиска `.slint`-импортов; ставятся **перед** путями project file |
| `with_library_paths(HashMap<String, PathBuf>)` | — | пути для `@library`-импортов; см. ниже |
| `with_style(style: String)` | — | стиль виджетов (пример: `"material"`) |
| `with_edition(edition: (u32, u32))` | — | [edition](https://slint.dev/releases/<ver>/docs/slint/guide/language/concepts/editions/) языкового поведения, напр. `(1, 19)`. Побеждает edition project file. Edition старше 1.18 или новее текущей версии Slint — ошибка компиляции |
| `embed_resources(kind: EmbedResourcesKind)` | — | обработка ресурсов (изображения, шрифты); см. таблицу ниже |
| `with_scale_factor(factor: f32)` | — | константный масштаб для преобразования `px` → `phx`. Только для MCU; сочетать с `embed_resources` для предмасштабирования картинок и глифов. Если задан — смена масштаба в runtime не действует |
| `with_bundled_translations(path: impl Into<PathBuf>)` | — | корневой каталог файлов переводов; относительный путь резолвится от `$CARGO_MANIFEST_DIR`. Формат — gettext `.po` по шаблону `<path>/<lang>/LC_MESSAGES/<crate>.po` |
| `with_default_translation_context(DefaultTranslationContext)` | — | по умолчанию контекст перевода (без явного `@tr("context" => ...)`) — имя компонента; `DefaultTranslationContext::None` отключает дефолтный контекст. Тогда файл переводов тоже должен быть без контекста (аргумент `--no-default-translation-context` утилиты `slint-tr-extractor`) |
| `with_debug_info(enable: bool)` | `#[doc(hidden)]` | доп. debug-инфо; эквивалент `SLINT_EMIT_DEBUG_INFO=1` и макроса `slint!()`; в основном для `i-slint-backend-testing` |
| `as_library(library_name: &str)` | feature `experimental-module-builds` | компилировать Slint как часть библиотеки — компоненты и типы доступны из других модулей. Experimental, может измениться/быть удалён |
| `rust_module(rust_module: &str)` | feature `experimental-module-builds` | Rust-модульный путь с экспортами библиотеки, напр. `"backend::ui"`; используется вместе с `as_library()` — размещайте `slint::include_modules!()` в этом модуле. Путь относительно корня крейта библиотеки, без префиксов `crate`/`self`/`super`; невалидный путь — ошибка компиляции |
| `with_sdf_fonts(enable: bool)` | feature `sdf-fonts` | SDF-кодирование шрифтов (Signed Distance Field): меньше бинарник за счёт качества/скорости рендера. Действует только при `embed_resources(EmbedForSoftwareRenderer)` и включённой фиче `sdf-fonts`. Для систем с малым flash |

Прочее поведение: `translation_domain` автоматически берётся из `CARGO_PKG_NAME`; формат вывода генератора — `OutputFormat::Rust`.

Пример `with_library_paths` (библиотека из файла: импорт по имени с `@`, файл — единственная точка входа; библиотека из каталога: конкретный файл указывается при импорте, напр. `@example/widgets.slint` — так открывают несколько точек входа):

```rust
let manifest_dir = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
let library_paths = std::collections::HashMap::from([(
    "example".to_string(),
    manifest_dir.join("third_party/example/ui/lib.slint"),
)]);
let config = slint_build::CompilerConfiguration::new().with_library_paths(library_paths);
slint_build::compile_with_config("ui/main.slint", config).unwrap();
```

Импорт в `ui/main.slint`:

```slint
import { Example } from "@example";
```

### EmbedResourcesKind

`pub enum EmbedResourcesKind` — аргумент `embed_resources()`:

| Вариант | Условие | Поведение |
|---|---|---|
| `AsAbsolutePath` | — | ресурсы грузятся с абсолютного пути в runtime. Только для отладки: файлы должны существовать на машине запуска |
| `EmbedFiles` | — | файлы встраиваются в бинарник как есть (PNG остаётся сжатым), декодируются в runtime |
| `EmbedForSoftwareRenderer` | feature `renderer-software` | изображения и шрифты препроцессируются при компиляции и встраиваются как несжатые пиксельные данные — софтверный рендер рисует без декодирования. Для MCU без файловой системы и с малой RAM. Только software renderer; Skia и FemtoVG не могут. У анимированных картинок остаётся первый кадр |

### Переменные окружения, влияющие на компиляцию

build script объявляет rerun при изменении (см. выше): `SLINT_STYLE`, `SLINT_FONT_SIZES`, `SLINT_SCALE_FACTOR`, `SLINT_ASSET_SECTION`, `SLINT_EMBED_RESOURCES`, `SLINT_EMIT_DEBUG_INFO`, `SLINT_LIVE_PREVIEW`, `SLINT_BUNDLE_TRANSLATIONS`, `SLINT_ENABLE_EXPERIMENTAL_FEATURES`; плюс `SLINT_COMPILER_DENY_WARNINGS` (предупреждения → ошибка) и `DEP_MCU_BOARD_SUPPORT_BOARD_CONFIG_PATH` (для `print_rustc_flags`).

### Cargo-фичи крейта slint-build

Из `api/rs/build/Cargo.toml`. **default = `["compat-1-18", "renderer-software"]`**.

| Фича | Что включает |
|---|---|
| `compat-1-18` | **обязательная**: совместимость вперёд с Slint 1.18; без неё — `compile_error!`. Новые patch-версии могут прятать текущую функциональность за новой фичей, включаемой по умолчанию только при наличии этой (см. блог slint.dev/blog/rust-adding-default-cargo-feature.html) |
| `renderer-software` | встраивание изображений/шрифтов в формате, оптимизированном для софтверного рендерера; включает вариант `EmbedResourcesKind::EmbedForSoftwareRenderer` (тянет `i-slint-compiler/renderer-software` и `dep:fontique`) |
| `image-default-formats` | доп. форматы изображений при встраивании для `renderer-software`. Без неё — только PNG и JPEG. Не в default: большинство проектов встраивают собственные PNG/JPEG; декодеры достижимы только при `embed_resources = EmbedForSoftwareRenderer` |
| `sdf-fonts` | метод `CompilerConfiguration::with_sdf_fonts` — шрифты для софтверного рендера кодируются как масштабируемые signed distance fields (уменьшение размера). Тянет `renderer-software` |
| `experimental-module-builds` | сборка `.slint`-библиотек (методы `as_library`/`rust_module`). Experimental, может измениться/быть удалён, подключение = отказ от semver; детали эксперимента — issue slint-ui/slint#7060 |

Источник: api/rs/build/lib.rs; api/rs/build/Cargo.toml — rustdoc: https://docs.slint.dev/latest/docs/rust/slint_build/

## Альтернатива: макрос slint!

Помимо `build.rs`, UI можно компилировать макросом `slint!{...}` прямо в Rust-коде (в исходниках slint-build он упомянут в связи с `SLINT_EMIT_DEBUG_INFO`: «equivalent to setting SLINT_EMIT_DEBUG_INFO=1 and using the `slint!()` macro»). Детали и примеры — в [slint-rust-api](slint-rust-api.md). Для проектов со сборкой через cargo идиоматичен путь `build.rs` + `include_modules!` (см. выше).

## Интеграции с другими языками

Slint предоставляет first-class интеграции для реализации бизнес-логики на предпочитаемом языке:

| Язык | Статус | API-доки |
|---|---|---|
| C++ | стабильный | cpp-секция docs.slint.dev |
| Rust | стабильный | Rust API docs (docs.slint.dev/rust/slint/) |
| TypeScript / JavaScript | **beta** | Node.js API docs |
| Python | **beta** | Python API docs |

Проекту «spider» нужна Rust-интеграция — см. [slint-rust-api](slint-rust-api.md).

Источник: docs/astro/src/content/docs/language-integrations/index.mdx — https://docs.slint.dev/latest/docs/slint/language-integrations/index.md

## Сторонние библиотеки (third-party)

Официальная подборка полезных библиотек и аддонов (страница Third Party Libraries).

### Component Sets

| Библиотека | Что это | Ссылка |
|---|---|---|
| Material | набор компонентов по спецификации [Material Design 3](https://m3.material.io/); разрабатывается в репозитории Slint (папка `ui-libraries/material`) | <https://material.slint.dev/> |
| SurrealismUI | сторонняя UI-библиотека на Slint | <https://github.com/Surrealism-All/SurrealismUI> |
| Vivi | сторонняя библиотека кастомных компонентов: от маленьких приложений до сложных desktop | <https://app.radicle.xyz/nodes/seed.radicle.garden/rad:z3oxAZSLcyXgpa7fcvgtueF49jHpH> |
| Sleek-ui | сторонняя библиотека UI-компонентов на/для Slint, по мотивам [ant design](https://ant.design) | <https://github.com/uAtomicBoolean/sleek-ui/> |

Примечание для «spider»: Material — официальная (в репозитории Slint) и сочетается со стилем `material` из `with_style("material".into())`.

### Templates

| Шаблон | Что это |
|---|---|
| Heng30's Slint Template ([github.com/heng30/slint-template](https://github.com/heng30/slint-template)) | Rust-шаблон Slint GUI: часто используемые компоненты, панель настроек, конфигурация, простая БД и пр.; собирается на Desktop (Windows, Linux, macOS), Android и Web |

Источник: docs/astro/src/content/docs/guide/development/third-party-libraries.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/third-party-libraries.md


## Сборка только с femtovg (проверено на 1.19.1)

```toml
[dependencies]
slint = { version = "1.19.1", default-features = false, features = [
    "std", "backend-winit", "renderer-femtovg", "accessibility", "compat-1-2",
] }

[build-dependencies]
slint-build = { version = "1.19.1", default-features = false, features = ["compat-1-18"] }
```

- Набор фич по умолчанию у `slint` и у `slint-build` включает программный рендерер; `backend-default` — то же, что `backend-winit`. Проверка: `cargo tree -e normal | grep -i "slint-renderer\|slint-backend"` — в графе только `i-slint-renderer-femtovg`, `i-slint-backend-winit` и `i-slint-backend-selector`.
- Фича `slint/mcp` тянет за собой `renderer-software` — с отказом от него несовместима.
- MSRV 1.95. На Windows в debug нужен стек 8 МиБ — см. [slint-platforms](slint-platforms.md), «Rust: Stack Overflows».
- Чтобы глобальные объекты и типы были видны из Rust (`crate::AppData`, `crate::Actions`, сгенерированные struct и enum), их нужно **реэкспортировать из корневого `.slint`-файла**: `export { AppData, Actions } from "state.slint";`. Иначе — «unresolved import» или предупреждение «deprecated type alias … not part of the public API».
- `pure function` не может стоять на верхнем уровне файла — только внутри компонента или global.
- Внешне перестилить `LineEdit` / `TextEdit` из std-widgets нельзя: свой компонент собирается из `TextInput` и `ScrollView`.
- В макросе `slint! { }`: edition задаётся атрибутом `#[edition = "1.19"]` внутри блока; при edition 1.19 строка не приводится к `styled-text` — нужно `@markdown("…")`. Интерполяцию `"\{x}"` в обычном Rust-строковом литерале так не написать (ошибка escape, а raw-строки — не синтаксис Slint): наружу выдают числовые свойства или struct. Сгенерированный struct называется по имени компонента (`Probe`, а не `ProbeWindow`).

Источник: `Cargo.toml` крейтов `slint` и `slint-build` версии 1.19.1, `cargo tree`, сборка проекта spider.

## Источники

- docs/astro/src/content/docs/guide/getting-started.mdx — https://docs.slint.dev/latest/docs/slint/guide/getting-started.md
- api/rs/build/lib.rs — rustdoc: https://docs.slint.dev/latest/docs/rust/slint_build/
- api/rs/build/Cargo.toml
- docs/astro/src/content/docs/index.mdx — https://docs.slint.dev/latest/docs/slint/index.md
- docs/astro/src/content/docs/language-integrations/index.mdx — https://docs.slint.dev/latest/docs/slint/language-integrations/index.md
- docs/astro/src/content/docs/guide/development/third-party-libraries.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/third-party-libraries.md
