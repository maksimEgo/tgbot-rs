//! Resumable mass messaging. Progress is stored per recipient.
#[cfg(any(feature = "postgres", feature = "redis"))]
mod database;
mod memory;
#[cfg(feature = "postgres")]
pub use database::PostgresBroadcasts;
#[cfg(feature = "redis")]
pub use database::RedisBroadcasts;
pub use memory::MemoryBroadcasts;

use crate::{Bot, Error, Request, limits::Policy, storage::StoreFuture};
use futures_util::{StreamExt, stream};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;

/// Final result for one recipient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    /// Error 403: the user blocked the bot, was deactivated, or the bot was removed.
    Blocked,
    /// Another Telegram error with its code, for example 400 for an unknown chat.
    Failed(i64),
    /// The connection failed after sending or Telegram returned 5xx. The message may
    /// have been delivered, so it is not repeated.
    Unknown,
}
#[cfg(any(feature = "postgres", feature = "redis"))]
impl Outcome {
    // Telegram error codes start at 400 and never collide with 0..=2.
    fn code(self) -> i64 {
        match self {
            Self::Sent => 0,
            Self::Blocked => 1,
            Self::Unknown => 2,
            Self::Failed(code) => code,
        }
    }
    fn from_code(code: i64) -> Self {
        match code {
            0 => Self::Sent,
            1 => Self::Blocked,
            2 => Self::Unknown,
            code => Self::Failed(code),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    pub pending: u64,
    pub sent: u64,
    pub blocked: u64,
    pub failed: u64,
    pub unknown: u64,
}
impl Summary {
    fn add(&mut self, outcome: Outcome, count: u64) {
        *match outcome {
            Outcome::Sent => &mut self.sent,
            Outcome::Blocked => &mut self.blocked,
            Outcome::Failed(_) => &mut self.failed,
            Outcome::Unknown => &mut self.unknown,
        } += count;
    }
}

/// Recipients and outcomes. Names must be unique per bot, message and audience.
pub trait BroadcastStore: Send + Sync + 'static {
    /// Add recipients. Known ones keep their outcome, so repeating the call is safe.
    fn add<'a>(&'a self, name: &'a str, chats: &'a [i64]) -> StoreFuture<'a, ()>;
    /// Up to `limit` distinct recipients without an outcome.
    fn pending<'a>(&'a self, name: &'a str, limit: usize) -> StoreFuture<'a, Vec<i64>>;
    fn record<'a>(&'a self, name: &'a str, chat: i64, outcome: Outcome) -> StoreFuture<'a, ()>;
    fn summary<'a>(&'a self, name: &'a str) -> StoreFuture<'a, Summary>;
    /// Recipients with `Outcome::Blocked`, to exclude from later audiences.
    fn blocked<'a>(&'a self, name: &'a str) -> StoreFuture<'a, Vec<i64>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    Running,
    Paused,
    Stopped,
}

/// Controls a running broadcast from another task. Requests in progress always finish.
#[derive(Debug, Clone)]
pub struct BroadcastHandle(Arc<watch::Sender<Control>>);
impl BroadcastHandle {
    pub fn pause(&self) {
        self.0.send_replace(Control::Paused);
    }
    /// Continue after `pause`, or allow another `run` after `stop`.
    pub fn resume(&self) {
        self.0.send_replace(Control::Running);
    }
    /// Make `run` return. The remaining recipients stay pending.
    pub fn stop(&self) {
        self.0.send_replace(Control::Stopped);
    }
}

/// One mailing. Run a given name in one process at a time.
///
/// An outcome is saved right after each request. A crash between the two can repeat
/// the messages that were in progress, at most `Policy::concurrency` of them.
pub struct Broadcast {
    bot: Bot,
    store: Arc<dyn BroadcastStore>,
    name: String,
    control: Arc<watch::Sender<Control>>,
}

/// Why the rest of a page is left pending.
enum Halt {
    Wait(Duration),
    Fail(Error),
}

impl Broadcast {
    /// Limits already attached with `Bot::with_limits` are kept and shared with other
    /// calls. Otherwise 25 messages per second are sent, 8 at a time.
    pub fn new(
        bot: Bot,
        store: Arc<dyn BroadcastStore>,
        name: impl Into<String>,
    ) -> Result<Self, Error> {
        let bot = if bot.limiter.is_some() {
            bot
        } else {
            bot.with_limits(Policy {
                concurrency: 8,
                bot_interval: Duration::from_millis(40),
                chat_interval: Duration::ZERO,
                retries: 3,
                max_retry_after: Duration::from_secs(300),
            })?
        };
        Ok(Self {
            bot,
            store,
            name: name.into(),
            control: Arc::new(watch::Sender::new(Control::Running)),
        })
    }

