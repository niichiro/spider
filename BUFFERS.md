# BUFFERS — якоря проектирования

Рабочий файл проектирования: что найдено и решено по ходу, чтобы возвращаться и не терять контекст. Это не документация — после реализации якоря уходят в `README.md`, `MEMORY.md` и базу знаний `slint/`, файл чистится.

Статус у каждого якоря: **принято** — решение архитектора; **проверить** — надо подтвердить при реализации; **сделано** — подтверждено кодом или прогоном.

## 0. После сжатия контекста — не перечитывать всё заново

Сразу после сжатия контекст короткий. Чтение «на всякий случай» (крупные файлы целиком, все `.proto`) забивает его за несколько шагов, и сжимать приходится снова. Правило (со слов пользователя, 2026-12-12): **читать только данные, нужные для очередной поверхности приложения.**

- О состоянии и решениях — сюда, не в код: якоря, схема, ход работ. Ход работ пополняется после каждого шага: что сделано, что начато, на чём остановилось, какие тесты красные.
- Из кода брать узкое: конкретную функцию или сигнатуру — через `grep` и чтение с `offset`/`limit`, не файл целиком. Файл, который дописывается в данный момент, и так в контексте.
- Как выглядит API библиотек — по сообщениям компилятора (`cargo check/test`): точнее и дешевле, чем перечитывание исходников крейтов. Для крейта, которого не было в проекте, — временный `client/core/tests/scratch.rs` с `println!` (после удаления файл убрать).
- Крупные файлы, не нужные текущей задаче, после сжатия не открывать: контроллер UI (`client/src/app.rs`), `client/core/src/engine.rs`, `server/src/mock/world.rs`, `client/examples/screenshots/*`.

## F. `log` → `chat`: список сообщений открытого чата — принято пользователем 2026-12-20 («меняй») — **сделано**

Слова пользователя: «Неужели не понятно, что log в программировании - это всегда техническая запись разработчиков о событиях? Назови это просто Chat. У тебя же было уже ChatOrThread. Пусть будет Chat.» Правило: везде, где `log` называет сообщения открытого чата в главной области, — `chat` той же формы; «журнал» в русских текстах — то же слово. Около 390 мест в 25 файлах; поведение не меняется нигде. Делается раньше раздела E.

### F1. Имена: старое → новое (таблица из чата, одобрена целиком)

| Старое | Новое | Где |
| --- | --- | --- |
| `Log` | `Chat` | `core.rs`, `lib.rs`, `engine.rs`, `app.rs`, `tests/engine/support.rs` (`landing`) |
| `Change::LogOpened` / `LogChanged` / `LogPrepended` | `ChatOpened` / `ChatChanged` / `ChatPrepended` | `core.rs`, `engine.rs`, `app.rs`, тесты движка |
| `Request::Log` / `Request::OlderLog` | `Request::Chat` / `Request::OlderChat` | `engine.rs` |
| `load_log`, `show_log`, `log_came`, `older_log_came`, `log_load_ended` | `load_chat`, `show_chat`, `chat_came`, `older_chat_came`, `chat_load_ended` | `engine.rs` |
| `OnItsWay::log_loading`, `OnItsWay::older_log` | `chat_loading`, `older_chat` | `engine.rs` |
| `Touched::log`, `Touched::log_gone` | `chat`, `chat_gone` | `events.rs`, `engine.rs`, тесты |
| `Cache::log`, `Remote::log`, `message::log` | `chat` | `cache.rs`, `cache/message.rs`, `remote.rs`, движок, тесты |
| `log_loaded`, `mark_log_loaded`, `clear_log`, `unload_logs` | `chat_loaded`, `mark_chat_loaded`, `clear_chat`, `unload_chats` | `Cache`, `message::clear_log`, `conversation::mark_log_loaded`, движок, тесты |
| `App::log: Option<Log>` | `chat: Option<Chat>` | `client/src/app.rs` |
| `log_opened`, `log_changed`, `log_prepended` | `chat_opened`, `chat_changed`, `chat_prepended` | `client/src/app.rs` |
| локальные `log`, `in_log`, `in_the_log`, `of_the_log` | `chat`, `in_chat`, `in_the_chat`, `of_the_chat` | движок, `app.rs`, тесты |
| `log_where`, `the_log_plan` | `chat_where`, `the_chat_plan` | `tests/engine/support.rs`, `cache/tests.rs` |
| `log_message`, `log_message_matching`, `LOG`, `log_before`, `bare_log` | `chat_message`, `chat_message_matching`, `CHAT`, `chat_before`, `bare_chat` | `client/examples/screenshots/scenes/{kit,tour,composer,mod}.rs` |
| id элемента `log := StickyScroll` | `chat` в `chat-view.slint`; `thread` в `thread-panel.slint` | `client/ui/components/` |
| `let mut log = Seeder {…}` и его `log.msg/reply/edited/reacted/messages` | `seeder` | `server/src/mock/seed.rs` |

