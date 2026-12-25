//! Supervise independent long-polling bots on a shared Tokio runtime.
//! Mutate the registry from one control task. Workers continue during registration
//! and shutdown. Call shutdown explicitly to drain work before dropping the manager.
#[cfg(any(feature = "postgres", feature = "redis"))]
mod database;
#[cfg(feature = "postgres")]
pub use database::PostgresOffsets;
#[cfg(feature = "redis")]
pub use database::RedisOffsets;
mod batch;
pub use batch::{BatchConfig, BatchStore, BatchedOffsets};
mod offsets;
pub use offsets::{FileOffsets, OffsetStore};
#[cfg(feature = "webhook")]
mod webhook;
mod worker;
use crate::{Bot, Client, Error, methods::GetUpdates, polling::Poller, router::Router};
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::{
    sync::{Semaphore, watch},
    time::Instant,
};
#[cfg(feature = "webhook")]
pub use webhook::{WebhookConfig, WebhookManager, WebhookStatus};
use worker::Worker;

/// Age of an event that carries a date, by the local clock.
fn lag(update: &crate::types::Update) -> Option<Duration> {
    let sent = Duration::from_secs(crate::router::sent_at(update)?.max(0) as u64);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    Some(now.saturating_sub(sent))
}

/// Fleet budgets. Long polling occupies one poll slot for the duration of getUpdates.
/// Use Router::with_concurrency for a separate per-bot handler budget.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub max_bots: usize,
    /// An idle bot holds its slot for the whole poll timeout, 30 seconds by default.
    /// With more bots than slots, each bot waits about `bots / max_polls * timeout`
    /// between polls: 10,000 idle bots on 1024 slots wait up to five minutes. Raise the
    /// limit together with the open file limit, shorten the poll timeout, or use
    /// `WebhookManager`.
    pub max_polls: usize,
    pub max_handlers: usize,
    /// One shared deadline for all bots on shutdown, also used for individual stops.
    pub drain_timeout: Duration,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            max_bots: 10_000,
            max_polls: 1024,
            max_handlers: 256,
            drain_timeout: Duration::from_secs(30),
        }
    }
}

/// Sanitized worker outcome. No tokens, URLs, user messages or raw API errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Api(i64),
    Http(u16),
    Transport,
    InvalidResponse,
    Handler,
    Panic,
    OffsetLoad,
    OffsetSave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Waiting,
    Polling,
    Handling,
    Backoff { reason: Failure, delay: Duration },
    Stopped,
    Aborted,
    Failed(Failure),
}

/// Snapshot for a bot ID. Offset is the next update to request, not durable storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub id: i64,
    pub pool: usize,
    pub state: State,
    pub offset: Option<i64>,
    /// Number of committed updates, including ignored and filtered events.
    pub committed: u64,
    /// Repeated updates skipped before dispatch.
    pub duplicates: u64,
    /// Updates that did not match the typed model. See Router::on_decode_error.
    pub undecodable: u64,
    /// Age of the latest dated event when its handler was scheduled. Callbacks have no
    /// date. Resolution is one second and depends on the local clock.
    pub lag: Option<Duration>,
    pub retries: u64,
    pub restarts: u64,
}

/// A latest-value subscription. Intermediate transitions may be coalesced.
#[derive(Clone)]
pub struct Monitor(watch::Receiver<Status>);
impl Monitor {
    pub fn snapshot(&self) -> Status {
        *self.0.borrow()
    }
    /// Returns None after removal or shutdown once the last snapshot was read.
    pub async fn changed(&mut self) -> Option<Status> {
        self.0.changed().await.ok()?;
        Some(*self.0.borrow_and_update())
    }
}

