---
name: slint-lang-dynamics
description: Справочник по динамике Slint-языка: animate/easing/spring, states+transitions, for/if, @children, отложенное вычисление и purity. Читать при анимациях, состояниях, списках и ошибках purity.
metadata:
  type: reference
---

Что здесь: точный синтаксис и правила `animate` (включая spring и reduced motion), `states`/`transitions` (`in`/`out`/`in-out`, `animate *`), `for`/`if` (модели, index, ограничения), `@children`, ленивое вычисление биндингов, dependency tracking, перезапись биндингов, purity и `pure`.
Когда читать: нужно анимировать свойство/переход состояния, построить повторяющийся или условный UI, вставить use-site детей в компонент, либо компилятор ругается на side effects в биндинге. Базовый синтаксис — в [slint-lang-core](slint-lang-core.md), типы — в [slint-lang-types](slint-lang-types.md).

## animate — анимация свойства

`animate`-блок прикрепляет анимацию к свойству: при каждом изменении значение движется к цели во времени, а не прыгает мгновенно.

```slint
export component Example inherits Window {
    background: area.pressed ? blue : red;
    animate background { duration: 250ms; }
    area := TouchArea {}
}
```

Правила формы:
- `animate <property> { field: value; }` — statement в теле элемента (root, child, root sub-component — любой элемент). В `global`-е `animate` запрещён (compile error).
- Имена — только свойства того элемента, на котором стоит блок; квалифицированное имя (`other.property`) — compile error.
- В теле только биндинги вида `field: value;`; любое другое statement — ошибка.
- Два `animate`-блока на одно свойство — compile error.

Анимируемые типы: `int`, `float`, `length`, `physical-length`, `color`, `brush`, `angle`. Остальные (`string`, `bool`, `image`, struct) — compile error. Свойство должно быть settable (приватное чужого компонента — ошибка).

Несколько свойств через запятую = одинаковая анимация каждому:
```slint
animate x, y { duration: 100ms; easing: ease-out-bounce; }
```

### Поля animate-блока

| Поле | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `delay` | `duration` | — | Пауза перед стартом анимации |
| `duration` | `duration` | — | Время полного прохождения |
| `iteration-count` | `float` | `1` | Число прогонов; отрицательное = бесконечно; дробные допустимы. Для непрерывного цикла без привязки к изменениям — `animation-tick()` |
| `easing` | `easing` | — | Кривая easing на протяжении duration (справочник: easings.net) |
| `direction` | `enum AnimationDirection` | — | Направление каждой итерации |
| `enabled` | `bool` | `true` | `false` → изменение применяется мгновенно, без delay/easing/iteration |
| `angle-interpolation` | `enum AngleInterpolation` | `linear` | Как движется `angle` между стартом и целью; разрешено только если все анимируемые свойства типа `angle` |

`angle-interpolation`: `linear` — как число; `shorter` — по короткой дуге; `longer` — по длинной; `increasing` — только возрастая (с wrap); `decreasing` — только убывая. Во всех режимах кроме `linear` значение при анимации держится в 0°–360°; по завершении свойство равно цели точно. Пример 10°→350°: `linear` идёт через 180° (340° пути), `shorter` убывает через 0° (20° пути), `longer` возрастает (340°), `increasing` возрастает (340°), `decreasing` убывает (20°). Использование: `animate transform-rotation { duration: 1000ms; angle-interpolation: shorter; }` на `Rectangle` с `transform-rotation: rotation;` (свойство `in-out property <angle> rotation`).

Внутри `transition` (см. ниже) `animate` описывает движение свойства при смене состояния; там имя может быть квалифицированным: `animate root.background { ... }`.

Источник: docs/astro/src/content/docs/reference/language/animations.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/animations.md

### spring-кривая

`spring` принимает необязательный bounce-аргумент: `spring(0.4)`. Bounce — числовой литерал строго между `-1` и `1` (иначе compile error); `spring` = `spring(0)`.

| Bounce | Поведение |
|---|---|
| `0` | Критическое демпфирование: максимально быстро к цели без перелёта |
| `> 0` | Недодемпфировано: перелёт через цель; ближе к 1 — дольше успокаивается |
| `< 0` | Передемпфировано: медленно, без перелёта |