### F2. Имена тестов (9)

- `the_log_is_oldest_first_with_what_is_on_its_way_at_the_end` → `the_chat_is_oldest_first_with_what_is_on_its_way_at_the_end`
- `clearing_a_log_keeps_what_came_after_the_page` → `clearing_a_chat_keeps_what_came_after_the_page`
- `clearing_a_log_keeps_what_is_on_its_way` → `clearing_a_chat_keeps_what_is_on_its_way`
- `a_message_older_than_what_the_log_or_the_thread_keeps_is_not_kept` → `a_message_older_than_what_the_chat_or_the_thread_keeps_is_not_kept`
- `what_changed_in_the_thread_shown_beside_the_log_is_shown_there` → `what_changed_in_the_thread_shown_beside_the_chat_is_shown_there`
- `a_thread_whose_root_left_the_log_with_what_came_while_the_stream_was_away_is_closed` → `a_thread_whose_root_left_the_chat_with_what_came_while_the_stream_was_away_is_closed`
- `a_chat_the_cache_does_not_know_holds_no_log_yet` → `a_conversation_the_cache_does_not_know_holds_no_chat_yet`
- `what_a_chat_keeps_of_its_log_survives_what_the_server_tells_of_it_again` → `what_a_chat_keeps_of_its_messages_survives_what_the_server_tells_of_it_again`
- `the_log_of_a_chat_comes_down_the_index_of_its_tail` → `the_chat_of_a_conversation_comes_down_the_index_of_its_tail`

### F3. Проза — заменить (в прошлый раз не трогали; здесь само слово неверное)

- Комментарии клиента (`.rs`, `.slint`), где `log` значит этот список (около 70 строк): по смыслу — «the log» → «the chat», «the chat's log» → «the chat's messages». Отдельным проходом по списку, не вслепую.
- `README.md`: «журнал» (23) → «чат» / «сообщения чата» по смыслу; имена `LogOpened`, `LogChanged` (≈154).
- `MEMORY.md`: «журнал» (14); имена `show_log` (≈6), `LogOpened` (≈12).
- `BUFFERS.md`: открытые разделы D и E — «журнал» (15) и имена.

### F4. Не трогать

- Сервер: `EventLog`, `logs` — настоящая запись событий потока.
- `logging()` в `tests/engine/support.rs`; тест `a_password_is_in_no_log_and_in_no_failure_message`.
- Тексты `.expect(…)`, `assert` и сообщений `tracing::…!` (например, «the log was not brought»).
- Иконка `log-out` (`client/ui/icons.slint`); `LogicalSize`, `LogicalPosition` (Slint).
- SQL-комментарий в миграции (`client/core/src/cache/schema.rs:53`): текст миграции заморожен.
- Строка демоданных «It eats a lot of the log.» (`server/src/mock/seed.rs:265`).
- `ChatOrThread`, `Shown::chat()`, `Conversation` — как были.

### F5. Ловушки

- Голое `log`: в клиенте → `chat`, в `seed.rs` → `seeder`, в `thread-panel.slint` → `thread`. `log-out` — не трогать (после `log` идёт `-`).
- Другие слова: `logging`, `Logical*`, `EventLog`, `logs` — заменять только полные токены.
- Замены — построчно и только в коде строки (до `//`, вне `"…"`); комментарии — отдельным проходом (F3).
- Концы строк сохранить (в дереве смешанные): читать и писать байтами, `\r` в конце строки не трогать.
- Локальная `chat`, уже означающая `Conversation` (тесты `back_and_forth.rs`, `cache/tests.rs`), — не переименовывать; если в одной области окажется новая `chat` из старой `log` — дать последней другое имя и сказать пользователю.
- `cargo fmt --all` после замен: часть строк станет длиннее.

### F6. Порядок работ и проверка

1. Токены в коде `client/core/src` → `cargo check -p spider-core --all-targets`.
2. `client/core/tests/engine` → та же проверка.
3. `client/src/app.rs`, `.slint`, инструмент скриншотов, `server/src/mock/seed.rs` → `cargo check --workspace --all-targets`.
4. Проза (F3).
5. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (ожидание: клиент 31, ядро 92 + 53, proto 4, сервер 74), `cargo build --release --workspace` (если запущены `spider.exe` / `spider-server.exe` — собрать библиотеки, процессы не убивать). Сцены не нужны: меняются только имена.
6. Отчёт об именах сверх таблицы.

