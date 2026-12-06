---
name: slint-rust-data
description: Справочник по Rust API Slint из internal/core (Model/ModelNotify/ModelRc/адаптеры, Property, Callback, Timer, переводы, SharedString/SharedVector, StyledText); читать при написании Rust-кода со Slint без перечитывания репозитория
metadata:
  type: reference
---
**Что здесь:** точные pub-сигнатуры и doc-смысл типов `i_slint_core` (слепок slint 1.20.0, master c841fb4): модели и уведомления UI, `Property`, `Callback`, `Timer`, переводы, `SharedString`/`SharedVector`, `StyledText`.

**Когда читать:** перед написанием/ревью Rust-кода со Slint (модели, свойства, таймеры, переводы, styled text). Связанное: [slint-rust-api](slint-rust-api.md), [slint-lang-dynamics](slint-lang-dynamics.md), [slint-lang-types](slint-lang-types.md), [slint-agent-playbook](slint-agent-playbook.md).

# Реэкспорты крейта slint

Из `api/rs/slint/lib.rs` (строки 238–246):

```rust
pub use i_slint_core::model::{
    FilterModel, MapModel, Model, ModelError, ModelExt, ModelNotify, ModelPeer, ModelRc,
    ModelTracker, ReverseModel, SortModel, VecModel,
};
pub use i_slint_core::styled_text::StyledText;
#[cfg(feature = "std")]
pub use i_slint_core::styled_text::StyledTextFromMarkdownError;
pub use i_slint_core::timers::{Timer, TimerMode};
pub use i_slint_core::translations::{SelectBundledTranslationError, select_bundled_translation};
```

`Property`, `Callback`, `SharedVectorModel`, `ModelIterator`, `Repeater`/`Conditional` и свободные функции `styled_text` в `slint` не реэкспортируются (API `i_slint_core` для generated code).

Источник: `api/rs/slint/lib.rs`

# trait Model и ModelError

`Model` — данные для `for`/array-свойств `.slint`; array-свойство имеет тип `ModelRc<T>` = `Rc<dyn Model<Data = T>>`. Эффективнее мутировать модель через `ModelNotify`, чем reset'ить свойство новой моделью.

```rust
pub trait Model {
    type Data;                                                    // данные одной строки
    fn row_count(&self) -> usize;
    fn row_data(&self, row: usize) -> Option<Self::Data>;         // None вне диапазона; НЕ регистрирует dependency
    fn set_row_data(&self, _row: usize, _data: Self::Data) { /* default: warning в stderr */ }
    fn push_row(&self, data: Self::Data) -> Result<(), ModelError>;   // default: insert_row(row_count(), data)
    fn remove_row(&self, _row: usize) -> Result<(), ModelError>;      // default: Err(ModelError::unsupported(self))
    fn insert_row(&self, _row: usize, _data: Self::Data) -> Result<(), ModelError>; // default: Err(unsupported)
    fn model_tracker(&self) -> &dyn ModelTracker;   // постоянная модель может вернуть &()
    fn iter(&self) -> ModelIterator<'_, Self::Data> where Self: Sized;
    fn as_any(&self) -> &dyn core::any::Any { &() } // default не даёт downcast — верните self
}
```

Семантика: `row_data` — при `row < row_count()`; для трекинга в binding'е — `ModelExt::row_data_tracked`. `set_row_data` — после записи вызвать `row_changed`; read-only модель может ничего не делать. `remove_row`/`insert_row` — вне границ `ModelError::out_of_bounds`, после мутации — `row_removed`/`row_added`. `as_any` — вернуть `self`, иначе downcast не сработает. Есть `impl Model for Rc<M>`.

`ModelError` — ошибка отклонённой модификации:

```rust
impl ModelError {
    pub fn out_of_bounds(row_count: usize) -> Self;
    pub fn unsupported(model: &(impl Model + ?Sized)) -> Self;
}
// Display: "the row index is out of bounds (the model has {row_count} rows)"
//          "the model {type_name} does not support this modification"
```

