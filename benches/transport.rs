//! Sequential loopback comparison. The Hyper baseline intentionally lacks library error handling.
use axum::{Router, body::Bytes, routing::post};
use http_body_util::{BodyExt, Full};
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use std::time::Instant;
use tgbot_rs::methods::GetChatMemberCount;

#[derive(serde::Deserialize)]
struct Response {
    ok: bool,
    result: i64,
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let app = Router::new().route(
        "/bot1:test/getChatMemberCount",
        post(|_: Bytes| async { r#"{"ok":true,"result":100}"# }),
    );
    tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
    let bot = tgbot_rs::Client::with_endpoint(&url)
        .unwrap()
        .bot("1:test")
        .unwrap();
    let hyper = Client::builder(TokioExecutor::new()).build_http::<Full<Bytes>>();
    #[cfg(feature = "hyper")]
    let direct = tgbot_rs::Client::with_endpoint(&url)
        .unwrap()
        .with_hyper()
        .unwrap()
        .bot("1:test")
        .unwrap();
    #[cfg(not(feature = "hyper"))]
    let direct = bot.clone();
    let prepared = tgbot_rs::Prepared::new(&GetChatMemberCount::new(42.into())).unwrap();
    let bound = direct.bind(&GetChatMemberCount::new(42.into())).unwrap();
    const CASES: usize = if cfg!(feature = "hyper") { 5 } else { 2 };
    let mut samples = [[0; 9]; CASES];
    for pass in 0..10 {
        for i in 0..CASES {
            let index = (pass + i) % CASES;
            let start = Instant::now();
            for _ in 0..2000 {
                let method = GetChatMemberCount::new(42.into());
                let count = if index == 0 {
                    bot.execute(method).await.unwrap()
                } else if index == 2 {
                    direct.execute(method).await.unwrap()
                } else if index == 3 {
                    direct.execute_prepared(&prepared).await.unwrap()
                } else if index == 4 {
                    bound.execute().await.unwrap()
                } else {
                    let body = Full::new(Bytes::from(serde_json::to_vec(&method).unwrap()));
                    let req = http::Request::post(format!("{url}/bot1:test/getChatMemberCount"))
                        .header("content-type", "application/json")
                        .body(body)
                        .unwrap();
                    let response = hyper.request(req).await.unwrap();
                    assert!(response.status().is_success());
                    let raw = response.into_body().collect().await.unwrap().to_bytes();
                    let data: Response = serde_json::from_slice(&raw).unwrap();
                    assert!(data.ok);
                    data.result
                };
                assert_eq!(count, 100);
            }
            if pass > 0 {
                samples[index][pass - 1] = start.elapsed().as_nanos() / 2000;
            }
        }
    }
    for (label, mut times) in [
        "reqwest",
        "bare Hyper",
        "Hyper JSON",
        "Hyper prepared",
        "Hyper bound",
    ]
    .into_iter()
    .zip(samples)
    {
        times.sort_unstable();
        println!("{label} median {} ns/op", times[4]);
    }
}
