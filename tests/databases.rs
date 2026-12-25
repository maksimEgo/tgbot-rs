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

#[cfg(feature = "postgres")]
async fn postgres() -> std::sync::Arc<tokio_postgres::Client> {
    let url = std::env::var("TG_TEST_PG").unwrap();
    let (client, connection) = tokio_postgres::connect(&url, tokio_postgres::NoTls)
        .await
        .unwrap();
    tokio::spawn(async move { connection.await.unwrap() });
    client.into()
}
#[cfg(feature = "redis")]
async fn redis_connection() -> redis::aio::MultiplexedConnection {
    let client = redis::Client::open(std::env::var("TG_TEST_REDIS").unwrap()).unwrap();
    client.get_multiplexed_async_connection().await.unwrap()
}

async fn dialogs(store: impl tgbot_rs::storage::DialogStore) {
    let key = |user_id| tgbot_rs::storage::DialogKey {
        bot_id: 1,
        chat_id: -100,
        user_id,
    };
    store.remove(key(1)).await.unwrap();
    assert_eq!(store.load(key(1)).await.unwrap(), None);
    for state in [r#"{"a":"я"}"#, "\"b\""] {
        store.save(key(1), state.into()).await.unwrap();
        assert_eq!(store.load(key(1)).await.unwrap().as_deref(), Some(state));
    }
    assert_eq!(store.load(key(2)).await.unwrap(), None);
    store.remove(key(1)).await.unwrap();
    assert_eq!(store.load(key(1)).await.unwrap(), None);
}
#[cfg(feature = "postgres")]
#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn postgres_dialogs() {
    use tgbot_rs::storage::PostgresDialogs;
    let client = postgres().await;
    client.batch_execute(PostgresDialogs::SCHEMA).await.unwrap();
    dialogs(PostgresDialogs::new(client, "test").await.unwrap()).await;
}
#[cfg(feature = "redis")]
#[tokio::test]
#[ignore = "requires disposable Redis"]
async fn redis_dialogs() {
    use tgbot_rs::storage::RedisDialogs;
    let conn = redis_connection().await;
    dialogs(RedisDialogs::new(conn.clone(), "tgbot:dialog", None)).await;
    let ttl = std::time::Duration::from_secs(60);
    let store = RedisDialogs::new(conn.clone(), "tgbot:ttl", Some(ttl));
    dialogs(store).await;
}

async fn dedup(store: &impl tgbot_rs::storage::DedupStore) {
    assert!(!store.contains(1, 5).await.unwrap());
    store.insert(1, 5).await.unwrap();
    store.insert(1, 5).await.unwrap();
    assert!(store.contains(1, 5).await.unwrap());
    assert!(!store.contains(2, 5).await.unwrap());
}
#[cfg(feature = "postgres")]
#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn postgres_dedup() {
    use std::time::Duration;
    use tgbot_rs::storage::PostgresDedup;
    let client = postgres().await;
    client.batch_execute(PostgresDedup::SCHEMA).await.unwrap();
    let store = PostgresDedup::new(client, "test").await.unwrap();
    store.purge(Duration::ZERO).await.unwrap();
    dedup(&store).await;
    assert_eq!(store.purge(Duration::from_secs(60)).await.unwrap(), 0);
    assert_eq!(store.purge(Duration::ZERO).await.unwrap(), 1);
}
#[cfg(feature = "redis")]
#[tokio::test]
#[ignore = "requires disposable Redis"]
async fn redis_dedup() {
    use tgbot_rs::storage::RedisDedup;
    let mut conn = redis_connection().await;
    let _: () = redis::cmd("DEL")
        .arg("tgbot:seen:1:5")
        .query_async(&mut conn)
        .await
        .unwrap();
    let ttl = std::time::Duration::from_secs(60);
    dedup(&RedisDedup::new(conn.clone(), "tgbot:seen", ttl)).await;
    let left: i64 = redis::cmd("TTL")
        .arg("tgbot:seen:1:5")
        .query_async(&mut conn)
        .await
        .unwrap();
    assert!((1..=60).contains(&left));
}

async fn broadcasts(store: impl tgbot_rs::broadcast::BroadcastStore) {
    use tgbot_rs::broadcast::{Outcome, Summary};
    // A fresh name per run keeps repeated runs independent.
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let name = &started.as_nanos().to_string();
    assert_eq!(store.summary(name).await.unwrap(), Summary::default());
    assert!(store.pending(name, 10).await.unwrap().is_empty());
    let chats: Vec<i64> = (-1200..1200).collect();
    store.add(name, &chats).await.unwrap();
    let page = store.pending(name, 100).await.unwrap();
    let unique: std::collections::HashSet<_> = page.iter().collect();
    assert_eq!(unique.len(), 100);
    for (chat, outcome) in [
        (-5, Outcome::Sent),
        (6, Outcome::Blocked),
        (7, Outcome::Failed(400)),
        (8, Outcome::Unknown),
    ] {
        store.record(name, chat, outcome).await.unwrap();
    }
    store.add(name, &chats).await.unwrap();
    let expected = Summary {
        pending: 2396,
        sent: 1,
        blocked: 1,
        failed: 1,
        unknown: 1,
    };
    assert_eq!(store.summary(name).await.unwrap(), expected);
    assert_eq!(store.blocked(name).await.unwrap(), [6]);
    let rest = store.pending(name, 5000).await.unwrap();
    assert!(rest.len() == 2396 && !rest.contains(&6));
}
#[cfg(feature = "postgres")]
#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn postgres_broadcasts() {
    use tgbot_rs::broadcast::PostgresBroadcasts;
    let client = postgres().await;
    let schema = PostgresBroadcasts::SCHEMA;
    client.batch_execute(schema).await.unwrap();
    broadcasts(PostgresBroadcasts::new(client, "test").await.unwrap()).await;
}
#[cfg(feature = "redis")]
#[tokio::test]
#[ignore = "requires disposable Redis"]
async fn redis_broadcasts() {
    use tgbot_rs::broadcast::RedisBroadcasts;
    broadcasts(RedisBroadcasts::new(redis_connection().await, "tgbot:cast")).await;
}
