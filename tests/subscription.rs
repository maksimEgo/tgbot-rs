#![cfg(all(feature = "router", feature = "webhook"))]
#[path = "../examples/subscription/handlers.rs"]
mod handlers;
use axum::{Router, body::Bytes, extract::Path, routing::post};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tgbot_rs::Client;

#[tokio::test]
async fn subscription_flow() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let log = calls.clone();
    let server=Router::new().route("/bot42:test/{method}",post(move |Path(method):Path<String>,body:Bytes|{
        let log=log.clone();
        async move{
            let request:Value=serde_json::from_slice(&body).unwrap();
            log.lock().unwrap().push((method.clone(),request.clone()));
            let result=match method.as_str(){
                "sendMessage" if request["chat_id"]==8=>return json!({"ok":false,"error_code":403}).to_string(),
                "sendMessage"=>json!({"message_id":1,"date":123,"chat":{"id":7,"type":"private"}}),
                "getChatMember"=>{
                    let id=request["user_id"].as_i64().unwrap();
                    if id==9{return json!({"ok":false,"error_code":403}).to_string();}
                    json!({"status":if id==7{"member"}else{"left"},"user":{"id":id,"is_bot":false,"first_name":"A"}})
                }
                "answerCallbackQuery" if request["callback_query_id"]=="8"=>return json!({"ok":false,"error_code":400}).to_string(),
                "answerCallbackQuery"=>json!(true),
                _=>panic!("unexpected API call"),
            };
            json!({"ok":true,"result":result}).to_string()
        }
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client =
        Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let task = tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
    let router = handlers::subscription(client.bot("42:test").unwrap(), -100123);
    let start = json!({"update_id":1,"message":{"message_id":1,"date":1,"chat":{"id":7,"type":"private"},"from":{"id":7,"is_bot":false,"first_name":"A"},"text":"/start"}});
    router
        .dispatch(serde_json::from_value(start.clone()).unwrap())
        .await
        .unwrap();
    for id in 7..=9 {
        let cb = json!({"update_id":id,"callback_query":{"id":id.to_string(),"data":"check","chat_instance":"private","from":{"id":id,"is_bot":false,"first_name":"A"},"message":{"message_id":1,"date":123,"chat":{"id":id,"type":"private"}}}});
        router
            .dispatch(serde_json::from_value(cb).unwrap())
            .await
            .unwrap();
    }
    let mut blocked = start;
    blocked["message"]["from"]["id"] = json!(8);
    blocked["message"]["chat"]["id"] = json!(8);
    router
        .dispatch(serde_json::from_value(blocked).unwrap())
        .await
        .unwrap();
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 8);
    assert_eq!(
        calls[0].1["reply_markup"]["inline_keyboard"][0][0]["callback_data"],
        "check"
    );
    for (i, text) in [
        "Подписка подтверждена.",
        "Подписка не найдена.",
        "Не удалось проверить подписку. Попробуйте позже.",
    ]
    .iter()
    .enumerate()
    {
        let id = i + 7;
        assert_eq!(calls[2 * i + 1].1, json!({"chat_id":-100123,"user_id":id}));
        assert_eq!(
            calls[2 * i + 2].1,
            json!({"callback_query_id":id.to_string(),"text":text})
        );
    }
    task.abort();
}
