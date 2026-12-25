//! Optional shared concurrency, bot and per-chat limits.
//! Attach them with `Bot::with_limits` to cover every call, including router replies.
use crate::{Bot, ChatId, Error, Request};
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::{
    sync::{Mutex, Semaphore},
    time::{Instant, sleep_until},
};

#[derive(Clone, Copy)]
pub struct Policy {
    pub concurrency: usize,
    pub bot_interval: Duration,
    pub chat_interval: Duration,
    pub retries: u8,
    pub max_retry_after: Duration,
}

struct Schedule {
    next: Instant,
    chats: HashMap<ChatId, Instant>,
    cleanup: Instant,
}

pub(crate) struct Limiter {
    policy: Policy,
    schedule: Mutex<Schedule>,
    slots: Semaphore,
}

impl Limiter {
    fn new(policy: Policy) -> Result<Self, Error> {
        if !(1..=Semaphore::MAX_PERMITS).contains(&policy.concurrency)
            || [
                policy.bot_interval,
                policy.chat_interval,
                policy.max_retry_after,
            ]
            .iter()
            .any(|d| d.as_secs() > 86400)
        {
            return Err(Error::Invalid("rate limit policy"));
        }
        let now = Instant::now();
        Ok(Self {
            policy,
            schedule: Mutex::new(Schedule {
                next: now,
                chats: HashMap::new(),
                cleanup: now,
            }),
            slots: Semaphore::new(policy.concurrency),
        })
    }

    #[cfg(feature = "broadcast")]
    pub fn concurrency(&self) -> usize {
        self.policy.concurrency
    }

    pub async fn permit(&self, chat: Option<&ChatId>) -> tokio::sync::SemaphorePermit<'_> {
        loop {
            let permit = self.slots.acquire().await.expect("private semaphore");
            let mut state = self.schedule.lock().await;
            let now = Instant::now();
            if now >= state.cleanup {
                state.chats.retain(|_, time| *time > now);
                state.cleanup = now + Duration::from_secs(60);
            }
            let deadline = chat
                .and_then(|id| state.chats.get(id).copied())
                .unwrap_or(now)
                .max(state.next);
            if now >= deadline {
                state.next = now + self.policy.bot_interval;
                if let Some(id) = chat.filter(|_| !self.policy.chat_interval.is_zero()) {
                    state
                        .chats
                        .insert(id.clone(), now + self.policy.chat_interval);
                }
                return permit;
            }
            drop(state);
            drop(permit);
            sleep_until(deadline).await;
        }
    }

    /// Delay later calls after a flood error. True if the wait is short enough to retry.
    pub async fn observe<T>(&self, result: &Result<T, Error>) -> bool {
        let Err(Error::Api {
            code: 429,
            retry_after: Some(delay @ 0..),
            ..
        }) = result
        else {
            return false;
        };
        let delay = *delay as u64;
        let mut state = self.schedule.lock().await;
        state.next = state
            .next
            .max(Instant::now() + Duration::from_secs(delay.min(86400)));
        delay <= self.policy.max_retry_after.as_secs()
    }

    pub async fn run<T, Fut>(
        &self,
        chat: Option<&ChatId>,
        attempt: impl Fn() -> Fut,
    ) -> Result<T, Error>
    where
        Fut: Future<Output = Result<T, Error>>,
    {
        let mut retries = self.policy.retries;
        loop {
            let _permit = self.permit(chat).await;
            let result = attempt().await;
            if !self.observe(&result).await || retries == 0 {
                return result;
            }
            retries -= 1;
        }
    }
}

impl Bot {
    /// Apply one policy to every call made through this bot and its later clones,
    /// including `Context` helpers in a router. Messages are also spaced per target chat.
    /// An explicit 429 with a bounded retry_after is retried, except for file uploads.
    /// getUpdates is exempt. Numeric IDs and usernames of the same chat are tracked separately.
    pub fn with_limits(mut self, policy: Policy) -> Result<Self, Error> {
        self.limiter = Some(Arc::new(Limiter::new(policy)?));
        Ok(self)
    }
}

/// Limits with an explicitly chosen chat. `Bot::with_limits` selects it automatically.
#[derive(Clone)]
pub struct LimitedBot {
    bot: Bot,
    limiter: Arc<Limiter>,
}

impl LimitedBot {
    pub fn new(mut bot: Bot, policy: Policy) -> Result<Self, Error> {
        bot.limiter = None;
        Ok(Self {
            bot,
            limiter: Arc::new(Limiter::new(policy)?),
        })
    }

    /// Share clones across tasks. Pass None for methods without a target chat.
    /// Only explicit API error 429 with bounded retry_after is retried.
    pub async fn execute<R: Request>(
        &self,
        chat: Option<i64>,
        request: R,
    ) -> Result<R::Output, Error> {
        let prepared = crate::Prepared::new(&request)?;
        self.execute_prepared(chat, &prepared).await
    }

    /// Apply the same policy to an immutable JSON body, including retries.
    pub async fn execute_prepared<T: serde::de::DeserializeOwned>(
        &self,
        chat: Option<i64>,
        request: &crate::Prepared<T>,
    ) -> Result<T, Error> {
        self.limiter
            .run(chat.map(ChatId::Id).as_ref(), || {
                self.bot.execute_prepared(request)
            })
            .await
    }
}
