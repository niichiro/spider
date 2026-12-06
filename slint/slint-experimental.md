---
name: slint-experimental
description: Справочник по экспериментальным фичам Slint 1.20-dev — включение, точные имена флагов, interface/implement, named-slots, match, closures (any/all/index-of), @shadowable, @testable, ComponentContainer, MouseCursor.custom, library modules.
metadata:
  type: reference
---

Что здесь: полный список экспериментальных фич (все experimental, могут измениться в любой момент) с точными именами для включения, синтаксисом, ограничениями и примерами.
Когда читать: нужен `interface`/`implement`, несколько точек вставки контента (`slot`/`<<`), `match`-элемент, предикаты по массивам, кастомный курсор, `ComponentContainer` из Rust, `@shadowable`/`@testable` или кросс-крейтовые Slint-библиотеки. Всё нестабильно — для продакшена применять осознанно.

## Включение экспериментальных фич

Фичи opt-in, включаются по одной по имени (kebab-case):

| Способ | Как |
|---|---|
| Project file (на весь проект) | `"experimental-features": ["interfaces", "match"]` |
| Env-переменная (без project file или поверх него) | `SLINT_ENABLE_EXPERIMENTAL_FEATURES=interfaces,match` (через запятую) |
| SlintPad | `?EXPERIMENTAL=interfaces,match` в URL |
| Редакторы | workspace-опция `experimental` — массив имён фич |
| C++ API | отдельно: флаг CMake `-DSLINT_FEATURE_EXPERIMENTAL=ON` (только при сборке Slint из исходников) |

Неизвестное имя — ошибка компилятора. `slint-compiler`, `slint-viewer` и interpreter API выводят включённые фичи в informational message. `slint-viewer` читает env-переменную; `slint-lsp` — при старте. Сгенерированные Rust-конструкторы `new_with_existing_window()` и `new_with_context()` требуют фичу `new-with-existing-window`.

```bash
SLINT_ENABLE_EXPERIMENTAL_FEATURES=interfaces,match cargo build
```

Источник: docs/astro/src/content/docs/guide/experimental/overview.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/overview.md

### Полный список фич (internal/compiler/experimental_features.rs)

Enum `ExperimentalFeature`, сериализация kebab-case; включается через `SLINT_ENABLE_EXPERIMENTAL_FEATURES` или `experimental-features` project file.

| Имя фичи | Что включает |
|---|---|
| `interfaces` | `interface` и `implement`, и `std-widget-interfaces.slint` |
| `shadowable` | `@shadowable` |
| `closures` | Closures и функции массивов, принимающие их: `any`, `index-of` и др. |
| `named-slots` | Named slots и slot forwarding |
| `match` | `match`-элементы |
| `custom-mouse-cursor` | `MouseCursor.custom` |
| `component-container` | `ComponentContainer` и `component-factory` |
| `new-with-existing-window` | Сгенерированные Rust-конструкторы `new_with_existing_window` и `new_with_context` |
| `testable` | `@testable` |
| `internal-types` | Внутренние builtin-типы, напр. namespace `SlintInternal` — предпросмотр исходников builtin-стилей (внутренняя фича) |

Источник: internal/compiler/experimental_features.rs — https://github.com/slint-ui/slint/blob/master/internal/compiler/experimental_features.rs

## Array Search Functions (фича `closures`)

Функции `index-of`, `any`, `all`, `find-index` над массивами. «Нет совпадения» — `-1` или `false`; когда появятся optional-типы, `index-of`/`find-index` должны будут возвращать optional index. Tracking issue: slint-ui/slint#12777.

- `array.index-of(value)` — индекс первого элемента, равного `value`, иначе `-1`.
- Предикат: `(name) => condition`; `name` связывается с элементом, тип выводится из типа элемента массива, виден только внутри `condition`; `condition` должен быть `bool`.
- `array.any(...)` — `true`, если условие верно хотя бы для одного элемента; пустой массив → `false`.
- `array.all(...)` — `true`, если для всех; пустой массив → `true`.
- `array.find-index(...)` — индекс первого подходящего элемента, иначе `-1`; пустой массив → `-1`.
- Для поиска по равенству prefer `index-of(value)` вместо `find-index((name) => name == value)`.