### F7. Ход работ

- Сделано 2026-12-20 по таблице, отклонений нет. Не закоммичено.
- Код: 365 строк в 25 файлах — скриптом по полным токеням, только вне строковых литералов и комментариев (`target/tools/rename_f.py`, отчёт `rename_f_applied.txt`); сначала пробный прогон и сверка каждой строки с таблицей. `schema.rs` не тронут.
- Комментарии: 70 фрагментов руками по списку (`rename_f_prose.py`). После них со словом `log` остались только SQL-комментарий миграции и комментарии сервера о `EventLog`.
- Русские тексты: `README.md` — 23 «журнал» и имена `LogOpened`/`LogChanged`; `MEMORY.md` — 15 «журнал» и 4 имени (`show_log`, `LogOpened`, `log` ×2 в заметках о портах), правило дописано к № 18; `BUFFERS.md` — разделы D и E: 15 «журнал», 37 имён.
- `cargo fmt --all` переставил импорты и перенёс несколько строк.
- Проверка: fmt чисто; clippy `-D warnings` чисто; `cargo test --workspace` — клиент 31, ядро 92 + 53, proto 4, сервер 74; `cargo build --release --workspace` собрался (процессы пользователя не были запущены). Сцены не гнались: менялись только имена. Аудит diff: 420 пар строк, ни одной с изменённым строковым литералом.
- Осталось со словом `log` — вне таблицы, не трогал: тексты `.expect` / `assert` / `panic!` и `tracing` (39 строк), имя сцены `"54-thread-out-of-the-log"`, строка демоданных (`seed.rs:265`), SQL-комментарий миграции (`schema.rs:53`). В `ChatHeader` есть свойство `chat: Conversation` (`chat-view.slint:56`) — «чат» в старом смысле, разговор; с новым id `chat` в `ChatView` не пересекается, это другой компонент.

## E. Состояние и показ: одно место решает, что видно на экране — замечание пользователя 2026-12-20 — **на утверждение**

Слова пользователя: «у тебя есть экраны и управление состоянием. Если на экране нечего обновлять, то нечего обновлять. Что за счетчики? Есть условный apply к экрану, который не должен ничего изменять, если я уже не в общем чате, например, а в личке, но если там mention, то даже в личке изменяется badge, типа того». Уточнение: «я не имел в виду конкретно личку и счетчики, это в целом дизайна касается. Мои примеры для примера».

### E0. Принцип — как его понимаю я

Состояние живёт в ядре: кэш (данные) и вид (`View` — что открыто, кто печатает, что читается). Экран — проекция части состояния. Любой вход (команда UI, ответ сервера, событие потока, таймер) делает два дела: меняет состояние и вызывает показ. Показ — по одной функции на область экрана, и только она знает, что экран показывает сейчас: состояние изменилось не для того, что на экране, — в UI не уходит ничего. Всегда видимое (список чатов, счётчики, упоминания, присутствие) показывается всегда, какое место ни было бы открыто. Обработчики не спрашивают «а всё ещё открыто?» и не держат под каждый случай флаг или счётчик.

### E1. Что сейчас не так (снято с кода 2026-12-20)

| Где | Что стоит | Почему это не состояние, а заплатка |
| --- | --- | --- |
| «Всё ещё открыто?» | Своя проверка `open.conversation_id == ..` / `thread_root_id == ..` в обработчиках: `chat_came`, `older_chat_came`, `replies_came`, `older_replies_came` (часть — ещё из старого ядра, часть принесена перестройкой) | Решение «на экране ли это» размазано по обработчикам ответов |
| Показ места целиком | Четыре пути (`open_conversation`, `chat_came`, `show_thread`, `replies_came`), каждый сам выбирает, что и в каком порядке сказать | Из-за этого понадобился флаг `typing_after_showing` |
| Намерение «открыть личку» | Счётчик `moves` и `on_its_way.direct` | «Куда хочет пользователь» подменено подсчётом перемещений |
| Чья сессия спросила | Счётчик `generation`, пришитый к каждому ответу | Смена сессии должна просто сбрасывать то, что в полёте |
| Что у сервера в работе | `OnItsWay`: 12 именованных полей; `direct` и `typing_after_showing` — вообще не про сервер; сбросы написаны руками в `answered` и `refused` | Одно и то же («такой запрос уже летит?») выражено пятью способами |
| Имя | `OnItsWay` | Без чтения кода не понять |

### E2. Предлагаемое устройство

