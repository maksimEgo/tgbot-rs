#![cfg(all(feature = "router", feature = "webhook"))]
//! Typed buttons, nested routes and request helpers.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tgbot_rs::{Bot, Error, router::CallbackData, types::Update};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Buy(i64, u8);
impl CallbackData for Buy {
    const PREFIX: &'static str = "buy";
}
#[derive(Serialize, Deserialize)]
struct Long(String);
impl CallbackData for Long {
    const PREFIX: &'static str = "long";
}

type Log = Arc<Mutex<Vec<String>>>;
fn log(log: &Log, line: impl Into<String>) {
    log.lock().unwrap().push(line.into());
}
fn update(value: Value) -> Update {
    serde_json::from_value(value).unwrap()
}
fn user() -> Value {
    json!({"id":7,"is_bot":false,"first_name":"Ann"})
}
fn press(data: &str, date: i64) -> Update {
    update(
        json!({"update_id":1,"callback_query":{"id":"q","chat_instance":"c","from":user(),"data":data,
        "message":{"message_id":5,"date":date,"chat":{"id":11,"type":"private"},"business_connection_id":"biz"}}}),
    )
}
fn text(chat: i64, body: &str) -> Update {
    update(
        json!({"update_id":2,"message":{"message_id":1,"date":1,"chat":{"id":chat,"type":"private"},"from":user(),"text":body}}),
    )
}
fn bot() -> Bot {
    Bot::new("1:test").unwrap()
}

#[test]
fn callback_encoding() {
    let data = Buy(42, 3).pack().unwrap();
    assert_eq!(data, "buy:[42,3]");
    assert_eq!(Buy::unpack(&data), Some(Buy(42, 3)));
    for bad in ["buy:[42]", "buy", "buyer:[42,3]", "buy:[42,999]", ""] {
        assert_eq!(Buy::unpack(bad), None);
    }
    assert!(Long("x".repeat(57)).pack().is_ok());
    assert!(Long("x".repeat(58)).pack().is_err());
}

#[tokio::test]
async fn typed_callbacks_fall_through_when_outdated() {
    let seen = Log::default();
    let (a, b) = (seen.clone(), seen.clone());
    let router = bot()
        .router()
        .on_callback_typed(move |_, Buy(id, count)| {
            log(&a, format!("{id}x{count}"));
            async { Ok(()) }
        })
        .on_callback(move |_| {
            log(&b, "outdated");
            async { Ok(()) }
        });
    for data in ["buy:[1,2]", "buy:[1]"] {
        router.dispatch(press(data, 1)).await.unwrap();
    }
    assert_eq!(*seen.lock().unwrap(), ["1x2", "outdated"]);
}

#[tokio::test]
async fn nested_routes_are_isolated() {
    let seen = Log::default();
    let (layer, inner, errors, outer) = (seen.clone(), seen.clone(), seen.clone(), seen.clone());
    let router = bot()
        .router()
        .username("mybot")
        .nest(
            |ctx| ctx.chat_id() == Some(1),
            |admin| {
                admin
                    .filter(|ctx| ctx.text() != Some("/ban no"))
                    .middleware(move |ctx, next| {
                        log(&layer, "layer");
                        next.run(ctx)
                    })
                    .on_command("ban", move |_| {
                        log(&inner, "ban");
                        async { Err(Error::InvalidResponse) }
                    })
                    .on_error(move |_, _| {
                        log(&errors, "error");
                        async { Ok(()) }
                    })
            },
        )
        .fallback(move |_| {
            log(&outer, "outer");
            async { Ok(()) }
        });
    router.dispatch(text(1, "/ban@mybot")).await.unwrap();
    assert_eq!(*seen.lock().unwrap(), ["layer", "ban", "error"]);
    seen.lock().unwrap().clear();
    // Wrong chat, rejected by the inner filter, no inner route.
    for (chat, body) in [(2, "/ban"), (1, "/ban no"), (1, "/help")] {
        router.dispatch(text(chat, body)).await.unwrap();
    }
    assert_eq!(*seen.lock().unwrap(), ["outer"; 3]);
}

#[tokio::test]
async fn edit_targets_the_pressed_message() {
    let router = bot().router().on_callback(|ctx| async move {
        let request = serde_json::to_value(ctx.edit_request("new")?)?;
        let old = ctx.update.callback_query.as_ref().unwrap().data.as_deref() == Some("old");
        let mut expected = json!({"chat_id":11,"message_id":5,"text":"new"});
        if !old {
            expected["business_connection_id"] = "biz".into();
        }
        assert_eq!(request, expected);
        Ok(())
    });
    router.dispatch(press("new", 1)).await.unwrap();
    router.dispatch(press("old", 0)).await.unwrap();
    let inline = update(
        json!({"update_id":1,"callback_query":{"id":"q","chat_instance":"c","from":user(),"data":"x","inline_message_id":"in"}}),
    );
    bot()
        .router()
        .on_callback(|ctx| async move {
            let request = serde_json::to_value(ctx.edit_request("new")?)?;
            assert_eq!(request, json!({"inline_message_id":"in","text":"new"}));
            Ok(())
        })
        .dispatch(inline)
        .await
        .unwrap();
}

#[tokio::test]
async fn inline_and_payment_events() {
    let app =
        axum::Router::new().fallback(|uri: axum::http::Uri, body: axum::body::Bytes| async move {
            let body: Value = serde_json::from_slice(&body).unwrap();
            let expected = match uri.path() {
                "/bot1:test/answerInlineQuery" => json!({"inline_query_id":"i","results":[]}),
                "/bot1:test/answerPreCheckoutQuery" => {
                    json!({"pre_checkout_query_id":"p","ok":false,"error_message":"sold out"})
                }
                other => panic!("{other}"),
            };
            json!({"ok":body == expected,"result":true}).to_string()
        });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let bot = tgbot_rs::Client::with_endpoint(&url)
        .unwrap()
        .bot("1:test")
        .unwrap();
    let paid = Log::default();
    let copy = paid.clone();
    let router = bot
        .router()
        .on_inline_query(|ctx| async move { ctx.answer_inline(vec![]).await.map(|_| ()) })
        .on_pre_checkout_query(|ctx| async move {
            ctx.answer_pre_checkout(Err("sold out")).await.map(|_| ())
        })
        .on_successful_payment(move |_| {
            log(&copy, "paid");
            async { Ok(()) }
        });
    for event in [
        json!({"update_id":1,"inline_query":{"id":"i","from":user(),"query":"","offset":""}}),
        json!({"update_id":2,"pre_checkout_query":{"id":"p","from":user(),"currency":"XTR","total_amount":1,"invoice_payload":"x"}}),
        json!({"update_id":3,"message":{"message_id":1,"date":1,"chat":{"id":7,"type":"private"},"successful_payment":{"currency":"XTR","total_amount":1,"invoice_payload":"x","telegram_payment_charge_id":"a","provider_payment_charge_id":"b"}}}),
    ] {
        router.dispatch(update(event)).await.unwrap();
    }
    assert_eq!(*paid.lock().unwrap(), ["paid"]);
}
