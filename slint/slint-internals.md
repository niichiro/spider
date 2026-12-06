---
name: slint-internals
description: Внутренние механизмы Slint 1.20 (компилятор, bindings, layout, модели/repeater'ы, ввод, текст, рендереры, окна, типы, API) — читать при отладке производительности, «почему пересчитался binding», перед вкладом в Slint.
metadata:
  type: reference
---

# Slint internals (docs/development, master c841fb4, 1.20.0)

**Что здесь:** конспект 14 внутренних документов slint (docs/development/): компилятор, реактивные свойства, layout, модели/repeater'ы, ввод, текст-layout, рендереры, окна, типы, публичный API, FFI, LSP.

**Когда читать:** объяснить «почему binding пересчитался», отладить лаг UI; как `for`/`if` создают и переиспользуют элементы; как решаются layout'ы и кэшируется текст; свой рендерер/бэкенд/модель; правила публичного API. Язык — [slint-lang-concepts](slint-lang-concepts.md), динамика языка — [slint-lang-dynamics](slint-lang-dynamics.md), Rust-типы API — [slint-rust-data](slint-rust-data.md), платформы — [slint-platforms](slint-platforms.md).

## Compiler pipeline

Конвейер: Lexer → Parser → Object Tree → Passes → LLR → Generators или Interpreter; оба пути потребляют один IR — `CompilationUnit`. Файлы: `internal/compiler/{lexer,parser,object_tree,passes}.rs`, `llr/`, `generator/`, `internal/interpreter/`.
- Пассы: импорт `run_import_passes` (`infer_aliases_types` для `<=>`, `resolving`); `run_passes` — `inject_debug_hooks`, серия `lower_*` (states/layouts/popups), `inlining`, `collect_*`, `default_geometry`; оптимизации `const_propagation`, `remove_aliases`, `remove_unused_properties`; затем LLR-оптимизации.
- Compiled (`slint!`, `slint-build`) — код на этапе сборки; interpreted (`slint-interpreter`) — `build_from_document`, `eval_expression`; пассы и LLR общие.
- Сгенерированный код: `cargo run -p slint-compiler -- -f rust file.slint | rustfmt`. В binding loop имена `layoutinfo-h`/`layout-cache-v` — свойства, созданные компилятором; `SLINT_FULL_BINDING_LOOP_CHAIN=1` — вся цепочка.
- Новый builtin-элемент: `builtin_elements.rs` → item в `internal/core/items/` (`declare_item_vtable!`) → `internal/interpreter/item_registry.rs` (без записи паника) → `api/cpp/cbindgen.rs` → каждый рендерер.

Источник: docs/development/compiler-internals.md

## Property bindings и реактивность

Ядро — `internal/core/properties.rs`: **ленивое вычисление** (binding пересчитывается лишь при чтении), авто-трекинг зависимостей, гряз-маркировка с отложенным evaluate.
- `Property<T>` = `PropertyHandle` + значение в `UnsafeCell` + `PhantomPinned`; обязателен `Pin` — узлы хранят сырые указатели.
- `PropertyHandle` — одна `Cell<*mut ()>`: младшие биты — флаги `BINDING_BORROWED` (лок против рекурсии) и `BINDING_POINTER_TO_BINDING`; без binding'а указатель — голова списка зависимостей.
- `BindingHolder<B>`: callable + голова списка зависящих binding'ов + узлы в списках читаемых свойств + `BindingVTable` + `dirty`; списки — двусвязные `DependencyListHead`/`DependencyNode`.
- Почему пересчитался: `set()` → `mark_dirty()` → `mark_dependencies_dirty()` рекурсивно ставит `dirty` зависимым (+ vtable-колбэк, напр. анимации); вычисление — при следующем `get()`.
- Чтение: `get()` → `handle.update()` → `register_as_dependency_to_current_binding()`; thread-local `CURRENT_BINDING` — текущий вычисляемый binding, читаемое свойство вносит его в свой список.
- `update()`: очистить старые узлы, стать `CURRENT_BINDING`, `evaluate`, снять dirty. Рекурсия ловится лок-флагом — паника «Recursion detected»; лечение: разорвать цикл или `get_untracked()`.
- Two-way (`<=>`): оба свойства держат `TwoWayBinding` на общую `Pin<Rc<Property<T>>>`; `intercept_set` перенаправляет запись.
- `PropertyTracker` — трекинг вне binding'ов: `evaluate(|| ...)`, `is_dirty()`, `new_with_dirty_handler` (колбэк сразу при dirty).
- `ChangeTracker` — колбэк при фактическом изменении значения; обрабатывается `ctx.run_change_handlers()` из event loop. Анимации: `AnimatedBindingCallable`.
- Константные свойства: `set_constant()` ставит голову списка на `CONSTANT_PROPERTY_SENTINEL` — чтение не регистрирует зависимость.
- Производительность: каждый binding — heap-аллокация `BindingHolder`; `mark_dirty` обходит всех зависимых; батчить изменения, `get_untracked()` в горячих путях.
- Отладка: `RUSTFLAGS='--cfg slint_debug_property'` добавляет `debug_name` в панику «Recursion detected» (ломает ABI с C++).

Источник: docs/development/property-binding-deep-dive.md

## Item tree и компонентная модель

Runtime-представление (`internal/core/item_tree.rs`): элементы — **плоский массив** `ItemTreeNode` (индекс 0 — корень); узел — статический `Item` (parent index, диапазон детей, слот) или `DynamicTree`-заглушка repeater'а.
- Compiled и interpreted реализуют один `ItemTreeVTable` (`visit_children_item`, `get_item_ref`, `parent_node`, `layout_info`, `item_geometry`, `window_adapter`); у item'а — `ItemVTable` (`init`, `layout_info`, `input_event`, `input_event_filter_before_children`, `key_event`, `focus_event`, `render`).
- `ItemRc` — strong-ссылка (дерево + индекс); `ItemWeak` — против циклов (родители, фокус). Интерпретатор: `Instance`/`SubComponentInstance` (`internal/interpreter/instance.rs`).
- Обход: `BackToFront` (рендер) / `FrontToBack` (hit-testing); визитор возвращает `VisitChildrenResult` — упакованный `u64` ради FFI.
- Инстанцирование: `SubComponentInstance` из LLR → плоский массив → `VRc<ItemTreeVTable, Instance>` → binding'и и window adapter **до** init-кода (иначе `set_component` сбросит фокус от `forward-focus`) → `register_item_tree()` (`Item::init()` у всех) → `init_code`.
- Разбор: `unregister_item_tree()` освобождает графические ресурсы, закрывает зависимые popups.
- Фокус-цепочка (`item_focus.rs`): Tab — вглубь, дети раньше сиблингов (`default_next_in_local_focus_chain`); Shift+Tab — `default_previous_in_local_focus_chain` (глубокий потомок предыдущего сиблинга, иначе родитель).

Источник: docs/development/item-tree.md

## Layout system

Две фазы: компиляция (`internal/compiler/passes/lower_layout.rs` → constraint-выражения и кэши) и runtime (`internal/core/layout.rs`). Типы: Horizontal/VerticalLayout (box), GridLayout, Dialog (грид с платформенным порядком кнопок), FlexboxLayout (CSS flexbox крейтом `taffy`, обе оси сразу).
- `LayoutInfo` — ограничения по оси: min/max (в т.ч. % родителя), preferred, stretch (`0.0` = не растягивать).
- Слияние ограничений: min — большее, max — меньшее, preferred — большее, stretch — меньшее.
- Решение `layout_items()` (общий для grid и box): старт с preferred → дефицит: сжатие по весам stretch (нулевые stretch — поровну пикселей; дошедшие до min замораживаются) → избыток: рост пропорционально stretch → позиции со spacing.
- Box-alignment: `Stretch` (default), `Start/Center/End`, `SpaceBetween/Around/Evenly`. Грид решает оси независимо, кроме вертикального прохода, измеряющего height-for-width ячейки на ширине из h-прохода; `colspan`/`rowspan` — итеративное распределение.
- Компилятор создаёт синтетические свойства (`layout-organized-data`, `layout-cache-h/v`, `layoutinfo-h/v`) и выражения `OrganizeGridLayout`, `SolveBoxLayout`, `SolveGridLayout`, `SolveFlexboxLayout`, `ComputeLayoutInfo`, `LayoutCacheAccess`, `GridRepeaterCacheAccess`; x/y/width/height детей привязаны к чтению кэша.
- Кэш — плоский `SharedVector<Coord>`, 2 слота `[pos, size]` на ребёнка, отдельные h/v.
- Box с repeater'ами: статические слоты + jump-ячейка, блок экземпляров в конце; доступ `cache[cache[jump]+ri*2]`. Грид — двухуровневая косвенность с переменным stride (`step*2`; вложенные repeater'ы — stride из jump-ячейки).
- «Ширина вниз, высота вверх»: ширины решаются первыми, высоты — от ширин (word-wrap Text, Image). Width-for-height нет: переносящая по столбцам FlexboxLayout измеряется при `f32::MAX` высоте (один столбец), иначе binding loop; литерал `height: Npx` → `fixed_height`, цикла нет.
- Повторяемая ячейка не может читать свою ширину — layout передаёт её через `layout_item_info_at_cross_width(w)` на `RepeatedItemTree` (VerticalLayout main pass; HorizontalLayout ortho pass мерит экземпляр на его решённой ширине; грид — по слоту `layout-cache-h`).
- Слияние повторяемого ребёнка в не-layout родителя (`repeated_element_layout_info`) требует edition ≥ 1.19: родитель начинает мерить все N экземпляров (8→52 мс при N=5000 в интерпретаторе); кэш сбрасывается при изменении layout-info или строк модели. `x`/`y` на повторяемом ребёнке исключает его из layout-info родителя.