- `duration` задаёт собственную частоту пружины, поэтому завершение к концу `duration` не гарантировано.
- Конечный `iteration-count` ограничивает осцилляцию: суммарно не более (iteration-count + 9) × `duration`; при `iteration-count: -1` ограничение не действует. Если пружина не успокоилась к концу последней итерации, её дозатухают в пределах ещё 9× `duration`.
- `bounce: 1` + `iteration-count: -1` (и direction не `alternate`/`alternate-reverse`) = бесшовный бесконечный цикл: период пружины равен `duration` точно.
- В отличие от других кривых, spring сохраняет скорость при смене цели (retarget) — движение продолжается гладко.
- Модель: собственная частота ω₀ = 2π/duration, коэффициент демпфирования ζ = 1 − bounce (mass-spring-damper).

```slint
ball := Rectangle {
    x: area.pressed ? 150px : 0px;
    width: 50px; height: 50px; border-radius: 25px; background: blue;
    animate x { duration: 500ms; easing: spring(0.5); }
}
area := TouchArea {}
```

Повторение spring: следующая итерация начинается ровно в `duration` (не ждёт успокоения). Скорость переносится всегда; позиция — зависит от смены направления: повтор в том же направлении сбрасывает позицию к старту, смена направления (`alternate`/`alternate-reverse`) продолжает с фактической позиции.

Источник: docs/astro/src/content/docs/reference/language/animations.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/animations.md

### Reduced Motion

Пользователь может включить в ОС уменьшение движения. Slint читает настройку: Windows (winit backend) — `Animation effects` в `Settings > Accessibility > Visual effects`; Android — `Remove animations` в `Settings > Accessibility`; на прочих платформах анимации всегда идут. При reduced motion: каждый `animate` ведёт себя как `enabled: false`; `Flickable` панорамируется при удержании, но не fling после отпускания; шаг колеса, плавные `scroll-to()` и `ensure-row-visible()` прокручивают мгновенно; контент, вытянутый за край, возвращается сразу. Смена настройки влияет на анимации, начавшиеся после; уже идущая доигрывает. Эффекты на `animation-tick()` не затрагиваются.

Источник: docs/astro/src/content/docs/reference/language/animations.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/animations.md

## states и transitions

`states [ ... ]` — statement в теле элемента, объявляющий набор именованных состояний. Блок может быть на любом элементе (root, child, root sub-component, элемент `for`); в `global` запрещён (compile error). На одном элементе может быть несколько `states`-блоков — их записи объединяются.

```slint
export component Example inherits Window {
    in-out property <int> level;
    indicator := Rectangle { width: 32px; height: 32px; background: #808080; }

    states [
        alarm when level > 10: {
            indicator.background: #a02020;
            indicator.width: 64px;
        }
        warning when level > 5: {
            indicator.background: #c08000;
            indicator.width: 48px;
        }
    ]
}
```

Запись состояния: `name when condition: { ... }`. Имя — идентификатор, локальный для элемента (два элемента могут иметь состояния с одним именем). `when` с boolean-выражением; условие может ссылаться на любые свойства в scope. В обычном издании `when` необязателен: состояние без него никогда не активно — оно существует, чтобы на него ссылался transition; в Slint SC `when` обязателен.

Активность: одновременно активно не более одного состояния; при нескольких выполненных условиях побеждает первое по порядку в коде; если ни одно не выполнено — состояний нет, все свойства держат свои биндинги.

Property changes: тело — список `name: value;`. Неквалифицированное имя — свойство элемента-владельца `states` (`background` = `root.background`); квалифицированное — descendant по element id (`indicator.background`). Значение — binding. Пока состояние активно, каждое перечисленное свойство берёт значение состояния вместо своего биндинга. Императивная установка свойства заменяет (replaces) биндинг от property change — значение сохраняется независимо от состояний. Свойство с two-way binding (`<=>`) менять в состоянии нельзя (ошибка). В Slint SC: состояние может менять только свойства из subset и не может нести transition.

### transitions: in / out / in-out

Transition привязывает анимации ко входу или выходу из состояния. Блоки `in`, `out`, `in-out` объявляются внутри самого состояния (устаревший отдельный блок `transitions [ ... ]` больше не поддерживается). `in` — при входе в состояние; `out` — при выходе; `in-out` — в обе стороны; допустимое написание `in_out`. Блок направления стоит рядом с property changes и может повторяться.

```slint
export component Example inherits Window {
    in-out property <bool> pressed;
    in-out property <bool> is-enabled;
    text := Text { text: "hello"; }

    states [
        disabled when !root.is-enabled: {
            background: gray;
            text.color: white;
            out { animate * { duration: 800ms; } }
        }
        down when pressed: {
            background: blue;
            in { animate background { duration: 300ms; } }
        }
    ]
}
```