- **E2.1 Показ знает экран.** Вопрос «открыто ли» переезжает внутрь показа: `show_chat_of(conversation_id)` даёт `ChatOpened`, только если этот чат открыт; `show_page_of(conversation_id, page)` — `ChatPrepended` так же; `show_thread_of(root)` и `show_replies_page_of(root, page)` — для треда. `show_touched` и `show_typing` остаются. Обработчики убирают свои условия: `chat_came` положил страницу в кэш и вызвал `show_chat_of`. Порядок один: показ чата или треда заканчивается `show_typing()` — UI при показе стирает строку печати, и сказанное до показа пропадало бы. Флаг `typing_after_showing` удаляется.
- **E2.2 Намерение — состояние вида.** «Открыть личку» записывает в вид `opening_direct: Some(участник)`; любой переход (`moved_to`) стирает; ответ сервера превращает запись в открытый чат. `moves` и `direct` удаляются.
- **E2.3 Смена сессии сбрасывает то, что в полёте.** `session_changed()` выбрасывает `JoinSet` с запросами: готовые ответы пропадают вместе с ним, летящие прерываются; реестр из E2.4 очищается. `generation` и `Answer.session` удаляются. Сторож — тест «поздний `Workspaces` не трогает вошедшего».
- **E2.4 Что спросано у сервера — один реестр** (по желанию пользователя). `asked: HashSet<Asked>`, где `Asked` — `Message`, `OlderChat`, `OlderReplies`, `Chat(чат)`, `Replies(корень)`: `call` ставит ключ, `on_answer` снимает. «Уже спросано?» — одно `contains`. Удаляются `message`, `older_chat`, `older_replies`, `chat_loading`, `replies_loading` и ручные сбросы. Пауза потока — «в реестре есть `Chat` или `Replies`».
- **E2.5 Что остаётся отдельным состояниями.** Очередь печати (`typing`, `typing_waiting`: порядок и слияние по месту), обновление сессии (`renewal`), `signing_in` / `signing_out`.
- **E2.6 Имя.** `OnItsWay` → `WithServer`, поле `on_its_way` → `with_server`: «что сейчас у сервера» — так уже написаны комментарии к полям.
- **E2.7 Протокол `Change` не меняется, UI не трогается.** `ChatOpened`, `ChatChanged`, `ChatPrepended`, `ThreadOpened`, `ThreadChanged`, `ThreadClosed`, `Typing`, списки и счётчики остаются. Случай «mention в личке меняет badge» — это `ConversationUpdated`, он уходит всегда.

### E3. Что принципу не противоречит

- Очередь `waiting_for_the_session` — команды UI по порядку, ждущие открытия или закрытия сессии: состояние, а не счётчик.
- Пауза потока на время загрузки чата — решение пользователя: оставить.

### E4. Порядок работ — после утверждения

1. Тест «личку, о которой попросили, не открывают, если участник тем временем ушёл» (`Held::OpenDirect` на сервере): на текущем коде проходит и остаётся сторожем на время E2.2.
2. E2.3 и E2.4: сброс и реестр; прогон сквозных.
3. E2.1: показ; тесты со строгим порядком после открытия чата перевести на ожидание по содержанию.
4. E2.2: намерение в виде. 5. E2.6: имя.
6. fmt, clippy, `cargo test --workspace`, release; один прогон сцен — предупредив пользователя.

### E5. Вопросы пользователю

1. Принцип E0 понят верно?
2. E2.7: протокол `Change` оставляем или объединять и его?
3. E2.4: реестр спросанного заводим или оставить именованные поля?

### E6. Ход работ

- Ничего не начато: код ждёт утверждения.

## D. Ядро не ждёт сеть — требование пользователя 2026-12-19 — **сделано** (закоммичено пользователем: `8daaf86` «Make engine async», запушено)

Слова пользователя: «Движок должен работать конкурентно, UI должен жить в отдельном одном потоке. Общение у них через канал, но задачи между этими двумя компонентами должны быть неблокирующими. Если мы отправляем сообщение — отправляется команда с UI в движок, тот дергает запрос, дальше как-то с этой командой работает. Но должен быть также "процесс", который слушает события с сервера и обрабатывает их, выполняет логику, обновляет кеш, уведомляет об этом UI… Вот нормально сделай. Зафиксируй план изменений, потом иди по ним».

### D0. Что не так сейчас — **принято**

Цикл `run` (`engine.rs`): `select!` из таймера, потока и команд; взяв команду, он **дорабатывает её до конца**, а обработчики ждут сеть внутри себя (`self.call(..).await`, `remote.sign_in(..).await`, `refresh(..).await`). Пока летит запрос, не применяются события (копятся в канале от `pump`), не идут таймеры, ждут другие команды. Тринадцать мест: `look_for_server`, `sign_in`, `sign_out`, `refresh_session`, `send_pending`, `load_chat`, `load_older`, `load_replies`, `load_older_replies`, `react`, `set_preference`, `open_direct`, `tell_typing`, `mark_read`.

