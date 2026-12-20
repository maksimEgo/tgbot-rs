//! Synthetic local Bot API. Each token receives one update, then empty responses.
use axum::{Router, body::Bytes, routing::post};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tgbot_rs::{
    Client,
    multibot::{Config, MultiBotManager, State},
};
use tokio::time::{sleep, timeout};

fn rss() -> usize {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find(|l| l.starts_with("VmRSS"))
        .and_then(|s| s.split_whitespace().nth(1)?.parse().ok())
        .unwrap_or_default()
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let root = Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap()))
        .unwrap()
        .with_hyper()
        .unwrap();
    let app=Router::new().route("/{bot}/getUpdates",post(|body:Bytes|async move{
        let args:serde_json::Value=serde_json::from_slice(&body).unwrap();
        if args["offset"]==2{
            sleep(Duration::from_millis(250)).await;
            r#"{"ok":true,"result":[]}"#
        }else{
            r#"{"ok":true,"result":[{"update_id":1,"message":{"message_id":1,"date":1,"chat":{"id":7,"type":"private"},"text":"/start"}}]}"#
        }
    }));
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    for count in [100, 1000, 10_000] {
        let config = Config {
            max_polls: 128,
            max_handlers: 64,
            ..Config::default()
        };
        let mut fleet = MultiBotManager::new(root.clone(), config).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let start = Instant::now();
        for id in 1..=count {
            let calls = calls.clone();
            fleet
                .add(&format!("{id}:test"), |bot| {
                    bot.on_command("start", move |_| {
                        calls.fetch_add(1, Ordering::Relaxed);
                        async { Ok(()) }
                    })
                })
                .unwrap();
        }
        let register = start.elapsed();
        let before = Instant::now();
        timeout(Duration::from_secs(60), async {
            while calls.load(Ordering::Relaxed) < count {
                sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
        let first_page = before.elapsed();
        let memory = rss();
        let closing = Instant::now();
        let reports = fleet.shutdown().await;
        let drain = closing.elapsed();
        assert_eq!(reports.len(), count);
        assert_eq!(calls.load(Ordering::Relaxed), count);
        assert!(reports.iter().all(|s| s.offset == Some(2)
            && s.state == State::Stopped
            && s.committed == 1
            && s.retries == 0));
        println!(
            "bots={count} register_us={} first_page_us={} shutdown_us={} rss_kib={memory}",
            register.as_micros(),
            first_page.as_micros(),
            drain.as_micros()
        );
        sleep(Duration::from_millis(300)).await;
    }
    server.abort();
}
