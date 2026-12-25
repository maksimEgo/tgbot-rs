use super::{Failure, OffsetStore, State, Status};
use crate::{Bot, Error, incoming::Incoming, methods::GetUpdates, polling::Poller, router::Router};
use futures_util::FutureExt;
use std::{
    panic::AssertUnwindSafe,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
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
    async fn dispatch(&self, u: Incoming, status: &watch::Sender<Status>) -> Result<(), Error> {
        let id = u.id();
        if self.done.lock().unwrap().contains(&id) {
            status.send_modify(|s| s.duplicates += 1);
            return Ok(());
        }
        match &u {
            Incoming::Raw(..) => status.send_modify(|s| s.undecodable += 1),
            Incoming::Typed(update) => {
                if let Some(sent) = crate::router::sent_at(update) {
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default();
                    let lag = now.saturating_sub(Duration::from_secs(sent.max(0) as u64));
                    status.send_modify(|s| s.lag = Some(lag));
                }
            }
        }
        self.router.accept(u).await?;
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
            event!(info, bot_id = status.borrow().id, ?state, "worker finished");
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
                        updates.retain(|u| u.id() >= next);
                    }
                    if !updates.is_sorted_by_key(|u| u.id()) {
                        updates.sort_by_key(|u| u.id());
                    }
                    updates.dedup_by_key(|u| u.id());
                    let skipped = received - updates.len();
                    if skipped > 0 {
                        status.send_modify(|s| s.duplicates += skipped as u64);
                    }
                }
                if !updates.is_empty() {
                    status.send_modify(|s| s.state = State::Handling);
                    // Once admitted, finish the page even if the stop signal arrives.
                    // Persist each advance before polling more handlers. A panic or
                    // forced stop later in the page cannot undo an earlier checkpoint.
                    let checkpoint = store.as_ref();
                    let result = delivery
                        .router
                        .process_page(
                            updates,
                            |u| delivery.dispatch(u, status),
                            |_| Failure::Handler,
                            |next, count| async move {
                                if let Some(store) = checkpoint {
                                    store
                                        .save(id, next)
                                        .await
                                        .map_err(|_| Failure::OffsetSave)?;
                                }
                                status.send_modify(|s| {
                                    s.offset = Some(next);
                                    s.committed += count as u64;
                                });
                                Ok(())
                            },
                        )
                        .await;
                    poller.resume_at(status.borrow().offset);
                    delivery.prune(poller.offset());
                    result?;
                    continue;
                }
                if !short && received == 0 {
                    continue;
                }
                Duration::from_millis(100)
            }
            Err(err) => {
                let reason = failure(&err);
                let jitter = Duration::from_millis((id as u64).wrapping_mul(7919) % 501);
                let delay =
                    crate::polling::retry_delay(&err, &mut backoff, jitter).ok_or(reason)?;
                event!(warn, bot_id = id, ?reason, ?delay, "polling backoff");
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
