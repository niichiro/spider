# BUFFERS — якоря проектирования

Рабочий файл проектирования: что найдено и решено по ходу, чтобы возвращаться и не терять контекст. Это не документация — после реализации якоря уходят в `README.md`, `MEMORY.md` и базу знаний `slint/`, файл чистится.

Статус у каждого якоря: **принято** — решение архитектора; **проверить** — надо подтвердить при реализации; **сделано** — подтверждено кодом или прогоном.

## 0. После сжатия контекста — не перечитывать всё заново

Сразу после сжатия контекст короткий. Чтение «на всякий случай» (крупные файлы целиком, все `.proto`) забивает его за несколько шагов, и сжимать приходится снова. Правило (со слов пользователя, 2026-12-12): **читать только данные, нужные для очередной поверхности приложения.**

- О состоянии и решениях — сюда, не в код: якоря, схема, ход работ. Ход работ пополняется после каждого шага: что сделано, что начато, на чём остановилось, какие тесты красные.
- Из кода брать узкое: конкретную функцию или сигнатуру — через `grep` и чтение с `offset`/`limit`, не файл целиком. Файл, который дописывается в данный момент, и так в контексте.
- Как выглядит API библиотек — по сообщениям компилятора (`cargo check/test`): точнее и дешевле, чем перечитывание исходников крейтов. Для крейта, которого не было в проекте, — временный `client/core/tests/scratch.rs` с `println!` (после удаления файл убрать).
- Крупные файлы, не нужные текущей задаче, после сжатия не открывать: контроллер UI (`client/src/app.rs`), `client/core/src/engine.rs`, `server/src/mock/world.rs`, `client/examples/screenshots/*`.

## C. Переименование в `server/` — принято пользователем 2026-12-19 — **сделано**

Статус: **сделано** — применено и проверено 2026-12-19: `cargo fmt --check`, clippy с `-D warnings`, `cargo test --workspace` (клиент 31, ядро 91 + 48 сквозных, proto 4, сервер 74), `cargo build --release --workspace`. Аудит diff: в комментариях заменены только ссылка `[`Live`]` → `[`EventStream`]` и «Chat id» → «Conversation id»; из строк — только три текста отказов. Итоговый список «было → стало» — в `MEMORY.md`, заметка о горячих путях. Сверх плана, как следствия: `require_membership`, `require_conversation`, `leave_conversation` (вместо `leave_chat` из таблицы — термин клиента), `conversation_read_seq` (вместо `chat_read_seq`), строители proto `conversation_view` и `workspace_view` (геттер `conversation(id)` занял прежнее имя строителя), `tell_conversation_updated` (прежний `tell_conversation` — одному участнику), `Failures.by_address`, `EventStream.forward_task`, `DemoAccount`, `MessagePage`, `ThreadPage` с `derive(Debug, PartialEq)` — тесты сравнивают с ними через `assert_eq!`. Ниже — план, по которому работали. Решение пользователя по трём таблицам и по пункту «`Space`/`Chat` против `Workspace`/`Conversation`»: «Берем термины из клиента, делаем вместе с переименованием, а не отдельной задачей». Берутся все три таблицы целиком; «Попутно» (doc-комментарии с многоточием) не заказано — не трогать. Поведение не меняется, кроме одного: три текста отказов сервера меняют слово `chat` на `conversation` (C3).

Порядок: `mock/world.rs` → `mock/seed.rs`, `mock/mod.rs` → `app.rs`, `grpc.rs` → `auth.rs` → `server/tests/**` → `client/core/tests/engine/**`, `client/examples/screenshots/main.rs` → проверка → `README.md`, `MEMORY.md`.

### C1. Термины клиента: `Space` → `Workspace`, `Chat` → `Conversation`

**Столкновение с proto.** В `mock/world.rs` типы proto `Workspace`, `Conversation`, `ConversationKind` уже импортированы. Доменные типы берут чистые имена, proto в этом файле квалифицируются: `v1::Workspace`, `v1::Conversation`, `v1::ConversationKind` (как в `client/core/src/wire.rs`). В `app.rs` и `grpc.rs` доменных типов нет — proto остаётся без квалификации.

**Типы и поля (`mock/world.rs`):** `Space` → `Workspace`; `Chat` → `Conversation`; `ChatKind` → `ConversationKind`; `World.spaces` → `workspaces`; `World.chats` → `conversations`; `World.chat_reads` → `conversation_reads`; `Chat.starred` → `favorited`; `Play.chat` → `conversation`.

