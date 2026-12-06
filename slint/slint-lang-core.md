---
name: slint-lang-core
description: Нормативная спецификация языка Slint (коммит c841fb4, 1.20-dev) —
  лексика, структура файла, свойства, привязки, колбэки, функции, операторы,
  struct/enum, globals, import/export, разрешение имён, геометрия, @deprecated.
metadata:
  node_type: memory
  type: reference
  originSessionId: sess_25606bcc-e44a-4814-aa27-63b7c0bf0cd6
---

**Что здесь:** нормативная спецификация языка `.slint` (Slint Language Specification, `reference/language`, master, коммит c841fb4, 2026-12-05, 1.20.0-dev, релиз 1.19.1); источник помечен **Work in Progress**. Маркеры издания из источника: «(SC)» — правило сертифицированной поверхности **Slint SC** (отдельное safety-critical издание Slint: крейт `slint-sc`, Safety Manual в `docs/safety/`, с соответствием нормам ISO 26262 — проверено по `docs/common/src/components/SC.astro` и `docs/safety/README.md`), «(не SC)» — правило полной (обычной) Slint. Для проекта «spider» (обычный крейт `slint`) действуют правила без пометки SC и помеченные «(не SC)»; пометки «(SC)» можно игнорировать.

**Когда читать:** точный синтаксис/семантика конструкций языка: объявления, привязки, операторы и приоритеты, поиск имён, видимость. Типы/цвета/изображения/встроенные функции — [slint-lang-types](slint-lang-types.md); анимации, states, `for`/`if`, `@children` — [slint-lang-dynamics](slint-lang-dynamics.md); объяснения из guide — [slint-lang-concepts](slint-lang-concepts.md); встроенные элементы — [slint-builtins](slint-builtins.md). Нормативные shall/should/may/must — по ISO/IEC Directives Part 2.

## Лексическая структура (Tokens, Numbers, Identifiers)

Вход после пробелов/комментариев — последовательность токенов; виды токенов проверяются в фиксированном порядке, берётся первый совпавший (ввод, читаемый и как число, и как идентификатор, — число).

