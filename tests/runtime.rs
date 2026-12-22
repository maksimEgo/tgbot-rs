#![cfg(all(
    feature = "webhook",
    feature = "polling",
    feature = "limits",
    feature = "files"
))]
use axum::{
    Router,
    body::Bytes,
    http::StatusCode,
    routing::{get, post},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tgbot_rs::{
    Bot, Client, Error, InputFile, Upload,
    limits::{LimitedBot, Policy},
    methods::*,
    polling::Poller,
    webhook::Webhook,
};

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    base
}

async fn bot(app: Router) -> Bot {
    Client::with_endpoint(&serve(app).await)
        .unwrap()
        .bot("123:test")
        .unwrap()
}

#[tokio::test]
async fn poll_ack_after_success() {
    let app = Router::new().route(
        "/bot123:test/getUpdates",
        post(|body: Bytes| async move {
            let q: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(q["limit"], 10);
            if q["offset"] == 12 {
                r#"{"ok":true,"result":[{"update_id":12}]}"#
            } else {
                r#"{"ok":true,"result":[{"update_id":11},{"update_id":12}]}"#
            }
        }),
    );
    let mut poller = Poller::new(bot(app).await, GetUpdates::default().limit(10)).unwrap();
    let result = poller
        .batch(|u| async move {
            if u.update_id == 12 {
                Err(Error::Http(500))
            } else {
                Ok(())
            }
        })
        .await;
    assert!(result.is_err());
    assert_eq!(poller.offset(), Some(12));
    assert_eq!(poller.batch(|_| async { Ok(()) }).await.unwrap(), 1);
    assert_eq!(poller.offset(), Some(13));
}

#[tokio::test]
async fn webhook_authorization_and_ack() {
    let url = serve(
        Webhook::new("secret", 32, 1)
            .unwrap()
            .router(|u| async move {
                if u.update_id == 1 {
                    Ok(())
                } else {
                    Err(Error::InvalidResponse)
                }
            }),
    )
    .await;
    let http = reqwest::Client::new();
    for (token, body, expected) in [
        ("wrong", "{}", 401),
        ("secret", "{}", 400),
        ("secret", r#"{"update_id":1}"#, 200),
        ("secret", r#"{"update_id":2}"#, 500),
        ("secret", "abcdefghijklmnopqrstuvwxyz123456789", 413),
    ] {
        let response = http
            .post(&url)
            .header("X-Telegram-Bot-Api-Secret-Token", token)
            .body(body)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), expected);
    }
}

#[tokio::test]
async fn multipart_disk_and_bytes() {
    let app = Router::new().route(
        "/bot123:test/sendDocument",
        post(|body: Bytes| async move {
            let text = std::str::from_utf8(&body).unwrap();
            for s in [
                "name=\"chat_id\"",
                "attach://doc",
                "attach://thumb",
                "name=\"doc\"",
                "filename=\"Cargo.toml\"",
                "[dependencies]",
                "thumbnail-data",
            ] {
                assert!(text.contains(s), "missing {s}");
            }
            r#"{"ok":true,"result":{"message_id":2,"date":1,"chat":{"id":42,"type":"private"}}}"#
        }),
    );
    let req = SendDocument::new(InputFile::attach("doc"))
        .chat_id(42_i64)
        .thumbnail(InputFile::attach("thumb"));
    let result = bot(app)
        .await
        .multipart(
            req,
            [
                Upload::path("doc", "Cargo.toml").await.unwrap(),
                Upload::bytes("thumb", "thumb.jpg", b"thumbnail-data".to_vec()),
            ],
        )
        .await
        .unwrap();
    assert_eq!(result.message_id, 2);
}

#[tokio::test]
async fn streaming_download() {
    let app = Router::new().route(
        "/file/bot123:test/photos/photo.jpg",
        get(|| async { "payload" }),
    );
    let bot = bot(app).await;
    let mut data = Vec::new();
    assert!(matches!(
        bot.download("photos/photo.jpg", &mut data, 6).await,
        Err(Error::TooLarge)
    ));
    assert!(matches!(
        bot.download("../etc/passwd", &mut data, 10).await,
        Err(Error::Invalid(_))
    ));
    assert_eq!(
        bot.download("photos/photo.jpg", &mut data, 7)
            .await
            .unwrap(),
        7
    );
    assert_eq!(data, b"payload");
}