Правила анимаций в transition:
- Тело блока направления — только `animate`-предложения.
- Каждое `animate` называет одно/несколько свойств или catch-all `*`, с теми же полями, что у обычной анимации (`duration`, `easing`, …). Внутри transition имя может быть квалифицированным (`animate root.background`).
- `animate *` покрывает все свойства, изменяемые состоянием; разрешён только внутри transition; пропускает неанимируемые типы (`bool`, `string`).
- Свойство, названное в отдельном `animate` того же направления, берёт это предложение, даже если оно в другом блоке.
- Свойства должны быть среди изменяемых состоянием; иначе — ошибка.
- Свойство с собственным `animate`-биндинком нельзя называть в transition; `animate *` его пропускает.
- Максимум один `animate *` на направление; `in-out` конфликтует с `animate *` в отдельном `in`/`out`.

Источник: docs/astro/src/content/docs/reference/language/states-and-transitions.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/states-and-transitions.md

## for и if — повторение и условия

Повторяемый (repeated) и условный (conditional) элементы инстанцируют один элемент ноль или более раз. Пишутся только как child в теле другого элемента; не могут быть root компонента и не могут появиться в `global` или interface (compile error).

```slint
for name[index] in model : id := Element { }
```

| Часть | Обязательность | Смысл |
|---|---|---|
| `name` | нет | Идентификатор, связанный с записью модели текущего экземпляра; read-only pseudo-property в scope внутри элемента и его детей |
| `[index]` | нет | Zero-based позиция экземпляра, тип `int` |
| `model` | да | Выражение-драйвер; вычисляется в scope ВОКРУГ `for` — `name` и `index` в нём не видны |
| `id :=` | нет | Обычное именование инстанцируемого элемента |
| `Element { }` | да | Единственный элемент; может содержать детей, включая вложенные `for`/`if` |

`name` и `[index]` независимы: можно любой, оба или ни одного.

Моделью может быть:
- целое число — элемент повторяется N раз, `name` = индекс (тип `int`);
- array/model — экземпляр на каждую запись, `name` = запись (тип = тип элемента массива);
- array-литерал `[a, b, c]` — частный случай массива.

Другой тип — ошибка. При изменении модели элементы создаются, удаляются или обновляются.

```slint
export component Example inherits Window {
    for my-color[index] in [ #e11, #1a2, #23d ] : Rectangle {
        height: 100px; width: 60px;
        x: self.width * index;
        background: my-color;
    }
}
```

```slint
export component Example inherits Window {
    in property <[{foo: string, col: color}]> model: [
        {foo: "abc", col: #f00 },
        {foo: "def", col: #00f },
    ];
    VerticalLayout {
        for data in root.model : my-repeated-text := Text {
            color: data.col;
            text: data.foo;
        }
    }
}
```

Внутри `for` правая часть two-way binding может ссылаться на значение модели — оно остаётся синхронизированным с записью модели.

Условный элемент: `if condition : id := Element { }`. `condition` — boolean-выражение; элемент создаётся при true и удаляется при false.

```slint
export component Example inherits Window {
    if area.pressed : foo := Rectangle { background: blue; }
    if !area.pressed : Rectangle { background: red; }
    area := TouchArea {}
}
```

Ограничения:
- `@children` внутри повторяемого/условного элемента — compile error.
- У `ListView` единственным ребёнком может быть один `for`; любой другой ребёнок (второй `for`, обычный элемент, `if`) — compile error.

Источник: docs/astro/src/content/docs/reference/language/repetition-and-conditional-elements.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/repetition-and-conditional-elements.md

## Container Components: @children

Дети, написанные на месте использования компонента, по умолчанию добавляются в конец детей его root. `@children` переопределяет размещение: отмечает единственную позицию в иерархии компонента, куда вставляются use-site дети.

```slint
component BoxWithLabel inherits GridLayout {
    Row { Text { text: "label text here"; } }
    Row {
        @children
    }
}

export component MyApp inherits Window {
    preferred-height: 100px;
    BoxWithLabel {
        Rectangle { background: blue; }
        Rectangle { background: yellow; }
    }
}
```

