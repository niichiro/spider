---
name: slint-agent-playbook
description: Официальный плейбук Slint для AI-агентов — workflow правки .slint, язык/layout, gotchas, события/меню, иконки/темы, интероп Rust/C++/JS/Python, полировка, отладка и MCP-сервер, установка slint-lsp/slint-viewer, AI-плагины, web-embedding, лицензии.
metadata:
  type: reference
---

# Slint Agent Playbook

**Что здесь:** официальные рекомендации Slint для AI-агентов (skill `slint` + guidance из slint-ui/slint, master c841fb4, 2026-12-05; в разработке 1.20.0, релиз 1.19.1).
**Когда читать:** при любой работе с `.slint`-UI (написание, правка, отладка, ревью), подключении UI к Rust-логике, отладке рендера, вопросах лицензий и инструментов. Связанное: [slint-tooling](slint-tooling.md), [slint-guide-dev](slint-guide-dev.md), [slint-rust-api](slint-rust-api.md), [slint-ecosystem](slint-ecosystem.md).

## 1. Рабочий процесс агента при правке .slint

1. **Узнать версию Slint проекта** (`Cargo.toml`/`Cargo.lock`, `package.json`, `pyproject.toml`, CMake `find_package`/`FetchContent`). Skill рассчитан на **≥ 1.17**; version-specific помечено `(1.17+)`, `(1.18+)`… При более старом пине или точных сигнатурах — верить документам той версии, не догадкам.
2. **Диагностика компилятора после правки:** IDE с расширением Slint — после каждой правки; с 1.17 — `slint-viewer --check ui/main.slint`.
3. **Скриншот и осмотр:** `slint-viewer --screenshot preview.png ui/main.slint`; ревью по разделу 9; интеракции — в запущенном приложении.
4. **Показать рендер:** инлайн-картинка в чате; в CLI-only — абсолютный путь + резюме визуальных проверок.
5. **Предложить** `slint-viewer --auto-reload ui/main.slint` — пользователь смотрит правки вживую.

### Изолированный предпросмотр компонента

```slint
export component Preview inherits Window {
    width: 320px;
    height: 160px;
    background: transparent;
}
```

Компонент — прямо в Window с явными размерами; позицию не задавать (Slint отцентрирует); Window — с небольшим запасом. Фон — только по запросу. Window/фон/layout существующего приложения сохранять.

### .slint за 30 секунд

Декларативно и реактивно: binding перевычисляется при изменении всего, что читает.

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

Направления: `in`/`out`/`in-out`/`private`; двусторонний `a <=> b`; `if cond : E {}`, `for it[i] in model : E {}`; общее состояние/интероп `export global Foo { ... }`; одноразовый `init => { ... }`.

### Документация: `.md`-версии страниц

