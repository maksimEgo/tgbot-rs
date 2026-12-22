//! Long polling with bounded delivery and explicit acknowledgement.
use crate::{Bot, Error, methods::GetUpdates, types::Update};
use crate::{Raw, UpdateView};
use serde::{Deserialize, de::DeserializeOwned};
use std::time::Duration;

/// An owned event. Only the envelope ID must be known to this API version.
pub struct RawUpdate {
    pub update_id: i64,
    pub json: Raw,
}
impl RawUpdate {
    /// Route this event without allocating a full typed update.
    pub fn compact(&self) -> Result<crate::UpdateRef<'_>, Error> {
        Ok(serde_json::from_str(self.json.get())?)
    }

    /// Borrow known payloads without constructing the nested Telegram objects.
    pub fn view(&self) -> Result<UpdateView<'_>, Error> {
        Ok(serde_json::from_str(self.json.get())?)
    }
}

impl<'de> Deserialize<'de> for RawUpdate {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Id {
            update_id: i64,
        }
        let json = Raw::deserialize(d)?;
        let Id { update_id } =
            serde_json::from_str(json.get()).map_err(serde::de::Error::custom)?;
        Ok(Self { update_id, json })
    }
}

trait Event: DeserializeOwned {
    fn id(&self) -> i64;
}
impl Event for Update {
    fn id(&self) -> i64 {
        self.update_id
    }
}
impl Event for RawUpdate {
    fn id(&self) -> i64 {
        self.update_id
    }
}

pub struct Poller {
    bot: Bot,
    request: GetUpdates,
    timeout: Duration,
}

impl Poller {
    /// Only one poller should own a token. Disable any active webhook first.
    pub fn new(bot: Bot, mut config: GetUpdates) -> Result<Self, Error> {
        let seconds = *config.timeout.get_or_insert(30);
        if !(1..=100).contains(&config.limit.unwrap_or(100)) || !(0..=86400).contains(&seconds) {
            return Err(Error::Invalid("polling timeout or batch size"));
        }
        Ok(Self {
            bot,
            request: config,
            timeout: Duration::from_secs(seconds as u64 + 15),
        })
    }

    /// Next offset to send. Persist it if the application needs restart recovery.
    pub fn offset(&self) -> Option<i64> {
        self.request.offset
    }

