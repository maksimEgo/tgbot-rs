#![cfg(feature = "webhook")]
use axum::{Router as Http, http::StatusCode, routing::post};
use std::time::Duration;
use tgbot_rs::{Client, methods::GetUpdates};

#[tokio::test]
async fn counts_requests_without_mixing_polls() {
    let app = Http::new()
        .route(
            "/bot1:test/getMe",
            post(|| async {
                tokio::time::sleep(Duration::from_millis(20)).await;
                r#"{"ok":true,"result":{"id":1,"is_bot":true,"first_name":"a"}}"#
            }),
        )
        .route(
            "/bot2:test/getMe",
            post(|| async { (StatusCode::TOO_MANY_REQUESTS, r#"{"ok":false}"#) }),
        )
        .route(
            "/bot1:test/getUpdates",
            post(|| async { r#"{"ok":true,"result":[]}"# }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client =
        Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let bot = client.bot("1:test").unwrap();
    assert_eq!(bot.id(), 1);
    let _ = bot.get_me().await;
    let _ = bot.execute(GetUpdates::default()).await;
    assert!(client.bot("2:test").unwrap().get_me().await.is_err());
    // A cancelled call must not stay in flight.
    let _ = tokio::time::timeout(Duration::from_millis(1), bot.get_me()).await;
    let stats = client.stats();
    assert_eq!((stats.requests, stats.polls), (2, 1));
    assert_eq!((stats.failures, stats.floods), (1, 1));
    assert_eq!(stats.in_flight, 0);
    assert!(stats.latency >= Duration::from_millis(20));
}

#[cfg(feature = "tracing")]
mod trace {
    use std::{
        fmt::{Debug, Write},
        sync::{Arc, Mutex},
    };
    use tracing::{
        Event, Metadata, Subscriber,
        field::{Field, Visit},
        span,
    };

    struct Sink(Arc<Mutex<String>>);
    struct Line<'a>(&'a mut String);
    impl Visit for Line<'_> {
        fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
            write!(self.0, "{}={value:?} ", field.name()).unwrap();
        }
    }
    impl Subscriber for Sink {
        fn enabled(&self, meta: &Metadata<'_>) -> bool {
            meta.target() == "tgbot_rs"
        }
        fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
            span::Id::from_u64(1)
        }
        fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
        fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
        fn event(&self, event: &Event<'_>) {
            event.record(&mut Line(&mut self.0.lock().unwrap()));
        }
        fn enter(&self, _: &span::Id) {}
        fn exit(&self, _: &span::Id) {}
    }

    #[tokio::test]
    async fn events_do_not_leak_tokens() {
        let log = Arc::new(Mutex::new(String::new()));
        let _guard = tracing::subscriber::set_default(Sink(log.clone()));
        let client = tgbot_rs::Client::with_endpoint("http://127.0.0.1:1").unwrap();
        let bot = client.bot("77:hunter2").unwrap();
        assert!(bot.get_me().await.is_err());
        let log = log.lock().unwrap();
        assert!(log.contains("bot_id=77") && log.contains("getMe"), "{log}");
        assert!(!log.contains("hunter2"));
    }
}
