//! Local long polling with prebuilt pages of 100 mixed events.
#[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOC: tgbot_rs::MiMalloc = tgbot_rs::MiMalloc;
use axum::{Router, body::Bytes, routing::post};
use std::{
    hint::black_box,
    sync::Arc,
    time::{Duration, Instant},
};
use tgbot_rs::{Client, methods::GetUpdates, polling::Poller};
const PAGES: usize = 200;
mod support;
use support::page;
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let pages: Arc<Vec<_>> = Arc::new((0..PAGES).map(|i| page(i * 100)).collect());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap()))
        .unwrap()
        .with_hyper()
        .unwrap();
    let bot = client.bot("123:test").unwrap();
    let app = Router::new().route(
        "/bot123:test/getUpdates",
        post(move |body: Bytes| {
            let q: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let response = pages[q["offset"].as_u64().unwrap() as usize / 100].clone();
            async move { response }
        }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let poll = || Poller::new(bot.clone(), GetUpdates::default().limit(100).offset(0)).unwrap();
    poll().batch_routed(async |_| Ok(())).await.unwrap();
    for round in 0..5 {
        for k in 0..4 {
            let mode = ["full", "raw", "routed", "keys"][(k + round) % 4];
            let mut p = poll();
            let mut keys = tgbot_rs::KeyBuffer::default();
            let start = Instant::now();
            for _ in 0..PAGES {
                let count = match mode {
                    "full" => {
                        p.batch(|u| async move {
                            black_box(u);
                            Ok(())
                        })
                        .await
                    }
                    "keys" => {
                        p.batch_keys(&mut keys, |key| async move {
                            black_box(key);
                            Ok(())
                        })
                        .await
                    }
                    "raw" => {
                        p.batch_raw(|u| async move {
                            black_box(u);
                            Ok(())
                        })
                        .await
                    }
                    _ => {
                        p.batch_routed(async |u| {
                            black_box(u);
                            Ok(())
                        })
                        .await
                    }
                }
                .unwrap();
                assert_eq!(count, 100);
            }
            assert_eq!(p.offset(), Some((PAGES * 100) as i64));
            println!(
                "mode={mode} events/s={:.0}",
                (PAGES * 100) as f64 / start.elapsed().as_secs_f64()
            );
        }
    }
    for concurrency in [1, 8, 32] {
        let mut p = poll();
        let start = Instant::now();
        p.batch_routed_concurrent(concurrency, async |_| {
            tokio::time::sleep(Duration::from_millis(5)).await;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(p.offset(), Some(100));
        println!(
            "5ms timer concurrency={concurrency} page_ms={}",
            start.elapsed().as_millis()
        );
    }
}