```slint
export component Example {
    in-out property<[string]> names: ["Aardvark", "Beaver"];
    out property <int> beaver-index: names.index-of("Beaver"); // 1

    in-out property<[int]> list-of-int: [1, 2, 3];
    out property <bool> contains-two: list-of-int.any((value) => value == 2);        // true
    out property <bool> all-positive: list-of-int.all((value) => value > 0);         // true
    out property <int> index-of-first-even: list-of-int.find-index((value) => mod(value, 2) == 0); // 1
}
```

Ограничения: предикаты — единственная форма closure в языке, принимаются только как аргумент `any`/`all`/`find-index`; только inline в вызове — нельзя сохранить в свойство, передать в функцию/callback, вызвать напрямую или взять из локальной переменной.

Источник: docs/astro/src/content/docs/guide/experimental/array-predicates.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/array-predicates.md

## ComponentContainer (фича `component-container`)

Встроенный элемент `ComponentContainer` встраивает компонент, выбранный в рантайме: он приходит из Rust как `slint::ComponentFactory` и биндится к свойству `component-factory`. Для динамической загрузки `.slint` через interpreter или подключения компонентов по состоянию приложения. Только из Rust. Tracking issue: slint-ui/slint#2390.

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `component-factory` | `component-factory` | — | Фабрика встроенного компонента; смена свойства заменяет компонент |
| `has-component` | `bool` | `false` | out: `true`, пока компонент встроен; удобно для placeholder |
| `width`, `height` | `length` | — | Компонент ставится в `(0, 0)`; его size constraints входят в layout info контейнера |

```slint
export component MainWindow inherits Window {
    in property <component-factory> plugin <=> container.component-factory;
    VerticalLayout {
        Text { text: container.has-component ? "Plugin loaded" : "No plugin"; }
        container := ComponentContainer { width: 300px; height: 200px; }
    }
}
```

```rust
use slint::ComponentFactory;
use slint_interpreter::Compiler;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let main_window = MainWindow::new()?;
    let factory = ComponentFactory::new(|ctx| {
        let compiler = Compiler::new();
        let result = pollster::block_on(compiler.build_from_source(
            r#"export component Plugin inherits Rectangle {
                   background: #3070ff;
                   Text { text: "Hello from plugin"; color: white; }
               }"#.into(),
            Default::default(),
        ));
        result.component("Plugin")?.create_embedded(ctx).ok()
    });
    main_window.set_plugin(factory);
    main_window.run()
}
```

Замыкание в `ComponentFactory::new` получает `FactoryContext`, передаваемый в `create_embedded`; встроенный экземпляр пересоздаётся при необходимости контейнера. Статически скомпилированные компоненты тоже можно: `ComponentHandle::new()` внутри замыкания, вернуть handle — без interpreter.

Источник: docs/astro/src/content/docs/guide/experimental/component-container.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/component-container.md

## Custom Mouse Cursor (фича `custom-mouse-cursor`)

Свойство `mouse-cursor` принимает кастомный курсор: `MouseCursor.custom(image, hotspot-x, hotspot-y)`. Hotspot — точка изображения (пиксели от левого верхнего угла), совмещаемая с позицией указателя; клампится в границы изображения. `MouseCursor.custom()` — stand-in для enum variant с данными; когда такие варианты появятся в языке, `custom` должен стать одним из них.

```slint
TouchArea {
    mouse-cursor: MouseCursor.custom(@image-url("cursor.png"), 0, 0);
}
```

Источник: docs/astro/src/content/docs/guide/experimental/custom-mouse-cursor.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/custom-mouse-cursor.md

## Interface и implement (фича `interfaces`)

`interface` описывает контракт: перечисляет properties, callbacks, functions, которые реализующий компонент обязан предоставить; код можно писать против интерфейса, не зная конкретный тип. Tracking issue: slint-ui/slint#1870.

```slint
interface TextInterface {
    in-out property <string> text;
    public pure function length(text: string) -> int;
}
```

Тело interface может содержать: properties с видимостью `in`/`out`/`in-out` (без значений по умолчанию); callbacks с любой сигнатурой, кроме `init`; объявления функций без тела (обязаны быть `public`, могут быть `pure`). НЕ может: bindings, дочерние элементы, layouts, `states`, two-way bindings, `animate`-блоки, private properties. Экспорт: `export interface`.

Наследование — `inherits` только от другого интерфейса; контракт включает членов базы; переобъявление члена базы — ошибка, а если член базы `@shadowable` — warning:

```slint
interface Named { in-out property <string> name; }
interface Greeter inherits Named { callback greet(); }
```

