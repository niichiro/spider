---
name: slint-window-layouts
description: Справочник Slint по окнам (Window, Dialog, PopupWindow, ContextMenuArea, Tooltip, SystemTrayIcon, WindowMoveArea) и layout-контейнерам (GridLayout, HorizontalLayout, VerticalLayout, FlexboxLayout): все свойства, callbacks, функции, примеры и подводные камни.
metadata:
  type: reference
---

**Что здесь:** полный API оконных элементов и layout-контейнеров Slint (документация 1.19/1.20): свойства (имя, тип, default), callback'и, функции, связанные элементы (MenuBar, Menu, MenuItem, MenuSeparator, Row), свойства дочерних элементов внутри layout'ов, примеры кода.

**Когда читать:** при создании/настройке окон, диалогов, попапов, контекстных меню, трея, подсказок и любой компоновки UI. Прочие встроенные элементы — [slint-builtins](slint-builtins.md); гайд по позиционированию/layout'ам — [slint-lang-concepts](slint-lang-concepts.md); окно со стороны Rust — [slint-rust-window-platform](slint-rust-window-platform.md); основы языка — [slint-lang-core](slint-lang-core.md).

## Сводная таблица: элемент → назначение

| Элемент | Назначение |
|---|---|
| `Window` | Корень дерева элементов, видимых на экране; заголовок, иконка, шрифты по умолчанию, рамка, fullscreen, minimized/maximized. |
| `Dialog` | Используется вместо `Window`; кнопки раскладываются автоматически. |
| `PopupWindow` | Всплывающее окно (tooltip, popup menu) над окном. |
| `ContextMenuArea` | Невизуальная область: right-click (или клавиша Menu) показывает контекстное меню. |
| `Tooltip` | Подсказка при наведении курсора на элемент. |
| `SystemTrayIcon` | Топ-уровневый компонент: иконка + меню в системном трее (без своего окна). |
| `WindowMoveArea` | Область, перетаскиванием которой пользователь двигает окно (кастомный title bar). |
| `GridLayout` | Раскладка элементов по сетке (строки/столбцы, rowspan/colspan). |
| `HorizontalLayout` | Дети в одну горизонтальную линию. |
| `VerticalLayout` | Дети в одну вертикальную линию. |
| `FlexboxLayout` | CSS-Flexbox-подобная раскладка с автоматическим переносом (wrap). |

---

## Window

`Window` — корень дерева элементов, видимых на экране. Геометрия ограничена layout-констрейнтами: заданный `width` даёт фиксированную ширину; window manager уважает `min-width`/`max-width` (окно нельзя ресайзить за их пределы); начальный размер контролируется `preferred-width` (и аналогично высота). Для меню в окне используется элемент `MenuBar` (см. ниже).

