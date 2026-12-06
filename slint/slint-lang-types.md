---
name: slint-lang-types
description: Справочник Slint по встроенным типам (числовые, string/styled-text, color/brush, image, модели, keys/easing/data-transfer/MouseCursor), встроенным функциям и namespace (Math, FontWeight, Platform, Key), встроенным enum и struct, клавиатурному вводу и общим свойствам элементов/layout'ов.
metadata:
  type: reference
---

**Что здесь:** полный список встроенных типов свойств `.slint` с единицами, литералами и методами; все встроенные глобальные функции, namespace `Math`/`FontWeight`/`Platform`/`Key`; все встроенные enum (со значениями) и struct; обзор клавиатурного ввода; общие свойства/callback'и элементов и layout-ограничения. Данные: репо-снимок master c841fb4 (1.20.0-dev) + сгенерированные страницы docs.slint.dev (latest). Rust-маппинг тех же типов — см. [slint-rust-graphics](slint-rust-graphics.md), основы языка — [slint-lang-core](slint-lang-core.md), анимации/dynamics — [slint-lang-dynamics](slint-lang-dynamics.md), [slint-builtins](slint-builtins.md).

**Когда читать:** при написании любого `.slint`/Rust-кода проекта «spider», когда нужен точный сигнатуры/значения/единицы встроенных типов, функций и enum без перечитывания репозитория.

# Типы свойств: обзор

Тип (*type*) — это то, что может иметь свойство, аргумент функции/callback'а или возвращаемое значение: примитивные и числовые типы, `string`, `color`/`brush`, `image`, массивы, а также объявленные вами `struct`/`enum`. Типы элементов (`Rectangle`, `TouchArea`, `Timer`) — НЕ типы свойств: они инстанцируются в дереве элементов.

```slint
property <int> count: 0;
property <[string]> names: [];
```

