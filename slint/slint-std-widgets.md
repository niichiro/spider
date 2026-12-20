---
name: slint-std-widgets
description: Справочник по библиотеке std-widgets Slint — все виджеты, свойства, callbacks, функции, стили, глобальные Palette/StyleMetrics, layout-боксы и struct Date/Time.
metadata:
  type: reference
---

# Slint std-widgets

**Что здесь:** полный API-справочник виджетов из `"std-widgets.slint"` (v1.20.0-dev, master c841fb4): свойства с типами и дефолтами, callbacks, функции, стили и их выбор, глобальные `Palette`/`StyleMetrics`, layout-боксы, представления, пикеры, struct `Date`/`Time`.

**Когда читать:** перед любой работой с UI в «spider» — выбор виджетов, «какое свойство/callback у X», работа со стилями. См. также [slint-builtins](slint-builtins.md) (базовые элементы и типы), [slint-window-layouts](slint-window-layouts.md) (layouts без темы), [slint-material](slint-material.md) (стиль Material), [slint-rust-data](slint-rust-data.md) (модели из Rust).

## Сводная таблица: виджет → назначение

| Виджет | Назначение |
|---|---|
| `Button` | Простая кнопка с `text`/`icon`, `checkable` |
| `StandardButton` | Кнопка с предопределённым `kind` (ok, cancel, …), текст/иконка от стиля |
| `CheckBox` | Выбор/снятие значения в списке опций |
| `Switch` | Переключатель on/off |
| `RadioButton` (в `RadioGroup`) | Один вариант из группы; выбран ровно один |
| `ComboBox` | Кнопка с popup выбора значения из `model` |
| `Slider` | Ползунок выбора числа в диапазоне |
| `SpinBox` | Ввод целого числа с шагом и границами |
| `ProgressIndicator` | Индикатор выполнения (полоса) |
| `Spinner` | Индикатор выполнения (круглый; те же свойства, что у `ProgressIndicator`) |
| `LineEdit` | Ввод одной строки текста |
| `TextEdit` | Многострочный ввод текста |
| `ScrollView` | Прокручиваемая область для произвольного контента |
| `ListView` | Список с `for`-делегатом; инстанцируются только видимые элементы |
| `StandardListView` | `ListView` с готовым делегатом и `model` из `StandardListViewItem` |
| `StandardTableView` | Таблица: `columns` (`TableColumn`), `rows` (`StandardListViewItem`), сортировка |
| `TabWidget` | Контейнер вкладок (`Tab`, видима одна) |
| `GroupBox` | Контейнер с общим заголовком |
| `HorizontalBox` / `VerticalBox` | `HorizontalLayout`/`VerticalLayout` с padding/spacing от темы |
| `GridBox` | `GridLayout` с padding/spacing от темы |
| `DatePickerPopup` | Popup выбора даты |
| `TimePickerPopup` | Popup выбора времени (24h или AM/PM) |
| `AboutSlint` | Бейдж «Made with Slint» |
| `Palette` (global) | Цвета текущего стиля |
| `StyleMetrics` (global) | Метрики стиля (spacing/padding) |

## Импорт и общие положения

Все виджеты импортируются из `"std-widgets.slint"`:

```slint
import { Palette, HorizontalBox } from "std-widgets.slint";

export component MyCustomWidget {
    Rectangle {
        background: Palette.control-background;

        HorizontalBox {
            label := Text { color: Palette.control-foreground; }
        }
    }
}
```

- Внешний вид зависит от выбранного стиля (см. «Стили»). Если стиль не выбран — `fluent` по умолчанию на всех платформах.
- Все виджеты поддерживают все properties, общие для builtin-элементов (см. [slint-builtins](slint-builtins.md)).

Источник: docs/astro/src/content/docs/reference/std-widgets/overview.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/overview.md

## Стили

| Style Name | Light Variant | Dark Variant | Описание |
|---|---|---|---|
| `fluent` | `fluent-light` | `fluent-dark` | Стиль **Fluent** (Fluent Design System, Microsoft) |
| `material` | `material-light` | `material-dark` | Стиль **Material** (Material Design m3); см. [slint-material](slint-material.md) |
| `cupertino` | `cupertino-light` | `cupertino-dark` | Эмуляция стиля macOS |
| `cosmic` | `cosmic-light` | `cosmic-dark` | Эмуляция стиля Cosmic Desktop (pop-os) |
| `qt` | — | — | Рендер через Qt; требует установленного Qt |
| `native` | — | — | Алиас по платформе: `cupertino` на macOS, `fluent` на Windows, `material` на Android, `qt` на linux (если Qt доступен), иначе `fluent` |

- По умолчанию стиль автоматически подстраивается под системную тему dark/light; явный `-light`/`-dark` вариант переопределяет её.
- Стиль определяется на этапе компиляции. Если не выбран — `fluent` на всех платформах.
- Выбор: build-конфигурация или переменная окружения `SLINT_STYLE`.
- Rust: `SLINT_STYLE` до компиляции; `slint_build` — `slint_build::compile_with_config()`; `slint_interpreter` — `slint_interpreter::ComponentCompiler::set_style()`.
- C++: CMake cache-переменная `SLINT_STYLE` (`cmake -DSLINT_STYLE="material" /path/to/source`).
- NodeJS: свойство `style` в `LoadFileOptions` для `loadFile`.
- Python: `os.environ["SLINT_STYLE"] = "material"` (или `os.environ.setdefault`) в начале скрипта.
- `slint-viewer`: `SLINT_STYLE` или аргумент `--style`.
- VS Code extension: настройка Extensions > Slint > Preview:Style.
- Generic LSP: `SLINT_STYLE` перед запуском или аргумент `--style`.

