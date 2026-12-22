//! Optional shared concurrency, bot and per-chat limits for JSON methods.
use crate::{Bot, Error, Request};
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
    chats: HashMap<i64, Instant>,
    cleanup: Instant,
}

#[derive(Clone)]
pub struct LimitedBot {
    bot: Bot,
    policy: Policy,
    schedule: Arc<Mutex<Schedule>>,
    slots: Arc<Semaphore>,
}

impl LimitedBot {
    pub fn new(bot: Bot, policy: Policy) -> Result<Self, Error> {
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
            bot,
            policy,
            schedule: Arc::new(Mutex::new(Schedule {
                next: now,
                chats: HashMap::new(),
                cleanup: now,
            })),
            slots: Arc::new(Semaphore::new(policy.concurrency)),
        })
    }

    async fn permit(&self, chat: Option<i64>) -> tokio::sync::SemaphorePermit<'_> {
        loop {
            let permit = self.slots.acquire().await.expect("private semaphore");
            let mut state = self.schedule.lock().await;
            let now = Instant::now();
            if now >= state.cleanup {
                state.chats.retain(|_, time| *time > now);
                state.cleanup = now + Duration::from_secs(60);
            }
            let deadline = chat
                .and_then(|id| state.chats.get(&id).copied())
                .unwrap_or(now)
                .max(state.next);
            if now >= deadline {
                state.next = now + self.policy.bot_interval;
                if let Some(id) = chat.filter(|_| !self.policy.chat_interval.is_zero()) {
                    state.chats.insert(id, now + self.policy.chat_interval);
                }
                return permit;
            }
            drop(state);
            drop(permit);
            sleep_until(deadline).await;
        }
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
        let mut retries = self.policy.retries;
        loop {
            let permit = self.permit(chat).await;
            let result = self.bot.execute_prepared(request).await;
            if let Err(Error::Api {
                code: 429,
                retry_after: Some(delay),
                ..
            }) = &result
                && *delay >= 0
            {
                let mut state = self.schedule.lock().await;
                state.next = state
                    .next
                    .max(Instant::now() + Duration::from_secs((*delay as u64).min(86400)));
                if retries > 0 && *delay as u64 <= self.policy.max_retry_after.as_secs() {
                    retries -= 1;
                    continue;
                }
            }
            drop(permit);
            return result;
        }
    }
}
