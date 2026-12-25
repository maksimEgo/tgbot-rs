//! One HTTP endpoint for many bots, with registration at runtime.
use crate::{
    Bot, Client, Error,
    incoming::Incoming,
    methods::{DeleteWebhook, SetWebhook},
    router::Router,
    webhook::authorized,
};
use axum::{
    body::to_bytes,
    extract::{Path, Request},
    http::StatusCode,
    routing::post,
};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed, Ordering::SeqCst},
    },
    time::Duration,
};
use tokio::sync::{Semaphore, SemaphorePermit};

#[derive(Clone, Copy, Debug)]
pub struct WebhookConfig {
    pub max_bots: usize,
    /// Request body limit in bytes.
    pub max_body: usize,
    /// Updates accepted at once across all bots. Excess requests get HTTP 503,
    /// and Telegram repeats them later.
    pub max_handlers: usize,
    /// The same limit for one bot, so a busy bot cannot take every slot.
    pub max_per_bot: usize,
    /// How long `shutdown` waits for accepted updates.
    pub drain_timeout: Duration,
}
impl Default for WebhookConfig {
    fn default() -> Self {
        Self {
            max_bots: 10_000,
            max_body: 2 * 1024 * 1024,
            max_handlers: 256,
            max_per_bot: 32,
            drain_timeout: Duration::from_secs(30),
        }
    }
}

/// Totals since registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct WebhookStatus {
    pub id: i64,
    /// Acknowledged with HTTP 200, including skipped and undecodable updates.
    pub handled: u64,
    /// Handler errors and panics. Telegram repeats these updates.
    pub failed: u64,
    /// Refused because of a concurrency limit.
    pub rejected: u64,
    pub undecodable: u64,
    pub in_flight: usize,
    /// Age of the latest dated event on arrival. See `Status::lag`.
    pub lag: Option<Duration>,
}

struct Entry {
    bot: Bot,
    secret: String,
    router: Router,
    slots: Semaphore,
    handled: AtomicU64,
    failed: AtomicU64,
    rejected: AtomicU64,
    undecodable: AtomicU64,
    lag: Mutex<Option<Duration>>,
}

struct Shared {
    client: Client,
    config: WebhookConfig,
    bots: RwLock<HashMap<i64, Arc<Entry>>>,
    slots: Semaphore,
    closed: AtomicBool,
}

/// Webhook counterpart of `MultiBotManager`. Clones share the registry, so bots can be
/// added and removed while the server runs. Idle bots take no connections or slots.
///
/// Mount `router` behind an HTTPS proxy. Each bot is served at `POST /{bot_id}` and has
/// its own secret.
#[derive(Clone)]
pub struct WebhookManager(Arc<Shared>);

impl WebhookManager {
    pub fn new(client: Client, config: WebhookConfig) -> Result<Self, Error> {
        if config.max_bots == 0
            || config.max_body == 0
            || [config.max_handlers, config.max_per_bot]
                .iter()
                .any(|n| !(1..=Semaphore::MAX_PERMITS.min(u32::MAX as usize)).contains(n))
        {
            return Err(Error::Invalid("webhook manager configuration"));
        }
        Ok(Self(Arc::new(Shared {
            client,
            config,
            bots: RwLock::default(),
            slots: Semaphore::new(config.max_handlers),
            closed: AtomicBool::new(false),
        })))
    }

    /// Accept updates for a bot and return its ID. Does not contact Telegram.
    /// Call `connect` afterwards unless the webhook is already set.
    pub fn add(
        &self,
        token: &str,
        secret: &str,
        setup: impl FnOnce(Bot) -> Router,
    ) -> Result<i64, Error> {
        if !crate::valid_secret(secret) {
            return Err(Error::Invalid("webhook secret"));
        }
        let bot = self.0.client.bot(token)?;
        let router = setup(bot.clone());
        if !router.matches_bot(&bot) {
            return Err(Error::Invalid("router bot mismatch"));
        }
        let id = bot.id();
        let mut bots = self.0.bots.write().unwrap();
        if self.0.closed.load(SeqCst) {
            return Err(Error::Invalid("manager closed"));
        }
        if bots.contains_key(&id) {
            return Err(Error::Invalid("duplicate bot id"));
        }
        if bots.len() >= self.0.config.max_bots {
            return Err(Error::Invalid("bot limit reached"));
        }
        let entry = Entry {
            bot,
            secret: secret.into(),
            router,
            slots: Semaphore::new(self.0.config.max_per_bot),
            handled: AtomicU64::new(0),
            failed: AtomicU64::new(0),
            rejected: AtomicU64::new(0),
            undecodable: AtomicU64::new(0),
            lag: Mutex::new(None),
        };
        bots.insert(id, Arc::new(entry));
        Ok(id)
    }

    /// Stop accepting updates for a bot. Accepted updates finish in the background.
    /// Telegram keeps sending to the URL until `disconnect` is called first.
    pub fn remove(&self, id: i64) -> Option<WebhookStatus> {
        let entry = self.0.bots.write().unwrap().remove(&id)?;
        Some(self.snapshot(&entry))
    }

