---
name: slint-tooling
description: Справочник по инструментам Slint — slint-lsp, slint-viewer, live preview, slint-project.json, настройка редакторов/IDE, Figma to Slint; читать при настройке IDE, предпросмотра UI или формата проекта
metadata:
  type: reference
---

Что здесь: установка и опции `slint-lsp` и `slint-viewer`, live preview (в редакторе и в приложении), формат `slint-project.json`, конфиги редакторов, Figma-плагин, обзор `editors/`.
Когда читать: при подключении LSP/превью, выборе способа компиляции (проектный файл vs `build.rs`), валидации `.slint` из CLI, конвертации из Figma. Компилятор и сборка — [slint-rust-setup](slint-rust-setup.md); порядок работы агента — [slint-agent-playbook](slint-agent-playbook.md).

## Обзор инструментов

| Инструмент | Назначение |
|---|---|
| `slint-lsp` | Language Server Protocol: подсветка, автодополнение, диагностики, форматирование, live preview |
| `slint-viewer` | CLI-предпросмотр `.slint`: live reload, скриншоты, проверка компиляции, remote-режим |
| `slint-project.json` | Конфигурация проекта: `edition`, `main`, пути, экспериментальные фичи |
| `slint-compiler` | CLI-компилятор (принимает проектный файл) |
| `slint-tr-extractor` | Извлечение переводимых строк (принимает проектный файл) |
| Figma to Slint | Плагин Figma: конвертация выделения в Slint-код |

Источник: `docs/astro/src/content/docs/guide/tooling/*.mdx`

## Slint Language Server (`slint-lsp`)

Реализация LSP в бинарнике `slint-lsp`; при подключении к редактору аргументы не требуются ("no arguments are required").

### Установка

Самый быстрый способ — pre-built бинарник через cargo-binstall:

```sh
cargo binstall slint-lsp
```

Из исходников (нужен Rust toolchain):

```sh
cargo install --locked slint-lsp
```

Разработка-версия из git:

```sh
cargo install --locked slint-lsp --git https://github.com/slint-ui/slint --force
```

Зависимости для сборки на Debian-подобных системах:

```shell
sudo apt install -y build-essential libx11-xcb1 libx11-dev libxcb1-dev libxkbcommon0 libinput10 libinput-dev libgbm1 libgbm-dev
```