Шаблон изменяемой модели (из doc `Model`): поле `notify: ModelNotify`; `set_row_data` пишет в данные и вызывает `self.notify.row_changed(row)`; `model_tracker()` возвращает `&self.notify`; `as_any` возвращает `self`.

Прочее в `model.rs` (в `slint` не реэкспортируется): `ModelIterator<'a, T>` (`Model::iter()`; `Iterator + ExactSizeIterator`; строки без данных пропускает); `pub fn model_any<T>(model: &dyn Model<Data = T>, predicate: impl FnMut(T) -> bool) -> bool`; `pub fn model_all<T>(...) -> bool` (строки без данных пропускаются); `pub fn model_find_index<T>(...) -> i32` (первая подходящая строка или `-1`); `#[doc(hidden)] pub fn report_model_error(context: &SlintContext, function: &str, location: Option<LogMessageLocation>, result: Result<(), ModelError>)`.

Источник: `internal/core/model.rs`; rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# trait ModelTracker и ModelNotify

```rust
pub trait ModelTracker {
    fn attach_peer(&self, peer: ModelPeer);
    fn track_row_count_changes(&self);            // dependency на размер модели
    fn track_row_data_changes(&self, row: usize); // dependency на строку
    #[doc(hidden)]
    fn track_any_change(&self, row_count: usize, _: crate::InternalToken); // не публичный API
}
```

`ModelNotify` (поле изменяемой модели, `Default`) — вызывать после каждой мутации:

```rust
impl ModelNotify {
    pub fn row_changed(&self, row: usize);
    pub fn row_added(&self, index: usize, count: usize);
    pub fn row_removed(&self, index: usize, count: usize);
    pub fn reset(&self);   // модель изменилась произвольно, перезагрузить всё
}
```

`ModelNotify` также реализует `ModelTracker` (одна dependency независимо от числа строк). Сопутствующие типы: `ModelPeer<'a>` (хэндл подписчика, реэкспортируется); `trait ModelChangeListener { row_changed/row_added/row_removed/reset(self: Pin<&Self>, ...) }`; `ModelChangeListenerContainer<T: ModelChangeListener>` (`new`, `model_peer(self: Pin<&Self>)`, `get(self: Pin<&Self>) -> Pin<&T>`); `ModelChangeListenerBox<T>` (`new`, `as_ref`).

Источник: `internal/core/model/model_peer.rs`, `internal/core/model.rs`; rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# ModelRc

`ModelRc<T>(Option<Rc<dyn Model<Data = T>>>)` — тип array-свойств (`property <[string]>` → `ModelRc<SharedString>`; поле структуры `names: [string]` → `ModelRc<SharedString>`). Сам реализует `Model`; пустая модель (`Default`) даёт `row_count() == 0`, `row_data(_) == None`, `set_row_data` — no-op, `push_row` → `Err(unsupported)`.

```rust
impl<T> ModelRc<T> { pub fn new(model: impl Model<Data = T> + 'static) -> Self; }
// From: Rc<M>, Rc<dyn Model<Data = T>>, &[T] и [T; N] (T: Clone — аллоцируют VecModel)
// TryInto<Rc<dyn Model<Data = T>>> (Error = ()); PartialEq — по указателю; Clone — клон ссылки; serde (feature "serde")
```

Пример из doc: передать модель в UI и мутировать.

```rust
let the_model: Rc<VecModel<SharedString>> =
        Rc::new(VecModel::from(vec!["Hello".into(), "World".into()]));
ui.set_the_model(ModelRc::from(the_model.clone())); // setter array-свойства
ui.on_add_item(move || the_model.push("SomeValue".into())); // UI обновится сам
// или обратно: ui.get_the_model().as_any().downcast_ref::<VecModel<SharedString>>()
```

`ModelRc` **не `Send`** — только в потоке event loop. Из другого потока: `invoke_from_event_loop` или `Weak::upgrade_in_event_loop`:

```rust
ui_weak.upgrade_in_event_loop(move |ui| {
    let model = ui.get_the_model();
    let model = model.as_any().downcast_ref::<slint::VecModel<slint::SharedString>>().unwrap();
    model.set_vec(new_strings);
});
```