    /// Call setWebhook with `{public_url}/{bot_id}` and the registered secret.
    /// Use `configure` for allowed_updates, max_connections and other options.
    /// Self-signed certificates need a separate multipart request.
    pub async fn connect(
        &self,
        id: i64,
        public_url: &str,
        configure: impl FnOnce(SetWebhook) -> SetWebhook,
    ) -> Result<(), Error> {
        let entry = self.entry(id).ok_or(Error::Invalid("unknown bot id"))?;
        let mut request = configure(SetWebhook::new(String::new()));
        request.url = format!("{}/{id}", public_url.trim_end_matches('/'));
        request.secret_token = Some(entry.secret.clone());
        entry.bot.execute(request).await?;
        Ok(())
    }

    /// Call deleteWebhook. Pending updates stay available for polling.
    pub async fn disconnect(&self, id: i64) -> Result<(), Error> {
        let entry = self.entry(id).ok_or(Error::Invalid("unknown bot id"))?;
        entry.bot.execute(DeleteWebhook::default()).await?;
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.0.bots.read().unwrap().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn status(&self, id: i64) -> Option<WebhookStatus> {
        self.entry(id).map(|entry| self.snapshot(&entry))
    }
    pub fn statuses(&self) -> Vec<WebhookStatus> {
        let bots = self.0.bots.read().unwrap();
        bots.values().map(|entry| self.snapshot(entry)).collect()
    }

    /// Refuse new updates with HTTP 503 and wait for accepted ones. Returns false if
    /// some handlers were still running at the deadline. They are not cancelled.
    /// Webhooks stay registered, so Telegram delivers the rest after a restart.
    pub async fn shutdown(&self) -> bool {
        self.0.closed.store(true, SeqCst);
        let all = self.0.slots.acquire_many(self.0.config.max_handlers as u32);
        tokio::time::timeout(self.0.config.drain_timeout, all)
            .await
            .is_ok()
    }

    /// The service to mount. It reflects later registrations.
    pub fn router(&self) -> axum::Router {
        let manager = self.clone();
        axum::Router::new().route(
            "/{id}",
            post(move |Path(id): Path<String>, request: Request| {
                let manager = manager.clone();
                async move { manager.receive(&id, request).await }
            }),
        )
    }

    fn entry(&self, id: i64) -> Option<Arc<Entry>> {
        self.0.bots.read().unwrap().get(&id).cloned()
    }

    fn snapshot(&self, entry: &Entry) -> WebhookStatus {
        WebhookStatus {
            id: entry.bot.id(),
            handled: entry.handled.load(Relaxed),
            failed: entry.failed.load(Relaxed),
            rejected: entry.rejected.load(Relaxed),
            undecodable: entry.undecodable.load(Relaxed),
            in_flight: self.0.config.max_per_bot - entry.slots.available_permits(),
            lag: *entry.lag.lock().unwrap(),
        }
    }

    async fn receive(self, id: &str, request: Request) -> StatusCode {
        // Unknown bots look like a wrong secret, so the registry cannot be probed.
        let Some(entry) = id.parse().ok().and_then(|id| self.entry(id)) else {
            return StatusCode::UNAUTHORIZED;
        };
        if !authorized(request.headers(), &entry.secret) {
            return StatusCode::UNAUTHORIZED;
        }
        // The task owns the registry handles and both slots. It outlives a disconnect.
        let limit = self.0.config.max_body;
        let task = tokio::spawn(async move {
            let Some(_slots) = self.admit(&entry) else {
                entry.rejected.fetch_add(1, Relaxed);
                return StatusCode::SERVICE_UNAVAILABLE;
            };
            let Ok(body) = to_bytes(request.into_body(), limit).await else {
                return StatusCode::PAYLOAD_TOO_LARGE;
            };
            let Ok(update) = Incoming::parse(&body) else {
                return StatusCode::BAD_REQUEST;
            };
            entry.handle(update).await
        });
        task.await.unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
    }

    // Check the flag after taking a slot: shutdown then either waits or is noticed.
    fn admit<'a>(&'a self, entry: &'a Entry) -> Option<[SemaphorePermit<'a>; 2]> {
        let own = entry.slots.try_acquire().ok()?;
        let shared = self.0.slots.try_acquire().ok()?;
        (!self.0.closed.load(SeqCst)).then_some([own, shared])
    }
}

impl Entry {
    async fn handle(&self, update: Incoming) -> StatusCode {
        // Counts a panic as a failure as well.
        struct Outcome<'a>(&'a Entry, bool);
        impl Drop for Outcome<'_> {
            fn drop(&mut self) {
                let counter = if self.1 {
                    &self.0.handled
                } else {
                    &self.0.failed
                };
                counter.fetch_add(1, Relaxed);
            }
        }
        match &update {
            Incoming::Typed(update) => {
                if let Some(lag) = super::lag(update) {
                    *self.lag.lock().unwrap() = Some(lag);
                }
            }
            Incoming::Raw(..) => {
                self.undecodable.fetch_add(1, Relaxed);
            }
        }
        let mut outcome = Outcome(self, false);
        match self.router.accept(update).await {
            Ok(()) => {
                outcome.1 = true;
                StatusCode::OK
            }
            Err(_error) => {
                event!(warn, bot_id = self.bot.id(), error = %_error, "webhook update failed");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        }
    }
}
