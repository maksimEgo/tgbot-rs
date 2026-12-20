//! Bounded, ordered batching for multi-bot offset stores.
use super::OffsetStore;
use futures_util::future::BoxFuture;
use std::{collections::HashMap, io, time::Duration};
use tokio::{
    sync::{mpsc, oneshot},
    time::{Instant, timeout_at},
};

/// Operations run serially on a single task. Loads must return one value per
/// requested ID in input order. A successful write covers the entire batch.
pub trait BatchStore: Send + 'static {
    fn load_many(
        &mut self,
        ids: &[i64],
    ) -> impl Future<Output = io::Result<Vec<Option<i64>>>> + Send;
    fn save_many(&mut self, rows: &[(i64, i64)]) -> impl Future<Output = io::Result<()>> + Send;
}

#[derive(Clone, Copy, Debug)]
pub struct BatchConfig {
    pub max_batch: usize,
    pub capacity: usize,
    /// Additional collection time after the first request. Zero only drains ready work.
    pub linger: Duration,
}
impl Default for BatchConfig {
    fn default() -> Self {
        Self {
            max_batch: 256,
            capacity: 4096,
            linger: Duration::ZERO,
        }
    }
}

struct Request {
    id: i64,
    next: Option<i64>,
    reply: oneshot::Sender<io::Result<Option<i64>>>,
}

/// One bounded FIFO shared by all clones. Dropping a caller after enqueue
/// does not cancel the write. A subsequent load waits for earlier writes.
#[derive(Clone)]
pub struct BatchedOffsets(mpsc::Sender<Request>);

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "invalid offset or batch parameters",
    )
}
fn closed() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "offset worker closed")
}

impl BatchedOffsets {
    /// Start in a Tokio runtime. Share the same instance between bots.
    pub fn new(store: impl BatchStore, cfg: BatchConfig) -> io::Result<Self> {
        if cfg.max_batch == 0
            || cfg.max_batch > cfg.capacity
            || cfg.capacity > tokio::sync::Semaphore::MAX_PERMITS
            || Instant::now().checked_add(cfg.linger).is_none()
        {
            return Err(invalid());
        }
        let handle = tokio::runtime::Handle::try_current().map_err(io::Error::other)?;
        let (tx, rx) = mpsc::channel(cfg.capacity);
        handle.spawn(run(store, cfg, rx));
        Ok(Self(tx))
    }
    async fn request(&self, id: i64, next: Option<i64>) -> io::Result<Option<i64>> {
        if id <= 0 || next.is_some_and(|n| n <= 0) {
            return Err(invalid());
        }
        let (reply, rx) = oneshot::channel();
        self.0
            .send(Request { id, next, reply })
            .await
            .map_err(|_| closed())?;
        rx.await.map_err(|_| closed())?
    }
}
impl OffsetStore for BatchedOffsets {
    fn load(&self, id: i64) -> BoxFuture<'_, io::Result<Option<i64>>> {
        Box::pin(self.request(id, None))
    }
    fn save(&self, id: i64, next: i64) -> BoxFuture<'_, io::Result<()>> {
        Box::pin(async move { self.request(id, Some(next)).await.map(|_| ()) })
    }
}

async fn run(mut store: impl BatchStore, cfg: BatchConfig, mut rx: mpsc::Receiver<Request>) {
    let mut batch = Vec::new();
    let mut pending = None;
    loop {
        let first = match pending.take() {
            Some(r) => r,
            None => match rx.recv().await {
                Some(r) => r,
                None => break,
            },
        };
        let writing = first.next.is_some();
        batch.push(first);
        let deadline = Instant::now() + cfg.linger;
        while batch.len() < cfg.max_batch {
            let req = match rx.try_recv() {
                Ok(r) => r,
                Err(_) if cfg.linger.is_zero() => break,
                Err(_) => match timeout_at(deadline, rx.recv()).await {
                    Ok(Some(r)) => r,
                    _ => break,
                },
            };
            if req.next.is_some() != writing {
                pending = Some(req);
                break;
            }
            batch.push(req);
        }
        let outcome = if writing {
            // Last queued value for a bot wins. SQL upsert also requires unique keys.
            let rows: HashMap<_, _> = batch.iter().map(|r| (r.id, r.next.unwrap())).collect();
            let rows: Vec<_> = rows.into_iter().collect();
            store.save_many(&rows).await.map(|_| None)
        } else {
            let ids: Vec<_> = batch.iter().map(|r| r.id).collect();
            store.load_many(&ids).await.and_then(|values| {
                if values.len() != ids.len() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "wrong offset count",
                    ));
                }
                Ok(Some(values))
            })
        };
        for (i, r) in batch.drain(..).enumerate() {
            let result = match &outcome {
                Ok(Some(values)) if values[i].is_some_and(|v| v <= 0) => Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid stored offset",
                )),
                Ok(Some(values)) => Ok(values[i]),
                Ok(None) => Ok(None),
                Err(e) => Err(io::Error::new(e.kind(), e.to_string())),
            };
            let _ = r.reply.send(result);
        }
    }
}