### D1. Устройство — **принято**

Уточнение пользователя: «описанное поведение для всех команд по общему механизму должно работать, а не только для сообщений». Ни одна команда не ждёт сеть; механизм один для всех обращений к серверу (D2).

- **Цикл не ждёт сеть.** Ветка четвёртая — ответ запроса:
  `answer = engine.requests.join_next(), if !engine.requests.is_empty() => engine.on_answer(answer, ..)` (пустой `JoinSet` отдаёт `None` сразу — без условия цикл крутится вхолостую).
- **Запрос — данные, а не замыкание.** `enum Request` (варианты — в D2), `impl Request { fn signed(&self) -> bool; async fn ask(&self, remote: &R, token: &str) -> Result<Outcome, Failure> }`.
- **`enum Outcome`** — что принёс запрос: `Workspaces(Vec<Workspace>)`, `SignedIn(Access)`, `Renewed(Tokens)`, `Sent(Message)`, `Page(FetchedPage)`, `Conversation(Conversation)`, `Done`.
- **`struct Answer { session: u64, again: bool, request: Request, result: Result<Outcome, Failure> }`** — то, что возвращает задача.
- **`fn call(&mut self, request: Request, again: bool)`**: клонирует `Arc<R>` и токен, ставит задачу в `JoinSet`. Ответ приходит через `on_answer` → `answered(request, outcome)` или `refused(request, &failure)`. Прежний `call(make)` удаляется.
- **Все обработчики синхронные**: `on_command`, `on_stream`, `stream_ended`, `on_wakeup`, `catch_up`, `open_conversation`, `send`, `send_pending`… — `async fn` остаются только у `run`, `start` и `pump`.
- **Поколение сессии.** `generation: u64` растёт при входе и выходе. Ответ слышится **только в той сессии, в которой его спросили** — `Answer.session` ставится всем запросам, не только подписанным; при смене сессии вся книга «в полёте» сбрасывается. Зачем всем (найдено в самопроверке): поздний ответ поиска сервера (`Workspaces`), догнавший уже вошедшего участника, доходил до `link.signed_in`, а тот обрывает поток событий. Регрессионный тест — D7.
- **Одно исключение — чат грузится заново** (`Chat`, `Replies`): пока такая загрузка в полёте, события потока ждут в канале (`stream_may_come()` — условие ветки потока). Причина: страница **заменяет** чат, и то, что пришло после неё на сервере, должно примениться после неё; сервер не говорит позицию потока у страницы. Всё остальное (команды, таймеры, другие ответы) в это время идёт. Снять паузу можно, когда ответ страницы понесёт позицию потока — отдельно.

### D2. Запросы: запуск → ответ — **принято**

| Запрос | Когда запускается | `refused` (ошибка) | `answered` (успех) |
| --- | --- | --- | --- |
| `Workspaces` | старт без сессии, после выхода, после отказа входа «сервер не найден», таймер связи без сессии (`look_for_server`: `link.checking`) | debug, `link.went_offline` | сохранить, `emit(Workspaces)`, `link.signed_in` |
| `SignIn { workspace_id, email, password }` | `Command::SignIn` | `emit(SignInFailed(..))`; не добрались — `link.went_offline` | сессия, файл, кэш, `generation += 1`, `on_signed_in` |
| `SignOut` | `Command::SignOut` при `in_step` (иначе — выйти сразу); `signing_out = true`, повторный `SignOut` не берётся | debug «серверу не сказали» и всё равно выйти | выйти |
| `Refresh { refresh_token }` | `renew(note)` — см. D3 | см. D3 | см. D3 |
| `Send(Box<Message>)` — иначе clippy `large_enum_variant` | `send_pending`: 
| `Chat { conversation_id }` | чат не загружен (`open_conversation`, `catch_up`); `chat_loading = Some(id)`, повтор того же чата не запускается | debug | страница **заменяет то, что покрывает** (`clear_chat(id, до_seq)` — позже пришедшее остаётся), `mark_chat_loaded`; `show_chat`, только если чат всё ещё открыт; затем — кто печатает, если UI пришёл в этот чат (`typing_after_showing`), и ответы открытой ветки, если их нет |
| `OlderChat { conversation_id, before_seq }` | `Command::LoadOlder`; `older_log_on_its_way` охраняет от двойного запроса | debug | строки в кэш, `set_has_older`; `emit(ChatPrepended)`, только если чат всё ещё открыт |
| `Replies { root_id }` | ответы не загружены (`show_thread`; в `catch_up` — только когда чат пришёл, иначе корня нет в кэше: его спрашивает `chat_came`); `replies_loading` | debug |
| `OlderReplies { root_id, before_seq }` | `Command::LoadOlderReplies`; своя охрана | debug | как `OlderChat` |
| `SetReaction { message_id, emoji, active }` | `Command::SetReaction` | debug | ничего (UI слышит из потока) |
| `SetTyping { place, typing }` | `ask_typing(place, typing)` → очередь | debug; если `typing` — `view.typing_not_told_at(&place)`; затем следующий в очереди | следующий в очереди |
| `SetPreference { conversation_id, preference, value }` | `Command::SetPreference` | debug | **только флаги** ответа на строку кэша (`favorite`, `muted`): поток мог сказать о чате новее; `keep_conversation`, `emit(ConversationUpdated)` |
| `OpenDirect { partner_id }` | `Command::OpenDirect`; запомнить `moves` | debug | чат неизвестен кэшу — `keep_conversation` + `emit`; открыть, **если UI не ушёл elsewhere** (`open_direct_asked_at == Some(moves)`) |
| `MarkRead { place, up_to_seq }` | `marks_due` | debug | ничего |

