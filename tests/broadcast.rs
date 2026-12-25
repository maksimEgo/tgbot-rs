#![cfg(all(feature = "broadcast", feature = "webhook"))]
use axum::{Router as Http, body::Bytes, http::StatusCode};
use std::{
    collections::HashMap,
    io,
    sync::{Arc, Mutex},
    time::Duration,
};
use tgbot_rs::{
    Bot, Client, Error,
    broadcast::{Broadcast, BroadcastStore, MemoryBroadcasts, Outcome, Summary},
    limits::Policy,
    methods::SendMessage,
    storage::StoreFuture,
};
use tokio::time::timeout;

type Calls = Arc<Mutex<HashMap<i64, usize>>>;
const OK: &str =
    r#"{"ok":true,"result":{"message_id":1,"date":1,"chat":{"id":1,"type":"private"}}}"#;

/// The chat ID selects the reply. Chat 429 is flooded once.
async fn server() -> (Bot, Calls) {
    let calls = Calls::default();
    let copy = calls.clone();
    let app = Http::new().fallback(move |body: Bytes| {
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let chat = body["chat_id"].as_i64().unwrap();
        let mut calls = copy.lock().unwrap();
        let n = calls.entry(chat).or_default();
        *n += 1;
        let first = *n == 1;
        let error = |code| format!(r#"{{"ok":false,"error_code":{code},"description":""}}"#);
        let reply = match chat {
            400 | 401 | 403 => (StatusCode::OK, error(chat)),
            429 if first => (StatusCode::OK, error(429)),
            502 => (StatusCode::BAD_GATEWAY, String::new()),
            _ => (StatusCode::OK, OK.to_owned()),
        };
        async { reply }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client =
        Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (client.bot("1:test").unwrap(), calls)
}
fn fast(bot: Bot) -> Bot {
    bot.with_limits(Policy {
        concurrency: 10,
        bot_interval: Duration::ZERO,
        chat_interval: Duration::ZERO,
        retries: 0,
        max_retry_after: Duration::ZERO,
    })
    .unwrap()
}
fn hello(chat: i64) -> SendMessage {
    SendMessage::new("hello".into()).chat_id(chat)
}

#[tokio::test]
async fn records_outcomes_once() {
    let (bot, calls) = server().await;
    let store = Arc::new(MemoryBroadcasts::default());
    let audience: Vec<i64> = (1..=150).chain([400, 403, 429, 502]).collect();
    store.add("news", &audience).await.unwrap();
    let mailing = Broadcast::new(fast(bot), store.clone(), "news").unwrap();
    let expected = Summary {
        pending: 0,
        sent: 151,
        blocked: 1,
        failed: 1,
        unknown: 1,
    };
    let result = timeout(Duration::from_secs(20), mailing.run(hello)).await;
    assert_eq!(result.unwrap().unwrap(), expected);
    assert_eq!(store.blocked("news").await.unwrap(), [403]);
    // Adding the same audience again must not repeat anything.
    store.add("news", &audience).await.unwrap();
    assert_eq!(mailing.run(hello).await.unwrap(), expected);
    for (chat, n) in calls.lock().unwrap().iter() {
        assert_eq!(*n, if *chat == 429 { 2 } else { 1 }, "chat {chat}");
    }
}

#[tokio::test]
async fn pause_stop_and_continue() {
    let (bot, calls) = server().await;
    let store = Arc::new(MemoryBroadcasts::default());
    store.add("news", &[1, 2, 3]).await.unwrap();
    let mailing = Arc::new(Broadcast::new(fast(bot), store, "news").unwrap());
    let handle = mailing.handle();
    handle.pause();
    let copy = mailing.clone();
    let task = tokio::spawn(async move { copy.run(hello).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(calls.lock().unwrap().is_empty() && !task.is_finished());
    handle.stop();
    assert_eq!(task.await.unwrap().unwrap().pending, 3);
    handle.resume();
    assert_eq!(mailing.run(hello).await.unwrap().sent, 3);
}

#[tokio::test]
async fn lost_connection_keeps_recipients_pending() {
    let client = Client::with_endpoint("http://127.0.0.1:1").unwrap();
    let mut clients = vec![client.clone()];
    #[cfg(feature = "hyper")]
    clients.push(client.with_hyper().unwrap());
    for client in clients {
        let store = Arc::new(MemoryBroadcasts::default());
        store.add("news", &[1, 2]).await.unwrap();
        let bot = fast(client.bot("1:test").unwrap());
        let mailing = Broadcast::new(bot, store, "news").unwrap();
        let handle = mailing.handle();
        let (result, ()) = tokio::join!(mailing.run(hello), async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            handle.stop();
        });
        let summary = result.unwrap();
        assert_eq!((summary.pending, summary.unknown), (2, 0));
    }
}

#[tokio::test]
async fn fatal_errors_stop_without_an_outcome() {
    let (bot, _) = server().await;
    let store = Arc::new(MemoryBroadcasts::default());
    store.add("news", &[401]).await.unwrap();
    let mailing = Broadcast::new(fast(bot), store, "news").unwrap();
    let result = mailing.run(hello).await;
    assert!(matches!(result, Err(Error::Api { code: 401, .. })));
    assert_eq!(mailing.summary().await.unwrap().pending, 1);
}

/// Fails to record chat 1 while other requests are in progress.
struct Flaky(MemoryBroadcasts);
impl BroadcastStore for Flaky {
    fn add<'a>(&'a self, name: &'a str, chats: &'a [i64]) -> StoreFuture<'a, ()> {
        self.0.add(name, chats)
    }
    fn pending<'a>(&'a self, name: &'a str, limit: usize) -> StoreFuture<'a, Vec<i64>> {
        self.0.pending(name, limit)
    }
    fn record<'a>(&'a self, name: &'a str, chat: i64, outcome: Outcome) -> StoreFuture<'a, ()> {
        if chat == 1 {
            return Box::pin(async { Err(io::Error::other("down")) });
        }
        self.0.record(name, chat, outcome)
    }
    fn summary<'a>(&'a self, name: &'a str) -> StoreFuture<'a, Summary> {
        self.0.summary(name)
    }
    fn blocked<'a>(&'a self, name: &'a str) -> StoreFuture<'a, Vec<i64>> {
        self.0.blocked(name)
    }
}

#[tokio::test]
async fn storage_failure_does_not_lose_other_outcomes() {
    let (bot, calls) = server().await;
    let store = Arc::new(Flaky(MemoryBroadcasts::default()));
    let audience: Vec<i64> = (1..=100).collect();
    store.add("news", &audience).await.unwrap();
    let mailing = Broadcast::new(fast(bot), store, "news").unwrap();
    assert!(matches!(mailing.run(hello).await, Err(Error::Io(_))));
    let sent = mailing.summary().await.unwrap().sent as usize;
    assert_eq!(sent + 1, calls.lock().unwrap().len());
}
