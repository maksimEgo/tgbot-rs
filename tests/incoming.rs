#![cfg(all(feature = "multibot", feature = "webhook"))]
//! An update that does not match the typed model must not block its neighbours.
use axum::{Router as Http, body::Bytes, http::StatusCode};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tgbot_rs::{
    Bot, Client, Error,
    methods::GetUpdates,
    multibot::{Config, MultiBotManager},
    polling::Poller,
    webhook::Webhook,
};

// Update 1 lacks the required message date.
const BAD: &str = r#"{"update_id":1,"message":{"message_id":1,"chat":{"id":1,"type":"private"}}}"#;
const GOOD: &str = r#"{"update_id":2,"message":{"message_id":2,"date":1,"chat":{"id":2,"type":"private"},"text":"b"}}"#;

type Seen = Arc<Mutex<Vec<i64>>>;

async fn serve(app: Http) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    base
}
async fn client() -> Client {
    let app = Http::new().fallback(|body: Bytes| async move {
        let query: serde_json::Value = serde_json::from_slice(&body).unwrap();
        if query["offset"] == 3 {
            std::future::pending::<()>().await;
        }
        format!(r#"{{"ok":true,"result":[{BAD},{GOOD}]}}"#)
    });
    Client::with_endpoint(&serve(app).await).unwrap()
}
fn record(seen: &Seen, id: i64) {
    seen.lock().unwrap().push(id);
}

#[tokio::test]
async fn polling_skips_by_default() {
    let bot = client().await.bot("1:test").unwrap();
    let seen = Seen::default();
    let copy = seen.clone();
    let router = bot.clone().router().on_message(move |ctx| {
        record(&copy, ctx.update.update_id);
        async { Ok(()) }
    });
    let mut poller = Poller::new(bot, GetUpdates::default()).unwrap();
    assert_eq!(poller.batch_router(&router).await.unwrap(), 2);
    assert_eq!(poller.offset(), Some(3));
    assert_eq!(*seen.lock().unwrap(), [2]);
}

#[tokio::test]
async fn typed_batch_reports_and_can_stop() {
    let bot = client().await.bot("1:test").unwrap();
    let seen = Seen::default();
    let copy = seen.clone();
    let mut poller = Poller::new(bot.clone(), GetUpdates::default())
        .unwrap()
        .on_decode_error(move |raw, err| {
            assert!(matches!(err, Error::Json(_)));
            assert!(raw.json.get().contains("message_id"));
            record(&copy, raw.update_id);
            async { Ok(()) }
        });
    assert_eq!(poller.batch(|_| async { Ok(()) }).await.unwrap(), 2);
    assert_eq!(*seen.lock().unwrap(), [1]);

    let mut poller = Poller::new(bot, GetUpdates::default())
        .unwrap()
        .on_decode_error(|_, err| async { Err(err) });
    let result = poller
        .batch(|_| async { panic!("stopped before the next update") })
        .await;
    assert!(matches!(result, Err(Error::Json(_))));
    assert_eq!(poller.offset(), None);
}

#[tokio::test]
async fn fleet_keeps_running_and_counts() {
    let mut fleet = MultiBotManager::new(client().await, Config::default()).unwrap();
    let id = fleet.add("1:test", Bot::router).unwrap();
    let mut monitor = fleet.monitor(id).unwrap();
    let status = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let status = monitor.snapshot();
            if status.offset == Some(3) {
                return status;
            }
            monitor.changed().await.unwrap();
        }
    })
    .await
    .unwrap();
    assert_eq!((status.committed, status.undecodable), (2, 1));
    fleet.shutdown().await;
}

async fn post(base: &str, body: &'static str) -> StatusCode {
    reqwest::Client::new()
        .post(base)
        .header("X-Telegram-Bot-Api-Secret-Token", "secret")
        .body(body)
        .send()
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn webhook_acknowledges_or_requests_redelivery() {
    let hook = || Webhook::new("secret", 1024, 4).unwrap();
    let plain = serve(hook().router(|_| async { Err(Error::InvalidResponse) })).await;
    assert_eq!(post(&plain, BAD).await, 200);
    assert_eq!(post(&plain, GOOD).await, 500);
    assert_eq!(post(&plain, "{}").await, 400);
    let strict = hook().on_decode_error(|_, err| async { Err(err) });
    let strict = serve(strict.router(|_| async { Ok(()) })).await;
    assert_eq!(post(&strict, BAD).await, 500);
    let router = Bot::new("1:test")
        .unwrap()
        .router()
        .on_decode_error(
            |raw, err| async move { if raw.update_id == 1 { Err(err) } else { Ok(()) } },
        );
    let routed = serve(router.webhook(hook())).await;
    assert_eq!(post(&routed, BAD).await, 500);
    assert_eq!(post(&routed, GOOD).await, 200);
}
