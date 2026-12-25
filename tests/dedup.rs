#![cfg(feature = "router")]
use std::{
    num::NonZeroUsize,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tgbot_rs::{
    Bot, Error,
    storage::{DedupStore, MemoryDedup},
    types::Update,
};

fn update(id: i64) -> Update {
    serde_json::from_str(&format!(r#"{{"update_id":{id}}}"#)).unwrap()
}
fn store(capacity: usize) -> Arc<MemoryDedup> {
    Arc::new(MemoryDedup::new(NonZeroUsize::new(capacity).unwrap()))
}

#[tokio::test]
async fn failures_are_retried_and_successes_are_not() {
    let calls = Arc::new(AtomicUsize::new(0));
    let copy = calls.clone();
    let router = Bot::new("1:test")
        .unwrap()
        .router()
        .deduplicate(store(10))
        .fallback(move |_| {
            let n = copy.fetch_add(1, Ordering::SeqCst);
            async move {
                if n == 0 {
                    return Err(Error::InvalidResponse);
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
                Ok(())
            }
        });
    assert!(router.dispatch(update(1)).await.is_err());
    // Telegram repeats the delivery while the first attempt is still running.
    let (a, b) = tokio::join!(router.dispatch(update(1)), router.dispatch(update(1)));
    assert!(a.is_ok() && b.is_ok());
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    router.dispatch(update(2)).await.unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn memory_is_bounded_and_separates_bots() {
    let seen = store(2);
    for (bot, id) in [(1, 1), (1, 1), (2, 1), (1, 2)] {
        seen.insert(bot, id).await.unwrap();
    }
    assert!(!seen.contains(1, 1).await.unwrap());
    assert!(seen.contains(2, 1).await.unwrap());
    assert!(seen.contains(1, 2).await.unwrap());
    assert!(!seen.contains(2, 2).await.unwrap());
}