Использование свойств стиля в своих компонентах — глобальные `Palette` и `StyleMetrics`:

```slint
import { Palette, StyleMetrics } from "std-widgets.slint";

export component Example inherits Window {
    Rectangle {
        border-radius: StyleMetrics.layout-padding;
        border-width: 2px;
        border-color: Palette.border;
        background: Palette.background;
    }
}
```

Если конкретное свойство недоступно, стиль определяют через `Platform.style-name`:

```slint
border-radius: Platform.style-name == "fluent" ? 4px : 2px;
```

Источник: docs/astro/src/content/docs/reference/std-widgets/style.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/style.md

## Button

Простая кнопка; распространённые типы — также через `StandardButton`.

```slint
import { Button, VerticalBox } from "std-widgets.slint";
export component Example inherits Window {
    VerticalBox {
        label := Text { text: "Button not clicked"; }
        Button {
            text: "Click Me";
            clicked => { label.text = " Button clicked"; }
        }
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `checkable` | `bool` | `false` | Может ли кнопка быть checkable; разрешает `checked` стать `true` |
| `checked` | `bool` | `false` (in-out) | Нажата ли (checked); требует `checkable: true` |
| `enabled` | `bool` | `true` | При `false` нельзя нажать |
| `has-focus` | `bool` | (out) | `true` при keyboard focus |
| `icon` | `image` | — | Изображение в кнопке; не все стили поддерживают иконки |
| `icon-size` | `length` | зависит от стиля | Размер иконки; кнопка растёт под крупную иконку |
| `pressed` | `bool` | (out) | `true`, когда кнопка нажата |
| `text` | `string` | — | Текст кнопки |
| `primary` | `bool` | `false` | `true` — основной акцентный цвет |
| `colorize-icon` | `bool` | `false` | `true` — иконка окрашивается в цвет текста кнопки |

Callback: `clicked()` — палец или левая кнопка мыши нажаты и отпущены на элементе.

Источник: docs/astro/src/content/docs/reference/std-widgets/basic-widgets/button.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/basic-widgets/button.md

## CheckBox

Выбор/снятие значений в списке опций; для действий on/off — `Switch`.

```slint
import { CheckBox } from "std-widgets.slint";
export component Example inherits Window {
    CheckBox {
        text: "Hello World";
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `checked` | `bool` | `false` (in-out) | Отмечен ли |
| `enabled` | `bool` | `true` | При `false` нельзя нажать |
| `font-size` | `length` | — | Размер шрифта подписи |
| `font-weight` | `int` | — | Вес шрифта подписи |
| `has-focus` | `bool` | (out) | `true` при keyboard focus |
| `text` | `string` | — | Текст рядом с checkbox |

Callback: `toggled()` — значение изменилось.

Источник: docs/astro/src/content/docs/reference/std-widgets/basic-widgets/checkbox.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/basic-widgets/checkbox.md

## ComboBox

Кнопка, открывающая popup выбора значения.

```slint
import { ComboBox } from "std-widgets.slint";
export component Example inherits Window {
    ComboBox {
        model: ["first", "second", "third"];
        current-value: "first";
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `current-index` | `int` | `0` (in-out) | Индекс выбранного значения |
| `current-value` | `string` | `""` (in-out) | Выбранный текст |
| `enabled` | `bool` | `true` | При `false` нельзя взаимодействовать |
| `has-focus` | `bool` | (out) | `true` при keyboard focus |
| `model` | `[string]` | `[]` | Список возможных значений |

Семантика:
- Запись в `current-value` (host-код, декларативно, из `.slint`) ищет значение в `model` и двигает `current-index` на первую совпавшую строку. Не найдено — выделение сбрасывается (`current-index` = `-1`, `current-value` = `""`), как при `current-index` вне диапазона. Позиция известна — писать `current-index` напрямую.
- Поиск выполняется только если запись реально меняет `current-value`; запись уже установленного значения (в т.ч. при дубликатах в `model`) — no-op.
- При установке `model` `ComboBox` пытается сохранить `current-index`; если он больше длины новой модели — становится последним элементом.

Callback: `selected(string)` — пользователь выбрал значение; аргумент — выбранное значение.

Источник: docs/astro/src/content/docs/reference/std-widgets/basic-widgets/combobox.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/basic-widgets/combobox.md

## ProgressIndicator

Информирует о статусе длительной операции (например, загрузка из сети).

```slint
import { ProgressIndicator } from "std-widgets.slint";
export component Example inherits Window {
    ProgressIndicator {
        width: 90%;
        height: parent.height;
        progress: 80%;
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `indeterminate` | `bool` | `false` | `true`, если прогресс нельзя выразить числом |
| `progress` | `float` | `0` | Процент выполнения 0–1; значения вне диапазона обрезаются (capped) |

Источник: docs/astro/src/content/docs/reference/std-widgets/basic-widgets/progressindicator.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/basic-widgets/progressindicator.md

## RadioGroup

Группа радио-кнопок: пользователь выбирает ровно одну опцию. Принимает только детей `RadioButton` (статически или через единственный `for`). `if` внутри не поддерживается; `for` должен быть единственным ребёнком.

```slint
import { RadioGroup } from "std-widgets.slint";
export component Example inherits Window {
    RadioGroup {
        title: "Target Platform";
        RadioButton { text: "Desktop"; }
        RadioButton { text: "Mobile"; }
        RadioButton { text: "Embedded"; }
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `current-value` | `string` | (out) | `text` выбранного `RadioButton`. Смена из host-кода — установить целевой кнопке `checked = true` (обычно через `checked <=> model.field`) |
| `enabled` | `bool` | `true` | При `false` группа и кнопки не реагируют на ввод |
| `has-focus` | `bool` | (out) | `true`, пока любая кнопка группы имеет keyboard focus |
| `title` | `string` | `""` | Опциональная подпись над группой; пустая — не показывается |
| `orientation` | `enum Orientation` | `vertical` | `vertical` — стопкой, `horizontal` — в один ряд |

Callback: `selected(value: string)` — выбрана другая опция; аргумент — `text` новой записи.

### RadioButton (псевдо-элемент, только внутри RadioGroup)

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `text` | `string` | `""` | Подпись рядом с индикатором |
| `enabled` | `bool` | `true` | При `false` нельзя выбрать; кнопка видима |
| `checked` | `bool` | `false` (in-out) | `true` — текущая выбранная кнопка. По умолчанию следует за выделением группы. `checked = true` извне выбирает кнопку на следующей итерации event loop, предыдущая снимается. `checked = false` у выбранной откатывается — не более одного выделения. Программное выделение у disabled-кнопки отклоняется |

Биндинги `checked`: two-way (`checked <=> model.field`) — полная синхронизация, в т.ч. в `for` по модели. One-way (`checked: cond`) — работает для начального состояния и реактивен, пока не выбрана другая кнопка: тогда группа пишет `checked = false` и биндинг разрывается; для меняющегося `cond` предпочитать `<=>`.

Callback RadioButton: `toggled()` — `checked` этой кнопки изменился (выделение получено или утеряно).

Динамические кнопки (`for` — единственный ребёнок, смешение со статическими не поддерживается):

```slint
RadioGroup {
    for m in [{ name: "Mobile", checked: false }, { name: "Desktop", checked: true }]:
        RadioButton { text: m.name; checked <=> m.checked; }
}
```

Источник: docs/astro/src/content/docs/reference/std-widgets/basic-widgets/radiogroup.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/basic-widgets/radiogroup.md

## Slider

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `enabled` | `bool` | `true` | При `false` нельзя взаимодействовать |
| `has-focus` | `bool` | (out) | `true` при фокусе |
| `value` | `float` | `0` (in-out) | Значение; дефолт — минимум |
| `step` | `float` | `1` | Шаг при нажатии стрелок |
| `minimum` | `float` | `0` | Минимум |
| `maximum` | `float` | `100` | Максимум |
| `orientation` | `enum Orientation` | `horizontal` | vertical или horizontal |

Callbacks: `changed(float)` — значение изменилось; `released(float)` — пользователь завершил изменение (knob отпущен или стрелки клавиатуры отпущены).

```slint
import { Slider, VerticalBox } from "std-widgets.slint";
export component Example inherits Window {
    VerticalBox {
        alignment: center;
        Slider { value: 42; }
    }
}
```

Источник: docs/astro/src/content/docs/reference/std-widgets/basic-widgets/slider.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/basic-widgets/slider.md

## SpinBox

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `enabled` | `bool` | `true` | При `false` нельзя взаимодействовать |
| `has-focus` | `bool` | (out) | `true` при фокусе |
| `value` | `int` | `0` (in-out) | Значение; дефолт — минимум |
| `minimum` | `int` | `0` | Минимум |
| `maximum` | `int` | `100` | Максимум |
| `read-only` | `bool` | `false` | При `true` пользователь не может менять значение |
| `step-size` | `int` | `1` | Шаг инкремента/декремента `value` |
| `horizontal-alignment` | `enum TextHorizontalAlignment` | `left` | Горизонтальное выравнивание текста |

Callback: `edited(int)` — значение изменено пользователем.

```slint
SpinBox { value: 42; }
```

Источник: docs/astro/src/content/docs/reference/std-widgets/basic-widgets/spinbox.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/basic-widgets/spinbox.md

## Spinner

Информирует о статусе длительной операции; те же свойства, что `ProgressIndicator`, но другая форма (круглый).

```slint
import { Spinner } from "std-widgets.slint";
export component Example inherits Window {
    width: 80px;
    height: 80px;
    Spinner { progress: 50%; }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `indeterminate` | `bool` | `false` | `true`, если прогресс нельзя выразить числом |
| `progress` | `float` | `0` | Процент выполнения 0–1; вне диапазона — обрезается |

Источник: docs/astro/src/content/docs/reference/std-widgets/basic-widgets/spinner.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/basic-widgets/spinner.md

## StandardButton

Как кнопка, но вместо `text`/`icon` — предопределённый `kind`; текст и иконка зависят от стиля.

```slint
import { StandardButton, VerticalBox } from "std-widgets.slint";
export component Example inherits Window {
  VerticalBox {
    StandardButton { kind: ok; }
    StandardButton { kind: apply; }
    StandardButton { kind: cancel; }
  }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `enabled` | `bool` | `true` | При `false` нельзя нажать |
| `has-focus` | `bool` | (out) | `true` при фокусе |
| `kind` | `enum StandardButtonKind` | `ok` | Один из: `ok`, `cancel`, `apply`, `close`, `reset`, `help`, `yes`, `no`, `abort`, `retry`, `ignore` |
| `primary` | `bool` | `false` | `true` — основной акцентный цвет |
| `pressed` | `bool` | (out) | `true`, когда нажата |

Callback: `clicked()` — клик (нажатие и отпускание на элементе).

Источник: docs/astro/src/content/docs/reference/std-widgets/basic-widgets/standardbutton.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/basic-widgets/standardbutton.md

## Switch

Физический переключатель on/off; для выбора значений в списке — `CheckBox`.

```slint
import { Switch } from "std-widgets.slint";
export component Example inherits Window {
    Switch { text: "Hello World"; }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `checked` | `bool` | `false` (in-out) | Включён ли |
| `enabled` | `bool` | `true` | При `false` нельзя нажать |
| `has-focus` | `bool` | (out) | `true` при keyboard focus |
| `text` | `string` | — | Текст рядом с переключателем |

Callback: `toggled()` — значение изменилось.

Источник: docs/astro/src/content/docs/reference/std-widgets/basic-widgets/switch.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/basic-widgets/switch.md

## Palette (global)

Глобальный синглтон для кастомных виджетов в цветах выбранного стиля (fluent, cupertino, material, qt). Все кисти — `out`.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `background` | `brush` | (out) | Фон по умолчанию; если не подходит более специализированная кисть |
| `foreground` | `brush` | (out) | Передний план для контента на `background` |
| `alternate-background` | `brush` | (out) | Альтернативный фон: текстовые поля ввода, панели вроде side bar |
| `alternate-foreground` | `brush` | (out) | Передний план на `alternate-background` |
| `control-background` | `brush` | (out) | Фон контролов (push buttons, combo boxes и т.п.) |
| `control-foreground` | `brush` | (out) | Передний план на `control-background` |
| `accent-background` | `brush` | (out) | Фон выделенных контролов (primary buttons) |
| `accent-foreground` | `brush` | (out) | Передний план на `accent-background` |
| `selection-background` | `brush` | (out) | Фон выделения (например, выделения текста) |
| `selection-foreground` | `brush` | (out) | Передний план на `selection-background` |
| `border` | `brush` | (out) | Границы: сепараторы и рамки виджетов |
| `color-scheme` | `enum ColorScheme` | (in-out) | Чтение — текущая цветовая схема палитры; запись — принудительная dark/light. Поддерживают все стили, кроме Qt |

Источник: docs/astro/src/content/docs/reference/std-widgets/globals/palette.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/globals/palette.md

## StyleMetrics (global)

Глобальный синглтон для кастомных виджетов с метриками выбранного стиля.

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `layout-spacing` | `length` | (out) | Default layout spacing; используется также `VerticalBox`, `HorizontalBox`, `GridBox` |
| `layout-padding` | `length` | (out) | Default layout padding; используется также `VerticalBox`, `HorizontalBox`, `GridBox` |

Источник: docs/astro/src/content/docs/reference/std-widgets/globals/stylemetrics.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/globals/stylemetrics.md

## HorizontalBox

`HorizontalLayout` (см. [slint-window-layouts](slint-window-layouts.md)) с `padding`/`spacing` по умолчанию из `StyleMetrics`. Для полного контроля — `HorizontalLayout` напрямую.

Источник: docs/astro/src/content/docs/reference/std-widgets/layouts/horizontalbox.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/layouts/horizontalbox.md

## VerticalBox

`VerticalLayout` с `padding`/`spacing` по умолчанию из `StyleMetrics`. Для полного контроля — `VerticalLayout` напрямую.

Источник: docs/astro/src/content/docs/reference/std-widgets/layouts/verticalbox.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/layouts/verticalbox.md

## GridBox

`GridLayout` с `padding`/`spacing` по умолчанию из `StyleMetrics`. Для полного контроля — `GridLayout` напрямую.

Источник: docs/astro/src/content/docs/reference/std-widgets/layouts/gridbox.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/layouts/gridbox.md

## GroupBox

Контейнер, группирующий детей под общим заголовком.

```slint
import { GroupBox, CheckBox } from "std-widgets.slint";
export component Example inherits Window {
    GroupBox {
        title: "Groceries";
        VerticalLayout {
            CheckBox { text: "Bread"; checked: true ;}
            CheckBox { text: "Fruits"; }
        }
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `content-padding` | `length` | зависит от стиля | Отступ внутри компоновки контента как целого; одно значение на все стороны |
| `enabled` | `bool` | `true` | При `false` нельзя взаимодействовать |
| `title` | `string` | — | Текст-заголовок |

Источник: docs/astro/src/content/docs/reference/std-widgets/layouts/groupbox.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/layouts/groupbox.md

## LineEdit

Ввод одной строки текста; многострочный — `TextEdit`.

```slint
import { LineEdit, VerticalBox } from "std-widgets.slint";
export component Example inherits Window {
    VerticalBox {
        LineEdit { placeholder-text: "Enter text here"; }
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `enabled` | `bool` | `true` | При `false` ничего нельзя ввести |
| `font-size` | `length` | — | Размер шрифта вводимого текста |
| `font-family` | `string` | — | Семейство шрифта |
| `font-italic` | `bool` | `false` | Курсивность шрифта |
| `has-focus` | `bool` | (out) | `true` при фокусе |
| `has-selection` | `bool` | (out) | `true`, когда текст выделен |
| `horizontal-alignment` | `enum TextHorizontalAlignment` | `left` | Горизонтальное выравнивание текста |
| `input-method-hints` | `struct InputMethodHints` | — | Подсказки input method платформы (soft keyboard), напр. auto-capitalization; IM может учитывать или игнорировать. Пример: `input-method-hints: { capitalization: CapitalizationMode.words };` |
| `input-type` | `enum InputType` | `text` | Специальные режимы, напр. `input-type: password;` |
| `placeholder-text` | `string` | — | Placeholder, когда поле пустое |
| `read-only` | `bool` | `false` | При `true` редактирование отключено; выделение и программное редактирование работают |
| `text` | `string` | `""` (in-out) | Редактируемый текст |

### Функции

| Функция | Смысл |
|---|---|
| `focus()` | Фокусирует LineEdit для будущих событий клавиатуры |
| `clear-focus()` | Снимает keyboard focus (см. focus handling в [slint-builtins](slint-builtins.md)) |
| `set-selection-offsets(anchor: int, focus: int)` | Выделение между двумя UTF-8 смещениями: `anchor` — неподвижный конец, `focus` — конец, куда двигается курсор (может предшествовать anchor для выделения назад). Одинаковые значения — курсор без выделения |
| `select-all()` | Выделяет весь текст |
| `clear-selection()` | Снимает выделение; независимо от `read-only` и `enabled` |
| `copy()` | Копирует выделенное в clipboard |
| `cut()` | Копирует выделенное и удаляет; независимо от `read-only` и `enabled` |
| `paste()` | Вставляет clipboard в позицию курсора; независимо от `read-only` и `enabled` |
| `undo()` | Отменяет последнюю операцию; независимо от `read-only` и `enabled` |
| `redo()` | Повторяет отменённую операцию; независимо от `read-only` и `enabled` |

### Callbacks

| Callback | Смысл |
|---|---|
| `accepted(string)` | Нажат Enter |
| `edited(string)` | Текст изменён пользователем |
| `key-pressed(KeyEvent) -> EventResult` | Клавиша нажата; аргумент — struct `KeyEvent`. Вызывается ДО обработки LineEdit; вернуть `accept` (обработано) или `reject` (пусть LineEdit обработает) |
| `key-released(KeyEvent) -> EventResult` | Клавиша отпущена; семантика как у `key-pressed` |

Источник: docs/astro/src/content/docs/reference/std-widgets/views/lineedit.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/lineedit.md

## ListView

Как `ScrollView`, но должен содержать элемент `for`; содержимое автоматически компонуется в список. Элементы инстанцируются только если видимы — стабильная производительность при практически неограниченном числе элементов. Для free-form контента — `ScrollView`.

```slint
import { ListView, VerticalBox } from "std-widgets.slint";
export component Example inherits Window {
    width: 150px;
    height: 150px;

    VerticalBox {
        ListView {
            for data in [
                { text: "Blue", color: #0000ff, bg: #eeeeee},
                { text: "Red", color: #ff0000, bg: #eeeeee},
            ] : Rectangle {
                height: 30px;
                background: data.bg;
                width: parent.width;
                Text {
                    x: 0;
                    text: data.text;
                    color: data.color;
                }
            }
        }
    }
}
```

Свойства и callbacks — те же, что у `ScrollView` (см. ниже).

### Функции

| Функция | Смысл |
|---|---|
| `ensure-row-visible(row: int, behavior: ScrollBehavior)` | Прокручивает так, чтобы строка `row` была полностью видима. Строка выше вьюпорта (или выше вьюпорта по высоте) — у верхнего края; прочие — у нижнего. Уже видимая не двигается, но идущая анимация прокрутки останавливается. `row` вне диапазона — no-op. `ScrollBehavior.instant` — прыжок, `ScrollBehavior.smooth` — анимация |

```slint
list.ensure-row-visible(42, ScrollBehavior.instant);
```

Источник: docs/astro/src/content/docs/reference/std-widgets/views/listview.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/listview.md

### Устройство в 1.19.1 (по исходникам)

- Виртуализация с якорем (`i-slint-core-1.19.1/model/repeater.rs`): строки держат свои экземпляры в окне от `layout_state.offset`; вставка целиком до видимого диапазона лишь сдвигает offset (`row_added`, строки 682–691), так что видимые строки не съезжают, — якорение страницами встало бы само.
- Синтаксис (`i-slint-compiler-1.19.1/object_tree.rs`): внутри элемента типа `ListView` допустим только один `for`, а `@children`, `if` и `Timer` — ошибка компиляции (строки 1839–1860); `for` виртуализируется, только если базовый тип родителя назван ровно «ListView» (строки 2124–2126), поэтому обёртка над `ListView` с `@children` не собирается.
- В spider не применяется: при сотнях сообщений в чате, коротких тредах и 150–200 раскрытых участниках хватает `ScrollView` (решение пользователя 2026-12-20).

## ScrollView

Показ контента больше видимой области с прокруткой; в отличие от `Flickable` (см. [slint-builtins](slint-builtins.md)) имеет скроллбары. Прокручиваем, если `content-width`/`content-height` больше видимой области. Если содержит layout, их дефолт — минимальный размер layout.

Важно: `ScrollView` всегда инстанцирует всех детей — производительность деградирует при большом числе детей, даже невидимых. Длинные списки — `ListView` (инстанцирует только видимых).

```slint
import { ScrollView } from "std-widgets.slint";
export component Example inherits Window {
    ScrollView {
        width: 200px;
        height: 200px;
        content-width: 300px;
        content-height: 300px;
        Rectangle { width: 30px; height: 30px; x: 275px; y: 50px; background: blue; }
        Rectangle { width: 30px; height: 30px; x: 25px; y: 210px; background: yellow; }
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `enabled` | `bool` | `true` | Рисует рамку как disabled/enabled, НЕ меняя поведение виджета |
| `mouse-drag-pan-enabled` | `bool` | `false` (in) | При `true` прокрутка перетаскиванием мышью; touch-панорамирование и колесо работают независимо |
| `has-focus` | `bool` | `false` (in-out) | Рисует рамку как focused/unfocused, не меняя поведение |
| `content-width` | `length` | (in-out) | Ширина прокручиваемого контента; бывшее `viewport-width` — deprecated-алиас, ещё доступен |
| `content-height` | `length` | (in-out) | Высота контента; бывшее `viewport-height` — deprecated-алиас |
| `content-x` | `length` | (in-out) | Позиция `x` контента относительно scrollview (обычно отрицательная); бывшее `viewport-x` — deprecated-алиас |
| `content-y` | `length` | (in-out) | Позиция `y` контента (обычно отрицательная); бывшее `viewport-y` — deprecated-алиас |
| `visible-width` | `length` | (out) | Ширина видимой области (без скроллбара) |
| `visible-height` | `length` | (out) | Высота видимой области (без скроллбара) |
| `vertical-scrollbar-policy` | `enum ScrollBarPolicy` | `as-needed` | Видимость вертикального скроллбара |
| `horizontal-scrollbar-policy` | `enum ScrollBarPolicy` | `as-needed` | Видимость горизонтального скроллбара |

Callback: `scrolled()` — `content-x`/`content-y` изменены пользователем (dragging, scrolling).

Подробнее (1.19.1, стиль fluent, `widgets/fluent/scrollview.slint`):

- `scrolled <=> flickable.flicked`. Перетаскивание ползунка даёт `moved` у `ScrollBar`, но не `flicked` (строки 94–109); колесо над ползунком меняет его `value` тоже без `flicked`.
- `flicked` приходит в момент события, до хода вида; ход колеса — анимация 180 мс (`i-slint-core-1.19.1/items/flickable.rs:1515-1519`). Поэтому «где стоит вид» смотрят в `changed content-y` — см. [slint-builtins](slint-builtins.md), «Практика: список сообщений».
- Вертикальный ползунок шириной 14px лежит поверх правого края `Flickable` (`x: flickable.width + flickable.x - self.width`) и места под контент не отнимает; `visible-height <=> flickable.height`.

Источник: docs/astro/src/content/docs/reference/std-widgets/views/scrollview.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/scrollview.md

## StandardListView

Как `ListView`, но с делегатом по умолчанию и свойством `model`.

```slint
import { StandardListView, VerticalBox } from "std-widgets.slint";
export component Example inherits Window {
    StandardListView {
        model: [ { text: "Blue"}, { text: "Red" }, { text: "Green" },
            { text: "Yellow" }, { text: "Black"}, { text: "White"},
            { text: "Magenta" }, { text: "Cyan" },
        ];
    }
}
```

Свойства как у `ListView` (то есть `ScrollView`), плюс:

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `current-item` | `int` | `-1` (in-out) | Индекс текущего (активного) элемента; `-1` — ничего не выбрано (дефолт) |
| `model` | `[struct StandardListViewItem]` | `[]` | Модель элементов |

Функция: `set-current-item(int)` — устанавливает текущий элемент по индексу и прокручивает в поле зрения.

Callbacks:

| Callback | Смысл |
|---|---|
| `current-item-changed(int)` | Текущий элемент изменён пользователем |
| `item-pointer-event(int, PointerEvent, Point)` | Любое событие указателя, как у `TouchArea`. Аргументы: индекс элемента, `PointerEvent`, позиция мыши внутри listview |

Источник: docs/astro/src/content/docs/reference/std-widgets/views/standardlistview.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/standardlistview.md

## StandardTableView

Таблица: колонки задаются `columns`, каждая строка — модель `StandardListViewItem` через `rows`.

```slint
import { StandardTableView } from "std-widgets.slint";
export component Example inherits Window {
    width: 230px;
    height: 200px;

    StandardTableView {
        width: 230px;
        height: 200px;
        columns: [
            { title: "Header 1" },
            { title: "Header 2" },
        ];
        rows: [
            [
                { text: "Item 1" }, { text: "Item 2" },
            ]
        ];
    }
}
```

Scroll-свойства — как у `ScrollView`, плюс:

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `current-sort-column` | `int` | (out) | Сортируемая колонка или `-1`, если ни одной |
| `columns` | `[struct TableColumn]` | `[]` (in-out) | Модель колонок |
| `rows` | `[[struct StandardListViewItem]]` | `[]` (in-out) | Модель строк |
| `current-row` | `int` | `-1` (in-out) | Индекс текущей строки; `-1` — ничего не выбрано (дефолт) |

Callbacks:

| Callback | Смысл |
|---|---|
| `sort-ascending(int)` | Сортировать модель по колонке по возрастанию |
| `sort-descending(int)` | Сортировать по колонке по убыванию |
| `row-pointer-event(int, PointerEvent, Point)` | Событие указателя, как у `TouchArea`; аргументы: индекс строки, `PointerEvent`, позиция мыши внутри tableview |
| `current-row-changed(int)` | Текущая строка изменена пользователем |

Функция: `set-current-row(int)` — устанавливает текущую строку по индексу и прокручивает в поле зрения.

Источник: docs/astro/src/content/docs/reference/std-widgets/views/standardtableview.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/standardtableview.md

## TabWidget

Контейнер вкладок; только дети `Tab`, видима одна вкладка.

```slint
import { TabWidget } from "std-widgets.slint";
export component Example inherits Window {
    width: 200px;
    height: 200px;
    TabWidget {
        Tab {
            title: "First";
            Rectangle { background: orange; }
        }
        Tab {
            title: "Second";
            Rectangle { background: pink; }
        }
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `current-index` | `int` | `0` | Индекс текущей видимой вкладки |
| `orientation` | `enum Orientation` | `horizontal` | Ориентация панели вкладок; `vertical` — панель слева от контента. Должно быть константой: `orientation: foo;` — error, `orientation: Orientation.vertical;` — valid |

Элемент `Tab`:

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `title` | `string` | — | Текст на вкладке |

Источник: docs/astro/src/content/docs/reference/std-widgets/views/tabwidget.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/tabwidget.md

## TextEdit

Похож на `LineEdit`, но для нескольких строк текста.

```slint
import { TextEdit, VerticalBox } from "std-widgets.slint";
export component Example inherits Window {
    VerticalBox {
        TextEdit {
            font-size: 14px;
            text: "Lorem ipsum dolor sit amet,\n consectetur adipisici elit";
        }
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `font-size` | `length` | — | Размер шрифта вводимого текста |
| `font-family` | `string` | — | Имя семейства шрифта |
| `font-italic` | `bool` | `false` | Курсивность шрифта |
| `text` | `string` | (in-out) | Редактируемый текст |
| `has-focus` | `bool` | (out) | `true` при фокусе |
| `has-selection` | `bool` | (out) | `true`, когда текст выделен |
| `enabled` | `bool` | `true` | При `false` ничего нельзя ввести |
| `input-method-hints` | `struct InputMethodHints` | — | Подсказки input method платформы; IM может учитывать или игнорировать |
| `read-only` | `bool` | `false` | При `true` редактирование отключено; выделение и программное редактирование работают |
| `wrap` | `enum TextWrap` | word-wrap | Способ переноса текста |
| `horizontal-alignment` | `enum TextHorizontalAlignment` | — | Горизонтальное выравнивание текста |
| `placeholder-text` | `string` | (in) | Placeholder, когда поле пустое |
| `content-width` | `length` | (in-out) | Ширина прокручиваемого контента; бывшее `viewport-width` — deprecated-алиас |
| `content-height` | `length` | (in-out) | Высота контента; бывшее `viewport-height` — deprecated-алиас |
| `content-x` | `length` | (in-out) | Позиция `x` контента (обычно отрицательная); бывшее `viewport-x` — deprecated-алиас |
| `content-y` | `length` | (in-out) | Позиция `y` контента (обычно отрицательная); бывшее `viewport-y` — deprecated-алиас |
| `visible-width` | `length` | (out) | Ширина видимой области (без скроллбара) |
| `visible-height` | `length` | (out) | Высота видимой области (без скроллбара) |

Функции — те же, что у `LineEdit`: `focus()`, `clear-focus()`, `set-selection-offsets(anchor: int, focus: int)`, `select-all()`, `clear-selection()`, `copy()`, `cut()`, `paste()`, `undo()`, `redo()` (все, кроме `copy`, действуют независимо от `read-only` и `enabled`; семантика `set-selection-offsets` — UTF-8 смещения, `anchor` неподвижен, `focus` может предшествовать).

Callbacks:

| Callback | Смысл |
|---|---|
| `edited(string)` | Текст изменён пользователем |
| `key-pressed(KeyEvent) -> EventResult` | Клавиша нажата; обработка ДО TextEdit; вернуть `accept` или `reject` |
| `key-released(KeyEvent) -> EventResult` | Клавиша отпущена; семантика как у `key-pressed` |

Источник: docs/astro/src/content/docs/reference/std-widgets/views/textedit.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/textedit.md

## AboutSlint

Отображает бейдж «Made with Slint».

```slint
import { AboutSlint } from "std-widgets.slint";
export component Example inherits Window {
    height: 175px;
    AboutSlint {}
}
```

Источник: docs/astro/src/content/docs/reference/std-widgets/misc/aboutslint.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/misc/aboutslint.md

## DatePickerPopup

Позволяет выбрать дату.

```slint
import { DatePickerPopup, Button } from "std-widgets.slint";
export component Example inherits Window {
    width: 400px;
    height: 600px;

    date-picker-button := Button {
        text: @tr("Open Date Picker");
        clicked => {
            date-picker.show();
        }
    }

    date-picker := DatePickerPopup {
        x: (root.width - self.width) / 2;
        y: (root.height - self.height ) / 2;
        close-policy: PopupClosePolicy.no-auto-close;

        accepted(date) => {
            date-picker.close();
        }
        canceled => {
            date-picker.close();
        }
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `title` | `string` | — | Текст вверху пикера |
| `date` | `struct Date` | — | Начальная отображаемая дата, напр. `date: { year: 2024, month: 11 };` |

Callbacks: `canceled()` — нажата cancel; `accepted(Date)` — нажата ok, аргумент — выбранная дата.

Источник: docs/astro/src/content/docs/reference/std-widgets/misc/datepicker.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/misc/datepicker.md

## TimePickerPopup

Выбор времени в 24-часовом или 12-часовом (AM/PM) режиме.

```slint
import { TimePickerPopup, Button } from "std-widgets.slint";
export component Example inherits Window {
    width: 400px;
    height: 600px;

    time-picker-button := Button {
        text: @tr("Open TimePicker");
        clicked => {
            time-picker.show();
        }
    }

    time-picker := TimePickerPopup {
        x: (root.width - self.width) / 2;
        y: (root.height - self.height ) / 2;
        width: 360px;
        height: 524px;
        canceled => {
            time-picker.close();
        }

        accepted(time) => {
            debug(time);
            time-picker.close();
        }
    }
}
```

| Имя | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `use-24-hour-format` | `bool` | system default | `true` — 24 часа; иначе AM/PM. Дефолт — системная настройка; если определить нельзя — `true` |
| `title` | `string` | — | Текст вверху пикера |
| `time` | `struct Time` | — | Начальное отображаемое время, напр. `time: { hour: 12, minute: 24 };` |

Callbacks: `canceled()` — нажата cancel; `accepted(Time)` — нажата ok, аргумент — выбранное время.

Источник: docs/astro/src/content/docs/reference/std-widgets/misc/timepicker.mdx — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/misc/timepicker.md

## struct Date

Дата: день, месяц, год.

| Поле | Тип | Смысл |
|---|---|---|
| `day` | `int` | День (диапазон 1–31) |
| `month` | `int` | Месяц (диапазон 1–12) |
| `year` | `int` | Год |

Источник: docs/astro/src/content/collections/std-widgets/Date.md — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/date.md

## struct Time

Время: часы, минуты, секунды.

| Поле | Тип | Смысл |
|---|---|---|
| `hour` | `int` | Часы (диапазон 0–23) |
| `minute` | `int` | Минуты (диапазон 0–59) |
| `second` | `int` | Секунды (диапазон 0–59) |

Источник: docs/astro/src/content/collections/std-widgets/Time.md — https://docs.slint.dev/latest/docs/slint/reference/std-widgets/time.md

## Источники

Репозиторий slint-ui/slint, master c841fb4 (2026-12-05), 1.20.0-dev; все файлы в docs/astro/src/content/:

- docs/astro/src/content/docs/reference/std-widgets/overview.mdx
- docs/astro/src/content/docs/reference/std-widgets/style.mdx
- docs/astro/src/content/docs/reference/std-widgets/basic-widgets/{button,checkbox,combobox,progressindicator,radiogroup,slider,spinbox,spinner,standardbutton,switch}.mdx
- docs/astro/src/content/docs/reference/std-widgets/globals/{palette,stylemetrics}.mdx
- docs/astro/src/content/docs/reference/std-widgets/layouts/{gridbox,groupbox,horizontalbox,verticalbox}.mdx
- docs/astro/src/content/docs/reference/std-widgets/misc/{aboutslint,datepicker,timepicker}.mdx
- docs/astro/src/content/docs/reference/std-widgets/views/{lineedit,listview,scrollview,standardlistview,standardtableview,tabwidget,textedit}.mdx
- docs/astro/src/content/collections/std-widgets/Date.md
- docs/astro/src/content/collections/std-widgets/Time.md

База: https://docs.slint.dev/latest/docs/slint/reference/std-widgets/