Реализация: `implement I <=> self;` в теле компонента. Компонент обязан объявить или унаследовать каждый член интерфейса с совпадающими типом, видимостью и purity; иначе — ошибка.

- Цель `implement` — только `self` или id дочернего элемента (делегирование); statement разрешён только непосредственно в root-элементе компонента. Цели `root` и `parent` невалидны (implement root-only, там `root` == `self`).
- Член с `@shadowable` в интерфейсе должен быть `@shadowable` и в компоненте (`interface Scrollable { @shadowable in-out property <length> content-width; }` → компонент тоже `@shadowable in-out property <length> content-width;`); член с `@deprecated` в интерфейсе — warning, если член компонента не `@deprecated` (текст может отличаться). Компонент может добавлять атрибуты сверх интерфейса; если член унаследован от базы без атрибута — добавить в базу либо делегировать ребёнку.
- `implement` сочетается с `inherits`; несколько интерфейсов — по одному `implement` на каждый; одинаковые имена членов в разных `implement` — ошибка.

```slint
export component MyText {
    implement TextInterface <=> self;
    in-out property <string> text <=> input.text;
    input := TextInput { text: "Hello"; }
    public pure function length(text: string) -> int {
        return text.character-count;
    }
}
```

Делегирование: `implement I <=> child-id;` выставляет интерфейс ребёнка наружу родителя — потребители родителя видят те же properties/callbacks/functions. Ребёнок должен сам удовлетворять интерфейсу (напрямую или через собственное делегирование). Члены родителя берут атрибуты `@shadowable`/`@deprecated` интерфейса независимо от того, что объявил ребёнок: `component Container { implement TextInterface <=> inner; inner := MyText { } }`.

В полном примере из документации `CounterButton` с тем же API (`value`, `increment`), что у интерфейса `Counter`, вообще не объявляет `implement` — совпадения API достаточно; `App` делает `implement Counter <=> button;` и получает `value` и `increment` от `button`.

Источник: docs/astro/src/content/docs/guide/experimental/interface.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/interface.md

## Library Modules (экспериментально; cargo-фичи, не SLINT_ENABLE_EXPERIMENTAL_FEATURES)

Slint library module: один Rust-крейт публикует набор `.slint`-компонентов, другой импортирует через зависимости Cargo: `import { Foo } from "@libname";` — метаданные сборки Cargo говорят компилятору, где исходник библиотеки. Tracking issue: slint-ui/slint#154. Требуемые cargo-фичи (НЕ имена экспериментальных фич компилятора): публикующая сторона — `experimental-module-builds` у `slint-build` (включает `i-slint-compiler/experimental-library-module`); потребляющая — `experimental-library-module` у компилятора Slint.

Публикация: `.slint` entry point компилируется в `build.rs` с пометкой «библиотека»; Cargo эмитит `DEP_*` env-переменные для downstream. В `Cargo.toml` обязателен `links = "mywidgets"` для пересылки метаданных.

```rust
// build.rs of the publishing crate
fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .as_library("mywidgets");
    slint_build::compile_with_config("ui/lib.slint", config).unwrap();
}
```

```toml
[package]
name = "mywidgets"
links = "mywidgets"
```

Потребление — импорт с префиксом `@`; настройка build.rs на стороне потребителя не нужна (компилятор находит библиотеку через `DEP_MYWIDGETS_SLINT_LIBRARY_*`):

```slint
import { FancyButton } from "@mywidgets";

export component App inherits Window {
    FancyButton { text: "Click me"; }
}
```

Env-переменные, эмитируемые `as_library("name")` (Cargo отдаёт зависимым как `DEP_NAME_*`):

| Переменная | Смысл |
|---|---|
| `SLINT_LIBRARY_NAME` | Имя библиотеки для импорта `@name` |
| `SLINT_LIBRARY_SOURCE` | Абсолютный путь к entry `.slint` файлу библиотеки |
| `SLINT_LIBRARY_PACKAGE` | Имя пакета публикующего крейта |
| `SLINT_LIBRARY_MODULE` | Опциональный Rust module path, где живёт сгенерированный код |

Локальные ad-hoc библиотеки без переноса между крейтами регистрируются напрямую через `slint_build::CompilerConfiguration::with_library_paths` — API стабилен, экспериментальная фича не нужна.

Источник: docs/astro/src/content/docs/guide/experimental/library-modules.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/library-modules.md

## Match Elements (фича `match`)

`match`-элемент условно рендерит элементы из набора кейсов по значению выражения (subject) — читаемая альтернатива цепочке `if`. Tracking issue: slint-ui/slint#1307.

