# tgbot-rs

[![CI](https://github.com/maksimEgo/tgbot-rs/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/maksimEgo/tgbot-rs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)

An asynchronous Rust client for the [Telegram Bot API](https://core.telegram.org/bots/api).
The bundled Bot API 10.5 snapshot generates 194 typed methods and 426 types.
Use one bot for a command handler or share an HTTP connection pool across multiple bots.

**Rust 2024** · [**0.9.1**](CHANGELOG.md) · [Руководство на русском](README.ru.md) · [Benchmarks](BENCHMARKS.md)

## Quick start

Add these dependencies to your application's `Cargo.toml` to use the tagged version.

```toml
[dependencies]
tgbot-rs = { git = "https://github.com/maksimEgo/tgbot-rs.git", tag = "v0.9.1" }
tokio = { version = "1", features = ["macros", "rt"] }
```

For a local checkout, replace the Git dependency with `tgbot-rs = { path = "../tgbot-rs" }`.
Set `BOT_TOKEN` in your environment. This example retrieves the bot's profile.

```rust,no_run
use tgbot_rs::Bot;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bot = Bot::new(&std::env::var("BOT_TOKEN")?)?;
    let profile = bot.get_me().await?;
    println!("{} ({})", profile.first_name, profile.id);
    Ok(())
}
```

## Receive updates

Enable `features = ["router"]` on the tgbot-rs dependency to handle commands.
Run one polling loop per token and disable any existing webhook first.

```rust,no_run
# #[cfg(all(feature = "router", feature = "polling"))]
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tgbot_rs::Bot::new(&std::env::var("BOT_TOKEN")?)?
        .on_command("start", |ctx| async move {
            if let Err(err) = ctx.reply("Welcome!").await {
                eprintln!("Reply failed for update {}: {err}", ctx.update.update_id);
            }
            Ok(())
        })
        .run()
        .await?;
    Ok(())
}
# #[cfg(not(all(feature = "router", feature = "polling")))]
# fn main() {}
```

This example acknowledges failed replies after logging them.
`Router::on_error(|update_id, error| async move { ... })` can apply that policy to
all routes and middleware. Return `Ok(())` to acknowledge or `Err(error)` to propagate
the failure. By default, an unhandled error stops polling or returns HTTP 500.
`ctx.reply()` preserves topic and business connection IDs from the source message.

See the [polling example](examples/polling.rs), [Axum webhook](examples/webhook.rs)
and [subscription bot](examples/subscription/main.rs).

## Features

The default features are `files`, `polling`, `webhook` and `limits`.
Set `default-features = false` for the core JSON client.

| Optional feature | Use |
| --- | --- |
| `router` | Route commands, callbacks and other updates through filters and middleware |
| `multibot` | Register, stop and restart polling bots with shared concurrency limits |
| `postgres`, `redis` | Batch offset reads and writes for multiple bots |
| `hyper` | Use the optional HTTP/1.1 transport for JSON requests |
| `simd`, `mimalloc` | Evaluate optional JSON parsing and allocator choices for your workload |

The [multi-bot example](examples/multibot.rs) reads tokens from environment variables.
Set `TG_OFFSET_DIR` to persist offsets locally. The manager skips duplicate updates
within a page and tracks successful handlers during a worker restart. It saves each
advance of the contiguous successful prefix before continuing delivery. A process crash
between a side effect and its saved offset can still cause a replay. Use an idempotency
key such as `(bot_id, update_id)` for external operations.

## Delivery and timeouts

- Generated tagged enums accept new Telegram tags as `Unknown`. Include this case in
  exhaustive matches. The variant discards its payload and cannot be serialized.
  Use raw delivery to retain the original JSON.
- A webhook task keeps its concurrency slot and runs to completion after a disconnect
  while the runtime is active. Telegram may redeliver the update.
- Polling backs off on 429 without `retry_after`. A valid wait also delays subsequent
  calls through shared `LimitedBot` clones even when the failing request has no retries left.
- JSON requests have a total timeout. File transfers use that duration (90 seconds
  by default) as an idle timeout. Set it independently with `Client::with_file_idle_timeout`.
  Upload progress is measured when the HTTP client consumes body frames.

## Development

Use Rust with rustfmt and Clippy, Python 3 and a POSIX shell. Run `./tools/verify`
to check generated sources, formatting, lint, tests and feature combinations.
The standard checks require no Telegram token. The [database tests](tests/databases.rs)
use disposable services and run separately. See [benchmark conditions](BENCHMARKS.md)
and [live test coverage](LIVE_TESTS.md) for the scope of the measurements.

## License

[MIT](./LICENSE)