    /// Fetch one batch. Stop on handler error and leave the failed event unconfirmed.
    /// Dropping the future cancels outstanding work. Handlers should be idempotent.
    pub async fn batch<F, Fut>(&mut self, mut handler: F) -> Result<usize, Error>
    where
        F: FnMut(Update) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        let updates = self.fetch().await?;
        self.dispatch(updates, &mut handler).await
    }

    /// Fetch a batch while retaining every event exactly as received.
    pub async fn batch_raw<F, Fut>(&mut self, mut handler: F) -> Result<usize, Error>
    where
        F: FnMut(RawUpdate) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        let updates = self.fetch().await?;
        self.dispatch(updates, &mut handler).await
    }

    /// Process only event identifiers. Every successful call to the handler acknowledges
    /// one event, including Other and Unknown. Reuse the same buffer between batches.
    pub async fn batch_keys<F, Fut>(
        &mut self,
        buffer: &mut crate::KeyBuffer,
        mut handler: F,
    ) -> Result<usize, Error>
    where
        F: FnMut(crate::EventKey) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        let (status, bytes) = self
            .bot
            .request_bytes(&self.request, Some(self.timeout))
            .await?;
        let keys = buffer.decode_response(status, &bytes)?;
        drop(bytes);
        for &key in keys {
            let next = key.update_id.checked_add(1).ok_or(Error::InvalidResponse)?;
            handler(key).await?;
            self.request.offset = Some(next);
        }
        Ok(keys.len())
    }

    /// Read a complete batch from one response buffer and route the common event types
    /// in one pass. Strings can be borrowed even across an await in the handler.
    pub async fn batch_routed<F>(&mut self, mut handler: F) -> Result<usize, Error>
    where
        F: for<'a> AsyncFnMut(crate::RoutedUpdate<'a>) -> Result<(), Error>,
    {
        let (status, bytes) = self
            .bot
            .request_bytes(&self.request, Some(self.timeout))
            .await?;
        let updates: Vec<crate::RoutedUpdate<'_>> = crate::decode(status, &bytes)?;
        let count = updates.len();
        for update in updates {
            let next = update
                .update_id
                .checked_add(1)
                .ok_or(Error::InvalidResponse)?;
            handler(update).await?;
            self.request.offset = Some(next);
        }
        Ok(count)
    }

    /// Overlap independent asynchronous handlers, committing only consecutive successes
    /// in delivery order. No tasks are detached. Later handlers may already have produced
    /// side effects when a handler fails or the caller cancels. Deduplicate by update ID.
    /// Use batch_routed for strict ordering or for stateful conversations.
    pub async fn batch_routed_concurrent<F>(
        &mut self,
        concurrency: usize,
        handler: F,
    ) -> Result<usize, Error>
    where
        F: for<'a> AsyncFn(crate::RoutedUpdate<'a>) -> Result<(), Error>,
    {
        use futures_util::{StreamExt, stream::FuturesOrdered};
        if !(1..=100).contains(&concurrency) {
            return Err(Error::Invalid("polling concurrency"));
        }
        let (status, bytes) = self
            .bot
            .request_bytes(&self.request, Some(self.timeout))
            .await?;
        let updates: Vec<crate::RoutedUpdate<'_>> = crate::decode(status, &bytes)?;
        let count = updates.len();
        let handler = &handler;
        let mut pending = FuturesOrdered::new();
        for update in updates {
            if pending.len() == concurrency {
                self.request.offset = Some(pending.next().await.ok_or(Error::InvalidResponse)??);
            }
            pending.push_back(async move {
                let next = update
                    .update_id
                    .checked_add(1)
                    .ok_or(Error::InvalidResponse)?;
                handler(update).await?;
                Ok::<_, Error>(next)
            });
        }
        while let Some(next) = pending.next().await {
            self.request.offset = Some(next?);
        }
        Ok(count)
    }

    #[cfg(feature = "multibot")]
    pub(crate) async fn fetch_updates(&self) -> Result<Vec<Update>, Error> {
        self.fetch().await
    }

    #[cfg(feature = "multibot")]
    pub(crate) fn resume_at(&mut self, offset: Option<i64>) {
        self.request.offset = offset;
    }

    async fn fetch<E: Event>(&self) -> Result<Vec<E>, Error> {
        self.bot.send_json(&self.request, Some(self.timeout)).await
    }

    async fn dispatch<E: Event, F, Fut>(
        &mut self,
        updates: Vec<E>,
        handler: &mut F,
    ) -> Result<usize, Error>
    where
        F: FnMut(E) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        let count = updates.len();
        for update in updates {
            let next = update.id().checked_add(1).ok_or(Error::InvalidResponse)?;
            handler(update).await?;
            self.request.offset = Some(next);
        }
        Ok(count)
    }

    /// Back off on network failures, 5xx and Telegram flood control. Handler errors
    /// are returned directly so an application can decide how to recover.
    pub async fn run<F, Fut>(&mut self, handler: F) -> Result<(), Error>
    where
        F: FnMut(Update) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        self.drive(handler).await
    }

    /// Continuous polling for durable queues or forward-compatible routing.
    pub async fn run_raw<F, Fut>(&mut self, handler: F) -> Result<(), Error>
    where
        F: FnMut(RawUpdate) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        self.drive(handler).await
    }

    async fn drive<E: Event, F, Fut>(&mut self, mut handler: F) -> Result<(), Error>
    where
        F: FnMut(E) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        loop {
            let updates = self.fetch_retry().await?;
            self.dispatch(updates, &mut handler).await?;
        }
    }

    /// Run one page with per-chat ordering. Only the successful prefix is acknowledged.
    /// Later updates in other chats can be replayed after an error. Deduplicate side effects.
    #[cfg(feature = "router")]
    pub async fn batch_router(&mut self, router: &crate::router::Router) -> Result<usize, Error> {
        if !router.matches_bot(&self.bot) {
            return Err(Error::Invalid("router bot mismatch"));
        }
        let updates = self.fetch().await?;
        router
            .dispatch_page(updates, &mut self.request.offset)
            .await
    }

    /// Continuous routing. Retries fetch failures only. Handler errors stop polling.
    #[cfg(feature = "router")]
    pub async fn run_router(&mut self, router: &crate::router::Router) -> Result<(), Error> {
        if !router.matches_bot(&self.bot) {
            return Err(Error::Invalid("router bot mismatch"));
        }
        loop {
            let updates = self.fetch_retry().await?;
            router
                .dispatch_page(updates, &mut self.request.offset)
                .await?;
        }
    }

    async fn fetch_retry<E: Event>(&self) -> Result<Vec<E>, Error> {
        let mut backoff = 1;
        loop {
            match self.fetch().await {
                Ok(updates) => {
                    if updates.is_empty() && self.request.timeout == Some(0) {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                    return Ok(updates);
                }
                Err(err) => {
                    let delay = retry_delay(&err, &mut backoff, Duration::ZERO).ok_or(err)?;
                    tokio::time::sleep(delay).await;
                }
            }
        }
    }
}

/// Respect explicit flood waits. Apply exponential backoff only to transient failures.
pub(crate) fn retry_delay(err: &Error, backoff: &mut u64, jitter: Duration) -> Option<Duration> {
    match err {
        Error::Api {
            code: 429,
            retry_after: Some(seconds),
            ..
        } if (0..=86400).contains(seconds) => Some(Duration::from_secs((*seconds).max(1) as u64)),
        Error::Transport(_)
        | Error::Io(_)
        | Error::Http(429 | 500..=599)
        | Error::Api {
            code: 429,
            retry_after: None,
            ..
        }
        | Error::Api {
            code: 500..=599, ..
        } => {
            let delay = Duration::from_secs(*backoff) + jitter;
            *backoff = (*backoff * 2).min(30);
            Some(delay)
        }
        _ => None,
    }
}
