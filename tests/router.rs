#![cfg(feature = "router")]
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tgbot_rs::{Bot, Error, router::Context, types::Update};

fn bot() -> Bot {
    Bot::new("42:test").unwrap()
}
fn update(v: Value) -> Update {
    serde_json::from_value(v).unwrap()
}
fn msg(id: i64, chat: i64, text: &str) -> Value {
    json!({"update_id":id,"message":{"message_id":1,"chat":{"id":chat,"type":"private"},"date":1,"text":text,"from":{"id":7,"is_bot":false,"first_name":"Ann"}}})
}
fn callback(id: i64, data: &str) -> Value {
    json!({"update_id":id,"callback_query":{"id":"query","chat_instance":"room","from":{"id":7,"first_name":"Ann","is_bot":false},"message":{"message_id":2,"date":0,"chat":{"id":11,"type":"private"}},"data":data}})
}
fn join(id: i64) -> Value {
    json!({"update_id":id,"chat_join_request":{"chat":{"id":11,"type":"channel"},"from":{"id":7,"first_name":"Ann","is_bot":false},"user_chat_id":77,"date":1}})
}
async fn reject(_: Context) -> Result<(), Error> {
    Err(Error::InvalidResponse)
}

#[tokio::test]
async fn commands_and_arguments() {
    let router = bot()
        .on_command("/start", |ctx| async move {
            assert_eq!(ctx.command().unwrap().args, "one  два");
            assert_eq!(ctx.chat_id(), Some(11));
            assert_eq!(ctx.user_id(), Some(7));
            Ok(())
        })
        .username("@ExampleBot")
        .on_message(reject);
    for text in ["/start one  два", "/START@EXAMPLEBOT\n  one  два"] {
        router.dispatch(update(msg(1, 11, text))).await.unwrap();
    }
    for text in [
        "/start@another",
        "/start@",
        " /start",
        "/start!",
        "/startx",
        "/",
        "//start",
    ] {
        assert!(router.dispatch(update(msg(1, 11, text))).await.is_err());
    }
    let router = bot().on_command("start", reject);
    router
        .dispatch(update(msg(1, 11, "/start@bot")))
        .await
        .unwrap();
}
#[tokio::test]
async fn first_match_and_filters() {
    let router = bot()
        .router()
        .filter(|ctx| ctx.chat_id() != Some(9))
        .on_if(
            |ctx| ctx.text() == Some("/start skip"),
            |_| async { Ok(()) },
        )
        .on_command("start", reject)
        .on_command("start", |_| async { Ok(()) })
        .on_message(|_| async { Ok(()) })
        .fallback(reject);
    router.dispatch(update(msg(1, 9, "/start"))).await.unwrap();
    router
        .dispatch(update(msg(2, 10, "/start skip")))
        .await
        .unwrap();
    assert!(router.dispatch(update(msg(3, 10, "/start"))).await.is_err());
    router.dispatch(update(msg(4, 10, "hello"))).await.unwrap();
    assert!(
        router
            .dispatch(update(json!({"update_id":5})))
            .await
            .is_err()
    );
    assert!(router.with_concurrency(0).is_err());
}
#[tokio::test]
async fn callbacks_and_join_requests() {
    let router = bot()
        .router()
        .on_callback_data("pay:1", |ctx| async move {
            assert_eq!(ctx.chat_id(), Some(11));
            assert_eq!(ctx.user_id(), Some(7));
            Ok(())
        })
        .on_callback_prefix("pay:", reject)
        .on_callback(|ctx| async move {
            assert_eq!(ctx.callback_data(), Some("other"));
            Ok(())
        })
        .on_chat_join_request(|ctx| async move {
            assert_eq!(ctx.chat_id(), Some(11));
            assert_eq!(ctx.user_id(), Some(7));
            Ok(())
        })
        .fallback(reject);
    router.dispatch(update(callback(1, "pay:1"))).await.unwrap();
    assert!(router.dispatch(update(callback(2, "pay:2"))).await.is_err());
    router.dispatch(update(callback(3, "other"))).await.unwrap();
    router.dispatch(update(join(4))).await.unwrap();
}
#[tokio::test]
async fn middleware_wraps_errors_and_can_stop() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let outer = events.clone();
    let inner = events.clone();
    let router = bot()
        .router()
        .middleware(move |ctx, next| {
            let log = outer.clone();
            async move {
                log.lock().unwrap().push(1);
                let result = next.run(ctx).await;
                log.lock().unwrap().push(4);
                result
            }
        })
        .middleware(move |ctx, next| {
            let log = inner.clone();
            async move {
                log.lock().unwrap().push(2);
                if ctx.text() == Some("stop") {
                    return Ok(());
                }
                let result = next.run(ctx).await;
                log.lock().unwrap().push(3);
                result
            }
        })
        .on_message(reject);
    assert!(router.dispatch(update(msg(1, 11, "go"))).await.is_err());
    router.dispatch(update(msg(2, 11, "stop"))).await.unwrap();
    assert_eq!(*events.lock().unwrap(), [1, 2, 3, 4, 1, 2, 4]);
}

