use super::{Router, order};
use crate::{Error, incoming::Incoming, methods::GetUpdates, polling::Poller};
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

    /// Poll until `stop` resolves, for example on Ctrl+C. Finish the received page and
    /// confirm it to Telegram before returning.
    pub async fn run_until(
        self,
        config: GetUpdates,
        stop: impl Future<Output = ()>,
    ) -> Result<(), Error> {
        Poller::new(self.bot.clone(), config)?
            .run_router_until(&self, stop)
            .await
    }

    pub(crate) fn matches_bot(&self, bot: &crate::Bot) -> bool {
        self.bot.base == bot.base
    }

    // At most one active handler per key. Waiting updates do not occupy worker slots.
    pub(crate) async fn dispatch_page(
        &self,
        updates: Vec<Incoming>,
        offset: &mut Option<i64>,
    ) -> Result<usize, Error> {
        self.process_page(
            updates,
            |u| self.accept(u),
            std::convert::identity,
            |next, _| {
                *offset = Some(next);
                std::future::ready(Ok(()))
            },
        )
        .await
    }

    pub(crate) async fn process_page<
        E,
        C: Future<Output = Result<(), E>>,
        F: Future<Output = Result<(), Error>>,
    >(
        &self,
        updates: Vec<Incoming>,
        dispatch: impl Fn(Incoming) -> F,
        dispatch_error: impl Fn(Error) -> E,
        mut commit: impl FnMut(i64, usize) -> C,
    ) -> Result<usize, E> {
        let count = updates.len();
        if count > 100 {
            return Err(dispatch_error(Error::InvalidResponse));
        }
        if self.concurrency == 1 || count <= 1 {
            for u in updates {
                let next = u
                    .id()
                    .checked_add(1)
                    .ok_or_else(|| dispatch_error(Error::InvalidResponse))?;
                dispatch(u).await.map_err(&dispatch_error)?;
                commit(next, 1).await?;
            }
            return Ok(count);
        }
        let mut queues = HashMap::new();
        let mut ready = VecDeque::new();
        for (index, update) in updates.into_iter().enumerate() {
            let key = match &update {
                Incoming::Typed(update) => order::key(update),
                Incoming::Raw(raw, _) => order::Key::Event(raw.update_id),
            };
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
                    let next = update.id().checked_add(1).ok_or(Error::InvalidResponse)?;
                    dispatch(update).await?;
                    Ok::<_, Error>((key, index, next))
                });
            }
            let Some(result) = active.next().await else {
                break;
            };
            let (key, index, next) = result.map_err(&dispatch_error)?;
            if !queues[&key].is_empty() {
                ready.push_back(key);
            }
            completed[index] = Some(next);
            let start = frontier;
            while frontier < count && completed[frontier].is_some() {
                frontier += 1;
            }
            if frontier > start {
                commit(completed[frontier - 1].unwrap(), frontier - start).await?;
            }
        }
        Ok(count)
    }
}
