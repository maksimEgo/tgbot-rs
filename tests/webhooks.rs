#![cfg(all(feature = "multibot", feature = "webhook"))]
use axum::{Router as Http, body::Bytes, http::Uri};
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tgbot_rs::{
    Bot, Client, Error,
    multibot::{WebhookConfig, WebhookManager},
};
use tokio::sync::Notify;

async fn serve(app: Http) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    base
}
fn manager(config: WebhookConfig) -> WebhookManager {
    let client = Client::with_endpoint("http://127.0.0.1:1").unwrap();
    WebhookManager::new(client, config).unwrap()
}
async fn send(base: &str, id: &str, secret: &str, body: &str) -> u16 {
    reqwest::Client::new()
        .post(format!("{base}/{id}"))
        .header("X-Telegram-Bot-Api-Secret-Token", secret)
        .body(body.to_owned())
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test]
async fn routes_by_bot_and_registers_at_runtime() {
    let hub = manager(WebhookConfig {
        max_body: 200,
        ..Default::default()
    });
    let base = serve(hub.router()).await;
    assert_eq!(send(&base, "1", "one", "{}").await, 401);
    hub.add("1:test", "one", Bot::router).unwrap();
    hub.add("2:test", "two", |bot| {
        bot.router().fallback(|ctx| async move {
            if ctx.update.update_id == 9 {
                panic!("expected by the test");
            }
            Err(Error::InvalidResponse)
        })
    })
    .unwrap();
    let dated =
        r#"{"update_id":1,"message":{"message_id":1,"date":1,"chat":{"id":1,"type":"private"}}}"#;
    let long = "x".repeat(201);
    for (id, secret, body, expected) in [
        ("1", "one", dated, 200),
        ("1", "two", dated, 401),
        ("2", "one", dated, 401),
        ("3", "one", dated, 401),
        ("x", "one", dated, 401),
        ("1", "one", "{}", 400),
        ("1", "one", long.as_str(), 413),
        ("1", "one", r#"{"update_id":2,"message":{}}"#, 200),
        ("2", "two", dated, 500),
        ("2", "two", r#"{"update_id":9}"#, 500),
    ] {
        assert_eq!(send(&base, id, secret, body).await, expected, "{id} {body}");
    }
    let one = hub.status(1).unwrap();
    assert_eq!((one.handled, one.failed, one.undecodable), (2, 0, 1));
    assert!(one.lag.unwrap() > Duration::from_secs(1_000_000));
    let two = hub.status(2).unwrap();
    assert_eq!((two.handled, two.failed, two.in_flight), (0, 2, 0));
    assert_eq!(hub.statuses().len(), 2);
    assert_eq!(hub.remove(1).unwrap().handled, 2);
    assert_eq!(send(&base, "1", "one", dated).await, 401);
}

#[test]
fn rejects_invalid_registrations() {
    let hub = manager(WebhookConfig {
        max_bots: 1,
        ..Default::default()
    });
    assert!(hub.add("bad", "one", Bot::router).is_err());
    assert!(hub.add("1:test", "not valid", Bot::router).is_err());
    let other = Bot::new("5:test").unwrap();
    assert!(hub.add("1:test", "one", |_| other.router()).is_err());
    hub.add("1:test", "one", Bot::router).unwrap();
    assert!(hub.add("1:test", "one", Bot::router).is_err());
    assert!(hub.add("2:test", "one", Bot::router).is_err());
    let client = Client::new().unwrap();
    let config = WebhookConfig {
        max_handlers: 0,
        ..Default::default()
    };
    assert!(WebhookManager::new(client, config).is_err());
}

#[tokio::test]
async fn busy_bot_leaves_room_and_shutdown_drains() {
    let hub = manager(WebhookConfig {
        max_handlers: 2,
        max_per_bot: 1,
        ..Default::default()
    });
    let (entered, release) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let (a, b) = (entered.clone(), release.clone());
    hub.add("1:test", "one", move |bot| {
        bot.router().fallback(move |_| {
            let (a, b) = (a.clone(), b.clone());
            async move {
                a.notify_one();
                b.notified().await;
                Ok(())
            }
        })
    })
    .unwrap();
    hub.add("2:test", "two", Bot::router).unwrap();
    let base = serve(hub.router()).await;
    let url = base.clone();
    let slow = tokio::spawn(async move { send(&url, "1", "one", r#"{"update_id":1}"#).await });
    entered.notified().await;
    assert_eq!(send(&base, "1", "one", r#"{"update_id":2}"#).await, 503);
    assert_eq!(send(&base, "2", "two", r#"{"update_id":1}"#).await, 200);
    let status = hub.status(1).unwrap();
    assert_eq!((status.rejected, status.in_flight), (1, 1));

    let closing = hub.clone();
    let closing = tokio::spawn(async move { closing.shutdown().await });
    while send(&base, "2", "two", r#"{"update_id":2}"#).await != 503 {
        tokio::task::yield_now().await;
    }
    assert!(!closing.is_finished());
    release.notify_one();
    assert!(closing.await.unwrap());
    assert_eq!(slow.await.unwrap(), 200);
    assert!(hub.add("3:test", "x", Bot::router).is_err());
}

#[tokio::test]
async fn shutdown_reports_stuck_handlers() {
    let hub = manager(WebhookConfig {
        drain_timeout: Duration::from_millis(50),
        ..Default::default()
    });
    let entered = Arc::new(Notify::new());
    let signal = entered.clone();
    hub.add("1:test", "one", move |bot| {
        bot.router().fallback(move |_| {
            signal.notify_one();
            std::future::pending()
        })
    })
    .unwrap();
    let base = serve(hub.router()).await;
    tokio::spawn(async move { send(&base, "1", "one", r#"{"update_id":1}"#).await });
    entered.notified().await;
    assert!(!hub.shutdown().await);
}

#[tokio::test]
async fn connects_with_the_registered_secret() {
    let calls = Arc::new(Mutex::new(Vec::<(String, Value)>::new()));
    let copy = calls.clone();
    let api = Http::new().fallback(move |uri: Uri, body: Bytes| {
        let body = serde_json::from_slice(&body).unwrap();
        copy.lock().unwrap().push((uri.path().into(), body));
        async { r#"{"ok":true,"result":true}"# }
    });
    let client = Client::with_endpoint(&serve(api).await).unwrap();
    let hub = WebhookManager::new(client, WebhookConfig::default()).unwrap();
    let id = hub.add("1:test", "one", Bot::router).unwrap();
    hub.connect(id, "https://example.com/tg/", |r| r.max_connections(5))
        .await
        .unwrap();
    hub.disconnect(id).await.unwrap();
    assert!(hub.connect(2, "https://example.com", |r| r).await.is_err());
    let set = json!({"url":"https://example.com/tg/1","max_connections":5,"secret_token":"one"});
    assert_eq!(
        *calls.lock().unwrap(),
        [
            ("/bot1:test/setWebhook".to_owned(), set),
            ("/bot1:test/deleteWebhook".to_owned(), json!({}))
        ]
    );
}
