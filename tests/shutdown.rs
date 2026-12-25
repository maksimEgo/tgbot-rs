#![cfg(all(feature = "router", feature = "polling", feature = "webhook"))]
use axum::{Router as Http, body::Bytes};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tgbot_rs::{Bot, Client, Error, methods::GetUpdates, polling::Poller};
use tokio::{sync::Notify, time::timeout};

type Log = Arc<Mutex<Vec<serde_json::Value>>>;

/// One page with updates 1 and 2, then silent long polls. Records every request.
async fn server() -> (Bot, Log) {
    let log = Log::default();
    let copy = log.clone();
    let app = Http::new().fallback(move |body: Bytes| {
        let query: serde_json::Value = serde_json::from_slice(&body).unwrap();
        copy.lock().unwrap().push(query.clone());
        async move {
            if query["offset"].is_null() {
                return r#"{"ok":true,"result":[{"update_id":1},{"update_id":2}]}"#;
            }
            if query["timeout"] != 0 {
                std::future::pending::<()>().await;
            }
            r#"{"ok":true,"result":[]}"#
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client =
        Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (client.bot("1:test").unwrap(), log)
}

#[tokio::test]
async fn finishes_the_page_and_confirms() {
    let (bot, log) = server().await;
    let stop = Arc::new(Notify::new());
    let seen = Arc::new(Mutex::new(vec![]));
    let (signal, copy) = (stop.clone(), seen.clone());
    let router = bot.router().fallback(move |ctx| {
        // Request shutdown while the page is being handled.
        signal.notify_one();
        let seen = copy.clone();
        async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            seen.lock().unwrap().push(ctx.update.update_id);
            Ok(())
        }
    });
    let run = router.run_until(GetUpdates::default(), async move { stop.notified().await });
    timeout(Duration::from_secs(5), run).await.unwrap().unwrap();
    seen.lock().unwrap().sort_unstable();
    assert_eq!(*seen.lock().unwrap(), [1, 2]);
    let log = log.lock().unwrap();
    assert_eq!(log.len(), 2);
    assert_eq!(
        (&log[1]["offset"], &log[1]["timeout"]),
        (&3.into(), &0.into())
    );
}

#[tokio::test]
async fn interrupts_an_idle_poll() {
    let (bot, log) = server().await;
    let mut poller = Poller::new(bot, GetUpdates::default().offset(9)).unwrap();
    let stop = tokio::time::sleep(Duration::from_millis(50));
    let run = poller.run_until(|_| async { Err(Error::InvalidResponse) }, stop);
    timeout(Duration::from_secs(5), run).await.unwrap().unwrap();
    assert_eq!(log.lock().unwrap().last().unwrap()["offset"], 9);
}