```slint
match <match-subject> {
    <case-value>: ElementType { /* ... */ }
    <case-value>: ElementType { /* ... */ }
    *: ElementType { /* ... */ }   // optional wildcard, always last
}
```

Каждый `<case-value>` — литерал, сравниваемый с subject; при равенстве рендерится элемент кейса; wildcard `*` — когда ни один явный кейс не совпал.

```slint
export component StatusIndicator {
    in property <int> status: 0;
    match status {
       -1: Rectangle { background: red; }
        0: Rectangle { background: green; }
        1: Rectangle { background: yellow; }
        *: Rectangle { background: gray; }
    }
}
```

По типам subject: `bool` — `true`/`false` покрывают всё, wildcard не нужен; enum — имя варианта без квалификации именем enum (`View:`, `Edit:`), полный список вариантов покрывает всё; `int` — wildcard обязателен (перечислить всё нельзя), дробный кейс `1.5` никогда не совпадает — ошибка; `string` — строковые литералы, обычно с `*`.

Исчерпываемость (exhaustiveness):
- `bool` и enum: перечислить все значения ИЛИ дать `*`; пропущенное значение — ошибка (например, `Non-exhaustive match on bool: missing 'false'`).
- Остальные типы (`int`, `string`, `color`, `brush`, `length`, …) — значения неограниченны, `*` обязателен.
- `*` в и так исчерпывающем match — warning (никогда не сработает). Литеральный subject (`match 1 { … }`) — warning.

Дубликаты: значения кейсов различны; значение, уже покрытое более ранним кейсом, — ошибка, включая равенство после конверсии (`2` и `2.0`, `1s` и `1000ms`). Пустой элемент `{ }` в кейсе рендерит ничего; любой кейс может быть пустым, включая wildcard.

Ограничения ранней стадии:
- Минимум один кейс.
- Кейсы — только литералы (integers, floats, booleans, strings, enum variants, colors, lengths), опционально с минусом; свойства, вычисляемые выражения, вызовы функций, конкатенации — ошибки. Subject типа `brush` принимает кейсы-цвета; градиенты кейсами быть не могут — brush с градиентом никогда не равен color-кейсу и попадает в `*`.
- `@children` внутри кейса запрещён.
- `match` не может быть элементом `for` или `if` — обернуть в элемент:

```slint
export component StatusList {
    in property <[int]> statuses: [0, 1, -1];
    VerticalLayout {
        for status in statuses: HorizontalLayout {
            match status {
                0: Rectangle { background: green; }
                *: Rectangle { background: gray; }
            }
        }
    }
}
```

- `match` не появляется в global-компонентах и interfaces — только в обычных компонентах.

Источник: docs/astro/src/content/docs/guide/experimental/match-elements.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/match-elements.md

## Named Slots (фича `named-slots`)

`slot` — именованная точка вставки, куда компонент рендерит контент от пользователя; обобщение `@children`: несколько слотов, каждый в своём месте layout. Tracking issue: slint-ui/slint#6258. Объявление — `slot name;`; рендер — имя слота как пустой элемент. Объявленный слот рендерится ровно один раз. `@children` — дефолтный безымянный слот.

```slint
export component Base inherits Rectangle {
    slot header;
    slot footer;
    VerticalLayout {
        header {}      // render site for the `header` slot
        @children      // the default slot
        footer {}      // render site for the `footer` slot
    }
}

export component App inherits Rectangle {
    Base {
        header << Rectangle { background: blue; }
        Text { text: "Main Content"; }   // goes to @children
        footer << Rectangle { background: gray; }
    }
}
```

Присваивание — оператор `<<`: слот слева, контент справа. Контент без присваивания named-слоту идёт в `@children`. Присваивать нетипизированный слот необязательно: неприсвоенный рендерит default content или ничего; типизированные слоты требуют компонент.

Default content: задаётся `<<` в объявлении нетипизированного слота (`slot heading << Text { text: "Untitled"; }`, рендер — `heading { }` среди детей); присваивание заменяет весь дефолт, включая layout constraints; `heading << { }` убирает дефолт без замены.

Правила дефолтов: дефолт — один элемент (`if`/`for` оборачивать в элемент); не содержит slot placeholder'ов и `@children`; `Tab` в `TabWidget` и `Menu` в `ContextMenuArea`/`SystemTrayIcon` дефолтом быть не могут — объявлять детьми. Замена дефолта удаляет его элементы: ссылки на них извне дефолта — ошибки (ссылки внутри дефолта допустимы; общее состояние — свойство на компоненте). Слот, форварденный к слоту другого компонента, дефолта иметь не может. Типизированные слоты дефолтов пока не поддерживают.

