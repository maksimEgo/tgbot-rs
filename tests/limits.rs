#![cfg(all(
    feature = "router",
    feature = "polling",
    feature = "limits",
    feature = "files",
    feature = "webhook"
))]
//! Limits attached to a Bot cover router replies, uploads and prepared calls.
use axum::{Router as Http, extract::Path, routing::post};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tgbot_rs::{
    Bot, Client, Error, InputFile, Prepared, Upload, limits::Policy, methods::*, polling::Poller,
};

type Calls = Arc<Mutex<Vec<(String, Instant)>>>;
const MESSAGE: &str =
    r#"{"ok":true,"result":{"message_id":1,"date":1,"chat":{"id":7,"type":"private"}}}"#;
const FLOOD: &str = r#"{"ok":false,"error_code":429,"parameters":{"retry_after":1}}"#;

async fn server(first: &'static str, policy: Policy) -> (Bot, Calls) {
    let calls = Calls::default();
    let copy = calls.clone();
    let app = Http::new().route(
        "/{bot}/{method}",
        post(
            move |Path((_, method)): Path<(String, String)>, _: axum::body::Bytes| {
                let mut calls = copy.lock().unwrap();
                calls.push((method.clone(), Instant::now()));
                let n = calls.len();
                async move {
                    if method == "getUpdates" {
                        r#"{"ok":true,"result":[]}"#
                    } else if n == 1 {
                        first
                    } else {
                        MESSAGE
                    }
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client =
        Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let bot = client.bot("1:test").unwrap().with_limits(policy).unwrap();
    (bot, calls)
}
fn policy() -> Policy {
    Policy {
        concurrency: 4,
        bot_interval: Duration::ZERO,
        chat_interval: Duration::ZERO,
        retries: 1,
        max_retry_after: Duration::from_secs(5),
    }
}
fn gap(calls: &Calls) -> Duration {
    let calls = calls.lock().unwrap();
    calls[1].1 - calls[0].1
}

#[tokio::test]
async fn router_reply_waits_and_retries() {
    let (bot, calls) = server(FLOOD, policy()).await;
    let router = bot.on_command(
        "start",
        |ctx| async move { ctx.reply("hi").await.map(|_| ()) },
    );
    let update = serde_json::from_str(
        r#"{"update_id":1,"message":{"message_id":1,"date":1,"chat":{"id":7,"type":"private"},"text":"/start"}}"#,
    );
    router.dispatch(update.unwrap()).await.unwrap();
    assert_eq!(calls.lock().unwrap().len(), 2);
    assert!(gap(&calls) >= Duration::from_secs(1));
}

#[tokio::test]
async fn upload_flood_delays_other_calls() {
    let (bot, calls) = server(FLOOD, policy()).await;
    let upload = Upload::bytes("doc", "a.txt", b"a".to_vec());
    let request = SendDocument::new(InputFile::attach("doc")).chat_id(7);
    let result = bot.multipart(request, [upload]).await;
    assert!(matches!(result, Err(Error::Api { code: 429, .. })));
    bot.clone().send_message(8, "later").await.unwrap();
    assert!(gap(&calls) >= Duration::from_secs(1));
}

#[tokio::test]
async fn spaces_messages_per_chat_only() {
    let interval = Duration::from_millis(300);
    let limits = Policy {
        chat_interval: interval,
        ..policy()
    };
    let (bot, calls) = server(MESSAGE, limits).await;
    let prepared = Prepared::new(&SendMessage::new("a".into()).chat_id(7)).unwrap();
    bot.execute_prepared(&prepared).await.unwrap();
    bot.bind(&SendMessage::new("b".into()).chat_id(7))
        .unwrap()
        .execute()
        .await
        .unwrap();
    assert!(gap(&calls) >= interval);

    let (bot, _) = server(MESSAGE, limits).await;
    let start = Instant::now();
    bot.send_message(1, "a").await.unwrap();
    bot.send_message(2, "b").await.unwrap();
    // Not a message, so the chat interval does not apply.
    let _ = bot
        .execute(SendChatAction::new(2.into(), "typing".into()))
        .await;
    assert!(start.elapsed() < interval);
}

#[tokio::test]
async fn polling_does_not_take_a_slot() {
    let limits = Policy {
        bot_interval: Duration::from_secs(60),
        ..policy()
    };
    let (bot, _) = server(MESSAGE, limits).await;
    bot.send_message(1, "a").await.unwrap();
    let mut poller = Poller::new(bot, GetUpdates::default()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), poller.batch(|_| async { Ok(()) }))
        .await
        .unwrap()
        .unwrap();
}