#[tokio::test]
async fn cloned_router_serializes_chat_and_recovers_on_cancel() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let router = bot()
        .router()
        .with_concurrency(2)
        .unwrap()
        .fallback(move |ctx| {
            let tx = tx.clone();
            async move {
                tx.send(ctx.update.update_id).unwrap();
                if ctx.update.update_id == 1 {
                    std::future::pending::<()>().await;
                }
                Ok(())
            }
        });
    let spawn = |v| {
        let r = router.clone();
        tokio::spawn(async move { r.dispatch(update(v)).await.unwrap() })
    };
    tokio::time::timeout(Duration::from_secs(3), async {
        let first = spawn(msg(1, 11, "start"));
        assert_eq!(rx.recv().await, Some(1));
        let second = spawn(callback(2, "x"));
        tokio::task::yield_now().await;
        spawn(msg(3, 12, "independent")).await.unwrap();
        assert_eq!(rx.recv().await, Some(3));
        first.abort();
        assert!(first.await.unwrap_err().is_cancelled());
        second.await.unwrap();
        assert_eq!(rx.recv().await, Some(2));
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn exact_match_never_overrides_earlier_callback_prefix() {
    let r = bot()
        .router()
        .on_callback_prefix("pay:", reject)
        .on_callback_data("pay:1", |_| async { Ok(()) });
    assert!(r.dispatch(update(callback(1, "pay:1"))).await.is_err());
}

#[cfg(feature = "webhook")]
mod http {
    use super::*;
    use axum::{Router, body::Bytes, routing::post};
    use tgbot_rs::Client;
    async fn serve(app: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        url
    }
    #[tokio::test]
    async fn webhook_calls_api_helpers_and_propagates_status() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let calls = log.clone();
        let endpoint=serve(Router::new().route("/bot42:test/{method}",post(move|axum::extract::Path(method):axum::extract::Path<String>,body:Bytes|{
            let log=calls.clone();
            async move{
                let v:Value=serde_json::from_slice(&body).unwrap();
                log.lock().unwrap().push((method.clone(),v));
                if method=="sendMessage"{r#"{"ok":true,"result":{"message_id":42,"date":1,"chat":{"id":11,"type":"private"}}}"#}
                else{r#"{"ok":true,"result":true}"#}
            }
        }))).await;
        let router = Client::with_endpoint(&endpoint)
            .unwrap()
            .bot("42:test")
            .unwrap()
            .on_command("start", |ctx| async move {
                ctx.reply("welcome").await?;
                Ok(())
            })
            .on_callback_data("ok", |ctx| async move {
                ctx.answer_callback(Some("done")).await?;
                Ok(())
            })
            .fallback(reject);
        let url =
            serve(router.webhook(tgbot_rs::webhook::Webhook::new("secret", 1024, 3).unwrap()))
                .await;
        let client = reqwest::Client::new();
        let mut topic = msg(2, 11, "/start");
        topic["message"]["message_thread_id"] = json!(123);
        topic["message"]["business_connection_id"] = json!("shop");
        topic["message"]["forward_origin"] = json!({"type":"future"});
        for (secret, event, code) in [
            ("wrong", msg(1, 11, "/start"), 401),
            ("secret", topic, 200),
            ("secret", callback(3, "ok"), 200),
            ("secret", join(4), 500),
            ("secret", json!({}), 400),
        ] {
            let result = client
                .post(&url)
                .header("x-telegram-bot-api-secret-token", secret)
                .body(event.to_string())
                .send()
                .await
                .unwrap();
            assert_eq!(result.status().as_u16(), code);
        }
        assert_eq!(
            *log.lock().unwrap(),
            [
                (
                    "sendMessage".to_string(),
                    json!({"chat_id":11,"text":"welcome","message_thread_id":123,"business_connection_id":"shop"})
                ),
                (
                    "answerCallbackQuery".to_string(),
                    json!({"callback_query_id":"query","text":"done"})
                ),
            ]
        );
    }

    #[cfg(feature = "polling")]
    mod polling {
        use super::*;
        use tgbot_rs::{methods::GetUpdates, polling::Poller};

        async fn page(updates: Vec<Value>) -> (Bot, Poller) {
            let response = json!({"ok":true,"result":updates}).to_string();
            let url = serve(Router::new().route(
                "/bot42:test/getUpdates",
                post(move || {
                    let body = response.clone();
                    async move { body }
                }),
            ))
            .await;
            let bot = Client::with_endpoint(&url).unwrap().bot("42:test").unwrap();
            let poller = Poller::new(bot.clone(), GetUpdates::default().offset(10)).unwrap();
            (bot, poller)
        }

        #[tokio::test]
        async fn error_handler_decides_which_updates_to_acknowledge() {
            let (bot, mut poller) = page(vec![msg(10, 11, "a"), msg(11, 11, "b")]).await;
            let router = bot
                .router()
                .fallback(reject)
                .on_error(|id, err| async move {
                    assert!(matches!(err, Error::InvalidResponse));
                    if id == 10 {
                        Ok(())
                    } else {
                        Err(Error::Http(503))
                    }
                });
            assert!(matches!(
                poller.batch_router(&router).await,
                Err(Error::Http(503))
            ));
            assert_eq!(poller.offset(), Some(11));
        }

        #[tokio::test]
        async fn independent_chat_can_finish_while_first_chat_waits() {
            let (bot, mut poller) = page(vec![
                msg(10, 11, "a"),
                callback(11, "check"),
                join(13),
                msg(14, 12, "b"),
            ])
            .await;
            let seen = Arc::new(Mutex::new(vec![]));
            let log = seen.clone();
            let notify = Arc::new(tokio::sync::Notify::new());
            let r = bot
                .router()
                .with_concurrency(2)
                .unwrap()
                .fallback(move |ctx| {
                    let log = log.clone();
                    let notify = notify.clone();
                    async move {
                        if ctx.update.update_id == 10 {
                            notify.notified().await;
                        }
                        log.lock().unwrap().push(ctx.update.update_id);
                        if ctx.update.update_id == 14 {
                            notify.notify_one();
                        }
                        Ok(())
                    }
                });
            let n = tokio::time::timeout(Duration::from_secs(3), poller.batch_router(&r))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(n, 4);
            assert_eq!(*seen.lock().unwrap(), [14, 10, 11, 13]);
            assert_eq!(poller.offset(), Some(15));
        }

        #[tokio::test]
        async fn failure_stops_same_chat_and_preserves_offset() {
            let (bot, mut poller) = page(vec![
                msg(10, 11, "a"),
                msg(11, 11, "fail"),
                join(12),
                msg(13, 12, "b"),
            ])
            .await;
            let log = Arc::new(Mutex::new(vec![]));
            let seen = log.clone();
            let router = bot.router().fallback(move |ctx| {
                let seen = seen.clone();
                async move {
                    seen.lock().unwrap().push(ctx.update.update_id);
                    if ctx.update.update_id == 11 {
                        return Err(Error::Http(503));
                    }
                    Ok(())
                }
            });
            let result = tokio::time::timeout(Duration::from_secs(3), poller.run_router(&router))
                .await
                .unwrap();
            assert!(matches!(result, Err(Error::Http(503))));
            assert_eq!(poller.offset(), Some(11));
            let ids = log.lock().unwrap();
            assert!(ids.contains(&13));
            assert!(!ids.contains(&12));
        }

        #[tokio::test]
        async fn single_handler_budget_preserves_global_order() {
            let (bot, mut poller) =
                page(vec![msg(10, 11, "a"), msg(11, 11, "b"), msg(12, 12, "c")]).await;
            assert!(matches!(
                poller.batch_router(&super::bot().router()).await,
                Err(Error::Invalid(_))
            ));
            let log = Arc::new(Mutex::new(Vec::new()));
            let seen = log.clone();
            let r = bot
                .router()
                .with_concurrency(1)
                .unwrap()
                .fallback(move |ctx| {
                    seen.lock().unwrap().push(ctx.update.update_id);
                    async { Ok(()) }
                });
            assert_eq!(poller.batch_router(&r).await.unwrap(), 3);
            assert_eq!(*log.lock().unwrap(), [10, 11, 12]);
        }
    }
}