Ошибки downcast (doc `as_any`): `VecModel::from_slice(&[...])` уже возвращает `ModelRc`, поэтому `.filter(...)` на нём даёт `FilterModel<ModelRc<i32>, ...>`, а не `FilterModel<VecModel<i32>, ...>` — тип в `downcast_ref` должен совпадать с фактическим.

Источник: `internal/core/model.rs`; rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# trait ModelExt

`impl<T: Model> ModelExt for T {}`:

```rust
fn row_data_tracked(&self, row: usize) -> Option<Self::Data>;
fn map<F, U>(self, map_function: F) -> MapModel<Self, F>
    where Self: Sized + 'static, F: Fn(Self::Data) -> U + 'static;
fn filter<F>(self, filter_function: F) -> FilterModel<Self, F>
    where Self: Sized + 'static, F: Fn(&Self::Data) -> bool + 'static;
#[must_use]
fn sort(self) -> SortModel<Self, adapters::AscendingSortHelper>
    where Self: Sized + 'static, Self::Data: core::cmp::Ord;
fn sort_by<F>(self, sort_function: F) -> SortModel<Self, F>
    where Self: Sized + 'static, F: FnMut(&Self::Data, &Self::Data) -> core::cmp::Ordering + 'static;
fn reverse(self) -> ReverseModel<Self> where Self: Sized + 'static;
```

`row_data_tracked` = `track_row_data_changes(row)` + `row_data(row)`; внутри вычисления binding'а читайте строки только через него, иначе binding не пересчитается при изменении строки. Остальные — shortcuts соответствующих адаптеров.

Источник: `internal/core/model.rs`; rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# VecModel и SharedVectorModel

`VecModel<T>` — модель поверх `Vec<T>` (`RefCell` + `ModelNotify`); `Default`, `From<Vec<T>>`, `FromIterator<T>`.

```rust
impl<T: 'static> VecModel<T> {
    pub fn from_slice(slice: &[T]) -> ModelRc<T> where T: Clone; // возвращает ModelRc!
    pub fn push(&self, value: T);                 // + row_added(len-1, 1)
    pub fn insert(&self, index: usize, value: T); // panics, если index > row_count(); + row_added(index, 1)
    pub fn remove(&self, index: usize) -> T;      // возвращает удалённую строку; + row_removed(index, 1)
    pub fn set_vec(&self, new: impl Into<Vec<T>>); // полная замена; + reset()
    pub fn extend<I: IntoIterator<Item = T>>(&self, iter: I); // + row_added(old_len, count)
    pub fn clear(&self);                          // + reset()
    pub fn swap(&self, a: usize, b: usize);       // + row_changed(a) и row_changed(b)
}
impl<T: Clone + 'static> VecModel<T> {
    pub fn extend_from_slice(&self, src: &[T]);   // + row_added(old_len, src.len())
}
```

`impl Model for VecModel<T>` (`T: Clone + 'static`): `set_row_data` игнорирует out-of-bounds row; `remove_row`/`insert_row` возвращают `ModelError::out_of_bounds`.

`SharedVectorModel<T>` — модель поверх `SharedVector<T>` (`Default`, `From<SharedVector<T>>`): `pub fn push(&self, value: T)` (`T: Clone + 'static`), `pub fn shared_vector(&self) -> SharedVector<T>`.

Источник: `internal/core/model.rs`; rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Адаптеры MapModel / FilterModel / SortModel / ReverseModel

Все — представления над source-моделью; сами подписаны на её уведомления (`attach_peer`) и реализуют `Model`.

**MapModel<M, F>** (`M: Model<Data = T>`, `F: Fn(T) -> U`): строки = map-функция от строк source.

```rust
pub fn new(wrapped_model: M, map_function: F) -> Self; // shortcut: ModelExt::map
pub fn source_model(&self) -> &M;
// let mapped = model.map(|n| slint::format!("{}, {}", n.last, n.first));
```

Мутировать source удобно, держа `Rc<VecModel>` и передавая `clone()` в `MapModel::new`.

**FilterModel<M, F>** (`M: Model + 'static`, `F: Fn(&M::Data) -> bool + 'static`): подмножество строк с истинным фильтром.