### D3. Обновление сессии — **принято**

`renewal: Option<Renewal { stream: bool, planned: bool, waiting: Vec<(Request, bool)> }>`; `renew(note)`, где `note` — замыкание, добавляющее причину. Если обновления в полёте нет — запускается `Refresh` (одновременно — одно). Подписанные запросы, запущенные пока обновление в полёте, сразу идут в `waiting`.

Причины: ответ с `Reason::Unauthenticated` у подписанного запроса, кроме `SignOut` и `Refresh` (`again == false` → в `waiting` с `false`; `again == true` → окончательный отказ `refused`); поток отказал с `Unauthenticated` (`stream = true`); таймер токена (`planned = true`).

Ответ `Refresh` (`session_renewed`):
- `Ok(tokens)` — токены в сессию и файл, `plan_token_refresh`; `stream` → `connect`; каждому из `waiting` — `call(request, !again)`.
- `InvalidRefreshToken | Unauthenticated`: `stream` → `session_expired`, затем `link.went_offline`; иначе каждому из `waiting` — `refused(&Failure::SessionOver)`.
- прочее (не добрались): `stream` → `link.went_offline`; `planned` → `token_refresh_at = now + REFRESH_RETRY`; каждому из `waiting` — `refused(&failure)` (`Failure` не `Clone` — поэтому `refused` берёт ссылку).

### D4. Печать — **принято**

Один запрос печати в полёте, остальные по очереди (`typing_on_its_way: Option<(ChatOrThread, bool)>`, `typing_waiting: Vec<(ChatOrThread, bool)>`; для того же места заменяется последним состоянием) — иначе «стоп» может догнать «печатает» и сервер останется с «печатает» до таймаута. `ask_typing(place, typing)`: не в шаге и `typing` → `view.typing_not_told_at(&place)` (новый метод `View`: помечает, только если печатают там же). После каждого ответа — следующий из очереди; если очередь пуста — спросить `view.typing_due(now)`. В `on_wakeup` такт печати спрашивается, только когда ничего не в полёте.

### D5. Остальные правила — **принято**

- `moves: u64` растёт на `OpenConversation`, `ShowThread`, `HideThread` **от UI** (в `on_command`).
- Выход: `SignedOut` сообщается после того, как серверу сказали (или не смогли) — как раньше, но цикл в это время свободен. `signing_out` сбрасывается при смене сессии.
- Второй `SignIn` в полёте не охраняется (UI не даёт); ответы применяются по приходу.
- Сброс «в полёте» при смене сессии (`forget_session` и при успешном входе): `message_on_its_way`, `older_*`, `chat_loading`, `replies_loading`, `renewal`, печать, `open_direct_asked_at`, `signing_out`.
- Кэш: `clear_chat(id)` → `clear_chat(id, up_to_seq)`, `clear_replies(root)` → `clear_replies(root, up_to_seq)`: `DELETE … AND seq <= ?`; пустая страница — `u64::MAX`. Зачем: своё сообщение, принятое за время полёта страницы, не должно пропадать.
- `Remote`: `async fn` → `fn .. -> impl Future<Output = ..> + Send` (как `event_stream`), иначе задачу не запустить из обобщённого кода. `impl Remote for Api` остаётся на `async fn`.
- Команда, пришедшая раньше конца входа, ждёт входа (`before_the_session`: выполняются после `welcomed` в порядке прихода; при отказе входа и при выходе сбрасываются). Пока идёт выход (`signing_out`), ничего, кроме повторного `SignOut`, не спрашивается.
- Кто печатает в чате и в треде сообщается **после** `ChatOpened` / `ThreadOpened` (`OnItsWay::typing_after_showing`): UI при показе другого чата и новой ветки стирает индикатор, сказанное до показа пропадало бы.
- `replies_loaded` для корня, которого нет в кэше, — `false` (была ошибка `QueryReturnedNoRows`: при догоне ядро умирало, корень приходит только с чатом).
- Окончание загрузки чата и ответов снимается только для того чата и той ветки, которых спрашивали (`chat_load_ended`, `replies_load_ended`), иначе поток открывается раньше, чем придёт вторая загрузка.