Унаследованные слоты: derived-компонент заполняет унаследованный нетипизированный слот через `<<` в своём root (`component Derived inherits Base { content << Text { text: "Derived default"; } }` при `slot content << Text { text: "Base default"; }` в `Base`) — присваивание становится дефолтом (слот остаётся открыт для callers; `{ }` убирает унаследованный дефолт, слот тоже остаётся открыт). Не переобъявлять унаследованный слот и не размещать заново — позицию даёт база.

Ссылка на слот: имя — обычный element reference, свойства читаются как у любого элемента (`out property <length> header-y: header.absolute-position.y;`). Форвардинг — тоже `<<`: слот компонента пересылается слоту дочернего компонента, wrapper выставляет слоты вложенного как свои: `host-header << header;` внутри `SlotHost { ... }`.

### Typed Slots

`slot <InterfaceName> name;` — когда хосту нужно взаимодействовать с контентом через interface (фича `interfaces`). Хост может биндить interface-входы, читать выходы, менять `in-out` свойства, вызывать public functions и подключать callbacks; члены вне интерфейса через ссылку слота недоступны.

```slint
interface Action {
    in property <bool> enabled;
    callback activated();
}

component ActionHost inherits Rectangle {
    in property <bool> enabled: true;
    callback activated();
    slot <Action> action;
    action {
        enabled: root.enabled;
        activated => { root.activated(); }
    }
}

export component App inherits Window {
    ActionHost {
        action << PointerAction { }   // PointerAction: in property <bool> enabled; callback activated();
        activated => { debug("Activated"); }
    }
}
```

Поставляемый компонент обязан предоставить члены интерфейса с совпадающими типами, видимостью и сигнатурами; pure-функции интерфейса требуют pure-реализаций. Явный `implement` не обязателен: члены объявляются напрямую, наследуются или делегируются (`implement Action <=> child`). Типизированный слот требует ровно один компонент при инстанцировании хоста; derived может оставить слот открытым, но типизированный слот, заполненный derived, закрыт для его callers. Форвардинг между двумя типизированными слотами — только при одинаковом интерфейсе. Typed placeholder принимает property bindings, callback connections и property change handlers, но не child-элементы и не новые объявления. Обработчики одного callback и в placeholder, и в поставляемом компоненте — ошибка. Приоритеты биндингов обычные: более локальные побеждают.

Ограничения ранней стадии: имя `children` зарезервировано за дефолтным слотом (рендер — `@children`); слот рендерится ровно один раз и не внутри `for`/`if`/`match`; слот не внутри `PopupWindow` и `ComponentContainer`; присваивание и форвардинг валидны только на компонентах, каждый слот присваивается максимум один раз.

Источник: docs/astro/src/content/docs/guide/experimental/named-slots.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/named-slots.md

## Shadowable Members (фича `shadowable`)

Обычно объявление property/callback/function с именем, уже существующим в базе, — ошибка (`Cannot override property 'name' declared in 'Base'`), что делает добавление члена в выпущенный компонент ломающим изменением. `@shadowable` — opt-in автора базы, разрешающий shadowing с сохранением обратной совместимости:

```slint
@shadowable in-out property <string> name: "Hello";
@shadowable callback activated();
@shadowable public function describe() -> string { "base" }
```

Derived-компонент может объявить член с тем же именем: компилятор выдаёт warning (`'name' shadows the inherited property of the same name`), но принимает. Семантика — два члена полностью независимы: выражения внутри базы ссылаются на член базы (его значение и тип); выражения внутри derived и код, инстанцирующий его, — на shadowing-объявление; член базы недостижим из derived и через его public API. Совпадение не требуется: тип может отличаться; свойство может затенять callback или функцию.

```slint
component Base {
    @shadowable in-out property <string> name: "Hello";
    // Always "Hello", whatever a derived component declares
    out property <string> greeting: "Hi, " + root.name;
}
component Derived inherits Base {
    // Warning: 'name' shadows the inherited property of the same name
    in-out property <string> name: "Hey";
    out property <string> own-greeting: "Yo, " + root.name;
}
export component Example {
    d := Derived {}
    out property <string> from-base: d.greeting;        // "Hi, Hello"
    out property <string> from-derived: d.own-greeting; // "Yo, Hey"
}
```