```rust
pub fn new(wrapped_model: M, filter_function: F) -> Self; // shortcut: ModelExt::filter
pub fn reset(&self);                          // вручную переприменить фильтр
pub fn unfiltered_row(&self, filtered_row: usize) -> usize; // индекс в source
pub fn source_model(&self) -> &M;
```

`reset()` обязателен, если фильтр зависит от изменённого mutable-состояния. Пример: `FilterModel::new(model, |s| s.contains('o'))`.

**SortModel<M, F>** — сортированный вид; равные элементы сохраняют порядок source.

```rust
impl<M, F> SortModel<M, F> where M: Model + 'static, F: FnMut(&M::Data, &M::Data) -> Ordering + 'static {
    pub fn new(wrapped_model: M, sort_function: F) -> Self;   // shortcut: ModelExt::sort_by
}
impl<M> SortModel<M, AscendingSortHelper> where M: Model + 'static, M::Data: Ord {
    pub fn new_ascending(wrapped_model: M) -> Self;           // shortcut: ModelExt::sort
}
impl<M, S> SortModel<M, S> where M: Model + 'static, S: SortHelper<M::Data> {
    pub fn reset(&self);                          // вручную пересортировать
    pub fn unsorted_row(&self, sorted_row: usize) -> usize;   // индекс в source
    pub fn source_model(&self) -> &M;
}
```

`SortHelper<D>` — внутренний trait (`fn cmp(&mut self, lhs: &D, rhs: &D) -> Ordering`); реализован для `AscendingSortHelper` (`D: Ord`) и любого `FnMut(&D, &D) -> Ordering`.

**ReverseModel<M>** (`M: Model + 'static`): обратный порядок строк. `pub fn new(wrapped_model: M) -> Self` (shortcut: `ModelExt::reverse`), `pub fn source_model(&self) -> &M`; мутации source сразу видны.

Источник: `internal/core/model/adapters.rs`; rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Уведомление UI об изменениях модели

| Мутация | Уведомление `ModelNotify` |
|---|---|
| замена значения строки | `row_changed(row)` |
| вставка `count` строк с индекса `index` | `row_added(index, count)` |
| удаление `count` строк с индекса `index` | `row_removed(index, count)` |
| произвольная/массовая замена | `reset()` |

Типичные ошибки (из источников): забыли `ModelNotify` после мутации — UI не обновится; перезапись array-свойства новой моделью вместо мутации; `set_row_data` не переопределён в read-only модели — default пишет в stderr «...trying to modify a read-only model»; `VecModel::insert` паникует при `index > row_count()`, `remove` — вне границ; downcast не удаётся (`as_any` не реализован или тип не совпадает — `from_slice`/`filter` возвращают уже обёрнутые типы); мутация из не-main потока (`ModelRc` не `Send`); `FilterModel`/`SortModel` с функцией от mutable-состояния без ручного `reset()`; чтение строки в binding'е без `row_data_tracked`.

`Repeater`: `internal/core/model/repeater.rs` экспортирует `Conditional, ListViewProperties, RepeatedItemTree, Repeater, RepeaterTracker` — типы generated code (инстанцирование `for`/`if`), из приложения напрямую не используются.

Источник: `internal/core/model.rs`, `internal/core/model/model_peer.rs`, `internal/core/model/repeater.rs`

# Property (i_slint_core::properties)

`Property<T>` — значение или ленивый binding; чтение из binding'а регистрирует зависимость. `impl<T: Clone> Property<T>`, `#[repr(C)]`, `Default` при `T: Default`. В `slint` не реэкспортируется — приложения трогают свойства generated setters/getters, но семантика важна.