Правила:
- `@children` — выражение, замещающее use-site детей, не макрос: без аргументов, само по себе на месте child-элемента. После `@` допустимо только слово `children`, иначе compile error.
- Размещение: `@children` может стоять непосредственно внутри любого элемента дерева компонента; дети вставляются детьми охватывающего элемента в этой точке, соседи до/после сохраняют порядок. В примере оба прямоугольника становятся детьми второго `Row`, а не прямыми детьми `BoxWithLabel`.
- Максимум один `@children` на всю иерархию компонента: второй в том же элементе — ошибка; `@children` в другом элементе того же компонента — тоже ошибка.
- Запрещён внутри `for`, `if` и `match`-элемента, а также внутри `ComponentContainer`.
- Компонент без `@children` всё равно принимает use-site детей — они добавляются после детей root.

Разметка и scope: вставленные дети участвуют в охватывающем элементе, как будто написаны там напрямую (в layout становятся его ячейками). Их биндинги и callbacks вычисляются в scope места использования (use site), а не в scope компонента с `@children`.

Источник: docs/astro/src/content/docs/reference/language/container-components.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/container-components.md

## Evaluation and Purity

### Dependency tracking

Биндинг вычисляется лениво: выражение выполняется при запросе значения свойства, а не при установке биндинга. Во время вычисления каждое прочитанное свойство регистрируется как зависимость; изменение любого помечает биндинг dirty; следующий запрос перевычисляет выражение и ПЕРЕСТРАИВАЕТ набор зависимостей из свойств, прочитанных в этом прогоне. Биндинг, не читающий ни одного свойства, никогда не становится dirty и вычисляется максимум один раз.

### Перезапись биндингов

- Свойство держит максимум один биндинг; новый заменяет прежний — побеждает последний.
- Биндинг активен, пока свойство присвоено биндинг-выражением (`x: other.value`) или two-way binding (`<=>`). Императивное присваивание (`foo.bar = 42;`) УДАЛЯЕТ биндинг: свойство больше не реагирует на источники; реактивность теряется (обновлять можно только дальнейшими присваиваниями).
- Исключение — присваивание, перехваченное two-way binding: оно пишется «сквозь» ссылку, биндинг остаётся.
- То же для большинства встроенных `in-out` свойств, например `text` у `TextInput`: взаимодействие пользователя пишется как императивное присваивание и удаляет биндинг. Чтобы сохранить реактивность — two-way binding (`<=>`) или change callback.

### Purity

Вычисление property-биндинга не должно менять наблюдаемое состояние, кроме самого свойства. Такое выражение — pure; иначе — side effects. Поскольку биндинги ленивы, порядок side effects и сам факт их выполнения не определены, поэтому биндинги обязаны быть pure.

Чистые контексты (компилятор проверяет отсутствие side effects):
- выражения property-биндингов;
- model-выражения элемента `for`;
- тело функции или callback, объявленных `pure`.

Ошибки компиляции в чистом контексте:
- присваивание или self-присваивание (`=`, `+=`, `-=`, `*=`, `/=`) свойству;
- вызов callback без `pure`;
- вызов функции без `pure`;
- вызов встроенной функции с side effects.

`pure` помечает callbacks и functions, чтобы их можно было вызывать из чистого контекста; их тело/обработчик сами являются чистым контекстом и проверяются:

```slint
export component Example {
    pure callback foo() -> int;
    public pure function bar(x: int) -> int {
        return x + foo();
    }
}
```

- Purity private-функции выводится: она pure, если в теле нет side effects; можно объявить `pure` явно, чтобы компилятор отвергал side effects.
- Функция, реализующая `pure`-функцию интерфейса, обязана быть pure (impure-реализация — ошибка); наоборот допустимо: pure-реализация может удовлетворить impure-объявление.
- Purity должна совпадать на обеих сторонах callback alias и two-way binding колбэков: обе `pure` или обе impure, иначе compile error.

Источник: docs/astro/src/content/docs/reference/language/evaluation-and-purity.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/evaluation-and-purity.md

## Источники

- docs/astro/src/content/docs/reference/language/animations.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/animations.md
- docs/astro/src/content/docs/reference/language/states-and-transitions.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/states-and-transitions.md
- docs/astro/src/content/docs/reference/language/repetition-and-conditional-elements.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/repetition-and-conditional-elements.md
- docs/astro/src/content/docs/reference/language/container-components.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/container-components.md
- docs/astro/src/content/docs/reference/language/evaluation-and-purity.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/evaluation-and-purity.md

Связанные: [slint-lang-core](slint-lang-core.md), [slint-lang-types](slint-lang-types.md), [slint-lang-concepts](slint-lang-concepts.md), [slint-builtins](slint-builtins.md), [slint-experimental](slint-experimental.md), [slint-guide-dev](slint-guide-dev.md).