Private-члены невидимы снаружи, поэтому derived всегда может объявить член с тем же именем — без аннотации и warning.

Interface-члены: `@shadowable` на члене интерфейса означает (1) derived-интерфейс может переобъявить член — с warning; (2) компонент с `implement I <=> self` обязан объявить член `@shadowable` тоже. Члены, форвардимые через `implement I <=> child`, берут атрибут из интерфейса.

Правила: применимо к объявлениям property, callback, function; ставится на объявление в БАЗОВОМ компоненте/интерфейсе («этот член может быть затенён»); совместимо с `@deprecated` в любом порядке, каждая аннотация один раз; shadowing-объявление само может быть `@shadowable` (для дальнейшего затенения); два объявления одного имени на одном элементе — по-прежнему ошибка; зарезервированные члены, есть у каждого элемента (`x`, `y`, `width`, `height`), затенять нельзя.

Источник: docs/astro/src/content/docs/guide/experimental/shadowable.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/shadowable.md

## Testable Properties (фича `testable`)

`@testable` помечает свойства, которые UI-тесты читают обратно. Инструменты — `ElementHandle` из крейта `slint-testing` и MCP server для AI-ассистентов — видят ТОЛЬКО `@testable`-свойства; никакие другие (`in`/`out`/`in-out`/`private`) им не видны. Компилятор удаляет неиспользуемые свойства, но `@testable` всегда сохраняет — тесты не ломаются от оптимизатора.

```slint
component Gauge {
    // Observed by a test, never read by this document itself.
    @testable private property <float> internal-load: 0.0;
    // Public and read, but only exposed to tests because of the annotation.
    @testable in-out property <float> value: 0.0;
    // Not listed.
    in-out property <float> maximum: 100.0;
}
```

Семантика:
- Видимость и public API не меняются: `private` со `@testable` невидим для Slint-кода других компонентов, но читается тестами.
- Свойство и его биндинг сохраняются, даже если код их не читает.
- Тесты всегда видят свойство в списке, но не у каждого типа есть читаемое значение: struct-свойство значения не имеет — `None` в Rust, `std::nullopt` в C++, нет поля `value` в ответе MCP server.
- Инструменты видят `@testable`-свойства только при компиляции с debug info; включение: env `SLINT_EMIT_DEBUG_INFO=1`, `with_debug_info` в `slint_build`, `debug_info` в `CompilerConfiguration`. Без debug info — нулевая runtime-цена: неиспользуемое `@testable`-свойство удаляется как любое другое.

Правила: только на объявлениях properties (у callbacks/functions нет значения для чтения); отвергается на свойствах global и interface (у globals нет per-element property table, у interfaces нет runtime-элемента — помечайте свойство реализующего компонента); совместимо с `@shadowable` и `@deprecated` в любом порядке, каждая аннотация один раз; при shadowing унаследованного свойства учитывается только shadowing-объявление: если оно не `@testable`, тесты не видят свойство с этим именем.

Источник: docs/astro/src/content/docs/guide/experimental/testable.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/testable.md

## Источники

- docs/astro/src/content/docs/guide/experimental/overview.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/overview.md
- docs/astro/src/content/docs/guide/experimental/array-predicates.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/array-predicates.md
- docs/astro/src/content/docs/guide/experimental/component-container.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/component-container.md
- docs/astro/src/content/docs/guide/experimental/custom-mouse-cursor.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/custom-mouse-cursor.md
- docs/astro/src/content/docs/guide/experimental/interface.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/interface.md
- docs/astro/src/content/docs/guide/experimental/library-modules.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/library-modules.md
- docs/astro/src/content/docs/guide/experimental/match-elements.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/match-elements.md
- docs/astro/src/content/docs/guide/experimental/named-slots.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/named-slots.md
- docs/astro/src/content/docs/guide/experimental/shadowable.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/shadowable.md
- docs/astro/src/content/docs/guide/experimental/testable.mdx — https://docs.slint.dev/latest/docs/slint/guide/experimental/testable.md
- internal/compiler/experimental_features.rs — https://github.com/slint-ui/slint/blob/master/internal/compiler/experimental_features.rs

Связанные: [slint-lang-dynamics](slint-lang-dynamics.md), [slint-lang-core](slint-lang-core.md), [slint-rust-data](slint-rust-data.md), [slint-guide-dev](slint-guide-dev.md).
