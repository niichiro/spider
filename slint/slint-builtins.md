---
name: slint-builtins
description: Справочник по builtin-элементам Slint (Rectangle, Image, Text, StyledText, Path, TouchArea, Flickable, жесты, DragArea/DropArea, FocusScope, TextInput, TextInputInterface, Timer) — свойства, callbacks, функции, ловушки; читать при работе с .slint по имени элемента.
metadata:
  type: reference
---

**Что здесь:** API всех встроенных элементов Slint (док-страницы релиза 1.19.1, master c841fb4, в разработке 1.20.0): Rectangle, Image, Text, StyledText, Path; жесты TouchArea, Flickable, SwipeGestureHandler, ScaleRotateGestureHandler; drag-and-drop DragArea/DropArea; клавиатура FocusScope (+KeyBinding), TextInput, TextInputInterface; Timer. Свойства (тип/default/смысл), callbacks, функции, вложенные элементы, примеры.

**Когда читать:** при написании/отладке .slint в проекте spider — grep по заголовку с именем элемента. Общие свойства (x, y, width, height, opacity...) и типы (length, brush, enum-значения, структуры Point/KeyEvent...) здесь НЕ описаны — [slint-lang-types](slint-lang-types.md), [slint-lang-core](slint-lang-core.md); Window/PopupWindow/layout — [slint-window-layouts](slint-window-layouts.md); готовые виджеты (LineEdit, ScrollView, ListView...) — [slint-std-widgets](slint-std-widgets.md).

## Сводная таблица: элемент → назначение

| Элемент | Назначение |
|---|---|
| Rectangle | Прямоугольник: заливка, рамка, радиусы, drop/inner-тени, backdrop-blur; clip детей |
| Image | Отображение image: fit/tiling/colorize/clip исходника, анимированные GIF/PNG/WebP |
| Text | Отображение текста: шрифт, выравнивание, wrap/elide, letter-spacing, обводка |
| StyledText | Текст с CommonMark-разметкой (+`<u>`, `<font color>`), ссылки, выделение мышью |
| Path | Произвольная фигура: SVG-commands строкой или подэлементами MoveTo/LineTo/ArcTo/CubicTo/QuadraticTo/Close; viewbox; point-at/angle-at |
| TouchArea | Клики/нажатия/наведение/скролл в своей области |
| Flickable | База скроллируемых виджетов (панорамирование content-x/y); scrollbar не создаёт |
| SwipeGestureHandler | Свайпы в заданных направлениях (тач + мышь) |
| ScaleRotateGestureHandler | Pinch и rotation (тач везде, trackpad на macOS/iOS) |
| DragArea | Источник drag-and-drop: payload data-transfer, drag-image, copy/move/link |
| DropArea | Приёмник drag-and-drop: can-drop/dropped, has-drag, current-action |
| FocusScope | Приём key events + шорткаты через KeyBinding |
| TextInput | Низкоуровневое редактируемое поле (база LineEdit/TextEdit) |
| TextInputInterface | Namespace: text-input-focused — есть ли фокус у TextInput (для виртуальных клавиатур) |
| Timer | Псевдо-элемент: периодический triggered по interval (вне дерева, без x/y/width/height) |

---

## Rectangle

По умолчанию ничего не рисует — только с заданным `background` и/или рамкой. Полупрозрачный background пропускает содержимое снизу. Вне layout width/height = 100% родителя.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| background | brush | transparent | Заливка геометрии |
| border-color | brush | transparent | Цвет рамки; осторожно: default `border-width` = `0px` — рамка невидима без ненулевой ширины |
| border-width | length | 0 | Толщина рамки |
| clip | bool | false | true — дети за границами обрезаются (по умолчанию показываются целиком) |
| border-radius | length | 0 | Радиус всех углов; `self.width/2` даёт круг |
| border-top-left-radius | length | — | Отдельный угол |
| border-top-right-radius | length | — | Отдельный угол |
| border-bottom-left-radius | length | — | Отдельный угол |
| border-bottom-right-radius | length | — | Отдельный угол |
| drop-shadow-blur | length | — | Радиус тени = уровень размытия; отрицательные игнорируются, 0 = без blur |
| drop-shadow-color | color | — | Базовый цвет тени |
| drop-shadow-offset-x | length | — | Горизонтальный сдвиг тени от рамки |
| drop-shadow-offset-y | length | — | Вертикальный сдвиг тени |
| drop-shadow-spread | length | — | + расширяет / − сужает форму тени до blur; + также утолщает рамку внутрь. Поддержка: Skia, FemtoVG, Vello, software; Qt игнорирует |
| inner-shadow-blur | length | — | Радиус размытия внутренней тени |
| inner-shadow-color | color | — | Цвет внутренней тени |
| inner-shadow-offset-x | length | — | Горизонтальный сдвиг внутренней тени |
| inner-shadow-offset-y | length | — | Вертикальный сдвиг внутренней тени |
| inner-shadow-spread | length | — | + утолщает / − утончает полосу тени вдоль внутренней границы |
| backdrop-blur | length | — | Гауссово размытие нарисованного под прямоугольником («стекло»); 0/отрицательное — выкл |

Drop shadows: тень — от нарисованной фигуры (alpha fill/рамки определяют форму и силу); семантика CSS `filter: drop-shadow()` + spread. Прозрачный fill + непрозрачная рамка → тень в форме рамки; сдвинутая тень видна сквозь прозрачные части. **Дети вклада не дают**; без background и рамки тени нет. Vello блюрит тени только непрозрачных background (остальные — без blur). Inner shadows (CSS-аналог `box-shadow: inset ...`) — **только Skia**.

