---
name: slint-guide-dev
description: Справочник по разработке UI на Slint — лучшие практики, кастомные контролы (композиция, states, анимации, глобальные callback'и), отладка, drag-and-drop, фокус, шрифты, переводы, UI-тестирование.
metadata:
  type: reference
---

Что здесь: выжимка раздела `guide/development` документации Slint (master c841fb4, в разработке 1.20.0) — практики, рецепты собственных виджетов, инструменты отладки, DragArea/DropArea, фокус, шрифты, i18n через `@tr`, UI-тестирование. Все примеры кода — из источников.

Когда читать: при создании/стилизации собственных виджетов в `spider`, отладке анимаций и производительности, добавлении drag-and-drop, фокуса, шрифтов, переводов и автотестов. Языковые основы — [slint-lang-concepts](slint-lang-concepts.md), динамика/коллбэки — [slint-lang-dynamics](slint-lang-dynamics.md), Rust API — [slint-rust-api](slint-rust-api.md), встроенные элементы — [slint-builtins](slint-builtins.md), порядок работы — [slint-agent-playbook](slint-agent-playbook.md), экспериментальные фичи — [slint-experimental](slint-experimental.md).

# Лучшие практики (Best Practices)

## Доступность (accessibility): accessible-role, accessible-label, accessible-action-default

При проектировании кастомных компонентов сразу объявляйте accessibility-свойства: как минимум роль, возможно метку и действия.

```slint
component CustomButton {
    // ...
    in property <string> text;

    accessible-role: button;
    accessible-label: self.text;
    accessible-action-default => { /* simulate click */ }
}
```

- Если компонент с ролью `text-input` оборачивает внутренний `TextInput` и сам описывает его текст — поставьте внутреннему `TextInput` `accessible-role: none`, чтобы скринридер не читал текст дважды. Компилятор выдаёт предупреждение, если роль остается у обоих.
- Инструменты: Windows — [Accessibility Insights](https://accessibilityinsights.io/docs/windows/overview/); macOS — [Accessibility Inspector](https://developer.apple.com/documentation/accessibility/accessibility-inspector) (требует сборки приложения как bundle).

## Разделяйте код, UI и ассеты

Рекомендуемая структура проекта:

```
my-project
├── src
│   ├── main.cpp / main.rs / main.js / main.py
│        <this is where your main business logic lives>
├── ui
    ├── app-window.slint <the entry point for your Slint UI>
    ├── <additional .slint files here>
    ├── images
        ├── logo.svg
        ├── highlight-marker.svg
        ├── <all your images go here>
```

## Переводы с самого начала

- Все пользовательские строки сразу оборачивайте в `@tr("...")`.
- Не склеивайте строки через `+` — используйте подстановки `{}`, чтобы переводчик мог менять порядок аргументов.

Плохо:

```slint
export component Example {
    property <string> name;

    Text {
        text: "Ink Level Controls"; // Oooops, forgot to mark as translatable
    }
    Text {
        text: @tr("Hello, ") + name; // Oooops, this is difficult to translate
    }
}
```

Хорошо:

```slint
export component Example {
    property <string> name;

    Text {
        text: @tr("Ink Level Controls");
    }
    Text {
        text: @tr("Hello, {}", name); // Good, now the translator can re-order
    }
}
```

Источник: docs/astro/src/content/docs/guide/development/best-practices.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/best-practices.md

# Собственные контролы (Custom Controls) — рецепты

## Базовый пример: кликабельная кнопка (import, component, :=, binding, callback)

```slint
import { VerticalBox, Button } from "std-widgets.slint";
export component Recipe inherits Window {
    in-out property <int> counter: 0;
    VerticalBox {
        button := Button {
            text: "Button, pressed " + root.counter + " times";
            clicked => {
                root.counter += 1;
            }
        }
    }
}
```

Приёмы языка (все из этого примера):
- `import` виджетов из `std-widgets.slint` и своих компонентов из других файлов; встроенные элементы (`Window`, `Rectangle`) импортировать не нужно.
- `component Recipe inherits Window` — объявление компонента с наследованием.
- Инстанцирование: `Имя { ... }`; именование элемента: `button := Button { ... }`.
- Свойства задаются через `:`; справа — binding-выражение (здесь конкатенация строк и `counter`).
- Свои свойства: `property <тип>`; обязательны тип, опциональны значение по умолчанию и спецификатор доступа `private` | `in` | `out` | `in-out`. `private` — по умолчанию, запрещает доступ снаружи.
- Callback-обработчик: `clicked => { ... }`.
- Bindings автоматически перевычисляются при изменении любой зависимости (binding `text` пересчитается при изменении `counter`).

## Реакция на клик в нативном коде: callback <=> callback

```slint
import { VerticalBox, Button } from "std-widgets.slint";
export component Recipe inherits Window {
    in-out property <int> counter: 0;
    callback button-pressed <=> button.clicked;
    VerticalBox {
        button := Button {
            text: "Button, pressed " + root.counter + " times";
        }
    }
}
```

- `<=>` связывает два callback'а: `button-pressed` <-> `button.clicked`.
- Корневой элемент главного компонента экспортирует все не-`private` свойства и callback'и в нативный код.
- В Slint `-` и `_` эквивалентны и взаимозаменяемы во всех идентификаторах; в нативном коде `-` заменяется на `_`.

Rust (для технических причин пример использует `export {Recipe}` в `slint!`; в реальном коде — весь Slint в макросе или внешний `.slint` + build script):

```rust
slint::slint!(#[edition = "1.20"] export { Recipe } from "button_native.slint";);

fn main() {
    let recipe = Recipe::new().unwrap();
    let recipe_weak = recipe.as_weak();
    recipe.on_button_pressed(move || {
        let recipe = recipe_weak.upgrade().unwrap();
        let mut value = recipe.get_counter();
        value = value + 1;
        recipe.set_counter(value);
    });
    recipe.run().unwrap();
}
```

Компилятор генерирует `struct Recipe` с геттерами/сеттерами (`get_counter`, `set_counter`) для каждого доступного свойства корня и функцией на каждый доступный callback (`on_button_pressed`). `Recipe` реализует трейт `slint::ComponentHandle`; компонент ведёт strong- и weak-счётчики, как `Rc`. `as_weak()` даёт weak-хэндл для перемещения в callback: strong-хэндл создал бы цикл (компонент владеет callback'ом, callback — захваченными переменными замыкания).

C++: `Recipe::create()`, `recipe->on_button_pressed(...)`, `get_counter`/`set_counter`; CMake-интеграция сама вызывает компилятор и генерирует `button_native.h`.
Python: наследование `slint.loader.recipe.Recipe`, декоратор `@slint.callback` связывает метод `button_pressed` с callback'ом `button-pressed`:

```python
import slint

class App(slint.loader.recipe.Recipe):
    @slint.callback
    def button_pressed(self):
        value = self.counter
        value = value + 1
        self.counter = value

app = App()
app.run()
```

## Синхронизация контролов через bindings + интерполяция `\{...}`

```slint
import { VerticalBox, Slider } from "std-widgets.slint";
export component Recipe inherits Window {
    VerticalBox {
        slider := Slider {
            maximum: 100;
        }
        Text {
            text: "Value: \{round(slider.value)}";
        }
    }
}
```

`\{...}` в строковом литерале — интерполяция: результат выражения рендерится как строка.

## Анимация позиции: animate x / animate y

```slint
import { CheckBox } from "std-widgets.slint";
export component Recipe inherits Window {
    width: 200px;
    height: 100px;

    rect := Rectangle {
        x:0;
        y: 5px;
        width: 40px;
        height: 40px;
        background: blue;
        animate x {
            duration: 500ms;
            easing: ease-in-out;
        }
    }


    CheckBox {
        y: 25px;
        text: "Align rect to the right";
        toggled => {
            if (self.checked) {
                 rect.x = parent.width - rect.width;
            } else {
                 rect.x = 0px;
            }
        }
    }
}
```

Лейауты позиционируют автоматически; вручную — через `x`, `y`, `width`, `height`. Блок `animate x` запускается при каждом изменении свойства — и когда callback присваивает значение, и когда меняется binding.

## Последовательность анимаций: delay

```slint
        animate y {
            duration: 250ms;
            delay: 500ms;
            easing: ease-in;
        }
```

`delay` запускает одну анимацию после другой (в примере `animate x` 500ms идёт первым, `y` — с задержкой 500ms).

## States: associate property values with states

```slint
import { HorizontalBox, VerticalBox, Button } from "std-widgets.slint";

component Circle inherits Rectangle {
    width: 30px;
    height: 30px;
    border-radius: root.width / 2;
    animate x { duration: 250ms; easing: ease-in; }
    animate y { duration: 250ms; easing: ease-in-out; }
    animate background { duration: 250ms; }
}

export component Recipe inherits Window {
    states [
        left-aligned when b1.pressed: {
            circle1.x: 0px; circle1.y: 40px; circle1.background: green;
            circle2.x: 0px; circle2.y: 0px; circle2.background: blue;
        }
        right-aligned when b2.pressed: {
            circle1.x: 170px; circle1.y: 70px; circle1.background: green;
            circle2.x: 170px; circle2.y: 00px; circle2.background: blue;
        }
    ]

    VerticalBox {
        HorizontalBox {
            max-height: self.min-height;
            b1 := Button {
                text: "State 1";
            }
            b2 := Button {
                text: "State 2";
            }
        }
        Rectangle {
            background: root.background.darker(20%);
            width: 200px;
            height: 100px;

            circle1 := Circle { y:0; background: green; x: 85px; }
            circle2 := Circle { background: green; x: 85px; y: 40px; }
        }
    }
}
```

Синтаксис: `states [ имя when условие: { присваивания свойств } ]`.

## Transitions: in / out при смене state

```slint
    states [
        left-aligned when b1.pressed: {
            circle1.x: 0px; circle1.y: 40px;
            circle2.x: 0px; circle2.y: 0px;
            in {
                animate circle1.x, circle2.x { duration: 250ms; }
            }
            out {
                animate circle1.x, circle2.x { duration: 500ms; }
            }
        }
        right-aligned when !b1.pressed: {
            circle1.x: 170px; circle1.y: 70px;
            circle2.x: 170px; circle2.y: 00px;
        }
    ]
```

`in` — анимация при входе в состояние, `out` — при выходе; в `animate` можно перечислять несколько свойств через запятую.

## Лейауты: VerticalBox, HorizontalBox, GridBox

```slint
import { VerticalBox, Button } from "std-widgets.slint";
export component Recipe inherits Window {
    VerticalBox {
        Button { text: "First"; }
        Button { text: "Second"; }
        Button { text: "Third"; }
    }
}
```

`HorizontalBox` — то же по горизонтали. Сетка:

```slint
import { GridBox, Button, Slider } from "std-widgets.slint";
export component Recipe inherits Window {
    GridBox {
        Row {
            Button { text: "First"; }
            Button { text: "Second"; }
        }
        Row {
            Button { text: "Third"; }
            Button { text: "Fourth"; }
        }
        Row {
            Slider {
                colspan: 2;
            }
        }
    }
}
```

## Глобальные callback'и: export global + pure callback

Глобальный синглтон для общей логики в нативном коде; может хранить и свойства, доступные нативному коду.

```slint
import { HorizontalBox, VerticalBox, LineEdit } from "std-widgets.slint";

export global Logic  {
    pure callback to-upper-case(string) -> string;
    // You can collect other global properties here
}

export component Recipe inherits Window {
    VerticalBox {
        input := LineEdit {
            text: "Text to be transformed";
        }
        HorizontalBox {
            Text { text: "Transformed:"; }
            // Callback invoked in binding expression
            Text {
                text: {
                    Logic.to-upper-case(input.text);
                }
            }
        }
    }
}
```

Rust:

```rust
fn main() {
    let recipe = Recipe::new().unwrap();
    recipe.global::<Logic>().on_to_upper_case(|string| {
        string.as_str().to_uppercase().into()
    });
    // ...
}
```

C++: `recipe->global<Logic>().on_to_upper_case([](slint::SharedString str) -> slint::SharedString { ... });`
JavaScript: `recipe.Logic.to_upper_case = (str) => str.toUpperCase();`
Python: `@slint.callback(global_name="Logic")` над методом `to_upper_case`.

## Кастомная кнопка: inherits Rectangle + TouchArea + псевдоклассы pressed/has-hover

```slint
component Button inherits Rectangle {
    in-out property text <=> txt.text;
    callback clicked <=> touch.clicked;
    border-radius: root.height / 2;
    border-width: 1px;
    border-color: root.background.darker(25%);
    background: touch.pressed ? #6b8282 : touch.has-hover ? #6c616c :  #456;
    height: txt.preferred-height * 1.33;
    min-width: txt.preferred-width + 20px;
    txt := Text {
        x: (parent.width - self.width)/2 + (touch.pressed ? 2px : 0);
        y: (parent.height - self.height)/2 + (touch.pressed ? 1px : 0);
        color: touch.pressed ? #fff : #eee;
    }
    touch := TouchArea { }
}

export component Recipe inherits Window {
    VerticalLayout {
        alignment: start;
        Button { text: "Button"; }
    }
}
```

Приёмы: проброс свойств/коллбэков наружу через `<=>` (`text <=> txt.text`, `clicked <=> touch.clicked`); визуальные состояния через `touch.pressed` / `touch.has-hover` в тернарниках; размер от предпочтительного размера текста (`txt.preferred-height * 1.33`, `min-width: txt.preferred-width + 20px`); эффект «вдавливания» сдвигом текста при нажатии.

## Кастомный ToggleSwitch

```slint
export component ToggleSwitch inherits Rectangle {
    callback toggled;
    in-out property <string> text;
    in-out property <bool> checked;
    in-out property<bool> enabled <=> touch-area.enabled;
    height: 20px;
    horizontal-stretch: 0;
    vertical-stretch: 0;

    HorizontalLayout {
        spacing: 8px;
        indicator := Rectangle {
            width: 40px;
            border-width: 1px;
            border-radius: root.height / 2;
            border-color: self.background.darker(25%);
            background: root.enabled ? (root.checked ? blue: white)  : white;
            animate background { duration: 100ms; }

            bubble := Rectangle {
                width: root.height - 8px;
                height: bubble.width;
                border-radius: bubble.height / 2;
                y: 4px;
                x: 4px + self.a * (indicator.width - bubble.width - 8px);
                property <float> a: root.checked ? 1 : 0;
                background: root.checked ? white : (root.enabled ? blue : gray);
                animate a, background { duration: 200ms; easing: ease;}
            }
        }

        Text {
            min-width: max(100px, self.preferred-width);
            text: root.text;
            vertical-alignment: center;
            color: root.enabled ? black : gray;
        }

    }

    touch-area := TouchArea {
        clicked => {
            if (root.enabled) {
                root.checked = !root.checked;
                root.toggled();
            }
        }
    }
}

export component Recipe inherits Window {
    VerticalLayout {
        alignment: start;
        ToggleSwitch { text: "Toggle me"; }
        ToggleSwitch { text: "Disabled"; enabled: false; }
    }
}
```

Приёмы: вспомогательное приватное свойство-драйвер анимации (`property <float> a: root.checked ? 1 : 0` + `animate a` — плавное движение «пузырька»); проброс `enabled <=> touch-area.enabled`; guard `if (root.enabled)` в `clicked`; `horizontal-stretch: 0; vertical-stretch: 0` против растягивания в лейауте.

## Кастомный слайдер, вариант 1: TouchArea на весь виджет

`TouchArea` покрывает весь виджет — тянуть можно из любой точки.

```slint
import { VerticalBox } from "std-widgets.slint";

export component MySlider inherits Rectangle {
    in-out property<float> maximum: 100;
    in-out property<float> minimum: 0;
    in-out property<float> value;

    min-height: 24px;
    min-width: 100px;
    horizontal-stretch: 1;
    vertical-stretch: 0;

    border-radius: root.height/2;
    background: touch.pressed ? #eee: #ddd;
    border-width: 1px;
    border-color: root.background.darker(25%);

    handle := Rectangle {
        width: self.height;
        height: parent.height;
        border-width: 3px;
        border-radius: self.height / 2;
        background: touch.pressed ? #f8f: touch.has-hover ? #66f : #0000ff;
        border-color: self.background.darker(15%);
        x: (root.width - handle.width) * (root.value - root.minimum)/(root.maximum - root.minimum);
    }
    touch := TouchArea {
        property <float> pressed-value;
        pointer-event(event) => {
            if (event.button == PointerEventButton.left && event.kind == PointerEventKind.down) {
                self.pressed-value = root.value;
            }
        }
        moved => {
            if (self.enabled && self.pressed) {
                root.value = max(root.minimum, min(root.maximum,
                    self.pressed-value + (touch.mouse-x - touch.pressed-x) * (root.maximum - root.minimum) / (root.width - handle.width)));

            }
        }
    }
}

export component Recipe inherits Window {
    VerticalBox {
        alignment: start;
        slider := MySlider { }
        Text {
            text: "Value: \{round(slider.value)}";
        }
    }
}
```

Приёмы: `pointer-event(event)` с проверкой `event.button == PointerEventButton.left && event.kind == PointerEventKind.down` запоминает значение на момент нажатия (`pressed-value`); в `moved` пересчёт по дельте `mouse-x - pressed-x` с клампом `max(min, min(max, ...))`; позиция хэндла — линейная функция `value` от `x: (root.width - handle.width) * (root.value - root.minimum)/(root.maximum - root.minimum)`.

## Кастомный слайдер, вариант 2: перетаскивание только за хэндл

TouchArea внутри хэндла и двигается вместе с ним; хэндл двигается только при клике на него.

```slint
    handle := Rectangle {
        width: self.height;
        height: parent.height;
        border-width: 3px;
        border-radius: self.height / 2;
        background: touch.pressed ? #f8f: touch.has-hover ? #66f : #0000ff;
        border-color: self.background.darker(15%);
        x: (root.width - handle.width) * (root.value - root.minimum)/(root.maximum - root.minimum);

        touch := TouchArea {
            moved => {
                if (self.enabled && self.pressed) {
                    root.value = max(root.minimum, min(root.maximum,
                        root.value + (self.mouse-x - self.pressed-x) * (root.maximum - root.minimum) / root.width));
                }
            }
        }
    }
```

(остальная часть `MySlider` — как в варианте 1).

## Кастомные табы: active-tab + clip + сдвиг страниц за край

Основа для собственного таб-виджета:

```slint
import { Button } from "std-widgets.slint";

export component Recipe inherits Window {
    preferred-height: 200px;
    in-out property <int> active-tab;
    VerticalLayout {
        tab_bar := HorizontalLayout {
            spacing: 3px;
            Button {
                text: "Red";
                clicked => { root.active-tab = 0; }
            }
            Button {
                text: "Blue";
                clicked => { root.active-tab = 1; }
            }
            Button {
                text: "Green";
                clicked => { root.active-tab = 2; }
            }
        }
        Rectangle {
            clip: true;
            Rectangle {
                background: red;
                x: root.active-tab == 0 ? 0 : root.active-tab < 0 ? - self.width - 1px : parent.width + 1px;
                animate x { duration: 125ms; easing: ease; }
            }
            Rectangle {
                background: blue;
                x: root.active-tab == 1 ? 0 : root.active-tab < 1 ? - self.width - 1px : parent.width + 1px;
                animate x { duration: 125ms; easing: ease; }
            }
            Rectangle {
                background: green;
                x: root.active-tab == 2 ? 0 : root.active-tab < 2 ? - self.width - 1px : parent.width + 1px;
                animate x { duration: 125ms; easing: ease; }
            }
        }
    }
}
```

Приём: `clip: true` на контейнере; неактивные страницы уезжают за левый/правый край (`- self.width - 1px` / `parent.width + 1px`), анимация `x` даёт слайд-переход.

## Кастомная таблица на ListView с ресайзом колонок

```slint
import { VerticalBox, ListView } from "std-widgets.slint";

component TableView inherits Rectangle {
    in property <[string]> columns;
    in property <[[string]]> values;

    private property <length> e: self.width / root.columns.length;
    private property <[length]> column_sizes: [
        root.e, root.e, root.e, /* ... повторяется 66 раз ... */
    ];

    VerticalBox {
        padding: 5px;
        HorizontalLayout {
            padding: 5px; spacing: 5px;
            vertical-stretch: 0;
            for title[idx] in root.columns : HorizontalLayout {
                width: root.column_sizes[idx];
                Text { overflow: elide; text: title; }
                Rectangle {
                    width: 1px;
                    background: gray;
                    TouchArea {
                        width: 10px;
                        x: (parent.width - self.width) / 2;
                        property <length> cached;
                        pointer-event(event) => {
                            if (event.button == PointerEventButton.left && event.kind == PointerEventKind.down) {
                                self.cached = root.column_sizes[idx];
                            }
                        }
                        moved => {
                            if (self.pressed) {
                                root.column_sizes[idx] += (self.mouse-x - self.pressed-x);
                                if (root.column_sizes[idx] < 0) {
                                    root.column_sizes[idx] = 0;
                                }
                            }
                        }
                        mouse-cursor: ew-resize;
                    }
                }
            }
        }
        ListView {
            for r in root.values : HorizontalLayout {
                padding: 5px;
                spacing: 5px;
                for t[idx] in r : HorizontalLayout {
                    width: root.column_sizes[idx];
                    Text { overflow: elide; text: t; }
                }
            }
        }
    }
}

export component Example inherits Window {
   TableView {
       columns: ["Device", "Mount Point", "Total", "Free"];
       values: [
            ["/dev/sda1", "/", "255GB", "82.2GB"] ,
            ["/dev/sda2", "/tmp", "60.5GB", "44.5GB"] ,
            ["/dev/sdb1", "/home", "255GB", "32.2GB"] ,
       ];
   }
}
```

Примечание: в источнике массив `column_sizes` буквально состоит из 66 повторов `root.e` (статический массив длин колонок). Приёмы: `for title[idx] in ...` с индексом; изменение элемента массива `root.column_sizes[idx] += ...`; узкий `TouchArea` (ширина 10px, центрированный) как «ручка» ресайза; `mouse-cursor: ew-resize`; `Text { overflow: elide; }`; вложенные `for` по `values: <[[string]]>` внутри `ListView`.

## Адаптивный интерфейс: breakpoints ( SideBar )

SideBar сворачивается, когда ширина родителя меньше break-point; по кнопке разворачивается. Синий `Splitter` позволяет менять ширину контейнера для проверки.

```slint
import { Button, Palette } from "std-widgets.slint";

export component SideBar inherits Rectangle {
    private property <bool> collapsed: root.reference-width < root.break-point;

    /// Defines the reference width to check `break-point`.
    in-out property <length> reference-width;

    /// If `reference-width` is less `break-point` the `SideBar` collapses.
    in-out property <length> break-point: 600px;

    /// Set the text of the expand button.
    in-out property <string> expand-button-text;

    width: 160px;

    container := Rectangle {
        private property <bool> expanded;

        width: parent.width;
        background: Palette.background.darker(0.2);

        VerticalLayout {
            padding: 2px;
            alignment: start;

            HorizontalLayout {
                alignment: start;

                if (root.collapsed) : Button {
                    checked: container.expanded;
                    text: root.expand-button-text;

                    clicked => {
                        container.expanded = !container.expanded;
                    }
                }
            }

            @children
        }

        states [
            expanded when container.expanded && root.collapsed : {
                width: 160px;

                in {
                    animate width { duration: 200ms; }
                }
                out {
                    animate width { duration: 200ms; }
                }
                in {
                        animate width { duration: 200ms; }
                }
                out {
                        animate width { duration: 200ms; }
                }
            }
        ]
    }

    states [
        collapsed when root.collapsed : {
            width: 62px;
        }
    ]
}

component Splitter inherits TouchArea {
    width: 4px;
    mouse-cursor: ew-resize;

    Rectangle {
        background: blue;
    }
}

export component SideBarTest inherits Window {
    preferred-width: 700px;
    min-height: 400px;
    background: gray;

    GridLayout {
        x: 0;
        width: splitter.x;

        Rectangle {
            height: 100%;
            col: 1;
            background: white;

            HorizontalLayout {
                padding: 8px;

                Text {
                    color: black;
                    text: "Content";
                }
            }
        }
        SideBar {
            col: 0;
            reference-width: parent.width;
            expand-button-text: "E";
        }
    }

    splitter := Splitter {
        x: root.width - self.width;
        height: 100%;

        moved => {
            self.x = min(root.width - self.width, max(400px, self.x + self.mouse-x - self.pressed-x));
        }
    }
}
```

Приёмы: вычисляемый `private property <bool> collapsed: root.reference-width < root.break-point`; `@children` — вставка дочерних элементов из места использования компонента; условный `if (root.collapsed) : Button`; `reference-width: parent.width`; сплиттер — `TouchArea` с `moved` и клампом позиции. В источнике блок `in`/`out` в state `expanded` продублирован (так в оригинале).

Источник: docs/astro/src/content/docs/guide/development/custom-controls.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/custom-controls.md

# Приёмы отладки (Debugging Techniques)

## debug() — печать значений свойств

Функция `debug()` печатает в stderr; поддерживает несколько аргументов и разные типы. Нескалярные типы (например, `struct`) обычно выводятся однострочным `json`.

```slint
TouchArea {
    moved => {
        // a single constant string argument
        debug("moved");

        // output: moved
    }

    pointer-event(event) => {
        // multiple variable arguments with different types
        debug(self.mouse-x, self.mouse-y, event);

        // output: 135(px) 402(px) { button: other, kind: move, modifiers: { alt: false, control: false, meta: false, shift: false } }
    }
}
```

## Переменные окружения для отладки

| Переменная | Значение | Что делает |
|---|---|---|
| `SLINT_SLOW_ANIMATIONS` | беззнаковое целое | Глобально замедляет все анимации в указанное число раз (`SLINT_SLOW_ANIMATIONS=4` — в 4 раза). Правки `.slint` и пересборка не нужны. |
| `SLINT_SCALE_FACTOR` | float | Пересчёт логических пикселей в физические (`SLINT_SCALE_FACTOR=2` — каждый логический пиксель рендерится 2x2). Применяется на уровне бэкенда, независимо от рендерера; поддерживается бэкендами winit и linuxkms. |
| `SLINT_DEBUG_PERFORMANCE` | опции через запятую | Инспекция frame rate (см. ниже). |

Опции `SLINT_DEBUG_PERFORMANCE` (нужна комбинация «метод измерения + метод отчёта»):
- `refresh_lazy` — FPS меряется только когда реально рендерится кадр (анимация, взаимодействие, изменение состояния). Без изменений — низкий FPS. Проверка лишних перерисовок: UI с мигающим раз в секунду курсором должен показывать FPS = 2.
- `refresh_full_speed` — UI перерисовывается непрерывно, даже без изменений (выше нагрузка). Поиск бутылочных горлышек; отключает partial rendering у software renderer.
- `console` — FPS печатается в stderr.
- `overlay` — FPS показывается как текст-оверлей поверх каждого окна.

Примеры: `SLINT_DEBUG_PERFORMANCE=refresh_full_speed,overlay`; `SLINT_DEBUG_PERFORMANCE=refresh_lazy,console,overlay`. Переменную надо выставить до запуска; на микроконтроллерах без std — на этапе компиляции.

## Тюнинг производительности рендеринга

- RenderDoc позволяет записывать вывод рендеринга и смотреть OpenGL/Vulkan-команды рендереров Slint.
- Правило: минимизировать число команд на кадр (в OpenGL — вызовы `glDrawArrays()` и `glDrawElementsInstanced*`).
- Градиенты мешают батчингу: столбики с `@linear-gradient(180deg, #f00 0%, #0f0)` — каждый прямоугольник отдельный draw call:

```slint
component BarChart inherits Rectangle {
    background: black;
    height: 150px;
    HorizontalLayout {
        spacing: 10px;
        for i in 5: Rectangle {
            height: 10px + i * 20px;
            width: 20px;
            background: @linear-gradient(180deg, #f00 0%, #0f0);
        }
    }
}
```

- У Skia-рендерера замена градиента на сплошной цвет батчит все вызовы в один. Если градиент нужен, но данные меняются редко — отрендерить весь чарт один раз в текстуру: `cache-rendering-hint: true` на самом `BarChart` (захватывает отдельные столбики). Злоупотребление повышает расход GPU-памяти и memory throughput.

Источник: docs/astro/src/content/docs/guide/development/debugging_techniques.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/debugging_techniques.md

# Drag and Drop: DragArea / DropArea / data-transfer

`DragArea` и `DropArea` перемещают данные между частями UI жестом drag-and-drop; там, где платформа поддерживает, `DropArea` принимает drop и из других приложений. Payload — значение типа `data-transfer`; в Slint-коде оно непрозрачное (opaque): создавать и читать только через callback'и, реализованные на хостовом языке.

## Пример

```slint
export global Api {
    pure callback string-to-transfer(string) -> data-transfer;
    pure callback transfer-to-string(data-transfer) -> string;
    pure callback can-drop(data-transfer) -> bool;
}

export component Example inherits Window {
    width: 300px;
    height: 200px;

    VerticalLayout {
        spacing: 8px;
        padding: 8px;

        Rectangle {
            background: #f0c000;
            DragArea {
                data: Api.string-to-transfer("Hello World");
                allow-copy: true;
            }
            Text { text: "Drag me"; }
        }

        Rectangle {
            background: drop.has-drag ? #80e080 : #a0a0a0;
            drop := DropArea {
                can-drop(event) => {
                    Api.can-drop(event.data) ? DragAction.copy : DragAction.none
                }
                dropped(event) => {
                    debug("Got: ", Api.transfer-to-string(event.data));
                    return event.proposed-action;
                }
            }
            Text { text: "Drop here"; }
        }
    }
}
```

- `can-drop` и `dropped` возвращают `DragAction`: `DragAction.copy`, `DragAction.move`, `DragAction.link` — принять с этим действием, `DragAction.none` — отклонить.
- `can-drop` выполняется во время hover (управляет курсором и `current-action`); `dropped` — при отпускании, возвращённое действие сообщается источнику через `drag-finished`.
- Подсветка цели: `drop.has-drag` (в примере меняет `background`).

## Действия перетаскивания (Drag actions)

- `DragArea` объявляет разрешённые действия: `allow-copy`, `allow-move`, `allow-link`. Хотя бы одно должно быть `true`; иначе drag никогда не стартует (компилятор предупреждает).
- Без модификаторов предлагаемое действие — первое разрешённое из порядка move, copy, link. Модификаторы запрашивают конкретное: Ctrl -> copy, Shift -> move, Ctrl+Shift -> link; на macOS — Command вместо Ctrl.
- Цель выбирает финальное действие в `can-drop` (hover) и `dropped` (итог); runtime ограничивает (clamps) каждое множество разрешённых действий источника. По завершении drop у источника срабатывает `drag-finished(action)` — источник «move» может удалить исходные данные.
- Выбранное действие на цели при hover доступно как `current-action` — для визуального фидбэка (курсор, иконка, подсветка).

```slint no-test
DragArea {
    data: Api.make-data();
    allow-copy: false;
    allow-move: true;
    // Dim the source while the drag is in flight.
    opacity: self.dragging ? 0.4 : 1.0;
    drag-finished(action) => {
        if action == DragAction.move {
            Api.remove-source();
        }
    }
}

DropArea {
    // Accept the action the user is asking for; the runtime clamps it to what the source allows.
    can-drop(event) => event.proposed-action;
    dropped(event) => {
        Api.accept-drop(event.data);
        return event.proposed-action;
    }
}
```

## Реализация callback'ов payload в Rust

```rust
fn main() {
    let app = Example::new();
    // For simple plain text and image transfers, a simple conversion is supplied
    // which handles the common case.
    let api = app.global::<Api>();
    api.on_string_to_transfer(Into::into);
    // A helper for reading plain text from a `DataTransfer` is also supplied.
    api.on_transfer_to_string(|data| data.plain_text().unwrap_or_default());
    api.on_can_drop(|data| {
        // This helper abstracts over various "plain text" MIME types
        data.has_plain_text()
    });
    // ...
}
```

(C++: `slint::DataTransfer(text)`, `data.plain_text().value_or("")`, `data.has_plain_text()`; JS: `new slint.DataTransfer()`, `transfer.plainText`, `data.hasPlainText`; Python: `DataTransfer()`, `transfer.plain_text`, `data.has_plain_text` с `@slint.callback(global_name="Api", name="...")`.)

Источник: docs/astro/src/content/docs/guide/development/drag-and-drop.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/drag-and-drop.md

# Фокус: focus(), clear-focus(), forward-focus

Элементы вроде `TextInput` принимают ввод с мыши/пальца и клавиатурные события; для этого им нужен фокус — виден через out-свойство `has-focus`.

Установить фокус вручную — `focus()`:

```slint
import { Button } from "std-widgets.slint";

export component App inherits Window {
    VerticalLayout {
        alignment: start;
        Button {
            text: "press me";
            clicked => { input.focus(); }
        }
        input := TextInput {
            text: "I am a text input field";
        }
    }
}
```

Снять фокус — `clear-focus()`:

```slint
        Button {
            text: "press me";
            clicked => { input.clear-focus(); }
        }
```

После `clear-focus()` клавиатурный ввод в окно отбрасывается, пока какой-нибудь элемент снова не получит фокус явно: вызовом `focus()`, кликом пользователя или Tab (находится первый focusable-элемент).

Если `TextInput` обёрнут в компонент, пробросьте активацию фокуса свойством `forward-focus`:

```slint
import { Button } from "std-widgets.slint";

component LabeledInput inherits GridLayout {
    forward-focus: input;
    Row {
        Text {
            text: "Input Label:";
        }
        input := TextInput {}
    }
}

export component App inherits Window {
    GridLayout {
        Button {
            text: "press me";
            clicked => { label.focus(); }
        }
        label := LabeledInput {
        }
    }
}
```

`forward-focus` на `Window` или `PopupWindow` делает указанный элемент получателем фокуса при первом фокусе окна — initial focus element.

Источник: docs/astro/src/content/docs/guide/development/focus.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/focus.md

# Шрифты: font-*, default-font-*, импорт .ttf/.ttc/.otf

- Свойства с префиксом `font-` (`font-family`, `font-size`, `font-weight`) на `Text`/`TextInput` выбирают шрифт. Незаданные — берутся из окружающего `Window` (`default-font-family` и другие `default-font-`).
- Шрифты берутся из системы автоматически. Свои шрифты — TrueType (`.ttf`), коллекция TrueType (`.ttc`) или OpenType (`.otf`) — подключаются `import`-ом в .slint; семейства становятся глобально доступными для `font-family`.

```slint no-test
import "./NotoSans-Regular.ttf";

export component Example inherits Window {
    default-font-family: "Noto Sans";

    Text {
        text: "Hello World";
    }
}
```

## Встраивание на embedded/bare-metal

На targets с software renderer и без ОС системных шрифтов нет — каждый используемый шрифт встраивайте через `import`. Управление — настройкой resource-embedding компилятора:
- Rust: `CompilerConfiguration::embed_resources(EmbedResourcesKind::EmbedForSoftwareRenderer)` в build script.
- C++: CMake target property `SLINT_EMBED_RESOURCES` (или cache-переменная `DEFAULT_SLINT_EMBED_RESOURCES`) = `embed-for-software-renderer`.

Глифы пре-рендерятся в тех pixel sizes, что использованы в `.slint`. Если размеры известны только в run-time — задайте при компиляции `SLINT_FONT_SIZES` (список через запятую, например `SLINT_FONT_SIZES=12,16,24`).

Экономия flash-памяти: глифы как Signed Distance Fields (SDF) вместо пре-рендеренных битмапов (чуть хуже качество, меньше размер):
- Rust: `CompilerConfiguration::with_sdf_fonts()` — требует Cargo feature `sdf-fonts`.
- C++: `SLINT_EMBED_RESOURCES=embed-for-software-renderer-with-sdf` — требует feature `SLINT_FEATURE_SDF_FONTS`.

На targets с ОС: Cargo feature `software-renderer-systemfonts` позволяет software renderer использовать системные шрифты.

Источник: docs/astro/src/content/docs/guide/development/fonts.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/fonts.md

# Переводы: @tr, slint-tr-extractor, gettext, bundled

Предварительно: `cargo install --locked slint-tr-extractor` — инструмент извлечения переводимых строк из `.slint`.

Два пути: runtime-переводы через `gettext` или упаковка переводов в исполняемый файл (для платформ, где gettext недоступен/непрактичен, напр. WASM, микроконтроллеры).

Шаги:
1. Разметить строки макросом `@tr()`.
2. `slint-tr-extractor` — извлечь строки в `.pot`.
3. Сторонним инструментом перевести в `.po` для каждого языка.
4. (только runtime gettext) сконвертировать `.po` в `.mo` через gettext `msgfmt`.
5. (только bundled) настроить бандлинг при сборке.
6. Выбрать перевод по локали через Slint API.

## Аннотирование: @tr — форматирование, плюрализация, контексты

Первый аргумент — обязательно plain string literal.

```slint
export component Example {
    property <string> name;
    Text {
        text: @tr("Hello, {}", name);
    }
}
```

Форматирование:
- Каждый `{}` замещается соответствующим аргументом по порядку; `{0}`, `{1}` — явная позиция (zero-based). Позиционные и непозиционные плейсхолдеры нельзя смешивать в одной строке. Перевод может использовать позиционные, даже если исходная строка — нет.
- Литеральные `{`/`}` удваиваются: `{{`, `}}`.
- Ошибки: незакрытый плейсхолдер, неэкранированная одиночная `{`/`}`, плейсхолдеров больше, чем аргументов.

Плюрализация — `|` между двумя литералами и `%` перед выражением-счётчиком:

```slint no-test
@tr("I have {n} item" | "I have {n} items" % count)
```

Обе стороны `|` — plain string literals; счётчик конвертируется в `int`; `{n}` — только в плюральной форме; остальные плейсхолдеры ссылаются на аргументы после счётчика:

```slint
export component Example inherits Text {
    in property <int> score;
    in property <int> name;
    text: @tr("Hello {0}, you have one point" | "Hello {0}, you have {n} points" % score, name);
}
```

Контексты — disambiguation одинаковых исходных строк: plain string literal + `=>` перед format string:

```slint
export component MenuItem {
    property <string> name: @tr("Default Name"); // context: `MenuItem`
    property <string> tooltip: @tr("ToolTip" => "ToolTip for {}", name); // context: `ToolTip`
}
```

Без явного контекста по умолчанию берётся имя объемлющего компонента. Чтобы отключить это поведение: флаг `--no-default-translation-context` у `slint-tr-extractor` И тот же параметр компилятору Slint — Rust: `slint_build::CompilerConfiguration::with_default_translation_context(slint_build::DefaultTranslationContext::None)` (или `slint_interpreter::Compiler::set_default_translation_context(slint_interpreter::DefaultTranslationContext::None)` для slint-interpreter); C++: CMake target property `SLINT_NO_DEFAULT_TRANSLATION_CONTEXT`.

## Извлечение строк

С project-файлом (или его каталогом) — берёт главный файл и все импорты с учётом include/library путей:

```sh
slint-tr-extractor -o MY_PROJECT.pot .
```

Иначе — перечислить все .slint:

```sh
find -name \*.slint | xargs slint-tr-extractor -o MY_PROJECT.pot
```

`.pot` — gettext-шаблон. Имя проекта (влияет на lookup переводов — см. domain ниже) задаётся именем `.pot`.

## Перевод строк

`.po` создаётся из `.pot` (форматы идентичны): вручную или `msginit`. Рекомендуемые инструменты: poedit, OmegaT, Lokalize, Transifex (web).

## Runtime-переводы с gettext

Иерархия каталогов message catalogs:

```
dir_name/
  locale/  e.g. fr, en, de
    LC_MESSAGES/
      domain_name.mo
```

- `dir_name` — базовый каталог (любой); `locale` — локаль пользователя (обычно из переменных окружения ОС); `domain_name` — зависит от языка хоста.

Конвертация: `msgfmt translation.po -o translation.mo`.

Rust: включить feature `gettext` крейта `slint`; `domain_name` = package name из `Cargo.toml` (обычно = имя крейта):

```rust
slint::init_translations!(concat!(env!("CARGO_MANIFEST_DIR"), "/lang/"));
```

Пример: `name = "gallery"` в Cargo.toml, локаль `fr` -> Slint ищет `lang/fr/LC_MESSAGES/gallery.mo`.

C++: CMake option `SLINT_FEATURE_GETTEXT`; `domain_name` = имя CMake target; привязка домена стандартным gettext:

```cmake
find_package(Intl)
if(Intl_FOUND)
    target_compile_definitions(my_application PRIVATE HAVE_GETTEXT SRC_DIR="${CMAKE_CURRENT_SOURCE_DIR}")
    target_link_libraries(my_application PRIVATE Intl::Intl)
endif()
```

```c++
#ifdef HAVE_GETTEXT
#    include <locale>
#    include <libintl.h>
#endif

int main()
{
#ifdef HAVE_GETTEXT
    bindtextdomain("my_application", SRC_DIR "/lang/");
    std::locale::global(std::locale(""));
#endif
   //...
}
```

Пример: локаль `fr` -> ищется `my_application.mo` в `lang/fr/LC_MESSAGES/`.

## Bundled-переводы (в бинарник)

Иерархия исходников: `path/<lang>/LC_MESSAGES/<domain>.po`.

Rust (build.rs), `<domain>` = имя крейта:

```rust
let config = slint_build::CompilerConfiguration::new()
    .with_bundled_translations("path/to/translations");
slint_build::compile_with_config("path/to/main-ui.slint", config).unwrap();
```

C++, `<domain>` = имя cmake target:

```cmake
set_property(TARGET my_application PROPERTY SLINT_BUNDLE_TRANSLATIONS "${CMAKE_CURRENT_SOURCE_DIR}/lang")
```

Выбор перевода: со feature `std` язык определяется по локали автоматически (если bundled-язык совпал с локалью). Смена в run-time: Rust/C++ — `slint::select_bundled_translation`; Python — `slint.init_translations()`.

## Превью переводов: slint-viewer

При сборке slint-viewer включите feature `gettext`; опции `--translation-domain` и `--translation-dir` загружают переводы для превью.

## Десятичный разделитель

Конверсии `float` <-> `string` используют десятичный разделитель локали (например, запятая в немецкой). Текущий — свойство `Platform.decimal-separator` (по умолчанию точка `.`). При bundled-переводах разделитель каждого языка определяется на этапе компиляции и бандлится: выбор перевода выбирает и его разделитель. С `gettext` — из системной локали.

Источник: docs/astro/src/content/docs/guide/development/translations.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/translations.md

# UI-тестирование: Slint UI Testing

- [Slint UI Testing](https://testing.slint.dev) — автоматизированные system-тесты приложения: запуск локально или на удалённой машине по SSH; тесты находят элементы UI, триггерят действия (клик по кнопке) и проверяют результат.
- Тесты пишутся на Python независимо от языка приложения (примеры для Rust, C++, Node.js, Python — https://github.com/slint-ui/ui-testing-examples).
- Статус: платный add-on к лицензии Slint; на pricing-странице значится как `GUI Test Framework`.

Источник: docs/astro/src/content/docs/guide/development/ui-testing.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/ui-testing.md

# Источники

- docs/astro/src/content/docs/guide/development/best-practices.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/best-practices.md
- docs/astro/src/content/docs/guide/development/custom-controls.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/custom-controls.md
- docs/astro/src/content/docs/guide/development/debugging_techniques.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/debugging_techniques.md
- docs/astro/src/content/docs/guide/development/drag-and-drop.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/drag-and-drop.md
- docs/astro/src/content/docs/guide/development/focus.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/focus.md
- docs/astro/src/content/docs/guide/development/fonts.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/fonts.md
- docs/astro/src/content/docs/guide/development/translations.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/translations.md
- docs/astro/src/content/docs/guide/development/ui-testing.mdx — https://docs.slint.dev/latest/docs/slint/guide/development/ui-testing.md
