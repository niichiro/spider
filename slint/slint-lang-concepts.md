---
name: slint-lang-concepts
description: Концепции языка Slint из guide (реактивность, editions, свойства,
  functions/callbacks, globals, макеты, states, анимации, struct/enum) и
  конспект туториала Memory Game на Rust; читать перед написанием любого
  .slint-кода.
metadata:
  node_type: memory
  type: reference
  originSessionId: sess_25606bcc-e44a-4814-aa27-63b7c0bf0cd6
---

**Что здесь:** выжимка из раздела Guide (concepts + coding) — «как думать и писать на .slint»: декларативно-реактивная модель, выбор editions, файл `.slint`, свойства и привязки, выражения, functions/callbacks, globals, разрешение имён, `for`/`if` и модели данных, struct/enum, позиционирование и макеты (главный текст по layout), states, анимации. Плюс компактный конспект туториала Memory Game по Rust-ветке (шаги, ключевой код, запуск, WASM).
**Когда читать:** перед написанием или правкой любого `.slint`-кода и связывающего его Rust-кода. Нормативные таблицы синтаксиса и встроенных элементов — в [slint-lang-core](slint-lang-core.md) и [slint-lang-dynamics](slint-lang-dynamics.md); типы свойств — [slint-lang-types](slint-lang-types.md); настройка проекта и сборка — [slint-rust-setup](slint-rust-setup.md); сгенерированный Rust API (Model, VecModel, Timer, Weak) — [slint-rust-api](slint-rust-api.md); окна, виджеты и стили — [slint-window-layouts](slint-window-layouts.md).

## Декларативная модель Slint (components, elements, binding expressions)

Slint — чисто декларативный язык UI, созданный с нуля (не «обычный язык + декларативность», как React/SwiftUI). Ядро синтаксиса:

```slint
Rectangle {
    width: 150px;
    height: 60px;
    background: white;
    Text {
        text: "Count: " + counter;
        font-size: 24px;
    }
    TouchArea {
        clicked => { counter += 1; }
    }
}
```

- **Element** — `Имя { ... }` с фигурными скобками; внутри — свойства `имя: значение;` и вложенные элементы.
- **Component** — композиция элементов; используется по имени как элемент (`MyButton { ... }`). Компоненты — основа композиции: Text+Rectangle → кнопка, кнопки+поля → формы/диалоги, формы → Views, Views → приложение.
- **Binding expression** — `text: "Count: " + counter;`: выражение зависит от `counter`; при его изменении UI обновляется автоматически, без opt-in. Пересчитываются только выражения, чьи зависимости изменились (fine-grained reactivity).
- **Разделение ответственности (business logic):** Slint выражает только UI. Сетевые запросы, обработка данных и прочая business logic живут в отдельных файлах на Rust/C++/JS/Python; общение — через систему адаптеров (properties/callbacks, см. [slint-rust-api](slint-rust-api.md)).
- Контраст с императивным кодом (DOM; XML-маркап WPF/Android + code-behind — негибко; JSX — смешивает любую логику с UI): в Slint компоненты и обработчики (`clicked => { debug("Button clicked!"); }`) описывают «что», а не «как»; жизненный цикл компонентов и листенеров берёт на себя компилятор/рантайм.

Источник: docs/astro/src/content/docs/guide/language/concepts/slint-language.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/concepts/slint-language.md

## Reactivity: bindings, overwritten bindings, purity, two-way bindings

Реактивность встроена в язык: части UI автоматически обновляются при изменении зависимостей. Пример: прямоугольник следует за мышью.

```slint
ta := TouchArea {}
myRect := Rectangle {
    x: ta.mouse-x;
    y: ta.mouse-y;
    background: ta.pressed ? orange : skyblue;
}
```

- Зависимости отслеживаются по именованным элементам (`ta := TouchArea {}`, затем `x: ta.mouse-x;`). Встроенные свойства `TouchArea.mouse-x`, `mouse-y`, `pressed` обновляются сами.
- **Overwritten bindings:** привязка живёт, пока свойство её хранит. Присваивание из кода (`foo.bar = 42;`) ломает привязку — свойство перестаёт реагировать (точные правила: reference «Evaluation and Purity», см. [slint-lang-dynamics](slint-lang-dynamics.md)).
- **Производительность:** Slint вычисляет, какие свойства изменились, находит зависимые выражения. Пересчёт **ленивый** — при запросе свойства. Внутри: при вычислении binding'а регистрируется зависимость на каждое прочитанное свойство; при изменении свойства зависимости уведомляются, зависимые binding'и помечаются dirty.
- **Property expressions** любой сложности: `x: foo.x;`, `x: foo.x > 100px ? 0px : 400px;`, `x: clamp(foo.x, 0px, 400px);`. Сложное выражение выносят в `pure function`:

```slint
pure function lengthToInt(n: length) -> int { return (n / 1px); }
// text: "x: " + lengthToInt(myRect.x);
```

- **Purity:** binding'и обязаны быть без side effects; компилятор следит в pure-контекстах. Callbacks и public functions помечают `pure`, чтобы вызывать из binding'ов.
- **Two-way bindings:** `<=>` связывает два свойства так, что они всегда содержат одно значение (см. reference; также применяется для alias callbacks и экспорта свойств globals).