pub struct MultiBotManager {
    clients: Vec<Client>,
    loads: Vec<usize>,
    config: Config,
    bots: HashMap<i64, Worker>,
    polls: Arc<Semaphore>,
    handlers: Arc<Semaphore>,
    closed: bool,
    store: Option<Arc<dyn OffsetStore>>,
}
impl MultiBotManager {
    pub fn new(client: Client, config: Config) -> Result<Self, Error> {
        Self::with_clients(vec![client], config)
    }
    /// Distribute new registrations across the least populated clients.
    /// Supply independent pools pointing to equivalent trusted Bot API endpoints.
    pub fn with_clients(clients: Vec<Client>, config: Config) -> Result<Self, Error> {
        if clients.is_empty()
            || config.max_bots == 0
            || [config.max_polls, config.max_handlers]
                .iter()
                .any(|n| !(1..=Semaphore::MAX_PERMITS).contains(n))
            || Instant::now().checked_add(config.drain_timeout).is_none()
        {
            return Err(Error::Invalid("multibot configuration"));
        }
        Ok(Self {
            loads: vec![0; clients.len()],
            clients,
            config,
            bots: HashMap::new(),
            polls: Arc::new(Semaphore::new(config.max_polls)),
            handlers: Arc::new(Semaphore::new(config.max_handlers)),
            closed: false,
            store: None,
        })
    }
    /// Enable persistence before registering bots. Saved offsets take priority
    /// over the initial GetUpdates offset. Removal does not delete saved offsets.
    pub fn set_offset_store(&mut self, store: Arc<dyn OffsetStore>) -> Result<(), Error> {
        if self.closed || !self.is_empty() {
            return Err(Error::Invalid("configure offsets before registration"));
        }
        self.store = Some(store);
        Ok(())
    }
    pub fn len(&self) -> usize {
        self.bots.len()
    }
    pub fn is_empty(&self) -> bool {
        self.bots.is_empty()
    }
    pub fn status(&self, id: i64) -> Option<Status> {
        self.bots.get(&id).map(Worker::status)
    }
    pub fn statuses(&self) -> impl Iterator<Item = Status> + '_ {
        self.bots.values().map(Worker::status)
    }
    pub fn monitor(&self, id: i64) -> Option<Monitor> {
        self.bots.get(&id).map(|w| Monitor(w.status.subscribe()))
    }

    /// Register and start a bot. Returns its numeric token prefix. Authentication is
    /// asynchronous, so inspect the monitor for permanent polling failures.
    pub fn add(&mut self, token: &str, setup: impl FnOnce(Bot) -> Router) -> Result<i64, Error> {
        self.add_with(token, GetUpdates::default(), setup)
    }
    pub fn add_with(
        &mut self,
        token: &str,
        config: GetUpdates,
        setup: impl FnOnce(Bot) -> Router,
    ) -> Result<i64, Error> {
        if self.closed {
            return Err(Error::Invalid("manager closed"));
        }
        let id = token
            .split_once(':')
            .and_then(|(id, _)| id.parse::<i64>().ok())
            .filter(|id| *id > 0)
            .ok_or(Error::Token)?;
        if self.bots.contains_key(&id) {
            return Err(Error::Invalid("duplicate bot id"));
        }
        if self.len() >= self.config.max_bots {
            return Err(Error::Invalid("bot limit reached"));
        }
        let pool = self
            .loads
            .iter()
            .enumerate()
            .min_by_key(|(_, n)| **n)
            .unwrap()
            .0;
        let bot = self.clients[pool].bot(token)?;
        let poller = Poller::new(bot.clone(), config.clone())?;
        let mut router = setup(bot.clone());
        if !router.matches_bot(&bot) {
            return Err(Error::Invalid("router bot mismatch"));
        }
        router.fleet_slots = Some(self.handlers.clone());
        let (status, _) = watch::channel(Status {
            id,
            pool,
            state: State::Waiting,
            offset: config.offset,
            committed: 0,
            duplicates: 0,
            undecodable: 0,
            lag: None,
            retries: 0,
            restarts: 0,
        });
        let mut worker = Worker::new(bot, config, router, status);
        worker.launch(poller, self.polls.clone(), self.store.clone())?;
        self.bots.insert(id, worker);
        self.loads[pool] += 1;
        Ok(id)
    }

    fn get(&mut self, id: i64) -> Result<&mut Worker, Error> {
        self.bots
            .get_mut(&id)
            .ok_or(Error::Invalid("unknown bot id"))
    }
    /// Interrupt pending polls and backoff immediately. Drain any accepted page.
    pub async fn stop(&mut self, id: i64) -> Result<Status, Error> {
        let deadline = Instant::now() + self.config.drain_timeout;
        let worker = self.get(id)?;
        worker.signal();
        Ok(worker.join(deadline).await)
    }

    /// Stop an active worker before starting a fresh one at its committed offset.
    pub async fn restart(&mut self, id: i64) -> Result<(), Error> {
        if self.closed {
            return Err(Error::Invalid("manager closed"));
        }
        let last = self.stop(id).await?;
        let polls = self.polls.clone();
        let store = self.store.clone();
        let worker = self.get(id)?;
        let mut config = worker.config.clone();
        config.offset = last.offset;
        let poller = Poller::new(worker.bot.clone(), config)?;
        worker.launch(poller, polls, store)
    }

    /// Stop, release the registration and return its final snapshot.
    pub async fn remove(&mut self, id: i64) -> Result<Status, Error> {
        let last = self.stop(id).await?;
        self.bots.remove(&id);
        self.loads[last.pool] -= 1;
        Ok(last)
    }

    /// Close registration permanently, signal every bot before waiting, and return
    /// final snapshots. The deadline bounds cooperative async work, not blocking code.
    pub async fn shutdown(&mut self) -> Vec<Status> {
        self.closed = true;
        let deadline = Instant::now() + self.config.drain_timeout;
        for w in self.bots.values_mut() {
            w.signal();
        }
        let mut result = futures_util::future::join_all(
            self.bots.values_mut().map(|worker| worker.join(deadline)),
        )
        .await;
        self.bots.clear();
        self.loads.fill(0);
        result.sort_unstable_by_key(|s| s.id);
        result
    }
}
