#![cfg(feature = "hyper")]
use std::time::Duration;
use tgbot_rs::{Client, Error, Prepared, methods::*};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

async fn server(
    reply: &'static [u8],
    max: usize,
    timeout: Duration,
) -> (Client, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = Client::configured(
        &format!("http://{}", listener.local_addr().unwrap()),
        Duration::from_secs(1),
        timeout,
        max,
    )
    .unwrap()
    .with_hyper()
    .unwrap();
    let task = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut header = vec![];
        while !header.ends_with(b"\r\n\r\n") {
            header.push(stream.read_u8().await.unwrap());
        }
        let header = String::from_utf8(header).unwrap();
        let len = header
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .unwrap()
            .parse()
            .unwrap();
        let mut body = vec![0; len];
        stream.read_exact(&mut body).await.unwrap();
        if reply.is_empty() {
            tokio::time::sleep(Duration::from_millis(400)).await;
        } else {
            stream.write_all(reply).await.unwrap();
        }
        header + std::str::from_utf8(&body).unwrap()
    });
    (client, task)
}

#[tokio::test]
async fn prepared_and_chunked() {
    let prepared = Prepared::new(&GetChatMemberCount::new(1.into())).unwrap();
    let (client,task)=server(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nb\r\n{\"ok\":true,\r\nb\r\n\"result\":7}\r\n0\r\n\r\n",22,Duration::from_secs(2)).await;
    assert_eq!(
        client
            .bot("123:test")
            .unwrap()
            .execute_prepared(&prepared)
            .await
            .unwrap(),
        7
    );
    let request = task.await.unwrap();
    assert!(request.starts_with("POST /bot123:test/getChatMemberCount "));
    assert!(request.ends_with(r#"{"chat_id":1}"#));
    assert!(Prepared::new(&SendMessage::new("test".into())).is_err());
}

#[tokio::test]
async fn http_and_telegram_errors() {
    let (client,task)=server(b"HTTP/1.1 429 Slow\r\nConnection: close\r\n\r\n{\"ok\":false,\"error_code\":429,\"parameters\":{\"retry_after\":10}}",1024,Duration::from_secs(2)).await;
    assert!(matches!(
        client.bot("1:a").unwrap().get_me().await,
        Err(Error::Api {
            code: 429,
            retry_after: Some(10),
            ..
        })
    ));
    task.await.unwrap();
    let (client, task) = server(
        b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n",
        128,
        Duration::from_secs(2),
    )
    .await;
    assert!(matches!(
        client.bot("1:a").unwrap().get_me().await,
        Err(Error::Http(302))
    ));
    task.await.unwrap();
}

#[tokio::test]
async fn size_and_timeout() {
    for reply in [
        b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n".as_slice(),
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n123\r\n3\r\n456\r\n0\r\n\r\n",
    ] {
        let (client, task) = server(reply, 5, Duration::from_secs(2)).await;
        assert!(matches!(
            client.bot("1:a").unwrap().get_me().await,
            Err(Error::TooLarge)
        ));
        task.await.unwrap();
    }
    let (client, task) = server(b"", 128, Duration::from_millis(80)).await;
    let Err(e) = client.bot("1:secret").unwrap().get_me().await else {
        panic!()
    };
    assert!(!format!("{e:?}").contains("secret"));
    assert!(matches!(e,Error::Io(e) if e.kind()==std::io::ErrorKind::TimedOut));
    task.abort();
}
