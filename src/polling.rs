//! Long polling with bounded delivery and explicit acknowledgement.
use crate::{
    Bot, Error,
    incoming::{DecodeHook, Incoming},
    methods::GetUpdates,
    types::Update,
};
use futures_util::future::{Either, select};
use std::{pin::pin, time::Duration};

pub use crate::RawUpdate;

pub struct Poller {
    bot: Bot,
    request: GetUpdates,
    timeout: Duration,
    undecodable: DecodeHook,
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
            undecodable: DecodeHook::default(),
        })
    }

    /// Handle updates that do not match this version's typed model in `batch` and `run`.
    /// Return Ok(()) to skip and acknowledge, or Err to stop before the update.
    /// By default they are skipped. Router methods use `Router::on_decode_error`.
    #[must_use]
    pub fn on_decode_error<F, Fut>(mut self, hook: F) -> Self
    where
        F: Fn(RawUpdate, Error) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.undecodable = DecodeHook::new(hook);
        self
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
        self.dispatch_typed(updates, &mut handler).await
    }

    /// Fetch a batch while retaining every event exactly as received.
    pub async fn batch_raw<F, Fut>(&mut self, mut handler: F) -> Result<usize, Error>
    where
        F: FnMut(RawUpdate) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        let updates = self.fetch_raw().await?;
        self.dispatch_raw(updates, &mut handler).await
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
    pub(crate) async fn fetch_updates(&self) -> Result<Vec<Incoming>, Error> {
        self.fetch().await
    }

    #[cfg(feature = "multibot")]
    pub(crate) fn resume_at(&mut self, offset: Option<i64>) {
        self.request.offset = offset;
    }

    async fn fetch(&self) -> Result<Vec<Incoming>, Error> {
        let (status, bytes) = self
            .bot
            .request_bytes(&self.request, Some(self.timeout))
            .await?;
        Incoming::page(status, &bytes)
    }

    async fn fetch_raw(&self) -> Result<Vec<RawUpdate>, Error> {
        self.bot.send_json(&self.request, Some(self.timeout)).await
    }

    async fn dispatch_typed<F, Fut>(
        &mut self,
        updates: Vec<Incoming>,
        handler: &mut F,
    ) -> Result<usize, Error>
    where
        F: FnMut(Update) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        let count = updates.len();
        for update in updates {
            let next = update.id().checked_add(1).ok_or(Error::InvalidResponse)?;
            match update {
                Incoming::Typed(update) => handler(update).await?,
                Incoming::Raw(raw, err) => self.undecodable.handle(raw, err).await?,
            }
            self.request.offset = Some(next);
        }
        Ok(count)
    }

    async fn dispatch_raw<F, Fut>(
        &mut self,
        updates: Vec<RawUpdate>,
        handler: &mut F,
    ) -> Result<usize, Error>
    where
        F: FnMut(RawUpdate) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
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

    /// Back off on network failures, 5xx and Telegram flood control. Handler errors
    /// are returned directly so an application can decide how to recover.
    pub async fn run<F, Fut>(&mut self, handler: F) -> Result<(), Error>
    where
        F: FnMut(Update) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        self.run_until(handler, std::future::pending()).await
    }

    /// Run until `stop` resolves. A pending poll or backoff is interrupted at once. A page
    /// already received is finished first, then its offset is confirmed to Telegram, so
    /// a restarted process does not replay it. Returns an error if confirmation fails.
    /// Wrap the call in a timeout to bound slow handlers.
    pub async fn run_until<F, Fut>(
        &mut self,
        mut handler: F,
        stop: impl Future<Output = ()>,
    ) -> Result<(), Error>
    where
        F: FnMut(Update) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        let mut stop = pin!(stop);
        while let Some(updates) = self.next_page(stop.as_mut()).await? {
            self.dispatch_typed(updates, &mut handler).await?;
        }
        self.confirm().await
    }

    /// None once `stop` resolves.
    async fn next_page(
        &self,
        stop: impl Future<Output = ()> + Unpin,
    ) -> Result<Option<Vec<Incoming>>, Error> {
        match select(stop, pin!(self.retry(|| self.fetch()))).await {
            Either::Left(_) => Ok(None),
            Either::Right((page, _)) => page.map(Some),
        }
    }

    /// Telegram forgets updates below the offset of the latest getUpdates call.
    async fn confirm(&self) -> Result<(), Error> {
        let Some(offset) = self.request.offset else {
            return Ok(());
        };
        let request = GetUpdates::default().offset(offset).limit(1).timeout(0);
        let _: Vec<RawUpdate> = self
            .bot
            .send_json(&request, Some(Duration::from_secs(10)))
            .await?;
        Ok(())
    }

    /// Continuous polling for durable queues or forward-compatible routing.
    pub async fn run_raw<F, Fut>(&mut self, mut handler: F) -> Result<(), Error>
    where
        F: FnMut(RawUpdate) -> Fut,
        Fut: Future<Output = Result<(), Error>>,
    {
        loop {
            let updates = self.retry(|| self.fetch_raw()).await?;
            self.dispatch_raw(updates, &mut handler).await?;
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
        self.run_router_until(router, std::future::pending()).await
    }

    /// Continuous routing until `stop` resolves, with the guarantees of `run_until`.
    #[cfg(feature = "router")]
    pub async fn run_router_until(
        &mut self,
        router: &crate::router::Router,
        stop: impl Future<Output = ()>,
    ) -> Result<(), Error> {
        if !router.matches_bot(&self.bot) {
            return Err(Error::Invalid("router bot mismatch"));
        }
        let mut stop = pin!(stop);
        while let Some(updates) = self.next_page(stop.as_mut()).await? {
            router
                .dispatch_page(updates, &mut self.request.offset)
                .await?;
        }
        self.confirm().await
    }

    async fn retry<T, Fut>(&self, fetch: impl Fn() -> Fut) -> Result<Vec<T>, Error>
    where
        Fut: Future<Output = Result<Vec<T>, Error>>,
    {
        let mut backoff = 1;
        loop {
            match fetch().await {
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