**Методы `World`:** `space(id)` → `workspace(id)`; `chat(id)` → `conversation(id)`; `conversation(chat, viewer)` (строит proto) → `conversation_view(conversation, viewer) -> v1::Conversation`; свободная `space_view(space)` → `workspace_view(workspace) -> v1::Workspace`; `in_space` → `is_member`; `require_space(context)` → `require_membership(context)`; `require_chat(id, member)` → `require_conversation(conversation_id, member)`; `tell_space` → `tell_workspace`; `tell_chat(chat_id, make)` → `tell_conversation(conversation_id, make)`; прежний `tell_conversation(chat_id, member)` (одному участнику `ConversationUpdated`) → `tell_conversation_updated(conversation_id, member)`; свободная `chat_in(chats, id)` → `conversation_in(conversations, id)`; `chat_read` → `conversation_read_seq`; `thread_read` → `thread_read_seq`; `leave` → `leave_conversation`; `chat_id` → `conversation_id`, `space_id` → `workspace_id`.

**`mock/seed.rs`:** `space(id, member_ids)` → `workspace(...)`; `chats() -> Vec<Chat>` → `conversations() -> Vec<Conversation>`; `chat(chats, id)` → `conversation(conversations, id)`; `workspaces() -> Vec<Workspace>`.

**Локальные переменные и параметры** в `server/src` — те же слова (`chat` → `conversation`, `chats` → `conversations`, `space` → `workspace`, `spaces` → `workspaces`). Проза в комментариях и тексты `.expect("…")` не переписываются: в клиенте «chat» тоже остаётся обычным словом (`ChatOrThread`, комментарии).

### C2. Имена из таблицы 1

**`auth.rs`:** `Attempts::record` → `record_failure`; `forgive` → `clear_failures`; `recent` → `recent_failures`; тип `Counted` → `Failures`, поле `Attempts.counted` → `failures`, поле `Counted.failures` → `by_address`; `require(request)` → `require_auth`; `bearer(request)` → `bearer_token`; `Passwords::uniform` → `same_password`; поле `stand_in` → `dummy_hash`; `token(prefix)` → `new_token`; `Sessions::open` → `start_session`.

**`app.rs`:** `App::post` → `send_message`; `dies_in(ttl)` → `expires_at_ms(ttl)`; `perform(plays)` → `perform_follow_ups`; `play_out(play)` → `perform_follow_up`; локальные `play`/`plays` → `follow_up`/`follow_ups`.

**`mock/world.rs`:** `Play` → `FollowUp`; `humanize` → `mark_as_human`; `post(author, …)` → `add_message(author, …)`; `answered_by` → `should_answer`; `mentioned_by` → `mentioned_in`; `presented(id, viewer)` → `presented_message`; `view(message, viewer)` → `present`; `state(viewer, chat)` → `conversation_state`; `get_member(context, id)` → `member_in`; `resync` → `resync_required`; `typing` → `set_typing`; `snapshot` → `ready`.

**`grpc.rs`:** `Live` → `EventStream` (поле `pump: AbortHandle` → `forward_task`); `pump(app, member, …)` → `forward_events`.

### C3. Кортежи вместо структур (таблица 3)

В `mock/world.rs`: `MessagePage { messages, has_older }` — возврат `list_messages`; `ThreadPage { root, replies, has_older }` — возврат `list_replies`; `Replay { events, lost }` — возврат `events_after`; `SentMessage { message, follow_ups }` — возврат `send`. В `mock/seed.rs`: `DemoAccount { email, password }` — элемент `demo_accounts()`; реэкспорт в `mock/mod.rs`. Правки мест вызова: `grpc.rs`, `server/tests/**`.

Тексты отказов: `Error::NotFound("chat")` → `NotFound("conversation")`; `"not a message of this chat"` → `"…of this conversation"`; `"a direct chat is not left"` → `"a direct conversation is not left"` — в `mock/world.rs` и там, где тесты сравнивают с ними (`error.rs` тест, `server/tests/world.rs`, `server/tests/messages.rs`, `server/tests/api.rs`).

### C4. Файлы