Источник: docs/astro/src/content/docs/guide/language/concepts/reactivity.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/concepts/reactivity.md

## Slint vs React.js (component lifecycle, state)

- Нет браузера/DOM/shadow DOM.
- **Life cycle:** React при изменении state уничтожает и пересоздаёт компонент со всеми детьми; нужны `useMemo()`/`useCallback()` против лишних re-render. Slint — fine-grained reactivity: компоненты **обновляются, но не пересоздаются**; аналогов `useMemo()`/`useCallback()` нет и не нужно.
- **State:** в React tracked state — opt-in (`useState`, обновление только через `setCount(c => c+1)`, прямое чтение недоступно). В Slint всё реактивно по умолчанию, свойство объявляется одним способом, строго типизировано (`int`/`float`), изменяется напрямую, работает `+=`:

```slint
export component Counter {
    property <int> count: 0;
    Button {
        text: count;
        clicked => { count += 1; }
    }
}
```

Источник: docs/astro/src/content/docs/guide/language/concepts/reactivity-vs-react.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/concepts/reactivity-vs-react.md

## Editions: выбор поведения языка по версии релиза

**Edition** — релиз Slint, чьё поведение языка использует проект (например `1.20`). Изменения поведения языка применяются только если edition релиза или новее; новые версии Slint компилируют проект по-старому, пока edition не поднят. Библиотека со своим project file сохраняет свой edition внутри приложения. Каждый компонент следует edition своего проекта. Новые фичи доступны с любым edition. Самая старая edition — `1.18`; Slint отказывается компилировать при edition старше `1.18` или новее версии компилятора.

Способы задать (в порядке приоритета — заданное при компиляции побеждает project file):

| Способ | Код |
|---|---|
| Project file (JSON, строкой!) | `{ "edition": "1.20" }` |
| `slint!` macro (Rust; project file не читается, иначе warning) | `slint::slint! { #[edition = "1.20"] export component App inherits Window { } }` |
| `build.rs` | `slint_build::CompilerConfiguration::new().with_edition((1, 20))` |
| `slint-interpreter` | `Compiler::set_edition()` |
| CMake (C++) | `slint_target_sources(my_application ui/main.slint EDITION 1.20)` |
| CLI | `slint-viewer --edition 1.20 ui/main.slint` (и `slint-compiler`) |
| SlintPad | `?edition=1.18` в URL; без него — edition собственного релиза |

Без edition ни одно из зависящих от edition изменений не применяется; компилятор сообщает, что edition не задан.

### Изменения edition 1.19