Источник: docs/astro/src/content/docs/reference/property-types/index.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/index.md (обзор: docs/astro/src/content/docs/reference/overview.mdx — https://docs.slint.dev/latest/docs/slint/reference/overview.md)

# Примитивные и числовые типы

| Тип | По умолчанию | Смысл / литералы |
|---|---|---|
| `bool` | `false` | `true` / `false` |
| `int` | `0` | знаковое целое |
| `float` | `0` | знаковое 32-битное float; литерал с `%` делится на 100 (`30%` = `0.30`) |
| `percent` | `0%` | float в процентах; литерал обязан иметь суффикс `%` |
| `length` | `0px` | логическая длина для `x`, `y`, `width`, `height`; литералы `1px`, `1pt`, `1in`, `1mm`, `1cm` |
| `physical-length` | `0phx` | физические пиксели; int→length: умножить на `1px`; length→float: разделить на `1phx` |
| `relative-font-size` | `0rem` | множитель `Window.default-font-size`, конвертируется в `length` |
| `angle` | `0deg` | `90deg`, `1.2rad`, `0.25turn` |
| `duration` | `0ms` | длительность анимаций; суффиксы `ms`, `s` |

Методы `float` и `int` (форматирование — десятичный разделитель текущей локали; не локализованный вариант — `to-string-unlocalized()`):

- `to-fixed(digits: int) -> string` — как JS `toFixed()`;
- `to-precision(digits: int) -> string` — как JS `toPrecision()` (значащие цифры);
- `to-string-unlocalized() -> string` — разделитель всегда точка.

К любому числовому значению функции `Math` можно вызывать в postfix-стиле: `(-10).abs()`, `x.round()`.

```slint
export component FloatToString {
    property<float> pi: 3.14159;
    property<string> fixed: pi.to-fixed(2);        // "3.14"
    property<string> precision: pi.to-precision(4); // "3.142"
}
```

Rust: `length`/`float` и пр. маппятся в API `slint` (см. [slint-rust-graphics](slint-rust-graphics.md)).

Источник: docs/astro/src/content/docs/reference/property-types/numeric-types.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types.md

# string и styled-text

## string

`"foo"` — любая UTF-8 последовательность в кавычках. По умолчанию `""`. Escape-последовательности:

| Escape | Результат |
|---|---|
| `\"` | `"` |
| `\\` | `\` |
| `\n` | новая строка |
| `\u{x}` | unicode code point по hex-числу `x` |
| `\{expression}` | результат вычисления выражения |

Всё иное после неэкранированного `\` — ошибка. Внимание: синтаксис `\{...}` НЕ валиден внутри макроса `slint!` в Rust. Rust: `string` ↔ `slint::SharedString`.

```slint
export component Example inherits Text { text: "hello"; }
```

Свойства и методы `string`:

- `is-empty` — свойство: `true`, если строка пуста.
- `character-count` — свойство: число графемных кластеров (`"😊𩸽".character-count` = 2; `"👍🏿"` = 1; `"🇦🇿🇿🇦"` = 2).
- `to-lowercase() -> string`, `to-uppercase() -> string` — по Unicode Character Property (`"tschüß".to-uppercase()` = `"TSCHÜSS"`).
- `starts-with(prefix: string) -> bool`
- `ends-with(suffix: string) -> bool`
- `to-float() -> float` — число из строки или 0, если не число; парсинг с разделителем локали.
- `is-float() -> bool` — отличить валидное число (в т.ч. `0`) от невалидной строки.
- `replace-all(from: string, to: string) -> string` (`"abc".replace-all("", "-")` = `"-a-b-c-"`).

Это весь набор методов `string` в 1.19.1 (`i-slint-compiler-1.19.1/lookup.rs`): **нет** `index-of`, `slice`, `contains`, `concat` для строк (`index-of` и `push` есть только у массивов). Нарезку строк делают в Rust и передают результат через колбэк с возвращаемым значением или свойство. В логическом выражении смесь `&&` и `||` требует скобок — иначе ошибка `Use parentheses to disambiguate between && and ||`.

```slint
property<bool> res1: "Hello".starts-with("He"); // true
property<string> basic: "hello".replace-all("l", "L"); // "heLLo"
```

## styled-text

Тип для элемента `StyledText`; по умолчанию `""`. Создаётся макросом `@markdown()`: `@markdown("Hello **Bold**")`.

- Интерполяция: `@markdown("5 + 5 = *\{ 5 + 5 }*")` → `"5 + 5 = *10*"`; любой текст-аргумент экранируется (`@markdown("Hello \{"*World*"}")` → `"Hello \*World\*"`).
- Несколько строковых литералов конкатенируются; вызов без строкового содержимого — ошибка компиляции.
- Цвета: `<font color='...'>`; литеральные имена цветов и hex работают напрямую (`@markdown("<font color='red'>warning</font>")`); для динамического цвета выражение должно иметь тип `color`: `@markdown("<font color='\{self.my-color}'>colored</font>")`. Интерполяция внутри HTML-тегов разрешена только в значении атрибута color.
- В рантайме — парсинг markdown через API: Rust `slint::StyledText` (см. [slint-rust-graphics](slint-rust-graphics.md)).

Источник: docs/astro/src/content/docs/reference/property-types/strings.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/strings.md

# Цвета и кисти (color, brush)

Литералы — синтаксис CSS: имена (`blue`), hex `#RGB`/`#RRGGBB`/`#RRGGBBAA` (8 бит на канал). CSS-имена цветов в скоупе везде, где ожидается `color`/`brush` (включая поля struct, элементы массива, аргументы функций); вне этого — через namespace `Colors` (`Colors.aquamarine`, полный список имён — CSS Specification).

- `color` — RGB + alpha-канал (0 = прозрачно, 255 = непрозрачно); по умолчанию `transparent`. Rust: `slint::Color`.
- `brush` — заливка: либо `color`, либо градиент; по умолчанию `transparent`; `color` конвертируется в `brush`. Rust: `slint::Brush`.

```slint
export component Example inherits Window {
    background: blue;
    property<color> c1: #ffaaff;
    property<brush> b2: Colors.red;
    // background: Colors.aquamarine;  // то же, что:
    // background: aquamarine;
}
```

Свойства `color`: `red`, `green`, `blue`, `alpha` — диапазон 0–255.

## Глобальные функции цвета

- `rgb(int, int, int) -> color` и `rgba(int, int, int, float) -> color` — как CSS; `rgb`/`rgba` фактически алиасы (3 или 4 параметра); первые 3 — числа 0–255 или проценты с `%`; четвёртый — alpha 0–1; запятые обязательны (в отличие от CSS).
- `hsv(h: float, s: float, v: float) -> color` / `hsv(h, s, v, a)` — hue в градусах 0–360 с заворачиванием (480 → 120); s, v, a — 0–1.
- `oklch(l: float, c: float, h: float) -> color` / `oklch(l, c, h, a)` — перцептивно равномерное пространство Oklch: `l` 0–1 (или 0%–100%), `c` 0–~0.4 (100% = 0.4), `h` 0–360 или angle (`180deg`, `0.5turn`), `a` 0–1 (по умолчанию 1).

## Методы color/brush

| Метод | Результат |
|---|---|
| `brighter(factor: float) -> brush` | ярче: HSV value × (1 + factor); `50%` = на 50% ярче; отрицательный factor темнит |
| `darker(factor: float) -> brush` | темнее: HSV value ÷ (1 + factor) |
| `mix(other: brush, factor: float) -> brush` | смесь: factor к `this`, `1 - factor` к `other`; `red.mix(green, 70%)` — сильнее красный |
| `transparentize(factor: float) -> brush` | alpha × (1 − factor) |
| `with-alpha(alpha: float) -> brush` | задать alpha 0–1 |
| `to-hsv() -> {hue, saturation, value, alpha}` | hue 0–360, остальные 0–1 |
| `to-oklch() -> {lightness, chroma, hue, alpha}` | lightness 0–1, chroma ~0–0.4, hue 0–360, alpha 0–1 |

## Градиенты

- `@linear-gradient(angle [in color-space], color percentage, ...)` — угол задаёт направление линии; стопы — пары `color` + `percentage`.

```slint
background: @linear-gradient(90deg, #3f87a6 0%, #ebf8e1 50%, #f69d3c 100%);
background: @linear-gradient(90deg in srgb, blue, yellow);
background: @linear-gradient(in oklch 90deg, blue, yellow);
```

- Цветовые пространства стопов (`in <color-space>`, до или после угла): `srgb` (default), `oklab` (равномерная светлота), `oklch` (сохраняет насыщенность), `hsl`. С пространством угол опускается (default `180deg`). Пространства поддерживают только Skia и FemtoVG; остальные интерполируют в `srgb`.
- `@radial-gradient(shape [at x y] [in color-space], color percentage, ...)`; `shape`: `circle [radius]` или `ellipse [radius-x radius-y]`; без радиуса — CSS `farthest-corner`; радиусы — length-выражения (НЕ проценты); `at x y` — центр (default — центр bounding box).

```slint
background: @radial-gradient(circle, #f00 0%, #0f0 50%, #00f 100%);
background: @radial-gradient(circle 60px at 25px 25px, #f00 0%, #00f 100%);
background: @radial-gradient(ellipse 60px 30px at 25px 25px, #f00 0%, #00f 100%);
```

- `@conic-gradient([from angle] [at x y] [in color-space], color angle, ...)` — стопы: color + угол (0deg–360deg); `from 90deg` поворачивает весь градиент по часовой.

```slint
background: @conic-gradient(#f00 0deg, #0f0 120deg, #00f 240deg, #f00 360deg);
background: @conic-gradient(from 45deg at 30px 30px, #f00 0deg, #00f 180deg, #f00 360deg);
```

Ограничение conic: отрицательные углы напрямую нельзя (`#ff0000 -90deg`) — обходы: `270deg`; `property <angle> start: -90deg;`; `#ff0000 0deg - 90deg`.

Источник: docs/astro/src/content/docs/reference/property-types/colors-and-brushes.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/colors-and-brushes.md

# image

`image` — прямоугольник пикселей; по умолчанию «no image» (0×0). Создаётся литералом `@image-url("...")` или задаётся из кода (Rust: `slint::Image`).

- Адрес — строковый литерал, разрешается на этапе компиляции; пустая строка → пустое изображение. Декодируются escape `\"`, `\\`, `\n`, `\u{...}` (буквальный `\` = `\\`).
- Поиск: 1) абсолютный путь или относительно текущего `.slint`; 2) include-path компилятора. `http` — только в SlintPad. Поддерживаются `data:` URI (base64/URL-encoded): `@image-url("data:image/png;base64,iVBORw0KGgo...")`.
- Форматы: SVG и форматы crate `image`: AVIF, BMP, DDS, Farbfeld, GIF, HDR, ICO, JPEG, EXR, PNG, PNM, QOI, TGA, TIFF, WebP. На web декодирует браузер (кроме `.svgz`).
- Rust: по умолчанию только PNG, JPEG, SVG; Cargo-фича `image-default-formats` включает остальные (дороже бинарник/компиляция); на web фича без эффекта.
- 9-slice scaling: второй аргумент `nine-slice(...)` — 1, 2 или 4 числа (`top right bottom left` / `vertical horizontal` / одно на всё).

```slint
export component Example inherits Window {
    width: 100px;
    Image {
        source: @image-url("logo.png", nine-slice(30 30 30 30));
    }
}
```

Поля (через `.`): `width`, `height` — размер в пикселях, `int` (у пустого 0). Проверка «пустое ли»: `if some_image.width > 0 : Image { source: some_image; }`.

```slint
export component Example inherits Window {
    in property <image> logo;
    out property <int> logo-width: logo.width;
}
```

Источник: docs/astro/src/content/docs/reference/property-types/images.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/images.md

# Массивы и модели

Массив: `[element-type]` (`[int]`, `[string]`, `[{ a: int, b: string }]`, `[[int]]`). Значение массива — *model*: то, что итерирует `for`; свойство массива и литерал оба act as models; нативный код может подставлять свою реализацию модели. Элемент — любой тип, включая struct и другой массив.

Литерал: `[1, 2, 3]`, `[{ a: 1, b: "hello" }]`; пустой `[]`.

Операции:

| Операция | Смысл |
|---|---|
| `array.length` | число элементов (`int`), только чтение |
| `array[index]` | чтение элемента (zero-based, `int` индекс) |
| `array[index] = value` | запись (массив должен быть writable в контексте) |
| `array.push(value)` | добавить в конец |
| `array.remove(index)` | удалить элемент |
| `array.insert(index, value)` | вставить перед элементом `index` (вставка на `array.length` = append) |

Вне границ ошибок нет: чтение за границей → значение по умолчанию типа элемента; запись за границей — no-op; `remove` принимает `0 <= index < length`; `insert` — `0 <= index <= length`.

```slint
export component Example {
    in-out property<[int]> list-of-int: [1, 2, 3];
    out property <int> len: list-of-int.length;   // 3
    out property <int> first: list-of-int[0];      // 1
    out property <int> past-end: list-of-int[5];   // 0
}
```

Источник: docs/astro/src/content/docs/reference/property-types/arrays-and-models.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/arrays-and-models.md

# keys, easing, data-transfer, MouseCursor

## keys

`keys` — клавиша + список модификаторов; примитив для проверки, должен ли `KeyEvent` сработать по key binding. Привязки основаны на **логических клавишах** (символ на текущей раскладке), не физической позиции. Конструируется макросом `@keys(...)`: `@keys(Control + Z)`. Rust: `slint::Keys`.

Метод: `to-string() -> string` — платформенное описание комбинации (на macOS «⌘Z», иначе «Ctrl+Z»):

```slint
export component KeysToString inherits FocusScope {
    undo := KeyBinding {
        keys: @keys(Control + Z);
        activated => { debug("UNDO") }
    }
    Text { text: "Press \{undo.keys.to-string()} to undo!"; }
}
```

## easing

Кривая анимации; по умолчанию `linear`. Значения namespace `Easing`; в выражениях типа `easing` имена доступны напрямую (без префикса). Список: `linear`, `ease`, `ease-in`, `ease-out`, `ease-in-out`, `ease-in-quad`, `ease-out-quad`, `ease-in-out-quad`, `ease-in-quart`, `ease-out-quart`, `ease-in-out-quart`, `ease-in-quint`, `ease-out-quint`, `ease-in-out-quint`, `ease-in-expo`, `ease-out-expo`, `ease-in-out-expo`, `ease-in-sine`, `ease-out-sine`, `ease-in-out-sine`, `ease-in-back`, `ease-out-back`, `ease-in-out-back`, `ease-in-circ`, `ease-out-circ`, `ease-in-out-circ`, `ease-in-elastic`, `ease-out-elastic`, `ease-in-out-elastic`, `ease-in-bounce`, `ease-out-bounce`, `ease-in-out-bounce`, `cubic-bezier(a, b, c, d)` (как в CSS), `spring(bounce)` (см. Spring Animations).

```slint
struct AnimationData { curve: easing, }
component Custom inherits Rectangle {
    property<AnimationData> animation: { curve: Easing.ease-in-circ, };
    animate x { easing: ease-out-bounce; }
}
```

## data-transfer

Полезная нагрузка drag-and-drop и clipboard; абстрагирует платформенные механизмы; может нести одновременно plain text, image и список локальных путей файлов. Тип непрозрачен в Slint: создание и чтение — через callback'и на хост-языке (Rust: `slint::DataTransfer`; см. DragAndDrop/DropArea). По умолчанию — пустой `data-transfer`.

## MouseCursor

Тип свойства `mouse-cursor` элемента `TouchArea`; по умолчанию `default`. Имя встроенной формы можно писать напрямую или через namespace:

```slint
TouchArea { mouse-cursor: ew-resize; }
TouchArea { mouse-cursor: MouseCursor.ew-resize; }
```

Полный список значений (подмножество CSS-курсоров; см. MDN cursor; возможна замена однонаправленных resize-курсоров на двунаправленные в зависимости от backend/OS): `default`, `none`, `help`, `pointer`, `progress`, `wait`, `crosshair`, `text`, `alias`, `copy`, `move`, `no-drop`, `not-allowed`, `grab`, `grabbing`, `col-resize`, `row-resize`, `n-resize`, `e-resize`, `s-resize`, `w-resize`, `ne-resize`, `nw-resize`, `se-resize`, `sw-resize`, `ew-resize`, `ns-resize`, `nesw-resize`, `nwse-resize`.

Источник: docs/astro/src/content/docs/reference/property-types/other-types.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/other-types.md

# Встроенные глобальные функции

- `animation-tick() -> duration` — монотонно растущее время; binding с ним постоянно переоценивается. Примеры: `x: 1000px + sin(animation-tick() / 1s * 360deg) * 100px;`, `width: parent.width * mod(animation-tick(), 2s) / 2s;`
- `debug(...)` — печатает один или несколько аргументов, ничего не возвращает.

Источник: docs/astro/src/content/docs/reference/global-functions/builtinfunctions.mdx — https://docs.slint.dev/latest/docs/slint/reference/global-functions/builtin-functions.md

# Math

Функции доступны и в глобальном скоупе, и через `Math.`; многие — в postfix-стиле (`(-10).abs()`). `T` = любой числовой тип: `angle`, `duration`, `float`, `int`, `length`, `percent`.

| Сигнатура | Смысл |
|---|---|
| `abs(T) -> T` | модуль: `abs(-10px)` = `10px` |
| `ceil(float) -> int` | округление вверх (`ceil(-1.5)` = -1) |
| `floor(float) -> int` | округление вниз (`floor(-1.5)` = -2) |
| `round(float) -> int` | к ближайшему целому |
| `sign(float) -> float` | 1 или -1; для 0 и -0 — 1 |
| `clamp(T, T, T) -> T` | clamp(value, minimum, maximum) |
| `log(float, float) -> float` | логарифм значения по основанию |
| `ln(float) -> float` | натуральный логарифм, как `log(x, e)` |
| `min(T, T) -> T`, `max(T, T) -> T` | аргументы одного числового типа |
| `mod(T, T) -> T` | остаток евклидова деления, всегда 0..abs(второго) |
| `sqrt(float) -> float` | квадратный корень |
| `pow(float, float) -> float` | значение в степени |
| `exp(float) -> float` | e в степени |
| `acos(float) -> angle`, `asin(float) -> angle`, `atan(float) -> angle`, `atan2(float, float) -> angle` | обратные тригонометрические |
| `cos(angle) -> float`, `sin(angle) -> float`, `tan(angle) -> float` | угол с единицей: `cos(90deg)`, `sin(slider.value * 1deg)` |

Источник: docs/astro/src/content/docs/reference/global-functions/math.mdx — https://docs.slint.dev/latest/docs/slint/reference/global-functions/math.md

# FontWeight

Константы веса шрифта по CSS-спецификации; безразмерные `float`.

| Имя | Значение |
|---|---|
| `thin` | 100 |
| `extra-light` | 200 |
| `light` | 300 |
| `normal` | 400 |
| `medium` | 500 |
| `semi-bold` | 600 |
| `bold` | 700 |
| `extra-bold` | 800 |
| `black` | 900 |

```slint
Text { text: "Hello World"; font-weight: FontWeight.bold; }
```

Источник: docs/astro/src/content/docs/reference/global-namespaces/font-weight.mdx — https://docs.slint.dev/latest/docs/slint/reference/global-namespaces/font-weight.md

# Platform

Namespace свойств платформенных различий (все свойства — read-only `out`).

| Имя | Тип | Смысл |
|---|---|---|
| `Platform.os` | `OperatingSystemType` | ОС, определённая в рантайме; в браузере — через navigator; со временем добавляются новые значения |
| `Platform.uses-mock-data` | `bool` | `true`, если `.slint` интерпретируется сам по себе (slint-viewer/preview); compile-time константа — ветки оптимизируются прочь |
| `Platform.style-name` | `string` | имя текущего widget style без dark/light-суффикса (`fluent-light` → `fluent`); схема — через `Palette.color-scheme` |
| `Platform.decimal-separator` | `string` | разделитель при конверсии `float`↔`string`; по умолчанию `.`; определяется локалью |

Функции:

- `Platform.open-url(url: string) -> bool` — открыть URL во внешнем браузере; `true` при успехе.
- `Platform.macos-bring-all-windows-to-front()` — все окна приложения вперёд (macOS `[NSApp arrangeInFront:]`; на других ОС no-op).

```slint
import { Button } from "std-widgets.slint";
export component Example inherits Window {
    Button {
        text: "Open Slint Website";
        clicked => { Platform.open-url("https://slint.dev"); }
    }
}
```

Источник: страница reference_platform.md — https://docs.slint.dev/latest/docs/slint/reference/platform.md

# Встроенные enum

Все значения встроенных enum (пишутся kebab-case, как на странице Built-in Enums; Rust-имена — PascalCase). Все enum `#[non_exhaustive]`, кроме `Orientation`.

| Enum (назначение) | Значения |
|---|---|
| `TextHorizontalAlignment` — текст по горизонтали (`Text`/`StyledText`) | `start`, `end`, `left`, `center`, `right` (start/end зависят от направления текста) |
| `TextVerticalAlignment` | `top`, `center`, `bottom` |
| `TextWrap` — перенос широкого текста | `no-wrap` (переполнение), `word-wrap`, `char-wrap` (только Qt и Software renderers) |
| `TextOverflow` | `clip`, `elide` (многоточие `…`) |
| `TextStrokeStyle` — штрих относительно края глифов | `outside`, `center` (как в Adobe Illustrator) |
| `CapitalizationMode` — автокапитализация input method | `none`, `sentences`, `words`, `characters` |
| `EventResult` | `reject` (событие уходит родителю), `accept` |
| `FillRule` (пути) | `nonzero`, `evenodd` |
| `StandardButtonKind` — стандартные кнопки `Dialog` | `ok`, `cancel`, `apply`, `close`, `reset`, `help`, `yes`, `no`, `abort`, `retry`, `ignore` |
| `DialogButtonRole` — роль в ряду кнопок `Dialog` (`dialog-button-role`, default `none`) | `none`, `accept` («Ok»/«Yes»), `reject` («Cancel»/«No»), `apply`, `reset`, `help`, `action` |
| `FocusReason` — причина FocusEvent | `programmatic` (`.focus()`/`.clear-focus()`), `tab-navigation`, `pointer-click`, `popup-activation`, `window-activation` |
| `PointerEventKind` | `cancel`, `down`, `up`, `move` |
| `PointerEventButton` | `other` (напр. task-кнопка), `left`, `right`, `middle`, `back`, `forward` |
| `ImageFit` — вписывание source в `Image`/`Path` | `fill` (растянуть, исказив), `contain` (с пропорциями), `cover` (с пропорциями, обрезка), `preserve` (логические пиксели; только scale factor окна) |
| `ImageHorizontalAlignment` | `center`, `left`, `right` |
| `ImageVerticalAlignment` | `center`, `top`, `bottom` |
| `ImageRendering` | `smooth` (линейная интерполяция), `pixelated` (nearest neighbor) |
| `ImageTiling` | `none`, `repeat`, `round` (повтор + масштаб до целого числа повторений) |
| `InputType` — тип поля ввода | `text`, `password` (`*`; нельзя копировать/вырезать), `number` (0-9), `decimal` (разделитель локали), `search` |
| `LayoutAlignment` — `alignment` у боксов/layouts и `cross-axis-line-alignment` `FlexboxLayout` | `stretch` (мин. размеры + распределение по `*-stretch`), `center`, `start`, `end`, `space-between`, `space-around`, `space-evenly` |
| `CrossAxisAlignment` — `cross-axis-alignment` и `cross-axis-self-alignment` | `auto` (default; для self — унаследовать; для `cross-axis-alignment` = `stretch`, явно ставить — ошибка), `stretch`, `start`, `end`, `center` |
| `FlexboxLayoutDirection` | `row`, `row-reverse`, `column`, `column-reverse` |
| `FlexboxLayoutWrap` | `wrap` (default в Slint), `no-wrap`, `wrap-reverse` |
| `PathEvent` — низкоуровневая композиция path | `begin`, `line`, `quadratic`, `cubic`, `end-open`, `end-closed` |
| `AccessibleRole` — `accessible-role` (обязателен для прочих accessible-свойств; default `none`, у `Text` — `text`) | `none`, `button`, `checkbox`, `combobox`, `groupbox`, `image`, `list`, `slider`, `spinbox`, `tab`, `tab-list`, `tab-panel`, `text`, `table`, `tree`, `progress-indicator`, `text-input`, `switch`, `list-item`, `radio-button`, `radio-group`, `window-title-bar`, landmark-роли: `banner`, `complementary`, `content-info`, `form`, `main`, `navigation`, `region`, `search`. Для `spinbox`/`text-input` ставьте `accessible-role: none` на внутренний `TextInput` |
| `AccessibleLiveness` — `accessible-live-region` | `off` (default), `polite` (не прерывать), `assertive` (объявить сразу) |
| `SortOrder` (колонки `StandardTableView`) | `unsorted`, `ascending`, `descending` |
| `Orientation` | `horizontal`, `vertical` |
| `ColorScheme` | `unknown` (системная настройка), `dark`, `light` |
| `AnimationDirection` (как CSS) | `normal`, `reverse`, `alternate`, `alternate-reverse` |
| `AngleInterpolation` — интерполяция `angle` (кроме `linear` значение держится в 0°–360° во время анимации) | `linear` (как число), `shorter` (короткая дуга), `longer`, `increasing` (всегда растёт, с wrap), `decreasing` |
| `ScrollBarPolicy` | `as-needed`, `always-off`, `always-on` |
| `PopupClosePolicy` | `close-on-click` (клик или Esc), `close-on-click-outside` (клик снаружи или Esc), `no-auto-close` |
| `LineCap` (концы штрихов path) | `butt`, `round`, `square` |
| `LineJoin` (стыки штрихов) | `miter`, `round`, `bevel` |
| `DragAction` — согласование `DragArea`/`DropArea` | `none` (drag отклонён), `copy`, `move` (источник удаляет оригинал по `drag-finished`), `link` |
| `OperatingSystemType` | `android`, `ios`, `macos`, `linux`, `windows`, `other` |
| `MenuItemRole` — роль `MenuItem` в `MenuBar` (macOS: роли уходят в app-меню; иначе `about`/`preferences`/`quit` на месте, остальные скрыты) | `none`, `about`, `preferences` (⌘,), `quit` (⌘Q), `services`, `hide`, `hide-others`, `show-all` (последние 4 — только macOS, `activated` не вызывается, `shortcut` игнорируется) |
| `ScrollBehavior` — для `ensure-visible` | `instant` (прыжком), `smooth` (анимация) |

`Key` (namespace, не enum) — см. «Клавиатурный ввод»; `MouseCursor` — см. «keys, easing…».

Значения генерируются slint-doc-generator из internal/common/enums.rs; перечень enum на странице — из reference_property-types_builtin-enums.md.

Источник: docs/astro/src/content/docs/reference/ (страница reference/property-types/builtin-enums) — https://docs.slint.dev/latest/docs/slint/reference/property-types/builtin-enums.md; значения: internal/common/enums.rs

# Встроенные struct

Типы полей приведены в синтаксисе `.slint` (Coord → `length`, i32 → `int`, f32 → `float`, SharedString → `string`); имена полей — kebab-case.

| Struct | Поля | Примечание |
|---|---|---|
| `Point` | `x: length`, `y: length` | точка (напр. `transform-origin`, `absolute-position`) |
| `Size` | `width: length`, `height: length` | размер |
| `KeyboardModifiers` | `alt: bool`, `control: bool`, `shift: bool`, `meta: bool` | на macOS Command(⌘) → `control`, Control(⌃) → `meta`; на Windows Windows-клавиша → `meta` |
| `KeyEvent` | `text: string`, `modifiers: KeyboardModifiers`, `repeat: bool` | передаётся в key-pressed/key-released колбэки `FocusScope`; `repeat=true` при удержании, у release всегда false |
| `PointerEvent` | `button: PointerEventButton`, `kind: PointerEventKind`, `modifiers: KeyboardModifiers`, `touch-finger-id: int` | callback `pointer-event` у `TouchArea`; `touch-finger-id=0` — не касание |
| `PointerScrollEvent` | `delta-x: length`, `delta-y: length`, `modifiers: KeyboardModifiers` | callback `scroll-event` у `TouchArea` |
| `DropEvent` | `data: data-transfer`, `position: Point`, `proposed-action: DragAction` | callback'и `DropArea`; `position` — в локальных координатах; `proposed-action` — по модификаторам, clamped к разрешённым |
| `Edges` | `left: length`, `top: length`, `right: length`, `bottom: length` | четыре края прямоугольника |
| `FontMetrics` | `ascent: length`, `descent: length` (обычно отрицательный), `x-height: length`, `cap-height: length` | метрики шрифта для заданного размера |
| `InputMethodHints` | `capitalization: CapitalizationMode = sentences`, `auto-correct: bool = true`, `auto-complete: bool = true` | подсказки input method от `TextInput`; могут игнорироваться |
| `StandardListViewItem` | `text: string` | элемент `StandardListView`/`StandardTableView` |
| `TableColumn` | `title: string`, `min-width: length`, `horizontal-stretch: float`, `sort-order: SortOrder`, `width: length` | колонка `TableView` |

Внутренний struct `MenuEntry` в публичные страницы не входит.

Источник: страница reference/property-types/builtin-structs — https://docs.slint.dev/latest/docs/slint/reference/property-types/builtin-structs.md; поля: internal/common/builtin_structs.rs (Point/Size — docs/slint-doc-generator/mdx.rs)

# Клавиатурный ввод

Обработка: `FocusScope` с элементами `KeyBinding` либо колбэки `key-pressed` / `key-released`. События — структура `KeyEvent` (см. таблицу struct); главное поле — `text` (все затронутые клавиши в строке); известные клавиши — namespace `Key`.

## KeyBinding и @keys

`KeyBinding` внутри `FocusScope`: свойство `keys` (тип `keys`) вызывает `activated` при распознавании комбинации. `@keys(..)` принимает клавишу из `Key` + модификаторы: `Meta` (macOS: ⌃ Control; PC: Windows-клавиша), `Control` (macOS: ⌘ Command), `Shift`, `Alt` (macOS: ⌥ Option). Привязки — по **логическим клавишам** (символ на текущей раскладке): `@keys(Control + Z)` срабатывает по клавише, производящей `z`; numpad-цифры не отличимы от основного ряда; `AltGr` недоступен как модификатор (потребляется ОС). Раскладки обрабатываются автоматически: `@keys(Control + Plus)` сработает и там, где `+` требует `Shift`+=.

```slint
export component Example inherits Window {
    forward-focus: scope;
    scope := FocusScope {
        KeyBinding { keys: @keys(Control + Q); activated => { debug("Quit shortcut activated"); } }
        KeyBinding { keys: @keys(Control + S); activated => { debug("Save shortcut activated"); } }
    }
}
```

Внимание: поведение неоднозначных `KeyBinding` (одинаковые `keys`) не определено; конфликт по возможности ловится на компиляции, рантайм-конфликты логируют warning.

Продвинутые привязки: строковый литерал — `@keys(Control + "ä")`; строка сравнивается с **lowercased** `text` события + модификаторы, без автос учёта раскладок/Shift. Для символов, меняющих код при `Shift`/`Alt`, модификатор помечается опциональным `?` (`Shift?`, `Alt?`) — его состояние игнорируется при сопоставлении: `@keys(Control + Shift? + Alt? + "€")`; `@keys(Control + Plus)` ≡ `@keys(Control + Shift? + "+")`.

## Namespace Key

Логические коды известных клавиш (по символу, не по позиции); буквенные — строчными (`Key.A` — символ `a`); при сравнении с `KeyEvent.text` приводите регистр. Полный список имён:

`Backspace`, `Tab`, `Return`, `Escape`, `Backtab`, `Delete`, `Shift`, `Control`, `Alt`, `AltGr`, `CapsLock`, `ShiftR`, `ControlR`, `Meta`, `MetaR`, `Space`, `UpArrow`, `DownArrow`, `LeftArrow`, `RightArrow`, `F1`–`F24`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `ScrollLock`, `Pause`, `SysReq`, `Stop`, `Menu`, `Back`, `A`–`Z`, `Digit0`–`Digit9`, пунктуация: `Circumflex`, `Exclamation`, `DoubleQuote`, `Hash`, `Dollar`, `Percent`, `Ampersand`, `Underscore`, `OpenParen`, `CloseParen`, `Asterisk`, `Plus`, `Pipe`, `HyphenMinus`, `OpenCurlyBracket`, `CloseCurlyBracket`, `Tilde`, `Colon`, `Semicolon`, `LessThan`, `Equals`, `GreaterThan`, `QuestionMark`, `At`, `Comma`, `Period`, `Slash`, `BackQuote`, `OpenBracket`, `BackSlash`, `CloseBracket`, `Quote`.

Источник: docs/astro/src/content/docs/reference/keyboard-input/overview.mdx — https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/overview.md; список Key: internal/common/key_codes.rs

# Общие свойства и callback'и элементов

Валидны на всех визуальных элементах (`Rectangle`, `Text`, layouts); не-визуальные (`Timer`) их не имеют.

## Позиция и размер

| Свойство | Тип | Смысл |
|---|---|---|
| `x`, `y` | `length` | позиция относительно родителя |
| `z` | `float` | порядок отрисовки среди сиблингов (выше `z` — сверху и первым получает input); default `0`; равные `z` — порядок объявления |
| `width`, `height` | `length` | переопределяют размер по умолчанию |
| `opacity` | `float` | 0–1 или %; default `1`; применяется к дереву детей как к слою (software renderer layer-opacity не поддерживает) |
| `visible` | `bool` (`true`) | `false` — не рисуется и не реагирует на мышь, НО занимает место в layout (убрать из layout — conditional element) |
| `absolute-position` | `Point` (out) | позиция относительно enclosing `Window`/`PopupWindow`; референс-фрейм не специфицирован |

## Transforms (не доступны в software renderer)

| Свойство | Тип | Default |
|---|---|---|
| `transform-rotation` | `angle` | `0deg` |
| `transform-origin` | `Point` | `{x: self.width / 2, y: self.height / 2}` — центр элемента |
| `transform-scale` | `float` | `100%`; не меняет width/height, только рендер; также `transform-scale-x`/`transform-scale-y` (default `self.scale`) |

```slint
Image {
    x: 0; y: 0;
    source: @image-url("images/slint-logo.svg");
    transform-rotation: 45deg;
    transform-origin: {x: 0, y: 0};
}
```

## Разное

- `cache-rendering-hint: bool` (default `false`) — кэшировать элемент+детей в промежуточный слой (для редко меняющихся поддеревьев; не все backends поддерживают).
- `dialog-button-role: DialogButtonRole` (default `none`) — пометить элемент как кнопку в `Dialog`.

## Callback'и

- `init()` — неявно объявлен у каждого элемента; вызывается при инстанцировании ПОСЛЕ инициализации всех свойств финальными binding'ами; порядок — изнутри наружу (пример из источника печатает "first", "second", "third" от `MyButton` к `MyWindow`). Не используйте для инициализации свойств. Из кода приложения недоступен (`on_init` не существует); с callback'ами globals работает только для динамически создаваемых элементов (за `if`), не для статических (включая само окно).
- `ensure-visible(behavior: ScrollBehavior)` — функция: проскроллить enclosing `Flickable` минимально, чтобы элемент стал видим (Flickable не обязан быть прямым родителем, вложенные скроллятся все); `ScrollBehavior.instant`/`smooth`; без Flickable-предка — no-op.

```slint
component MyButton inherits Rectangle {
    in-out property <string> text: "Initial";
    init => {
        // text здесь уже "Hello"
        debug("first");
    }
}
```

## Accessibility-свойства

`accessible-role` (enum `AccessibleRole`) обязателен для остальных accessible-свойств; должен быть константой (default `none`, у `Text` — `text`).

| Свойство | Тип (default) | Смысл |
|---|---|---|
| `accessible-checkable` | `bool` (`false`) | можно ли чекнуть |
| `accessible-checked` | `bool` (`false`) | чекнуто ли (checkbox/radio) |
| `accessible-description` | `string` (`""`) | описание элемента |
| `accessible-enabled` | `bool` (`true`) | включён ли |
| `accessible-expandable` | `bool` (`false`) | можно ли раскрыть (напр. `ComboBox`) |
| `accessible-expanded` | `bool` (`false`) | раскрыт ли |
| `accessible-id` | `string` (`""`) | id для автоматизации/тестов; повторным элементам — разные значения |
| `accessible-label` | `string` (`""`; у `Text` — `text`) | метка интерактивного элемента |
| `accessible-orientation` | `Orientation` | ориентация (`Slider`, `ScrollBar`) |
| `accessible-live-region` | `AccessibleLiveness` (`off`) | live-регион для assistive tech |
| `accessible-value-maximum` | `float` (`0`) | максимум значения (напр. spin boxes) |
| `accessible-value-minimum` | `float` (`0`) | минимум |
| `accessible-value-step` | `float` (`0`) | шаг изменения |
| `accessible-value` | `string` (`""`) | текущее значение |
| `accessible-placeholder-text` | `string` (`""`) | placeholder при пустом значении |
| `accessible-read-only` | `bool` (`false`) | только чтение (line edit/text edit) |
| `accessible-item-selectable` | `bool` | можно ли выбрать |
| `accessible-item-selected` | `bool` | выбран ли (listview items) |
| `accessible-item-index` | `int` | индекс (с 0) в группе похожих |
| `accessible-item-count` | `int` | всего в группе (на родителе-контейнере) |

```slint
for i in 5: Rectangle {
    accessible-role: button;
    accessible-id: "btn-" + i;
    accessible-label: "Button " + i;
}
```

## Accessibility-callback'и

`accessible-action-default()` (напр. press кнопки), `accessible-action-set-value(string)`, `accessible-action-increment()`, `accessible-action-decrement()`, `accessible-action-expand()`, `accessible-action-set-selection-offsets(anchor: int, focus: int)` — UTF-8 offsets в текст элемента; `anchor` — неподвижный конец, `focus` — двигаемый (могут совпадать при движении курсора).

Источник: docs/astro/src/content/docs/reference/common.mdx — https://docs.slint.dev/latest/docs/slint/reference/common.md

# Общие свойства layout'ов

Валидны на всех видимых элементах; задают constraints в layout'ах.

| Свойство | Тип (default) | Смысл |
|---|---|---|
| `col`, `row` | `int` (`0`) | позиция в `GridLayout` |
| `colspan`, `rowspan` | `int` | охват ячеек `GridLayout` |
| `cross-axis-self-alignment` | `CrossAxisAlignment` (`auto`) | перекрывает `cross-axis-alignment` контейнера; на детях `HorizontalLayout`/`VerticalLayout`/`FlexboxLayout` |
| `horizontal-stretch`, `vertical-stretch` | `float` (in-out) | относительное растяжение; `0` — не растягивать (если все 0); у builtin widgets 0 или 1 |
| `layout-order` | `int` (`0`) | визуальный порядок (по возрастанию, равные — по объявлению); на детях `HorizontalLayout`/`VerticalLayout`/`FlexboxLayout`; фокус клавиатурой всё равно идёт по порядку объявления |
| `min-width`, `min-height` | `length` | минимальный размер |
| `max-width`, `max-height` | `length` | максимальный размер |
| `preferred-width`, `preferred-height` | `length` | предпочитаемый размер |

Источник: docs/astro/src/content/docs/reference/layouts/overview.mdx — https://docs.slint.dev/latest/docs/slint/reference/layouts/overview.md

# Источники

Репозиторий slint-ui/slint (master, c841fb4, 1.20.0-dev), docs/astro/src/content/docs/:
- reference/overview.mdx — https://docs.slint.dev/latest/docs/slint/reference/overview.md
- reference/common.mdx — https://docs.slint.dev/latest/docs/slint/reference/common.md
- reference/property-types/index.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/index.md
- reference/property-types/numeric-types.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/numeric-types.md
- reference/property-types/strings.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/strings.md
- reference/property-types/colors-and-brushes.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/colors-and-brushes.md
- reference/property-types/images.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/images.md
- reference/property-types/arrays-and-models.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/arrays-and-models.md
- reference/property-types/other-types.mdx — https://docs.slint.dev/latest/docs/slint/reference/property-types/other-types.md
- reference/global-functions/builtinfunctions.mdx — https://docs.slint.dev/latest/docs/slint/reference/global-functions/builtin-functions.md
- reference/global-functions/math.mdx — https://docs.slint.dev/latest/docs/slint/reference/global-functions/math.md
- reference/global-namespaces/font-weight.mdx — https://docs.slint.dev/latest/docs/slint/reference/global-namespaces/font-weight.md
- reference/keyboard-input/overview.mdx — https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/overview.md
- reference/layouts/overview.mdx — https://docs.slint.dev/latest/docs/slint/reference/layouts/overview.md

Скачанные страницы docs.slint.dev (latest; сгенерированные):
- reference_property-types_builtin-enums.md — https://docs.slint.dev/latest/docs/slint/reference/property-types/builtin-enums.md
- reference_property-types_builtin-structs.md — https://docs.slint.dev/latest/docs/slint/reference/property-types/builtin-structs.md
- reference_platform.md — https://docs.slint.dev/latest/docs/slint/reference/platform.md
- index.md — https://docs.slint.dev/latest/docs/slint/index.md (обзор документации; существенного контента о типах не содержит)

Генераторы (источник значений enum/struct/Key, т.к. скачанные страницы содержат только плейсхолдеры `<Enum />`):
- internal/common/enums.rs
- internal/common/builtin_structs.rs
- internal/common/key_codes.rs
- docs/slint-doc-generator/mdx.rs (правила именования: значения enum и поля struct → kebab-case; Point/Size добавляются вручную)