- **Numbers**: начинаются с цифры `U+0030`–`U+0039`; цифры, необязательная дробная часть после `.` (`U+002E`), необязательный суффикс — ASCII-буквы (unit) или один `%` (`U+0025`).
- **Identifiers**: первый символ — свойство `XID_Start` (Unicode Std Annex #31) или `_` (`U+005F`); последующие — `XID_Continue` или `-` (`U+002D`). Цифра имеет `XID_Continue`, но не `XID_Start` → внутри можно, первым символом нет (токен с цифры — число). `-` первым символом запрещён.
- **Identifier Normalization**: идентификаторы совпадают ⇔ равны нормализованные формы: каждый `_` заменяется на `-`, кроме первого символа (`foo_bar` ≡ `foo-bar`; `_foo_bar` ≡ `_foo-bar`). Каноническая форма — kebab-case.
- **Contextual Keywords**: зарезервированных слов нет; каждая конструкция вводится контекстным ключевым словом — идентификатором со специальным значением только в позиции, где грамматика его ждёт.
- **Сигил `@`** — фиксированный набор встроенных конструкций (свои нельзя; иное имя после `@` — ошибка): `@tr` (строка для перевода); `@image-url`, `@markdown`, `@keys` (строят `image`/`styled-text`/`keys`); `@linear-gradient`, `@radial-gradient`, `@conic-gradient` (градиентный `brush`); `@children` (место детей контейнерного компонента — [slint-lang-dynamics](slint-lang-dynamics.md)).

Источник: docs/astro/src/content/docs/reference/language/lexical-structure.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/lexical-structure.md

## Исходные файлы: кодировка, пробелы, комментарии (Source Files)

- Расширение `.slint`; кодировка UTF-8 (shall); BOM `U+FEFF` в начале допустим и игнорируется.
- **Line terminators**: `U+000A` (LF) и `U+000D U+000A` (CRLF) эквивалентны; одиночный CR — не терминатор, «голые» CR не рекомендуются.
- **Whitespace**: `U+0020`, `U+0009`, терминаторы строк; разделяет токены, последовательность ≥1 ≡ один пробел.
- **Comments**: `//` — до конца строки; `/* */` — блочный, **вложенный** (внутренний `/*` углубляет, конец — парный `*/`); комментарий ≡ пробел; `///` и `/**` — обычные комментарии, документационного смысла нет.

Источник: docs/astro/src/content/docs/reference/language/source-files.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/source-files.md

## Структура файла: top-level items, component (File Structure)

Файл — последовательность нуля или более *top-level items* (пустой файл корректен, компонентов не определяет). Top-level item (полная Slint): component definition, struct/enum declaration, import statement, export statement, **global declaration** (в SC списке global нет).

**Component definitions**: `component Name { /* body */ }` или `component Name inherits Base { /* body */ }`. `Base` разрешается во встроенный элемент, компонент, определённый ранее в файле, или импортированный. Экземпляр компонента есть элемент типа `Base`: bindings тела применяются к нему; инстанцируемые в теле элементы — его дети; свойства — от `Base` плюс объявленные в теле (биндить можно).

**Component body**: element instantiations + bindings + property declarations; без элементов — корректно.

**Element instantiation**: `TypeName { /* element body */ }` (`TypeName` — встроенный или пользовательский компонент); перед ним возможен *id* с `:=`: `foo := Rectangle { }` — имя для ссылок на свойства.

| Правило id | Смысл |
|---|---|
| сравнение | по нормализованной форме (`foo_bar` ≡ `foo-bar`) |
| уникальность | обязательна в пределах компонента (не SC: включая поддеревья `for`/`if`) |
| зарезервировано | `self`, `parent`, `root` как id запрещены |

Инстанцирование `Window` или наследующего её компонента как элемента **deprecated** (не SC: отдельное окно не создаётся; SC: shall not — ошибка). Element body: nested element instantiations + bindings; вложенный элемент — *ребёнок*, дерево растёт от элементов прямо в теле компонента. Пример: `frame := Rectangle { width: 120px; }`, далее `Rectangle { width: frame.width; }`.

Источник: docs/astro/src/content/docs/reference/language/file-structure.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/file-structure.md

## Свойства: property declaration (Properties)

Элемент имеет набор именованных *properties*: их даёт тип элемента (включая унаследованные от базы) плюс объявления в теле. Свойство хранит значение своего типа; чтение даёт текущее значение.

Форма: [модификатор] `property` `<type>` `имя` [`: expression`] `;` (выражение — binding).
```slint
in property <color> tint;
in-out property <length> gap: 10px;
```

| Модификатор | Смысл |
|---|---|
| `in` | вход: на корневом элементе компонента задаётся приложением через generated API; на прочих элементах — объемлющим компонентом binding'ом |
| `out` | выход: значение определяет компонент, приложение читает |
| `in-out` | задаётся и читается приложением |
| (нет) | `private` — внутреннее; приложение не может задать/прочитать; **private — default** |

Дополнительно: тип — любой property type ([slint-lang-types](slint-lang-types.md)); без binding — default value типа; допустим two-way binding `<=>` в объявлении; (SC: только на корневом элементе; не SC: на любом элементе); допустима `@deprecated`.

Источник: docs/astro/src/content/docs/reference/language/properties.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/properties.md

## Привязки: bindings (Bindings)

Binding присваивает expression свойству элемента, в чьём теле записан: `имя-свойства: expression;`. Имя — свойство объемлющего элемента; тип выражения — тип свойства или конвертируемый в него (Type Conversions). Программная установка свойства **заменяет** binding. Binding может держать code block (Statements) — формы взаимозаменяемы, обе реактивны (Slint отслеживает прочитанные свойства). `<=>` связывает два свойства.

Источник: docs/astro/src/content/docs/reference/language/bindings.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/bindings.md

## Двусторонние привязки: two-way bindings (`<=>`)

Two-way binding связывает два свойства: всегда одно значение, запись в любую сторону обновляет другую.
```slint
in property<brush> rect-color <=> r.background;
in property rect-color2 <=> r.background; // тип опускается — выводится
```
- Обе стороны одного типа; в объявлении свойства тип опускается (вывод из правой стороны).
- Правая сторона: свойство того же/другого элемента, корня компонента, global (`Global.property`), или поле совпадающего типа внутри свойства struct-типа. Связь с global ре-экспонирует его член на компоненте.
- Внутри `for` правой стороной может быть model value — остаётся синхронным.
- Стороны совместимы по вводу/выводу: каждая читаема/записываема там, где binding её читает/пишет.
- Начальное значение пары — значение правой стороны.
- Тем же синтаксисом — callback alias; может указывать на callback global'а, в т.ч. из другого global'а (поддерживаемый способ одному global реализовать callback другого): `in-out property the-value <=> Logic.the-value;` и `pure callback magic-operation <=> Logic.magic-operation;` ре-экспонируют члены `global Logic` на компоненте.

Источник: docs/astro/src/content/docs/reference/language/two-way-bindings.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/two-way-bindings.md

## Колбэки: callback, handler, init, alias, changed (Callbacks)

*Callback* — член, передающий вызов из одного места в другое; объявляется `callback`, вызывается как вызов, реагирует handler (`=>`). Объявляется в компоненте, на любом его элементе, в global (SC: только на корневом элементе). Пример: `callback hello;` и `TouchArea { clicked => { root.hello(); } }`.

**Declaration** — `callback` + имя + `;`; между именем и `;` — параметры и возврат:
- `callback plain;` — без параметров/возврата; `callback with-args(int, string);` — параметры через запятую, висячая запятая допустима; `callback with-return(int, int) -> int;`.
- Параметр может иметь имя `name: type` (`callback c(foo: int, bar: string)`); имена необязательны, смешиваемы, семантики не несут — handler именует параметры независимо.
- Возврат после `->`; скобки обязательны даже без параметров (`callback c() -> int`); `-> type` без скобок — compile error.
- `pure` перед `callback` — без побочных эффектов: вызываем из pure-контекста, handler обязан быть pure; impure callback из pure-контекста — compile error.
- Имя не должно совпадать с другим членом элемента (property/function/callback) и объявляться дважды — compile error; допустима `@deprecated`.

**Calling**: `имя(args)`; вызов запускает handler; без handler — ничего. Число аргументов — по объявлению; callback с возвращаемым типом без handler возвращает default value типа (`pure callback hello(int, int) -> int;` → `hello(1, 2)` = `0`).

**Handlers**: `имя => expression` или `имя => { ... }`; handler максимум один (второй — ошибка); можно ставить на callback элемента-ребёнка (`TouchArea.clicked`).
- Handler сам именует параметры в скобках — имена локальны, независимы от объявления; скобки опускаются при отсутствии параметров; последнее выражение тела — возврат, тип обязан совпасть (`callback sum(int, int) -> int; sum(a, b) => { a + b }`). (SC: тело handler'а — только вызовы callback'ов; handler на callback корневого элемента запрещён — его реализует приложение; цикл handler'ов — ошибка.)

**`init`**: встроенный callback каждого элемента; handler — один раз при инстанцировании. Выполняются **изнутри наружу**: `init` компонента — после `init` его элементов. Явный вызов `init` ничего не делает и deprecated. Global не может ни объявлять, ни обрабатывать `init` — compile error.

**Aliases**: `callback a <=> b;` — пересылка одного callback другому (`callback clicked <=> area.clicked;`).
- Alias опускает список параметров (скобки в aliased-объявлении — compile error); сигнатуры совпадают; вызов любого вызывает оба; handler на любом отвечает обоим.
- Alias → callback global'а (`Global.callback`); global может алиасить callback другого global'а; неглобальный элемент не может ставить handler на такой alias (элемент множественный, global — синглтон) — compile error.

**Change Callbacks**: `changed <property> => { ... }` — handler при изменении свойства (`changed value => { debug(self.value); }`).
- Цель — существующее свойство элемента (callback/функция/чужой член — compile error); на private-свойство чужого компонента нельзя; один на свойство на элемент; тело может иметь побочные эффекты (pure не требуется).
- Выполняется **не сразу**: очередь, запуск в позднейшей итерации event loop; только если значение отличается от значения на предыдущий запуск (изменения за цикл схлопываются; изменение с откатом не вызывает); не для начального значения, но для изменений из `init`.
- Обратная связь в то же свойство — undefined; цепочка change callback'ов останавливается после **десяти проходов** очереди (остаток handler'ов не вызывается); порядок queued handler'ов не гарантирован.
- Форсирует eager (не lazy) вычисление свойства, делает окружающие bindings impure; выразимое binding'ом отношение — выражать binding'ом.

Источник: docs/astro/src/content/docs/reference/language/callbacks.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/callbacks.md

## Функции: function, public/protected/pure (Functions)

*Function* — именованный блок логики Slint с параметрами и возвратом; `function` внутри компонента, его элемента или global. Нельзя: на верхнем уровне файла, внутри struct/enum, внутри другой функции — compile error. Тело `{ }` обязательно (без тела — compile error). Пример: `function my-function(parameter: int) -> string { return "result"; }`, с модификаторами: `public pure function name(a: int, b: string) -> int { return a; }`.

**Signature**: [модификаторы] `function` имя `(params)` [`-> type`]. Параметр `name: type`, по значению, по имени в теле, имена уникальны. Без `->` — возврат `void`; `return` возвращает значение объявленного типа; без явного `return` — значение последней инструкции. Имя не должно совпадать со свойством элемента и не может перекрыть non-shadowable унаследованный член. Допустима `@deprecated` (перед модификаторами).

**Видимость**:
| Модификатор | Доступность |
|---|---|
| (нет)/`private` | только в собственном компоненте; из чужого — compile error (default) |
| `public` | любой компонент, держащий объявляющий как элемент; native-код, если компонент экспортирован |
| `protected` | только компонент, **напрямую** наследующий объявляющий, и только через его собственный root (`self`/`root`); недоступна через унаследованный экземпляр-ребёнок и через >1 уровень наследования |

- Достижение функции чужого компонента требует цели: вызывающий объявляет его своим элементом и вызывает на нём (`my-friend.double(1)` при `my-friend := HasFunction { }`). `public`-функция на *дочернем* элементе из чужого компонента недостижима (цель — только сам компонент). Для global — те же правила, доступ через имя global'а.

**Purity**: `pure` — без побочных эффектов, можно из pure-контекстов (bindings). `public`/`protected` — purity объявляется явно (без `pure` считаются impure); private — выводится из тела, если не помечена. `pure`-функция, присваивающая свойство или вызывающая impure функцию/callback, — compile error.

**Calling**: с именем элемента или без. Без имени — lookup: на `self`, затем на каждом объемлющем элементе до корня компонента; с именем — функция обязана быть определена на этом элементе. Из-за одноимённых функций на разных элементах вызов без имени может разрешиться иначе, чем с `self.`.

**Functions vs callbacks**: вызываются одинаково; параметры/возврат/`pure` — у обеих. Различия: callback handler задаётся из native-кода (function — целиком в Slint); callback может быть без тела (function — нет); callback имеет alias `<=>` (function — нет); callback всегда достижим как `public` (function — default private).

Источник: docs/astro/src/content/docs/reference/language/functions.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/functions.md

## Выражения: literals, references (Expressions)

Выражение порождает значение. Формы: литералы (число `42`/`3.14`; число с unit `100px`/`250ms`; `true`/`false`; string с `\{ }`-интерполяцией; color), reference, операторное/условное выражение, member access/index, вызов функции/callback, литерал array/struct, макрос (`@image-url`, `@tr`). Скобки группируют.

- **Color literals**: `#` + 3/4/6/8 hex-цифр: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`; регистр любой; иное число цифр — ошибка. Порядок: red, green, blue, alpha; без alpha — непрозрачно; короткая форма дублирует цифру (`#18f` ≡ `#1188ff`). Тип — `color`.
- **Length literals**: число, сразу единица (`120px`); тип `length`. (SC: только целые — `10.5px` ошибка, и только `px`. Не SC: дробные допустимы; единицы `px`, `phx`, `cm`, `mm`, `in`, `pt`, `rem`.)
- **Integer literals**: целое без единицы (`42`); тип `int`. (SC: дробное без единицы — ошибка.)
- **Image literals**: `@image-url("path")`; путь абсолютный или относительно каталога `.slint`-файла; пустая строка — нет изображения; тип `image`. (SC: файл обязан существовать и быть растровым PNG/JPEG; SVG, `data:`-URI/URL, `nine-slice` — ошибки. Не SC: include path, `data:`-URI, URL и `nine-slice` поддерживаются — [slint-lang-types](slint-lang-types.md).)
- **References**: имя свойства, перед ним опционально ссылка на элемент + `.`; ссылка — `self` (текущий элемент), `parent` (родитель), `root` (корень компонента) или id. `true`/`false` — предопределённые ссылки на значения `bool`. Имя без ссылки — lookup-правилам (Name Resolution); (не SC) может разрешиться также в локальную переменную, callback, функцию; ссылка может называть enum-значение или свойство global'а. Имя должно быть свойством указанного элемента; чтение даёт значение и его тип (`background: root.tint; width: self.height;`).

Источник: docs/astro/src/content/docs/reference/language/expressions.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/expressions.md

## Инструкции: statements (Statements)

*Code block* — инструкции в `{ ... }`: тело функции, handler callback, блочная форма binding (binding может держать и одно выражение с `;` — формы взаимозаменяемы, обе реактивны). Значение блока — значение последней инструкции, если не вышел `return`. Перечисленное — полный набор инструкций; прочее парсится как expression statement, нераспознанное — ошибка parse.

| Инструкция | Форма | Правила |
|---|---|---|
| Expression statement | `expr;` | ради эффекта; значение отбрасывается (кроме последней в блоке); форма вызова callback/функции (`debug("hello");`) |
| Assignment | `lhs = expr;`, `+=`, `-=`, `*=`, `/=` | ЛКЧ — **записываемое место**: свойство, поле свойства struct-типа, элемент свойства array-типа, model value внутри `for`; присваивание локальной переменной/вызову/прочему — compile error. Свойство должно быть записываемо отсюда (видимость; нельзя в linked с read-only или `constexpr`). ПКЧ — типа свойства. `+=` также для `string` и length-подобных; `-=`,`*=`,`/=` — только length-подобных |
| Let | `let name = expr;` / `let name: type = expr;` | Локальная переменная до конца блока; тип опционален (вывод), инициализатор обязателен; **неизменяема** (присваивание после объявления невозможно — цели только свойства). Повторное объявление имени уже в scope (let или параметр handler), даже во вложенном блоке, — compile error. `:=` в инструкциях — не присваивание (`name := expr;` — ошибка, подсказка `let`) |
| If | `if cond { } else if cond2 { } else { }` | Условие — выражение, скобки опциональны; ветвь — code block; `else` — ещё `if` или финальный блок. `if` в начале инструкции — `if`-инструкция, только если дальше не `.` `,` `;` `}` `]` `)` — иначе это идентификатор в выражении. Инструкций `for`/`while` **нет** — повторение через `for`-элемент ([slint-lang-dynamics](slint-lang-dynamics.md)) |
| Return | `return;` / `return expr;` | Завершает функцию/handler/блочный binding; выражение опционально; при объявленном возврате `return` без значения — ошибка, тип значения должен совпасть |
| Empty | `;` | Одиночная точка с запятой |

Источник: docs/astro/src/content/docs/reference/language/statements.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/statements.md

## Операторы: таблица приоритетов (Operators)

Операнды типизированы строго; неявных приведений почти нет; несовпадение типов — compile error. Приоритет от слабого к сильному, строка = уровень:
| Операторы | Описание | Ассоциативность |
|---|---|---|
| `? :` | тернарный условный | right |
| `\|\|` `&&` | лог. или / лог. и | non-associative |
| `==` `!=` `<` `>` `<=` `>=` | сравнение | non-associative |
| `+` `-` | сложение/конкатенация, вычитание | left |
| `*` `/` | умножение, деление | left |
| `+` `-` `!` (unary) | плюс, минус, not | prefix |
| `.` `[]` | member access, indexing | left |

- Скобки перекрывают приоритет (`1 * 2 + 3 * 4` ≡ `(1*2)+(3*4)`). Модуля нет — `Math.mod`; `%` после числа — единица. Bitwise/shift/increment/decrement/assignment-операторов нет (binding `:`, two-way `<=>`).
- Сравнения non-associative: `a == b == c`, `a < b < c` — ошибки (нужны скобки). `&&`/`||` non-associative между собой: `a && b || c` — ошибка. (Не SC: `&&`/`||` short-circuit.)
- **Арифметика** (не SC): `+`, `-`, `*`, `/` — числа (`int`, `float`, `percent`) и unit-типы (`length`, `physical-length`, `duration`, `angle`, `rem`). `+`/`-`: оба одного типа, либо один — простое число; разные unit складывать нельзя. `*`: значение×число или два unit-значения — произведение с unit (`1px * 1px` → `px²`). `/`: значение÷число или ÷значение; деление unit на тот же unit даёт число (`self.width / 1px` — `float`). (SC: `+`/`-` — одинаковый тип; `*` — только значение×число; арифметика saturating — насыщение на границах типа.)
- **Конкатенация строк**: `+` с операндом `string` даёт `string`; `int`/`float` конвертируются; прочие — нет (`string + length` — ошибка; для интерполяции — строковый шаблон `\{}`, [slint-lang-types](slint-lang-types.md)): `"count: " + 42` → `"count: 42"`.
- **Сравнение**: `==`/`!=` — равенство, `bool`; `<` `>` `<=` `>=` упорядочивают числа, unit-типы, строки (SC: только числа и length); прочие типы — ошибка.
- **Логика**: `&&`, `||` — `bool`×`bool`→`bool`; `!` — отрицание `bool`; приведений к `bool` нет.
- **Унарные**: prefix `+`, `-` (числа и unit-типы), `!` (`bool`).
- **Тернарный**: `cond ? v1 : v2`; cond — `bool`; ветви одного типа (он — тип выражения); правая ассоциативность: `a ? b : c ? d : e` ≡ `a ? b : (c ? d : e)`.
- **Member access/indexing**: `.` — свойство/функция/callback элемента или поле struct-значения; `[index]` — элемент array по целому индексу с нуля.

Источник: docs/astro/src/content/docs/reference/language/operators.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/operators.md

## Преобразования типов: type conversions (Type Conversions)

Явные конверсии — правило; неявные — для удобства:
| Преобразование | Правило |
|---|---|
| `int` ↔ `float` | неявно в обе стороны; `float`→`int` — усечение (`45.8` → `45`) |
| `int`/`float` → `string` | неявно; обратно — `string.to-float()`, проверка `string.is-float()` |
| `physical-length` ↔ `relative-font-size` ↔ `length` | неявно друг в друга только при известном pixel ratio |
| unit-типы ↔ числа | `length` и др. **не** конвертируются в `float`/`int`; деление на себя даёт число; умножайте/делите на `1px` |
| литерал `0` | конвертируется в любой unit-тип |
| struct → struct | когда общие поля конвертируются; недостающее поле — default; лишнее — отбрасывается с warning; и то и другое сразу — **ошибка** (вероятна опечатка) |
| array ↔ array | обычно нет; array-литералы — если конвертируются типы элементов |

```slint
property<{a: string, b: int}> prop2: { b: 12 };            // OK: a = default ""
// { a: "x", c: 42 } — ERROR: missing b + extra c; { a: "x", b: 12, c: 42 } — OK + warning: c отброшено
property<{a: string, b: int}> prop5: {};                   // OK: все по default
property<float> xxx1: "42.1".to-float(); // 42.1
property<bool> xxx2: "42.1".is-float();  // true
```

**Числа и строки, локаль**: разрядность — `to-fixed()`, `to-precision()`; всегда точка — `to-string-unlocalized()`. Конверсии используют разделитель локали (`Platform.decimal-separator`, default `.`): в немецкой локали `1.5` → `"1,5"`; `"1,5".to-float()` → `1.5`; `"1.5".is-float()` → `false`, `"1.5".to-float()` → `0` (при parse признаётся только разделитель локали). Литералы в `.slint` всегда с точкой.

Источник: docs/astro/src/content/docs/reference/language/type-conversions.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/type-conversions.md

## Структуры: struct (Structs and Enums)

`struct` на верхнем уровне — именованный структурный тип; поля `имя: тип` через запятую (`export struct Palette { fill: color, gap: length, }`); struct без полей допустим; `;` между полями — compile error (подсказка `,`). Тип поля — любой property type.
- (SC) поле не может иметь default value; default struct — все поля по default своих типов. (Не SC: field default поддерживаются — ниже.)
- Атрибуты `@rust-attr(...)` и `export` допустимы. Повторное объявление struct с существующим именем заменяет прежний тип + warning.

**Constructing and accessing**: struct-литерал по имени поля `{ field1: value1, field2: value2 }`, висячая запятая допустима; чтение — `.` (`palette.fill`). (SC: каждое поле инициализируется ровно один раз, чужие члены запрещены. Не SC: поля можно опускать — default; лишние члены игнорируются; `{}` — все по default.)

**Field default values** (не SC): `= expression` после типа поля:
```slint
export struct Player { name: string = "unknown", score: int = 100, }
in-out property<Player> player: { name: "Foo" }; // name="Foo", score=100
```
- Выражение — compile-time константа: литералы, касты, операторы; ссылка на свойство/элемент/runtime-значение — compile error. Число → string только при одинаковом результате во всех локалях: `= 42` ок, `= 42.1` — compile error (разделитель зависит от локали).
- Применяется: литерал с опущенным полем; незаданное свойство этого struct-типа; создание из native-кода (Rust `Player::default()`, C++ `Player{}`, JS `new ui.Player()`, Python `ui.Player()`).
- Только в именованных struct: `= expression` в анонимном struct — compile error.

**Anonymous structures**: `{ identifier1: type1, identifier2: type2 }` — анонимный struct-тип (как именованный без имени): `in-out property<{name: string, score: int}> player: { name: "Foo", score: 100 };`. Два анонимных struct с одинаковыми полями — один тип. Именованный struct равен только себе: не взаимозаменяем с анонимным тех же полей.

## Перечисления: enum (Structs and Enums)

`enum` на верхнем уровне; значения в скобках через запятую (`export enum Direction { up, down, left, right }`); ссылка — `Имя.значение` (`heading: Direction.up;`); default — **первое** значение.

| Правило | Смысл |
|---|---|
| непустота | хотя бы одно значение |
| имя значения ≠ имя enum | значение не носит имя своего enum |
| различимость | `-` и `_` внутри имени — один символ: `hello-world` ≡ `hello_world` |
| коллизия генерации | два значения не дают один сгенерированный эквивалент (сброс `-`/`_`, капитализация слов): `hello-world` и `HelloWorld` — разные значения, один сгенерированный name → вместе нельзя |

**Omitting the enum name**: имя enum опускается, где ожидаемый тип — этот enum: binding, поле struct, элемент array, аргумент функции/callback, возврат. Пример (`export enum CardSuit { clubs, diamonds, hearts, spade }`, `export struct Card { suit: CardSuit, value: int }`): `out property<Card> card: { suit: hearts, value: 10 };`, `out property<[CardSuit]> deck: [clubs, diamonds, hearts, spade];`, аргумент `is-red(spade)` для `pure function is-red(suit: CardSuit) -> bool`.
В сравнении имя опускается только на правой стороне (тип от левой): `card.suit == hearts` — ок; `hearts == card.suit` — нет (у левого нет ожидаемого типа).

Источник: docs/astro/src/content/docs/reference/language/structs-and-enums.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/structs-and-enums.md

## Глобальные синглтоны: global (Globals)

*Global* — синглтон на верхнем уровне файла (`global Name { ... }`): properties, callbacks, functions, общие на весь проект. Объявляется один раз, ссылается по имени, **никогда не инстанцируется** (`Name { }` в дереве элементов — ошибка).

**Contents** (исчерпывающе): property declarations (`in`/`out`/`in-out`/private + необязательный binding); callback declarations (опц. `pure`); function declarations (опц. `pure`; `private`/`protected`/`public`). Больше ничего: элементы/дочерние компоненты, `@children`, `animate`, `states`, `transitions`, `init` — каждая ситуация compile error.

Global существует независимо от окна: нет scale factor и default font size → в выражениях global нельзя конвертировать `px` ↔ `phx` и `rem` ↔ логические length.

**Accessing members**: через имя из любого binding/callback/function проекта и из других global'ов: `Name.property`, `Name.callback(args)`, `Name.function(args)`; `-`/`_` взаимозаменяемы (`background: Palette.primary;`).

**Singleton**: один экземпляр на дерево компонентов; но отдельные окна — и окно с экспортированным рядом `SystemTrayIcon` — держат каждый свой экземпляр (инициализация независима).

**Exporting**: экспортированный global импортируется в другие файлы; ре-экспортированный из файла с корневым компонентом приложения — дополнительно в native API (бизнес-логика читает/пишет свойства, ставит callbacks). Свойство/callback global может быть целью two-way binding — ре-экспозиция на компоненте.

Источник: docs/astro/src/content/docs/reference/language/globals.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/globals.md

## Импорт: import (Imports)

Import statement заносит экспортированные объявления другого файла в namespace импортирующего; на верхнем уровне файла, вперемешку с компонентами и экспортами.

**Named imports**: `import { Item, ... } from "path";`
- Items через запятую (висячая допустима); item — `Name` или `Name as Other`.
- `Name` — под тем же именем; `Name as Other` — только под `Other` (исходное `Name` не вводится); имя слева от `as` обязано быть экспортировано импортируемым файлом.
- Два item одного файла не могут ввести одно имя. Импортированное имя — компонент, struct, enum или global (SC: только компонент).

**Import paths**: double-quoted строковый литерал; символы дословно — escape-последовательности не декодируются, `\` — разделитель каталогов (не экранирование). Путь с `@` — *library import*: остаток разрешается против component libraries, настроенных в build system. Иначе: сначала относительно каталога импортирующего файла, затем по include paths компилятора; первое совпадение (настройка — `include-paths` в project file). Файл должен существовать (SC).

**File imports**: без списка — файл доступен компилятору: `import "./NotoSans-Regular.ttf";` — импорт шрифта (`.ttf`/`.otf`) регистрирует его в приложении.

**Re-exports**: `export { Item, ... } from "path";` и `export * from "path";` — `*` экспортирует все объявления, экспортируемые файлом; максимум один раз на файл; путь — как обычный import path.

Источник: docs/astro/src/content/docs/reference/language/imports.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/imports.md

## Экспорт: export (Exports)

Export statements — на верхнем уровне. Имена файла **приватны по default**: импортёрам видно только явно экспортированное.

Формы:
- `export component Name { ... }` — объявляет и экспортирует; экспортируемое имя — собственное имя компонента.
- `export { Name, ... }` — экспортирует уже определённые в файле имена (висячая запятая допустима); item — `Name` или `Name as Other`: экспорт локального `Name` под внешним `Other`, локальное имя остаётся; каждый идентификатор должен быть определён в текущем файле.
- Дубликаты запрещены: одно внешнее имя — не более одного экспорта, включая комбинацию declaration-site export и элемента export list.
- Statement с `from` — re-export (см. Imports/Re-Exports). Помимо компонентов экспортируются struct, enum, global.

Источник: docs/astro/src/content/docs/reference/language/exports.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/exports.md

## Разрешение имён: name resolution (Name Resolution)

Определяет, на какое объявление ссылается идентификатор; properties, callbacks, functions — одни правила; идентификатор может называть и элемент (id через `:=`).

**Pre-defined names**:
| Имя | Значение |
|---|---|
| `self` | текущий элемент (в чьём binding/callback/function имя встречено) |
| `parent` | объемлющий элемент; только если он есть в том же компоненте |
| `root` | внешний элемент текущего компонента; автоматический id внешнего элемента (явный id `root` — reserved-id ошибка) |
| `true`, `false` | значения `bool`; переопределить нельзя |

`self`/`parent`/`root` — ссылки на элементы, квалификатор члена: `self.width`, `root.some-property`.

**Lookup rules** (неквалифицированный идентификатор; по порядку, первый матч побеждает; ранний вид затеняет поздний):
1. Локальная переменная `let` в объемлющем блоке или параметр объемлющего callback/function handler'а.
2. `self`, `parent`, `true`, `false`.
3. Element id: в дереве элементов текущего компонента — id текущего элемента и любого достижимого от `root`; id объемлющего `for` и вложенных в него элементов; `root` разрешается здесь.
4. Объявленные property/callback/function в scope: от `self` наружу до корня компонента. **Встроенные** свойства элемента/предка так недостижимы — только `self.name` или через id. Внутри `for` здесь разрешаются index и model-data цикла.
5. Global singleton или enum по имени.
6. Встроенные namespace: `Colors`, `Easing`, `Math`, `Key`, `FontWeight`, `MouseCursor`.
7. Именованное значение ожидаемого типа: именованный цвет (где ждут `color`/`brush`), именованная кривая easing, enum-значение (где тип известен — поэтому enum-значение без имени типа возможно только в типизированной позиции).
8. Встроенная свободная функция: math/color-функции, `debug` ([slint-lang-types](slint-lang-types.md)).

Локальная переменная затеняет member в scope; member текущего элемента — member предка; id — одноимённое свойство в scope.

**Qualified names**: квалификатор (id, `self`, `parent`, `root`) — член обязан быть на этом элементе или унаследован от его базы; откат к предкам нет. Вызов без квалификатора **не** эквивалентен `self.`: неквалифицированная форма ищет весь scope, `self.name` — только текущий элемент. Через квалификатор действует видимость: `private` member чужого компонента недоступен; special binding-only property нельзя прочитать. Члены global — через имя (`Name.property` и т.д.).

**Shadowing across elements**: member внутреннего элемента затеняет одноимённый member объемлющего; одноимённые функции на разных элементах одного компонента допустимы — внутренняя затеняет внешнюю для неквалифицированных вызовов в своём поддереве. Пример источника: `my-function` возвращает 1 на корне, 2 на `VerticalLayout`, 3 на внутреннем `Text` → `secret_number` = 1; первая метка (с своей функцией) — 3; вторая метка (без своей) — 2.

Источник: docs/astro/src/content/docs/reference/language/name-resolution.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/name-resolution.md

## Геометрия: x, y, width, height (Geometry)

Каждый элемент имеет четыре geometry-свойства типа `length`:
| Свойство | Смысл |
|---|---|
| `x`, `y` | смещение от левого верхнего угла родителя до левого верхнего угла элемента |
| `width`, `height` | размер элемента вправо и вниз от этого угла |

- `x`/`y` корня смысла не имеют, использоваться не должны (shall not). (SC: `width`/`height` корня — размер окна, задаётся приложением при создании; читать можно — элемент масштабируется по окну; биндить любое geometry-свойство корня — ошибка. Не SC: биндить `x`/`y` корня — deprecated; размер окна задаётся через `width`/`height`.)
- **Defaults**: без binding `x` → `(parent.width - self.width) / 2`, `y` → `(parent.height - self.height) / 2` (центрирование в родителе). Default `width`/`height` зависит от типа элемента: `Rectangle` — как у родителя.
- Элементы в layout позиционирует/масштабирует layout, не эти default'ы.
- Процент в binding `width`/`height` относителен к одноимённому свойству родителя: `width: 50%;` ≡ `width: parent.width * 50%;`.

Источник: docs/astro/src/content/docs/reference/language/geometry.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/geometry.md

## @deprecated (Deprecation)

`@deprecated` помечает property, callback или function deprecated — для эволюции публичного API. Компилятор предупреждает при использовании **извне** объявившего компонента; warning несёт сообщение аннотации.

**Syntax**: перед объявлением, впереди модификаторов видимости/purity; сообщение в скобках: `@deprecated("Compute it from 'new-prop' instead") in-out property <int> older-prop: 42;`, `@deprecated("Use 'new-callback' instead") callback old-callback();`, `@deprecated("Use 'new-function' instead") public pure function old-function() -> int { 1 }`.
- Сообщение **обязательно** (без скобок — compile error); plain string literal (`\{}`-шаблон в нём — compile error); `@deprecated("")` — без замены; не более одного `@deprecated` на объявление.
- Пример: `@deprecated("Use 'new-prop' instead") in-out property <int> old-prop <=> new-prop;` — использование `inner.old-prop` в другом компоненте даёт `Warning: The property 'old-prop' has been deprecated: Use 'new-prop' instead`; использование внутри `Inner` — без warning.

**Warnings**: warning, не error — код компилируется. Предупреждает любое использование: чтение, присваивание, binding, alias `<=>`, анимация, вызов, установка handler'а. Объявивший компонент использует без warning. Помимо warning'а member работает как раньше.

Источник: docs/astro/src/content/docs/reference/language/deprecation.mdx — https://docs.slint.dev/latest/docs/slint/reference/language/deprecation.md

## Источники

Все — docs/astro/src/content/docs/reference/language/ репозитория slint-ui/slint, ветка master, коммит c841fb4 (2026-12-05); URL-шаблон https://docs.slint.dev/latest/docs/slint/reference/language/<имя>.md:

index.mdx, lexical-structure.mdx, source-files.mdx, file-structure.mdx, properties.mdx, bindings.mdx, two-way-bindings.mdx, callbacks.mdx, functions.mdx, expressions.mdx, statements.mdx, operators.mdx, type-conversions.mdx, structs-and-enums.mdx, globals.mdx, imports.mdx, exports.mdx, name-resolution.mdx, geometry.mdx, deprecation.mdx