Источник: docs/development/layout-system.md

## Модели и repeater'ы

`for`/`if` питаются от `Model` — реактивного источника строк (`internal/core/model.rs`, `model/repeater.rs`, `model/adapters.rs`, `model/model_peer.rs`).
- Трейт `Model`: `row_count()`, `row_data()` (вне диапазона — `None`, зависимость **не** регистрирует; трекинг — `row_data_tracked()`), `model_tracker()`.
- Мутации (`set_row_data`, `push_row`, ...) по умолчанию предупреждают; после мутации обязательно вызвать метод `ModelNotify`: `row_changed/row_added/row_removed/reset`.
- `ModelRc<T>` = `Option<Rc<dyn Model<Data=T>>>`; `None` — пустая. Свойство `[string]` — это `ModelRc<SharedString>`. `as_any()` — для downcast.
- Трекинг `ModelTracker`: `track_row_count_changes()`, `track_row_data_changes(row)`, `track_any_change()` — зависимости текущего binding'а; `ModelNotify` даёт O(1)-зависимость вместо перебора строк.
- Встроенные: `VecModel` (push/insert/remove/swap/clear/set_vec/extend), `SharedVectorModel`, примитивы `usize` (строки 0..n) и `bool` (0/1 строк).
- Адаптеры без копирования: `MapModel`, `FilterModel` (маппинг индексов, `reset()` — пересчёт), `SortModel`, `ReverseModel`; цепочки `.filter().map().sort()`.
- `Repeater<C>` — newtype над `ModelChangeListenerContainer<RepeaterTracker<C>>`; `RepeaterTracker` держит экземпляры, `is_dirty` и свойство `instance_generation` (грязится при вставке/удалении строк и создании экземпляра **до** init).
- layout/visit зависят от `instance_generation`, поэтому изменение данных строки само по себе их не пересчитывает.
- Поток: модель изменилась → колбэки `RepeaterTracker` → dirty → пасс инстанцирования `WindowInner::ensure_tree_instantiated()` перед отрисовкой и вводом, **вне** property-вычислений (init не выполняется внутри binding'а).
- `ensure_updated()` создаёт/обновляет/удаляет экземпляры; `ensure_updated_listview()` — виртуализация ListView: инстанцируются только видимые строки.
- `if` → `Conditional` (0/1 экземпляров): сохраняет экземпляр при true→true, без лишнего re-init.
- Практика: менять модель, а не пересоздавать; `extend()` вместо кучи `push`; из фонового потока — `ui_weak.upgrade_in_event_loop(...)`; downcast `as_any().downcast_ref::<VecModel<..>>()` падает, если модель обёрнута адаптером.

Источник: docs/development/model-repeater-system.md

## Система ввода и событий

Mouse/touch/keyboard/focus: `internal/core/input.rs` + `window.rs` + `item_focus.rs`. Единственная точка от бэкенда — `Window::dispatch_event_with_result()`; скрытые события — `WindowEvent::Internal(InternalEvent)`.
- `WindowInner::process_mouse_input/process_key_input/process_touch_input` crate-private — бэкенд не минует воронку; drag-and-drop — исключение (`process_drag_event`, возвращает согласованный `DragAction`).
- Поток мыши: platform → `dispatch_event_with_result` → `process_mouse_input` (click counting, модификаторы) → `handle_mouse_grab()` (есть grab — напрямую грабберу) → иначе обход дерева front-to-back → `send_mouse_event_to_item()`.
- Два хендлера у item: `input_event_filter_before_children()` → `InputEventFilterResult` и `input_event()` → `InputEventResult`. Трейт `Item` без дефолтов.
- `InputEventFilterResult`: `ForwardEvent`, `ForwardAndIgnore`, `ForwardAndInterceptGrab`, `ForwardAndObserve` (ещё и Exit при уходе курсора), `Intercept` (не пересылать детям, граббер отменяется с Exit), `DelayForwarding(ms)` (только press).
- `InputEventResult`: `EventAccepted`, `EventIgnored`, `GrabMouse`, `StartDrag` (только DragArea).
- **Mouse grab**: `GrabMouse` — все дальнейшие события напрямую item'у мимо traversal; пока не вернёт не-grab, не отпущена кнопка или предок не перехватит (`handle_mouse_grab` транслирует координаты по стеку).
- `MouseInputState`: стек items под курсором с результатами фильтров, пассивные наблюдатели (вне стека, им синтезируется Exit), offset для popup, drag-and-drop (Drop — только DropArea, принявшая последний DragMove), отложенный press.
- Click counting (`ClickState`): press в пределах `click_interval` и 10 px от первого, той же кнопки — инкремент; счёт >0 только если прошлый press дошёл до того же item; перехват Flickable сбрасывает счёт.
- Клавиатура: публичный `KeyEvent` (text, `KeyboardModifiers` — на macOS control=⌘, meta=Ctrl; repeat) + runtime `InternalKeyEvent` (KeyEventType, IME-композиция). Спец-клавиши — control-символы и Unicode PUA, таблица `for_each_keys!` (`internal/common/key_codes.rs`); шорткаты `StandardShortcut`/`TextShortcut`.
- Поток клавиатуры: `process_key_input` → модификаторы → popup, если активен → focus item → не обработано — bubble к родителям до корня.
- Фокус: `WindowInner::focus_item` (ItemWeak); `set_focus_item(item, bool, FocusReason)`; `FocusReason`: Programmatic/TabNavigation/PointerClick/PopupActivation/WindowActivation; `FocusEvent::FocusIn/Out` — item может отклонить; `forward-focus` — делегирование.
- DelayForwarding (Flickable, tap vs scroll): press откладывается (копии в локальном фрейме item'а и во фрейме корня); таймер сработал — replay только по детям откладывающего item'а; release при живой задержке — replay по стеку с форсированным forward-and-ignore; движение сбрасывает задержку.
- Отладка: item не получает события — геометрия/clips_children; нет double-click — `click_interval`; нет touch-скролла — DelayForwarding/Flickable.

Источник: docs/development/input-event-system.md

## Text layout

Parley-based конвейер общий для FemtoVG, Skia, Anyrender, Qt и software-рендерера (векторные шрифты) — фича `shared-parley` (default у i-slint-core). Legacy-конвейер (`TextShaper/ShapeBuffer → TextFragmentIterator → TextLineBreaker → TextParagraphLayout`) — для bitmap-шрифтов software (в т.ч. no_std); `SLINT_SOFTWARE_RENDERER_PARLEY_DISABLED=1` выключает Parley и для векторных.
- Пайплайн: `RenderString`/`RenderText` (`item_rendering.rs`) → параграфы → Parley shaping + Fontique выбор шрифта → `TextLayoutCache` → line breaking/alignment/elision (`sharedparley/layout.rs`) → рисование через `sharedparley::GlyphRenderer` либо measure/selection/cursor.
- Шрифты: каждый `SlintContext` владеет `FontContext` (Parley + коллекция Fontique); `query_font` мемоизирует шрифт и line-height ratio до следующего кадра; `font_collection::prefetch()` — фоновое обнаружение системных шрифтов; Fontconfig — до создания бэкенда.
- Line breaking: `TextWrap::NoWrap/WordWrap` (fallback anywhere для сверхдлинных слов)/`CharWrap`; `max-lines`; `TextOverflow::Clip/Elide`; alignment. Внутри — физические пиксели; line-height factor масштабирует естественную высоту шрифта, fallback-шрифты её не увеличивают.
- **Кэш**: `TextLayoutCache` хранит шейпед-параграфы на `ItemRc`; property-tracking инвалидирует при изменении входов shaping; смена scale factor инвалидирует всё.
- Ширина применяется **после** shaping — resize переиспользует шейпинг; line breaking тоже кэшируется (ширина/alignment/лимиты); отдельный кэш для intrinsic content width.
- `with_text_layout` отдаёт параграфы в lease: во время колбэка кэш занят — не читать свойства и не заходить в text layout.
- Замер по ширине (`TextForWidth`) идёт без line-height фактора — тот может зависеть от измеряемой ширины.
- Styled text: `StyledText` (`internal/core/styled_text.rs`); `from_markdown()` (emphasis, strong, strike, code, links, списки) и HTML underline/span colors; фича `i-slint-common/markdown` (включается `std`).
- Практика: при проблемах текста определить рендерер, тип шрифта и путь (`uses_parley` в software); проверять measure, draw, cursor geometry, accessibility вместе.

Источник: docs/development/text-layout.md

## Animation system

Подменяемая система времени (не реальные часы): детерминизм в тестах, независимость от fps. `AnimationDriver` (`internal/core/animations.rs`): глобальная `Property<Instant>`, `update_animations(new_tick)` от платформы каждый кадр (`update_timers_and_animations()` в `platform.rs`).
- `current_tick()`/`animation_tick()` — время с регистрацией зависимости (вторая сигнализирует о необходимости кадра).
- `EasingCurve` — enum кривых; cubic-bezier — бинарный поиск t по x; у компилятора своя копия enum'а для constant folding.
- Reduced motion: бэкенд → `SlintContext::set_motion_preference` → `MotionPreference`; компилятор сворачивает `BuiltinFunction::ReducedMotion` в `enabled`; проверка `enabled && !reduced_motion()`; без `std` — false.
- Производительность: дешево — `x/y/opacity/rotation-angle/background`; дорого — `width/height/preferred-*` и влияющее на позиции соседей (каждый кадр: пересчёт → dirty → перерисовка).
- Отладка: `SLINT_SLOW_ANIMATIONS=4|10`; `window.has_active_animations()`; тесты — `i_slint_backend_testing::mock_elapsed_time(Duration)`.

Источник: docs/development/animation-internals.md

## Custom renderer

Все рендереры реализуют внутренний `RendererSealed` (`internal/core/renderer.rs`); публичный `Renderer` — надстройка: кастомный рендерер = внутренние API. Существующие: Software (`internal/renderers/software/`), FemtoVG (OpenGL/WGPU), Skia, Anyrender (Vello/WGPU), Qt (`internal/backends/qt/qt_window.rs`).
- `RendererSealed`: `text_size`, `font_metrics`, hit-testing (`text_input_byte_offset_for_position`, ...), `set_window_adapter`, `free_graphics_resources`, `mark_dirty_region` (partial rendering), `register_font_from_memory/path`, `set_rendering_notifier` (Before/AfterRendering), `resize`, `take_snapshot`. С `shared-parley` — общие текстовые реализации: `text_layout_cache()` + `sharedparley::GlyphRenderer`.
- `ItemRenderer` (`internal/core/item_rendering.rs`) — интерфейс рисования: `draw_rectangle/border_rectangle/image/text/text_input/path/box_shadow`; клипы/трансформации: `combine_clip`, `get_current_clip`, `translate/rotation/scale`, `apply_opacity`, `save_state/restore_state`, `scale_factor`.
- Паттерны: FemtoVG — generic над трейтом `GraphicsBackend`; Skia — трейт `Surface` (OpenGL/Software/WGPU), `render()` → `DrawOutcome`; Software — `SceneBuilder` → `ProcessScene` (`render()` — прямо в буфер; `render_by_line()` — `Scene` + построчная растеризация в `LineBufferProvider`); экспериментальный `record_frame()` — `RasterCommand`'ы через `SharedPtr`; Anyrender — `AnyrenderItemRenderer`; Qt — поверх QPainter.
- winit: трейт `WinitCompatibleRenderer` — render → `DrawOutcome`, occlusion, suspend/resume вокруг winit `Resumed`.
- Выбор: cargo-фичи `renderer-software/femtovg/femtovg-wgpu/skia/vello`, `backend-qt`; `create_backend()` (`internal/backends/selector/lib.rs`) парсит `SLINT_BACKEND` (`winit-skia` → event loop + renderer); fallback — приоритет compile-time фич.
- Жизненный цикл: event loop → `WindowAdapter::renderer().render()` → traversal item tree через `ItemRenderer` → present. Кэши: `ItemCache<T>`, `CachedRenderingData`, `DirtyRegion`. Тесты: `test-driver-screenshots`, `SLINT_BACKEND=testing`.

Источник: docs/development/custom-renderer.md

## Window и backend integration

Слои: публичный `Window` → `WindowInner` (компонент, фокус, popups, input, property-трекинг) → трейт `WindowAdapter` (обязательны только `window()`, `size()` (физ. пиксели), `renderer()`) → трейт `Platform` (обязателен только `create_window_adapter()`; `run_event_loop`, `process_events` (doc-hidden, InternalToken), `new_event_loop_proxy`, clipboard, `duration_since_start` (анимации), `click_interval`). Файлы: `internal/core/{window,platform,context}.rs`, `window/popup.rs`.
- `SlintContext` — состояние инстанса (таймеры, переводы, локаль, шрифты); `new_sharing_platform()` — сиблинги на одном `PlatformContext`: общий event loop и keepalive (видимые окна держат `KeepAlive`).
- `WindowEvent`: PointerPressed/Released/Moved/Scrolled/Exited, KeyPressed/Repeated/Released, ScaleFactorChanged, Resized, CloseRequested, WindowActiveChanged. Touch — только `WindowEvent::Internal(InternalEvent::Touch)` (нужен finger id). Координаты physical vs logical (`to_logical/to_physical(scale_factor)`).
- Property tracking окна: `WindowRedrawTracker` — dirty → немедленный `request_redraw()`; `WindowPropertiesTracker` — отложенный таймером `update_window_properties()` (burst = одно обновление); аналогично для popup-геометрии.
- `WindowInner` хранит input state, фокус (`prevent_focus_change` защищает init `ComponentContainer`), `WindowPinnedFields` (scale_factor, active, text_input_focused, трекеры), стек popups.
- Popups: `PopupWindow` (id, location, компонент, `PopupClosePolicy` CloseOnClick/CloseOnClickOutside/NoAutoClose, `WindowKind` — tooltip без фокуса и clamp); location `TopLevel` (окно ОС) или `ChildWindow`; `place_popup(Placement, clip)`: requested → clamp → shrink.
- IME: `InputMethodRequest` Enable/Update/Disable; `InputMethodProperties` — окружение курсора, pre-edit, cursor rect, InputType.
- Бэкенды: winit (Windows/macOS/Linux/iOS/Android/WASM; AccessKit, muda), Qt, linuxkms (DRM/KMS+libinput; вывод: swdisplay / GBM+EGL / wgpu DRM / fallback GBM dma-buf), testing/headless (`SLINT_BACKEND=headless`).

Источник: docs/development/window-backend-integration.md

## Type system

Ядро — enum `Type` (`internal/compiler/langtype.rs`): примитивы (`Float32/Int32/String/Bool`); unit-типы (`Duration`, `PhysicalLength` phx, `LogicalLength` px/cm/mm/in/pt, `Rem`, `Angle`, `Percent`); визуальные (`Color/Brush/Image/Easing/PathData/StyledText`); composite (`Array/Struct/Enumeration`); special (`Model`, `UnitProduct` (напр. px²), `ElementReference`, `ComponentFactory`, `Closure`, `Keys`, `DataTransfer`); placeholder'ы (`Invalid`, `Void`, `InferredProperty/InferredCallback` для `<=>`).
- Единицы — compile-time проверка размерностей: `width*height` → `UnitProduct([(Px,2)])` валидно, сложение длин — ошибка; `unit_product_length_conversion()` — конвертация (px↔phx, rem↔px).
- Конверсии `can_convert()`: Float32↔Int32; числа → String; число → одноэлементный Model; Physical↔Logical (scale); Rem↔Length; Percent→Float32; Color↔Brush; Array<T>→Model; Struct→Struct при совместимых полях (B достраивается дефолтами; поля A вне B — ошибка).
- `ElementType` (`element_type.rs`): `Component/Builtin/Error/Global/Interface`. `lookup_property()`: декларируемые → унаследованные → builtin → reserved (x/y/width, min-width, col/rowspan, accessible-*) → deprecated-алиасы.
- Lookup (`LookupCtx`, `internal/compiler/lookup.rs`): локали → аргументы → `self/parent/true/false` → id элементов → свойства в scope → глобальные типы → namespaces (`Colors/Easing/Math/Key/...`) → значения по expected type (голый `red` = color) → builtin-функции (`min/max/clamp/abs/debug`).
- `expected_type` — тип текущей позиции выражения, обновляется при спуске в поля структур (потому `{ c: red }` резолвит `red` как color).
- `TypeRegister` (`typeregister.rs`): цепочка реестров с родителем; помечает анимируемые типы и «только внутри родителя» (Row только в GridLayout). `PropertyVisibility` (`native_class.rs`): `Private/Input/Output/InOut`, `Public/Protected` (функции), `Constexpr`, `Fake` (только binding, напр. `Path.commands`).
- `Struct` — сортированная карта полей + дефолты + `StructName` (None/User/Builtin); `Enumeration` — values + индекс дефолта. Инференс `<=>` — `Type::InferredProperty`, резолвится в `infer_aliases_types`.

Источник: docs/development/type-system.md

## Public API

Публичный API — то, на что можно полагаться; остальное внутреннее и меняется без предупреждения.
- Rust: крейты `slint`, `slint-interpreter`, `slint-build`, `slint-sc`; `i-slint-*` — внутренние, становятся API только через re-export (`i_slint_core::api`, `i_slint_backend_selector::api`, `slint-macros`, `i_slint_core::platform`, `i_slint_renderer_software::api`, femtovg/skia, `language`, `wgpu_29/30`, `winit_030`, `fontique_013`, `android`).
- Не API даже при достижимости: `#[doc(hidden)]`, `private_unstable_api` (только для сгенерированного кода), фичи `internal*`; фичи `unstable-*` — публичны, но вне обещания совместимости.
- C++: заголовки `api/cpp/include`; namespace `private_api`/`cbindgen_private` — внутренние. Node.js: экспорт `api/node/typescript/index.ts`. Python: `__all__` пакета `slint`; имена с `_` — внутренние.
- Язык Slint: синтаксис, встроенные элементы/структуры/enum'ы/функции, виджеты `std-widgets.slint`; `@is_internal` в `builtin_elements.rs` — внутренние; экспериментальные фичи — вне обещания. CLI-опции `slint-compiler`/`slint-viewer`/`slint-lsp` — тоже публичный API.

Источник: docs/development/public-api.md

## FFI и language bindings

C++ (cbindgen + ручные обёртки), Node.js (napi-rs), Python (PyO3+maturin) — над Rust-ядром; внутренний FFI — `#[no_mangle] extern "C"` в core-крейтах (`internal/core/properties/ffi.rs`, ffi-модуль `window.rs`, vtables `item_tree.rs`, `internal/interpreter/ffi.rs`).
- C++: `api/cpp/lib.rs` — C FFI; `cbindgen.rs` генерирует заголовки; enum'ы и builtin-структуры — из макросов `for_each_enums!`/`for_each_builtin_structs!` в `i-slint-common` (единый источник Rust и C++), остальное — cbindgen с rename-таблицей.
- Непрозрачные типы `WindowAdapterRcOpaque` (=Rc<dyn WindowAdapter>), `PropertyHandleOpaque`, `CallbackOpaque` — `#[repr(C)]` + статический assert размера.
- `slint_run_event_loop` — `extern "C-unwind"` (Emscripten); остальные `extern "C"` — паника на границе = abort. CMake через Corrosion: `define_cargo_feature(...)` → `SLINT_FEATURE_*` → `--features`.
- Node.js: `#[napi]`; ошибки — `napi::Result` → JS-исключения; `#[napi(object)]` — простой объект, `#[napi]` struct — класс; JS-функции дольше вызова — `create_ref()` + `send_wrapper::SendWrapper`.
- Python: `#[pyfunction]`/`#[pyclass]`/`#[pymethods]`, `unsendable`; блокирующие функции отпускают GIL через `py.detach()`; конверсия через `SlintToPyValue` с ожидаемым `.slint`-типом.
- Property FFI: `slint_property_*` (init/drop/update/set_changed/register_as_dependency/set_binding/evaluate_binding/intercept_set_binding/set_animated_*); `make_c_function_binding()` → `BindingCallable<c_void>`. Window FFI: ~40 функций `slint_windowrc_*`; `slint_windowrc_init` — в `api/cpp/lib.rs` (там платформа).
- Паттерны: opaque pointer + size assert; user_data + `drop_user_data`; vtable (`VRef/VBox<MyVTable>`); `#[cfg(cbindgen)]`.
- Rust-сторона: сгенерированный код — `private_unstable_api::re_exports` (включая `set_property_binding()` — binding с weak-ссылкой); `slint-build` — `compile_with_config()` + `CompilerConfiguration` (`with_include_paths/style/scale_factor/bundled_translations/...`, `embed_resources(EmbedResourcesKind)`).

Источник: docs/development/ffi-language-bindings.md

## LSP architecture

`tools/lsp/` — сервер для `.slint`: completion, hover, go-to-definition, semantic tokens, rename, formatting, live preview. Точки: `main.rs`/`wasm_main.rs`, `language.rs` (хендлеры, `ServerCapabilities`), `language/completion.rs|goto.rs|hover.rs|semantic_tokens.rs`.
- `EditorSession` (`internal/editor-preview/editor_session.rs`) и `DocumentCache` (`document_cache.rs`, обёртка над `TypeLoader`) — компиляция, кэш, зависимости; `Context` — LSP-состояние + `ServerNotifier` в редактор.
- Completion (`completion_at`): пути импортов и `@image-url`; scope элемента (`resolve_element_scope`); выражения (`resolve_expression_scope` через `LookupCtx`); типы; параметры callbacks.
- Rename: `DeclarationNode::rename` (`internal/editor-preview/editing/rename_component.rs`) → `WorkspaceEdit`; cross-language rename (`tools/lsp/host_language_search.rs`) меняет сгенерированные Rust/C++ accessor-имена (таблица — `internal/compiler/generator/accessor_names.rs`).
- Live Preview — отдельный процесс `slint-lsp live-preview --remote-controlled` (крах не роняет LSP; на macOS UI только в main thread) или embedded WASM; протокол — крейт `i-slint-live-preview` (`LspToPreviewMessage`/`PreviewToLspMessage`); загрузка: Pending → PreLoading → Loading → NeedsReload.
- Синхронизация: didOpen → компиляция+кэш; didChange → перекомпиляция + publishDiagnostics + notify preview; file watching `**/*`: зависимые — `pending_recompile`, после debounce — перекомпиляция.
- Отладка: `RUST_LOG=slint_lsp=debug` (tracing); нет completions — offset в байтах; неверные определения — устаревший кэш.

Источник: docs/development/lsp-architecture.md

## Источники

- docs/development/animation-internals.md
- docs/development/compiler-internals.md
- docs/development/custom-renderer.md
- docs/development/ffi-language-bindings.md
- docs/development/input-event-system.md
- docs/development/item-tree.md
- docs/development/layout-system.md
- docs/development/lsp-architecture.md
- docs/development/model-repeater-system.md
- docs/development/property-binding-deep-dive.md
- docs/development/public-api.md
- docs/development/type-system.md
- docs/development/text-layout.md
- docs/development/window-backend-integration.md
