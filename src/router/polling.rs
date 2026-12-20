use super::{Router, order};
use crate::{Error, methods::GetUpdates, polling::Poller, types::Update};
use futures_util::{StreamExt, stream::FuturesUnordered};
use std::collections::{HashMap, VecDeque};

impl Router {
    /// Poll with default getUpdates parameters. Use one polling loop per token.
    pub async fn run(self) -> Result<(), Error> {
        self.run_with(GetUpdates::default()).await
    }

    /// Poll with explicit offset, timeout, batch size and allowed event types.
    pub async fn run_with(self, config: GetUpdates) -> Result<(), Error> {
        Poller::new(self.bot.clone(), config)?
            .run_router(&self)
            .await
    }

    pub(crate) fn matches_bot(&self, bot: &crate::Bot) -> bool {
        self.bot.base == bot.base
    }

    // At most one active handler per key. Waiting updates do not occupy worker slots.
    pub(crate) async fn dispatch_page(
        &self,
        updates: Vec<Update>,
        offset: &mut Option<i64>,
    ) -> Result<usize, Error> {
        self.process_page(updates, |u| self.dispatch(u), |next| *offset = Some(next))
            .await
    }

    pub(crate) async fn process_page<F: Future<Output = Result<(), Error>>>(
        &self,
        updates: Vec<Update>,
        dispatch: impl Fn(Update) -> F,
        mut commit: impl FnMut(i64),
    ) -> Result<usize, Error> {
        let count = updates.len();
        if count > 100 {
            return Err(Error::InvalidResponse);
        }
        if self.concurrency == 1 || count <= 1 {
            for u in updates {
                let next = u.update_id.checked_add(1).ok_or(Error::InvalidResponse)?;
                dispatch(u).await?;
                commit(next);
            }
            return Ok(count);
        }
        let mut queues = HashMap::new();
        let mut ready = VecDeque::new();
        for (index, update) in updates.into_iter().enumerate() {
            let key = order::key(&update);
            queues
                .entry(key)
                .or_insert_with(|| {
                    ready.push_back(key);
                    VecDeque::new()
                })
                .push_back((index, update));
        }

        let mut active = FuturesUnordered::new();
        let mut completed = [None; 100];
        let mut frontier = 0;
        loop {
            while active.len() < self.concurrency {
                let Some(key) = ready.pop_front() else { break };
                let (index, update) = queues.get_mut(&key).unwrap().pop_front().unwrap();
                let dispatch = &dispatch;
                active.push(async move {
                    let next = update
                        .update_id
                        .checked_add(1)
                        .ok_or(Error::InvalidResponse)?;
                    dispatch(update).await?;
                    Ok::<_, Error>((key, index, next))
                });
            }
            let Some(result) = active.next().await else {
                break;
            };
            let (key, index, next) = result?;
            if !queues[&key].is_empty() {
                ready.push_back(key);
            }
            completed[index] = Some(next);
            while frontier < count && completed[frontier].is_some() {
                commit(completed[frontier].unwrap());
                frontier += 1;
            }
        }
        Ok(count)
    }
}
