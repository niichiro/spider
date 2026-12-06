---
name: slint-material
description: Справочник по Material Design 3 библиотеке Slint (`@material`): подключение, все компоненты с API, struct/enum, темизация (палитра/типографика/метрики/анимации), галерея-пример, версии.
metadata:
  type: reference
---

# Slint Material — Material Design 3 для Slint

**Что здесь:** полный API официальной Material 3 библиотеки Slint (имя библиотеки `material`, импорт `@material`): подключение к Rust-проекту, все экспортируемые компоненты, свойства/callback'и/функции, глобальные struct/enum, темизация, галерея-пример, карта исходников, версии и релизы.
**Когда читать:** перед написанием или правкой любого `.slint`-кода UI проекта «spider» (весь UI задуман на Material-библиотеке) и при выборе цветов/типографики/отступов. Базовый Slint-язык — см. [slint-lang-types](slint-lang-types.md), встроенные элементы — [slint-builtins](slint-builtins.md), стандартные виджеты и глобальные `Palette`/`ColorScheme` — [slint-std-widgets](slint-std-widgets.md), настройка Slint в Rust — [slint-rust-setup](slint-rust-setup.md).

## Обзор и версии

- Официальный набор компонентов Material Design 3 для Slint; для Android, тач-embedded и десктопа. Лицензия исходников — **MIT** (`src/LICENSE.md`).
- Текущий релиз: **Material Components 1.1.0**, требует **Slint ≥ 1.18** (предыдущий — 1.0). В репозитории (master c841fb4, 2026-12-05) в разработке 1.20.0; `slint-project.json` библиотеки: `{ "edition": "1.20", "main": "material.slint" }`.
- Это **не Rust-крейт**: набор `.slint`-файлов (ZIP релиза), подключается через `library-paths`; из Rust нужна только зависимость `slint` (см. [slint-rust-setup](slint-rust-setup.md)).
- Документация: https://material.slint.dev/getting-started/ , changelog https://material.slint.dev/changelog/ , демо WASM https://material.slint.dev/wasm/ , APK https://material.slint.dev/apk/slint_material.apk , шаблоны: https://github.com/slint-ui/material-rust-template (также cpp/nodejs/python).
- `material.slint` реэкспортирует все компоненты, items и styling-глобалы.

Источник: ui-libraries/material/src/README.md, ui-libraries/material/Cargo.toml, ui-libraries/material/src/slint-project.json, docs/src/content/docs/getting-started.mdx, docs/src/content/docs/releases.mdx

## Подключение к проекту (Rust)

1. Скачать и распаковать релиз (ZIP `material-1.1.0.zip`) в каталог проекта.
2. В проектном файле приложения (`*.json`, передаваемый в `slint_build::compile`) замапить `material` на `slint-project.json` релиза (Material сохраняет свой edition независимо от edition приложения):

```json
{
    "edition": "1.20",
    "main": "ui/main.slint",
    "library-paths": {
        "material": "material-1.1.0/slint-project.json"
    }
}
```

3. Указать каталог проектного файла при сборке:

```rust
// build.rs
fn main() {
    slint_build::compile(".").unwrap();
}
```

(Другие языки: C++ `slint_target_sources(my_application .)`, Node `slint.loadFile(".")`, Python `slint.load_file(".")`.)

4. Импорт в `.slint`: `import { FilledButton } from "@material";`. В галерее маппинг относительный: `"material": "../../src/slint-project.json"`; её `build.rs` — `slint_build::compile(".").expect("Slint build failed")`. В галерее маппинг относительный: `"material": "../../src/slint-project.json"`.

Источник: docs/src/content/docs/getting-started.mdx, examples/gallery/slint-project.json, examples/gallery/build.rs

## Сводная таблица «компонент → назначение → файл»

Пути от `ui-libraries/material/src/ui/`. Экспорт — через `src/material.slint`.

