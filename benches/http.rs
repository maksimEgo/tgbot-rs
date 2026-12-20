//! Local HTTP only. No Telegram tokens, DNS, TLS or external traffic.
#[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOC: tgbot_rs::MiMalloc = tgbot_rs::MiMalloc;
use axum::{Router, body::Bytes, routing::post};
use std::{sync::Arc, time::Instant};
use tgbot_rs::{Client, methods::GetChatMemberCount};
use tokio::task::JoinSet;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client =
        Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    #[cfg(feature = "hyper")]
    let client = if std::env::var_os("TG_BENCH_HYPER").is_some() {
        println!("Hyper JSON");
        client.with_hyper().unwrap()
    } else {
        client
    };
    let app = Router::new().route(
        "/{bot}/getChatMemberCount",
        post(|_: Bytes| async { r#"{"ok":true,"result":100}"# }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    const WORKERS: usize = 32;
    const N: usize = 32000;
    for n in [1, 100, 1000, 10000] {
        let bots = Arc::new(
            (1..=n)
                .map(|i| client.bot(&format!("{i}:test")).unwrap())
                .collect::<Vec<_>>(),
        );
        for _ in 0..100 {
            bots[0]
                .execute(GetChatMemberCount::new(42.into()))
                .await
                .unwrap();
        }
        let mut workers = JoinSet::new();
        let start = Instant::now();
        for worker in 0..WORKERS {
            let bots = bots.clone();
            workers.spawn(async move {
                let mut times = Vec::with_capacity(N / WORKERS);
                for i in (worker..N).step_by(WORKERS) {
                    let now = Instant::now();
                    let result = bots[i % n]
                        .execute(GetChatMemberCount::new(42.into()))
                        .await
                        .unwrap();
                    assert_eq!(result, 100);
                    times.push(now.elapsed().as_micros());
                }
                times
            });
        }
        let mut times = Vec::with_capacity(N);
        while let Some(result) = workers.join_next().await {
            times.extend(result.unwrap());
        }
        let rps = N as f64 / start.elapsed().as_secs_f64();
        times.sort_unstable();
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let rss = status
            .lines()
            .find(|l| l.starts_with("VmRSS"))
            .unwrap_or("");
        println!(
            "{n} bots: {rps:.0} req/s, p50/p95/p99 us = {}/{}/{} {rss}",
            times[N / 2],
            times[N * 95 / 100],
            times[N * 99 / 100]
        );
    }
}