Pre-built архивы со [страницы релизов](https://github.com/slint-ui/slint/releases/latest) (раздел "Assets"); распаковать в `PATH`:

| Платформа | Архив |
|---|---|
| Linux x86-64 | `slint-lsp-x86_64-unknown-linux-gnu.tar.gz` |
| Windows x86-64 | `slint-lsp-x86_64-pc-windows-msvc.zip` |
| Mac (Intel и Apple Silicon) | `slint-lsp-universal-apple-darwin.tar.gz` |
| ARM (Linux/Windows) | имена с `aarch64` / `armv7` |

### Форматирование файлов

- `slint-lsp format <path>` — читает файл, выводит форматированную версию в stdout
- `slint-lsp format -i <path>` — сохраняет результат в тот же файл
- `slint-lsp format /dev/stdin` — чтение из stdin, запись в stdout

Примечание: форматируются только `.slint`-файлы; в `.md` и `.rs` ищутся `.slint`-блоки; остальные файлы не трогаются. При подключённом `slint-lsp` форматирование работает и из редактора.

### Возможности в редакторе

Диагностики, автодополнение, live preview (code action *Show Preview* на имени компонента), подсветка элементов превью (hover / document-highlight), форматирование — детали в разделах ниже.

Источник: `docs/astro/src/content/docs/guide/tooling/manual-setup.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/manual-setup.md

## Live Preview

### Live preview из редактора (через `slint-lsp`)

Preview открывается code action *Show Preview* на имени компонента (например, `MainWindow` в `component MainWindow inherits Window {`):

| Редактор | Как открыть |
|---|---|
| VS Code | Входит в расширение Slint (live preview из коробки) |
| Zed | Курсор на имени компонента → code action *Show Preview* |
| Neovim | Курсор на имени → code actions (`gra` по умолчанию; привязка `vim.lsp.buf.code_action()`) |
| Helix | Курсор на имени → code action (`<space>a` по умолчанию, ключ `code_action`) |
| Kate | `Alt+Enter` или меню *LSP Client > Code Action > Show Preview* |
| Sublime Text | Курсор на имени → кнопка "Show preview" справа от панели редактора |
| Qt Creator | `Alt + Enter` → *Show Preview* |

Neovim, подсветка элементов в превью: hover-действие (`K` по умолчанию) или включить document-highlight — тогда элемент под кареткой подсвечивается в превью автоматически. Рекомендуемый плагин против мерцания: `akioweh/lsp-document-highlight`; индикатор доступных code actions: `kosayoda/nvim-lightbulb`.

### Live preview из терминала

```sh
slint-viewer --auto-reload <path/to/file.slint>
```

### Live preview в работающем приложении

Live preview заставляет запущенное приложение следить за `.slint` на диске и перезагружать их автоматически; бизнес-логика остаётся подключённой. Интерпретатор тот же, что в VS Code / LSP / Slint Viewer. Поведение: компоненты грузятся в рантайме; приложение продолжает работать; свойства, callbacks и models, установленные кодом, сохраняются; при синтаксической ошибке прежняя версия остаётся на экране до исправления. При изменении Slint-API, с которым взаимодействует код (переименование property/callback), приложение может сломаться — нужна пересборка. Фича только для разработки: не выпускать release-сборки с включённым live preview.

Rust — cargo-фича `live-preview` и переменная окружения:

```bash
SLINT_LIVE_PREVIEW=1 cargo run --features slint/live-preview
```

Не добавлять `live-preview` в `[features]` своего `Cargo.toml` — использовать флаг `--features` в командной строке, чтобы фича не попадала в обычные сборки.

C++ — собрать Slint из исходников с интерпретатором и опцией CMake `SLINT_FEATURE_LIVE_PREVIEW`:

```bash
mkdir build && cd build
cmake -GNinja -DSLINT_FEATURE_LIVE_PREVIEW=ON path/to/slint
cmake --build .
```

Собрать приложение с переменной окружения и запустить:

```bash
SLINT_LIVE_PREVIEW=1 cmake --build path/to/your/build
```

Node.js — dev-зависимость `slint-ui-dev` (та же версия, что `slint-ui`) и переменная окружения:

```bash
npm install --save-dev slint-ui-dev
SLINT_LIVE_PREVIEW=1 node main.js
```

Перезагружаются `.slint`, которые импортируются или загружаются через `loadFile()`.

Источник: `docs/astro/src/content/docs/guide/tooling/live-preview.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/live-preview.md

## Slint Viewer (`slint-viewer`)

CLI-инструмент: предпросмотр `.slint` с live reload, скриншоты, проверка компиляции.

### Установка

```sh
cargo install --locked slint-viewer
```

Или pre-built бинарник с [релиза](https://github.com/slint-ui/slint/releases/latest): `slint-viewer-linux.tar.gz` (Linux) или `slint-viewer-windows-x86_64.zip` (Windows). Зависимости рантайма на Debian-подобных:

```sh
sudo apt install -y libx11-xcb1 libxcb1 libxkbcommon0 libinput10 libgbm1
```

Мобильные приложения Slint Viewer: Android (Google Play, `dev.slint.viewer`) и iOS/iPadOS/macOS (App Store, id6773729654); работают в remote-режиме.

### Основные сценарии

Открыть файл:

```sh
slint-viewer path/to/myfile.slint
```

`-` вместо пути — читать из stdin. С auto-reload:

```sh
slint-viewer --auto-reload path/to/myfile.slint
```

Скриншот (рендер в файл и выход, без окна; формат — по расширению, `-` пишет PNG в stdout; `SLINT_SCALE_FACTOR` переопределяет scale factor по умолчанию `1`):

```sh
slint-viewer --screenshot screenshot.png path/to/myfile.slint
```

Проверка компиляции (печатает diagnostics и выходит без окна; exit code `1` при ошибке, `0` иначе; warnings печатаются):

```sh
slint-viewer --check path/to/myfile.slint
```

Сохранение/загрузка значений public properties в JSON. `--save-data` пишет при выходе, `--load-data` устанавливает при старте; можно оба (загрузить начальные значения и записать результат). Читаются/пишутся только properties, типы которых сериализуются в JSON; `--save-data` несовместим с `--auto-reload`:

```sh
slint-viewer --save-data output.json path/to/myfile.slint
slint-viewer --load-data input.json path/to/myfile.slint
```

Пример: для компонента

```slint
export component Form inherits Window {
    in-out property <string> name;
    in-out property <int> age;
}
```

JSON-файл выглядит так:

```json
{
    "name": "Alice",
    "age": 30
}
```

### Remote Viewer

`--remote` — viewer не загружает файл, а ждёт подключения live preview редактора по сети и получает UI от него (предпросмотр на другой машине/устройстве):

```sh
slint-viewer --remote
```

Viewer показывает idle-экран с именем и адресом, анонсирует себя в локальной сети; по умолчанию — автоматически назначенный порт на всех интерфейсах; `--remote-address <address>` задаёт адрес и порт. Подключение: открыть live preview в редакторе → **Remote** в комбобоксе справа сверху → ввести адрес; viewer показывает четырёхзначный код, вводится в редакторе (один раз за запуск). Редактор компилирует `.slint`, перезагружает при правках; debug output превью уходит обратно в редактор. `--remote` не принимает путь к файлу и несовместим с `--screenshot` и `--check`. MCU с firmware Slint viewer по USB тоже появляется в диалоге **Remote** (платы/прошивка: `examples/mcu-viewer`).

Pairing:
- `--pairing-code <code>` — всегда требовать этот код из 4–12 цифр вместо сгенерированного (для устройств без дисплея); на недоверенных сетях — не менее 8 цифр.
- `--no-pairing` — принимать любые подключения без pairing и шифрования; только для своих сетей; редактор предупреждает перед каждым подключением.

### Проектный файл

Можно передать `slint-project.json` или его каталог (обязателен ключ `main`). Для конкретного `.slint` с настройками проектного корня — `--project-root <path>` (проектный файл или каталог; указанный `.slint` остаётся точкой входа, даже если `main` задан). `.slint` без `--project-root` не загружает проектный файл. Не совмещать вход «проектный файл/каталог» с `--project-root`. `--style` и `--edition` переопределяют настройки проектного файла; `-I` и `-L` добавляются к его путям.

### Все опции командной строки

Полный и актуальный список: `slint-viewer --help`.

| Option | Description |
|---|---|
| `<path>` | The `.slint` file, project directory, or `slint-project.json` file to load. Required unless `--remote` is given. |
| `-p, --project-root <path>` | Load settings from a project file (`slint-project.json`) or its directory when viewing a `.slint` file. |
| `--auto-reload` | Watch the file system and reload when the file changes. |
| `--load-data <file>` | Load the values of public properties from a JSON file. |
| `--save-data <file>` | On exit, write the values of public properties to a JSON file. Incompatible with `--auto-reload`. |
| `--screenshot <file>` | Render the component to an image and exit. |
| `--check` | Compile the file, print diagnostics, and exit without opening a window. Incompatible with the options above. |
| `--remote` | Start in remote mode and wait for the editor to connect. |
| `--remote-address <address>` | Address and port to listen on in remote mode. Defaults to an auto-assigned port on all interfaces. |
| `--pairing-code <code>` | Always require this pairing code of 4 to 12 digits instead of showing a generated one. |
| `--no-pairing` | Accept any connection without pairing or encryption. |
| `--component <name>` | Load the component with this name. Defaults to the last exported component. |
| `--style <style>` | Set the widget style. Wins over the style of the project file. Defaults to `fluent`. |
| `--edition <edition>` | Set the edition, such as `1.20`. Wins over the edition of the project file. |
| `--backend <backend>` | Override the Slint rendering backend. |
| `-I <path>` | Add an include path for imported `.slint` files or images. Comes before the include paths of the project file. |
| `-L <library=path>` | Add a library path for `@library` imports. Replaces the project file's library of the same name. |
| `--on <callback> <handler>` | Run a shell command when a callback is invoked. |

`-` вместо пути — stdin/stdout. Сборка viewer'а с фичей `gettext` дополнительно принимает `--translation-domain <domain>`, `--translation-dir <dir>`, `--no-default-translation-context` для разрешения `@tr(...)` через gettext-каталоги.

### Callback handlers

`--on` запускает shell-команду при вызове callback; `$1`, `$2`, … заменяются аргументами callback (shell-escaped). Для файла с

```slint
export component MyApp inherits Window {
    callback open-url(string);
    // ...
}
```

подключение команды:

```sh
slint-viewer --on open-url 'xdg-open $1' myfile.slint
```

Использовать одинарные кавычки или экранировать `$`, чтобы shell не развернул `$1`.

### Dialogs

Когда корневой элемент — `Dialog`, стандартные кнопки закрывают его, если на кнопке не задан callback: `ok`, `yes`, `close` — accept; `cancel`, `no` — reject.

### Exit codes

| Code | Meaning |
|---|---|
| `0` | A window was closed, or a dialog was accepted with `Ok`, `Close`, or `Yes`. |
| `1` | A dialog was rejected with `Cancel`, `No`, or the window's close button. Also a compilation error under `--check` or `--screenshot`. |
| `2` | Command-line argument parsing or validation failed. |
| `-1` | Compilation failed (except under `--check` or `--screenshot`). |

### GUI из shell-скрипта

`slint-viewer` умеет показывать GUI из shell-скрипта: `.slint` из stdin через `-`, значения properties обратно JSON-ом через `--save-data -`. Разбор: блог-пост "Showing GUIs from shell scripts" (slint.dev); примеры — `examples/bash`.

Источник: `docs/astro/src/content/docs/guide/tooling/slint-viewer.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/slint-viewer.md

## Проектный файл `slint-project.json`

Имя — константа `FILE_NAME = "slint-project.json"` (`internal/compiler/project_file.rs`). Передача компилятору `/projects/app` или `/projects/app/slint-project.json` эквивалентна. При импорте `.slint` из Node.js или генерации TypeScript-деклараций проектный файл ищется в каталоге исходного файла (для `/projects/app/ui/main.slint` — `/projects/app/ui/slint-project.json`).

Синтаксис — JSON с допустимыми `//` и `/* */` комментариями (при парсинге комментарии перезаписываются пробелами, позиции ошибок сохраняются). `edition` обязателен; `main` обязателен, когда проектный файл или каталог передаётся компилятору; остальное опционально. Неизвестные поля запрещены (`deny_unknown_fields`).

### Пример

```json
{
    "edition": "1.20",
    "main": "ui/main.slint",
    "include-paths": ["ui/shared"],
    "library-paths": {
        "widgets": "ui/widgets"
    }
}
```

### Поля (settings)

| Setting | Type | Description |
|---------|------|-------------|
| `edition` | string | Required. Слаг (behavior) релиза Slint, который использует проект, например `"1.20"`. |
| `main` | string | The `.slint` file to compile when you pass the project file or its directory. |
| `include-paths` | array of strings | Каталоги поиска импортируемых `.slint`-файлов. |
| `library-paths` | object | Отображает имя библиотеки в файл, каталог или проектный файл библиотеки — для `@library`-импортов. |
| `experimental-features` | array of strings | Экспериментальные фичи, например `["interfaces", "match"]`. |
| `metadata` | object | Игнорируется компилятором; может использоваться другим tooling для per-project конфигурации. |
| `$schema` | string | Схема для валидации файла редакторами; компилятор игнорирует. |

Относительные пути разрешаются от каталога с проектным файлом.

### Edition

Тип `SlintEdition` — строка `major.minor`. Константы компилятора 1.20: `FIRST` = `1.18` (поведение Slint 1.18 и ранее), `V1_19`, `V1_20`, `LATEST_BEHAVIOR_CHANGE` = `1.19` (новейшая edition, меняющая поведение компилировавшегося без warnings кода). Поддерживаемый диапазон — между `FIRST` и текущим компилятором; edition новее даёт ошибку с советом обновить Slint. Edition старше `LATEST_BEHAVIOR_CHANGE` вызывает warning вида "'<setting>' is X, so the language behavior changes up to 1.19 don't apply: review them at <url>, then raise it to 1.19" (URL: `https://slint.dev/releases/<version>/docs/slint/guide/language/concepts/editions/#behavior-changes`); отсутствие edition даёт info с советом задать edition в `slint-project.json` или build-настройках. Для `slint!`-макроса в Rust есть атрибут `#[edition = "1.20"]`.

### Which Setting Wins (приоритеты)

Приоритет, от высшего к низшему:
1. Опция, переданная в API или командную строку (например, style).
2. Проектный файл.
3. Компилятор по умолчанию.

`include-paths` и `library-paths` вместо переопределения объединяются: пути из API/CLI ищутся первыми, затем пути проектного файла. Library-путь из API/CLI заменяет одноимённую библиотеку проектного файла; остальные остаются доступны.

### Libraries

Библиотека может иметь собственный проектный файл — имя библиотеки отображается на него:

```json
{
    "edition": "1.20",
    "main": "ui/main.slint",
    "library-paths": {
        "widgets": "../widgets/slint-project.json"
    }
}
```

`@widgets` импортирует `main`-файл библиотеки; доступно только то, что он экспортирует (`@widgets/button.slint` — ошибка). Файлы в каталоге библиотеки используют edition, include-paths и library-paths библиотечного проектного файла — библиотека сохраняет свою edition внутри приложения с другой. Приложению внутри каталога библиотеки (например, примеру) дают собственный проектный файл. Экспериментальные фичи применяются ко всему приложению — включать их в проектном файле приложения.

### Компиляция проекта

Задать `main`, затем передать проектный файл или каталог в build/loading API:

Rust (`build.rs`; настройки `CompilerConfiguration` переопределяют проектный файл; Cargo пересобирает крейт при изменении проектного файла; `slint!`-макрос проектный файл НЕ загружает):

```rust
// build.rs
fn main() {
    slint_build::compile(".").unwrap();
}
```

C++ (`slint_target_sources`; заголовок именуется по main-файлу — остаётся `#include "main.h"`; CMake пересобирает target при изменении проектного файла; CMake передаёт переменную `SLINT_STYLE` компилятору как `--style`; интерпретатор тоже читает проектный файл при загрузке файла/каталога в рантайме):

```cmake
slint_target_sources(my_application .)
```

Node.js (опции `loadFile` переопределяют проектный файл):

```javascript
import * as slint from "slint-ui";

let ui = slint.loadFile(".");
```

Python (аргументы `slint.load_file` переопределяют проектный файл):

```python
import slint

ui = slint.load_file(".")
```

CLI-инструменты `slint-compiler` и `slint-tr-extractor` тоже принимают проектный файл или каталог:

```bash
slint-compiler slint-project.json -o main.h
slint-tr-extractor slint-project.json -o messages.pot
```

Прочее из исходников: `resolve_input` — каталог резолвится в `main`-файл его `slint-project.json`; исходный файл резолвится в себя без загрузки проектного файла; компиляция самого `slint-project.json` даёт ошибку "A `slint-project.json` cannot be compiled directly; pass its directory instead (<dir>)". API-настройки (`Overrides`: `style`, `embed_resources`, `const_scale_factor`, `debug_info`, `library_name`, `rust_module` и др.) побеждают проектный файл; experimental features из overrides заменяют проектные, include-пути добавляются перед проектными, library-путь заменяет одноимённую библиотеку.

### Экспериментальные фичи (`experimental-features`)

Имена — kebab-case, включаются также через `SLINT_ENABLE_EXPERIMENTAL_FEATURES`. Список в компиляторе 1.20 (`internal/compiler/experimental_features.rs`):

| Фича | Даёт |
|---|---|
| `interfaces` | `interface` и `implement`, и `std-widget-interfaces.slint` |
| `shadowable` | `@shadowable` |
| `closures` | Замыкания и функции массивов с ними (`any`, `index-of`) |
| `named-slots` | Named slots и slot forwarding |
| `match` | `match`-элементы |
| `custom-mouse-cursor` | `MouseCursor.custom` |
| `component-container` | `ComponentContainer` и `component-factory` |
| `new-with-existing-window` | Генерируемые Rust-конструкторы `new_with_existing_window` и `new_with_context` |
| `testable` | `@testable` |
| `internal-types` | Внутренние builtin-типы (`SlintInternal`) для превью исходников builtin-стилей |

### Editor support

`slint-lsp` обнаруживает проектные файлы для открытых документов; при нескольких проектах объединяет их настройки. Live preview использует project root, выбранный LSP. Visual Editor без `--project-root` берёт родительский каталог файла как project root; `--project-root <path>` задаёт другой корень, указанный `.slint` остаётся точкой входа.

Источник: `docs/astro/src/content/docs/guide/tooling/project-file.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/project-file.md; `internal/compiler/project_file.rs`; `internal/compiler/experimental_features.rs`

## Редакторы и IDE

### Visual Studio Code

Расширение Slint: syntax highlighting, completion, diagnostics, live preview UI, команда создания проекта из шаблона. Установка: расширение "Slint" (`https://marketplace.visualstudio.com/items?itemName=Slint.slint`). Создание проекта: command palette (`CTRL+Shift+P` / macOS `CMD+Shift+P`) → 'Slint: Create New Project from Template' → выбор языка, папки, имени. Расширение также даёт документацию, UI checks и интерактивные превью в панели Copilot Chat; для отдельного Agents window ставится Slint AI plugin (см. [slint-agent-playbook](slint-agent-playbook.md)).

Источник: `docs/astro/src/content/docs/guide/tooling/vscode.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/vscode.md

### Zed

Расширение [zed-slint](https://github.com/slint-ui/slint/tree/master/editors/zed) (написано Luke Jones, donation; живёт в org slint). Интегрирует актуальный релиз `slint-lsp`: code completion и syntax highlighting. Установка: Zed → Extensions → поиск "slint" → Install для "Slint".

Источник: `docs/astro/src/content/docs/guide/tooling/zed.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/zed.md

### (Neo-)Vim

Vim: LSP через плагин [coc.nvim](https://github.com/neoclide/coc.nvim) (inline diagnostics и completion для `.slint`). Шаги: 1) распознавание `.slint` — плагин [`slint-ui/vim-slint`](https://github.com/slint-ui/vim-slint) или в `vimrc`:

```
autocmd BufEnter *.slint :setlocal filetype=slint
```

2) `slint-lsp` установлен и в PATH. 3) Конфиг coc (`:CocConfig`, файл `coc-settings.json`):

```json
{
  "languageserver": {
    "slint": {
      "command": "slint-lsp",
      "filetypes": ["slint"]
    }
  }
}
```

Neovim: шаг 1 тот же; LSP через [`neovim/nvim-lspconfig`](https://github.com/neovim/nvim-lspconfig); установка сервера — вручную или через [Mason](https://github.com/mason-org/mason.nvim) (`:MasonInstall slint-lsp`, Windows/Linux/macOS). Live preview и подсветка — см. раздел Live Preview. Tree-sitter: с `nvim-treesitter` парсер ставится через `TSInstall slint` (подсветка и отступы).

Источник: `docs/astro/src/content/docs/guide/tooling/neo-vim.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/neo-vim.md

### Helix

Работает из коробки без настройки. Проверка:

```sh
hx --health slint
```

Ожидаемый вывод:

```
Configured language servers:
  ✓ slint-lsp: /home/user/.local/bin/slint-lsp
Configured debug adapter: None
Configured formatter: None
Highlight queries: ✓
Textobject queries: ✓
Indent queries: ✓
```

Live preview: `<space>a` по умолчанию (ключ `code_action`).

Источник: `docs/astro/src/content/docs/guide/tooling/helix.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/helix.md

### Kate

Kate требует файла syntax highlighting для работы LSP — настраивать сначала подсветку. С KDE Frameworks 6.27 поддержка Slint встроена (версия — "Help" → "About Kate"). Ручная установка (Linux):

```sh
mkdir -p ~/.local/share/org.kde.syntax-highlighting/syntax/
wget https://invent.kde.org/frameworks/syntax-highlighting/-/raw/master/data/syntax/slint.xml -O ~/.local/share/org.kde.syntax-highlighting/syntax/slint.xml
```

Windows: скачать `slint.xml` в `%USERPROFILE%\AppData\Local\org.kde.syntax-highlighting\syntax`.

LSP: *Settings > Configure Kate* → раздел *Plugins* → включить *LSP-Client* → в появившемся разделе *LSP Client* → *User Server Settings*:

```json
{
  "servers": {
    "Slint": {
      "path": ["%{ENV:HOME}/.cargo/bin", "%{ENV:USERPROFILE}/.cargo/bin"],
      "command": ["slint-lsp"],
      "highlightingModeRegex": "Slint"
    }
  }
}
```

Live preview: `Alt+Enter` или *LSP Client > Code Action > Show Preview*.

Источник: `docs/astro/src/content/docs/guide/tooling/kate.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/kate.md

### Sublime Text

1. Установить `slint-lsp`. 2. Через Package Control поставить пакет [LSP](https://github.com/sublimelsp/LSP). 3. Скачать в User Package folder (например, macOS `~/Library/Application Support/Sublime Text/Packages/User/`) файлы подсветки: `editors/sublime/Slint.sublime-syntax` и `editors/sublime/Slint.tmPreferences` (raw с master). 4. Скачать туда же `editors/sublime/LSP.sublime-settings`. 5. Поправить путь команды в `LSP.sublime-settings` (`"command": ["/home/YOUR_USER/.cargo/bin/slint-lsp"]`, подставить своего пользователя). 6. Command Palette → "LSP: Enable Language Server Globally" или "LSP: Enable Language Server in Project". 7. Открыть `.slint` — имя сервера появится слева в status bar.

Источник: `docs/astro/src/content/docs/guide/tooling/sublime-text.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/sublime-text.md

### JetBrains IDE

Плагин [kizeevov/slint-idea-plugin](https://github.com/kizeevov/slint-idea-plugin) для платформы IntelliJ; развивается сторонним автором [@kizeevov](https://github.com/kizeevov), не командой Slint.

Источник: `docs/astro/src/content/docs/guide/tooling/jetbrains-ide.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/jetbrains-ide.md

### Qt Creator

Syntax highlighting — тот же формат, что у Kate (файл `slint.xml`). LSP: 1) установить бинарник `slint-lsp`; 2) *Tools > Option* → секция *Language Client*; 3) *Add*; 4) имя "Slint"; 5) file pattern `*.slint` (не MIME types); 6) executable — бинарник `slint-lsp` (без аргументов); 7) *Apply*/*Ok*. Live preview: `Alt + Enter` → *Show Preview*.

Источник: `docs/astro/src/content/docs/guide/tooling/qt-creator.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/qt-creator.md

Прочие редакторы: отсутствие в списке означает лишь "we did not test it, not that it doesn't work". LSP должен работать с большинством редакторов с поддержкой LSP; PR с инструкциями приветствуется.

Источник: `docs/astro/src/content/docs/guide/tooling/manual-setup.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/manual-setup.md

## Каталог `editors/`

`editors/README.md`: папка содержит расширения/конфигурационные файлы для редакторов для лучшей поддержки `.slint`; детали — в документации (manual-setup). Страницы: Visual Studio Code, Kate, Qt Creator, Helix, (Neo-)Vim, Sublime Text, JetBrains IDE, Zed, Manual Setup.

Состав каталога (git, master @ c841fb4): `README.md`, `kate`, `sublime`, `tree-sitter-slint`, `vscode`, `zed`. Связанные ресурсы из manual-setup: Slint Plugin for (Neo)vim (`https://github.com/slint-ui/vim-slint`), Slint TreeSitter Grammar (`https://github.com/slint-ui/tree-sitter-slint`), источник конфигураций (`https://github.com/slint-ui/slint/tree/master/editors`).

Источник: `editors/README.md`

## Figma to Slint

Плагин **Figma to Slint** превращает выделенное в Figma в Slint-исходник: предпросмотр внутри Figma, затем экспорт проекта для продолжения в Slint. Конвертация и предпросмотр локальные, дизайн не уходит во внешние сервисы.

Установка: "Figma to Slint" в Figma Community (plugin id 1474418299182276871), запустить в дизайн-файле.

Предпросмотр: 1) выделить frame/component/instance/слой; 2) запустить **Figma to Slint**; 3) сравнить **Rendered with Slint** с дизайном; 4) изучить **Generated Slint source** под превью. Выделение другого слоя обновляет превью и исходник. Кнопка-pin фиксирует корень превью при выборе других слоёв; сбрасывается при перезапуске плагина или смене страницы/файла. **Copy Slint** копирует исходник (для инспекции или вставки небольшого выделения в существующий файл).

