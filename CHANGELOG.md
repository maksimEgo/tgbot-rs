# Changelog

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