`server/src`: `app.rs`, `auth.rs`, `error.rs` (только тест), `grpc.rs`, `mock/mod.rs`, `mock/seed.rs`, `mock/world.rs`. `server/tests`: `api.rs`, `world.rs`, `messages.rs`, `calls.rs`, `support/mod.rs`, `support/world.rs`. `client/core/tests/engine`: `support.rs` (импорт `Chat`, `ChatKind` → псевдонимы `ServerConversation`, `ServerConversationKind`, чтобы не столкнуться с типами модели клиента), `opening.rs`, `back_and_forth.rs`, `reading.rs`, `sending.rs`, `signing.rs`, `stream.rs`, `own_thread.rs`. `client/examples/screenshots/main.rs` (`app.resync`).

### C5. Не трогать

Проза в комментариях и `.expect("…")`; имена тест-функций; помощники `seed.rs` (`msg`, `reacted`, `reply`, `edited`, `post`, `channel`, `direct`); doc-комментарии с многоточием (`app.rs:164`, `190`; `world.rs:685`, `849`, `870`, `1252`); словарь в `client/src` и ядре.

### C6. Проверка

`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (ожидание: клиент 31, ядро 91 + 48 сквозных, proto 4, сервер 74), `cargo build --release --workspace`. Аудит diff: в изменённых строках-комментариях не должно быть замен, кроме трёх текстов отказов.

## A. Переименование в `client/core/src` — принято пользователем 2026-12-19 («меняй всё») — **сделано**

Статус: **сделано** — применено и проверено 2026-12-19: `cargo fmt --check`, clippy с `-D warnings`, `cargo test --workspace` (клиент 31, ядро 91 + 48 сквозных, proto 4, сервер 74), `cargo build --release --workspace` собрал всё, включая исполняемые файлы. Итоговый список «было → стало» — в `MEMORY.md`, заметка о горячих путях. Ниже — план, по которому работали. Источник — таблица из чата в три раздела (имя не говорит, что делает; одна вещь — разными словами; мелочь и публичный контракт); план ниже повторяет её, отступлений нет. Собраны только места употребления. Порядок работы: engine/link/view → `sync.rs` → `remote.rs`/`session.rs`/`error.rs`/`model.rs`/`core.rs` → `cache.rs` и `cache/` → UI, тесты, README, MEMORY.md; после каждого блока `cargo check -p spider-core --all-targets`. Поведение не меняется нигде. Файлы перед правкой читать узко (`offset`/`limit`), не целиком.

### A1. Имена: старое → новое

**`engine.rs`**
- Методы: `landing` → `first_channel`; `settle` → `restore_open_chat`; `enter` → `on_signed_in`; `leave` → `on_signed_out`; `plan_token` → `plan_token_refresh`; `taken` → `accepted_by_server`; `bring_log` → `load_log`; `bring_replies` → `load_replies`; `show_thread_as_cached` → `show_cached_thread`; `send_what_waits` → `send_pending`; `expire` → `session_expired`; `refresh` → `refresh_session` (только `self.refresh()` и определение — `remote.refresh(` остаётся); `Refresh::Over` → `Refresh::SessionOver`.
- Поля: `retry` → `retry_at` (не путать с методом `self.retry(` и полем `retry_after`); `token_due` → `token_refresh_at`; `early: Vec<(String, Option<String>, String)>` → `early_sends: Vec<EarlySend>` и структура `EarlySend { conversation_id, thread_root_id, text }` (места ≈ 53–54, 82, 460, 715, 1346; строка ≈531 «died early» — проза).
- `FromStream::Open` → `FromStream::Opened`.
- Вызовы `Remote` в замыканиях `|remote, token| remote.x(` (часть разбита по строкам `remote` / `.typing(`): `spaces` → `workspaces`, `events` → `event_stream`, `react` → `set_reaction`, `typing` → `set_typing`, `preference` → `set_preference`, `direct` → `open_direct`, `read` → `mark_read`.
- Вызовы кэша: `next_to_send` → `next_pending`; `together` → `in_transaction`; `accept` → `accept_message`; `take_back` → `discard_pending`; `forget_taken` → `drop_accepted`; `keep_mark` → `keep_read_mark`; `oldest`/`newest` → `oldest_seq`/`newest_seq`; `set_open` → `set_open_conversation`; `set_log_window` → `mark_log_loaded`.
- `touched.fresh` → `new_messages`; `touched.synced` → `in_step`.
- Ожидающие сообщения — везде «pending» в идентификаторах: `send_what_waits` → `send_pending`, `next_to_send` → `next_pending`, const `NEXT_TO_SEND` → `NEXT_PENDING`. Проза в комментариях («what waits», «on its way») не переписывается.
- В таблице нет, не трогать: `connect`, `pump`, `call`, `catch_up`, `View::reading(`, `next_keystroke_check`, `mark_all`, `marks_due`, `next_mark`, `touch`, `ready`, `apply`.
- `Change::Opened` → `Change::LogOpened`; `Change::Prepended` → `Change::LogPrepended`; `Change::Failed` → `Change::CoreFailed`.
- `Member::by_id` → `Member::placeholder`; `password.expose()` → `reveal()`; `session.renew_in` → `refresh_in`; `session.cache(data_dir)` → `cache_file(data_dir)`; `failure.not_reached()` → `server_not_reached()`.
- Импорты: `use crate::sync::{Flow, Touched, apply}` → `crate::events`; `use crate::view::{…, Told, Typing, …}` → `TypingToTell, TypingDue`.

**`link.rs`**: `became` → `transition_to`; `said` → `tell_connectivity` (параметр `told` → `status`, тело ≈ 153–157); поле `told` → `last_told` (≈ 49, 60, 154–155); `made()` → `new_backoff()` (≈ 166, 182, 188).

**`view.rs`**: `Told` → `TypingToTell`; `Typing` → `TypingDue`; `something_new` → `message_arrived`; `left_typing` → `stop_typing`; `typing_untold` → `typing_not_told`; `typing_tick` → `typing_due`; `typing_went_out` → `drop_expired_typing`; `retold` → `member_updated`. Поле `reading: Vec<(ChatOrThread, Option<Instant>)>` → `Vec<Reading { place: ChatOrThread, mark_due: Option<Instant> }>`; переписать тела `stop_reading_elsewhere`, `reading`, `something_new`, `mark_all`, `marks_due`, `next_mark` (≈ 114–167). В тестах `use super::{…, Told, Typing, …}`.

**`sync.rs` → `events.rs`**: файл и папка `sync/tests.rs` → `events/tests.rs`; в `lib.rs` `mod sync;` → `mod events;`.

**`remote.rs`**: `LetIn` → `Access`; `Brought` → `FetchedPage`; `Failure::TurnedDown { told }` → `message` (≈ 31 `{told}`, 33, 551); `not_reached()` → `server_not_reached()` (определение и тесты ≈ 590, 618, 621–622); `again()` → `is_transient()`; `Api::messages()` → `messages_client()`, `Api::conversations()` → `conversations_client()`. Трейт `Remote` — как `Api`: те же семь имён, что в вызовах движка. В `impl Remote for Api` методы трейта станут зваться как inherent-методы `Api` (`set_reaction`, `set_typing`, `set_preference`, `open_direct`, `mark_read`) — вызовы в телах записать явно `Api::mark_read(self, …)`, чтобы не выглядело рекурсией.

**`session.rs`**: `renew_in` → `refresh_in` (определение ≈ 32, тесты ≈ 211–220); `cache()` → `cache_file()` (определение ≈ 40, `self.cache(data_dir)` ≈ 46).

**`error.rs`**: `Behind` → `AdapterError` (4 места; ещё 2 в `remote.rs`).

**`model.rs`**: `Member::by_id` → `placeholder` (определение ≈ 43); `Message.at` → `created_at` (публичное поле; параметр `pending(.., at, ..)` тоже).

**`core.rs`**: `Change::Opened/Prepended/Failed` (определения); `Password::expose()` → `reveal()`.

**`cache.rs`** (трейт и реализация): `set_open` → `set_open_conversation`, `set_log_window` → `mark_log_loaded`, `accept` → `accept_message`, `take_back` → `discard_pending`, `forget_taken` → `drop_accepted`, `keep_mark` → `keep_read_mark`, `forget_marks` → `drop_read_marks`, `own_in` → `own_messages`, `oldest`/`newest` → `oldest_seq`/`newest_seq`, `together` → `in_transaction`, `next_to_send` → `next_pending`; помощники `flag` → `to_bool`, `code` → `to_db_bool`.

**`cache/account.rs`**: `set_open` → `set_open_conversation`. **`cache/conversation.rs`**: `set_window` → `mark_log_loaded`. **`cache/message.rs`**: `next_to_send`, `NEXT_TO_SEND` → `NEXT_PENDING`, `accept`, `take_back`, `forget_taken`, `own_in`, `oldest`/`newest` → `oldest_seq`/`newest_seq`, `edge` → `edge_seq`, `chat_of` → `conversation_of` (в `conversation.rs` есть своя `conversation_of` — Row → Conversation; если обе окажутся импортированы в одной области видимости, взять `conversation_id_of` и сказать пользователю), `column` → `int_column`, функция `read_by` → `fill_read_by` (поле `Message.read_by` не трогать). **`cache/receipt.rs`**: `Reads` → `ReadMarks`, `put` → `put_mark`, `clear` → `clear_marks`, `of_chat` → `marks_of_chat`.

**Вне ядра** (`Message.at` → `created_at`, `Change::*`): `client/src/app.rs` (≈ 354; ветки `Change::Opened`, `Change::Prepended`, `Change::Failed`), `client/src/presenter.rs` (≈ 287–301, тест-помощник ≈ 378–385), `client/core/src/wire.rs` (≈ 61), `client/core/src/cache/message.rs` (`of_row`, `upsert`), `client/core/src/cache/tests.rs`, `client/core/tests/engine/{opening,reading,sending,stream,own_thread,back_and_forth,support}.rs` (только `Change::Opened` / `Prepended` / `Failed`). Сцены в `client/examples/…` эти имена не используют.

### A2. Ловушки

- `\bTyping\b` вслепую нельзя: `Change::Typing` в `core.rs`, `engine.rs`, `sync.rs`, тестах. Только квалифицированно: `Typing::`, `Option<Typing>`, `enum Typing`, импорт.
- `\bOpen\b` вслепую нельзя: `FromStream::Open`.
- `.reading(` — метод, `.reading.` — поле. `self.retry` без скобки — поле, `self.retry(` — метод.
- `oldest`/`newest` — обычные слова в комментариях (`schema.rs`, `remote.rs`, `model.rs`, `engine.rs`, `tests/engine/reading.rs`): заменять только со скобкой.
- `accept` в `client/core/tests/engine/support.rs:77` — `listener.accept()`, чужое.
- `kind_code`, `presence_code` и параметры `code` в `kind_of`/`presence_of` — чужие: шаблон `(?<![_a-z])code\(`; `.map(flag)` → `.map(to_bool)`.
- `Behind` в `client/ui/theme.slint` — чужое. Слова `Brought` в `cache/tests.rs` и `sync/tests.rs` (по одному) — сначала посмотреть, что это.
- `told`: в `link.rs` — поле и параметр `said`, в `remote.rs` — поле `Failure`; локальные `told` в `sync.rs` (привязки событий) не трогать.
- `Message.at`: в `client/core/tests/engine/*.rs` есть `door.at` — поле `Door`, не трогать.
- `message::oldest`/`newest` в `cache/tests.rs` передаются как значения в локальный помощник `edge` (≈ 510–521).
- `fresh`/`synced`: `engine.rs`, `sync.rs`, `sync/tests.rs`; помощник тестов `fresh_places` → `new_message_places`.

### A3. Документация после переименования

- `README.md`: строка ≈154 (`Opened` → `LogOpened`), ≈163 (таблица файлов: `client/core/src/sync.rs` → `events.rs`, описание — «применение событий к кэшу»), ≈186–187 (`together` → `in_transaction`; проверить, нет ли имён методов `Remote`).
- `MEMORY.md`: заметка о горячих путях (строка 6) — дописать этот этап; «Заметки по портам» (строка 8): `Cache::together` → `Cache::in_transaction`; правило № 17 (строка 43): команда grep с `{engine,link,view,sync}.rs` → `events`. Старые датированные записи не переписывать.
- Когда этап закрыт — якоря A уходут в `MEMORY.md`, этот раздел удалить.

### A4. Проверка

`cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (ожидание: клиент 31, ядро 91 + 48 сквозных, proto 4, сервер 74), `cargo build --release --workspace`. Если у пользователя запущены `target/release/spider.exe` или `spider-server.exe`, сборка не сможет их заменить: проверить `tasklist`, собрать библиотеки (`cargo build --release -p spider-proto -p spider-core -p spider --lib`, `-p spider-server --lib`) и сказать пользователю. Процессы пользователя не убивать. Сцены скриншотов не нужны: в UI меняются только ветки `Change` и `message.at`.

## B. Сделано в сессии 2026-12-19 — **сделано**

- `enum Connection` → `ConnectivityStatus`, `Change::Connection` → `Change::Connectivity`, Slint-enum и `AppData.connectivity-status`, `Standing::connection()` → `connectivity()` — в коммите пользователя `34f3a23 renamed` (там же его перенос `memory()` в `cache.rs`).
- Горячие пути ядра не читают SQLite: `Touched` несёт строки; `Cache::keep_new` (условный upsert), `update_message` (был `retell`), `react`/`set_deleted`/`own_in` возвращают строки; печать — профили в `View`. Исправлен дефект: ответ в треде с корнем вне кэша останавливал ядро. Подробности и замеры — `MEMORY.md`, заметка о горячих путях. Закоммичено пользователем.
- Переименования по ревью: `Link` → `ServerLink`; `Standing`: `Offline { retry_at }`, `Checking`, `SignedIn`, `OpeningStream`, `Streaming`; методы `went_offline`, `checking`, `signed_in`, `opening_stream`, `stream_opened`, `stream_stopped`, `retry_at`; `came` → `message_new`, `changed` → `message_updated`, `read` → `read_receipt`, `snapshot` → `ready`, `told_of` → `presence_changed`, `shows` → `show_if_open`; `Place` → `ChatOrThread`, `Open` → `Shown`, `Mine` → `MyTyping`; помощники `of_open_place` (`engine.rs`), `is_shown` (`view.rs`) — закоммичено пользователем.
- Второй раунд переименований (раздел A): применён целиком по таблице, без отступлений (`Refresh::SessionOver`, `chat_of` → `conversation_of`, `sync.rs` → `events.rs`). Сверх таблицы — только следствия: локальная переменная `let_in` → `access` в `engine.rs` (тип стал `Access`), параметр `told` → `status` в `ServerLink::tell_connectivity`, const `NEXT_TO_SEND` → `NEXT_PENDING`, помощник тестов `fresh_places` → `new_message_places`, `set_window` в `cache/conversation.rs` → `mark_log_loaded`. Не закоммичено; `events.rs` и `events/` в git не добавлены — при коммите `git add -A`, чтобы git увидел переименование.
- Проверка после второго раунда: `cargo fmt --check` и clippy чистые; `cargo test --workspace` — клиент 31, ядро 91 + 48 сквозных, proto 4, сервер 74; `cargo build --release --workspace` прошёл целиком, `spider.exe` и `spider-server.exe` пересобраны (не были запущены).
- `.zcode/plans/plan-sess_d9b54b0a-4f4b-4008-89b3-b67ae1a700f5.md` в корне репозитория не отслеживается git; создан инструментом планов.
- Следующее после A (не начато, отдельная задача): на каждое чужое сообщение сервер шлёт `ConversationUpdated` со всеми `member_ids`, и кэш перезаписывает список участников целиком — около 10 тысяч операторов на сообщение в канале на 10k.

## Раньше

Якоря раскладки файлов и комментариев (2026-12-13, A37–A44) перенесены, куда им место:

- правила раскладки и комментариев (№ 1, № 9), состояние и замечание о `tests/support/` — `MEMORY.md` («Проект», «Как работать с кодом»);
- таблицы файлов трёх крейтов, схема «Два потока и два канала» и «Слои ядра» — `README.md` («Устройство»).

Якоря слоёв ядра (2026-12-13, A25–A36) перенесены, куда им место:

- устройство слоёв, живой поток и восстановление разницей — `README.md` («Слои ядра», «События и синхронизация», «Известные ограничения»);
- состояние, найденные дефекты, заметки по `Remote::events`, `log`/`replies` и `Cache::together` — `MEMORY.md` («Проект»), правило слоёв — там же, «Как работать с кодом», № 17.

Якоря ревизии после M4 (2026-12-13, A16–A24) перенесены, куда им место:

- контракт отказов, jiff и backon, обновление сессии, поведение без связи — `README.md` («Стек и решения», «Где лежат данные», «Что умеет интерфейс»);
- состояние, найденные дефекты, заметки по `jiff` и `backon` — `MEMORY.md` («Проект»), правила тестирования и простоты — там же, «Как работать с кодом», № 13 и 16;
- раскладка `scenes/` — `README.md` (таблица файлов), `slint/slint-window-layouts.md` (сцены про профиль).
