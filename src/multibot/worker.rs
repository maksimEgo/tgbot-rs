use super::{Failure, OffsetStore, State, Status};
use crate::{Bot, Error, methods::GetUpdates, polling::Poller, router::Router, types::Update};
use futures_util::FutureExt;
use std::{panic::AssertUnwindSafe, sync::Arc, time::Duration};
use tokio::{
    runtime::Handle,
    sync::{Semaphore, oneshot, watch},
    task::JoinHandle,
    time::{Instant, sleep, timeout_at},
};

// Created before spawning, so even a task cancelled before its first poll
// publishes the final state to any outstanding monitors.
struct RunStatus(watch::Sender<Status>);
impl Drop for RunStatus {
    fn drop(&mut self) {
        self.0.send_if_modified(|s| {
            if matches!(s.state, State::Stopped | State::Failed(_) | State::Aborted) {
                return false;
            }
            s.state = State::Aborted;
            true
        });
    }
}
// Only uncommitted successes need to survive a worker restart. No lock is
// held across an await. Each page has at most 100 distinct update IDs.
#[derive(Clone)]
struct Delivery {
    router: Router,
    done: Arc<std::sync::Mutex<Vec<i64>>>,
}
impl Delivery {
    async fn dispatch(&self, u: Update, status: &watch::Sender<Status>) -> Result<(), Error> {
        let id = u.update_id;
        if self.done.lock().unwrap().contains(&id) {
            status.send_modify(|s| s.duplicates += 1);
            return Ok(());
        }
        self.router.dispatch(u).await?;
        let mut done = self.done.lock().unwrap();
        if done.len() == 100 {
            done.remove(0);
        }
        done.push(id);
        Ok(())
    }
    fn prune(&self, offset: Option<i64>) {
        if let Some(next) = offset {
            self.done.lock().unwrap().retain(|id| *id >= next);
        }
    }
}
pub(super) struct Worker {
    pub bot: Bot,
    pub config: GetUpdates,
    delivery: Delivery,
    pub status: watch::Sender<Status>,
    stop: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn new(
        bot: Bot,
        config: GetUpdates,
        router: Router,
        status: watch::Sender<Status>,
    ) -> Self {
        Self {
            bot,
            config,
            delivery: Delivery {
                router,
                done: Arc::default(),
            },
            status,
            stop: None,
            task: None,
        }
    }
    pub fn status(&self) -> Status {
        *self.status.borrow()
    }
    pub fn launch(
        &mut self,
        poller: Poller,
        polls: Arc<Semaphore>,
        store: Option<Arc<dyn OffsetStore>>,
    ) -> Result<(), Error> {
        let runtime =
            Handle::try_current().map_err(|_| Error::Invalid("Tokio runtime required"))?;
        let (stop, rx) = oneshot::channel();
        self.stop = Some(stop);
        self.status.send_modify(|s| {
            if s.state != State::Waiting {
                s.restarts += 1;
            }
            s.state = State::Waiting;
        });
        let delivery = self.delivery.clone();
        let guard = RunStatus(self.status.clone());
        let short = self.config.timeout == Some(0);
        self.task = Some(runtime.spawn(async move {
            let run_status = guard;
            let status = &run_status.0;
            let outcome = AssertUnwindSafe(run(poller, delivery, polls, status, rx, short, store))
                .catch_unwind()
                .await;
            let state = match outcome {
                Ok(Ok(())) => State::Stopped,
                Ok(Err(failure)) => State::Failed(failure),
                Err(_) => State::Failed(Failure::Panic),
            };
            status.send_modify(|s| s.state = state);
        }));
        Ok(())
    }
    pub fn signal(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
    }
    pub async fn join(&mut self, deadline: Instant) -> Status {
        if let Some(task) = &mut self.task {
            if timeout_at(deadline, &mut *task).await.is_err() {
                task.abort();
                let _ = task.await;
            }
            self.task = None;
        }
        self.status()
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

fn failure(error: &Error) -> Failure {
    match error {
        Error::Api { code, .. } => Failure::Api(*code),
        Error::Http(code) => Failure::Http(*code),
        Error::Io(_) | Error::Transport(_) => Failure::Transport,
        _ => Failure::InvalidResponse,
    }
}

async fn run(
    mut poller: Poller,
    delivery: Delivery,
    polls: Arc<Semaphore>,
    status: &watch::Sender<Status>,
    mut stop: oneshot::Receiver<()>,
    short: bool,
    store: Option<Arc<dyn OffsetStore>>,
) -> Result<(), Failure> {
    let mut backoff = 1u64;
    let id = status.borrow().id;
    if let Some(store) = &store {
        let saved = tokio::select! {
            biased;
            _ = &mut stop => return Ok(()),
            saved = store.load(id) => saved.map_err(|_| Failure::OffsetLoad)?,
        };
        if let Some(next) = saved {
            if next <= 0 {
                return Err(Failure::OffsetLoad);
            }
            poller.resume_at(Some(next));
            status.send_modify(|s| s.offset = Some(next));
        }
    }
    loop {
        status.send_modify(|s| s.state = State::Waiting);
        let page = tokio::select! {
            biased;
            _=&mut stop=>return Ok(()),
            page=async{
                let _permit=polls.acquire().await.expect("private semaphore");
                status.send_modify(|s|s.state=State::Polling);
                poller.fetch_updates().await
            }=>page,
        };
        let delay = match page {
            Ok(mut updates) => {
                backoff = 1;
                let received = updates.len();
                if received > 100 {
                    return Err(Failure::InvalidResponse);
                }
                if received > 0 {
                    if let Some(next) = poller.offset().filter(|n| *n > 0) {
                        updates.retain(|u| u.update_id >= next);
                    }
                    if !updates.is_sorted_by_key(|u| u.update_id) {
                        updates.sort_by_key(|u| u.update_id);
                    }
                    updates.dedup_by_key(|u| u.update_id);
                    let skipped = received - updates.len();
                    if skipped > 0 {
                        status.send_modify(|s| s.duplicates += skipped as u64);
                    }
                }
                if !updates.is_empty() {
                    status.send_modify(|s| s.state = State::Handling);
                    // Once admitted, finish the page even if the stop signal arrives.
                    let mut prefix = None;
                    let mut count = 0;
                    let result = delivery
                        .router
                        .process_page(
                            updates,
                            |u| delivery.dispatch(u, status),
                            |next| {
                                if store.is_some() {
                                    prefix = Some(next);
                                    count += 1;
                                } else {
                                    poller.resume_at(Some(next));
                                    status.send_modify(|s| {
                                        s.offset = Some(next);
                                        s.committed += 1;
                                    });
                                }
                            },
                        )
                        .await;
                    // A handler error still permits saving the earlier contiguous prefix.
                    if let (Some(store), Some(next)) = (&store, prefix) {
                        store
                            .save(id, next)
                            .await
                            .map_err(|_| Failure::OffsetSave)?;
                        poller.resume_at(Some(next));
                        status.send_modify(|s| {
                            s.offset = Some(next);
                            s.committed += count;
                        });
                    }
                    delivery.prune(poller.offset());
                    result.map_err(|_| Failure::Handler)?;
                    continue;
                }
                if !short && received == 0 {
                    continue;
                }
                Duration::from_millis(100)
            }
            Err(err) => {
                let reason = failure(&err);
                let delay = match err {
                    Error::Api {
                        code: 429,
                        retry_after: Some(seconds),
                        ..
                    } if (0..=86400).contains(&seconds) => {
                        Duration::from_secs(seconds.max(1) as u64)
                    }
                    Error::Transport(_)
                    | Error::Io(_)
                    | Error::Http(500..=599)
                    | Error::Api {
                        code: 500..=599, ..
                    } => {
                        let jitter = (id as u64).wrapping_mul(7919) % 501;
                        let delay = Duration::from_secs(backoff) + Duration::from_millis(jitter);
                        backoff = (backoff * 2).min(30);
                        delay
                    }
                    _ => return Err(reason),
                };
                status.send_modify(|s| {
                    s.state = State::Backoff { reason, delay };
                    s.retries += 1;
                });
                delay
            }
        };
        tokio::select! {
            biased;
            _=&mut stop=>return Ok(()),
            _=sleep(delay)=>{}
        }
    }
}
