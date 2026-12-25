# tgbot-rs

[English](README.md)


Асинхронный клиент [Telegram Bot API 10.5](https://core.telegram.org/bots/api) на Rust 2024.
В локальной схеме 194 метода и 426 типов. [Результаты в Telegram](LIVE_TESTS.md) · [План](PLAN.md) · [Условия и результаты измерений](BENCHMARKS.md).

## Подключение

Для приложения рядом с каталогом библиотеки добавьте в Cargo.toml

```toml
[dependencies]
tgbot-rs = { path = "../tgbot-rs" }
tokio = { version = "1", features = ["macros", "rt"] }
```

Создайте один Client на процесс. Все созданные через него Bot используют общий HTTP-пул.
Для одиночного бота доступен Bot::new. Пример с выдачей одноразовой ссылки

```rust
use tgbot_rs::{Client, Error, methods::{CreateChatInviteLink, SendMessage}};

async fn invite(client: &Client, token: &str, channel: i64, user: i64) -> Result<(), Error> {
    let bot = client.bot(token)?;
    let request = CreateChatInviteLink::new(channel.into()).member_limit(1);
    let invite = bot.execute(request).await?;
    bot.execute(SendMessage::new(invite.invite_link).chat_id(user)).await?;
    Ok(())
}
```

В methods находятся запросы. Обязательные поля передаются в new, дополнительные задаются цепочкой методов. Если обязательных полей нет, используйте default. Перед отправкой Request::validate проверяет ряд условных требований к адресату, редактированию сообщений, приглашениям, размеру альбома, polling и секрету webhook. Остальные правила, в том числе права и ограничения содержимого, проверяет Telegram. Например, для обычного sendMessage укажите chat_id. Метод Bot::send_message задаёт его сам.

В types находятся структуры и перечисления. Для нового значения тега сгенерированные перечисления возвращают `Unknown`. Добавьте этот вариант в исчерпывающие `match`. Исходные поля неизвестного варианта теряются, а его сериализация возвращает ошибку. Для сохранения исходного JSON используйте `run_raw` или `raw_router`. Bot::execute возвращает Request::Output. При изменении формата Telegram можно вызвать execute_raw, который сохраняет исходный JSON поля result. Для нового метода можно реализовать Request на собственной структуре.

## Несколько ботов в одном процессе

Добавьте `features = ["multibot"]` к зависимости tgbot-rs. Менеджер использует long polling. Для каждого токена отключите webhook и остановите другие процессы, вызывающие getUpdates. Создавайте и перезапускайте ботов внутри Tokio с включёнными таймерами и вводом-выводом.

```rust
# #[cfg(feature = "multibot")]
async fn serve(tokens: &[String], stop: impl std::future::Future<Output = ()>)
    -> Result<Vec<tgbot_rs::multibot::Status>, tgbot_rs::Error>
{
    use tgbot_rs::{Client, multibot::{Config, MultiBotManager}};
    let mut manager = MultiBotManager::new(Client::new()?, Config::default())?;
    for token in tokens {
        manager.add(token, |bot| bot.on_command("start", |ctx| async move {
            if let Err(err) = ctx.reply("Добро пожаловать!").await {
                eprintln!("Ошибка ответа на обновление {}: {err}", ctx.update.update_id);
            }
            Ok(())
        }))?;
    }
    stop.await;
    Ok(manager.shutdown().await)
}
```

- `add` сразу возвращает числовой ID. Telegram проверяет токен при опросе. Состояние доступно через `status(id)` и `statuses()`. Подписка `monitor(id)` показывает последнее состояние и может пропускать промежуточные переходы.
- `stop(id).await` сохраняет регистрацию. `restart(id).await` продолжает с последнего сохранённого offset. Для смены токена вызовите `remove(id).await` и передайте сохранённое смещение через `add_with` и `GetUpdates`.
- Сетевые сбои и 5xx при опросе приводят к повтору с растущей задержкой. При 429 менеджер и Poller учитывают допустимый retry_after. Если параметра нет, задержка растёт как при 5xx. Ошибки 401, 409 и сбой обработчика останавливают только один бот. После проверки причины его можно перезапустить вручную.
- По умолчанию можно зарегистрировать 10 000 ботов. Одновременно выполняются до 1 024 запросов getUpdates и 256 обработчиков. Долгий опрос занимает слот до ответа, остальные боты ждут очереди. `with_clients` распределяет новые регистрации между клиентами с наименьшим числом ботов. Для отдельных пулов создайте независимые Client.
- `shutdown().await` закрывает регистрацию, отменяет опрос и даёт всем ботам вместе 30 секунд на обработку полученных страниц. По истечении срока менеджер отменяет асинхронные задачи. Блокирующий код может задержать отмену. При простом удалении менеджера задачи отменяются сразу без ожидания.

### Восстановление после перезапуска в 0.8.0

По умолчанию менеджер хранит смещения в памяти. Чтобы сохранить их между запусками, подключите хранилище до регистрации первого бота.

```rust
# #[cfg(feature = "multibot")]
fn manager() -> Result<tgbot_rs::multibot::MultiBotManager, tgbot_rs::Error> {
    use std::sync::Arc;
    use tgbot_rs::{Client, multibot::{Config, FileOffsets, MultiBotManager}};
    let mut manager = MultiBotManager::new(Client::new()?, Config::default())?;
    manager.set_offset_store(Arc::new(FileOffsets::new("./bot-offsets")))?;
    Ok(manager)
}
```

В консольном примере достаточно задать `TG_OFFSET_DIR=./bot-offsets`. При запуске заново зарегистрируйте ботов со своими токенами и обработчиками. Файл `<id>.offset` содержит только числовой ID и следующее смещение. Оно имеет приоритет над начальным значением из `add_with`. Удаление регистрации сохраняет файл, поэтому смена токена того же бота не сбрасывает позицию.

Используйте отдельный доверенный каталог на локальном диске для одного процесса. Менеджер записывает временный файл, синхронизирует его и атомарно заменяет предыдущий. В Unix также синхронизируется каталог. Для подключения базы данных реализуйте `OffsetStore`. Возвращайте `Ok(None)` только для отсутствующего ключа. Учитывайте, что отменённая операция записи может ещё выполняться в базе при перезапуске бота.

Каждый раз, когда непрерывная серия успешных обновлений с начала страницы растёт, менеджер сохраняет следующее смещение до продолжения обработки. При последовательной обработке это одна запись на обновление. Паника или принудительная остановка следующего обработчика сохраняет уже записанный прогресс. После успешной записи обновляются `Status.offset` и `committed`. Следующий запрос getUpdates передаёт смещение Telegram. При ошибке чтения или записи бот переходит в `Failed(OffsetLoad)` или `Failed(OffsetSave)`. После устранения причины вызовите `restart(id).await`.

### Пакетные операции в PostgreSQL и Redis

Подключите `features = ["postgres"]` или `features = ["redis"]`. Обе возможности включают `multibot`. Используйте один `BatchedOffsets` для группы ботов. По умолчанию в очереди до 4 096 запросов. Если очередь заполнена, отправители ждут. Обработчик очереди объединяет до 256 соседних операций одного вида и сразу отправляет пакет. Параметр `linger` задаёт дополнительное время сбора. Чтение после записи ждёт её завершения, даже если вызывающая задача уже отменена. При ошибке общей команды ошибку получают все участники пакета.

Для PostgreSQL добавьте в приложение `tokio-postgres = "0.7"`. Один раз примените SQL из `PostgresOffsets::SCHEMA` как миграцию. Передайте подключённый Client, продолжая обслуживать его Connection в отдельной задаче Tokio. Второй аргумент задаёт пространство имён в таблице `tgbot_offsets`.

```rust
# #[cfg(feature = "postgres")]
async fn postgres(manager: &mut tgbot_rs::multibot::MultiBotManager, db: tokio_postgres::Client)
    -> Result<(), Box<dyn std::error::Error>>
{
    use tgbot_rs::multibot::{BatchConfig, BatchedOffsets, PostgresOffsets};
    let backend = PostgresOffsets::new(db, "subscriptions").await?;
    let offsets = BatchedOffsets::new(backend, BatchConfig::default())?;
    manager.set_offset_store(std::sync::Arc::new(offsets))?;
    Ok(())
}
```

Для Redis добавьте `redis = { version = "0.32", features = ["tokio-comp"] }`. Выделите отдельный ключ для каждого окружения. Хеш хранит смещения по числовому ID бота. Сохранность данных после перезапуска сервера зависит от настроек Redis.

```rust
# #[cfg(feature = "redis")]
async fn redis_store(manager: &mut tgbot_rs::multibot::MultiBotManager, db: redis::Client)
    -> Result<(), Box<dyn std::error::Error>>
{
    use tgbot_rs::multibot::{BatchConfig, BatchedOffsets, RedisOffsets};
    let conn = db.get_multiplexed_async_connection().await?;
    let backend = RedisOffsets::new(conn, "subscriptions:offsets");
    let offsets = BatchedOffsets::new(backend, BatchConfig::default())?;
    manager.set_offset_store(std::sync::Arc::new(offsets))?;
    Ok(())
}
```

Оба адаптера используют переданное соединение. Приложение отвечает за таймауты и повторное подключение после потери связи. Для другого хранилища реализуйте `BatchStore`. Ограничьте доступ одним активным процессом опроса на токен.

### Повторные обновления

MultiBotManager отбрасывает события ниже запрошенного положительного offset и оставляет по одному экземпляру каждого update_id на странице. Счётчик `Status.duplicates` показывает число пропусков. При `restart(id)` менеджер помнит до 100 успешных, ещё не подтверждённых событий бота. Если параллельный обработчик завершился ошибкой или не удалось сохранить страницу, уже успешные обработчики при повторной доставке пропускаются.

Этот список теряется при удалении регистрации или завершении процесса. После запуска доступен только сохранённый offset. Если действие уже произошло до аварии, но смещение ещё не записано, повтор возможен. Для необратимых операций проверяйте пару `(bot_id, update_id)` в транзакции приложения или используйте ключ идемпотентности внешнего сервиса.

### Консоль ботов подписки

Задайте токен в переменной окружения `TG_BOT_SHOP` и запустите [пример](examples/multibot.rs) командой `cargo run --locked --features multibot --example multibot`. Введите `add SHOP -1001234567890`, заменив число на ID своего канала. Команда `list` показывает ID ботов и состояние. Доступны `stop ID`, `restart ID`, `remove ID` и `quit`. Для каждого следующего бота задайте свою переменную с префиксом `TG_BOT_` до запуска консоли.

## Маршрутизация

Добавьте `features = ["router"]` к зависимости tgbot-rs. При стандартных флагах доступны polling и webhook. Для ручной доставки обновлений достаточно `default-features = false, features = ["router"]`.

```rust
# #[cfg(all(feature = "router", feature = "polling"))]
async fn run(token: &str) -> Result<(), tgbot_rs::Error> {
    tgbot_rs::Bot::new(token)?
        .on_command("start", |ctx| async move {
            ctx.reply("Добро пожаловать!").await?;
            Ok(())
        })
        .on_callback_data("help", |ctx| async move {
            ctx.answer_callback(Some("Отправьте /start")).await?;
            Ok(())
        })
        .on_message(|ctx| async move {
            ctx.reply("Доступная команда — /start").await?;
            Ok(())
        })
        .on_error(|id, err| async move {
            eprintln!("Ошибка ответа на обновление {id}: {err}");
            Ok(())
        })
        .with_concurrency(16)?
        .run().await
}
```

`Context` содержит `bot` и полную модель `update`. Методы `user()`, `user_id()`, `chat_id()`, `text()`, `command()` и `callback_data()` возвращают доступные данные. Команды читаются из начала текста нового сообщения. Вызов `.username("my_bot")` включает команды вида `/start@my_bot`. Сравнение команды и имени бота игнорирует регистр ASCII. В `ctx.command().unwrap().args` внутри обработчика команды доступна строка аргументов. Обращение к другому боту не совпадёт с on_command, но может попасть в общий on_message.

При ответе `ctx.reply()` переносит из исходного сообщения идентификаторы темы и бизнес-подключения. Для кнопок это работает, если Telegram передал доступное сообщение.

Метод `on_error` получает ID обновления и ошибку обработчика или middleware. Пример выше подтверждает обновление после записи ошибки в журнал. Возврат `Err(err)` передаст ошибку приложению. По умолчанию ошибки передаются приложению.

1. Все глобальные `filter` выполняются до middleware. Первый отказ завершает обработку успешно.
2. Слои `middleware` оборачивают обработчик в порядке регистрации. Вызов `next.run(ctx).await` передаёт управление дальше. Можно завершить обработку раньше или вернуть ошибку. Для состояния приложения захватите Arc в замыкании.
3. Выбирается первое совпадение в порядке регистрации. Регистрируйте точные команды перед `on_message`, точные данные кнопок перед `on_callback_prefix` и общим `on_callback`. Для заявок используйте `on_chat_join_request`, для произвольных событий — `on_if`. Методы `on_callback_data` и `on_callback_prefix` учитывают регистр. Вызывайте `answer_callback` явно.
4. Если ничего не совпало, вызывается `fallback`. Без него обновление считается успешно обработанным.

```rust
# #[cfg(feature = "router")]
fn routes(bot: tgbot_rs::Bot) -> tgbot_rs::router::Router {
    bot.router()
        .filter(|ctx| ctx.user().is_some_and(|user| !user.is_bot))
        .middleware(|ctx, next| async move {
            let id = ctx.update.update_id;
            let result = next.run(ctx).await;
            if result.is_err() { eprintln!("Ошибка обработки события {id}"); }
            result
        })
        .on_chat_join_request(|_ctx| async move {
            // Здесь приложение может записать заявку в хранилище.
            Ok(())
        })
}
```

### Доставка и порядок

- `Router::dispatch(update)` обрабатывает готовый Update. Для webhook используйте `router.webhook(Webhook::new(secret, 1_048_576, 64)?)`. Возвращается маршрут Axum с проверкой секрета. Необработанная ошибка даёт HTTP 500. После чтения тела запроса задача продолжает работу при разрыве соединения и удерживает слот до завершения. Telegram может повторить доставку.
- `Router::run()` запускает polling. Для параметров getUpdates есть `run_with(config)`. Чтобы хранить offset, создайте Poller для того же бота и используйте `batch_router(&router)` или `run_router(&router)`. Запускайте один цикл получения обновлений на токен. Цикл повторяет временные ошибки получения. Ошибки обработчика возвращаются приложению.
- Настраивайте `with_concurrency` до клонирования. По умолчанию одновременно выполняется до 32 обработчиков. Клоны разделяют блокировки и лимит. Для одного чата события выполняются последовательно. При отсутствии чата используется идентификатор пользователя, затем update_id. Для webhook порядок определяется входом в очередь обработчиков. Глобальной сортировки по update_id между соединениями или процессами нет.
- В polling каждый чат сохраняет порядок доставки, другие чаты могут обрабатываться одновременно. Лимит 1 сохраняет общий порядок пакета. При ошибке или отмене offset остаётся на границе непрерывной серии успешно завершённых событий. В других чатах могли выполниться действия, которые повторятся при повторной доставке. Используйте идентификаторы бота и обновления для дедупликации.

### Пример проверки подписки

[Пример](examples/subscription/main.rs) и [обработчики](examples/subscription/handlers.rs) отвечают в личном чате на /start кнопкой «Проверить подписку». По нажатию бот вызывает getChatMember. Ошибка запроса показывается пользователю отдельно от отсутствия подписки. Задайте BOT_TOKEN и числовой CHANNEL_ID через окружение. Выберите бота без активного webhook и других потребителей getUpdates. Пример читает очередь, подтверждает события и отправляет ответы.

```sh
cargo run --locked --features router --example subscription
```

## Возможности 0.10

### Устойчивость

Обновление, которое не подходит под модель, пропускается и подтверждается, остальные события обрабатываются. Чтобы сохранить исходный JSON или остановиться, задайте `on_decode_error` у Router, Poller или Webhook. `Ok(())` пропускает событие, `Err(err)` останавливает polling или возвращает HTTP 500.

`Router::run_until(config, stop)` завершает работу по сигналу: дорабатывает полученную страницу и подтверждает её в Telegram. `Router::deduplicate` пропускает уже обработанные update_id. Хранилища: `MemoryDedup`, `PostgresDedup`, `RedisDedup`. Сбой процесса между действием и записью может привести к повтору, поэтому для платежей используйте собственный ключ идемпотентности.

### Диалоги, кнопки и вложенные маршруты

Состояние диалога хранится по боту, чату и пользователю. Обработчики проверяются в порядке регистрации, поэтому команды вроде /cancel регистрируйте раньше `on_state`. Для сохранения между запусками подключите `PostgresDialogs` или `RedisDialogs`.

```rust
# #[cfg(all(feature = "router", feature = "limits"))]
# mod example {
use std::{sync::Arc, time::Duration};
use tgbot_rs::{Bot, Error, limits::Policy, router::{CallbackData, Router}, storage::MemoryDialogs};
use tgbot_rs::types::{InlineKeyboardButton, InlineKeyboardMarkup};

#[derive(serde::Serialize, serde::Deserialize)]
enum Step { Name }

#[derive(serde::Serialize, serde::Deserialize)]
struct Buy(i64, u8); // товар и количество
impl CallbackData for Buy { const PREFIX: &'static str = "buy"; }

fn routes(bot: Bot, admin: i64) -> Result<Router, Error> {
    let bot = bot.with_limits(Policy {
        concurrency: 8,
        bot_interval: Duration::from_millis(40),
        chat_interval: Duration::from_secs(1),
        retries: 2,
        max_retry_after: Duration::from_secs(60),
    })?;
    Ok(bot
        .on_command("start", |ctx| async move {
            ctx.set_state(&Step::Name).await?;
            ctx.reply("Как вас зовут?").await.map(|_| ())
        })
        .on_state(|step| matches!(step, Step::Name), |ctx, _| async move {
            ctx.clear_state().await?;
            let button = InlineKeyboardButton::new("Купить".into()).callback_data(Buy(42, 1).pack()?);
            let request = ctx.reply_request("Готово")?
                .reply_markup(InlineKeyboardMarkup::new(vec![vec![button]]));
            ctx.bot.execute(request).await.map(|_| ())
        })
        .on_callback_typed(|ctx, Buy(id, count)| async move {
            ctx.answer_callback(None).await?;
            ctx.edit_text(format!("Товар {id}, количество {count}")).await.map(|_| ())
        })
        .nest(move |ctx| ctx.user_id() == Some(admin), |routes| {
            routes.on_command("stats", |ctx| async move { ctx.reply("Статистика").await.map(|_| ()) })
        })
        .dialogs(Arc::new(MemoryDialogs::default())))
}
# }
```

`Bot::with_limits` действует на все вызовы бота и его клонов, включая ответы роутера и загрузку файлов. Интервал чата применяется к методам отправки и редактирования сообщений. getUpdates лимиты не занимает. Данные кнопки может подделать пользователь, права проверяйте в обработчике. Модуль `text` экранирует HTML и MarkdownV2.

### Webhook для многих ботов

`multibot::WebhookManager` обслуживает `POST /{bot_id}` на одном сервере. Боты добавляются и убираются во время работы, у каждого свой секрет, Router и счётчики. Простаивающие боты не занимают соединений. В polling каждый бот держит слот `max_polls` всё время ожидания, поэтому 10 000 ботов на 1024 слота ждут опроса до пяти минут. [Пример](examples/webhooks.rs) регистрирует ботов и завершает работу после обработки принятых событий.

### Рассылки

Флаг `broadcast` включает рассылки с сохранением результата по каждому получателю.

```rust
# #[cfg(feature = "broadcast")]
async fn mailing(bot: tgbot_rs::Bot, users: &[i64]) -> Result<(), tgbot_rs::Error> {
    use tgbot_rs::{broadcast::{Broadcast, BroadcastStore, MemoryBroadcasts}, methods::SendMessage};
    let store = std::sync::Arc::new(MemoryBroadcasts::default());
    store.add("news-1", users).await?;
    let mailing = Broadcast::new(bot, store, "news-1")?;
    let summary = mailing.run(|chat| SendMessage::new("Новости".into()).chat_id(chat)).await?;
    println!("Доставлено {}, заблокировали {}", summary.sent, summary.blocked);
    Ok(())
}
```

Повторный `run` продолжает с оставшихся. `PostgresBroadcasts` и `RedisBroadcasts` сохраняют прогресс между запусками. `handle()` даёт паузу, продолжение и остановку. Если соединение оборвалось после отправки, результат получает статус Unknown и не повторяется. Сначала проверьте сообщение на своём чате: ошибка разметки одинаково отклонит всех получателей.

### Наблюдаемость

`Client::stats()` возвращает число запросов, ошибок, ответов 429, опросов и суммарную задержку. Флаг `tracing` добавляет события запросов, обновлений и воркеров без токенов и текста сообщений. `Status::lag` показывает возраст последнего события в очереди бота.

## Идентификаторы событий

Для дедупликации, подсчёта и распределения работы между очередями `EventKey::parse(body)` читает идентификатор обновления и выбранные поля одного webhook-события. Структура владеет данными. Её можно сохранить после освобождения JSON. Для дедупликации используйте пару из идентификатора бота и update_id.

| Вариант KeyEvent | Доступные поля |
|---|---|
| Message | chat_id и необязательный user_id отправителя |
| CallbackQuery | user_id и необязательный chat_id исходного сообщения |
| ChatJoinRequest | user_id заявителя и chat_id целевого чата |
| Other, Unknown, Empty | Только update_id во внешнем EventKey |

`KeyBuffer::decode` принимает JSON-ответ getUpdates с массивом до 100 обновлений. Первые четыре ключа помещаются внутри буфера. На пятом он резервирует память для 100 элементов и сохраняет её между вызовами. Для polling создайте буфер один раз и передавайте в `batch_keys`.

```rust
# #[cfg(feature = "polling")]
async fn index_page(
    poller: &mut tgbot_rs::polling::Poller,
    keys: &mut tgbot_rs::KeyBuffer,
    sender: &tokio::sync::mpsc::Sender<tgbot_rs::EventKey>,
) -> Result<usize, tgbot_rs::Error> {
    poller.batch_keys(keys, |key| async move {
        sender.send(key).await
            .map_err(|_| tgbot_rs::Error::Invalid("queue closed"))
    }).await
}
```

Для примера включите `sync` у Tokio. Используйте ограниченную очередь. В примере подтверждается успешная постановка в память. Если нужна гарантия восстановления после перезапуска, до возврата из обработчика сохраните данные в устойчивом хранилище. Обработчик вызывается и для Other, Unknown, Empty. При необходимости сохранить полное событие используйте `batch_raw`, а для чтения текста или данных кнопки — `batch_routed`.

### Аллокатор приложения

Флаг `mimalloc` открывает доступ к типу `tgbot_rs::MiMalloc`. Библиотека сохраняет аллокатор приложения. Для эксперимента добавьте в корень исполняемого файла следующие строки, если глобальный аллокатор ещё не определён.

```rust
# #[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOCATOR: tgbot_rs::MiMalloc = tgbot_rs::MiMalloc;
```

Аллокатор применяется ко всему процессу. Измерьте приложение под характерной нагрузкой. [В отчёте](BENCHMARKS.md) показаны отдельные замеры памяти, скорости HTTP и распределения процессов по ядрам.

## Пакетная обработка

Для одного токена используйте один `Poller`. Метод `batch_routed` последовательно вызывает обработчик для каждого события в одном ответе getUpdates. Строки могут заимствоваться из общего буфера до завершения обработчика, в том числе через await. Сохраните нужные поля в собственных структурах, если они нужны дольше. Весь пакет проверяется до первого вызова.

Для независимых операций ввода-вывода используйте `batch_routed_concurrent`. В примере одновременно ожидаются до восьми операций сохранения. Реализация сохранения передаётся приложением.

```rust
# #[cfg(feature = "polling")]
async fn save_batch(
    poller: &mut tgbot_rs::polling::Poller,
    save: impl AsyncFn(i64, i64) -> Result<(), tgbot_rs::Error>,
) -> Result<usize, tgbot_rs::Error> {
    poller.batch_routed_concurrent(8, async |update| {
        if let tgbot_rs::RoutedEvent::ChatJoinRequest(join) = update.event {
            save(update.update_id, join.from.id).await?;
        }
        Ok(())
    }).await
}
```

Пример подтверждает и пропущенные виды событий. Ограничьте allowed_updates до chat_join_request, если приложение принимает только заявки. Оба метода получают один пакет и возвращают ошибки вызывающему коду. При непрерывной работе обрабатывайте временные ошибки и retry_after между вызовами.

- Допустимое число одновременно обрабатываемых событий от 1 до 100. Обработчики выполняются в одной задаче Tokio. Для вычислений на нескольких ядрах распределяйте независимых ботов между задачами многопоточной среды Tokio.
- Offset продвигается в порядке получения событий до первой ошибки. Telegram получит его при следующем запросе. При отмене или ошибке уже выполненные действия последующих обработчиков могут повториться. Для дедупликации используйте идентификаторы бота и обновления. Для зависимых действий в одном чате выбирайте последовательную обработку.
- Обработка заимствованных данных удерживает буфер ответа до конца пакета. Лимит параллелизма ограничивает число обработчиков. Размер ответа ограничивается отдельно через Client::configured.

### Пулы соединений для нескольких ботов

Начните с одного `Client`. Для настройки прямого Hyper включите feature `hyper`. Метод `with_hyper_pool` создаёт независимый пул для JSON. Аргументы задают число свободных соединений на адрес сервера и срок их хранения. Нулевой лимит отключает повторное использование соединений. Таймаут должен быть положительным. Лимиты активных запросов и частоты отправки задавайте отдельно.

```rust
# #[cfg(feature = "hyper")]
fn group(tokens: &[String]) -> Result<Vec<tgbot_rs::Bot>, tgbot_rs::Error> {
    let root = tgbot_rs::Client::new()?;
    let pools = (0..4)
        .map(|_| root.clone().with_hyper_pool(16, std::time::Duration::from_secs(90)))
        .collect::<Result<Vec<_>, _>>()?;
    tokens.iter().enumerate()
        .map(|(i, token)| pools[i % pools.len()].bot(token))
        .collect()
}
```

Клоны готового клиента разделяют его пул. В примере каждый бот закреплён за одним пулом, планировщик Tokio может переносить задачи между потоками. Четыре пула стоит проверять под своей нагрузкой. [Замеры на одном, двух и четырёх потоках](BENCHMARKS.md) включают также проверку одного общего пула.

## Обработка подписок

Для webhook со смешанным потоком событий `RoutedUpdate` читает сообщение, нажатие кнопки или заявку за один проход. Пример извлекает идентификатор пользователя для последующей проверки подписки.

```rust
use tgbot_rs::{RoutedEvent, RoutedUpdate};

fn user_id(body: &[u8]) -> serde_json::Result<Option<i64>> {
    let update = RoutedUpdate::parse(body)?;
    Ok(match update.event {
        RoutedEvent::Message(m) => m.from.map(|user| user.id),
        RoutedEvent::CallbackQuery(q) => Some(q.from.id),
        RoutedEvent::ChatJoinRequest(j) => Some(j.from.id),
        _ => None,
    })
}
```

Остальные события доступны через `RoutedEvent::Other(UpdateKind)`. Если нужна полная структура сообщения или исходное содержимое нажатия, используйте `UpdateRef`. Быстрые модели содержат только выбранные поля. Некорректные значения этих полей могут привести к ошибке уже во время маршрутизации.

Для одинаковых запросов к одному боту `bind` один раз проверяет параметры, сериализует тело и разбирает URL. Объект заимствует бота и использует его транспорт. Каждый вызов выполняет запрос в Telegram. Соблюдайте лимиты отдельно. Для `LimitedBot` используйте `execute_prepared`.

```rust
use tgbot_rs::{Bot, Error, methods::GetChatMemberCount};

async fn sample(bot: &Bot, chat: i64) -> Result<i64, Error> {
    let count = bot.bind(&GetChatMemberCount::new(chat.into()))?;
    count.execute().await
}
```

## Быстрый разбор событий

В смешанном потоке используйте `UpdateRef`. Он хранит идентификатор и вид события со ссылкой на исходный JSON. Для неизвестного события доступен `UpdateKind::Unknown`. Если в объекте несколько неизвестных полей, сохраняется первое из них. Известное событие имеет приоритет.

```rust
use tgbot_rs::{MessageRef, UpdateKind, UpdateRef};

fn message_chat(body: &[u8]) -> serde_json::Result<Option<i64>> {
    let update = UpdateRef::parse(body)?;
    match update.kind {
        UpdateKind::Message(_) => Ok(update.payload::<MessageRef>()?.map(|m| m.chat.id)),
        _ => Ok(None),
    }
}
```

Для потока одного вида вызовите `serde_json::from_slice::<tgbot_rs::MessageUpdateRef>(body)?`. Аналогично работают `CallbackUpdateRef` для нажатий кнопок и `JoinRequestUpdateRef` для заявок. Эти структуры читают выбранные поля за один проход и требуют соответствующий ключ. Добавьте `serde_json = "1"` в зависимости приложения. Храните входной буфер до конца обработки. Строки с JSON-экранированием могут потребовать выделения памяти.

Для полной модели используйте обычный `Update` или включите feature `simd`. Создайте один `tgbot_rs::simd::SimdDecoder::new(4096)` на обработчик и вызывайте `decoder.decode(&mut body)?`. Декодер изменяет входные байты. Размер при создании служит подсказкой для буфера. Ограничивайте размер тела до вызова.

## Повторные запросы и транспорт

```rust
use tgbot_rs::{Client, Error, Prepared, methods::GetChatMemberCount};

async fn counts(client: &Client, tokens: &[String]) -> Result<(), Error> {
    let request = Prepared::new(&GetChatMemberCount::new(42.into()))?;
    for token in tokens {
        let count = client.bot(token)?.execute_prepared(&request).await?;
        println!("{count}");
    }
    Ok(())
}
```

`Prepared` проверяет параметры и сохраняет JSON один раз. Каждый вызов обращается к API. Для изменяемых параметров создайте новый запрос.

Для прямого HTTP/1.1 добавьте `features = ["hyper"]` к зависимости и вызовите `Client::new()?.with_hyper()?` до создания ботов. Hyper использует отдельный пул для JSON и polling, игнорирует переменные прокси и возвращает сетевые ошибки через `Error::Io`. Multipart и скачивания продолжают использовать reqwest. Оба дополнительных флага можно включить одновременно. Сравнение режимов приведено в [замерах](BENCHMARKS.md).

## Состав библиотеки

Первые четыре возможности включены по умолчанию. Для одного JSON-клиента задайте default-features = false.

| Feature | Возможности |
|---|---|
| files | Multipart, attach://, передача файлов с диска или из памяти, потоковое скачивание |
| polling | Poller с batch, run, offset и паузами при временных ошибках |
| webhook | Маршрут Axum, проверка секрета, лимиты тела и числа одновременных обработчиков |
| limits | Общая политика параллелизма, интервалов для бота и чата и повторов после 429 |
| multibot | Менеджер ботов, файловое хранилище и пакетная очередь |
| broadcast | Рассылки с прогрессом по получателям |
| tracing | События запросов, обновлений и воркеров |
| postgres | Смещения, диалоги, дедупликация и рассылки в PostgreSQL |
| redis | Смещения, диалоги, дедупликация и рассылки в Redis |

Client::with_endpoint принимает HTTPS или локальный HTTP на loopback. Укажите адрес сервера без /bot и токена. По умолчанию соединение ограничено 10 секундами, JSON-запрос 90 секундами, JSON-ответ 16 МиБ. Изменить их можно в Client::configured. Для файлов эти 90 секунд ограничивают ожидание следующей порции данных. При загрузке на сервер прогресс измеряется по чтению тела запроса HTTP-клиентом. Для отдельной настройки используйте `Client::with_file_idle_timeout`. В Poller таймаут HTTP равен таймауту getUpdates плюс 15 секунд.

### Обновления

- [Polling](examples/polling.rs) отвечает на личные текстовые сообщения. Перед запуском отключите webhook у этого бота. Poller::batch передвигает offset после успешного вызова обработчика. Telegram получает новое значение в следующем getUpdates. Poller::run останавливается при ошибке обработчика. Отмена future останавливает цикл. Хранение offset между перезапусками и защита от повторной обработки остаются в приложении.
- Poller::batch_raw и Poller::run_raw передают RawUpdate. В event.json сохраняется исходный объект, включая неизвестные поля. Метод event.view() заимствует вложенные данные. Для подтверждения достаточно корректного update_id и успешного завершения обработчика.
- [Webhook](examples/webhook.rs) слушает POST / на 127.0.0.1:8080. За HTTPS-прокси направьте публичный маршрут на этот адрес. Зарегистрируйте его запросом SetWebhook с тем же secret_token, что и WEBHOOK_SECRET. Обработчик отвечает 200 при успехе, 500 при ошибке, 503 при перегрузке. Регистрация в Telegram не производится автоматически.
- Webhook::raw_router передаёт Bytes после проверки секрета и лимитов. Разобрать только оболочку события можно через serde_json::from_slice::<tgbot_rs::UpdateView>(&body). Вложенные поля заимствуют данные из body. Для хранения исходного события сохраняйте само тело.
- Telegram может повторять доставку. Проверяйте update_id в пределах бота до выполнения необратимых операций. Для длительных задач подтвердите событие после записи в надёжную очередь.

### Файлы

```rust
use tgbot_rs::{Bot, Error, InputFile, Upload, methods::SendDocument};

async fn send(bot: &Bot, chat: i64) -> Result<(), Error> {
    let request = SendDocument::new(InputFile::attach("doc")).chat_id(chat);
    let file = Upload::path("doc", "report.pdf").await?;
    bot.multipart(request, [file]).await?;
    Ok(())
}
```

Для прямой файловой части укажите одинаковые имена поля и вложения, например certificate. В альбомах используйте строки attach://photo1 внутри InputMediaPhoto и часть Upload с именем photo1. Для потока из памяти или другого источника доступен Upload::reader с известной длиной или None. Для существующего file_id или URL передайте строку через .into() и вызовите execute.

Bot::download_file принимает ссылку на types::File из getFile и сверяет заявленный размер с HTTP-заголовком и фактически полученными байтами. При отсутствии file_size применяется только переданный лимит. Для атомарной записи используйте временный файл и переименуйте его после успеха.

Bot::download принимает относительный file_path из getFile, изменяемый AsyncWrite и максимальный размер в байтах. При прерывании возможна частичная запись. Абсолютные локальные пути, которые может возвращать собственный сервер, приложение обрабатывает отдельно.

### Ограничения и ошибки

Bot::execute не повторяет запросы автоматически. Bot::with_limits подключает лимиты ко всем вызовам бота. Для явного выбора чата есть LimitedBot, его конструктор new принимает Policy. Используйте клоны одного LimitedBot для общего расписания. Передайте Some(chat_id) в execute для интервала чата или None для общего интервала. Повтор возможен только для явной ошибки Telegram 429 с retry_after в пределах заданного максимума. Пауза retry_after до суток распространяется на все клоны, даже если лимит повторов исчерпан или превышен max_retry_after. Ошибки транспорта и 5xx при отправке возвращаются приложению. Политика распространяется на JSON-запросы через LimitedBot.

Error::Api содержит code, description, retry_after и migrate_to_chat_id. Не записывайте токены, ссылки-приглашения или необработанные ответы в публичные логи.

## Запуск и проверка

```sh
cargo run --example polling
cargo run --example webhook
cargo run --example invite
```

Polling использует BOT_TOKEN. Webhook использует WEBHOOK_SECRET. [Invite](examples/invite.rs) использует BOT_TOKEN и CHAT_ID, создаёт реальное приглашение и выводит ссылку в терминал.

```sh
./tools/verify
cargo bench --locked --bench json --bench http
```

Для verify нужны Python 3.9+, Rust с rustfmt и clippy. Скрипт проверяет генерацию во временной папке, формат, предупреждения, тесты и сборки с отдельными возможностями. Использован Rust 1.100.1. Если Rust отсутствует, доступны тесты и бенчмарки в Docker с каталогом проекта только для чтения и кешем в томе tgbot-rs-cargo.

```sh
./tools/cargo-docker test --locked
./tools/cargo-docker bench --locked --bench json --bench http
```

## Проверка с Telegram

Запустите `./tools/live` или `./tools/live --hyper` из интерактивного терминала. Скрипт скрывает ввод токена и передаёт его программе через stdin. Если Cargo отсутствует, используется Docker. Не передавайте токен в аргументах команды.

[Сценарий](examples/live.rs) проверяет идентификатор бота, параметры webhook, профиль, команды, меню, права по умолчанию, фоны, подарки и значки тем. Один из значков скачивается без сохранения на диск. Для getMyName проверяются JSON и multipart. Сценарий не вызывает getUpdates, не меняет настройки и не отправляет сообщения. Он выполняется отдельно от tools/verify.

## Обновление API

```sh
python3 tools/schema.py
python3 tools/generate.py
cargo fmt
./tools/verify
```

Первый шаг получает [методы](https://core.telegram.org/bots/api.md), [типы](https://core.telegram.org/bots/api/types.md) и HTML, включая [Rich Messages](https://core.telegram.org/bots/api#rich-messages). Второй шаг читает schema/api.json. Сборка Cargo не запускает генератор. Типы результатов, описанные в документации текстом, требуют сверки в tools/generate.py.

Тесты contracts и types используют синтетические примеры из схемы и проверяют структуру сериализации. Дополнительные тесты проверяют варианты данных, HTTP и поведение клиента на локальном сервере. Проверки с реальной записью включаются отдельно. См. [результаты и команды для повторения](LIVE_TESTS.md).