Backdrop blur: **только Skia** (остальные рисуют без размытия); задай полупрозрачный background. Зона следует border-radius, заходит до 3x значения за края. Внутри элемента с `opacity` < 1 или `cache-rendering-hint` блюрится только его контент; собственный `opacity` не ограничивает зону, а приглушает результат. Дорого: перечитывает/фильтрует все пиксели под областью на каждой перерисовке.

```slint
Rectangle {
    width: 180px; height: 180px;
    background: green;
    border-width: 2px; border-color: red;
    border-radius: self.width/2; // круг
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/elements/rectangle.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## Image

Отображает image (`@image-url(...)` или из приложения); по умолчанию пусто. Размер исходника: `source.width` / `source.height` (int).

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| source | image | — (пустое) | Рисуемое изображение |
| colorize | brush | — | Image как alpha-маска, рисуется данным цветом/градиентом |
| image-fit | enum ImageFit | `contain` в layout, иначе `fill` | В примерах: `fill`, `contain`, `cover`, `preserve` |
| image-rendering | enum ImageRendering | smooth | В примерах: `smooth`, `pixelated` |
| horizontal-alignment | enum ImageHorizontalAlignment | center | Горизонтальное выравнивание в элементе |
| vertical-alignment | enum ImageVerticalAlignment | center | Вертикальное выравнивание |
| horizontal-tiling | enum ImageTiling | none | В примерах: `repeat`, `round` |
| vertical-tiling | enum ImageTiling | none | В примерах: `repeat`, `round` |
| source-clip-x | int | — | X области исходника к рендеру (координаты исходника) |
| source-clip-y | int | — | Y области исходника |
| source-clip-width | int | source.width - source-clip-x | Ширина области |
| source-clip-height | int | source.height - source-clip-y | Высота области |

Анимированные GIF/PNG/WebP: повторяется по числу повторов в файле, затем последний кадр. В Rust — feature **`image-default-formats`** крейта `slint` для GIF/WebP. Для software renderer (встроенные компилятором изображения) и web-сборок — только первый кадр.

Accessibility: default `accessible-role: image`; содержательному — `accessible-label: "..."`; декоративное — `accessible-role: none;`.

```slint
Image {
    width: 100px; height: 100px;
    source: @image-url("slint-logo.png");
    colorize: darkorange;
    accessible-label: "Slint logo";
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/elements/image.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## Text

min/preferred-размеры по умолчанию = весь текст одной строкой (кроме явных `\n`). При `wrap: word-wrap` и/или `overflow: elide` min-width → 0 (перенос/усечение), preferred не меняются.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| color | brush | зависит от темы | Цвет текста |
| font-size | length | — | Размер шрифта |
| font-weight | int | — | 100…900, 400 = normal; namespace `FontWeight` (напр. `FontWeight.extra-bold`) |
| font-family | string | — | Семейство; шрифт должен быть загружен заранее (см. FontHandling) |
| font-italic | bool | false | Курсив |
| horizontal-alignment | enum TextHorizontalAlignment | start | В примерах: `left` |
| vertical-alignment | enum TextVerticalAlignment | top | Вертикальное выравнивание |
| text | string | `""` | Текст |
| wrap | enum TextWrap | no-wrap | В примерах: `word-wrap` |
| overflow | enum TextOverflow | clip | При нехватке места; `elide` — многоточие |
| max-lines | int | 0 | Максимум строк (перенесённые считаются); при elide многоточие на последней видимой строке; ≤ 0 — без лимита |
| letter-spacing | length | — | Межбуквенный интервал: + раздвигает, − сужает |
| line-height-factor | float | 1 | Множитель (или %, `150%` = 1.5) естественной высоты строки (ascent+descent+line gap), НЕ font-size; 0 схлопывает строки; отрицательное/не-число = 1; length/ключевые слова нет |
| stroke | brush | — | Brush контура текста |
| stroke-width | length | — | Ширина контура; 0 = hairline (1 физический px) |
| stroke-style | enum TextStrokeStyle | outside | В примерах: `center` |
| font-metrics | struct FontMetrics (out) | — | Метрики шрифта в pixel-size элемента |

Accessibility по умолчанию: `accessible-role: text;`, `accessible-label: text;`.

```slint
Text {
    text: "This paragraph breaks into multiple lines of text";
    wrap: word-wrap;
    width: 150px; height: 100%;
    color: red;
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/elements/text.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## StyledText

Текст со стилями и интерактивностью: секции bold/underline/цвет и HTTP-ссылки. Основан на **подмножестве commonmark**. `text` имеет тип `styled-text`; литерал — макрос `@markdown("...")` (строки конкатенируются, `\{value}` — интерполяция).

| Feature | Метод |
|---|---|
| Italics, Strikethroughs, Inline code, Links, Ordered/unordered lists | Builtin |
| Underlines | HTML-тег `<u>` |
| Text Colors | HTML-тег `<font color="...">` |

Не поддерживается: Headings, Images, Tables, Block Quotes, Subscripts, Superscripts, Horizontal Rules, Footnotes, Math expressions, другие HTML-теги.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| text | styled-text | `""` | Размеченный текст (CommonMark + HTML-теги) |
| default-color | brush | зависит от темы | Цвет, когда не задан разметкой |
| default-font-family | string | — | Пустое → `Window.default-font-family` |
| default-font-size | length | — | Не задан/0 → `Window.default-font-size` |
| horizontal-alignment | enum TextHorizontalAlignment | start | Выравнивание |
| vertical-alignment | enum TextVerticalAlignment | top | Выравнивание |
| link-color | color | `#0000ff` | Цвет ссылок |
| max-lines | int | 0 | Максимум строк; ≤ 0 — без лимита |
| selectable | bool | — | Выделение мышью: drag — выделение, double click — слово, triple click — абзац; клик без drag идёт по ссылке; press забирает focus, выделение уходит с focus (как в TextInput — выделение максимум у одного элемента); смена `text` сохраняет offset'ы (clamp к новому тексту) |
| selection-background-color | color | зависит от стиля | Фон выделения |
| selection-foreground-color | color | зависит от стиля | Цвет текста выделения |
| has-selection | bool (out) | — | true при выделении |

Callbacks: `link-clicked(link: string)` — клик по ссылке, параметр — ссылка.

**Выделение изнутри** (`items/text.rs`, `StyledTextItem`; проверено на 1.19.1 по исходникам и сценами spider): `selectable` по умолчанию `false`. Для выделения нужна раскладка parley — при рендерере femtovg она есть (`renderer.text_has_parley_layout`), программный рендерер выделения не даёт. Ведёт себя как `TextInput`: drag — от символа к символу, двойной клик — слово, тройной — абзац; **нажатие забирает фокус** (`FocusReason::PointerClick`), поэтому у другого выделения он уходит; клик без протяжки всё равно идёт по ссылке; Ctrl+C копирует выделенное и Ctrl+A выделяет всё, когда элемент в фокусе; `FocusOut` снимает выделение, кроме причин `WindowActivation` и `PopupActivation`; смена `text` сохраняет смещения выделения с клампом. Курсор над таким текстом — I-beam, над ссылкой — pointer. Цвета выделения задаются явно (`selection-background-color`, `selection-foreground-color`), иначе они от стиля. Для полей «только прочитать» используют не `Text`, а `TextInput { read-only: true; }`: рисуется там же, где рисовал `Text` (проверено попиксельно), а мыши и клавиатурой выделяется. Сцены: `32-text-selected`, `38-profile-text-selects`.

Функции:
- `set-selection-offsets(anchor: int, focus: int)` — выделение между двумя UTF-8 byte offset'ами; anchor неподвижен, focus подвижен (может быть раньше); одинаковые значения снимают выделение.
- `select-all()`, `clear-selection()`, `copy()` (в clipboard).

```slint
export component Example inherits Window {
    in property <string> value: 55;
    StyledText {
      text: @markdown("This is a piece of <u>Styled Text</u>\n"
                      "with a red value inserted:"
                      "<font color=\"red\">\{value}</font>");
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/elements/styledtext.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## Path

Произвольная фигура: fill и/или stroke. Вне layout width/height = 100% родителя. Координаты команд — в «виртуальной» системе пути; при рендере позиционируется по x/y, ненулевые width/height масштабируют фигуру в эти границы. Два способа задания: SVG path commands строкой (свойство `commands`) или подэлементами (MoveTo, LineTo, ArcTo, Close, CubicTo, QuadraticTo).

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| fill | brush | — | Цвет заливки |
| fill-rule | enum FillRule | nonzero | Правило заливки |
| stroke | brush | — | Цвет обводки |
| stroke-width | length | — | Ширина обводки |
| stroke-line-cap | enum LineCap | butt | Вид концов обводки |
| stroke-line-join | enum LineJoin | miter | Вид стыков сегментов |
| stroke-miter-limit | float | 4 | Предел miter length / stroke width при `miter`; превышение → bevel |
| stroke-dash-array | [length] | `[]` | Шаблон штрихов: dash, gap, ...; нечётное число повторяется до чётного; пусто = сплошная |
| stroke-dash-offset | length | — | Смещение в шаблоне штрихов в начале пути |
| width | length | — | Ненулевое — масштабирование в эту ширину |
| height | length | — | Ненулевое — масштабирование в эту высоту |
| fit | enum ImageFit | contain | Масштабирование viewbox в width/height; без viewbox — implicit bounding rectangle |
| clip | bool | false | true — обрезка по границам viewbox |
| anti-alias | bool | true | false может поднять frame-rate на проблемных GPU при анимации |
| viewbox-x | float | — | Позиция viewport в координатах пути |
| viewbox-y | float | — | см. viewbox-x |
| viewbox-width | float | — | ≤ 0 (как и height) — игнорируется, берётся bounding rectangle всех элементов |
| viewbox-height | float | — | см. viewbox-width |
| commands | string | — | Команды в SVG path syntax. Особое свойство: записать можно любым выражением, читать выражением нельзя |

Функции:
- `point-at(t: float) -> Point` — точка на проценте пути в координатах Path; пустой путь → (0, 0); t вне [0..1] — десятичная дробь (1.5 → 0.5, 2.0 → 1.0): анимация t от 0 до N = N итераций.
- `angle-at(t: float) -> angle` — угол (градусы) между x-осью и касательной в t (касательная в направлении определения пути); пустой → 0.

Подэлементы (координаты float, без единиц):
- **MoveTo**: `x`, `y` — закрывает текущий sub-path, переносит текущую точку (новый sub-path).
- **LineTo**: `x`, `y` — линия от текущей позиции.
- **ArcTo**: `x`, `y`; `radius-x`, `radius-y`; `large-arc` (bool: больший/меньший из двух дуг); `sweep` (bool: true = по часовой); `x-rotation` (градусы 0..360, поворот x-оси эллипса).
- **CubicTo**: `x`, `y`; `control-1-x/y`, `control-2-x/y` — гладкая Bézier.
- **QuadraticTo**: `x`, `y`; `control-x`, `control-y`.
- **Close**: без свойств — замыкает sub-path прямой к началу.

```slint
Path {
    width: 100px; height: 100px;
    commands: "M 0 0 L 0 100 A 1 1 0 0 0 100 100 L 100 0 Z";
    stroke: red; stroke-width: 1px;
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/elements/path.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## TouchArea

Реакция на touch/мышь в своей области. Вне layout — 100% родителя.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| enabled | bool | true | false — события проходят к элементам ниже. Выключение во время нажатия: `pointer-event` с `PointerEventKind.Cancel`, `pressed`/`has-hover` сбрасываются |
| pressed | bool (out) | — | true, пока мышь нажата над областью |
| has-hover | bool (out) | — | true при наведении |
| mouse-x | length (out) | — | Позиция мыши внутри |
| mouse-y | length (out) | — | Позиция мыши внутри |
| pressed-x | length (out) | — | Позиция в момент последнего нажатия |
| pressed-y | length (out) | — | Позиция в момент последнего нажатия |
| mouse-cursor | MouseCursor | — | Курсор при наведении |

| Callback | Аргументы | Возврат | Смысл |
|---|---|---|---|
| clicked() | — | — | Палец/левая кнопка нажаты и отпущены на элементе |
| double-clicked() | — | — | Двойной клик; `clicked()` срабатывает раньше |
| moved() | — | — | Движение; только при нажатой мыши/продолжающемся касании |
| pointer-event(event: PointerEvent) | PointerEvent | — | Событие указателя |
| scroll-event(event: PointerScrollEvent) | PointerScrollEvent | EventResult | Колесо/scroll-жест; ignore — событие уходит родителю |

```slint
area := TouchArea { clicked => { rect2.background = #ff0; } }
Rectangle { background: area.pressed ? blue: red; }
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/gestures/toucharea.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## Flickable

База скроллируемых виджетов (ScrollView, ListView). Скроллируем, когда `content-width`/`content-height` > width/height родителя. Content-size не задан — считается по layout-детям (включая `for`/`if`); max/preferred size Flickable — из content size. **Scrollbar не создаёт**. Вне layout — 100% родителя.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| interactive | bool | true | false — не панорамируется ни мышью, ни touch |
| mouse-drag-pan-enabled | bool | true | Панорамирование перетаскиванием курсора; touch зависит только от `interactive` |
| content-width | length | авто | Полная ширина контента |
| content-height | length | авто | Полная высота контента |
| content-x | length (in-out) | — | Позиция контента; обычно отрицательная |
| content-y | length (in-out) | — | Позиция контента; обычно отрицательная |

Callback: `flicked()` — content-x/y изменены пользователем (dragging, scrolling).
Функция: `scroll-to(pos: Point, behavior: ScrollBehavior)` — точка `pos` контента (content-координаты, положительные!) в левый-верхний угол: `scroll-to({ x: 0px, y: 100px }, ScrollBehavior.instant)` даёт `content-y = -100px`; вне диапазона — clamp; `ScrollBehavior.instant` — прыжок, `.smooth` — анимация.

Pointer event interaction (клик vs скролл при TouchArea внутри):
1. `interactive: false` — все события идут ниже; `mouse-drag-pan-enabled: false` — так идут только mouse-события, touch панорамирует.
2. Не может скроллить ни в одном направлении — press'ы не задерживаются: внутрь, затем элементам позади.
3. Иначе press задерживается: через 100ms доставляется внутрь (движения без flick не сбрасывают таймер); release до 100ms — press+release сразу; если press никто не обработал и flick не начался — click уходит родителям Flickable (не всем позади), press+release вместе.
4. Drag > 8 логических px (10 на iOS) по скроллируемой оси = flick. Если элемент внутри уже получил press — drag должен начаться в течение 500ms (иначе press остаётся у элемента, Flickable не скроллит); press элемента отменяется.

Wheel/scroll: работает **независимо** от `interactive`/`mouse-drag-pan-enabled`; может скроллить в направлении события — перехватывает, иначе — родителю.

Программно: `scroll-to()` для позиции; показать элемент — `ensure-visible()` на самом элементе.

```slint
Flickable {
    content-height: 300px;
    Text { x: 0; y: 150px; text: "This is some text that you have to scroll to see"; }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/gestures/flickable.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## SwipeGestureHandler

Свайпы в заданных направлениях (touchscreen и mouse drags) в пределах своей геометрии. Направления — `handle-swipe-left/right/up/down`, реакция — `swiped`. Press-события пересылаются детям с небольшой задержкой; сдвиг > 8 логических px по включённому направлению распознаёт жест — детям больше не пересылаются. Клик, не обработанный ребёнком и не начавший свайп, уходит родителям (как у Flickable). Обёртывай вокруг контролов, а не рядом перед ними — больше область распознавания. **Known issue** [#6781](https://github.com/slint-ui/slint/issues/6781): конфликтует с другими распознавателями свайпов (напр. `Slider`); workaround — отключать `handle-swipe-*` на время взаимодействия с ребёнком (`changed`/`released` слайдера).

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| enabled | bool | true | false — жесты не распознаются |
| handle-swipe-left | bool | false | Свайп влево |
| handle-swipe-right | bool | false | Свайп вправо |
| handle-swipe-up | bool | false | Свайп вверх |
| handle-swipe-down | bool | false | Свайп вниз |
| pressed-position | struct Point (out) | — | Позиция указателя в начале свайпа |
| current-position | struct Point (out) | — | Текущая позиция указателя |
| swiping | bool (out) | — | true, пока жест распознаётся |

| Callback/функция | Сигнатура | Смысл |
|---|---|---|
| moved (callback) | () | Указатель перемещён |
| swiped (callback) | () | Жест распознан и указатель отпущен |
| cancelled (callback) | () | Отмена программно или потеря focus окном |
| cancel (функция) | () | Отменить текущее распознавание |

```slint
sgr := SwipeGestureHandler {
    handle-swipe-right: current-page > 0;
    handle-swipe-left: current-page < 5;
    swiped => {
        if self.current-position.x > self.pressed-position.x + self.width / 4 { current-page -= 1; }
        else if self.current-position.x < self.pressed-position.x - self.width / 4 { current-page += 1; }
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/gestures/swipegesturehandler.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## ScaleRotateGestureHandler

Pinch (масштаб) и rotation в пределах своей геометрии. Touchscreen — все платформы; trackpad — macOS и iOS. Паттерн: `started` — запомнить исходное состояние; `updated` — применить `start-scale * self.scale`, `start-rotation + self.rotation`.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| enabled | bool | true | false — не распознаёт; активный жест отменяется |
| active | bool (out) | — | true, пока жест распознаётся |
| scale | float (out) | 1.0 | Кумулятивный масштаб: > 1.0 zoom in, < 1.0 zoom out; вне жеста 1.0 |
| rotation | angle (out) | 0deg | Кумулятивный угол: + по часовой, − против; вне жеста 0deg |
| center | struct Point (out) | — | Центр жеста в координатах обработчика; 2 пальца — середина; trackpad — позиция курсора |

Callbacks: `started()` (жест начался), `updated()` (изменился scale/rotation/center), `ended()` (штатное завершение — пальцы отпущены), `cancelled()` (отмена: handler выключен или окно потеряло focus).

```slint
gesture := ScaleRotateGestureHandler {
    started => { start-scale = rect.current-scale; start-rotation = rect.current-rotation; }
    updated => {
        rect.current-scale = start-scale * self.scale;
        rect.current-rotation = start-rotation + self.rotation;
    }
    rect := Rectangle {
        property <float> current-scale: 1.0;
        property <angle> current-rotation: 0deg;
        width: 200px * self.current-scale;
        height: 200px * self.current-scale;
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/gestures/scalerotategesturehandler.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## DragArea

Источник drag-and-drop. Drag начинается при нажатии и сдвиге за небольшой threshold; значение `data` — payload для DropArea. Клик drag не начинает — дети (TouchArea и т.п.) остаются интерактивными. Payload — значение типа **`data-transfer`** (opaque в Slint: конструируется/читается callbacks на host-языке, абстрагирует механизмы платформ).

Разрешённые действия: `allow-copy`, `allow-move`, `allow-link` — **хотя бы одно true**, иначе drag не начнётся. Без модификаторов предлагаемое действие — первое разрешённое из move, copy, link; Ctrl → copy, Shift → move, Ctrl+Shift → link. Цель выбирает финальное действие в `can-drop`. После drop или отмены срабатывает `drag-finished(action)` — при `move` источник удаляет оригинал.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| enabled | bool | true | false — не начинает drag; события доходят до детей |
| data | data-transfer | — | Payload для DropArea при drop |
| drag-image | image | пустое image | Bitmap под курсором в полёте; не задан — оверлея нет |
| drag-image-offset-x | int | — | Горизонтальная hot spot image у курсора (пиксели image); 0 — левый край (конвенция HTML5 `setDragImage(image, x, y)`) |
| drag-image-offset-y | int | — | Вертикальная hot spot; 0 — верхний край |
| allow-copy | bool | — | Разрешить копирование (данные остаются у источника) |
| allow-move | bool | — | Разрешить перемещение; при `move` удалить оригинал в `drag-finished` |
| allow-link | bool | — | Разрешить ссылку (владение не передаётся) |
| dragging | bool (out) | — | true после пересечения threshold до завершения/отмены drag |

Callback: `drag-finished(action: DragAction)` — конец drag; выбранное действие или `DragAction.none` при отмене.

Источник: https://docs.slint.dev/latest/docs/slint/reference/drag-and-drop/dragarea.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## DropArea

Приёмник drop от DragArea (и от других приложений на поддерживающих платформах). `can-drop` — при движении курсора над областью (принимать ли, какое действие); `dropped` — при release внутри, если `can-drop` вернул не-`none`.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| enabled | bool | true | false — не принимает drop |
| has-drag | bool (out) | — | true, пока принятый drag нависает; бинди на визуальное свойство для feedback |
| current-action | enum DragAction (out) | — | Действие в переговорах с источником: `none` без drag, иначе `copy`/`move`/`link` |

| Callback | Аргументы | Возврат | Смысл |
|---|---|---|---|
| can-drop(event: DropEvent) | DropEvent (описывает drag) | DragAction | Желаемое действие или `DragAction.none` (отказ); результат clamp'ится к разрешённому источником множеству — неразрешённое = `none` |
| dropped(event: DropEvent) | DropEvent | DragAction | Release после не-`none` can-drop; читать `event.data` и применять drop. Возврат уходит источнику в `drag-finished`; верни `event.proposed-action` или уточнённое действие; тоже clamp'ится |

Источник: https://docs.slint.dev/latest/docs/slint/reference/drag-and-drop/droparea.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## FocusScope

Key events + декларативные шорткаты через вложенные `KeyBinding`. Обрабатывает события только когда сам `has-focus` **или** окружает другой FocusScope с `has-focus`. `KeyEvent.text` — символ клавиши; непечатаемые — control character или private unicode (маппинг в namespace KeyEvent, см. overview).

Key Event Delivery: событие идёт элементу с `has-focus`. Сначала перехват: от Window вниз к фокусированному вызываются `capture_key_pressed`/`capture_key_released`; `EventResult::accept` останавливает, `reject` продолжает. Затем `key-pressed`/`key-released` у фокусированного; `accept` — конец, иначе рекурсивно родителю.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| has-focus | bool (out) | — | true при клавиатурном focus |
| enabled | bool | true | false — не принимает focus ни кликом, ни tab-обходом, ни программно. Но родительский FocusScope всё равно получает события от отвергнутых дочерних |
| focus-on-click | bool | true | Focus по клику; не действует при `enabled: false` |
| focus-on-tab-navigation | bool | true | Focus при tab-обходе; не действует при `enabled: false` |

| Callback | Аргументы | Возврат | Смысл |
|---|---|---|---|
| capture-key-pressed(event: KeyEvent) | KeyEvent | EventResult | До `key-pressed`; reject — родителю |
| capture-key-released(event: KeyEvent) | KeyEvent | EventResult | До `key-released`; reject — родителю |
| key-pressed(event: KeyEvent) | KeyEvent | EventResult | Клавиша нажата; reject — родителю |
| key-released(event: KeyEvent) | KeyEvent | EventResult | Клавиша отпущена; reject — родителю |
| focus-changed-event(reason: FocusReason) | FocusReason | — | Focus изменился; причина — FocusReason |
| focus-gained(reason: FocusReason) | FocusReason | — | Focus получен |
| focus-lost(reason: FocusReason) | FocusReason | — | Focus потерян |

Функции: `focus()` — забрать focus; `clear-focus()` — снять, если есть.

Вложенный `KeyBinding` (шорткаты; **логические клавиши** — по символу, не физическому положению):

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| keys | keys | — | Клавиши для сопоставления (`@keys(Control + X)`) |
| enabled | bool | true | false — не потребляет события, `activated()` не вызывается |

Callback `activated()` — родительский FocusScope получил совпавший key event.

```slint
export component Example inherits Window {
    forward-focus: my-key-handler;
    my-key-handler := FocusScope {
        key-pressed(event) => {
            debug(event.text);
            if (event.text == Key.Escape) { debug("Esc key was pressed") }
            accept
        }
        KeyBinding {
            keys: @keys(Control + X);
            activated => { debug("Control + X pressed") }
        }
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/focusscope.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## TextInput

Низкоуровневое редактируемое поле; напрямую обычно не используют — LineEdit/TextEdit из std-widgets. Вне layout — 100% родителя. **Не скроллится автоматически** при уходе курсора за видимость — задача обрамляющего виджета через `cursor-position-changed`.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| text | string (in-out) | `""` | Редактируемый текст |
| font-family | string | — | Семейство шрифта |
| font-size | length | — | Размер шрифта |
| font-italic | bool | false | Курсив |
| font-weight | int | — | 100…900, 400 = normal |
| color | brush | зависит от стиля | Цвет текста |
| selection-foreground-color | color | — | Цвет текста в выделении |
| selection-background-color | color | — | Фон выделения |
| horizontal-alignment | enum TextHorizontalAlignment | start | Выравнивание |
| vertical-alignment | enum TextVerticalAlignment | top | Выравнивание |
| wrap | enum TextWrap | no-wrap | Перенос; имеет смысл только при `single-line: false` |
| letter-spacing | length | 0 | Межбуквенный интервал |
| line-height-factor | float | 1 | Как у Text: множитель естественной высоты строки (`150%` = 1.5); 0 схлопывает; отрицательное/не-число = 1 |
| page-height | length | — | Высота страницы для Page Up/Page Down |
| text-cursor-width | length | задаётся runtime стилем виджета | Ширина курсора |
| input-type | enum InputType | text | Спец-ввод, напр. password |
| input-method-hints | struct InputMethodHints | — | Подсказки input method (soft keyboard), напр. auto-capitalization; могут игнорироваться |
| has-focus | bool (out) | — | true при focus; только тогда получает KeyEvent |
| enabled | bool | true | false — не берёт focus, игнорирует pointer и key events (вкл. key-pressed/released), прячет курсор; в отличие от `read-only` не даёт выделять текст |
| single-line | bool | true | true — всегда одна строка, независимо от `\n` в тексте |
| read-only | bool | false | true — редактирование клавиатурой/мышью выкл; выделение и программное изменение работают |
| font-metrics | struct FontMetrics (out) | — | Метрики шрифта в pixel-size элемента |
| has-selection | bool (out) | — | true при выделении |

| Callback | Аргументы | Возврат | Смысл |
|---|---|---|---|
| accepted() | — | — | Нажат Enter |
| edited() | — | — | Текст изменён пользователем |
| cursor-position-changed(position: Point) | Point (x, y курсора) | — | Курсор перемещён |
| key-pressed(event: KeyEvent) | KeyEvent | EventResult | До TextInput: `accept` — обработано вами, `reject` — TextInput обработает |
| key-released(event: KeyEvent) | KeyEvent | EventResult | Аналогично для отпускания |

Функции:
- `set-selection-offsets(anchor: int, focus: int)` — выделение между UTF-8 offset'ами; anchor неподвижен, focus подвижен; одинаковые значения = курсор в позицию без выделения.
- `select-all()`, `clear-selection()`.
- `cut()` (в clipboard + удалить), `copy()`, `paste()` (в позицию курсора), `undo()`, `redo()`.
- `focus()`, `clear-focus()`.

Accessibility по умолчанию: `accessible-role: text-input;`, `accessible-value: text;`, `accessible-enabled: enabled;`, `accessible-read-only: read-only;`. Если обрамляющий элемент сам берёт роль `text-input`/`spinbox`, ставь на TextInput `accessible-role: none` — иначе screen reader прочитает текст дважды; компилятор предупреждает, если оба сохраняют роль. Паттерн: `component CustomLineEdit { accessible-role: text-input; input := TextInput { accessible-role: none; } }`.

Пример автоскролла за курсором:
```slint
Rectangle {
    clip: true;
    TextInput {
        text: "Edit me";
        width: max(parent.width, self.preferred-width);
        vertical-alignment: center;
        private property <length> margin: 1rem;
        cursor-position-changed(cursor-position) => {
            if cursor-position.x + self.x < margin {
                self.x = - cursor-position.x + margin;
            } else if cursor-position.x + self.x > parent.width - margin - self.text-cursor-width {
                self.x = parent.width - cursor-position.x - margin - self.text-cursor-width;
            }
        }
    }
}
```

**Присвоение `text` извне** (`items/text.rs`, `TextInput::align_to_text`): когда `text` меняют не самим полем (из кода `.slint` или из Rust), курсор и якорь **остаются на прежнем байтовом смещении** с клампом к границе графемы нового текста, а не переходят в конец; стек undo при этом очищается. Выравнивание выполняется отложенно, поэтому курсор ставят сразу после присваивания: `input.text = value; input.set-selection-offsets(n, n);`. `edited` вызывается только при изменении текста пользователем, программное присваивание его не вызывает. Позицию курсора в тексте узнать нельзя (`cursor-position-changed` даёт только пиксели), так что дополнение по `@` в spider работает для `@` в конце набранного текста.

Источник: https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/textinput.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## TextInputInterface

Namespace (не элемент): `TextInputInterface.text-input-focused` — сфокусирован ли какой-либо `TextInput`; индикатор показа/скрытия своей виртуальной клавиатуры.

| Имя | Тип | Смысл |
|---|---|---|
| text-input-focused | bool | true, если TextInput имеет focus |

```slint
import { LineEdit } from "std-widgets.slint";
component VKB { Rectangle { background: yellow; } }
export component Example inherits Window {
    VerticalLayout {
        LineEdit {}
        FocusScope {}
        if TextInputInterface.text-input-focused: VKB {}
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/textinputinterface.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## Timer

Псевдо-элемент планирования callback по интервалу. **Не элемент дерева**: нет общих свойств (x, y, width, height...), не занимает места в layout, не может иметь детей и наследоваться. Тикает при `running: true` (можно биндом). Изменение `interval` у работающего таймера перезапускает его. **Caution:** default `running: true` — постоянный расход CPU/энергии; ставь `running: false`, когда таймер не нужен.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| interval | duration | — (обязательное) | Интервал между тиками |
| running | bool | true | true — идёт; false — стоит; можно биндить выражением |

Callback: `triggered()` — каждый тик (каждый `interval`).
Функции: `start()` (= `running: true`), `stop()` (= `running: false`), `restart()` (перезапуск, если был запущен).

```slint
property <int> value: 10;
timer := Timer {
    interval: 1s;
    running: true;
    triggered() => {
        value -= 1;
        if (value == 0) { self.running = false; } // извне: timer.running = true
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/timer.md (первоисточник: internal/compiler/builtin_elements.rs).

---

## Практика: ввод и Markdown (проверено на 1.19.1, femtovg, Windows)

**`StyledText` перехватывает мышь.** В сборке с фичей `shared-parley` (есть при femtovg) `StyledText` принимает события `Moved`, `Pressed` и `Released` по всей своей площади — меняет курсор над ссылками и ловит клик по ссылке (`EventAccepted`). Принявший элемент прекращает обход, поэтому `TouchArea`, объявлённый **под** текстом (раньше по дереву), не получает hover, пока указатель над текстом. Обычный `Text` события не принимает.

Решение — сделать `TouchArea` **родителем** текста: его `input_event_filter_before_children` ставит `has-hover` до того, как событие уйдёт детям, и возвращает `ForwardAndInterceptGrab`, так что ссылки остаются кликабельными:

```slint
area := TouchArea {
    StyledText { text: @markdown("…"); }
}
```

**Markdown в `@markdown`:** блоки кода в тройных кавычках не поддерживаются (ошибка компиляции «Markdown code blocks are not supported»); нумерованный список рендерится с «1.» отдельной строкой; строковые литералы рядом склеиваются без `+`. Динамический текст приходит из Rust: `slint::StyledText::from_markdown(str)` / `from_plain_text(str)`.

**Эмодзи:** цветные эмодзи в `Text` и `StyledText` рисуются системным шрифтом (на Windows — Segoe UI Emoji); базовый шрифт выглядит как Segoe UI.

Источник: `i-slint-core-1.19.1/items/text.rs` (`impl Item for StyledTextItem`, `items/input_items.rs`) и прогоны в проекте spider (зонд со `StyledText` в строке сообщения, `examples/screenshots.rs`).

---

## Практика: список сообщений — следование за концом, подгрузка и якорение (1.19.1, femtovg; `client/ui/components/sticky-scroll.slint`)

Обёртка над `ScrollView` (`StickyScroll inherits Rectangle`, `@children` внутри `ScrollView`) для чата и ответов треда. `content-y` отсчитывается от верха: 0 у верха, при прокрутке вниз уменьшается, на конце равен `min(0px, height − content-height)`.

- **Следование за концом** — `in-out property <bool> follow-tail: true;`. Где стоит вид, смотрится в `changed content-y`, чем бы его ни двинули: `follow-tail = content-y <= min(0px, height - content-height) + tail-slack`. Не в `scrolled`: тот приходит в момент события, до хода вида (ход колеса — анимация 180 мс, `flickable.rs:1515-1519`), и не приходит вовсе от ползунка (`widgets/fluent/scrollview.slint:94-109`). `changed content-height` и `changed height` при `follow-tail` вызывают `scroll-to-end()` (`content-y = min(0px, height - content-height)`). Публичная `resume-following()` ставит `follow-tail = true` и прокручивает вниз — её зовут при открытии другого чата.
- **«Виден конец» для хоста.** `follow-tail` — свойство обёртки, поэтому хост (чат, тред) держит `private property <bool> end-on-screen: chat.follow-tail;` и `changed end-on-screen => { Actions.set-reading(…, root.end-on-screen); }`: «читать, пока виден конец» решается в UI.
- **Подгрузка старших.** В `changed content-y`, только когда `follow-tail` ложь: `content-y > -top-within`, есть `has-older` и не `asking` → `asking = true; load-older();`. Следя за концом, вид оказывается у верха, только пока список короче экрана; спроси он там — чат просил бы старшую страницу при каждом открытии. `asking` снимается, когда страница встала, а `Timer { interval: 3s; running: root.asking; }` снимает его, если ответа нет, — иначе запрос у верха застрянет навсегда.
- **Якорение при вставке страницы сверху.** Хост ставит `anchoring = true`, прежде чем применить операции строк. `changed content-height` при `anchoring`, когда содержимое выросло, сдвигает `content-y - (content-height - seen-height)` — минус: старшее встало над экраном, вид уходит вниз, — и сбрасывает `anchoring`. `seen-height` (высота «до») не перезаписывается, пока `anchoring`: первая строка складывается под пришедшую страницу, и `changed content-height` приходит сперва с уменьшением на несколько пикселей, затем с ростом (922 → 918 → 1848 в прогоне сцены 62). Со знаком `+=` и одноразовым флагом вид уезжал к началу загруженного. То, что было на экране, остаётся на месте, кроме первой строки, которая складывается.
- **Надпись загрузки** («Loading earlier messages…») — `Text` поверх списка, вне содержимого: в содержимом она сдвигала строки на свою высоту, приходя и уходя.
- `changed` вешается только на свойство того же элемента, поэтому отслеживается собственный `anchoring` обёртки, а хост связывает его двусторонне с глобалом (`anchoring <=> AppData.anchoring`).
- Обработчики `changed` выполняются в `WindowInner::ensure_tree_instantiated` (`window.rs:861-881`) — после создания экземпляров `for` и `if`, перед отрисовкой и перед вводом, в цикле до десяти оборотов, пока что-то меняется.

Проверка: сцены скриншотов 60–64 (`client/examples/screenshots/scenes/scroll.rs`) — чтение выше конца, возврат по плашке, старшая страница в чате и в треде, размер окна.

---

## Источники

Generated reference (релиз 1.19.1); первоисточник всех свойств/callback'ов — internal/compiler/builtin_elements.rs в slint-ui/slint (master, c841fb4):

- https://docs.slint.dev/latest/docs/slint/reference/elements/rectangle.md (reference_elements_rectangle.md)
- https://docs.slint.dev/latest/docs/slint/reference/elements/image.md (reference_elements_image.md)
- https://docs.slint.dev/latest/docs/slint/reference/elements/text.md (reference_elements_text.md)
- https://docs.slint.dev/latest/docs/slint/reference/elements/styledtext.md (reference_elements_styledtext.md)
- https://docs.slint.dev/latest/docs/slint/reference/elements/path.md (reference_elements_path.md)
- https://docs.slint.dev/latest/docs/slint/reference/gestures/toucharea.md (reference_gestures_toucharea.md)
- https://docs.slint.dev/latest/docs/slint/reference/gestures/flickable.md (reference_gestures_flickable.md)
- https://docs.slint.dev/latest/docs/slint/reference/gestures/swipegesturehandler.md (reference_gestures_swipegesturehandler.md)
- https://docs.slint.dev/latest/docs/slint/reference/gestures/scalerotategesturehandler.md (reference_gestures_scalerotategesturehandler.md)
- https://docs.slint.dev/latest/docs/slint/reference/drag-and-drop/dragarea.md (reference_drag-and-drop_dragarea.md)
- https://docs.slint.dev/latest/docs/slint/reference/drag-and-drop/droparea.md (reference_drag-and-drop_droparea.md)
- https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/focusscope.md (reference_keyboard-input_focusscope.md)
- https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/textinput.md (reference_keyboard-input_textinput.md)
- https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/textinputinterface.md (reference_keyboard-input_textinputinterface.md)
- https://docs.slint.dev/latest/docs/slint/reference/timer.md (reference_timer.md)

Смежные заметки: [slint-window-layouts](slint-window-layouts.md), [slint-lang-types](slint-lang-types.md), [slint-lang-core](slint-lang-core.md), [slint-std-widgets](slint-std-widgets.md).
