//! Request counters. Labels never contain tokens, URLs or message contents.
use crate::Error;
use bytes::Bytes;
use std::{
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};

/// Totals since the client was created. Shared by its clones, bots and derived pools.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stats {
    /// Completed calls other than getUpdates, including failures.
    pub requests: u64,
    /// Transport errors and non-2xx responses, including flood errors and getUpdates.
    pub failures: u64,
    /// HTTP 429 responses.
    pub floods: u64,
    /// Completed getUpdates calls.
    pub polls: u64,
    /// Calls in progress, excluding getUpdates.
    pub in_flight: u64,
    /// Sum over `requests`. Divide to get the average latency.
    pub latency: Duration,
}

#[derive(Default)]
pub(crate) struct Counters {
    requests: AtomicU64,
    failures: AtomicU64,
    floods: AtomicU64,
    polls: AtomicU64,
    in_flight: AtomicU64,
    micros: AtomicU64,
}

// Also releases the slot when the caller drops the request.
struct Active<'a>(&'a AtomicU64);
impl Drop for Active<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

impl Counters {
    pub fn snapshot(&self) -> Stats {
        Stats {
            requests: self.requests.load(Relaxed),
            failures: self.failures.load(Relaxed),
            floods: self.floods.load(Relaxed),
            polls: self.polls.load(Relaxed),
            in_flight: self.in_flight.load(Relaxed),
            latency: Duration::from_micros(self.micros.load(Relaxed)),
        }
    }

    pub async fn measure(
        &self,
        #[cfg_attr(not(feature = "tracing"), allow(unused_variables))] bot_id: i64,
        method: &str,
        request: impl Future<Output = Result<(reqwest::StatusCode, Bytes), Error>>,
    ) -> Result<(reqwest::StatusCode, Bytes), Error> {
        let poll = method == "getUpdates";
        let _active = (!poll).then(|| {
            self.in_flight.fetch_add(1, Relaxed);
            Active(&self.in_flight)
        });
        let start = Instant::now();
        let result = request.await;
        let elapsed = start.elapsed();
        if poll {
            self.polls.fetch_add(1, Relaxed);
        } else {
            self.requests.fetch_add(1, Relaxed);
            self.micros.fetch_add(elapsed.as_micros() as u64, Relaxed);
        }
        match &result {
            Ok((status, _)) if status.is_success() => {
                event!(debug, bot_id, method, ?elapsed, "request completed");
            }
            Ok((status, _)) => {
                self.failures.fetch_add(1, Relaxed);
                if status.as_u16() == 429 {
                    self.floods.fetch_add(1, Relaxed);
                }
                event!(
                    warn,
                    bot_id,
                    method,
                    status = status.as_u16(),
                    ?elapsed,
                    "request rejected"
                );
            }
            Err(_error) => {
                self.failures.fetch_add(1, Relaxed);
                event!(warn, bot_id, method, error = %_error, ?elapsed, "request failed");
            }
        }
        result
    }
}
