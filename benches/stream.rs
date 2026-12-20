//! End-to-end memory probe. Run in its own process.
use axum::{
    Router,
    body::Body,
    routing::{get, post},
};
use http_body_util::BodyExt;
use std::time::Instant;
use tgbot_rs::{Client, InputFile, Upload, methods::SendDocument};
use tokio::io::AsyncReadExt;
use tokio_util::io::ReaderStream;

const SIZE: u64 = 64 * 1024 * 1024;
fn peak() {
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        for line in s.lines().filter(|l| l.starts_with("VmHWM")) {
            println!("{line}");
        }
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let bot = Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap()))
        .unwrap()
        .bot("1:test")
        .unwrap();
    let app = Router::new()
        .route(
            "/bot1:test/sendDocument",
            post(|mut body: Body| async move {
                let mut n = 0;
                while let Some(frame) = body.frame().await {
                    if let Ok(data) = frame.unwrap().into_data() {
                        n += data.len() as u64;
                    }
                }
                assert!((SIZE..SIZE + 4096).contains(&n));
                r#"{"ok":true,"result":{"message_id":1,"date":1,"chat":{"id":1,"type":"private"}}}"#
            }),
        )
        .route(
            "/file/bot1:test/probe",
            get(|| async {
                Body::from_stream(ReaderStream::with_capacity(
                    tokio::io::repeat(0).take(SIZE),
                    65536,
                ))
            }),
        );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let path = std::env::temp_dir().join(format!("tgbot-bench-{}", std::process::id()));
    let file = std::fs::File::create_new(&path).unwrap();
    file.set_len(SIZE).unwrap();
    drop(file);
    let upload = Upload::path("document", &path).await.unwrap();
    peak();
    let start = Instant::now();
    let result = bot
        .multipart(
            SendDocument::new(InputFile::attach("document")).chat_id(1_i64),
            [upload],
        )
        .await;
    std::fs::remove_file(path).unwrap();
    result.unwrap();
    println!("upload {SIZE} bytes {:?}", start.elapsed());
    peak();
    let start = Instant::now();
    let n = bot
        .download("probe", &mut tokio::io::sink(), SIZE)
        .await
        .unwrap();
    assert_eq!(SIZE, n);
    println!("download {n} bytes {:?}", start.elapsed());
    peak();
}