Документация — авторитет по сигнатурам. [docs.slint.dev](https://docs.slint.dev/) или `https://releases.slint.dev/<version>/docs` под версию проекта. ~10× меньше токенов `(1.17+)`: завершающий слеш → `.md`: `…/property-types/colors-and-brushes/` → `…/property-types/colors-and-brushes.md`. Это сырой MDX: пропускать `import`; часть сниппетов — во внешних файлах.

Reference-файлы skill — просматривать до работы в области:

| Файл | Читать когда… |
|---|---|
| `setup.md` | Начало проекта / сборка (Rust/C++/Node/Python). |
| `reference/language-and-layout.md` | Компоненты; элемент не размерается/не заполняется. |
| `reference/gotchas.md` | Не компилируется; странности цветов/единиц/математики/enum. |
| `reference/events-and-overlays.md` | Клики/клавиши/модификаторы; поповеры/меню/context menu. |
| `reference/icons-and-theming.md` | Иконки; light/dark тема. |
| `reference/interop.md` | Логика хоста (модели, callbacks, globals). |
| `reference/polish.md` | UI работает, но выглядит грубо; ревью скриншота. |
| `reference/debugging-and-mcp.md` | Рантайм-отладка, headless/CI, скриншоты, MCP. |
| `reference/licensing.md` | Лицензия; closed-source приложение. |
| `reference/web-embedding.md` | Живой `.slint`-превью на веб-странице/в HTML-отчёте. |
| `tools-install.md` | Установка `slint-lsp` / `slint-viewer`. |

Источник: `ai-plugins/skills/slint/SKILL.md`

## 2. Установка slint-lsp / slint-viewer

- `slint-lsp` — language server (диагностика, hover, go-to-definition, форматирование) для любого LSP-клиента.
- `slint-viewer` — рендер `.slint` standalone: live preview с hot-reload или headless-скриншот (`--screenshot`).

Плагин Claude Code использует `slint-lsp` и даёт `check_slint` (диагностика + скриншоты). Держать CLI на `PATH`.

### Prebuilt (предпочтительно)

`https://github.com/slint-ui/slint/releases/latest/download/slint-<tool>-<suffix>`, `<tool>` = `lsp`|`viewer` (пин: `…/releases/download/v<version>/…`):

| Суффикс | Бинарник |
|---|---|
| `x86_64-unknown-linux-gnu.tar.gz`, `universal-apple-darwin.tar.gz` (macOS) | `slint-<tool>/` |
| `aarch64-unknown-linux-gnu.tar.gz`, `armv7-unknown-linux-gnueabihf.tar.gz` | `slint-<tool>-<suffix без .tar.gz>/` |
| `x86_64-pc-windows-msvc.zip`, `aarch64-pc-windows-msvc.zip` | `.exe` на верхнем уровне |

```sh
curl -fsSL https://github.com/slint-ui/slint/releases/latest/download/slint-viewer-x86_64-unknown-linux-gnu.tar.gz | tar xz
install slint-viewer/slint-viewer ~/.local/bin/
```

Prebuilt `slint-viewer` включает `mcp`. Debian/Ubuntu: `sudo apt install -y libx11-xcb1 libxkbcommon0 libinput10 libgbm1`.

### cargo install

```sh
cargo install --locked slint-lsp
cargo install --locked slint-viewer --features mcp
```

Бинарники — в `$HOME/.cargo/bin` (на `PATH` при rustup). Для master: + `--git https://github.com/slint-ui/slint`. `--features mcp` `(1.18+)` — MCP-доступ к запущенному `.slint`; иначе не нужен.

Источник: `ai-plugins/mcp/guidance/tools-install.md`

## 3. Setup проектов

Шаблоны: Rust <https://github.com/slint-ui/slint-rust-template>; C++ (`FetchContent`) <https://github.com/slint-ui/slint-cpp-template>; Node.js <https://github.com/slint-ui/slint-nodejs-template>; Python <https://github.com/slint-ui/slint-python-template>.

Устройство: Rust компилирует `.slint` в сборке — `slint-build::compile()` в `build.rs`, `slint::include_modules!()` в main; C++ — `slint_target_sources()` + `Slint::Slint`; Node.js (`slint-ui`) и Python (wheel `slint`) грузят `.slint` в рантайме.

Python: `requires-python` wheel `slint` следует за свежими CPython; если `uv add`/`pip install` берёт старый Slint — поднять `requires-python` (и `.python-version` для uv) до свежего wheel на PyPI, прежде чем пинить Slint.

Диагностика + PNG первого кадра — `check_slint`, если доступен; иначе `slint-viewer ui/main.slint` (hot reload). Бизнес-логика — раздел 8.

Источник: `ai-plugins/mcp/guidance/setup.md`

## 4. Язык .slint и layout

### Язык

- Свойства: `[in|out|in-out|private] property <type> name[: default];` — явность на всём через границу компонента.
- `name: expr;` на элементе — *реактивный* binding; `name = expr;` в callback — императивное присваивание. `in` нельзя писать изнутри.
- Двусторонний `a <=> b`. Callbacks: `callback foo(int) -> int;` объявляет, `foo(arg) => { … }` обрабатывает (именованные параметры, не `$0`). Функции: `function name(a: type) -> type { … }`. `pure` — чтобы звать из binding (bindings без побочных эффектов).
- Потоки: `if cond : Elem {}`; `for item[index] in model : Elem {}` (`for i in 5 :` → `0..4`). В выражениях тернарник `cond ? a : b`.
- Id: `name := Element { … }` (свойства `id` нет). `@children` форвардит children. `export global Foo { … }` — общее состояние. `init => { … }` — однократно.
- `self`/`root`/`parent` — текущий/корень компонента/родитель. Голое `foo` — *ближайшее* в скоупе; квалифицировать `root.` для явности.

### Layout и размеры

- Layouts (`VerticalLayout`, `HorizontalLayout`, `GridLayout`, padded `*Box`); `x`/`y` — для оверлеев и кастомного рисования.
- `FlexboxLayout` — для переноса строк (`flex-wrap` по умолчанию `wrap`, в отличие от CSS); без переноса — `HorizontalLayout`/`VerticalLayout`.
- `padding`/`spacing` — только на layout-элементах. Отступ у `Text`: `HorizontalLayout { padding-left: 6px; Text {…} }`.
- Fill vs preferred: контейнеры и графические элементы (`Rectangle`, `TouchArea`, `FocusScope`, layout'ы, …) заполняют родителя; `Text`/`Image` — preferred-размер. Кастомный компонент наследует поведение корня. Растянуть не-заполняющий: `width: 100%; height: 100%` или layout.
- Вне layout implicit-размер без `x`/`y` — *центр* родителя; `x: 0; y: 0;` — левый верхний угол.
- Распределение места: `horizontal-stretch`/`vertical-stretch`, `min/preferred/max-width/height`; растянутый `Rectangle { }` — спейсер.
- Z-порядок: поздние siblings сверху.
- Верхнеуровневый экспортируемый компонент — наследник `Window` или `Dialog`.

Источник: `ai-plugins/mcp/guidance/reference/language-and-layout.md`

## 5. Gotchas и типовые ошибки компилятора

Сообщения цитируются дословно — сверять со своим:

| Ошибка/ситуация | Фикс |
|---|---|
| **`Invalid unit 'em'`** | Нет `em`; сообщение перечисляет валидные единицы. Font-relative — `rem`, не рукопереведённый `px` (`0.04em` → `0.4px` молча ломает масштабирование). |
| **`Cannot convert float to length. Use an unit, or multiply by 1px to convert explicitly`** (также `int to length`, `float to angle`, …) | Юнит-типы ≠ числа. `value * 1px` / `len / 1px`; углы `* 1deg` / `/ 1deg` (тригонометрия — `angle` на входе и выходе). |
| **`Unknown unqualified identifier 'hsl'`** | Есть `hsv`, нет `hsl`. Цвета: hex, `rgb()`, `rgba()` (альфа `0.0..1.0`), `hsv()`, `oklch(l, c, h)` (`l` — `0..1`; `100%` хромы → `0.4`). Хелперы `.mix()`, `.with-alpha()`, `.brighter()` — на странице colors & brushes. |
| **`padding only has effect on layout elements`** (warning; также `spacing`) | Обернуть в layout (раздел 4). |
| **Литерал `${name}`/`{name}` в UI** (без диагностики) | Интерполяция — backslash-brace: `"Count: \{root.count}"`. |
| **Математика** | Работают `floor(x)`, `max(a, b)`, `x.floor()`, `x.clamp(lo, hi)`, namespace `Math`. `/` никогда не целочисленное — float; присваивание в `int` молча обрезает к нулю; `.floor()`/`.round()`/`.ceil()` — явно. |
| **Enum** | `EnumName.value`; builtins lowercase (`PointerEventKind.down`, `ColorScheme.dark`); клавиши CamelCase в `Key` (`Key.Escape`, `Key.UpArrow`). |
| **Трансформации** (`transform-rotation`, `transform-scale`, `transform-origin`) | Визуальны для элемента и потомков; layout-бокс прежний. |
| **Градиенты** | `@linear-gradient(angle, color stop%, …)`; `@radial-gradient(circle [radius] [at x y], color stop%, …)` (всегда круговой; radius/center `(1.17+)`); `@conic-gradient([from angle] [at x y], color deg, …)`. |
| **Анимации** | На *свойствах*, внутри элемента, чьё свойство меняется: `animate width { duration: 200ms; }`. |
| **Биндить только при переопределении дефолта** | Небайнденые `visible`, `opacity`, `x`, … — константы компилятора; в layout явный `x: 0` перекрывает вычисленную позицию. |
| **Элемент за `if` создаётся заново при каждом появлении** (без диагностики — просто «не срабатывает»; проект Spider, 1.19.1) | `changed <свойство>` не вызывается на стартовое значение. То, что должно случиться «при появлении» (панель открыта → читать с конца), — в `init => { … }`. Колбэк глобала из `init` работает только для динамических элементов (за `if`), не для статических. |
| **`changed` на свойстве глобала** (`changed AppData.x => { … }`) | Не разрешён: `changed` — только на свойстве того же элемента. Зеркалировать: `private property <T> x-mirror: AppData.x; changed x-mirror => { … }`. |

Источник: `ai-plugins/mcp/guidance/reference/gotchas.md`

## 6. События, оверлеи, меню

### Ввод

- **`TouchArea`**: `clicked` не различает модификаторы; модификаторы/кнопки — `pointer-event(ev)`: `ev.kind == PointerEventKind.down`, `ev.button == PointerEventButton.right`, `ev.modifiers.control/.meta/.shift`. Также `double-clicked`, `has-hover`, `pressed`, `mouse-x`/`mouse-y` (локальные), `absolute-position` (координаты окна), `mouse-cursor`. Правокнопочные *меню* — `ContextMenuArea`, не `pointer-event`.
- **`FocusScope`** для клавиш (docs: [key event delivery](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/focusscope/#key-event-delivery)): `key-pressed` на обёртке видит лишь клавиши, отклонённые фокусированным ребёнком; `capture-key-pressed` — *до* ребёнка: шорткаты, которые съест `TextInput` (например Ctrl+A). Хендлеры возвращают `accept`/`reject`. Начальный фокус — декларативно `forward-focus`; инпуты/виджеты вкладывать *внутрь* скоупа — это вложение (не императивный `fs.focus()` по клику на фон) чинит «шорткаты умерли после клика в инпут».

### Оверлеи, поповеры, контекстные меню

- Контекстные меню — builtin `ContextMenuArea` (без import): правый клик *и* клавишная menu-клавиша, пункты в accessibility — рукописный overlay не даёт ни того, ни другого. `MenuBar` — прямо на `Window`. `PopupWindow` — generic авто-закрывающиеся попапы.
- Точное позиционирование неменю-поповера (панель у кнопки) — ручной overlay: ребёнок top-level `Window`, гейт `if open : …`; `absolute-position` локален окну — под другим корнем вычесть `absolute-position` родителя overlay; полнооконный backdrop `TouchArea` позади — закрытие по клику (панель поверх должна принимать ввод сама, иначе клики по её неинтерактивным местам проваливаются в backdrop — проверено на 1.19.1, см. [slint-window-layouts](slint-window-layouts.md)); анкор `widget.absolute-position.x/.y` (+ height) с клампом: `x.clamp(8px, root.width - panel.width - 8px)`.
- Панель прямо под `Window` по умолчанию *заполняет* окно — `height: layout.preferred-height;` для размера по контенту.

Источник: `ai-plugins/mcp/guidance/reference/events-and-overlays.md`

## 7. Иконки и темизация

### Иконки

```slint
import { Palette } from "std-widgets.slint";

component FolderIcon {
    Image {
        source: @image-url("icons/folder.svg");
        width: 24px; height: 24px;
        colorize: Palette.foreground;   // repaint a monochrome icon to match the theme
    }
}
```

SVG масштабируется чисто; `colorize` перекрашивает кистью — один монохромный ассет на обе схемы. Глифы сырой геометрией без файлов — **генерировать `.svg`** и грузить через `Image`, не рисовать инлайн-`Path` (`Path` — для вычисляемых/анимируемых форм, не для наборов иконок).

### Темизация light/dark

- `Palette.color-scheme` (из `std-widgets.slint`) отражает light/dark ОС, живое; присваиваемо — форсировать схему нативных виджетов.
- Паттерн: один `export global Theme` — все токены как `out property` по `dark` bool от палитры + оверрайд пользователя:

```slint
import { Palette } from "std-widgets.slint";

export enum ThemePreference { system, light, dark }

export global Theme {
    in property <ThemePreference> preference;  // defaults to system
    out property <bool> dark:
        preference == ThemePreference.dark ? true
        : preference == ThemePreference.light ? false
        : Palette.color-scheme == ColorScheme.dark;
    out property <brush> bg: dark ? #1e2025 : #ffffff;
}

export component Card inherits Rectangle {
    background: Theme.bg;   // reacts to scheme and preference changes
}
```

Компоненты читают `Theme.bg` и т.п. — переключение темы автоматично.

Источник: `ai-plugins/mcp/guidance/reference/icons-and-theming.md`

## 8. Интероп с бизнес-логикой (Rust / C++ / JS / Python)

Хост-интероп — через `export global`-ы, не протаскивание свойств/callbacks через компоненты: один global для состояния, которое хост пушит, один для действий, которые хост обрабатывает (смешанный тоже идиоматичен).

```slint
// globals.slint
export struct Row { id: int, name: string, selected: bool }
export global AppData {           // host pushes models/state in
    in property <[Row]> rows;
}
export global Logic {             // UI calls these; host handles them
    callback row-clicked(int);
    callback refresh();
}
```

Любой компонент читает `AppData.rows` / зовёт `Logic.row-clicked(...)` напрямую.

### Rust

```rust
slint::include_modules!();
use slint::{ModelRc, VecModel};

let ui = MainWindow::new()?;
ui.global::<AppData>().set_rows(ModelRc::new(VecModel::from(rows))); // Vec<Row>
ui.global::<Logic>().on_row_clicked(move |i| { /* … */ });
ui.run()
```

- Kebab→snake: `row-clicked` → `on_row_clicked`, сеттеры `set_...`.
- `[T]` → `ModelRc<T>`; живые обновления — держать `Rc<VecModel<T>>` и мутировать (`push`/`set_row_data`), не заменяя модель.
- Типы: `string` ↔ `SharedString`; `length`/`float` ↔ `f32`; `int` ↔ `i32`; `brush`/`color` ↔ `slint::Brush`/`Color`.
- Логика и источник истины — в хосте; отдавать отсортированную/отфильтрованную модель, `.slint` рендерит и форвардит. Таймеры — `slint::Timer`; из других потоков — `slint::invoke_from_event_loop` + `Weak`.

### C++

```cpp
#include "main.h"   // generated by slint_target_sources; named after the .slint file
#include <slint.h>  // also brings in slint::Timer, VectorModel, SharedString, Color

struct App {
    slint::ComponentHandle<ns::AppWindow> ui;       // `ns` = the NAMESPACE you passed
    App() : ui(ns::AppWindow::create()) {           // no default ctor: init in the list
        const auto &logic = ui->global<ns::Logic>();
        logic.set_rows(std::make_shared<slint::VectorModel<ns::Row>>(rows)); // a `[Row]` field
        logic.on_row_clicked([this](int i) { /* … */ });
    }
};
```

- **`global<T>()` → `const T&`, globals некопируемые:** `const auto &g = ui->global<T>();` — `auto g = …` не компилируется. Сгенерированные `set_*`/`on_*` `const` — const-ref достаточен.
- **`ComponentHandle<T>` без конструктора по умолчанию:** создание в member-initializer list, не присваиванием в теле.
- Kebab→snake: `row-clicked` → `on_row_clicked`, поле `kind-label` → `.kind_label`. `[T]` ↔ `std::shared_ptr<slint::Model<T>>`: `slint::VectorModel<T>` + `set_rows(...)` или мутация одной модели. `string` ↔ `slint::SharedString`, `color` ↔ `slint::Color` (`Color::from_rgb_uint8(r,g,b)`).
- `slint::Timer` из `<slint.h>`; держать member'ом: `t.start(slint::TimerMode::Repeated, std::chrono::milliseconds(900), cb)`.
- Сборка: `slint_target_sources(tgt ui/main.slint NAMESPACE ns)` → хедер; линковать `Slint::Slint`. Свойство `foo` генерирует `set_foo` — не объявлять ещё и `callback set-foo()`: коллизия.

### JS / Python

Те же globals/структуры через API языка (геттеры/сеттеры + callbacks); имена: snake_case в Python, camelCase в JS. Тот же сплит host-logic/view.

Источник: `ai-plugins/mcp/guidance/reference/interop.md`

## 9. Визуальная полировка (чек-лист)

Отрендерить (скриншот или MCP, раздел 10) и проверить до сдачи работы.

**Spacing/выравнивание:** padded `VerticalBox`/`HorizontalBox` вместо сырых layouts с ручным padding; одна шкала spacing (кратные 8px, половинка 4px где тесно) для всех `spacing`/`padding` — разрозненные one-off неопрятны; form-лейблы/поля — `GridLayout`, не вложенные боксы на глаз; растянутый `Rectangle { }` — спейсер: центрирование/right-alignment через stretch, не хардкод зазоров.

**Цвет/типографика:** цвета из `Palette` (std-widgets: `background`, `foreground`, `alternate-background`, `control-background`, `accent-background`, `border`, …) или единого global `Theme` — разрозненные hex ломают dark mode; вторичный текст из палитры: `Palette.foreground.transparentize(0.4)`; шрифты в `rem` по малой шкале (body, secondary, heading), не свой `px` на лейбл.

**Виджеты/состояния:** std-widgets вместо самописных — focus, hover, accessibility бесплатно и в стиле платформы; кастомные интерактивные реагируют: `mouse-cursor`, фон по `has-hover`, `animate` background/opacity 150–200ms.

**Ревью скриншота:** обрезанный текст, элементы впритык к краю окна, несведённые baseline, непоследовательные зазоры у похожих элементов, переполнение при контенте длиннее тестовых данных; обе схемы — рендерить обе (тема через `--load-data` или `Palette.color-scheme`).

Когда UI хорош — предложить закоммитить скриншот и показать в `README.md`: `![screenshot](screenshot.png)`.

Источник: `ai-plugins/mcp/guidance/reference/polish.md`

## 10. Отладка, headless-рендеринг и MCP-сервер

### Типовые проблемы

- **Binding loops:** свойство зависит от себя через цепочку — разорвать промежуточным свойством.
- **Элемент не виден:** `width`/`height` (могут быть `0` вне layout), `visible`, `opacity`, `clip`, z-order (поздние siblings сверху).
- **Производительность:** длинные списки — `ListView` (виртуализирует; `for` в `ScrollView` инстанцирует каждую строку); слои `opacity`/`clip` плоско — уровень вложенности = render pass.
- **Размытые растянутые картинки:** `Image` сглаживает; pixel art — `image-rendering: pixelated`.
- Ошибки компиляции/sizing — разделы 4–5.

### Хелперы

`debug("msg", expr)` → stderr; `SLINT_DEBUG_PERFORMANCE=refresh_lazy,console` — диагностика кадров; `SLINT_BACKEND=winit-skia` / `winit-femtovg` / `winit-software` — выбор backend/renderer, `SLINT_BACKEND=headless` (нужен `--features slint/mcp`) — без дисплея; `Window::take_snapshot()` (Rust) — окно в пиксельный буфер.

### `slint-viewer --check` и `--screenshot`

`slint-viewer --check ui/main.slint` `(1.17+)` — компиляция и диагностика без окна: exit 1 при ошибках, иначе 0 (warnings печатаются); `-I`/`-L`/`--style`. Быстрый per-file check; хост-сборка — только для интеропа.

`slint-viewer --screenshot` `(1.17+)` — рендер компонента в изображение без оконной системы и кода приложения:

```sh
slint-viewer --screenshot out.png ui/main.slint              # .png/.jpg, or - for stdout
slint-viewer --screenshot out.png --component MyCard ui/widgets.slint
slint-viewer --screenshot out.png --load-data props.json ui/main.slint
```

- Без `--backend` — headless software backend (без X/Wayland/Xvfb), preferred-размер, выход. Флаги: `--component` (дефолт — последний экспортированный), `--style`, `-I`/`-L`, `SLINT_SCALE_FACTOR`.
- `Error: take_snapshot() called on window with invalid size` = preferred-размер нулевой: явные `width`/`height` корню или `--size WIDTHxHEIGHT` (например `--size 360x800`) `(1.18+)` без правки файла (для проверки компиляции — `--check`).
- `--load-data file.json` задаёт свойства корня *и* `global`-синглтоны: `{"Theme.dark": true}` или `{"AppData": {"rows": [...]}}`. Хост-логика не выполняется — для реального состояния MCP или `Window::take_snapshot()`.

Скриншот — в чат при поддержке инлайна; иначе абсолютный путь + резюме проверенного.

### In-chat превью (плагин)

`check_slint` — диагностики + PNG первого кадра. Checker: PNG, JPEG, SVG, SVGZ; прочие raster — конвертировать. Ровно одно из `path`/`source`, опционально `style`; для файлов также `projectRoot`. Возвращённый PNG — первичное ревью и скриншоты в чат.

Live Preview (`publish_preview`): `prepare_preview: true` при проверке — живая карточка. `previewId` — только при успешных компиляции и рендере (warnings не блокируют); `publish_preview` — только с этим ID. Подготовки: 15 минут, лимит 16, расходуются при публикации; истёкшие — новая проверка. Карточка хранит оригинальный source/путь (в т.ч. восстановление); файловые превью перечитывают source, imports, шрифты, изображения с диска. Browser-рендерер карточки может отличаться визуально и поддерживает больше форматов. `get_preview_screenshot` — после интеракций, при проблемах браузерного рендера или явном запросе. Ошибки карточки видны в превью и через явные скриншоты.

### Включение MCP-сервера `(1.17+)`

Walk UI-дерева, accessibility-свойства, скриншот, симуляция кликов/драгов/набора в работающем приложении — лучший способ проверить интеракции («unknown feature» = Slint стар). Всегда: `SLINT_EMIT_DEBUG_INFO=1` на этапе *сборки* (сохраняет element ID/локации) + `SLINT_MCP_PORT` в рантайме (bind `127.0.0.1:<port>`, лог `Slint MCP server listening on …`); фича `mcp` — в библиотеке Slint.

- **Rust:** `--features slint/mcp` в командной строке (**не** в `Cargo.toml`):
  ```sh
  SLINT_EMIT_DEBUG_INFO=1 SLINT_MCP_PORT=9315 cargo run --features slint/mcp
  ```
- **slint-viewer** `(1.18+)`: MCP к любому `.slint` без кода приложения; prebuilt несёт `mcp`, cargo install — явный `--features mcp`:
  ```sh
  SLINT_MCP_PORT=9315 slint-viewer ui/main.slint
  ```
- **C++:** релизные пакеты без `mcp` — сборка из исходников с `-DSLINT_FEATURE_MCP=ON`.
- **Headless** (CI/контейнер/песочница): плюс `SLINT_BACKEND=headless` — весь тулсет с `take_screenshot` без X/Wayland/Xvfb; суффикс `headless-software`/`headless-skia` форсирует растеризатор; без `SLINT_BACKEND` headless — fallback при неудаче обычного backend. MCP-ориентированная точка входа (нужна `slint/mcp`), значение может меняться:
  ```sh
  SLINT_EMIT_DEBUG_INFO=1 SLINT_MCP_PORT=9315 SLINT_BACKEND=headless cargo run --features slint/mcp
  ```
- **Node.js:** dev-зависимость `slint-ui-dev` (та же версия, что `slint-ui`) — бинарник с MCP (и system-testing), грузится автоматически лишь при `SLINT_MCP_PORT` (или `SLINT_TEST_SERVER`); импортировать нечего:
  ```sh
  npm install --save-dev slint-ui-dev
  SLINT_EMIT_DEBUG_INFO=1 SLINT_MCP_PORT=9315 node app.js
  ```
- **Python:** wheel `slint-dev` той же версии (`uv add "slint[dev]"`); грузится автоматически при тех же переменных; задать до import slint:
  ```sh
  uv add "slint[dev]"
  SLINT_EMIT_DEBUG_INFO=1 SLINT_MCP_PORT=9315 uv run app.py
  ```

Подключение: `http://localhost:9315/mcp`, Streamable HTTP / JSON-RPC. Локальные MCP-эндпоинты в чате — только inline-code/код-блок, не голый URL (хосты авторендерят `http://127.0.0.1...` как веб-превью). Надёжный клиент — `curl` с `Accept`:

```sh
# List tools (confirms the server is up)
curl -s -X POST http://127.0.0.1:9315/mcp \
  -H "Content-Type: application/json" -H "Accept: application/json, text/event-stream" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'

# Screenshot — pipe to a file; the base64 payload breaks naive inline JSON parsing
curl -s -X POST http://127.0.0.1:9315/mcp \
  -H "Content-Type: application/json" -H "Accept: application/json, text/event-stream" \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"take_screenshot","arguments":{"windowHandle":{"index":"1","generation":"1"}}}}' > shot.json
```

Инструменты (типовые): `list_windows`, `get_window_properties`, `get_element_tree`, `get_element_properties`, `find_elements_by_id` (квалифицированный id `MyComponent::my-button`), `query_element_descendants`, `take_screenshot`, `click_element`, `drag_element`, `invoke_accessibility_action`, `set_element_value`, `dispatch_key_event`, `start`/`stop_event_recording`; большинство принимает handles из `list_windows`/tree-вызовов.

Советы: элементам id (`foo := Rectangle {}`) → `find_elements_by_id` (`ComponentName::id`); прогнать сценарий (`click_element`, `dispatch_key_event`) → `take_screenshot`; Claude Code читает проектный `.mcp.json` — `{"mcpServers": {"my-app": {"type": "http", "url": "http://localhost:9315/mcp"}}}` — подключение автоматично, пока приложение работает.

Источник: `ai-plugins/mcp/guidance/reference/debugging-and-mcp.md`

## 11. Устройство embedded MCP-сервера (внутренности)

Testing backend встраивает [MCP](https://modelcontextprotocol.io/)-сервер: клиенты (например Claude Code) инспектируют и управляют работающим приложением по HTTP. MCP-транспорт делит introspection-слой с system-testing (protobuf/TCP): общий `IntrospectionState` (арены окон/элементов), protobuf-типы, `ElementHandle` API; MCP — тонкая JSON-RPC/HTTP-обёртка (`mcp_server.rs`) рядом с `systest.rs` (TCP/protobuf).

- **Feature gating:** cargo-фича `mcp` (`internal/backends/testing/Cargo.toml`, проброс через `internal/backends/selector/Cargo.toml`, публичная `slint/mcp`); рантайм — `SLINT_MCP_PORT` (не задан → `mcp_server::init()` выходит сразу, без накладных), `SLINT_MCP_HOST` (дефолт `127.0.0.1`).
- **Инициализация:** `init_testing_backends()` (`internal/backends/selector/lib.rs`) после создания платформы: `introspection::ensure_window_tracking()` ставит window-shown hook; второй hook лениво (OnceCell) стартует TCP listener на первом показе окна; задача — на event loop через `context.spawn_local()`.
- **IntrospectionState:** thread-local `Rc`; `windows` — `SlotMap<ArenaIndex, TrackedWindow>` (weak на `WindowAdapter`), `element_handles` — `SlotMap<ArenaIndex, TrackedElement>` (с тиком последнего использования), `element_handle_clock` — `Cell<u64>`. Ключи — generational `ArenaIndex` (slotmap; не крейт `generational_arena`).
- **Handles:** wire-формат proto `Handle {index, generation}`; конверсии `index_to_handle()`/`handle_to_index()`; generation ловит стейл при переиспользовании слота. Window- и element-handle одной формы — клиенты (LLM) путают: разные `description` у `windowHandle`/`elementHandle` в `tool_definitions()` + пояснения в `initialize`.
- **Eviction/валидность:** арена элементов — кап 10 000 (`ELEMENT_HANDLE_CAP`); handle «использован» при возврате в ответе и поиске в запросе; LRU-вытеснение до восьмой части ниже капа (`ELEMENT_HANDLE_EVICTION_SLACK`); root-хендлы окон не вытесняются. `IntrospectionState::element()` проверяет `is_valid()` — уничтоженный элемент → чистка стейла и ошибка.
- **Testable-свойства:** `element_properties()` заполняет `testableProperties` через `ElementHandle::testable_properties()`/`testable_property_value()`, читая компиляторную per-element таблицу (`ItemTreeVTable::element_testable_properties` / `element_testable_property_value`; `SubComponent::testable_properties` в LLR). Значения через vtable — строки в кодировке `i_slint_core::debug_info`; `mcp_server.rs::convert_testable_property_values` ретайпит в JSON bool/числа (`get_element_properties`, `get_element_tree`). Таблица — только при компиляции с debug info; генератор без поддержки даёт «unsupported» (как `note`). Только свойства с экспериментальным атрибутом `@testable` (любая видимость); компилятор сохраняет их и биндинги — листинг не зависит от оптимизатора.
- **Протокол:** MCP Streamable HTTP; `POST /mcp` (или `POST /`), `Content-Type: application/json`, JSON-RPC 2.0. Stateless; batch отклоняются. HTTP на `async-net` + `httparse`, без фреймворка: keep-alive, CORS preflight (`OPTIONS`), origin — только `localhost`/`127.0.0.1`/`::1`, тело ≤ 4 MB. Безопасность: bind `127.0.0.1` (`SLINT_MCP_HOST` — иначе, напр. `0.0.0.0`); не-localhost origin → 403 (браузерные клиенты — только та же машина; небраузерные без `Origin` не затронуты); аутентификации нет (dev/testing).
- **Dispatch:** `tools/call` → `handle_tool_call()` по имени; параметры — proto request-типы (pbjson `Deserialize`), вызовы `IntrospectionState`, ответ в JSON. `initialize` содержит поле `instructions` (workflow, формат handle, enum, синтаксис запросов) — основная документация для AI-клиентов.
- **Proto pipeline (`build.rs`), общий для обеих фич:** `protox` компилирует `slint_systest.proto` (без `protoc`) → `prost-build` → `proto.rs` → `pbjson-build` → `proto.serde.rs`; MCP — serde_json, system-testing — бинарный prost.
- **Проверка `take_screenshot`:** `SLINT_BACKEND` при недоступном renderer тихо падает в fallback — бинарник без `renderer-skia` примет `winit-skia` и отрендерит имеющимся. Проверить линковку: `nm -gU <binary> | grep -c i_slint_renderer_skia` (0 = не скомпилирован). Убедиться, что изменение состояния дошло до приложения (перечитать accessible-свойство), прежде чем считать «no pixel diff» багом рендера.
- **Новый инструмент:** типы в `slint_systest.proto` (JSON-схема `inputSchema` автогенерится) → `ToolDef` в `TOOLS` (`mcp_server.rs`) → match-arm в `handle_tool_call()` → при надобности методы в `IntrospectionState` (`introspection/mod.rs`) → обновить `instructions`, если меняется workflow.

Ключевые файлы: `internal/backends/testing/introspection/mod.rs` (IntrospectionState, арены, операции), `introspection/proto.rs` (конверсии в proto-типы), `mcp_server.rs` (HTTP, JSON-RPC dispatch, определения инструментов), `systest.rs` (TCP/protobuf транспорт), `slint_systest.proto` (источник истины типов), `build.rs` (proto pipeline), `internal/backends/selector/api.rs` (инициализация backend, hook старта MCP).

Источник: `docs/development/mcp-server.md`

## 12. AI-плагины и MCP-сервер slint-docs

Плагины для Claude Code, Codex, Antigravity и VS Code Agents несут Slint skill (объясняет Slint-инструменты хоста, ссылает на development references). Для bundled preview-сервера — Node.js 24 на `PATH`. Standalone skill покрывает язык `.slint`, layouts, gotchas, интероп и embedded MCP. Источник — [slint-ui/ai-plugins](https://github.com/slint-ui/ai-plugins).

| Инструмент | Установка |
|---|---|
| Claude Code | `/plugin marketplace add slint-ui/ai-plugins` → `/plugin install slint@slint` |
| Codex | `codex plugin marketplace add slint-ui/ai-plugins` → `codex plugin add slint@slint`; перезапустить Codex |
| VS Code Agents | Command Palette → **Chat: Manage Plugin Marketplaces** → **Add Marketplace** → `slint-ui/ai-plugins` → **Customizations** → **Browse** → установить **Slint** |
| Antigravity | `agy plugin install https://github.com/slint-ui/ai-plugins/tree/master/mcp` → в `~/.gemini/config/plugins/` (доступен во всех проектах); перезапустить |
| GitHub CLI | `gh skill install slint-ui/ai-plugins slint --agent codex` или `--agent claude-code`; также Cursor, Gemini CLI, Windsurf и др. ([`gh skill install`](https://cli.github.com/manual/gh_skill_install)); перезапустить агент |
| npx skills | `npx skills add slint-ui/ai-plugins --skill slint` ([skills CLI](https://github.com/vercel-labs/skills)); Claude Code, Cursor и др.; в проектную директорию skills, `-g` — глобально |

С skill'ом ассистент следует конвенциям Slint при написании/отладке/ревью `.slint` и подключении к Rust, C++, JavaScript, Python; проверяет рендер скриншотами до сдачи. Skill подключает ассистента к MCP-серверу работающего приложения: инспекция через accessibility-дерево, управление мышью/тачем/клавиатурой, скриншоты — на существующих accessibility/testing-API, без отладочных хуков в приложении.

`ai-plugins/plugin.json`: `"name": "slint"`, `"version": "1.20.0"`, schema `https://antigravity.google/schemas/v1/plugin.json`. `ai-plugins/mcp_config.json` — документационный MCP-сервер Slint:

```json
{
  "mcpServers": {
    "slint-docs": {
      "serverUrl": "https://docs.slint.dev/mcp"
    }
  }
}
```

Источник: `docs/astro/src/content/docs/guide/tooling/ai-coding-assistants.mdx`, `ai-plugins/plugin.json`, `ai-plugins/mcp_config.json`

## 13. Живые превью на веб-странице (WebAssembly)

WASM-интерпретатор компилирует и запускает `.slint` в браузере, без хост-логики. Файлы (одна директория): `slint_wasm_interpreter.js` (ES module) + `slint_wasm_interpreter_bg.wasm` (~9 MB): свежий релиз `https://docs.slint.dev/latest/wasm-interpreter/`; запиненный `https://releases.slint.dev/<version>/wasm-interpreter/`; невышедший — `wasm-pack build --release --target web --out-dir <dir>` в `api/wasm-interpreter`. Оба хоста разрешают любой origin; под строгим CSP (например Claude Artifacts) — оба файла рядом со страницей, `.wasm` как `application/wasm`.

```html
<canvas id="preview"></canvas>
<script type="module">
  import init, * as slint from "./slint_wasm_interpreter.js";
  await init();
  slint.run_event_loop(); // once; create() and show() resolve only after it
  let instance = null;

  async function showPreview(source) {
    const { component, diagnostics } = await slint.compile_from_string(source, "main.slint");
    // diagnostics: { level (0 error, 1 warning, 2 note), lineNumber, columnNumber, message }
    if (!component) return;
    instance = instance
      ? await component.create_with_existing_window(instance) // consumes the old instance
      : await component.create("preview");
    await instance.show();
  }
</script>
```

- Canvas берёт фиксированные `width`/`height` корня, если не задан CSS; `data-slint-auto-resize-to-preferred="true"` — preferred-размер.
- `std-widgets.slint` и шрифт по умолчанию встроены; шрифты страницы не доходят до canvas — `register_font_from_memory(bytes)` до компиляции.
- `compile_from_string_with_style(source, url, "fluent")` — выбор стиля.
- После URL/style обе функции принимают loaders: imports `(url) => Promise<string | null>` (`null` = файла нет), fonts `(url) => Promise<Uint8Array>`.
- Интерпретатор компилирует с edition своего релиза; следующий аргумент `compile_from_string_with_style` (например `"1.18"`) выбирает другую.
- Последний аргумент обеих — URL директории с `slint-project.json` (через import loader); его `edition` приоритетен.
- Изображения мимо import loader: при URL-базе (`https://…`) пути `@image-url` резолвятся в URL для `<img>`; путь от корня (`/img/logo.png`) — на хосте базы; при файловом пути в качестве базы не грузится.

Подводные камни: до 1.19 скрытие последнего instance завершало event loop («The event loop was already terminated») — переиспользовать окно через `create_with_existing_window()`. Rust-panic делает модуль непригодным, pending promise не резолвятся; хук логирует `console.error` с «panicked at»; восстановление без перезагрузки — реимпорт под новым URL-фрагментом (например `#2`) + новый canvas. Panic — баг Slint: репорт на https://github.com/slint-ui/slint/issues (panic-сообщение, версия, минимальный `.slint`).

Источник: `ai-plugins/mcp/guidance/reference/web-embedding.md`

## 14. Лицензирование

Slint — open source: бесплатен для open-source приложений на любых платформах и closed-source desktop/mobile/web. Лицензия на выбор:

| Лицензия | Для чего |
|---|---|
| [GNU GPLv3](https://github.com/slint-ui/slint/blob/master/LICENSES/GPL-3.0-only.txt) | open-source на любой платформе, включая embedded. |
| [Royalty-free License](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md) | бесплатно для closed-source desktop/mobile/web; показать использование Slint — виджет `AboutSlint` или бейдж на сайте; embedded не покрывает. |
| [Commercial license](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Software-3.0.md) | closed-source на любой платформе, включая embedded; цены <https://slint.dev/pricing>. |

Собственные исходники приложения могут оставаться под MIT/Apache-2.0. Под GPLv3 приложение в дистрибуции (со Slint) — под GPL. Форкнувший/редистрибутирующий выбирает свою Slint-лицензию — пермиссивное приложение переиспользуемо в closed-source. Детали: [Licensing FAQ](https://github.com/slint-ui/slint/blob/master/FAQ.md#licensing). Собирая closed-source под Royalty-free — предложить добавить `AboutSlint` в «О программе».

Источник: `ai-plugins/mcp/guidance/reference/licensing.md`

## Связанные файлы памяти

[slint-tooling](slint-tooling.md), [slint-guide-dev](slint-guide-dev.md), [slint-rust-api](slint-rust-api.md), [slint-ecosystem](slint-ecosystem.md)

## Источники

- `ai-plugins/skills/slint/SKILL.md`
- `ai-plugins/mcp/guidance/setup.md`
- `ai-plugins/mcp/guidance/tools-install.md`
- `ai-plugins/mcp/guidance/reference/debugging-and-mcp.md`
- `ai-plugins/mcp/guidance/reference/events-and-overlays.md`
- `ai-plugins/mcp/guidance/reference/gotchas.md`
- `ai-plugins/mcp/guidance/reference/icons-and-theming.md`
- `ai-plugins/mcp/guidance/reference/interop.md`
- `ai-plugins/mcp/guidance/reference/language-and-layout.md`
- `ai-plugins/mcp/guidance/reference/licensing.md`
- `ai-plugins/mcp/guidance/reference/polish.md`
- `ai-plugins/mcp/guidance/reference/web-embedding.md`
- `ai-plugins/plugin.json`
- `ai-plugins/mcp_config.json`
- `docs/astro/src/content/docs/guide/tooling/ai-coding-assistants.mdx`
- `docs/development/mcp-server.md`
