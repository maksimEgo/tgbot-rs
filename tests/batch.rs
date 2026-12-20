#![cfg(feature = "multibot")]
use futures_util::FutureExt;
use std::{
    collections::HashMap,
    io,
    sync::{Arc, Mutex},
    time::Duration,
};
use tgbot_rs::multibot::{BatchConfig, BatchStore, BatchedOffsets, OffsetStore};
use tokio::sync::Notify;

#[derive(Default)]
struct Memory {
    rows: HashMap<i64, i64>,
    sizes: Arc<Mutex<Vec<usize>>>,
    gate: Option<Arc<Notify>>,
}
impl BatchStore for Memory {
    async fn load_many(&mut self, ids: &[i64]) -> io::Result<Vec<Option<i64>>> {
        if ids == [999] {
            return Ok(vec![]);
        }
        Ok(ids.iter().map(|id| self.rows.get(id).copied()).collect())
    }
    async fn save_many(&mut self, rows: &[(i64, i64)]) -> io::Result<()> {
        self.sizes.lock().unwrap().push(rows.len());
        if let Some(gate) = self.gate.take() {
            gate.notified().await;
        }
        if rows.iter().any(|r| r.0 == 999) {
            return Err(io::Error::other("test failure"));
        }
        self.rows.extend(rows.iter().copied());
        Ok(())
    }
}
#[tokio::test]
async fn grouping_order_and_failure_fanout() {
    let memory = Memory::default();
    let sizes = memory.sizes.clone();
    let store = BatchedOffsets::new(
        memory,
        BatchConfig {
            max_batch: 3,
            linger: Duration::from_millis(1),
            ..Default::default()
        },
    )
    .unwrap();
    let (a, b, c, d, e) = tokio::join!(biased;store.save(1,10),store.save(2,12),store.save(1,13),store.load(1),store.save(1,15));
    a.unwrap();
    b.unwrap();
    c.unwrap();
    e.unwrap();
    assert_eq!(d.unwrap(), Some(13));
    assert_eq!(store.load(1).await.unwrap(), Some(15));
    assert_eq!(*sizes.lock().unwrap(), [2, 1]);
    let (a, b) = tokio::join!(store.save(999, 7), store.save(2, 8));
    assert!(a.is_err() && b.is_err());
    assert_eq!(store.load(2).await.unwrap(), Some(12));
    assert!(store.load(999).await.is_err());
}
#[tokio::test]
async fn cancelled_waiter_does_not_cancel_queued_write() {
    let gate = Arc::new(Notify::new());
    let backend = Memory {
        gate: Some(gate.clone()),
        ..Default::default()
    };
    let store = BatchedOffsets::new(backend, BatchConfig::default()).unwrap();
    let mut save = store.save(1, 99);
    assert!((&mut save).now_or_never().is_none());
    drop(save);
    let mut read = store.load(1);
    assert!((&mut read).now_or_never().is_none());
    gate.notify_one();
    assert_eq!(read.await.unwrap(), Some(99));
}
#[tokio::test]
async fn validates_batch_bounds_and_ids() {
    for size in [0, 3] {
        assert!(
            BatchedOffsets::new(
                Memory::default(),
                BatchConfig {
                    max_batch: size,
                    capacity: 2,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }
    let store = BatchedOffsets::new(Memory::default(), BatchConfig::default()).unwrap();
    assert!(store.load(0).await.is_err());
    assert!(store.save(1, -1).await.is_err());
}
