# Changelog

## 0.10.0

### Reliability

- One update that does not match the typed model no longer stops a bot. It is skipped
  and acknowledged by default. Use `on_decode_error` on `Router`, `Poller` or `Webhook`
  to inspect the original JSON or to stop.
- Stop a single bot with `Router::run_until`. It finishes the received page and confirms
  the offset to Telegram.
- Skip repeated deliveries with `Router::deduplicate` (memory, PostgreSQL, Redis).
- Document polling delays when a fleet has more bots than `max_polls`.

### API

- Implement `Debug` and `Clone` for all types and methods. Credentials are redacted.
- Include Telegram's descriptions of types, methods and fields in rustdoc.
- Apply limits to every call of a bot with `Bot::with_limits`, including router replies
  and uploads. `LimitedBot` keeps its API.
- Add conversations: `Router::dialogs`, `on_state` and `Context::set_state`.
- Add typed buttons (`CallbackData`), nested routes (`Router::nest`), inline query and
  payment handlers, `Context::edit_text` and escaping helpers in `text`.

### Operations

- Serve many bots from one HTTP endpoint with `multibot::WebhookManager`.
- Send resumable mailings with the `broadcast` feature (memory, PostgreSQL, Redis).
- Count requests with `Client::stats`. Emit events with the `tracing` feature.
  Report queue age in `Status::lag`.

### Migration

- Malformed updates are now skipped. Restore the previous behavior with
  `.on_decode_error(|_, err| async { Err(err) })`.
- Applications constructing `multibot::Status` must initialize `undecodable` and `lag`.
- Tokens whose numeric prefix does not fit in `i64` are rejected with `Error::Token`.
- A failed Hyper connection attempt now has `ErrorKind::NotConnected`.
- `postgres` and `redis` also enable `broadcast` and `limits`.

## 0.9.1

- Generated tagged enums accept unrecognized tags as `Unknown`. Update exhaustive
  matches. This variant cannot be serialized because it drops the original fields.
- Add `Router::on_error` and keep polling examples running after failed replies.
  Preserve topic and business connection IDs in `Context::reply`.
- Save each advance of the successful update prefix in multibot. This can increase
  storage writes to one per update.
- Keep webhook handlers running after disconnects. Apply a configurable idle
  timeout to file transfers.
- Share flood waits after the final retry and back off when polling receives
  HTTP or Telegram 429 without a retry interval.

## 0.9.0

### Offset storage and replay handling

- Batch reads and writes across bots using a bounded queue. Configure the batch size,
  queue capacity and collection delay.
- Add optional PostgreSQL and Redis adapters alongside file storage.
- Skip repeated updates in polling pages. Keep up to 100 successful, uncommitted
  updates per bot across worker restarts in the same manager.
- Report skipped updates through `Status.duplicates`. Applications constructing
  `Status` directly must initialize this new field.

### Included in the first GitHub release

- Generate 194 methods and 426 types from the bundled Telegram Bot API 10.5 snapshot.
- Send typed requests, stream files, receive updates by polling or Axum webhooks
  and route commands and callbacks.
- Manage multiple bots with shared HTTP pools, concurrency limits, retry policies
  for transient polling failures and a common shutdown deadline.

See the [quick start](README.md#quick-start), [examples](examples) and
[benchmark methodology](BENCHMARKS.md). The [development log](PLAN.md)
covers earlier local versions.