Экспорт: **Export ZIP**, распаковать, открыть `main.slint` в Slint-расширении VS Code. Структура архива:

```text
main.slint
assets/
fonts/
    README.txt
README.txt
```

| File or Folder | Purpose |
| --- | --- |
| `main.slint` | Generated UI source, включая reusable components для поддерживаемых Figma-компонентов и вариантов (variants). |
| `assets/` | Изображения и другие визуальные ассеты, на которые ссылается исходник. |
| `fonts/README.txt` | Требуемые семейства/стили шрифтов и инструкции по добавлению файлов. |
| `README.txt` | Инструкции по открытию проекта и предупреждения конвертации. |

Держать `assets/` и `fonts/` рядом с `main.slint` (относительные пути). Экспорт не реализует логику приложения — behavior, callbacks и data bindings добавляются в Slint-проекте. Экспорт может отличаться от preview-исходника: включает reusable-компоненты и отдельные файлы ассетов.

Design tokens и variants: для поддерживаемых семейств компонентов экспорт создаёт reusable Slint-компоненты со свойствами вариантов; поддерживаемые variable bindings попадают в генерируемый global `DesignTokens`; коллекции с несколькими режимами получают свойства выбора режима; имена смотреть в `main.slint`; diagnostics указывает bindings, оставшие захваченные значения вместо ссылки на токен.