```rust
impl<T: Clone> Property<T> {
    pub fn new(value: T) -> Self;
    pub fn new_named(value: T, _name: &'static str) -> Self;      // имя только для отладки
    pub fn get(self: Pin<&Self>) -> T;        // вычисляет dirty binding; регистрирует dependency;
                                              // паника при чтении себя из своего binding'а
    pub fn get_untracked(self: Pin<&Self>) -> T;  // без регистрации dependency
    pub fn register_as_dependency(self: Pin<&Self>); // dependency без чтения значения
    pub fn get_internal(&self) -> T;          // кэш без binding'ов и трекинга
    pub fn set(&self, t: T) where T: PartialEq;   // снимает binding; dependents dirty только при изменении
    pub fn set_binding(&self, binding: impl Binding<T> + 'static);
    pub fn has_binding(&self) -> bool;
    pub fn is_dirty(&self) -> bool;
    pub fn mark_dirty(&self);                 // dirty + notify зависимостей независимо от изменения значения
    pub fn set_constant(&self);               // свойство больше не меняется, трекинг отключается
    pub fn is_constant(&self) -> bool;
}
pub trait Binding<T> { fn evaluate(&self, old_value: &T) -> T; }   // impl для Fn() -> T
```

Свойство должно быть pinned (`Rc::pin(Property::new(..))`, доступ `prop.as_ref().get()`); `set`/`set_binding` принимают `&self`.

```rust
let prop1 = Rc::pin(Property::new(100));
let prop2 = Rc::pin(Property::<i32>::default());
prop2.as_ref().set_binding({ let prop1 = prop1.clone(); move || prop1.as_ref().get() + 30 });
assert_eq!(prop2.as_ref().get(), 130);
prop1.set(200);
assert_eq!(prop2.as_ref().get(), 230);
```