1. **`if`/`for` элементы размеряются как обычные** (fixed #407, #14705). Раньше не-layout родитель (`Rectangle`, `Flickable`) игнорировал детей из `if`/`for` при вычислении min/preferred размера, а wrapped `Text` с собственным `width` измерялся по ширине layout. Миграция: где нужно сохранить размер — явный `width`/`height`; ребёнок, читающий размер родителя (`parent.width`), теперь даёт **binding loop error**. Фиксы цикла: явный размер родителя; `width: parent.width` → `width: 100%` (НЕ внутри layout — там `%` задаёт точный размер); убрать размер с вычитанием padding, который layout уже применяет; в крайнем случае закрепить `x`/`y` (в layout — обернуть ребёнка в `Rectangle` и ставить `x` на нём).
2. **Свойства, задаваемые только states, держат значение по умолчанию** (fixed #8852). Раньше `width`/`height`/`x`/`y`, задаваемые лишь некоторыми states, были `0px`, пока ни один state не активен; теперь — default size/position. Миграция: нужен `0px` — задать вне states (`height: 0px;`). Родитель, следующий за размером из states, образует binding loop (даже если state активен всегда) — фикс: добавить `height: 0px;` или заменить states на `height: open ? self.preferred-height : 0px;`.
3. **Binding loops внутри более длинного loop'а тоже репортятся** (ошибка; раньше warning или только после фикса внешнего loop'а).

### Изменения edition 1.20

- `Card := Rectangle { ... }`, `global Settings := { ... }`, `struct Point := { ... }` — теперь **ошибка** (до этого deprecated warning). Новая форма: `component Card inherits Rectangle { ... }`, `global Settings { ... }`, `struct Point { ... }`.
- Для компонента/global в новой форме меняется поведение:
  - свойство без `in`/`out`/`in-out` — **private** (а не `in-out`); добавить `in-out`, если читается снаружи;
  - дочерний элемент центрируется по каждой оси, где не задан `x`/`y` (раньше — `0px`); задать `x: 0px; y: 0px;` для старого поведения; если не заданы ни `x`, ни `y` — родитель без layout берёт от него min/preferred размер;
  - дочерний элемент читает built-in свойство компонента как `root.border-color` (не `border-color`), своё — как `self.font-size`;
  - некоторые deprecation warnings стали ошибками (например вызов не-`pure` функции в binding);
  - блок `transitions` не поддерживается — использовать `in`/`out` в state.

```slint
global Settings {
    in-out property <bool> dark-mode;
}
component Card inherits Rectangle {
    in-out property <string> title;
    Text {
        x: 0px; y: 0px;
        text: title;
        color: root.border-color;
    }
}
```

Источник: docs/astro/src/content/docs/guide/language/concepts/editions.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/concepts/editions.md

## Файл `.slint`: components, элементы, comments, modules, component libraries

- Файл `.slint` объявляет один или несколько **components**; компонент — дерево элементов. Валидный файл требует, чтобы корень был компонентом. `component MyButton inherits Text {}` — приватный; `export component MyApp inherits Window {}` — экспортируемый. Использование по имени как элемент: `MyButton { text: "hello"; }`.
- Именование элементов: `hello := MyButton { ... }` (`:=` для **элементов внутри компонента** легален; для объявления component/global/struct с `:=` — ошибка с edition 1.20, см. выше).
- Зарезервированные имена (переопределять нельзя): `root` — корневой элемент компонента, `self` — текущий элемент, `parent` — родитель. Имена элементов — валидные identifiers.
- Объявление элемента: `Text {}`; `Text {};` — невалидно (точка с запятой после скобок); перенос `{` на новую строку валиден, но считается плохой практикой (форматтер Slint enforce'ит стиль).
- Comments: `//` однострочный; `/* ... */` многострочный.
- Properties присваиваются как `property-name: value;` (константа или выражение; выражения ре-вычисляются при изменении зависимостей).

### Modules: import/export

По умолчанию всё объявленное в файле приватно. Экспортируй компонент, импортируй где нужно; элементы (экспорт компонента), globals и structs тоже экспортируются/импортируются:

```slint
import { Button } from "./button.slint";
export component App inherits Rectangle { Button { /* ... */ } }
```

Переименование и re-export — в reference (Imports/Exports, [slint-lang-core](slint-lang-core.md)).

### Component libraries (`@library`)

Импорт между проектами без хардкода относительных путей:

```slint
import { MySwitch } from "@mylibrary/switch.slint"; // файл из библиотеки mylibrary
import { MyButton } from "@otherlibrary";           // main-файл библиотеки otherlibrary
```

Для библиотеки без project file тот же префикс адресует её images/fonts: `@image-url("@mylibrary/logo.png")`. Имя библиотеки → путь мапится ключом `library-paths` в project file (`"mylibrary": "third_party/mylibrary"` — каталог или `.slint`; `"otherlibrary": ".../slint-project.json"` — её project file). Если указан project file библиотеки — она сохраняет свои settings (edition, include paths), а через `@otherlibrary` доступен только экспорт её main-файла. Без project file пути задают при компиляции: Rust `build.rs` — `CompilerConfiguration::with_library_paths`; C++ — `slint_target_sources(... LIBRARY_PATHS ...)`; Node `loadFile(..., { libraryPaths })`; Python `load_file(..., library_paths=...)`; CLI `slint-viewer -Lmylibrary=/path`; VS Code — настройка `slint.libraryPaths`; другие редакторы — `-L` для `slint-lsp`.

Источник: docs/astro/src/content/docs/guide/language/coding/file.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/file.md

## Properties: объявление, qualifiers in/out/in-out/private

Свойства есть у всех элементов. Присваивание: выражение с `;` или блок `{ 42px }` (без `;`). Выражение становится **binding** — ре-вычисляется при изменении зависимостей (реактивность). Binding может быть блоком с несколькими statement'ами:

```slint
background: touch-area.is-pressed ? red : blue;
background: {
    if (touch-area.is-pressed) { return red; } else { return blue; }
}
```

Свои свойства: `тип имя;` или с default `property<int> my-second-property: 42;`. Qualifier — интерфейс компонента:

```slint
export component Button {
    in property <string> text;        // задаёт пользователь компонента
    out property <bool> pressed;      // пользователь только читает
    in-out property <bool> checked;   // читают и меняют обе стороны
    private property <bool> has-mouse; // внутреннее
}
```

- Все top-level свойства компонента, кроме `private`, доступны снаружи при использовании компонента как элемента и (для exported component) из business logic через language bindings. **Унаследованные свойства сюда не входят.** Чтобы наружу выставить inherited-свойство или свойство ребёнка — объяви новое свойство и свяжи two-way binding `<=>`; унаследованное свойство нельзя редекларировать с тем же именем — дай новое имя.
- Точные правила — reference Properties/Bindings; список типов — Property Types ([slint-lang-types](slint-lang-types.md)).

Источник: docs/astro/src/content/docs/guide/language/coding/properties.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/properties.md

## Expressions and statements: операторы, let, if/else в callbacks

Выражения объявляют связи между свойствами; при изменении любой зависимости — автоматический пересчёт и присваивание:

```slint
export component Example {
    in-out property<int> my-property;
    width: root.my-property * 20px; // при изменении my-property width обновится
    foo := Rectangle { x: 42px; }
    x: foo.x; // доступ к свойствам элемента: имя_элемента.property
}
```

- Операторы: арифметика, сравнение, логика, конкатенация строк `+`, тернарный `... ? ... : ...`, `!`:

```slint
background: touch.pressed ? #111 : #eee;
border-color: !touch.enabled ? #888 : touch.pressed ? #aaa : #555;
```

Полный список и семантика — reference Operators ([slint-lang-dynamics](slint-lang-dynamics.md)).
- **Statements** — императивный код внутри обработчиков callbacks и functions: присваивания свойствам, локальные переменные `let` (immutable), ветвление `if`/`else`, вызовы callbacks/functions:

```slint
clicked => {
    let delta = 42;
    if (condition) { some-property += delta; } else { root.some-callback(); }
}
```

Источник: docs/astro/src/content/docs/guide/language/coding/expressions-and-statements.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/expressions-and-statements.md

## Functions and callbacks: function, public, pure, => handler, alias

Два способа организовать логику; разница — **кто реализует**. Function целиком в Slint; у callback обработчик может быть задан из business logic (Rust/C++/JS/Python). Callback — когда нативный код должен реагировать, иначе function.

### Functions

```slint
export component Example {
    property <string> my-property: my-function();
    pure function my-function() -> string { return "result"; }
}
```

- По умолчанию private. `public` у функции корневого уровня позволяет вызывать из других компонентов и из business logic:

```slint
export component HasFunction {
    public pure function double(x: int) -> int { return x * 2; }
}
export component CallsFunction {
    property <int> test: my-friend.double(1);
    my-friend := HasFunction {}
}
```

- `pure` — функция без side effects; только такие вызываются из property bindings.

### Callbacks

Компонент объявляет callback, чтобы сообщать наружу об изменениях состояния. Обработчик — стрелкой `=>`:

```slint
export component Example inherits Rectangle {
    callback hello;                    // объявление
    area := TouchArea {
        clicked => { root.hello() }    // handler + emit
    }
}
```

- С параметрами и возвращаемым значением; параметры именованные в handler'е:

```slint
callback hello(int, int) -> int;
hello(aa, bb) => { aa + bb }
```

- Форвардинг одного callback в другой — alias через two-way binding синтаксис:

```slint
callback clicked <=> area.clicked;
area := TouchArea {}
```

Видимость, name resolution, named arguments, change callbacks — в reference (Functions/Callbacks, [slint-lang-dynamics](slint-lang-dynamics.md)).

Источник: docs/astro/src/content/docs/guide/language/coding/functions-and-callbacks.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/functions-and-callbacks.md

## Globals: глобальные синглтоны (global Name, export global)

`global Name { ... }` делает свойства и callbacks доступными по всему проекту: `Name.property`. Пример — палитра:

```slint
global Palette {
    in-out property<color> primary: blue;
    in-out property<color> secondary: green;
}
export component Example inherits Rectangle {
    background: Palette.primary;
    border-color: Palette.secondary;
}
```

- Экспортируй global (`export global Logic { ... }`), чтобы он был виден из других файлов и из business logic. Важно: **ре-экспортируй global из того же файла, что экспортирует main-компонент приложения** — иначе Rust-биндинги его не сгенерируют.
- Доступ из Rust (см. [slint-rust-api](slint-rust-api.md)):

```rust
let app = App::new();
app.global::<Logic>().on_magic_operation(|value| value * 2);
app.global::<Logic>().set_the_value(42);
```

- Ре-экспозиция свойств global на компоненте — через two-way bindings (reference Globals).
- **Note:** global singletons НЕ разделяются между отдельными окнами; инициализируй callbacks/properties каждого созданного инстанса.

Источник: docs/astro/src/content/docs/guide/language/coding/globals.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/globals.md

## Name resolution: scope и shadowing

Имя без префикса элемента ищется: сначала на текущем элементе, затем на родителе, и так до root компонента. Квалифицированное имя (`self.`, `parent.`, `root.`, `element.`) ищет только в этом элементе. Отсюда shadowing функций из предков:

```slint
export component Example {
    property <int> secret_number: my-function();      // = 1 (функция компонента)
    public pure function my-function() -> int { return 1; }
    VerticalLayout {
        public pure function my-function() -> int { return 2; }
        Text {
            text: "..." + my-function();  // = 3
            public pure function my-function() -> int { return 3; }
        }
        Text { text: "..." + my-function(); } // = 2
    }
}
```

Точные правила — reference Name Resolution ([slint-lang-dynamics](slint-lang-dynamics.md)).

Источник: docs/astro/src/content/docs/guide/language/coding/name-resolution.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/name-resolution.md

## for / if: repetition and data models

`for ... in ...` создаёт элемент по одному на запись модели:

```slint
for my-color[index] in [ #e11, #1a2, #23d ]: Rectangle {
    height: 100px;
    width: 60px;
    x: self.width * index;
    background: my-color;
}
```

- Модель — целое число (повтор N раз), array literal или model из business logic. Так строятся списки и таблицы: данные в модели, UI объявляет вид одной записи:

```slint
in property <[{foo: string, col: color}]> model: [
    {foo: "abc", col: #f00 }, {foo: "def", col: #00f },
];
VerticalLayout {
    for data in root.model: my-repeated-text := Text { color: data.col; text: data.foo; }
}
```

- `if` инстанцирует элемент, пока условие истинно:

```slint
if area.pressed : foo := Rectangle { background: blue; }
if !area.pressed : Rectangle { background: red; }
```

- Точный синтаксис — reference Repetition and Conditional Elements; операции над массивами (`length`, indexing, `push`, `insert`, `remove`) — Arrays and Models ([slint-lang-types](slint-lang-types.md), [slint-rust-api](slint-rust-api.md)).

Источник: docs/astro/src/content/docs/guide/language/coding/repetition-and-data-models.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/repetition-and-data-models.md

## struct / enum: моделирование данных

```slint
export struct Player {
    name: string,
    score: int,
}
export component Example {
    in-out property<Player> player: { name: "Foo", score: 100 };
}
```

- Поля могут иметь default values; для разовых форм допустим анонимный struct-тип `{name: string, score: int}`.
- Enum:

```slint
export enum CardSuit { clubs, diamonds, hearts, spade }
export component Example {
    in-out property<CardSuit> card: spade;                 // имя enum опускается, если тип известен
    out property<bool> is-clubs: card == CardSuit.clubs;   // значение: CardSuit.clubs
}
```

- Оба типа экспортируются и используются из business logic как обычные типы ([slint-lang-types](slint-lang-types.md)).

Источник: docs/astro/src/content/docs/guide/language/coding/structs-and-enums.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/structs-and-enums.md

## Positioning and Layouts: x/y/width/height, constraints, stretch, VerticalLayout/HorizontalLayout/GridLayout

Все visual elements показываются в окне. `x`, `y` — координаты относительно родителя; абсолютная позиция = сумма позиций по цепочке родителей. `width`/`height` — размер. Два способа размещения: **explicit** (`x`/`y`/`width`/`height`, для статичных сцен с малым числом элементов) и **layouts** (для сложных, масштабируемых UI; выражают геометрические отношения).

### Explicit placement и единицы

```slint
export component Example inherits Window {
    width: 200px; height: 200px;
    Rectangle {
        x: 100px; y: 70px;
        width: parent.width - self.x;   // binding: тянется к углу окна
        height: parent.height - self.y;
        background: blue;
        Rectangle { x: 10px; y: 5px; width: 50px; height: 30px; background: green; }
    }
}
```

Единицы длины — обязательны при явном значении:

| Единица | Смысл |
|---|---|
| `px` | logical pixels; масштабируются с device pixel ratio (рекомендуется) |
| `phx` | physical pixels |
| `%` | относительный размер: `width: 50%` == `parent.width * 50%`; root-компоненты без `Window` игнорируют `%` в width/height |

Defaults:
- `x`/`y` по умолчанию **центрируют** элемент в родителе.
- `width`/`height` по умолчанию зависят от типа: контентные (`Image`, `Text`, большинство widgets) — по контенту; элементы без контента **заполняют родителя**: `Rectangle`, `TouchArea`, `FocusScope`, `Flickable`, `SwipeGestureHandler`, `ScaleRotateGestureHandler`; layouts тоже заполняют родителя независимо от своего preferred; остальные (включая кастомные без inherits) — preferred size.

### Preferred size и constraints

- `preferred-width`/`preferred-height` (и `min-width`, `min-height`, `max-width`, `max-height`) — constraints элемента.
- Не заданный явно preferred вычисляется **от детей к родителю**: берётся больший preferred среди детей, у которых не заданы `x` и `y` (min/max — так же), если не переопределён. Ребёнок из `if`/`for` не учитывается, **кроме edition 1.19+**. Исключение: `Flickable`/`ScrollView` берут content size только от layout-ребёнка (статичного или repeated) и ни от чего больше.
- `preferred-width: 100%; preferred-height: 100%;` — special case: по умолчанию быть размером родителя.
- Элемент с заданными `width` и `height` имеет **фиксированный размер** в layout.
- Если `x`/`y` элемента не заданы, его constraints автоматически применяются и к родителю.
- Распределение лишнего места — stretch факторы `horizontal-stretch`/`vertical-stretch` (float): `0` — не растягивается; `1` у всех — делят поровну.

### Layout elements

| Layout | Дети | Ключевые свойства |
|---|---|---|
| `VerticalLayout` / `HorizontalLayout` | колонка/строка | `alignment`, `spacing`, `padding`, `cross-axis-alignment` |
| `GridLayout` | сетка | `spacing`, `padding`; у детей `row`, `col`, `rowspan`, `colspan`, sub-element `Row` |

Общие свойства всех layouts: `spacing` (между детьми), `padding` (внутри layout) + `padding-left`/`padding-right`/`padding-top`/`padding-bottom`. Layouts можно вкладывать.

По умолчанию VerticalLayout/HorizontalLayout растягиваются на всё пространство. `alignment: start` отключает растяжение — дети держат min/preferred:

```slint
HorizontalLayout {
    alignment: start;
    Rectangle { background: blue; min-width: 20px; }
    Rectangle { background: yellow; min-width: 30px; }
}
```

### Alignment

- Вдоль оси layout: элемент размеряется по `width`/`height`, иначе preferred (зажатый в min/max); preferred берётся из `preferred-*`, внутреннего layout или контента (например текста `Text`).
- Значения `alignment` (enum `LayoutAlignment`): `stretch` (default), `start`, `end`, `center`, `space-between`, `space-around`. Расти дальше preferred элементы могут **только** при `stretch`.
- Поперёк оси элементы по умолчанию тянутся на весь layout; меняется layout'ом `cross-axis-alignment` или элементом `cross-axis-self-alignment`.

### Stretch algorithm (при alignment: stretch)

1. Старт — preferred size, зажатый в min/max.
2. Лишнее место делится **пропорционально stretch factor**; размер не превысит max.
3. Нехватка места — сжатие пропорционально stretch factor, но не ниже min. `min-height: 0px` позволяет сжаться ниже preferred, но не меняет дележ лишнего места.
4. min > max — побеждает min.
5. Default stretch factor: 0 у элементов с контентным размером, 1 у заполняющих родителя. Фактор элемента — **минимальный** среди его собственного и факторов детей, от которых он берёт размер; переопределяется явным `horizontal-stretch`/`vertical-stretch`.
6. Фактор 0: держит preferred, если только все остальные тоже 0 или достигли max/min.

Примеры: все с фактором 1 — делят поровну; больший `min-width` получает больше места ещё до растяжения; `horizontal-stretch: 2` растёт вдвое быстрее соседа; при `max-width` у одного и `horizontal-stretch: 0` у остальных — растут остальные, достигший max не растёт.

### `for` и `if` внутри layouts

`HorizontalLayout`/`VerticalLayout` принимают `for` (элемент на каждую запись модели) и `if` (добавить/убрать элемент из layout):

```slint
HorizontalLayout {
    Rectangle { background: green; }
    for t in [ "Hello", "World", "!" ] : Text { text: t; }
    if root.show-details : Rectangle { background: orange; }
    Rectangle { background: blue; }
}
```

**Важно:** свойство `visible` НЕ убирает место — невидимый элемент продолжает занимать место и spacing вокруг.

### GridLayout

Каждому ребёнку добавляются `row`, `col`, `rowspan`, `colspan`; позиция — через sub-element `Row` или явно `row`/`col` (можно менять в runtime; `for`/`if` поддерживаются):

```slint
GridLayout {
    spacing: 5px;
    Row { Rectangle { background: red; } Rectangle { background: blue; } }
    Row { Rectangle { background: yellow; } Rectangle { background: green; } }
}
// вариант без Row: Rectangle { col: 2; row: 0; }
```

### Container Components (`@children`)

Плейсхолдер `@children` управляет, куда компонент помещает child-элементы места использования (см. reference Container Components, [slint-lang-core](slint-lang-core.md)).

Источник: docs/astro/src/content/docs/guide/language/coding/positioning-and-layouts.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/positioning-and-layouts.md

## States and transitions: states [], in/out анимации

Когда несколько свойств должны меняться вместе — объявляй `states` вместо условий в каждом binding. Синтаксис: `states [ имя when условие: { присваивания свойств любых элементов } ]`. Первое имя — одновременно флаг-свойство, по которому можно писать `active = !active;`:

```slint
property <bool> active: true;
states [
    active when active && !ta.has-hover: {
        label.text: "Active";
        root.background: blue;
    }
    active-hover when active && ta.has-hover: {
        label.text: "Active\nHover";
        root.background: green;
    }
    inactive when !active: {
        label.text: "Inactive";
        root.background: gray;
    }
]
```

- Пока ни один state не активен, свойство держит значение, которое имело бы без states: для `width`/`height`/`x`/`y` это default size/position (заполнить родителя / по контенту). **Edition < 1.19:** было `0px`.
- **Transitions** привязывают анимации к входу/выходу из state: `in` — при входе, `out` — при выходе, `in-out` — в обоих; можно анимировать всё сразу через `animate *`:

```slint
states [
    disabled when !root.is-enabled : {
        background: gray;
        out { animate * { duration: 800ms; } }
    }
]
```

- Блок `transitions` не поддерживается с edition 1.20 — использовать `in`/`out` в state. Полный синтаксис — reference States and Transitions ([slint-lang-dynamics](slint-lang-dynamics.md)).

Источник: docs/astro/src/content/docs/guide/language/coding/states.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/states.md

## Animations: animate keyword, параметры

`animate` на свойстве: **каждое** изменение свойства проигрывает анимацию — из binding, state или business logic:

```slint
export component Example inherits Window {
    background: area.pressed ? blue : red;
    animate background { duration: 250ms; }
    area := TouchArea {}
}
```

Несколько свойств одной анимацией и параметры: `delay`, `duration`, `iteration-count`, `easing`, `direction`, `enabled`:

```slint
animate x, y { duration: 100ms; easing: ease-out-bounce; }
```

Все параметры и список easing-кривых — reference Animations ([slint-lang-dynamics](slint-lang-dynamics.md)).

Источник: docs/astro/src/content/docs/guide/language/coding/animation.mdx — https://docs.slint.dev/latest/docs/slint/guide/language/coding/animation.md

## Туториал: Memory Game (Rust-ветка)

Игра: сетка 16 плиток, 8 иконок (у каждой плитки есть пара), клик открывает иконку; две открытые разные — закрываются обратно через паузу, совпавшие — остаются (`solved`). Философия: UI в Slint, правила игры в Rust.

### Шаг 1. Getting started (шаблон проекта)

Старт — из шаблона https://github.com/slint-ui/slint-rust-template (настройка сборки — [slint-rust-setup](slint-rust-setup.md)). Структура: `src/main.rs`, `ui/app-window.slint`. Инструменты: rust-analyzer + интеграции Slint для редакторов.

```rust
// src/main.rs
slint::include_modules!();
fn main() -> Result<(), slint::PlatformError> {
    let main_window = MainWindow::new()?;
    main_window.run()
}
// ui/app-window.slint:
// export component MainWindow inherits Window { Text { text: "hello world"; color: green; } }
```

Запуск: `cargo run`. Компонент `MainWindow` обязан быть `export` — иначе Rust-код его не увидит.

### Шаг 2. MemoryTile: первая плитка

```slint
component MemoryTile inherits Rectangle {
    width: 64px;
    height: 64px;
    background: #3960D5;
    Image {
        source: @image-url("icons/bus.png"); // путь относительно .slint-файла
        width: parent.width;
        height: parent.height;
    }
}
export component MainWindow inherits Window { MemoryTile {} }
```

Учит: длины с единицами (`px`) — компилятор ловит смешение единиц; макрос `@image-url()`; иконки кладутся в `ui/icons/` (архив https://slint.dev/blog/memory-game-tutorial/icons.zip).

### Шаг 3. Polishing the tile: шторы, z-order, TouchArea, animate

- **Z-order неявный**: каждый следующий элемент рисуется поверх предыдущих — `Image`, затем два `Rectangle`-«шторы» поверх.
- `TouchArea` — прозрачная область ввода; прокидывает клик наверх: `TouchArea { clicked => { root.clicked(); } }`.
- Свойства плитки: `callback clicked; in property <bool> open_curtain; in property <bool> solved; in property <image> icon;` (жёсткод иконки заменён на свойство `icon` — расширяемость).
- Шторы — binding'и от `open_curtain` + `animate`; `root` = корень компонента (`MemoryTile`), `self` = текущий элемент:

```slint
background: solved ? #34CE57 : #3960D5;   // пара найдена — зелёный
animate background { duration: 800ms; }
// Left curtain
Rectangle {
    background: #193076; x: 0px; height: parent.height;
    width: open_curtain ? 0px : (parent.width / 2);
    animate width { duration: 250ms; easing: ease-in; }
}
// Right curtain: то же + x: open_curtain ? parent.width : (parent.width / 2);
//               и animate x { duration: 250ms; easing: ease-in; }
```

### Шаг 4. From one to multiple tiles: struct + for-сетка

Данные плитки — struct, доска — свойство-модель, плитки — `for`:

```slint
struct TileData {
    image: image,
    image_visible: bool,
    solved: bool,
}
export component MainWindow inherits Window {
    width: 326px; height: 326px;
    in property <[TileData]> memory_tiles: [
        { image: @image-url("icons/at.png") }, /* ... всего 8 */
    ];
    for tile[i] in memory_tiles : MemoryTile {
        x: mod(i, 4) * 74px;      // колонка
        y: floor(i / 4) * 74px;   // строка
        width: 64px; height: 64px;
        icon: tile.image;
        open_curtain: tile.image_visible || tile.solved;
        solved: tile.solved;
        clicked => { tile.image_visible = !tile.image_visible; } // мутация записи модели
    }
}
```

Учит: `for tile[i] in model` — `tile` (данные) и `i` (индекс); позиция сетки через `mod`/`floor`; запись в модель из `.slint` — модель реактивно обновляет UI.

### Шаг 5. Creating the tiles: дублирование и shuffle из Rust

`cargo add rand@0.10`. Модель, сгенерированная из array literal, — статичная (`Rc<dyn slint::Model>`); чтобы менять — переложить в `VecModel`:

```rust
use slint::Model;
let main_window = MainWindow::new().unwrap();
let mut tiles: Vec<TileData> = main_window.get_memory_tiles().iter().collect();
tiles.extend(tiles.clone());                       // пары
use rand::seq::SliceRandom;
let mut rng = rand::rng();
tiles.shuffle(&mut rng);
let tiles_model = std::rc::Rc::new(slint::VecModel::from(tiles));
main_window.set_memory_tiles(tiles_model.clone().into()); // заменяем модель
main_window.run().unwrap();
```

Каждому top-level свойству Slint генерирует getter/setter (`get_memory_tiles`/`set_memory_tiles`); array-свойство — `Rc<dyn slint::Model>`; `VecModel` реализует `Model` и позволяет изменения (см. [slint-rust-api](slint-rust-api.md)).

### Шаг 6. Game logic: callback в Slint, Weak + Timer в Rust

Slint-сторона: в `MainWindow` добавлены `callback check_if_pair_solved();` и `in property <bool> disable_tiles;` (блокирует клики на время показа несовпавшей пары); в `for`-итерации:

```slint
clicked => {
    if (!root.disable_tiles) {
        tile.image_visible = true;
        root.check_if_pair_solved();
    }
}
```

Rust-сторона (перед `main_window.run().unwrap();`) — `on_check_if_pair_solved`: фильтр открытых нерешённых плиток; совпали (`t1 == t2`) — `solved = true` через `set_row_data`; не совпали — `set_disable_tiles(true)` и `slint::Timer::single_shot(Duration::from_secs(1), ...)` закрывает обе:

```rust
let main_window_weak = main_window.as_weak();
main_window.on_check_if_pair_solved(move || {
    let mut flipped_tiles =
        tiles_model.iter().enumerate().filter(|(_, tile)| tile.image_visible && !tile.solved);
    if let (Some((t1_idx, mut t1)), Some((t2_idx, mut t2))) =
        (flipped_tiles.next(), flipped_tiles.next())
    {
        if t1 == t2 {
            t1.solved = true;
            tiles_model.set_row_data(t1_idx, t1);
            t2.solved = true;
            tiles_model.set_row_data(t2_idx, t2);
        } else {
            let main_window = main_window_weak.unwrap();
            main_window.set_disable_tiles(true);
            let tiles_model = tiles_model.clone();
            slint::Timer::single_shot(std::time::Duration::from_secs(1), move || {
                main_window.set_disable_tiles(false);
                t1.image_visible = false;
                tiles_model.set_row_data(t1_idx, t1);
                t2.image_visible = false;
                tiles_model.set_row_data(t2_idx, t2);
            });
        }
    }
});
```

Ключевые приёмы: **Weak-указатель** (`as_weak()`) обязателен — strong-захват `main_window` в обработчике создал бы циклическое владение и утечку; сравнение struct'ов `t1 == t2`; точечное обновление модели — `set_row_data(idx, value)` (уведомляет UI).

### Шаг 7. Running in a browser (WASM, только Rust)

`wasm-pack` + `wasm-bindgen`; нативное приложение — primary target, WASM — вторичный.

```toml
[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen = { version = "0.2" }
getrandom = { version = "0.4", features = ["wasm_js"] } # RNG на wasm32

[lib]
path = "src/main.rs"
crate-type = ["cdylib"] # wasm-pack требует cdylib
```

В `main.rs`: `#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))] pub fn main() { ... }`. Сборка `wasm-pack build --release --target web` → `pkg/`; в `index.html` обязателен `<canvas id="canvas">` (id требует рантайм Slint) и импорт сгенерированного `.js`. ES-модули не грузятся с `file://` — раздавать через веб-сервер (`python3 -m http.server`, затем http://localhost:8000).

### Шаги 8–9. Conclusion и ideas for the reader

Дальше в Slint: layouts, widgets, styling. Идеи доработки: `border-radius` у `Rectangle` (скруглить плитки); общий фон-рубашка плитки через ещё один `Image` + `clip` у `Rectangle`, чтобы изображение обрезалось при открывании шторы. Референсы: examples/todo, examples/memory (полированная версия этого туториала).

### Прочие языковые ветки (для полноты)

C++: `MainWindow::create()`, модель `std::shared_ptr<slint::VectorModel<TileData>>`, weak — `slint::ComponentWeakHandle`, таймер `slint::Timer::single_shot(std::chrono::seconds(1), ...)`, CMake `slint_target_sources(target file.slint)`. NodeJS: `slint.loadFile(url)` + `new ui.MainWindow()`, `slint.ArrayModel`, `setTimeout`. Python: наследник `slint.loader.ui.app_window.MainWindow`, `@slint.callback`, `slint.ListModel`, `slint.Timer.single_shot`.

Источник: docs/astro/src/content/docs/tutorial/ (quickstart.mdx, getting_started.mdx, memory_tile.mdx, polishing_the_tile.mdx, from_one_to_multiple_tiles.mdx, creating_the_tiles.mdx, game_logic.mdx, running_in_a_browser.mdx, conclusion.md, ideas_for_the_reader.mdx) — https://docs.slint.dev/latest/docs/slint/tutorial/getting_started.md и соседние страницы; код: docs/astro/src/content/code/ (Cargo.toml, main_initial.rs, main_memory_tile.rs, main_polishing_the_tile.rs, main_multiple_tiles.rs, main_tiles_from_rust.rs, main_game_logic_in_rust.rs, memory.slint, memory_tile.slint, memory_tiles_from_cpp.slint, memory_game_logic.slint, app-window.slint, main_*.cpp/.js/.py, CMakeLists.txt, package.json)

## Источники

Все пути — относительно корня репозитория; URL вида https://docs.slint.dev/latest/docs/slint/<путь-без-расширения>.md

- Concepts (docs/astro/src/content/docs/guide/language/concepts/): slint-language.mdx, reactivity.mdx, reactivity-vs-react.mdx, editions.mdx
- Coding (docs/astro/src/content/docs/guide/language/coding/): animation.mdx, expressions-and-statements.mdx, file.mdx, functions-and-callbacks.mdx, globals.mdx, name-resolution.mdx, positioning-and-layouts.mdx, properties.mdx, repetition-and-data-models.mdx, states.mdx, structs-and-enums.mdx
- Tutorial (docs/astro/src/content/docs/tutorial/): quickstart.mdx, getting_started.mdx, memory_tile.mdx, creating_the_tiles.mdx, from_one_to_multiple_tiles.mdx, game_logic.mdx, polishing_the_tile.mdx, running_in_a_browser.mdx, conclusion.md, ideas_for_the_reader.mdx
- Код (docs/astro/src/content/code/): Cargo.toml, CMakeLists.txt, package.json; Rust — main_initial.rs, main_memory_tile.rs, main_polishing_the_tile.rs, main_multiple_tiles.rs, main_tiles_from_rust.rs, main_game_logic_in_rust.rs; Slint — app-window.slint, memory.slint, memory_tile.slint, memory_tiles_from_cpp.slint, memory_game_logic.slint; C++ — main_initial.cpp, main_tiles_from_cpp.cpp, main_game_logic.cpp; NodeJS — main_initial.js, main_tiles_from_js.js, main_game_logic.js; Python — main_initial.py, main_tiles_from_python.py, main_game_logic.py