#[tokio::test]
async fn rate_limit_only_retries_429() {
    let counts = Arc::new(AtomicUsize::new(0));
    let counter = counts.clone();
    let app = Router::new().route(
        "/bot123:test/getChatMemberCount",
        post(move || {
            let i = counter.fetch_add(1, Ordering::Relaxed);
            async move {
                match i {
                    0 => (
                        StatusCode::TOO_MANY_REQUESTS,
                        r#"{"ok":false,"error_code":429,"parameters":{"retry_after":0}}"#,
                    ),
                    1 => (StatusCode::OK, r#"{"ok":true,"result":5}"#),
                    _ => (StatusCode::BAD_GATEWAY, "failure"),
                }
            }
        }),
    );
    let bot = LimitedBot::new(
        bot(app).await,
        Policy {
            concurrency: 1,
            bot_interval: Duration::ZERO,
            chat_interval: Duration::ZERO,
            retries: 2,
            max_retry_after: Duration::from_secs(5),
        },
    )
    .unwrap();
    assert_eq!(
        bot.execute(Some(1), GetChatMemberCount::new(1.into()))
            .await
            .unwrap(),
        5
    );
    assert!(matches!(
        bot.execute(Some(1), GetChatMemberCount::new(1.into()))
            .await,
        Err(Error::Http(502))
    ));
    assert_eq!(counts.load(Ordering::Relaxed), 3);
}

#[tokio::test]
async fn limit_json_size() {
    let app = Router::new().route("/bot123:test/getMe", post(|| async { "too many bytes" }));
    let one = Duration::from_secs(1);
    let client = Client::configured(&serve(app).await, one, one, 5).unwrap();
    assert!(matches!(
        client.bot("123:test").unwrap().get_me().await,
        Err(Error::TooLarge)
    ));
}

#[tokio::test]
async fn multipart_direct_file() {
    let app = Router::new().route(
        "/bot123:test/setWebhook",
        post(|body: Bytes| async move {
            let body = std::str::from_utf8(&body).unwrap();
            assert_eq!(body.matches("name=\"certificate\"").count(), 1);
            assert!(!body.contains("attach://"));
            r#"{"ok":true,"result":true}"#
        }),
    );
    let request = SetWebhook::new("https://example.invalid/hook".into())
        .certificate(InputFile::attach("certificate"));
    assert!(
        bot(app)
            .await
            .multipart(request, [Upload::bytes("certificate", "ca.pem", vec![65])])
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn multipart_album() {
    use tgbot_rs::types::InputMediaPhoto;
    let app = Router::new().route(
        "/bot123:test/sendMediaGroup",
        post(|body: Bytes| async move {
            let body = std::str::from_utf8(&body).unwrap();
            assert!(body.contains("attach://picture"));
            assert!(body.contains("\"type\":\"photo\""));
            assert!(body.contains("name=\"picture\""));
            r#"{"ok":true,"result":[]}"#
        }),
    );
    let request = SendMediaGroup::new(
        42.into(),
        vec![
            InputMediaPhoto::new("attach://picture".into()).into(),
            InputMediaPhoto::new("file_id".into()).into(),
        ],
    );
    let result = bot(app)
        .await
        .multipart(request, [Upload::bytes("picture", "a.jpg", vec![65])])
        .await
        .unwrap();
    assert!(result.is_empty());
}

#[tokio::test]
async fn raw_poll_preserves_new_events_and_retries_failed_handler() {
    let app=Router::new().route("/bot123:test/getUpdates",post(||async{
        r#"{"ok":true,"result":[{"update_id":50,"future_type":{"token_count":42}},{"update_id":51,"message":{"new_field":7}}]}"#
    }));
    let mut poller = Poller::new(bot(app).await, GetUpdates::default()).unwrap();
    let result = poller
        .batch_raw(|event| async move {
            if event.update_id == 50 {
                assert!(event.json.get().contains("future_type"));
                return Ok(());
            }
            assert_eq!(event.view()?.message.unwrap().get(), r#"{"new_field":7}"#);
            Err(Error::Invalid("handler"))
        })
        .await;
    assert!(matches!(result, Err(Error::Invalid("handler"))));
    assert_eq!(poller.offset(), Some(51));
}

#[tokio::test]
async fn raw_poll_requires_valid_id() {
    let app = Router::new().route(
        "/bot123:test/getUpdates",
        post(|| async { r#"{"ok":true,"result":[{"future_type":{}}]}"# }),
    );
    let mut poller = Poller::new(bot(app).await, GetUpdates::default().offset(8)).unwrap();
    assert!(matches!(
        poller.batch_raw(|_| async { Ok(()) }).await,
        Err(Error::Json(_))
    ));
    assert_eq!(poller.offset(), Some(8));
}

#[tokio::test]
async fn checked_download_guards_metadata() {
    let app = Router::new().route("/file/bot123:test/file", get(|| async { "abc" }));
    let bot = bot(app).await;
    let mut file = tgbot_rs::types::File {
        file_path: Some("file".into()),
        file_size: Some(4),
        file_id: "id".into(),
        file_unique_id: "unique".into(),
    };
    let mut out = Vec::new();
    assert!(matches!(
        bot.download_file(&file, &mut out, 3).await,
        Err(Error::TooLarge)
    ));
    assert!(matches!(
        bot.download_file(&file, &mut out, 5).await,
        Err(Error::FileSize {
            expected: 4,
            actual: 3
        })
    ));
    assert!(out.is_empty());
    file.file_size = Some(-1);
    assert!(matches!(
        bot.download_file(&file, &mut out, 5).await,
        Err(Error::Invalid(_))
    ));
    file.file_size = Some(3);
    assert_eq!(bot.download_file(&file, &mut out, 5).await.unwrap(), 3);
    assert_eq!(out, b"abc");
}

#[tokio::test]
async fn checked_download_truncated_without_content_length() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let (mut stream, _) = socket.accept().await.unwrap();
        let mut req = Vec::new();
        while !req.ends_with(b"\r\n\r\n") {
            req.push(stream.read_u8().await.unwrap());
        }
        stream
            .write_all(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\n",
            )
            .await
            .unwrap();
    });
    let file = tgbot_rs::types::File {
        file_id: "a".into(),
        file_unique_id: "b".into(),
        file_path: Some("file".into()),
        file_size: Some(5),
    };
    let bot = Client::with_endpoint(&url)
        .unwrap()
        .bot("123:test")
        .unwrap();
    assert!(matches!(
        bot.download_file(&file, &mut tokio::io::sink(), 10).await,
        Err(Error::FileSize {
            expected: 5,
            actual: 3
        })
    ));
    task.await.unwrap();
}

#[tokio::test]
async fn reader_without_length_streams_multipart() {
    let app = Router::new().route(
        "/bot123:test/sendDocument",
        post(|body: Bytes| async move {
            let text = std::str::from_utf8(&body).unwrap();
            assert!(text.contains("streamed-data"));
            r#"{"ok":true,"result":{"message_id":33,"date":1,"chat":{"id":42,"type":"private"}}}"#
        }),
    );
    let req = SendDocument::new(InputFile::attach("doc")).chat_id(42_i64);
    let reader = std::io::Cursor::new(b"streamed-data");
    let response = bot(app)
        .await
        .multipart(req, [Upload::reader("doc", "a.txt", reader, None)])
        .await
        .unwrap();
    assert_eq!(response.message_id, 33);
}

#[tokio::test]
async fn rejected_before_transport() {
    let bot = Client::with_endpoint("http://127.0.0.1:1")
        .unwrap()
        .bot("123:test")
        .unwrap();
    let req = SendMessage::new("missing target".into());
    assert!(matches!(bot.execute(&req).await, Err(Error::Invalid(_))));
    assert!(matches!(
        bot.execute_raw(&req).await,
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        bot.multipart(&req, []).await,
        Err(Error::Invalid(_))
    ));
}

#[tokio::test]
async fn overloaded_webhook_rejects_excess_before_dispatch() {
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let finished = Arc::new(tokio::sync::Notify::new());
    let router = Webhook::new("secret", 64, 1).unwrap().router({
        let completed = finished.clone();
        let ready = started.clone();
        let done = release.clone();
        move |_| {
            let done = done.clone();
            let completed = completed.clone();
            ready.notify_one();
            async move {
                done.notified().await;
                completed.notify_one();
                Ok(())
            }
        }
    });
    let url = serve(router).await;
    let client = reqwest::Client::new();
    let send = || {
        client
            .post(&url)
            .header("x-telegram-bot-api-secret-token", "secret")
            .body(r#"{"update_id":1}"#)
            .send()
    };
    let first = tokio::spawn(send());
    tokio::time::timeout(Duration::from_secs(3), started.notified())
        .await
        .unwrap();
    first.abort();
    let _ = first.await;
    let second = tokio::time::timeout(Duration::from_secs(3), send())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(second.status(), StatusCode::SERVICE_UNAVAILABLE);
    release.notify_one();
    tokio::time::timeout(Duration::from_secs(3), finished.notified())
        .await
        .unwrap();
}

async fn mixed_poller() -> Poller {
    let app=Router::new().route("/bot123:test/getUpdates",post(||async {
        r#"{"ok":true,"result":[{"update_id":20,"message":{"message_id":1,"date":2,"chat":{"id":3,"type":"private"},"text":"hello"}},{"update_id":21,"callback_query":{"id":"x","from":{"id":5,"first_name":"A","is_bot":false},"data":"paid","chat_instance":"1"}},{"update_id":22,"chat_join_request":{"date":3,"user_chat_id":45,"from":{"id":5,"first_name":"A","is_bot":false},"chat":{"id":-1001111111111,"type":"channel"}}},{"update_id":25,"future_event":{"x":42}}]}"#
    }));
    Poller::new(bot(app).await, GetUpdates::default().offset(20)).unwrap()
}

#[tokio::test]
async fn routed_across_await() {
    use tgbot_rs::{RoutedEvent, UpdateKind};
    let mut poller = mixed_poller().await;
    let mut seen = vec![];
    let count = poller
        .batch_routed(async |update| {
            tokio::task::yield_now().await;
            match update.event {
                RoutedEvent::Message(m) => {
                    assert!(matches!(m.text, Some(std::borrow::Cow::Borrowed("hello"))))
                }
                RoutedEvent::CallbackQuery(q) => assert_eq!(q.data.as_deref(), Some("paid")),
                RoutedEvent::ChatJoinRequest(j) => assert_eq!(j.user_chat_id, 45),
                RoutedEvent::Other(UpdateKind::Unknown(_, raw)) => {
                    assert_eq!(raw.get(), r#"{"x":42}"#)
                }
                _ => panic!("unexpected event"),
            }
            seen.push(update.update_id);
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(count, 4);
    assert_eq!(seen, [20, 21, 22, 25]);
    assert_eq!(poller.offset(), Some(26));
}

#[tokio::test]
async fn concurrent_bounded_and_ordered() {
    let mut poller = mixed_poller().await;
    let active = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let result = poller
        .batch_routed_concurrent(2, async |u| {
            peak.fetch_max(active.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            if u.update_id == 20 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            active.fetch_sub(1, Ordering::SeqCst);
            if u.update_id == 21 {
                Err(Error::InvalidResponse)
            } else {
                Ok(())
            }
        })
        .await;
    assert!(matches!(result, Err(Error::InvalidResponse)));
    assert_eq!(peak.load(Ordering::SeqCst), 2);
    assert_eq!(poller.offset(), Some(21));
    let mut another = mixed_poller().await;
    for n in [0, 101] {
        assert!(matches!(
            another.batch_routed_concurrent(n, async |_| Ok(())).await,
            Err(Error::Invalid(_))
        ));
    }
    let task = tokio::spawn(async move {
        assert_eq!(
            another
                .batch_routed_concurrent(3, async |_| Ok(()))
                .await
                .unwrap(),
            4
        );
        another.offset()
    });
    assert_eq!(task.await.unwrap(), Some(26));
}

#[tokio::test]
async fn concurrent_cancellation_keeps_gap() {
    let mut poller = mixed_poller().await;
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    {
        let work = poller.batch_routed_concurrent(2, async |u| {
            if u.update_id == 21 {
                std::future::pending::<()>().await;
            }
            tx.send(u.update_id).await.unwrap();
            Ok(())
        });
        tokio::pin!(work);
        tokio::select! {
            _=&mut work=>panic!("should still be pending"),
            _=tokio::time::sleep(Duration::from_secs(3))=>panic!("ordered dispatch stalled"),
            _=async{assert_eq!(rx.recv().await,Some(20));assert_eq!(rx.recv().await,Some(22));}=>{}
        }
    }
    assert_eq!(poller.offset(), Some(21));
}

#[cfg(feature = "hyper")]
#[tokio::test]
async fn hyper_pool_reuse_and_isolation() {
    use axum::extract::ConnectInfo;
    use std::net::SocketAddr;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let root =
        Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let app = Router::new().route(
        "/{bot}/getChatMemberCount",
        post(
            |ConnectInfo(peer): ConnectInfo<SocketAddr>, _: Bytes| async move {
                format!(r#"{{"ok":true,"result":{}}}"#, peer.port())
            },
        ),
    );
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap()
    });
    assert!(root.clone().with_hyper_pool(1, Duration::ZERO).is_err());
    let pool = |idle| {
        root.clone()
            .with_hyper_pool(idle, Duration::from_secs(30))
            .unwrap()
    };
    let first = pool(1);
    let req = GetChatMemberCount::new(1.into());
    let port = first.bot("1:a").unwrap().execute(&req).await.unwrap();
    assert_eq!(
        first
            .clone()
            .bot("2:b")
            .unwrap()
            .execute(&req)
            .await
            .unwrap(),
        port
    );
    assert_ne!(
        pool(1).bot("1:a").unwrap().execute(&req).await.unwrap(),
        port
    );
    let unpooled = pool(0).bot("1:a").unwrap();
    assert_ne!(
        unpooled.execute(&req).await.unwrap(),
        unpooled.execute(&req).await.unwrap()
    );
    server.abort();
}

#[tokio::test]
async fn keys_stop_at_failed_event() {
    let mut p = mixed_poller().await;
    let mut buffer = tgbot_rs::KeyBuffer::default();
    let result = p
        .batch_keys(&mut buffer, |key| async move {
            if key.update_id == 22 {
                return Err(Error::InvalidResponse);
            }
            Ok(())
        })
        .await;
    assert!(matches!(result, Err(Error::InvalidResponse)));
    assert_eq!(p.offset(), Some(22));
    let mut p = mixed_poller().await;
    assert_eq!(
        p.batch_keys(&mut buffer, |_| async { Ok(()) })
            .await
            .unwrap(),
        4
    );
    assert_eq!(p.offset(), Some(26));
}

#[tokio::test]
async fn terminal_flood_wait_applies_to_clones() {
    for (retries, max) in [(0, 10), (1, 1)] {
        let app = Router::new().route(
            "/bot123:test/getChatMemberCount",
            post(|| async { r#"{"ok":false,"error_code":429,"parameters":{"retry_after":5}}"# }),
        );
        let limited = LimitedBot::new(
            bot(app).await,
            Policy {
                concurrency: 1,
                bot_interval: Duration::ZERO,
                chat_interval: Duration::ZERO,
                retries,
                max_retry_after: Duration::from_secs(max),
            },
        )
        .unwrap();
        assert!(matches!(
            limited
                .execute(None, GetChatMemberCount::new(1.into()))
                .await,
            Err(Error::Api { code: 429, .. })
        ));
        assert!(
            tokio::time::timeout(
                Duration::from_millis(100),
                limited
                    .clone()
                    .execute(None, GetChatMemberCount::new(2.into()))
            )
            .await
            .is_err()
        );
    }
}

#[tokio::test]
async fn polling_retries_flood_without_delay() {
    let n = Arc::new(AtomicUsize::new(0));
    let app = Router::new().route(
        "/bot123:test/getUpdates",
        post(move || {
            let call = n.fetch_add(1, Ordering::Relaxed);
            async move {
                if call == 0 {
                    r#"{"ok":false,"error_code":429}"#
                } else {
                    r#"{"ok":false,"error_code":401}"#
                }
            }
        }),
    );
    let mut poller = Poller::new(bot(app).await, GetUpdates::default()).unwrap();
    let start = tokio::time::Instant::now();
    assert!(matches!(
        poller.run(|_| async { Ok(()) }).await,
        Err(Error::Api { code: 401, .. })
    ));
    assert!(start.elapsed() >= Duration::from_secs(1));
}

#[tokio::test]
async fn file_progress_resets_idle_timeout() {
    use tokio::io::AsyncWriteExt;
    let app = Router::new()
        .route("/bot123:test/sendDocument",post(|_:Bytes|async {
            r#"{"ok":true,"result":{"message_id":2,"date":1,"chat":{"id":42,"type":"private"}}}"#
        }))
        .route("/file/bot123:test/slow",get(||async {
            axum::body::Body::from_stream(futures_util::stream::unfold(0, |n| async move {
                if n == 8 {return None;}
                tokio::time::sleep(Duration::from_millis(60)).await;
                Some((Ok::<_,std::io::Error>(Bytes::from_static(b"x")), n+1))
            }))
        }));
    let bot = Client::configured(
        &serve(app).await,
        Duration::from_secs(2),
        Duration::from_millis(100),
        4096,
    )
    .unwrap()
    .with_file_idle_timeout(Duration::from_millis(300))
    .unwrap()
    .bot("123:test")
    .unwrap();
    assert_eq!(bot.download("slow", &mut Vec::new(), 8).await.unwrap(), 8);
    let req = SendDocument::new(InputFile::attach("doc")).chat_id(42_i64);
    let (mut tx, rx) = tokio::io::duplex(1);
    tokio::spawn(async move {
        for _ in 0..8 {
            tokio::time::sleep(Duration::from_millis(60)).await;
            tx.write_all(b"x").await.unwrap();
        }
    });
    bot.multipart(&req, [Upload::reader("doc", "file", rx, Some(8))])
        .await
        .unwrap();
    bot.multipart(&req, [Upload::bytes("doc", "large", vec![0; 300_000])])
        .await
        .unwrap();
    let (_tx, stalled) = tokio::io::duplex(1);
    assert!(
        matches!(bot.multipart(req,[Upload::reader("doc","file",stalled,None)]).await,
        Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::TimedOut)
    );
}