### Свойства Window

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `width` | `length` (in-out) | — | Ширина окна. |
| `height` | `length` (in-out) | — | Высота окна. |
| `always-on-top` | `bool` | `false` | Окно размещается поверх всех остальных (на window manager'ах с поддержкой). |
| `full-screen` | `bool` (in-out) | `true`, если задана переменная окружения `SLINT_FULLSCREEN`, иначе `false` | Полноэкранный режим: окно занимает весь экран, не ресайзится, без title bar. |
| `minimized` | `bool` (in-out) | — | Свёрнуто ли окно; установка в `true` сворачивает. |
| `maximized` | `bool` (in-out) | — | Развёрнуто ли окно; установка в `true` разворачивает. |
| `background` | `brush` | зависит от стиля | Фон окна; рисуется первым, покрывает всё окно. |
| `default-font-family` | `string` | — | Семейство шрифта по умолчанию для текстовых элементов окна без собственного `font-family`. |
| `default-font-size` | `length` | `0` | Размер шрифта по умолчанию для элементов без `font-size`; также база для относительных размеров шрифта. |
| `default-font-weight` | `int` | — | Вес шрифта по умолчанию; значения 100 (lightest)–900 (thickest), 400 — normal; предопределённые константы — namespace `FontWeight`. |
| `icon` | `image` | — | Иконка окна в title bar / task bar (при поддержке window manager'а). |
| `no-frame` | `bool` | `false` | Окно без рамки (borderless/frameless). |
| `resize-border-width` | `length` | `0` | Размер границы ресайза в borderless/frameless-окнах. **Caution: пока только `winit`.** |
| `title` | `string` | имя запущенной программы | Заголовок окна в title bar. |
| `safe-area-insets` | `struct Edges` (out) | на большинстве устройств 0 со всех сторон | Сколько места у краёв окна можно рисовать, но где нельзя размещать интерактивные элементы (notch iPhone, кнопки окна macOS при контенте под titlebar, системный бар Android). |
| `virtual-keyboard-position` | `struct Point` (out) | — | Позиция левого верхнего угла прямоугольника виртуальной (экранной) клавиатуры в координатах окна (мобильные устройства). |
| `virtual-keyboard-size` | `struct Size` (out) | — | Ширина и высота прямоугольника, покрытого виртуальной клавиатурой, в координатах окна. |

### Функции Window

| Функция | Сигнатура | Смысл |
|---|---|---|
| `close` | `close() -> bool` | Запросить закрытие окна. Вызывает close request handler, установленный приложением, — он может отменить закрытие. Возвращает `true`, если приложение приняло запрос закрытия, иначе `false`. Возвращает `false` для дочернего элемента `Window` (он не может закрываться независимо). |
| `hide` | `hide()` | Скрыть окно. Также сбрасывает strong reference на окно: если это была последняя ссылка, event loop завершится. |

### `MenuBar`

Объявляет menu bar окна: сами меню и sub-меню.

- В одном `Window` может быть только один `MenuBar`, и он не должен находиться внутри `for` или `if`.
- `MenuBar` не имеет свойств, кроме `visible`; детьми должны быть `Menu` — top-level пункты меню bar'а.
- В зависимости от платформы menu bar нативный или рисуется Slint (например, на macOS — вверху экрана).
- `width`/`height` окна задают client area БЕЗ menu bar; `x`/`y` детей `Window` тоже отсчитываются от client area.

| Свойство MenuBar | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `visible` | `bool` | `true` | Видимость menu bar. Невидимый menu bar не занимает места, но shortcut'и продолжают работать. |

**macOS Application Menu:** первое меню menu bar'а — application menu с именем приложения. По умолчанию содержит английские пункты "About", "Services", "Hide", "Hide Others", "Show All", "Quit". Свои переведённые пункты задаются через `role` у `MenuItem` (значения enum `MenuItemRole`): на macOS Slint переносит их в application menu; на других платформах "About", "Settings", "Quit" остаются там, где объявлены, а пункты с macOS-only ролями скрываются. То же на macOS, когда Slint рисует menu bar в окне (например, Qt backend).

```slint
export component Example inherits Window {
    MenuBar {
        Menu {
            title: @tr("File");
            MenuItem { title: @tr("New"); activated => { file-new(); } shortcut: @keys(Control + N); }
            MenuItem { title: @tr("Open"); activated => { file-open(); } shortcut: @keys(Control + O); }
        }
        Menu {
            title: @tr("Edit");
            MenuItem { title: @tr("Copy"); }
            MenuSeparator {}
            Menu {
                title: @tr("Find");
                MenuItem { title: @tr("Find Next"); }
                MenuItem { title: @tr("Find Previous"); }
            }
        }
    }
    callback file-new();
    callback file-open();
    // ... actual window content goes here
}
```

Роли macOS application menu:

```slint
MenuItem { title: @tr("Quit"); role: quit; activated => { quit-requested(); } }
MenuItem { title: @tr("About Example"); role: about; activated => { show-about(); } }
MenuItem { title: @tr("Settings…"); role: preferences; }
MenuItem { title: @tr("Hide Example"); role: hide; }
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/window/window.md

---

## Dialog

`Dialog` используется вместо `Window`, но кнопки в нём раскладываются автоматически.

- Должен быть один главный child-элемент, не являющийся кнопкой.
- Может быть любое число виджетов `StandardButton` или других кнопок со свойством `dialog-button-role`.
- Кнопки размещаются в порядке, зависящем от целевой платформы во время выполнения.

Подводные камни:
- `kind` у `StandardButton` и `dialog-button-role` должны быть константными значениями — нельзя задавать произвольным переменным выражением.
- Не может быть нескольких `StandardButton` одного `kind`.
- Для каждого `StandardButton` без явного обработчика автоматически добавляется callback `<kind>_clicked` (например, для `cancel` — `cancel_clicked`), доступный из нативного кода. Каждый такой callback — алиас `clicked` соответствующей `StandardButton`.

Свойства и функции: те же, что у `Window`.

```slint
import { StandardButton, Button } from "std-widgets.slint";
export component Example inherits Dialog {
    Text { text: "This is a dialog box"; }
    StandardButton { kind: ok; }
    StandardButton { kind: cancel; }
    Button {
        text: "More Info";
        dialog-button-role: action;
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/window/dialog.md

---

## PopupWindow

Элемент для показа popup-окна, например tooltip или popup menu.

**Подводный камень:** не разрешается обращаться к свойствам элементов внутри popup извне `PopupWindow` (issue slint-ui/slint#4438).

### Свойства PopupWindow

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `close-policy` | enum `PopupClosePolicy` | `close-on-click` | Когда popup закрывается автоматически. По умолчанию любой клик закрывает его; при `no-auto-close` закрывать вызовом `close()`. |
| `is-open` | `bool` (out) | — | Read-only: `true`, пока popup показан на экране; `false` после закрытия (клик, выбор или программный `close()`). Нужен для стилизации открывшего элемента (например, поворот стрелки ComboBox при открытом dropdown). |

**Подводный камень `is-open`:** popup существует только пока открыт, поэтому обработчик `changed is-open` внутри него никогда не выполнится. Чтобы реагировать на открытие/закрытие, привяжите `is-open` к свойству снаружи popup и обрабатывайте изменения этого свойства.

### Функции PopupWindow

| Функция | Смысл |
|---|---|
| `show()` | Показать popup на экране. |
| `close()` | Закрыть popup. Используется, если `close-policy` установлен в `no-auto-close`. |

```slint
export component Example inherits Window {
    width: 100px;
    height: 100px;
    popup := PopupWindow {
        Rectangle { background: yellow; }
        x: 20px; y: 20px; height: 50px; width: 50px;
    }
    TouchArea { clicked => { popup.show(); } }
}
```

Реакция на открытие/закрытие popup:

```slint
export component Example inherits Window {
    property <bool> popup-open: popup.is-open;
    changed popup-open => { debug("popup open:", self.popup-open); }
    popup := PopupWindow { Rectangle { background: yellow; } }
    TouchArea { clicked => { popup.show(); } }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/window/popupwindow.md

---

## ContextMenuArea

Невизуальный элемент, объявляющий область, где пользователь может показать контекстное меню.

- Меню показывается при right-click на области, покрываемой `ContextMenuArea`, либо при нажатии клавиши "Menu" на клавиатуре, когда `FocusScope` внутри `ContextMenuArea` имеет фокус. На Android — long press.
- Программно — вызвать `show()` на элементе.
- Один из детей `ContextMenuArea` обязан быть элементом `Menu` (не более одного `Menu`); все остальные дети должны быть другого типа и показываются как обычные визуальные дети.
- Структура меню задаётся элементами `MenuItem` и `Menu` внутри этого `Menu`.

### Свойство ContextMenuArea

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `enabled` | `bool` | `true` | Когда выключено, `Menu` не показывается. |

### Функции ContextMenuArea

| Функция | Сигнатура | Смысл |
|---|---|---|
| `show` | `show(Point)` | Программно показать контекстное меню в заданной позиции относительно элемента `ContextMenuArea`. |
| `close` | `close()` | Закрыть контекстное меню, если оно открыто. |

### `Menu`

Размещается в `MenuBar`, `ContextMenuArea` или внутри другого `Menu`. Дети: `MenuItem` — отдельные пункты, `Menu` — sub-меню, `MenuSeparator` — разделители.

| Свойство Menu | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `title` | `string` | `""` | Метка меню, как написано в menu bar или в родительском меню. |
| `enabled` | `bool` | `true` | Когда выключено, `Menu` можно выбрать, но нельзя активировать. |
| `icon` | `image` | — | Иконка рядом с `title`, когда меню находится в родительском меню. |

### `MenuItem`

Представляет один пункт меню. Обязан быть ребёнком `Menu`.

| Свойство MenuItem | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `title` | `string` | `""` | Текст пункта меню. |
| `enabled` | `bool` | `true` | Когда выключено, `MenuItem` можно выбрать, но нельзя активировать. |
| `checkable` | `bool` | `false` | Когда `true`, пункт можно отмечать; значение `checked` переключается при активации пользователем. |
| `shortcut` | `keys` | — | Горячая клавиша пункта. **Задавать можно только у `MenuItem`, входящего в `MenuBar`.** |
| `checked` | `bool` (in-out) | `false` | Когда `true`, рядом с `title` показывается галочка. |
| `icon` | `image` | — | Иконка рядом с `title`. |
| `role` | enum `MenuItemRole` | `none` | Платформенная роль пункта (переведённые "About", "Settings", "Quit" в macOS application menu). **Задавать можно только у `MenuItem` внутри `MenuBar`.** |

| Callback MenuItem | Аргументы | Смысл |
|---|---|---|
| `activated()` | нет | Вызывается при активации пункта меню. |

### `MenuSeparator`

Разделитель в меню. Не может иметь детей; нет свойств и callback'ов. Разделители в начале или конце меню не видны; подряд идущие `MenuSeparator` сливаются в один.

```slint
export component Example {
    ContextMenuArea {
        Menu {
            MenuItem { title: @tr("Cut"); activated => { debug("Cut"); } }
            MenuItem { title: @tr("Copy"); activated => { debug("Copy"); } }
            MenuItem { title: @tr("Paste"); activated => { debug("Paste"); } }
            MenuSeparator {}
            Menu {
                title: @tr("Find");
                MenuItem { title: @tr("Find Next"); }
                MenuItem { title: @tr("Find Previous"); }
            }
        }
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/window/contextmenuarea.md

---

## Tooltip

Помещается внутрь любого элемента, чтобы показывать справочную информацию при наведении. Появляется после короткой задержки возле указателя и скрывается, когда указатель уходит.

- Задайте `text` для простого текстового tooltip'а или добавьте child-элемент для кастомного контента.
- В одном элементе может быть не более одного `Tooltip`.

### Свойство Tooltip

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `text` | `styled-text` | — | Текст tooltip'а. Не задавать при использовании кастомного контента. |

### Custom Content

Для более сложных tooltip'ов не задавайте `text` и вложите свою раскладку в единственный child-элемент.

```slint
import { Button } from "std-widgets.slint";
export component Example inherits Window {
    width: 280px;
    height: 160px;
    VerticalLayout {
        alignment: center;
        Button {
            text: "Hover me";
            Tooltip { text: @markdown("This is a tooltip"); }
        }
    }
}
```

Кастомный контент (сокращённый пример из источника):

```slint
import { Button, VerticalBox } from "std-widgets.slint";
Button {
    text: "Custom tooltip";
    Tooltip {
        VerticalBox {
            padding: 10px;
            spacing: 6px;
            Text { text: "Quick Actions"; font-weight: 700; color: #fff; }
            Text { text: "Open command palette and search settings."; color: #d1d5db; wrap: word-wrap; }
        }
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/window/tooltip.md

---

## SystemTrayIcon

Добавляет иконку и меню в системный трей (notification area / status area / menu bar extras — зависит от платформы).

- **Топ-уровневый компонент:** создавайте свой компонент через `inherits SystemTrayIcon`, а не размещайте его внутри `Window`. У компонента нет своего окна — иконка живёт в трее, единственный UI — меню.
- Иконка появляется, как только создан экземпляр компонента и запущен event loop, и исчезает при удалении (drop) экземпляра.
- Компонент `SystemTrayIcon`, экспортированный вместе с `Window`, **не разделяет globals** с этим окном — каждый экземпляр получает свою копию; globals нужно инициализировать на каждом экземпляре.
- Может содержать один child `Menu`, и этот `Menu` не должен быть внутри `for`. Само меню может использовать `if`/`for` для динамического построения пунктов. Дети `Timer` тоже разрешены.

### Свойства SystemTrayIcon

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `icon` | `image` | — | Иконка в трее; платформа масштабирует её до ожидаемого размера. Задаётся через `@image-url(...)` или привязкой к `image`-свойству из кода. Иконка в трее создаётся только после присвоения непустого изображения. |
| `tooltip` | `string` | — | Текст при наведении на иконку (обычно имя приложения или короткий статус). |
| `visible` | `bool` | `true` | Зарегистрирована ли иконка в ОС. `false` — скрыть без удаления экземпляра; `true` — показать снова. Методы `show()`/`hide()` на стороне language binding — алиасы, устанавливающие это свойство. |
| `title` | `string` | — | Описательное имя записи в трее, отдельное от hover-tooltip. Проявление по платформам: Linux, \*BSD — используется accessibility-инструментами и некоторыми DE при перечислении иконок (property `Title` у StatusNotifierItem); macOS — видимый текстовый label рядом с иконкой в menu bar (как процент батареи/часы); Windows — видимого эффекта нет (только иконка). |

### Callback SystemTrayIcon

| Callback | Аргументы | Смысл |
|---|---|---|
| `clicked()` | нет | Левый клик по самой иконке (не выбор пункта меню). Вызов зависит от платформы: Linux/\*BSD — по левому клику (жест определяет DE/shell extension); macOS — по левому клику, когда `Menu` не подключён (или условие `if cond : Menu { ... }` ложно); при подключённом заполненном меню AppKit открывает его, и `clicked` не срабатывает; Windows — левый клик по иконке, правый клик открывает меню. |

### Меню

Child `Menu` — меню, показываемое по клику/right-click на иконке. Структура та же, что у `MenuBar` и `ContextMenuArea`: `MenuItem`, вложенные `Menu`, `MenuSeparator` (см. раздел ContextMenuArea).

- Дерево меню реактивно: при изменении любого свойства, которое меню читает (`title`, `enabled`, `checked` у `MenuItem` и т.п.), Slint перестраивает платформенное меню к его следующему открытию.
- **Подводный камень:** привязки `shortcut` у `MenuItem` внутри `SystemTrayIcon` игнорируются — меню трея не привязано к окну в фокусе, shortcut'у не на что срабатывать.

### Language bindings и platform

API компонента с корнем `SystemTrayIcon` меньше, чем у `Window`-компонента: нет доступа к окну и нет запуска event loop. `show`/`hide` есть в обоих случаях, но у трея они устанавливают `visible`. Видимый `SystemTrayIcon` держит event loop живым, как видимое окно. Программа только с треем (без окна) валидна: loop завершается, когда трей скрыт (или вызван `slint::quit_event_loop`); `WindowAdapter` не создаётся.

| Platform | Механизм |
|---|---|
| Linux, \*BSD | `StatusNotifierItem` / `AppIndicator` поверх D-Bus |
| macOS | `NSStatusItem` в menu bar |
| Windows | Иконка shell notification area (`Shell_NotifyIcon`) |

На Linux нужен DE/shell extension со спецификацией `StatusNotifierItem`; plain X11-треи не поддерживаются (GNOME — расширение *AppIndicator and KStatusNotifierItem Support*).

```slint
export component ExampleTray inherits SystemTrayIcon {
    icon: @image-url("tray-icon.png");
    tooltip: "My App";
    Menu {
        MenuItem {
            title: "Quit";
            activated => { quit(); }
        }
    }
    callback quit();
}
```

```rust
fn main() -> Result<(), slint::PlatformError> {
    let window = MainWindow::new()?;
    let tray = ExampleTray::new()?;
    let window_weak = window.as_weak();
    tray.on_clicked(move || {
        if let Some(w) = window_weak.upgrade() {
            let _ = w.show();
        }
    });
    window.show()?;
    tray.show()?;
    slint::run_event_loop()
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/window/systemtrayicon.md

---

## WindowMoveArea

Позволяет пользователю перемещать окно, перетаскивая область UI — например, кастомный title bar в окне без нативных декораций (`no-frame: true`).

- Перемещение начинается при зажатой левой кнопке мыши внутри области и перетаскивании за небольшой порог. Обычный клик окно не двигает, поэтому дочерние элементы вроде `TouchArea` остаются интерактивными.
- Перемещение выполняет windowing system: нужны backend и platform с поддержкой (winit на Windows, macOS, X11 и Wayland; Qt). На платформах без поддержки элемент ничего не делает.
- Вне layout `width` и `height` по умолчанию равны 100% родительского элемента.

### Свойство WindowMoveArea

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `enabled` | `bool` | `true` | `false` запрещает `WindowMoveArea` инициировать перемещение окна; события при этом продолжают доходить до дочерних элементов. |

```slint
export component Example inherits Window {
    no-frame: true;
    preferred-width: 400px;
    preferred-height: 300px;
    VerticalLayout {
        Rectangle {
            height: 32px;
            background: #444444;
            WindowMoveArea {
                HorizontalLayout {
                    Text {
                        text: "My Application";
                        color: white;
                        vertical-alignment: center;
                        horizontal-alignment: center;
                    }
                }
            }
        }
        Rectangle { background: white; }
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/window/windowmovearea.md

---

## GridLayout

`GridLayout` размещает элементы на сетке. Покрывает всю свою поверхность ячейками. Ячейки не выравниваются. Элементы-ячейки растягиваются внутри выделенного пространства, если их размерные констрейнты (например, `min-height` или `max-width`) не препятствуют этому.

Строки задаются либо элементами `Row` (неявная последовательная нумерация строк), либо свойством `row` у ячеек (нумерация вручную).

### Spacing / Padding GridLayout

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `spacing` | `length` | — | Расстояние между элементами раскладки; одно значение для обеих осей. |
| `spacing-horizontal` | `length` | значение `spacing` | Горизонтальный spacing. |
| `spacing-vertical` | `length` | значение `spacing` | Вертикальный spacing. |
| `padding` | `length` | — | Padding вокруг сетки в целом; одно значение на все стороны. |
| `padding-left` | `length` | значение `padding` | Padding слева. |
| `padding-right` | `length` | значение `padding` | Padding справа. |
| `padding-top` | `length` | значение `padding` | Padding сверху. |
| `padding-bottom` | `length` | значение `padding` | Padding снизу. |

### Свойства ячеек GridLayout

Любые привязки к этим свойствам **должны быть compile-time константами**.

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `row` | `int` | `auto` | Индекс строки элемента в сетке. Установка `row` сбрасывает столбец элемента в ноль, если столбец не задан явно. |
| `col` | `int` | `auto` | Индекс столбца элемента. Задаётся, чтобы переопределить последовательное назначение столбцов (например, пропустить столбец). |
| `rowspan` | `int` | `1` | Сколько строк элемент занимает. |
| `colspan` | `int` | `1` | Сколько столбцов элемент занимает. |

```slint
// Вариант с элементом `Row`
export component Foo inherits Window {
    width: 200px;
    height: 200px;
    GridLayout {
        spacing: 5px;
        Row {
            Rectangle { background: red; }
            Rectangle { background: blue; }
        }
        Row {
            Rectangle { background: yellow; }
            Rectangle { background: green; }
        }
    }
}
```

```slint
// Вариант со свойствами `col` и `row` (строки нумеруются вручную)
export component Foo inherits Window {
    width: 200px;
    height: 150px;
    GridLayout {
        Rectangle { background: red; }
        Rectangle { background: blue; }
        Rectangle { background: yellow; row: 1; }
        Rectangle { background: green; }
        Rectangle { background: black; col: 2; row: 0; }
    }
}
```

Сетка 2×2 с пропущенной ячейкой — через `Row` (дети `Row` неявно на своей строке; после `col: 1` неявный следующий столбец — 2):

```slint
import { Button } from "std-widgets.slint";
export component Foo inherits Window {
    width: 200px;
    height: 100px;
    GridLayout {
        Row { Button { col: 1; text: "Top Right"; } }
        Row { Button { text: "Bottom Left"; } Button { text: "Bottom Right"; } }
    }
}
```

Эквивалент через `row` (новый `row` неявно сбрасывает столбец в 0; `row: 0` в начале можно опустить):

```slint
import { Button } from "std-widgets.slint";
export component Foo inherits Window {
    width: 200px;
    height: 100px;
    GridLayout {
        Button { row: 0; col: 1; text: "Top Right"; }
        Button { row: 1; text: "Bottom Left"; } // new row, implicitly resets column to 0
        Button { text: "Bottom Right"; }        // same row, sequentially assigned column 1
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/layouts/gridlayout.md

---

## HorizontalLayout

Размещает детей рядом по горизонтали. Размер элементов либо фиксируется свойствами `width`/`height`, либо вычисляется раскладкой с учётом минимального/максимального размеров и stretch-фактора.

### Свойства HorizontalLayout

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `spacing` | `length` | — | Расстояние между элементами раскладки. |
| `padding` | `length` | — | Padding раскладки в целом; одно значение на все стороны. |
| `padding-left` | `length` | значение `padding` | Padding слева. |
| `padding-right` | `length` | значение `padding` | Padding справа. |
| `padding-top` | `length` | значение `padding` | Padding сверху. |
| `padding-bottom` | `length` | значение `padding` | Padding снизу. |
| `alignment` | enum `LayoutAlignment` | `stretch` | Выравнивание по главной (горизонтальной) оси. Аналог CSS flex box. |
| `cross-axis-alignment` | enum `CrossAxisAlignment` | `stretch` | Выравнивание элементов по поперечной (вертикальной) оси. `stretch` — каждый элемент заполняет всю высоту раскладки. Остальные значения (`start`, `end`, `center`) подгоняют элемент под его preferred height с клампом к min/max и позиционируют у верха/низа/центра content box'а раскладки. |

### Свойства ячеек HorizontalLayout

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `cross-axis-self-alignment` | enum `CrossAxisAlignment` | `auto` | Переопределяет `cross-axis-alignment` контейнера для этого элемента; `auto` — использовать значение контейнера. |
| `layout-order` | `int` | `0` | Визуальный порядок элементов: раскладка по возрастанию значения, при равных — порядок объявления. Меняется только визуальный порядок: фокус с клавиатуры ходит в порядке объявления. |

```slint
export component Foo inherits Window {
    width: 200px;
    height: 100px;
    HorizontalLayout {
        spacing: 5px;
        Rectangle { background: red; width: 10px; }
        Rectangle { background: blue; min-width: 10px; }
        Rectangle { background: yellow; horizontal-stretch: 1; }
        Rectangle { background: green; horizontal-stretch: 2; }
    }
}
```

```slint
export component Example inherits Window {
    width: 200px;
    height: 100px;
    HorizontalLayout {
        cross-axis-alignment: center;
        Rectangle { background: red; preferred-width: 30px; preferred-height: 20px; }
        Rectangle { background: blue; preferred-width: 30px; preferred-height: 40px; }
        Rectangle { background: green; preferred-width: 30px; preferred-height: 60px; }
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/layouts/horizontallayout.md

---

## VerticalLayout

Размещает детей рядом по вертикали. Размер элементов либо фиксируется свойствами `width`/`height`, либо вычисляется раскладкой с учётом минимального/максимального размеров и stretch-фактора.

### Свойства VerticalLayout

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `spacing` | `length` | — | Расстояние между элементами раскладки. |
| `padding` | `length` | — | Padding раскладки в целом; одно значение на все стороны. |
| `padding-left` | `length` | значение `padding` | Padding слева. |
| `padding-right` | `length` | значение `padding` | Padding справа. |
| `padding-top` | `length` | значение `padding` | Padding сверху. |
| `padding-bottom` | `length` | значение `padding` | Padding снизу. |
| `alignment` | enum `LayoutAlignment` | `stretch` | Выравнивание по главной (вертикальной) оси. Аналог CSS flex box. |
| `cross-axis-alignment` | enum `CrossAxisAlignment` | `stretch` | Выравнивание по поперечной (горизонтальной) оси. `stretch` — каждый элемент заполняет всю ширину раскладки. Остальные значения (`start`, `end`, `center`) подгоняют элемент под его preferred width с клампом к min/max и позиционируют слева/справа/по центру content box'а раскладки. |

### Свойства ячеек VerticalLayout

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `cross-axis-self-alignment` | enum `CrossAxisAlignment` | `auto` | Переопределяет `cross-axis-alignment` контейнера для этого элемента; `auto` — использовать значение контейнера. |
| `layout-order` | `int` | `0` | Визуальный порядок элементов: по возрастанию значения, при равных — порядок объявления. Фокус с клавиатуры ходит в порядке объявления. |

```slint
export component Foo inherits Window {
    width: 200px;
    height: 100px;
    VerticalLayout {
        spacing: 5px;
        Rectangle { background: red; width: 10px; }
        Rectangle { background: blue; min-width: 10px; }
        Rectangle { background: yellow; vertical-stretch: 1; }
        Rectangle { background: green; vertical-stretch: 2; }
    }
}
```

```slint
export component Example inherits Window {
    width: 200px;
    height: 100px;
    VerticalLayout {
        cross-axis-alignment: end;
        Rectangle { background: red; preferred-width: 30px; preferred-height: 20px; }
        Rectangle { background: blue; preferred-width: 60px; preferred-height: 20px; }
        Rectangle { background: green; preferred-width: 90px; preferred-height: 20px; }
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/layouts/verticallayout.md

---

## FlexboxLayout

`FlexboxLayout` — гибкий box-layout, раскладывающий детей в строки или столбцы с автоматическим переносом. Реализует CSS-Flexbox-подобную модель для гибкого, адаптивного UI.

- Используйте `FlexboxLayout`, когда элементы должны переноситься: не поместившиеся продолжаются на следующей строке. Поэтому `flex-wrap` по умолчанию `wrap` — в отличие от CSS.
- Для одной строки/столбца берите более простые и быстрые `HorizontalLayout`/`VerticalLayout` — если только не нужен `flex-direction`, меняющийся во время выполнения, или реверсивные направления (`row-reverse` / `column-reverse`).
- Алгоритм раскладки целиком реализован библиотекой [taffy](https://github.com/DioxusLabs/taffy).

### Overview / перенос

В направлении `row` элементы кладутся слева направо; при исчерпании ширины автоматически переносятся на следующую строку. В `column` — сверху вниз с переносом на следующий столбец при исчерпании высоты.

Подводные камни wrapping-`column`-контейнера:
- Wrapping column-контейнер сообщает ширину всех своих столбцов, только если его `height` задана plain length (например, `height: 200px`); `phx` и `rem` не считаются — зависят от scale factor и дефолтного размера шрифта, известных только во время выполнения. Высоту задавайте на самом контейнере, на наследуемом компоненте или в месте использования. Высота от родительского layout'а, процент или выражение дают ширину лишь одного столбца (как у CSS column flex container с автоматической высотой). Высота на корне компонента, используемого в другом месте, не считается для его элементов (каждое использование может её переопределить).
- `wrap` column-контейнер никогда не переносится в столбцы шире собственной ширины: контент переливается вниз, как `Text` с word-wrap при нехватке высоты. `wrap-reverse` всё же переносит, поскольку его строки привязаны к противоположному краю.
- Чтобы перенос работал без задания высоты, дайте контейнеру больше ширины — через `horizontal-stretch` или `min-width`: он переносится в любую полученную ширину.

### Свойства FlexboxLayout

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `spacing` | `length` | — | Расстояние между элементами (в CSS Flexbox — "gap"; в Slint "spacing" для единообразия). Одно значение для горизонтальной и вертикальной осей. |
| `spacing-horizontal` | `length` | значение `spacing` | Горизонтальное расстояние (CSS "column-gap"). |
| `spacing-vertical` | `length` | значение `spacing` | Вертикальное расстояние (CSS "row-gap"). |
| `padding` | `length` | — | Padding вокруг раскладки; одно значение на все стороны. |
| `padding-left` / `padding-right` / `padding-top` / `padding-bottom` | `length` | значение `padding` | Padding соответствующей стороны. |
| `alignment` | enum `LayoutAlignment` | `start` | Выравнивание элементов по главной оси (CSS "justify-content"). При `stretch` элементы растут вдоль главной оси, заполняя каждую линию, с весом `horizontal-stretch` (row) / `vertical-stretch` (column); когда все факторы 0, свободное место делится поровну. `max-width`/`max-height` ограничивают рост; место, которое capped-элемент не смог занять, остаётся свободным в конце линии. В CSS рост задаётся per-item через `flex-grow`. |
| `flex-direction` | enum `FlexboxLayoutDirection` | `row` | Основное направление: `row` — горизонтально слева направо; `column` — вертикально сверху вниз; `row-reverse` — справа налево (от правого края); `column-reverse` — снизу вверх (от нижнего края). |
| `cross-axis-line-alignment` | enum `LayoutAlignment` | `stretch` | Распределение flex-линий вдоль поперечной оси (CSS "align-content"; имя парное к `cross-axis-alignment`, которая выравнивает элементы внутри одной линии). |
| `cross-axis-alignment` | enum `CrossAxisAlignment` | `stretch` | Выравнивание отдельных элементов по поперечной оси внутри каждой flex-линии (CSS "align-items"). |
| `flex-wrap` | enum `FlexboxLayoutWrap` | `wrap` | Переносятся ли элементы на несколько линий, когда не помещаются в контейнер. По умолчанию `wrap`, в отличие от CSS (`nowrap`). |

### Свойства ячеек FlexboxLayout

| Свойство | Тип | По умолчанию | Смысл |
|---|---|---|---|
| `cross-axis-self-alignment` | enum `CrossAxisAlignment` | `auto` | Переопределяет `cross-axis-alignment` контейнера для элемента (CSS "align-self"); `auto` — значение контейнера. |
| `layout-order` | `int` | `0` | Визуальный порядок, как CSS `order`: по возрастанию значения, при равных — порядок объявления. Фокус с клавиатуры ходит в порядке объявления. |

### Соответствие CSS

| CSS | Slint |
|---|---|
| `flex-direction` | `flex-direction` |
| `flex-wrap` | `flex-wrap`, но default `wrap` (CSS: `nowrap`) |
| `justify-content` | `alignment` |
| `align-items` | `cross-axis-alignment` |
| `align-content` | `cross-axis-line-alignment` |
| `gap` | `spacing` |
| `column-gap` | `spacing-horizontal` |
| `row-gap` | `spacing-vertical` |
| `padding` | `padding`, `padding-left` / `-right` / `-top` / `-bottom` |

Per-item CSS-свойства выражаются через свойства, которые уже используют другие layout'ы:

| CSS | Slint |
|---|---|
| `flex-grow` | `alignment: stretch` на контейнере, с весом per-item `horizontal-stretch` / `vertical-stretch`; `max-width` / `max-height` ограничивают рост (не занятое capped-элементом место остаётся свободным) |
| `flex-shrink` | ничего включать не нужно: каждый элемент сжимается пропорционально preferred size; `min-width` / `min-height` отказываются от сжатия |
| `flex-basis` | `preferred-width` (row) / `preferred-height` (column) |
| `align-self` | `cross-axis-self-alignment` |

```slint
// Направление row (default); при flex-direction: column элементы кладутся сверху вниз
// с переносом на следующий столбец при нехватке высоты
export component Foo inherits Window {
    width: 300px;
    height: 150px;
    FlexboxLayout {
        spacing: 8px;
        padding: 8px;
        flex-direction: row;
        Rectangle { background: red; width: 60px; height: 50px; }
        Rectangle { background: blue; width: 60px; height: 50px; }
        Rectangle { background: yellow; width: 60px; height: 50px; }
        Rectangle { background: green; width: 60px; height: 50px; }
        Rectangle { background: purple; width: 60px; height: 50px; }
    }
}
```

Источник: https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout.md

---

## Свойства дочерних элементов внутри layout-контейнеров (сводка)

Специальные свойства, которые получает элемент-ребёнок внутри layout-контейнера (точно по источникам):

| Контейнер | Свойства ребёнка | Тип | Default | Смысл |
|---|---|---|---|---|
| `GridLayout` | `row` | `int` | `auto` | Индекс строки; установка сбрасывает столбец в 0, если не задан явно. |
| `GridLayout` | `col` | `int` | `auto` | Индекс столбца (переопределяет последовательное назначение). |
| `GridLayout` | `rowspan` | `int` | `1` | Число занимаемых строк. |
| `GridLayout` | `colspan` | `int` | `1` | Число занимаемых столбцов. |
| `HorizontalLayout`, `VerticalLayout`, `FlexboxLayout` | `cross-axis-self-alignment` | enum `CrossAxisAlignment` | `auto` | Переопределяет container'овский `cross-axis-alignment`; `auto` — взять значение контейнера. |
| `HorizontalLayout`, `VerticalLayout`, `FlexboxLayout` | `layout-order` | `int` | `0` | Визуальный порядок по возрастанию значения; фокус ходит в порядке объявления. |

Привязки к `row`/`col`/`rowspan`/`colspan` в `GridLayout` обязаны быть compile-time константами. Элемент `Row` в `GridLayout` назначает детям строки неявно и последовательно.

Размерные свойства, которые layout'ы учитывают у детей (упомянуты на страницах layout'ов; сами свойства — встроенные, см. [slint-builtins](slint-builtins.md)):

- `width` / `height` — фиксируют размер ребёнка; иначе размер вычисляет layout.
- `min-width` / `max-width` / `min-height` / `max-height` — констрейнты: препятствуют растяжению ячейки GridLayout; отказ от сжатия (аналог `flex-shrink`) в FlexboxLayout; кламп preferred-размера при `cross-axis-alignment` != `stretch`.
- `preferred-width` / `preferred-height` — база расчёта размера и аналог `flex-basis` в FlexboxLayout (`preferred-width` в row, `preferred-height` в column); при `cross-axis-alignment` `start`/`end`/`center` элемент берётся preferred-размером с клампом к min/max.
- `horizontal-stretch` / `vertical-stretch` — stretch-факторы: вес роста при `alignment: stretch` (FlexboxLayout; при всех нулевых факторах свободное место делится поровну); фактор растяжения в HorizontalLayout/VerticalLayout.
- В `FlexboxLayout` каждый ребёнок сжимается пропорционально preferred size (opt-out только через `min-width`/`min-height`).

Общие свойства контейнеров (spacing/padding/alignment):

| Свойство | GridLayout | HorizontalLayout | VerticalLayout | FlexboxLayout |
|---|---|---|---|---|
| `spacing` | да (обе оси) | да | да | да (обе оси) |
| `spacing-horizontal` / `spacing-vertical` | да | — | — | да (CSS column-gap / row-gap) |
| `padding` + `padding-left/right/top/bottom` | да | да | да | да |
| `alignment` (главная ось, `LayoutAlignment`) | — | да (default `stretch`) | да (default `stretch`) | да (default `start`, CSS justify-content) |
| `cross-axis-alignment` (`CrossAxisAlignment`, default `stretch`) | — | да (вертикальная ось) | да (горизонтальная ось) | да (CSS align-items) |
| `cross-axis-line-alignment` (`LayoutAlignment`, default `stretch`) | — | — | — | да (CSS align-content) |
| `flex-direction` / `flex-wrap` | — | — | — | да |

---

## Правила box-раскладки и доставки событий (проверено на 1.19.1 по исходникам и зондами)

Действует для `HorizontalLayout` и `VerticalLayout`. Первоисточник — `i-slint-core-1.19.1/layout.rs`: `box_layout_info`, `box_layout_info_ortho`, `solve_box_layout`, `solve_box_layout_ortho` и `LayoutInfo::merge`.

| Ось | `min` | `max` | `preferred` | `stretch` |
|---|---|---|---|---|
| Главная (направление раскладки) | сумма по ячейкам | сумма по ячейкам (с насыщением) | сумма | сумма |
| Поперечная | `max` по ячейкам | **`min` по ячейкам** | `max` по ячейкам | **`min` по ячейкам** |

- Ячейка без явного размера (обычный `Rectangle`, `TouchArea`) имеет `LayoutInfo { min: 0, max: ∞, preferred: 0, stretch: 1 }` — видно в сгенерированном коде. Ячейка с явным `width`/`height` получает `min = max = значение` и не растёт и не сжимается.
- **Следствие 1.** Один ребёнок с конечным `max` ограничивает всю раскладку по поперечной оси. Ряд чипов фиксированной ширины внутри `VerticalLayout` зажимал колонку текста над ним до ширины этого ряда. Лечение — заполнитель без размера: `Rectangle { horizontal-stretch: 1; }` (его `max = ∞`).
- **Следствие 2.** При `alignment: stretch` (по умолчанию) ячейки без явного размера растут в свободное место; при `start`/`center`/`end` и свободном месте каждая получает свой preferred-размер. Чтобы строка «обнимала» содержимое, задайте ей явный `height: body.preferred-height`.
- Поперечная ось: `cross-axis-alignment: stretch` (по умолчанию) — ячейка получает весь размер (в пределах своих `min`/`max`) и встаёт у padding'а; `center` — preferred-размер и центр.

**Доставка событий указателя** (`internal/core/input.rs`, `send_mouse_event_to_item`):

1. Если точка лежит в геометрии элемента (или элемент клипает детей), вызывается его `input_event_filter_before_children` — у `TouchArea` именно он ставит `has-hover` и `mouse-x`/`mouse-y`; иначе результат `ForwardAndIgnore`.
2. Событие уходит детям в порядке `FrontToBack`: последний объявленный ребёнок первым, экземпляры `for` — от последнего к первому (`model/repeater.rs`).
3. Только если ни один ребёнок не принял событие, вызывается собственный `input_event` элемента.

Принявший элемент (`EventAccepted`, `GrabMouse`) прекращает обход. Ребёнок, вылезший за границы родителя, **получает** события там, где вылез: в простом зонде тулбар следующей строки с `y: -12px` забирал hover у строки над ним, и клик по нему срабатывал.

**Практический вывод для тулбара по hover.** Тулбар, который виден только пока наведена своя строка и при этом свешивается на соседнюю, ведёт себя нестабильно. В зонде, повторяющем журнал (`ScrollView` с прокруткой, обёртки `VerticalLayout`, внутри тулбара подложка `TouchArea`, кнопка и закрытый `PopupWindow`), после ухода указателя в свисающую часть hover получала строка над ним, а клик по кнопке не доходил. Надёжное решение — держать такой тулбар внутри прямоугольника своей строки: в spider под него отведена полоса `headroom` в верхней части строки.

**Оверлей над подложкой, закрывающей его по клику.** Схема «полнооконный `TouchArea`-подложка, а поверх него панель» требует, чтобы панель сама принимала ввод. Slint отдаёт событие не самому верхнему элементу, а первому сверху, который его *принимает*: `Rectangle`, `Text` и раскладки события не принимают, стандартный `ScrollView` при `mouse-drag-pan-enabled: false` игнорирует нажатия мыши (`accepts_pan_event` → `ForwardAndIgnore` в `items/flickable.rs`). Поэтому клик по фону, тексту или пустому месту прокрутки панели проваливается сквозь неё в подложку: в spider клик по аватару в профиле закрывал профиль. Лечение — первым ребёнком корня панели объявить свою `TouchArea`: она примет всё, что не взяли лежащие поверх кнопки.

С колесом то же. `TouchArea` без обработчика `scroll-event` отвечает `reject` и снимает с себя `has-hover`, событие уходит дальше — к `Flickable` за панелью, если его геометрия содержит точку (`Flickable` игнорирует колесо, только когда содержимое не больше области просмотра). Удерживает его `scroll-event(event) => { return accept; }` в подложке панели; собственный `ScrollView` панели стоит поверх и берёт колесо первым, когда ему есть что прокручивать. В spider колесо над профилем без боковой панели крутило журнал за ним.

Проверка — сцены `client/examples/screenshots/scenes.rs`: `10-profile-stays-open` (клик по аватару и по пустому месту панели), `13-wheel-stays-in-profile` (хеш области журнала до и после колеса), `14-click-outside-closes-profile`; до исправления первые две падали. Условие сцены с колесом: за панелью должен лежать журнал, который она закрывает, иначе сцена проходит вхолостую.

**Фокус и клавиатура** (`internal/core/window.rs`: `process_key_input`, `ensure_tree_instantiated`; проверено на 1.19.1 по исходникам и сценами spider):

- Клавиша доставляется только по цепочке от сфокусированного элемента вверх до окна: сначала `capture-key-pressed` каждого `FocusScope` этой цепочки, затем `key-pressed` от сфокусированного вверх. Если сфокусированный элемент уничтожен (слабая ссылка `focus_item` больше не поднимается) или скрыт, цепочка пуста — **клавиши не получает никто**, в том числе `capture-key-pressed` корня; работает только Tab. В spider после закрытия панели треда, когда её поле ввода было в фокусе, Esc переставал закрывать профиль. Лечение — на уровне окна следить за тем, что уничтожает сфокусированное (`changed` глобальных свойств), и возвращать фокус корню: `if (!TextInputInterface.text-input-focused) { keys.focus(); }`.
- Порядок после события: `ensure_tree_instantiated` сначала перестраивает дерево (`Repeater`, `Conditional`), и только потом запускает `changed`-обработчики (`ChangeTracker::run_change_handlers_once`). Обработчик `changed` внутри уничтожаемого элемента уже не выполнится, а снаружи увидит состояние *после* уничтожения.
- Нажатие мыши на элемент, не принимающий фокус (`TouchArea`, `Rectangle`), **не отнимает** фокус у текстового поля. Фокус уходит, только когда его берёт другой элемент (`TextInput` и `StyledText` с `selectable: true` — при нажатии) или когда сфокусированный элемент скрыт или уничтожен.
- `PopupWindow` при открытии забирает фокус: текущему элементу приходит `FocusOut` с причиной `PopupActivation`, фокус выставляется элементу попапа. Поле ввода под ним перестаёт получать клавиши. Список-автодополнение над полем ввода делают поэтому не `PopupWindow`, а оверлеем внутри самого компонента: `Rectangle` с `y: -self.height - 4px`, всегда создан и `visible` по требованию. Он рисуется поверх предыдущих братьев (журнала) и фокус не трогает. Подложкой в нём нужна своя `TouchArea`, иначе клики по пустому месту списка проваливаются в журнал (см. выше про оверлей над подложкой).

**Элемент под `if` нельзя адресовать по id.** Для `if cond: desk := Rectangle { … }` обращение снаружи даёт ошибку компилятора `Cannot access id 'desk'`; то же для элемента, лежащего внутри чужого `if`. Состояние из такой ветки наружу передают через `global` (в spider — `Typing.thread-mention-open`), «залипание» значения после уничтожения элемента отсекают маской на существование ветки (`AppData.side-panel == SidePanel.thread && …` — существование ветки), а новый экземпляр сбрасывает значение в `init`. Сцены: `31-escape-puts-the-list-away-first`, `37-escape-closes-the-profile` — вторая падала до возврата фокуса окну и падает без маски.

Порядок `Escape` в spider: сначала список имён в композере (`capture-key-pressed` корня возвращает `reject`, событие доходит до `TextInput`), затем профиль, затем боковая панель.

Устройство событий изнутри — в [slint-internals](slint-internals.md); синтетические события из Rust — в [slint-rust-window-platform](slint-rust-window-platform.md).

Источник: исходники крейтов `i-slint-core-1.19.1` (`layout.rs`, `input.rs`, `item_tree.rs`, `model/repeater.rs`, `items/flickable.rs`, `items/input_items.rs`) из `~/.cargo/registry`; сгенерированный код `target/debug/build/spider-*/out/app.rs`; зонды на `slint!` и сцены `examples/screenshots/` проекта spider.

---

## Источники

- https://docs.slint.dev/latest/docs/slint/reference/window/window.md (файл reference_window_window.md)
- https://docs.slint.dev/latest/docs/slint/reference/window/dialog.md (reference_window_dialog.md)
- https://docs.slint.dev/latest/docs/slint/reference/window/popupwindow.md (reference_window_popupwindow.md)
- https://docs.slint.dev/latest/docs/slint/reference/window/contextmenuarea.md (reference_window_contextmenuarea.md)
- https://docs.slint.dev/latest/docs/slint/reference/window/tooltip.md (reference_window_tooltip.md)
- https://docs.slint.dev/latest/docs/slint/reference/window/systemtrayicon.md (reference_window_systemtrayicon.md)
- https://docs.slint.dev/latest/docs/slint/reference/window/windowmovearea.md (reference_window_windowmovearea.md)
- https://docs.slint.dev/latest/docs/slint/reference/layouts/gridlayout.md (reference_layouts_gridlayout.md)
- https://docs.slint.dev/latest/docs/slint/reference/layouts/horizontallayout.md (reference_layouts_horizontallayout.md)
- https://docs.slint.dev/latest/docs/slint/reference/layouts/verticallayout.md (reference_layouts_verticallayout.md)
- https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout.md (reference_layouts_flexboxlayout.md)