Анимации (`properties/properties_animations.rs`, extension impl; `T: InterpolatedPropertyValue`): `set_animated_value(self: Pin<&Self>, value: T, animation_data: PropertyAnimation)` — интерполяция от текущего значения; `set_animated_value_with_map(..., map: fn(T) -> T)`; `set_animated_binding(...)` / `set_animated_binding_with_map(...)`; `remove_binding(self: Pin<&Self>)` (two-way binding'и через `intercept_set_binding` могут не сняться); `set_physic_animation_value<S: Simulation + 'static>(...)`. `pub trait InterpolatedPropertyValue: PartialEq + Default + 'static { fn interpolate(&self, target_value: &Self, t: f32) -> Self; ... }`.

Two-way (`properties/two_way_binding.rs`): `link_two_way(prop1: Pin<&Self>, prop2: Pin<&Self>)` — одно-типные свойства как единое, сохраняется значение/binding `prop2`; `link_two_way_with_map<T2: PartialEq + Clone + 'static>(...)` — разные типы через `map_to`/`map_from`, сохраняется значение `prop1`; `link_two_way_to_model_data<ItemTree: 'static>(...)` — two-way со строкой модели.

Свободные функции: `pub fn evaluate_no_tracking<T>(f: impl FnOnce() -> T) -> T`; `pub fn is_currently_tracking() -> bool`.

## PropertyTracker

`PropertyTracker<const NEEDS_SET_DIRTY: bool = false, DirtyHandler = ()>` — трекер прочитанных в `evaluate` свойств.

```rust
pub fn register_as_dependency_to_current_binding(self: Pin<&Self>);
pub fn is_dirty(&self) -> bool;
pub fn evaluate<R>(self: Pin<&Self>, f: impl FnOnce() -> R) -> R;              // + себя в текущий binding
pub fn evaluate_as_dependency_root<R>(self: Pin<&Self>, f: impl FnOnce() -> R) -> R;
pub fn evaluate_if_dirty<R>(self: Pin<&Self>, f: impl FnOnce() -> R) -> Option<R>; // Some только если был dirty
pub fn new_with_dirty_handler(handler: DirtyHandler) -> Self;  // DirtyHandler: PropertyDirtyHandler (impl для Fn())
impl<DirtyHandler> PropertyTracker<true, DirtyHandler> { pub fn set_dirty(&self); }
```

Dirty-handler вызывается немедленно при `set`/`mark_dirty` зависимого свойства; свойства в этот момент locked — не читать их в handler'е, только планировать работу.

## ChangeTracker

`properties/change_tracker.rs`: callback при изменении свойства; notify вызывается из event loop через `ChangeHandlerQueue` (по одной на `SlintContext`).

```rust
pub fn init<Data: 'static, T: Default + PartialEq,
            EF: Fn(&Data) -> T + 'static, NF: Fn(&Data, &T) + 'static>(
    &self, queue: &ChangeHandlerQueue, data: Data, eval_fn: EF, notify_fn: NF);
pub fn init_delayed(/* те же аргументы */);  // первая eval — в будущей итерации event loop
pub fn clear(&self);                          // notify больше не вызовется
```

## StateInfo и state binding

```rust
pub struct StateInfo { pub current_state: i32, pub previous_state: i32, pub change_time: crate::animations::Instant }
pub fn set_state_binding<T>(property: Pin<&Property<T>>, binding: impl Fn() -> i32 + 'static)
    where T: Default + From<StateInfo> + 'static, StateInfo: TryFrom<T>;
```
Binding возвращает индекс состояния; `previous_state`/`change_time` ведутся автоматически (для `Property<StateInfo>` и type-erased хранилищ интерпретатора).

Источник: `internal/core/properties.rs`, `internal/core/properties/properties_animations.rs`, `internal/core/properties/two_way_binding.rs`, `internal/core/properties/change_tracker.rs`

# Callback (i_slint_core::callbacks)

`Callback<Arg: ?Sized, Ret = ()>` — callback с одним обработчиком; `Arg` — обычно кортеж аргументов.

```rust
impl<Arg: ?Sized, Ret: Default> Callback<Arg, Ret> {
    pub fn call(&self, a: &Arg) -> Ret;
    pub fn has_handler(&self) -> bool;
    pub fn set_handler(&self, f: impl FnMut(&Arg) -> Ret + 'static); // один handler, новый заменяет старый
}
```

`call` без handler'а возвращает `Ret::default()`; паника «Callback Handler set while called», если handler установлен во время `call`. `Default` реализован. Пример (из теста): `c.clicked.set_handler(move |()| weak.upgrade().unwrap().pressed.set(true)); c.clicked.call(&());`.

Сгенерированный код компонентов предоставляет типизированные `on_<callback>`/`call_<callback>` поверх этого типа.

Источник: `internal/core/callbacks.rs`

# Timer и TimerMode

`TimerMode` — что после срабатывания (`#[non_exhaustive]`, `Copy + Clone`):

| Вариант | Смысл |
|---|---|
| `TimerMode::SingleShot` | срабатывает один раз |
| `TimerMode::Repeated` | срабатывает repeatedly, пока не остановлен или не уничтожен |

`Timer` — хэндл (`#[derive(Default)]`, ровно 1 указатель; не `Send`).

```rust
impl Timer {
    pub fn start(&self, mode: TimerMode, interval: core::time::Duration, callback: impl FnMut() + 'static);
    pub fn single_shot(duration: core::time::Duration, callback: impl FnOnce() + 'static); // статический, один раз
    pub fn stop(&self);        // no-op, если таймер никогда не запускался
    pub fn restart(&self);     // следующий тик через interval от текущего момента; no-op, если не запускался
    pub fn running(&self) -> bool;
    pub fn set_interval(&self, interval: core::time::Duration); // при running пересчитывает следующий тик
    pub fn interval(&self) -> core::time::Duration;             // 0ms, если никогда не запускался
}
```

Особенности: повторный `start` перезапускает таймер, даже если он уже срабатывал; уничтоженный (`drop`) таймер прекращает срабатывания — держите `Timer` живым; таймеры работают только в потоке Slint event loop.

```rust
let timer = Timer::default();
timer.start(TimerMode::Repeated, std::time::Duration::from_millis(200), move || {
   println!("This will be printed every 200ms.");
});
slint::run_event_loop();
```

Внутреннее (event-loop интеграции): `TimerList::next_timeout() -> Option<Instant>`, `TimerList::maybe_activate_timers(now: Instant) -> bool`.

Источник: `internal/core/timers.rs`; rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Переводы: select_bundled_translation

```rust
pub fn select_bundled_translation(language: &str) -> Result<(), SelectBundledTranslationError>;
```

- Требует компиляции `.slint` с bundled translations; вызывать **после создания первого компонента**.
- `language` — локаль = имя папки с `LC_MESSAGES`; `""` или `"en"` — язык по умолчанию.
- При первом назначении списка языков контексту автоматически выбирается системная локаль (точное совпадение, затем язык до `-`/`_`/`@`).

```rust
#[derive(Debug)]
pub enum SelectBundledTranslationError {
    LanguageNotFound { available_languages: crate::SharedVector<SharedString> },
    NoTranslationsBundled, // вызов до создания компонента или без bundled translations
}
```

Прочее `translations.rs` (в `slint` не реэкспортируется): `pub fn translate(original: &str, contextid: &str, domain: &str, arguments: &(impl FormatArgs + ?Sized), n: i32, plural: &str) -> SharedString` (без контекста — только форматирование; `plural` при `n != 1`); `pub fn mark_all_translations_dirty()`; `#[cfg(feature = "gettext-rs")] pub fn gettext_bindtextdomain(_domain: &str, _dirname: std::path::PathBuf) -> std::io::Result<()>` (первый вызов выставляет `LC_MESSAGES` из окружения); `#[cfg(feature = "tr")] pub use tr::Translator;`. `FormatArgs` — trait аргументов (impl для `[T]`/`[T; N]`, `T: Display`); `formatter::format(format_str, args) -> impl Display` подставляет `{}`, `{0}`, `{name}`, экранирование `{{`/`}}`. Методы `SlintContext`: `translate(...)`, `select_bundled_translation(&self, language: &str) -> bool`, `mark_translations_dirty(&self)`, `set_bundled_languages(...)`, `set_static_bundled_languages(&self, translations: &'static [TranslationsBundled])`; смена языка регистрирует dependency — bindings с `translate` пересчитываются. Bundled-типы: `TranslationsBundled { language: Slice<'static, u8>, decimal_separator: char }`, `BundledStrings<'a>`, `BundledPlurals<'a>`, `BundledLanguages`.

Источник: `internal/core/translations.rs`; rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# SharedString

Implicit sharing (клон — ссылка), copy-on-write при модификации; UTF-8, завершена нулём; `Deref<Target = str>` и `Borrow<str>`.

```rust
impl SharedString {
    pub fn new() -> Self;                 // = default()
    pub fn len(&self) -> usize;           // в байтах, без нуля
    pub fn is_empty(&self) -> bool;
    pub fn as_str(&self) -> &str;
    pub fn push_str(&mut self, x: &str);  // копирование при share происходит здесь
}
let s: slint::SharedString = slint::format!("Hello {}", "world");
assert_eq!(s, slint::SharedString::from("Hello world"));
```

- `slint::format!` — как `std::format!`, но `SharedString`; функция `format(args: core::fmt::Arguments<'_>) -> SharedString`.
- `pub trait ToSharedString { fn to_shared_string(&self) -> SharedString; }` — автоматически для всех `Display` (при импорте trait'а).
- Числа: `shared_string_from_number_unlocalized(n: f64)`, `current_decimal_separator() -> char` (контекст потока или `.`), `format_number(sep, n)`, `format_number_fixed(sep, n, digits)`, `format_number_precision(sep, n, precision)`, `parse_number(sep: char, string: &str) -> Option<f32>`, `shared_string_replace_all(s, from, to) -> SharedString`.

Реализации: `From<&str>/String/&String/char`, `Into<String>` (и из `&SharedString`); `AsRef<str/CStr/Path/OsStr/[u8]>`; `Display`, `Debug`; `PartialEq<T>`, `Eq`, `PartialOrd<T>`, `Ord` (`T: AsRef<str>`); `Add<&str>`/`AddAssign<&str>`; `Hash`; `core::fmt::Write`; `Extend<char>`, `FromIterator<char>`; serde (feature `serde`).

Источник: `internal/core/string.rs`; rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# SharedVector

`SharedVector<T>` — refcounted read-only `[T]`; мутации требуют `&mut self` и при share делают копию (copy-on-write).

```rust
impl<T> SharedVector<T> {
    pub fn with_capacity(capacity: usize) -> Self;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn as_slice(&self) -> &[T];
}
impl<T: Clone> SharedVector<T> {
    pub fn from_slice(slice: &[T]) -> SharedVector<T>;
    pub fn make_mut_slice(&mut self) -> &mut [T]; // clone при share
    pub fn push(&mut self, value: T);
    pub fn remove(&mut self, row: usize) -> T;      // panics вне границ
    pub fn insert(&mut self, row: usize, value: T); // panics при row > len
    pub fn pop(&mut self) -> Option<T>;
    pub fn resize(&mut self, new_len: usize, value: T);
    pub fn clear(&mut self);
    pub fn reserve(&mut self, additional: usize);
}
let mut v = SharedVector::<u32>::from_slice(&[1, 2, 3]);
v.resize(5, 8);
assert_eq!(v.as_slice(), &[1, 2, 3, 8, 8]);
```

Реализации: `Deref<Target = [T]>`/`DerefMut` (copy-on-write), `From<&[T]>`, `From<[T; N]>`, `FromIterator<T>`, `Extend<T>`, `Default`, `Debug`, `AsRef<[T]>`, `PartialEq<U>`, `Eq`, `IntoIterator` (`T: Clone`), serde (feature `serde`).

Источник: `internal/core/sharedvector.rs`

# StyledText

`StyledText` — разобранный на абзацы styled text (`#[repr(transparent)]`; `Clone` — дешёвый share; `Default`, `Debug`, `PartialEq`). В `slint` реэкспортированы тип и ошибка markdown; свободные функции модуля — нет.

```rust
#[cfg(feature = "std")]
impl StyledText {
    pub fn from_plain_text(text: &str) -> Self;   // без markdown-парсинга
    pub fn from_markdown(markdown: &str) -> Result<Self, StyledTextFromMarkdownError>;
}
let styled = slint::StyledText::from_markdown("# Hello\nworld **bold**")?;
```

Markdown: `StyledTextFromMarkdownError` — message из всех ошибок парсинга, склеенных `"\n"` (`Display` + `std::error::Error`, feature `std`). `pub fn parse_markdown(_format_string: &str, _args: &[StyledText]) -> StyledText` — интерполяция `@markdown` из языка (`{}` ← `StyledText`-аргументы); ошибки логгируются как `@markdown: {e}`; без `std` — пустой `Default`. Ещё: `color_to_styled_text(_color: Color) -> StyledText` (hex `#rrggbbaa`), `string_to_styled_text(_string: String) -> StyledText` (пустая → default).

Чтение из Rust — свободные функции `i_slint_core::styled_text` (не в `slint`):

```rust
pub fn get_raw_text(styled_text: &StyledText) -> Cow<'_, str>;          // абзацы через '\n', пустые включены
pub fn raw_text_ranges(styled_text: &StyledText) -> impl Iterator<Item = Range<usize>> + '_;
pub fn raw_text_len(styled_text: &StyledText) -> usize;
pub fn clamp_byte_offset(styled_text: &StyledText, offset: i32) -> usize; // clamp до границы символа
```

Из тестов: абзацы `["café", "", "last"]` → `get_raw_text == "café\n\nlast"`, ranges `[0..5, 6..6, 7..11]`, `raw_text_len == 11`.

Источник: `internal/core/styled_text.rs`; rustdoc: https://docs.slint.dev/latest/docs/rust/slint/

# Источники

- `internal/core/model.rs`
- `internal/core/model/model_peer.rs`
- `internal/core/model/adapters.rs`
- `internal/core/model/repeater.rs` (только pub-элементы)
- `internal/core/properties.rs`
- `internal/core/properties/properties_animations.rs`
- `internal/core/properties/two_way_binding.rs`
- `internal/core/properties/change_tracker.rs`
- `internal/core/properties/erased_bindings.rs`
- `internal/core/properties/ffi.rs`
- `internal/core/timers.rs`
- `internal/core/translations.rs`
- `internal/core/styled_text.rs`
- `internal/core/string.rs`
- `internal/core/sharedvector.rs`
- `internal/core/callbacks.rs`
- `api/rs/slint/lib.rs` (реэкспорты, строки 238–246)