### D6. Сервер: задержка ответа — **принято**

`App::hold(Held)` / `App::release(Held)`; `pub enum Held { Message, Workspaces }`; `State.answers_held: watch::Sender<Vec<Held>>`; в `grpc.rs` `send_message` и `list_workspaces` после вычисления — `self.app.until_released(Held::..).await`. Ответ ждёт, мир не занят: события идут. `Workspaces` — для теста 3 из D7.

### D7. Тесты — **принято**

В `tests/engine/sending.rs`:
1. `a_message_that_comes_while_another_is_on_its_way_is_shown_without_waiting_for_it` — `hold_answers`; `Send` в `GENERAL`; Лена пишет (`world.answer(LENA, GENERAL, ..)`); её строка приходит в UI, пока ответ держат; `let_answers_go`; своё дошло.
2. `a_chat_is_opened_while_a_message_is_on_its_way` — то же, но `Command::OpenConversation { RANDOM }` → `ChatOpened` приходит, пока ответ держат.

3. `a_lookup_of_the_server_that_answers_after_the_sign_in_leaves_the_session_alone` (`signing.rs`) — `hold(Held::Workspaces)` до старта ядра; вход; чат открыт; `release`; `hears_nothing_of(Workspaces | Connectivity, LATE)`; сообщение Лены приходит. Без привязки ответа к сессии (D1) падает: «it came after all: Workspaces(..)». Гонка: если слать сообщение сразу после `release`, оно приходит раньше позднего ответа и тест ничего не видит — поэтому сначала `hears_nothing_of`.

Помощник `support::reply_taken(core, key, heard)`: одним ожиданием ждёт три факта — ключ отпущен в ветке, корень услышан в чате и в ветке.

Тесты 1–2 гонялись на старом ядре (с D6) — упали на ожидании. Старые сквозные прошли не все без правок: часть опиралась на порядок «ответ отправки раньше событий потока». Переписаны ожидания в `sending.rs` (discarded) и `reading.rs` (reply in a thread) на `reply_taken`; `signing.rs` (cannot reach) допускает поиск сервера между командой и отказом; `reading.rs` (hidden thread) прошёл, когда печать в треде ушла после `ThreadOpened`.

### D8. Ловушки — **проверить**

- Заимствование: `engine.requests.join_next()` в `select!` и `engine.on_answer(..)` в теле — futures в `select!` уничтожаются до тела ветки.
- `Password` не `Clone`: уезжает в `Request::SignIn` целиком; `Debug` маскирует.
- `Outcome` и `Request` — `Send` (в задачу).
- Несоответствующие пары (`Ok(_)`) — debug и выход, без паник.
- `FromStream::Ended` ждёт в канале, пока чат грузится, — как раньше (не больше таймаута вызова, 10 с).
- Ответ сервера и его события потока — два пути: `ChatChanged` корня может прийти раньше `ThreadChanged` с ключом, а в одном пакете потока `ThreadChanged` несёт несколько строк (своё старое, отмеченное прочитанным, и echo). Тесты не полагаются на порядок (`next_that` / `until` / `hears_nothing_of`).
- `link.signed_in` и `link.went_offline` обрывают поток: по ответу их вызывать нельзя, пока участник вошёл, — потому все ответы привязаны к сессии.
- Оборванный поток ядро само открывает заново через полсекунды: дефект виден как «Offline → Online», а не как потеря связи — тест проверяет отсутствие `Connectivity`.
- Пустой `JoinSet` отдаёт `None` сразу: без условия `!is_empty()` цикл крутится вхолостую.

### D9. Порядок работ