| Компонент | Назначение | Файл |
| --- | --- | --- |
| `MaterialWindow` | корневое окно с Material-темой/фоном | components/material_window.slint |
| `MaterialWindowAdapter` (global) | мост для `disable_hover` | components/material_window.slint |
| `AppBar` | верхняя панель (title + ведущая/замыкающая кнопка) | components/app_bar.slint |
| `SmallAppBar` / `MediumAppBar` / `LargeAppBar` | варианты app bar по высоте | components/app_bar.slint |
| `BottomAppBar` | нижняя панель: иконки + FAB | components/bottom_app_bar.slint |
| `SearchBar` | поле поиска с иконками, аватаром, результатами | components/search_bar.slint |
| `TabBar` / `SecondaryTabBar` | строка вкладок (вторичные вкладки) | components/tab_bar.slint |
| `NavigationBar` | нижняя навигация (мобильная) | components/navigation_bar.slint |
| `NavigationRail` | вертикальная навигация (планшет/десктоп) | components/navigation_rail.slint |
| `NavigationDrawer` / `ModalNavigationDrawer` | боковая панель навигации (постоянная/модальная) | components/navigation_drawer.slint |
| `Drawer` / `ModalDrawer` / `DrawerHeader` | боковая шторка (модальная выезжает слева/справа) | components/drawer.slint |
| `Badge` | маленький индикатор статуса/счётчик | components/badge.slint |
| `ElevatedButton` / `FilledButton` / `TonalButton` / `OutlineButton` / `TextButton` | кнопки | components/elevated_button.slint, filled_button.slint, tonal_button.slint, outline_button.slint, text_button.slint |
| `FloatingActionButton` | круглая FAB (`FABStyle`) | components/floating_action_button.slint |
| `IconButton` / `FilledIconButton` / `TonalIconButton` / `OutlineIconButton` | иконкные кнопки | components/icon_button.slint, filled_icon_button.slint, tonal_icon_button.slint, outline_icon_button.slint |
| `SegmentedButton` | группа взаимоисключающих опций | components/segmented_button.slint |
| `ElevatedCard` / `FilledCard` / `OutlinedCard` | карточки | components/card.slint |
| `CheckBox` / `CheckBoxTile` | чекбокс / чекбокс + текст (ListTile) | components/check_box.slint |
| `RadioButton` / `RadioButtonTile` | радиокнопка / радиокнопка + текст | components/radio_button.slint |
| `Switch` | переключатель on/off | components/switch.slint |
| `ActionChip` / `FilterChip` / `InputChip` | чипы | components/chip.slint |
| `TextField` | однострочный ввод с иконками/label | components/text_field.slint |
| `DropDownMenu` | выпадающий выбор (через TextField) | components/drop_down_menu.slint |
| `PopupMenu` | временное меню выбора | components/menu.slint |
| `Dialog` / `FullscreenDialog` | модальный диалог / на весь экран | components/dialog.slint |
| `Modal` | фоновая подложка-модал | components/modal.slint |
| `ModalBottomSheet` | модальная шторка снизу | components/bottom_sheet.slint |
| `SnackBar` | краткое сообщение снизу (+action/close) | components/snack_bar.slint |
| `ToolTip` | подсказка при наведении | components/tooltip.slint |
| `DatePickerPopup` (+ `DatePickerAdapter`, `Date`) | выбор даты | components/date_picker.slint |
| `TimePickerPopup` (+ `Time`) | выбор времени (циферблат) | components/time_picker.slint |
| `CircularProgressIndicator` / `LinearProgressIndicator` | индикаторы прогресса | components/progress_indicator.slint |
| `Slider` | выбор значения из диапазона | components/slider.slint |
| `ScrollView` / `ListView` | прокрутка / список (наследует ScrollView) | components/scroll_view.slint, list_view.slint |
| `Vertical` / `Horizontal` / `Grid` | layout'ы с Material-отступами | components/vertical.slint, horizontal.slint, grid.slint |
| `ListTile` / `Avatar` | строка списка / круглая аватарка | components/list.slint |
| `VerticalDivider` / `HorizontalDivider` | разделители | components/divider.slint |
| `Elevation` | контейнер с тенями уровней 1–5 | components/elevation.slint |
| `StateLayerArea` / `StateLayer` / `Ripple` / `FocusTouchArea` | state-layer, ripple, фокус-тач-область | components/state_layer.slint |
| `ExtendedTouchArea` | TouchArea с тултипом и клавиатурной активацией | components/extended_touch_area.slint |
| `Icon` | Image 18px с colorize | components/icon.slint |
| `MaterialText` | Text с `TextStyle` | components/material_text.slint |
| items: `ListItem`, `NavigationItem`, `NavigationGroup`, `MenuItem`, `SegmentedItem`, `Time`, `IconButtonItem`, `Date` | структуры данных | items/list_item.slint, items/navigation_item.slint, items/menu_item.slint, components/segmented_button.slint, components/time_picker.slint, components/bottom_app_bar.slint, components/date_picker.slint |
| styling: `MaterialPalette`, `MaterialScheme(s)`, `MaterialTypography`, `MaterialStyleMetrics`, `MaterialAnimations` | глобалы темизации | styling/material_palette.slint, material_schemes.slint, material_typography.slint, material_style_metrics.slint, material_animations.slint |

