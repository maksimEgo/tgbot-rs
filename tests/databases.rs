#![cfg(any(feature = "redis", feature = "postgres"))]
//! Run against disposable, isolated databases. No external services in ordinary tests.
use futures_util::future::join_all;
use std::time::Instant;
use tgbot_rs::multibot::{BatchConfig, BatchStore, BatchedOffsets, OffsetStore};

async fn exercise(backend: impl BatchStore, size: usize) {
    let store = BatchedOffsets::new(
        backend,
        BatchConfig {
            max_batch: size,
            ..Default::default()
        },
    )
    .unwrap();
    let ids = 1..=1000;
    let missing = store.load(i64::MAX).await.unwrap();
    assert_eq!(missing, None);
    for round in 1..=5 {
        let start = Instant::now();
        for result in join_all(ids.clone().map(|id| store.save(id, id + round))).await {
            result.unwrap();
        }
        let save = start.elapsed();
        let start = Instant::now();
        let values = join_all(ids.clone().rev().map(|id| store.load(id))).await;
        let load = start.elapsed();
        for (id, value) in ids.clone().rev().zip(values) {
            assert_eq!(value.unwrap(), Some(id + round));
        }
        println!(
            "batch={size} round={round} save_us={} load_us={}",
            save.as_micros(),
            load.as_micros()
        );
    }
    let (a, b, c) = tokio::join!(store.load(1), store.load(i64::MAX), store.load(1));
    assert_eq!(
        (a.unwrap(), b.unwrap(), c.unwrap()),
        (Some(6), None, Some(6))
    );
}

#[cfg(feature = "postgres")]
#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn postgres_roundtrip() {
    use tgbot_rs::multibot::PostgresOffsets;
    for size in [1, 256] {
        let (client, connection) =
            tokio_postgres::connect(&std::env::var("TG_TEST_PG").unwrap(), tokio_postgres::NoTls)
                .await
                .unwrap();
        tokio::spawn(async move { connection.await.unwrap() });
        client.batch_execute(PostgresOffsets::SCHEMA).await.unwrap();
        let backend = PostgresOffsets::new(client, format!("test-{size}"))
            .await
            .unwrap();
        exercise(backend, size).await;
    }
}
#[cfg(feature = "redis")]
#[tokio::test]
#[ignore = "requires disposable Redis"]
async fn redis_roundtrip() {
    use tgbot_rs::multibot::RedisOffsets;
    let client = redis::Client::open(std::env::var("TG_TEST_REDIS").unwrap()).unwrap();
    for size in [1, 256] {
        let conn = client.get_multiplexed_async_connection().await.unwrap();
        exercise(RedisOffsets::new(conn, format!("tgbot:test:{size}")), size).await;
    }
}