1. D6 сервер + D7 тесты; прогон на старом ядре — падение.
2. `remote.rs`: сигнатуры. `cargo check`.
3. `engine.rs`: каркас (`Request`, `Outcome`, `Answer`, поля, `call`, `on_answer`), цикл.
4. `engine.rs`: запросы по таблице D2, обновление сессии D3, печать D4, синхронные обработчики.
5. `cache`: `clear_chat`/`clear_replies` с `up_to_seq`; `view.rs`: `typing_not_told_at`.
6. fmt, clippy, `cargo test --workspace` (ожидалось: клиент 31, ядро 92 + 51, proto 4, сервер 74), release.
7. `README.md` (два потока: цикл не ждёт сеть), `MEMORY.md` (решение одной строкой в «Решениях по архитектуре»).

### D10. Ход работ

- Шаг 1 сделано: сервер держит ответ на отправку (`hold_message_answers` / `release_message_answers`), два теста написаны; на старом ядре оба падают ровно на ожидании («shown while the answer is held», «opened while the answer is held»). Грабли: `watch::Sender::send` не меняет значение без подписчиков (`let _` это прятал) — нужен `send_replace`.
- Шаг 2 сделано: `Remote` — все вызовы `fn .. -> impl Future<Output = ..> + Send`, `impl Remote for Api` остался на `async fn`, ядро компилируется.
- Шаги 3–5 сделано: `engine.rs` перестроен (`target/tools/engine_nonblocking.py`; копия прежнего — `target/pair/engine.before.rs`): `Request` / `Outcome` / `Answer`, `JoinSet`, `OnItsWay`, `Renewal`, синхронные обработчики, цикл из четырёх веток; `cache.rs` и `cache/message.rs` — `clear_chat` / `clear_replies` с `up_to_seq`; `view.rs` — `typing_not_told_at`.
- Шаг 6 сделано: семь падений прежних тестов на новом ядре разобраны — очередь команд на время входа (правило 15), `replies_loaded` без корня, печать до показа, три теста на порядок «ответ / поток». Самопроверка всего `engine.rs` нашла ещё три места: поздний `Workspaces` обрывает поток (все ответы привязаны к сессии; регрессионный тест проверен — без защиты падает); печать стиралась при показе; `chat_loading` / `replies_loading` снимались чужим ответом. clippy: `large_enum_variant` → `Send(Box<Message>)`. Итог: fmt и clippy чисто; `cargo test --workspace` дважды — клиент 31, ядро 92 + 51 сквозной, proto 4, сервер 74; сквозные пять раз подряд — 51 из 51; release без предупреждений.
- Шаг 7 сделано: `README.md` — пункт «Цикл ядра не ждёт сервер» и строка `engine.rs` в таблице; `MEMORY.md` — решение «Цикл ядра не ждёт сеть», поправка в «Заметках по портах», правило 13 (как ждать в сквозных тестах) и правило 17 (как добавить вызов сервера).
- Решения пользователя 2026-12-20: паузу потока на время загрузки чата и ответов — **оставить** (снимется, когда ответ страницы понесёт позицию потока); тред, чей корень выпал из чата, — **чинить**; сцены скриншотов — **гнать** один раз; задержка ответов в мок-сервере для наглядной разницы — **не сейчас**.
- Сделано после коммита (в дереве, не закоммичено): тред, чей корень не попал в свежую страницу чата, ядро отпускает и говорит об этом изменением `ThreadClosed`, UI закрывает панель (тест `stream.rs` был красным; сцена `54-thread-out-of-the-log` на пустом обработчике падала). Полный прогон сцен поймал дефект нового ядра: команды, пришедшие, пока идёт выход, отбрасывались — «выйти и сразу войти» теряло вход (сцена 39); теперь команды ждут открытия или закрытия сессии в `waiting_for_the_session` и выполняются по порядку (тест `signing.rs` был красным; на сервере `Held::SignOut`). Сцена `54-signed-out` стала `55-signed-out`. Итог: fmt и clippy чисто; `cargo test --workspace` дважды — клиент 31, ядро 92 + 53 сквозных, proto 4, сервер 74; release чисто; 55 сцен проходят за 104 с.
- Пиксельное сравнение со снимками 19-го (`target/pair/new/shots`, та же сборка UI): вне зон меток времени расходятся 20 сцен — просмотрены фрагментами: метки времени в треде, «local time» профиля, у «(edited)», метка при наведении; мигание курсора; в сценах 31–32 — известная гонка с ответом бота (строка под «@lena check this» попала в снимок, чат сдвинулся на строку) и оттенок рамки поля ввода на единицу. Структурных расхождений нет; `55-signed-out` совпала с прежней `54-signed-out` попиксельно.
- Дизайн в целом — замечание пользователя 2026-12-20: состояние и показ должны быть одним механизмом, а не флагами под случай. Разбор и план — раздел E выше; код до утверждения не трогается. `target/pair/` и `target/tools/` — временные, git их игнорирует.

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