Внутренние иконки библиотеки: global `Icons` (ui/icons/icons.slint + ui/icons/*.svg) — НЕ экспортируется из `@material`.

Источник: ui-libraries/material/src/material.slint, ui-libraries/material/src/ui/

## Глобальные struct и enum

Все импортируются из `@material`. Имена полей — как в источнике (docs; в исходниках часть полей snake_case, Slint принимает обе формы).

| Struct | Поля |
| --- | --- |
| `IconButtonItem` | `icon: image`, `tooltip: string`, `enabled: bool` |
| `ListItem` | `text: string`, `supporting_text: string`, `avatar-icon: image`, `avatar-text: string`, `avatar-background: color`, `avatar-foreground: color`, `action-button-icon: image` |
| `MenuItem` | `icon: image`, `text: string`, `trailing_text: string`, `enabled: bool` |
| `NavigationItem` | `icon: image`, `selected-icon: image`, `text: string`, `show-badge: bool`, `badge: string` |
| `NavigationGroup` | `title: string`, `items: [NavigationItem]` |
| `SegmentedItem` | `icon: image`, `text: string` |
| `Time` | `hour: int`, `minute: int`, `second: int` |
| `Date` (из исходника, components/date_picker.slint) | `year: int`, `month: int`, `day: int` |

| Enum | Значения |
| --- | --- |
| `CheckState` | `unchecked`, `partially-checked`, `checked` |
| `FABStyle` | `small`, `standard`, `large` |
| `LayoutAlignment` | `stretch`, `center`, `start`, `end`, `space-between`, `space-around`, `space-evenly` (стандартный enum Slint) |
| `ScrollBarPolicy` | `as-needed`, `always-off`, `always-on` (стандартный enum Slint) |

Источник: docs/src/content/docs/reference/global-structs-enums.mdx, docs/src/content/collections/{structs,enums}/*.md, ui-libraries/material/src/ui/components/{date_picker,segmented_button,bottom_app_bar}.slint

## Темизация

Global `MaterialPalette` хранит `in`-свойство `schemes: MaterialSchemes` (light+dark) и отдает цвета `out property <color>` в snake_case; активная схема = `Palette.color_scheme == ColorScheme.dark ? schemes.dark : schemes.light` (глобалы `Palette`/`ColorScheme` — std-widgets, см. [slint-std-widgets](slint-std-widgets.md)). Переключение: `Palette.color_scheme = ColorScheme.dark;` (как в галерее) или замена обеих схем из Rust: `MaterialPalette::get(&ui).set_schemes(...)`.

### MaterialScheme / MaterialSchemes (struct, styling/material_schemes.slint)

`MaterialSchemes { light: MaterialScheme, dark: MaterialScheme }`. `MaterialScheme` — 48 полей, все `color`:

`primary, surfaceTint, onPrimary, primaryContainer, onPrimaryContainer, secondary, onSecondary, secondaryContainer, onSecondaryContainer, tertiary, onTertiary, tertiaryContainer, onTertiaryContainer, error, onError, errorContainer, onErrorContainer, background, onBackground, surface, onSurface, surfaceVariant, onSurfaceVariant, outline, outlineVariant, shadow, scrim, inverseSurface, inverseOnSurface, inversePrimary, primaryFixed, onPrimaryFixed, primaryFixedDim, onPrimaryFixedVariant, secondaryFixed, onSecondaryFixed, secondaryFixedDim, onSecondaryFixedVariant, tertiaryFixed, onTertiaryFixed, tertiaryFixedDim, onTertiaryFixedVariant, surfaceDim, surfaceBright, surfaceContainerLowest, surfaceContainerLow, surfaceContainer, surfaceContainerHigh, surfaceContainerHighest`

### MaterialPalette (styling/material_palette.slint)

`out` цвета (вычисляются из активной схемы, имена в snake_case): `primary, surface_tint, on_primary, primary_container, on_primary_container, secondary, on_secondary, secondary_container, on_secondary_container, tertiary, on_tertiary, tertiary_container, on_tertiary_container, error, on_error, error_container, on_error_container, background, on_background, surface, on_surface, surface_variant, on_surface_variant, outline, outline_variant, shadow, scrim, inverse_surface, inverse_on_surface, inverse_primary, primary_fixed, on_primary_fixed, primary_fixed_dim, on_primary_fixed_variant, secondary_fixed, on_secondary_fixed, secondary_fixed_dim, on_secondary_fixed_variant, tertiary_fixed, on_tertiary_fixed, tertiary_fixed_dim, on_tertiary_fixed_variant, surface_dim, surface_bright, surface_container_lowest, surface_container_low, surface_container, surface_container_high, surface_container_highest`.

Прочие `out`-свойства:

| Свойство | Значение |
| --- | --- |
| `shadow_15` | `#000000.with_alpha(15%)` |
| `shadow_30` | `#000000.with_alpha(30%)` |
| `state_layer_opacity_hover` | `8%` (float) |
| `state_layer_opacity_focus` | `10%` |
| `state_layer_opacity_press` | `10%` |
| `state_layer_opacity_disabled` | `12%` |
| `state_layer_opacity_drag` | `16%` |
| `disable_opacity` | `38%` |
| `background_modal` | `#000000.with_alpha(50%)` |

`in property <MaterialSchemes> schemes` — встроенные дефолты light/dark определены в файле (light primary `rgb(68,94,145)`, background `rgb(249,249,255)`, dark primary `rgb(173,198,255)`, background `rgb(17,19,24)` и т.д. — полный набор в материале файла).

```slint
import { Palette } from "std-widgets.slint";
// переключение dark/light (галерея):
if Palette.color_scheme == ColorScheme.light {
    Palette.color_scheme = ColorScheme.dark;
    return;
}
Palette.color_scheme = ColorScheme.light;
```

```rust
// загрузка JSON-темы (галерея):
MaterialPalette::get(ui).set_schemes(theme.schemes.into());
```

### MaterialTypography и TextStyle (styling/material_typography.slint)

`struct TextStyle { font_size: length, font_weight: int }`. Веса: `regular: 300`, `medium: 600`, `semibold: 900`.

| Стиль (`out property <TextStyle>`) | font_size | font_weight |
| --- | --- | --- |
| `display_large` | 57px | regular (300) |
| `display_medium` | 45px | regular |
| `display_small` | 36px | regular |
| `headline_large` | 32px | regular |
| `headline_medium` | 28px | regular |
| `headline_small` | 24px | regular |
| `title_large` | 22px | regular |
| `title_medium` | 16px | medium (600) |
| `title_small` | 14px | medium |
| `label_large` | 14px | medium |
| `label_medium` | 12px | medium |
| `label_medium_prominent` | 12px | semibold (900) |
| `label_small` | 11px | medium |
| `body_large` | 16px | regular |
| `body_medium` | 14px | regular |
| `body_small` | 12px | regular |

Использование: `MaterialText { style: MaterialTypography.title_medium; }` (компонент `MaterialText` применяет font_size/weight/color `MaterialPalette.on_background`, `overflow: elide`).

### MaterialStyleMetrics (styling/material_style_metrics.slint)

Все `out property <length>`; имя = значение в px, ИСКЛЮЧЕНИЯ: `size_90` = **96px**, `icon_size_90` = **27px**.
- sizes: `size_1`…`size_640` → `1,2,3,4,6,8,14,16,18,20,24,30,32,36,38,40,48,49,52,56,64,72,80,90,200,256,344,360,572,640`
- icon: `icon_size_18/24/36/90` → 18,24,36,27
- padding: `padding_4`…`padding_56` → 4,6,8,10,12,14,16,20,24,28,30,44,56
- spacing: `spacing_2`…`spacing_52` → 2,4,6,8,12,16,40,52
- border_radius: `border_radius_2`…`border_radius_28` → 2,4,8,12,16,28

### MaterialAnimations (styling/material_animations.slint)

| Свойство | Тип | Значение |
| --- | --- | --- |
| `emphasized_easing` | easing | `cubic-bezier(0.05, 0.7, 0.1, 1.0)` |
| `emphasized_duration` | duration | 500ms |
| `emphasized_decelerate_duration` | duration | 400ms |
| `emphasized_accelerate_duration` | duration | 200ms |
| `standard_easing` | easing | `cubic-bezier(0, 0, 0, 1)` |
| `standard_decelerate_duration` | duration | 250ms |
| `standard_accelerate_duration` | duration | 200ms |
| `standard_fast_duration` | duration | 150ms |
| `ripple_easing` | easing | `ease_out` |
| `ripple_duration` | duration | 2s |
| `opacity_easing` | easing | `ease` |
| `opacity_duration` | duration | 250ms |

### JSON-темы галереи (Material Theme Builder export)

`examples/gallery/ui/themes/material_{slint,purple,red,green}_theme.json` — экспорт Material Theme Builder. Ключи верхнего уровня: `description` (тип+timestamp), `seed` (hex), `coreColors`, `extendedColors`, `schemes` (6 вариантов: `light`, `light-medium-contrast`, `light-high-contrast`, `dark`, `dark-medium-contrast`, `dark-high-contrast` — каждый содержит те же 48 полей, что `MaterialScheme`, hex-строки), `palettes`. В Rust: `serde_json` в camelCase-структуру → конвертация в `crate::MaterialScheme` через `Color::from_argb_u8` (css-парсер `css-color-parser2`) → `MaterialPalette::get(ui).set_schemes(...)`.

Источник: ui-libraries/material/src/ui/styling/*.slint, examples/gallery/src/lib.rs (mod theme), examples/gallery/ui/themes/material_slint_theme.json

## MaterialWindow

Корневое окно: наследует `Window`, фон = `MaterialPalette.background`. Свойства:

| Свойство | Тип | По умолчанию | Описание |
| --- | --- | --- | --- |
| `disable-hover` | bool | false | отключает hover-эффекты во всем приложении (тач-интерфейсы/a11y). Изменение транслируется в global `MaterialWindowAdapter.disable_hover` |

global `MaterialWindowAdapter { in property <bool> disable_hover; }` — state-layer компоненты читают его, чтобы подавить hover-слой.

```slint
import { MaterialWindow } from "@material";
export component Example inherits MaterialWindow {
    width: 400px;
    height: 300px;
    title: "Material Design App";
    Text { text: "Hello, Material Design!"; color: white; }
}
```

Rust (галерея, Android): `MaterialWindowAdapter::get(&ui).set_disable_hover(true);`

Источник: docs/src/content/docs/components/material_window.mdx, ui-libraries/material/src/ui/components/material_window.slint, examples/gallery/src/lib.rs

## App bars

### AppBar / SmallAppBar / MediumAppBar / LargeAppBar

`AppBar`: `show-background: bool` (фон или прозрачность), `leading-button: IconButtonItem` (в начале), `title: string`, `trailing-button: IconButtonItem` (единственная); callbacks `leading-button-clicked()`, `trailing-button-clicked()`.

```slint
import { AppBar } from "@material";
AppBar { title: "My App"; width: parent.width; height: parent.height; }
```

`SmallAppBar` / `MediumAppBar` / `LargeAppBar` (высота/padding растут; Large — крупный заголовок): `show-background: bool`, `leading-button: IconButtonItem`, `title: string`, `trailing-buttons: [IconButtonItem]`; callbacks `leading-button-clicked()`, `trailing-button-clicked(index: int)`. В исходнике варианты настраиваются через внутренний `BaseAppBar` (`horizontal_alignment`, `spacing`, `text_style` и др.).

### BottomAppBar

Нижняя панель с иконками и FAB. Свойства: `fab-icon: image`, `icon-buttons: [IconButtonItem]`. Callbacks: `fab-clicked()`, `icon-button-clicked(index: int)`.

```slint
import { BottomAppBar } from "@material";
BottomAppBar {
    height: 80px;
    icon-buttons: [
        { icon: @image-url("share.svg"), tooltip: "Share", enabled: true },
        { icon: @image-url("search.svg"), tooltip: "Search", enabled: true }
    ];
    fab-icon: @image-url("add.svg");
}
```

### NavigationBar

Нижняя навигация (мобайл). Свойства: `current-index: int` (in-out), `items: [NavigationItem]`. Callback: `index-changed(index: int)`. Функция `select(index: int)` — задокументирована; в исходнике реализована в `BaseNavigation` как `protected function` (доступна внутри компонента, извне меняйте `current-index`).

```slint
NavigationBar {
    height: 80px;
    current-index: 0;
    items: [
        { icon: @image-url("share.svg"), text: "Home" },
        { icon: @image-url("search.svg"), text: "Search" },
        { icon: @image-url("settings.svg"), text: "Settings" }
    ];
}
```

### NavigationRail

Вертикальная навигация. Свойства: `alignment: LayoutAlignment`, `current-index: int` (in-out), `fab-icon: image`, `has-menu: bool` (кнопка меню сверху), `items: [NavigationItem]`. Callbacks: `index-changed(index: int)`, `menu-clicked()`, `fab-clicked()`.

### SearchBar

Поле поиска. Свойства: `avatar-icon: image` (в docs заголовок «avatar»), `avatar-background: color` (по умолч. `#00000000`), `current-index: int` (in-out, выбранный результат), `empty-text: string` (текст при пустых результатах), `has-focus: bool`, `items: [ListItem]`, `leading-icon: image`, `placeholder-text: string`, `text: string` (in-out), `trailing-icon: image`. Callbacks: `action-button-clicked(index: int)`, `accepted(text: string)`, `edited(text: string)`, `key-pressed(event: KeyEvent) -> EventResult`, `key-released(event: KeyEvent) -> EventResult`, `item-activated(index: int) -> bool` (верните `true`, чтобы отменить стандартную подстановку текста; добавлено в 1.1.0). Функции: `focus()`, `clear-focus()`, `close-popup()` (1.1.0).

### TabBar / SecondaryTabBar

Строка вкладок: `current-index: int` (in-out), `items: [NavigationItem]`; callback `index-changed(index: int)`. `SecondaryTabBar` (из исходника) дополнительно: `indicator-height: length`, `indicator-radius: length`.

```slint
TabBar {
    items: [
        { icon: @image-url("share.svg"), text: "Home" },
        { icon: @image-url("search.svg"), text: "Search" }
    ];
}
```

Источник: docs/src/content/docs/components/AppBars/*.mdx, ui-libraries/material/src/ui/components/{app_bar,bottom_app_bar,navigation_bar,navigation_rail,search_bar,tab_bar}.slint

## Кнопки

### ElevatedButton / FilledButton / TonalButton / OutlineButton / TextButton

`FilledButton` (первичное действие), `ElevatedButton` (приподнятая), `TonalButton` (secondary-container фон), `OutlineButton` (обводка), `TextButton` (третичная, без фона, + `inverse: bool`). Свойства: `text: string`, `icon: image`, `tooltip: string`, `enabled: bool` (по умолч. true). Callback: `clicked()`.

```slint
import { FilledButton } from "@material";
FilledButton { text: "Click me"; width: 120px; height: 40px; }
```

### FloatingActionButton (FAB)

Круглая кнопка первичного действия. Свойства: `icon: image`, `text: string`, `tooltip: string`, `style: FABStyle` (`small`/`standard`/`large`). Callback: `clicked()`.

```slint
import { FloatingActionButton, FABStyle } from "@material";
FloatingActionButton { icon: @image-url("add.svg"); tooltip: "Add"; style: FABStyle.standard; }
```

### IconButton / FilledIconButton / TonalIconButton / OutlineIconButton

Общие свойства: `icon: image`, `checked-icon: image` (при checkable), `checkable: bool`, `checked: bool` (in-out), `enabled: bool` (по умолч. true), `tooltip: string`. Только `IconButton`: `has-error: bool`, `inline: bool` (по умолч. false — меньше, без фона), `inverse: bool`. Callback: `clicked()`.

```slint
import { IconButton } from "@material";
IconButton { icon: @image-url("menu.svg"); tooltip: "Menu"; }
```

### SegmentedButton

Группа опций, выбран один. Свойства: `current-index: int` (in-out), `items: [SegmentedItem]`. Callback: `index-changed(index: int)`. Функция `select(index: int)` (в исходнике — приватная внутренняя).

```slint
SegmentedButton {
    items: [
        { icon: @image-url("share.svg"), text: "Share" },
        { icon: @image-url("music_note.svg"), text: "Music" }
    ];
}
```

Источник: docs/src/content/docs/components/Buttons/*.mdx, ui-libraries/material/src/ui/components/{base_button,elevated_button,filled_button,tonal_button,outline_button,text_button,floating_action_button,icon_button,filled_icon_button,tonal_icon_button,outline_icon_button,segmented_button}.slint

## Карточки

### ElevatedCard / FilledCard / OutlinedCard

Группировка контента: elevated — с тенью (уровень 1), filled — фон `surface_container_highest`, outlined — обводка `outline` + фон `surface_container_low`. Свойство: `clickable: bool`. Callback: `clicked()` (только при `clickable: true`). Радиус скругления `border_radius_12`.

```slint
import { ElevatedCard } from "@material";
ElevatedCard { width: 200px; height: 150px; clickable: true; }
```

Источник: docs/src/content/docs/components/Cards/*.mdx, ui-libraries/material/src/ui/components/card.slint

## CheckBox / RadioButton / Switch

### CheckBox

Три состояния через `CheckState` (при `partially-checked` устанавливается `tristate`). Свойства: `check-state: CheckState` (in-out), `enabled: bool` (по умолч. true), `has-error: bool`, `tristate: bool`. Callback: `checked-state-changed(check-state: CheckState)` (1.1.0). Функции: `toggle()` (tristate: unchecked → partially → checked → unchecked), `set_check_state(check_state: CheckState)` (из исходника).

```slint
import { CheckBox, CheckState } from "@material";
CheckBox { check-state: CheckState.checked; }
```

### CheckBoxTile

CheckBox + текст в строке (наследует ListTile). Свойства: `text: string`, `check-state: CheckState` (in-out), `enabled: bool` (по умолч. true), `has-error: bool`, `tristate: bool`. Callback: `checked-state-changed(check-state: CheckState)`. Функции: `toggle()`, `set_check_state(...)`.

### RadioButton

Выбор одного из набора. Свойства: `checked: bool` (in), `enabled: bool` (по умолч. true). Callback: `clicked()`.

### RadioButtonTile

Радиокнопка + текст (наследует ListTile). Свойства: `checked: bool` (in), `enabled: bool` (по умолч. true). Callback: `radio-button-clicked()`.

```slint
RadioButtonTile {
    text: "Option 1";
    checked: selected-index == 0;
    radio-button-clicked => { selected-index = 0; }
}
```

### Switch

Переключатель. Свойства: `checked: bool` (in-out), `enabled: bool` (по умолч. true), `off-icon: image`, `on-icon: image`, `tooltip: string`. Функция: `toggle()`. Callback: `checked_state_changed(checked: bool)` (1.1.0).

```slint
Switch { checked: true; }
```

Источник: docs/src/content/docs/components/{Checkboxes,RadioButton,switch}/*.mdx, ui-libraries/material/src/ui/components/{check_box,radio_button,switch}.slint

## Чипы

### ActionChip

Компактный элемент действия. Свойства: `avatar-icon: image`, `avatar-background: color` (по умолч. `#00000000`), `enabled: bool` (по умолч. true), `has-focus: bool`, `icon: image`, `text: string`, `tooltip: string`. Callback: `clicked()`. Функции: `focus()`, `clear-focus()`.

### FilterChip

Чип-переключатель фильтра (при checked — галочка). Свойства: `checked: bool` (in-out), `enabled: bool` (по умолч. true), `has-focus: bool`, `icon: image`, `text: string`, `tooltip: string`. Callback: `clicked()`. Функции: `focus()`, `clear-focus()`, `toggle()`.

### InputChip

Чип пользовательского ввода (теги/контакты). Свойства: `avatar: image`, `avatar-background: color` (по умолч. `#00000000`), `checkable: bool` (по умолч. false), `checked: bool` (in-out), `enabled: bool` (по умолч. true), `has-focus: bool`, `leading-icon: image`, `text: string`, `tooltip: string`, `trailing-icon: image` (обычно close). Callbacks: `clicked()` (основная область), `trailing-icon-clicked()` (удаление чипа). Функции: `focus()`, `clear-focus()`, `toggle()` (при checkable).

```slint
InputChip {
    text: "Input";
    leading-icon: @image-url("edit.svg");
    trailing-icon: @image-url("close.svg");
}
```

Источник: docs/src/content/docs/components/Chips/*.mdx, ui-libraries/material/src/ui/components/chip.slint

## TextField

Однострочный ввод. Свойства:

| Свойство | Тип | По умолчанию | Описание |
| --- | --- | --- | --- |
| `label` | string | — | текст над полем (псевдоним прежнего `placeholder-text`) |
| `placeholder-text` | string | — | **deprecated** в 1.1.0 — используйте `label` |
| `supporting-text` | string | — | текст под полем (подсказки/ошибки) |
| `has-error` | bool | — | состояние ошибки |
| `leading-icon` / `trailing-icon` | image | — | иконки в начале/конце |
| `enabled` | bool | true | |
| `read-only` | bool | false | (из исходника) |
| `has-focus` | bool | — | out |
| `text` | string | — | in-out, редактируемый текст |
| `input-type` | enum `InputType` | `text` | назначение ввода (password, number, decimal, search, ...); добавлено в 1.1.0 |

Callbacks: `accepted(string)` (Enter), `edited(string)`, `key-pressed(KeyEvent) -> EventResult`, `key-released(KeyEvent) -> EventResult` (верните `accept`/`reject`), `leading-icon-clicked()`, `trailing-icon-clicked()`. Функции: `set-selection-offsets(anchor: int, focus: int)`, `select-all()`, `clear-selection()`, `cut()`, `copy()`, `paste()`.

```slint
import { TextField, Vertical } from "@material";
Vertical { TextField { label: "Name"; } }
```

## DropDownMenu и PopupMenu

### DropDownMenu

Выпадающий выбор; выбранный пункт отображается в поле. Свойства: `items: [MenuItem]`, `enabled: bool` (по умолч. true), `leading-icon: image`, `label: string` (над полем), `current-index: int` (in-out). Callback: `selected(index: int)`.

### PopupMenu

Меню на временном слое (наследует PopupWindow). Свойства: `items: [MenuItem]` (в исходнике также `current-index: int`, по умолч. -1). Callback: `activated(index: int)`. Использование — см. галерею: `color_menu.show()` / `color_menu.close()`.

```slint
PopupMenu {
    items: [ { text: "Copy" }, { text: "Cut" }, { text: "Paste" } ];
}
```

Источник: docs/src/content/docs/components/{text_field,drop_down_menu,popup_menu}.mdx, ui-libraries/material/src/ui/components/{text_field,drop_down_menu,menu}.slint

## Диалоги и всплывающие слои

### Dialog

Модальный диалог (наследует PopupWindow). Свойства: `title: string`, `icon: image`, `default-action-text: string` (первичная кнопка), `actions: [string]` (вторичные кнопки). Callbacks: `default-action-clicked()` (клик или Enter), `action-clicked(index: int)`.

```slint
Dialog { title: "Confirm Action"; default-action-text: "OK"; actions: ["Cancel"]; }
```

### FullscreenDialog

Диалог на весь экран (наследует PopupWindow). Свойства: `title: string`, `actions: [string]` (кнопки справа в заголовке), `has-focus: bool`. Callback: `action-clicked(index: int)`. Функции: `focus()`, `clear-focus()`. Поведение: закрытие по × (слева сверху) или Esc; fade-in; модальность; контент — `@children`.

### Modal

Фоновая подложка, блокирующая взаимодействие (полупрозрачный `MaterialPalette.background_modal`). Callback: `clicked()` (клик по фону). Контент — `@children` внутри TouchArea.

### ModalBottomSheet

Модальная шторка снизу (наследует PopupWindow, `close_policy: no_auto_close`; ширина `min(size_640, parent.width - 2*padding_56)`); контент — `@children`. Внутренние callbacks drag-handle: `drag_moved(offset_y: length)`, `pressed()`, `released()` (закрытие, если отпустили у нижнего края).

### SnackBar

Краткое сообщение внизу (наследует PopupWindow, `close_policy: no_auto_close`; показывать `sb.show()`). Свойства: `text: string`, `action-text: string`, `has-close-button: bool`. Callback: `action-clicked()` (кнопка также закрывает snackbar).

```slint
sb := SnackBar { text: "Message sent"; action-text: "Undo"; has-close-button: true; }
// clicked => { sb.show(); }
```

### ToolTip

Подсказка. Свойство: `text: string`. Используется автоматически кнопками (`tooltip`) и `ExtendedTouchArea`.

### Drawer / ModalDrawer / DrawerHeader

Боковая шторка. `Drawer`: свойство `title: string` (заголовок через DrawerHeader, скрыт при пустом), контент `@children`. `ModalDrawer` (наследует PopupWindow): `position-right: bool` (true — выезд справа), `title: string`; закрытие по клику на фон; анимация `standard_accelerate_duration`.

Источник: docs/src/content/docs/components/{Dialogs,modal,Sheets/modal_bottom_sheet,snack_bar,tooltip,modal_drawer}.mdx, ui-libraries/material/src/ui/components/{dialog,modal,bottom_sheet,snack_bar,tooltip,drawer}.slint

## Навигация: NavigationDrawer / ModalNavigationDrawer

Боковая панель навигации с группами. Свойства: `groups: [NavigationGroup]`, `current-group: int` (in-out), `current-index: int` (in-out, в пределах группы). Функция: `select(group-index: int, item-index: int)` (сделана public в 1.1.0). Callbacks: `selected(group-index: int, item-index: int)` (1.1.0), `item_pointer_event(group-index, item-index, event: PointerEvent, position: Point)` (1.1.0).

```slint
import { ModalNavigationDrawer, FilledButton } from "@material";
show_navigation_drawer := FilledButton {
    text: @tr("Open Navigation Drawer");
    clicked => { navigation_drawer.show(); }
}
navigation_drawer := ModalNavigationDrawer {
    width: 280px; height: parent.height;
    groups: [ { title: "Main", items: [
        { icon: @image-url("share.svg"), text: "Home" },
        { icon: @image-url("search.svg"), text: "Search" } ] } ];
}
```

Источник: docs/src/content/docs/components/Navigation/*.mdx, ui-libraries/material/src/ui/components/navigation_drawer.slint

## DatePickerPopup и TimePickerPopup

### DatePickerPopup

Выбор даты (наследует PopupWindow). Свойства: `title: string`, `date: Date` (начальная дата; `Date { year, month, day }`), `close-policy: PopupClosePolicy` (docs: по умолчанию `close_on_click`; в исходнике библиотеки установлен `close_policy: no_auto_close`, закрытие — через `close()`), `has-focus: bool`. Callbacks: `canceled()`, `accepted(date: Date)`. Функции: `show()`, `close()`, `focus()`, `clear-focus()`.

global `DatePickerAdapter` — pure callbacks для данных календаря, которые приложение должно реализовать (галерея делает это на chrono):
`month_day_count(month: int, year: int) -> int`, `month_offset(month: int, year: int) -> int` (дней до первого понедельника), `format_date(format: string, day: int, month: int, year: int) -> string`, `parse_date(date: string, format: string) -> [int]`, `valid_date(date: string, format: string) -> bool`, `date_now() -> [int]` (день, месяц, год).

```slint
date_picker := DatePickerPopup {
    x: (root.width - self.width) / 2;
    y: (root.height - self.height) / 2;
    accepted(date) => { date_picker.close(); }
    canceled => { date_picker.close(); }
}
```

### TimePickerPopup

Выбор времени (циферблат/текст; наследует PopupWindow, `close_policy: no_auto_close`). Свойства (docs + исходник): `time: Time` (по умолч. `{ hour: 12 }`), `use-24-hour-format: bool` (по умолч. true), `title: string` (`@tr("Select time")`), `cancel-text: string` (`@tr("Cancel")`), `ok-text: string` (`@tr("Ok")`), `hour-label: string` (`@tr("Hour")`), `minute-label: string` (`@tr("Minute")`). Callback: `ok()`. Функции (из исходника): `get_current_time() -> Time`, `ok_enabled() -> bool`. Стандартно закрывается `close()` из обработчиков кнопок диалога.

```slint
time_picker := TimePickerPopup {
    x: (root.width - self.width) / 2;
    y: (root.height - self.height) / 2;
    time: { hour: 12, minute: 24 };
}
```

Источник: docs/src/content/docs/components/{date_picker,time_picker}.mdx, ui-libraries/material/src/ui/components/{date_picker,time_picker}.slint, examples/gallery/src/lib.rs (mod date_picker)

## Прогресс, слайдер, прокрутка, layout'ы

### CircularProgressIndicator / LinearProgressIndicator

Свойства: `progress: float` (0..1), `indeterminate: bool` (зацикленная анимация).

### Slider

Свойства: `value: float` (in-out), `minimum: float` (по умолч. 0), `maximum: float` (по умолч. 100), `stop-count: float` (docs; в исходнике `int`, по умолч. 0; >0 — дискретные щелчки), `enabled: bool` (по умолч. true), `has-focus: bool`. Callbacks: `released(value: float)`, `value_changed(value: float)`. Функции: `focus()`, `clear-focus()`.

```slint
Slider { value: 50; width: parent.width; }
```

### ScrollView

Прокрутка содержимого. Свойства: `enabled: bool` (по умолч. true), `has-focus: bool` (in-out), `vertical-scrollbar-policy / horizontal-scrollbar-policy: ScrollBarPolicy`, `content-width / content-height / content-x / content-y: length` (in-out; **в 1.1.0 переименованы из `viewport-*`, старые имена — deprecated-алиасы**), `visible-width / visible-height: length` (out). Callback: `scrolled()`.

```slint
ScrollView {
    width: 280px; height: 180px;
    // контент @children
}
```

### ListView

`ListView` наследует `ScrollView` без изменений (пустая обертка).

### Vertical / Horizontal / Grid

Layout'ы, наследующие `VerticalLayout` / `HorizontalLayout` / `GridLayout` с padding `MaterialStyleMetrics.padding_8` и spacing `spacing_8` (у Grid — `spacing_vertical`/`spacing_horizontal`).

```slint
import { Vertical, FilledButton } from "@material";
Vertical { FilledButton { text: "A"; } FilledButton { text: "B"; } }
```

Источник: docs/src/content/docs/components/{Progress/*,slider,scroll_view,Layouts/*}.mdx, ui-libraries/material/src/ui/components/{progress_indicator,slider,scroll_view,list_view,vertical,horizontal,grid}.slint

## Списки, аватары, разделители

### ListTile

Строка списка. Свойства: `text: string` (основной), `supporting-text: string` (вторичный), `avatar-icon: image`, `avatar-text: string`, `avatar-background: color`, `avatar-foreground: color`, `enabled: bool` (по умолч. true). Callback: `clicked()`.

```slint
ListTile { text: "List Item"; supporting-text: "Supporting text"; width: 280px; height: 72px; }
```

### Avatar

Круглое изображение пользователя. Свойства: `image: image`, `background: color` (по умолч. `MaterialPalette.primary`).

### VerticalDivider / HorizontalDivider

Тонкие линии-разделители; цвет `MaterialPalette.outline_variant`.

```slint
import { VerticalDivider, HorizontalDivider, TextButton } from "@material";
VerticalLayout {
    TextButton { text: "Section 1"; }
    HorizontalDivider {}
    TextButton { text: "Section 2"; }
}
```

Источник: docs/src/content/docs/components/{list_tile,avatar,divider}.mdx, ui-libraries/material/src/ui/components/{list,divider}.slint

## Вспомогательные компоненты (экспортируемые)

- `Elevation` — контейнер с двойной тенью; свойства `background: brush`, `border_radius: length`, `level: int` (1–5; отдельные параметры теней для light/dark тем).
- `StateLayerArea` — TouchArea+FocusScope со state-layer и ripple; свойства: `color: color`, `border-radius: length`, `transparent-background: bool`, `display-background: bool` (по умолч. true), `clip-ripple: bool` (по умолч. true); out: `has_focus`, `enter_pressed`; callback `key_pressed(KeyEvent) -> EventResult`; свойство `tooltip` + `tooltip_offset` показывают ToolTip при hover.
- `StateLayer` — слой состояния; свойства: `background: color`, `border-radius: length`, `display-background: bool` (по умолч. true), `enabled`, `pressed`, `has_focus`, `has_hover` (hover учитывает `MaterialWindowAdapter.disable_hover`).
- `Ripple` — эффект ряби; свойства: `border-radius`, `pressed-x`, `pressed-y`, `color: color`, `clip-ripple: bool` (по умолч. true).
- `FocusTouchArea` — TouchArea с фокусом (клавиатурные Space/Enter → clicked); свойства как у StateLayerArea без color/ripple.
- `ExtendedTouchArea` — наследует TouchArea; `tooltip: string`, `tooltip-offset: length`, out `has_focus`, `enter_pressed`, callback `key_pressed(KeyEvent) -> EventResult`; Space/Enter активируют `clicked()`, ToolTip при hover.
- `Icon` — наследует Image: `width/height = icon_size_18` (квадрат), `colorize = MaterialPalette.on_background`.
- `MaterialText` — наследует Text: `style: TextStyle` (по умолч. `MaterialTypography.body_medium`), color `on_background`, `overflow: elide`.

Источник: ui-libraries/material/src/ui/components/{elevation,state_layer,extended_touch_area,icon,material_text}.slint

## Галерея-пример (examples/gallery)

Расположение: `ui-libraries/material/examples/gallery/`. Демо всех компонентов; тот же код собирается под desktop, WASM и Android (index.html для WASM, `@image-url`-иконки в `ui/icons/{filled,outlined}`).

- **Cargo.toml**: пакет `material-gallery` (lib `material_gallery` lib+cdylib + bin `material-gallery`); `slint` path-зависимостью на api/rs/slint (фичи `backend-android-activity-06`; не-wasm — `renderer-skia`), `chrono` (даты), `serde`/`serde_json` (темы), `css-color-parser2`; build-dep `slint-build`; `[package.metadata.android]` package `com.slint.material`. В своём проекте берите `slint` с crates.io (см. [slint-rust-setup](slint-rust-setup.md)).
- **slint-project.json**: `{ "edition": "1.20", "main": "ui/main.slint", "library-paths": { "material": "../../src/slint-project.json" } }` — так библиотека подключается по относительному пути.
- **build.rs**: `slint_build::compile(".").expect("Slint build failed")`.
- **src/main.rs**: `fn main() { material_gallery::main(); }` (lib совместим с wasm/android).
- **src/lib.rs**: `slint::include_modules!();`; инициализация: navigation_view (`ListItem` в `VecModel`, фильтр поиска), date_picker::init (реализация callbacks `DatePickerAdapter` на chrono), theme::init (загрузка JSON-тем). Android: `android_main` → `slint::android::init(...)` + `MaterialWindowAdapter::get(&ui).set_disable_hover(true)`.
- **ui/main.slint**: `export component MainWindow inherits MaterialWindow` с `default-font-family: "Roboto"` (шрифт подключен `import "./fonts/Roboto-VariableFont.ttf";`), фон `MainWindowAdapter.background`, safe-area прокидываются во `MainView`, `changed width/height` синхронизируют `MainWindowAdapter`.
- **ui/main_window_adapter.slint**: global `MainWindowAdapter` — `in` width/height/show_background; `out break_layout: root.width < 852px`; `out background: show_background ? MaterialPalette.surface_container : MaterialPalette.background`.
- **ui/views/main_view.slint**: `SmallAppBar` + `PopupMenu` выбора палитры (`MainViewAdapter.load_palette`), переключение `Palette.color_scheme` light/dark, `NavigationRail`/`NavigationBar` по `break_layout`, `ComponentsView`.
- **ui/views/{components,actions,navigation}_view.slint**: демонстрации всех компонентов, сгруппированные `Group`/`ComponentCard` (ui/components/*.slint).
- **ui/icons.slint**: global `FilledIcons` и `OutlinedIcons` — `out property <image>` на каждый SVG (`@image-url("./icons/filled/...")`).
- **ui/themes/*.json**: 4 темы (slint/purple/red/green) — см. раздел «JSON-темы».

Запуск (в репозитории): `cargo run -p material-gallery` из `ui-libraries/material` — gallery входит в отдельный workspace материала (`members = ['examples/gallery']`, resolver 3, edition 2024). Снимок — только для чтения, не запускать.

Источник: examples/gallery/*, ui-libraries/material/Cargo.toml

## Структура исходников src/ui

- `src/material.slint` — точка входа; все экспорты (см. сводную таблицу).
- `src/ui/components/` — 52 файла; мульти-компонентные: app_bar (AppBar+Small+Medium+Large+BaseAppBar), card (3 карточки+BaseCard), chip (3 чипа), check_box (CheckBox+CheckBoxTile+enum CheckState), dialog (Dialog+FullscreenDialog+BaseDialog), drawer (Drawer+ModalDrawer+DrawerHeader), list (Avatar+ListTile), menu (PopupMenu+MenuInner), navigation_drawer (NavigationDrawer+ModalNavigationDrawer), progress_indicator (2), radio_button (2), scroll_view (ScrollView+ScrollBar), state_layer (Ripple+StateLayer+FocusTouchArea+StateLayerArea), tab_bar (TabBar+SecondaryTabBar+BaseTabBar); внутренние базовые: base_button.slint, base_navigation.slint.
- `src/ui/items/` — list_item.slint (`ListItem`), menu_item.slint (`MenuItem`), navigation_item.slint (`NavigationItem`, `NavigationGroup`).
- `src/ui/styling/` — 5 глобалов/структур темизации (см. «Темизация»).
- `src/ui/icons/` — icons.slint (global `Icons`, внутренний) + 14 SVG.
- `src/LICENSE.md` — MIT.

Источник: ui-libraries/material/src/

## Версии, релизы, changelog

- Выпущенные версии Material Components: **1.1.0 (current, Slint ≥ 1.18)** и **1.0 (previous)**; `release/released-versions.txt` содержит `1.0`. ZIP: `material-1.1.0.zip`, `material-1.0.zip` (на material.slint.dev, путь `zip/`). Сборку релизов делает workflow `.github/workflows/material.yaml` (`MATERIAL_ZIP_VERSION`); упаковка — `scripts/package-release.sh VERSION OUTPUT_DIRECTORY` (zip+sha256; включает src/{material.slint,slint-project.json,README.md,LICENSE.md}).
- Changelog 1.1.0 (ключевое): новые `Switch.checked_state_changed(checked)`, `SearchBar.item-activated(index) -> bool`, `SearchBar.close-popup()`, `TextField.input-type`, `ModalNavigationDrawer.selected(group-index, item-index)`, `ModalNavigationDrawer.item-pointer-event`; `select(...)` у NavigationDrawer/ModalNavigationDrawer стал public; `ScrollView.content-*` (бывшие `viewport-*` — deprecated-алиасы); `TextField.label` вместо deprecated `placeholder-text`; фиксы TabBar/Slider/CheckBox/DatePickerPopup (добавлен 2030)/TimePickerPopup; a11y. Миграция с 1.0: Slint ≥ 1.18, `viewport-*` → `content-*`, `placeholder-text` → `label`.
- Процесс релиза — `release/RELEASING.md` (semver; minor — для обратно совместимых добавлений API).

Источник: docs/src/content/docs/changelog.mdx, docs/src/content/docs/releases.mdx, release/RELEASING.md, release/released-versions.txt

## Источники

Репозиторий slint-ui/slint, master c841fb4 (2026-12-05); пути от корня:

- ui-libraries/material/README.md, Cargo.toml, src/{README.md,slint-project.json,material.slint,LICENSE.md}, docs/README.md
- ui-libraries/material/docs/src/content/docs/{getting-started,releases,changelog,reference/global-structs-enums}.mdx
- ui-libraries/material/docs/src/content/docs/components/** — все 57 .mdx (AppBars 8, Badges 1, Buttons 12, Cards 3, Checkboxes 2, Chips 3, Dialogs 2, Layouts 3, Navigation 3, Progress 2, RadioButton 2, Sheets 1, корневые 15)
- ui-libraries/material/docs/src/content/collections/{enums/*.md — 4, structs/*.md — 7}
- ui-libraries/material/release/{RELEASING.md,released-versions.txt}; scripts/package-release.sh
- ui-libraries/material/examples/gallery/: Cargo.toml, build.rs, slint-project.json, src/{lib.rs,main.rs}, ui/{main.slint,main_window_adapter.slint,views/*.slint,components/*.slint,icons.slint,themes/material_slint_theme.json}
- ui-libraries/material/src/ui/: полный перечень файлов; полностью — styling/{material_palette,material_schemes,material_typography,material_style_metrics,material_animations}.slint; выборочно components/* (уточнение публичных API)