Шрифты: в ZIP не входят; по `fonts/README.txt` добавить шрифты и раскомментировать import-строки в начале `main.slint` (расширения — под свой формат). До добавления шрифтов работает fallback — вид текста и layout могут отличаться; Figma-превью может рендерить текст картинками; project export сохраняет поддерживаемый текст редактируемым — перепроверить с правильными шрифтами.

Dev Mode: для Slint-свойств отдельного слоя выбрать **Slint** в language selector кодовой панели Figma Dev Mode; сниппеты также через VS Code extension от Figma. Dev Mode-сниппеты описывают только выделенный слой; для дочерних слоёв и полного UI — preview и ZIP export плагина.

Источник: `docs/astro/src/content/docs/guide/tooling/figma-inspector.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/figma-inspector.md

## Источники

- `docs/astro/src/content/docs/guide/tooling/vscode.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/vscode.md
- `docs/astro/src/content/docs/guide/tooling/zed.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/zed.md
- `docs/astro/src/content/docs/guide/tooling/neo-vim.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/neo-vim.md
- `docs/astro/src/content/docs/guide/tooling/helix.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/helix.md
- `docs/astro/src/content/docs/guide/tooling/kate.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/kate.md
- `docs/astro/src/content/docs/guide/tooling/sublime-text.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/sublime-text.md
- `docs/astro/src/content/docs/guide/tooling/jetbrains-ide.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/jetbrains-ide.md
- `docs/astro/src/content/docs/guide/tooling/qt-creator.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/qt-creator.md
- `docs/astro/src/content/docs/guide/tooling/manual-setup.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/manual-setup.md
- `docs/astro/src/content/docs/guide/tooling/live-preview.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/live-preview.md
- `docs/astro/src/content/docs/guide/tooling/slint-viewer.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/slint-viewer.md
- `docs/astro/src/content/docs/guide/tooling/project-file.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/project-file.md
- `docs/astro/src/content/docs/guide/tooling/figma-inspector.mdx` — https://docs.slint.dev/latest/docs/slint/guide/tooling/figma-inspector.md
- `editors/README.md` (в локальном снимке рабочее дерево sparse; файл прочитан из git-объектов коммита c841fb4)
- `internal/compiler/project_file.rs`
- `internal/compiler/experimental_features.rs`
