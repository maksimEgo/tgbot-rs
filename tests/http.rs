use serde_json::{Value, json};
use tgbot_rs::{Bot, Client, Error, methods::*, types::Update};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
};

async fn server(status: u16, reply: &'static str) -> (Bot, JoinHandle<(String, Value)>) {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client =
        Client::with_endpoint(&format!("http://{}", server.local_addr().unwrap())).unwrap();
    let task = tokio::spawn(async move {
        let (mut stream, _) = server.accept().await.unwrap();
        let mut headers = Vec::new();
        while !headers.ends_with(b"\r\n\r\n") {
            headers.push(stream.read_u8().await.unwrap());
        }
        let headers = String::from_utf8(headers).unwrap();
        let len = headers
            .lines()
            .find_map(|l| l.strip_prefix("content-length: "))
            .unwrap()
            .parse()
            .unwrap();
        let mut request = vec![0; len];
        stream.read_exact(&mut request).await.unwrap();
        let response = format!(
            "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        stream.write_all(response.as_bytes()).await.unwrap();
        (headers, serde_json::from_slice(&request).unwrap())
    });
    (client.bot("123:test").unwrap(), task)
}

#[tokio::test]
async fn send_message() {
    let (bot,task)=server(200,r#"{"ok":true,"result":{"message_id":7,"date":123,"chat":{"id":42,"type":"private"},"text":"Привет"}}"#).await;
    let msg = bot.send_message(42, "Привет").await.unwrap();
    assert_eq!(msg.chat.id, 42);
    assert_eq!(msg.text.as_deref(), Some("Привет"));
    let (headers, body) = task.await.unwrap();
    assert!(headers.starts_with("POST /bot123:test/sendMessage HTTP/1.1"));
    assert_eq!(body, json!({"chat_id":42,"text":"Привет"}));
}

#[tokio::test]
async fn approve_request() {
    let (bot, task) = server(200, r#"{"ok":true,"result":true}"#).await;
    assert!(
        bot.execute(ApproveChatJoinRequest::new((-1001234567890_i64).into(), 42))
            .await
            .unwrap()
    );
    let (headers, body) = task.await.unwrap();
    assert!(headers.contains("/approveChatJoinRequest "));
    assert_eq!(body, json!({"chat_id":-1001234567890_i64,"user_id":42}));
}

#[tokio::test]
async fn telegram_rate_limit() {
    let (bot,task)=server(429,r#"{"ok":false,"error_code":429,"description":"Too many requests","parameters":{"retry_after":12}}"#).await;
    assert!(matches!(
        bot.get_me().await,
        Err(Error::Api {
            code: 429,
            retry_after: Some(12),
            ..
        })
    ));
    assert_eq!(task.await.unwrap().1, json!({}));
}

#[tokio::test]
async fn proxy_error() {
    let (bot, task) = server(502, "bad gateway").await;
    assert!(matches!(bot.get_me().await, Err(Error::Http(502))));
    task.await.unwrap();
}

#[test]
fn invite_link() {
    let mut invite = CreateChatInviteLink::new("@news".into());
    invite.member_limit = Some(1);
    assert_eq!(
        serde_json::to_value(invite).unwrap(),
        json!({"chat_id":"@news","member_limit":1})
    );
}

#[test]
fn unknown_fields() {
    let update: Update =
        serde_json::from_str(r#"{"update_id":123,"future_event":{"id":1}}"#).unwrap();
    assert_eq!(update.update_id, 123);
}

#[test]
fn reject_invalid_config() {
    assert!(matches!(
        Client::with_endpoint("http://example.org"),
        Err(Error::Endpoint)
    ));
    assert!(matches!(Bot::new("42:token/extra"), Err(Error::Token)));
}

#[test]
fn borrowed_event_payload() {
    let bytes = br#"{"update_id":5,"callback_query":{"id":"foo"}}"#;
    let update: tgbot_rs::UpdateView = serde_json::from_slice(bytes).unwrap();
    let raw = update.callback_query.unwrap().get();
    assert_eq!(raw, r#"{"id":"foo"}"#);
    assert!(bytes.as_ptr_range().contains(&raw.as_ptr()));
    assert!(update.message.is_none());
}

#[tokio::test]
async fn raw_result_preserves_future_fields() {
    let (bot, task) = server(200, r#"{"ok":true,"result":{"new_field":123}}"#).await;
    let raw = bot.execute_raw(&GetMe::default()).await.unwrap();
    assert_eq!(raw.get(), r#"{"new_field":123}"#);
    task.await.unwrap();
}

#[tokio::test]
async fn failed_connection_does_not_expose_token() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let bot = Client::with_endpoint(&endpoint)
        .unwrap()
        .bot("42:secret_token")
        .unwrap();
    let Err(error) = bot.get_me().await else {
        panic!("expected transport failure")
    };
    assert!(matches!(error, Error::Transport(_)));
    assert!(!format!("{error:?} {error}").contains("secret_token"));
}

#[tokio::test]
async fn reuse_prepared() {
    let request = tgbot_rs::Prepared::new(&GetChatMemberCount::new(42.into())).unwrap();
    for _ in 0..2 {
        let (bot, task) = server(200, r#"{"ok":true,"result":9}"#).await;
        assert_eq!(bot.execute_prepared(&request).await.unwrap(), 9);
        let (headers, body) = task.await.unwrap();
        assert!(headers.starts_with("POST /bot123:test/getChatMemberCount "));
        assert_eq!(body, json!({"chat_id":42}));
    }
}

#[cfg(feature = "webhook")]
#[tokio::test]
async fn bind_reuses_request_but_fetches_fresh_results() {
    use axum::{Router, body::Bytes, routing::post};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client =
        Client::with_endpoint(&format!("http://{}/api", server.local_addr().unwrap())).unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let app = Router::new().route(
        "/api/bot42:test/getChatMemberCount",
        post(move |body: Bytes| {
            let count = count.clone();
            async move {
                assert_eq!(body.as_ref(), br#"{"chat_id":123}"#);
                format!(
                    r#"{{"ok":true,"result":{}}}"#,
                    count.fetch_add(1, Ordering::SeqCst)
                )
            }
        }),
    );
    let server = tokio::spawn(async move { axum::serve(server, app).await.unwrap() });
    let clients = [
        client.clone(),
        #[cfg(feature = "hyper")]
        client.with_hyper().unwrap(),
    ];
    for (i, c) in clients.iter().enumerate() {
        let bot = c.bot("42:test").unwrap();
        assert!(bot.bind(&SendMessage::new("invalid".to_owned())).is_err());
        let bound = bot.bind(&GetChatMemberCount::new(123.into())).unwrap();
        for j in 0..2 {
            assert_eq!(bound.execute().await.unwrap(), (i * 2 + j) as i64);
        }
    }
    server.abort();
}