    pub fn handle(&self) -> BroadcastHandle {
        BroadcastHandle(self.control.clone())
    }
    pub async fn summary(&self) -> Result<Summary, Error> {
        Ok(self.store.summary(&self.name).await?)
    }

    /// Send to every pending recipient. `message` builds a request for a chat ID. Reuse a
    /// file_id for media, since uploads are not supported.
    ///
    /// Try the message on your own chat first. A mistake such as broken markup is a 400
    /// error for every recipient, and failed recipients are not retried.
    ///
    /// Waits out flood limits and connection failures until `BroadcastHandle::stop`.
    /// Returns an error for an invalid request, a rejected token or a storage failure.
    /// Call again to continue.
    pub async fn run<R: Request>(&self, message: impl Fn(i64) -> R) -> Result<Summary, Error> {
        let concurrency = self
            .bot
            .limiter
            .as_ref()
            .map_or(1, |limiter| limiter.concurrency())
            .min(100);
        let mut backoff = 1;
        while self.running().await {
            let chats = self.store.pending(&self.name, 100).await?;
            if chats.is_empty() {
                break;
            }
            let halt = Mutex::new(None);
            // Drain the whole page: every request in progress must record its outcome.
            stream::iter(chats)
                .map(|chat| self.deliver(chat, &message, &halt))
                .buffer_unordered(concurrency)
                .collect::<()>()
                .await;
            match halt.into_inner().unwrap() {
                None => backoff = 1,
                Some(Halt::Fail(error)) => return Err(error),
                Some(Halt::Wait(delay)) => {
                    self.sleep(delay.max(Duration::from_secs(backoff))).await;
                    backoff = (backoff * 2).min(30);
                }
            }
        }
        self.summary().await
    }

    async fn deliver<R: Request>(
        &self,
        chat: i64,
        message: &impl Fn(i64) -> R,
        halt: &Mutex<Option<Halt>>,
    ) {
        if !self.running().await || halt.lock().unwrap().is_some() {
            return;
        }
        let result = self.bot.execute_raw(message(chat)).await;
        let (outcome, reason) = classify(result.err());
        if let Some(reason) = reason {
            let mut halt = halt.lock().unwrap();
            if !matches!(*halt, Some(Halt::Fail(_))) {
                *halt = Some(reason);
            }
        }
        if let Some(outcome) = outcome
            && let Err(error) = self.store.record(&self.name, chat, outcome).await
        {
            *halt.lock().unwrap() = Some(Halt::Fail(error.into()));
        }
    }

    /// Wait while paused. False once stopped.
    async fn running(&self) -> bool {
        let mut control = self.control.subscribe();
        let state = control.wait_for(|state| *state != Control::Paused).await;
        state.is_ok_and(|state| *state == Control::Running)
    }

    async fn sleep(&self, delay: Duration) {
        let mut control = self.control.subscribe();
        let stopped = control.wait_for(|state| *state == Control::Stopped);
        let _ = tokio::time::timeout(delay, stopped).await;
    }
}

fn classify(error: Option<Error>) -> (Option<Outcome>, Option<Halt>) {
    let wait = Some(Halt::Wait(Duration::ZERO));
    let Some(error) = error else {
        return (Some(Outcome::Sent), None);
    };
    match error {
        Error::Api {
            code: 429,
            retry_after,
            ..
        } => {
            let seconds = retry_after.unwrap_or(0).clamp(0, 86400) as u64;
            (None, Some(Halt::Wait(Duration::from_secs(seconds))))
        }
        Error::Http(429) => (None, wait),
        // Never reached Telegram.
        Error::Transport(ref e) if e.is_connect() => (None, wait),
        Error::Io(ref e) if e.kind() == std::io::ErrorKind::NotConnected => (None, wait),
        Error::Api {
            code: 401 | 404, ..
        }
        | Error::Http(401 | 404)
        | Error::Invalid(_)
        | Error::Token
        | Error::Endpoint => (None, Some(Halt::Fail(error))),
        Error::Api { code: 403, .. } => (Some(Outcome::Blocked), None),
        Error::Api {
            code: code @ 400..=499,
            ..
        } => (Some(Outcome::Failed(code)), None),
        _ => (Some(Outcome::Unknown), wait),
    }
}
