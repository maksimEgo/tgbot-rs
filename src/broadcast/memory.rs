use super::{BroadcastStore, Outcome, Summary};
use crate::storage::StoreFuture;
use std::{
    collections::{BTreeSet, HashMap},
    future::ready,
    sync::Mutex,
};

/// Progress is lost on restart. Suitable for tests and small mailings.
#[derive(Debug, Default)]
pub struct MemoryBroadcasts(Mutex<HashMap<String, Mailing>>);

#[derive(Debug, Default)]
struct Mailing {
    pending: BTreeSet<i64>,
    done: HashMap<i64, Outcome>,
}

impl MemoryBroadcasts {
    fn with<T: Send + 'static>(
        &self,
        name: &str,
        f: impl FnOnce(&mut Mailing) -> T,
    ) -> StoreFuture<'static, T> {
        let mut all = self.0.lock().unwrap();
        Box::pin(ready(Ok(f(all.entry(name.into()).or_default()))))
    }
}
impl BroadcastStore for MemoryBroadcasts {
    fn add<'a>(&'a self, name: &'a str, chats: &'a [i64]) -> StoreFuture<'a, ()> {
        self.with(name, |m| {
            let new = chats.iter().filter(|chat| !m.done.contains_key(chat));
            m.pending.extend(new);
        })
    }
    fn pending<'a>(&'a self, name: &'a str, limit: usize) -> StoreFuture<'a, Vec<i64>> {
        self.with(name, |m| m.pending.iter().copied().take(limit).collect())
    }
    fn record<'a>(&'a self, name: &'a str, chat: i64, outcome: Outcome) -> StoreFuture<'a, ()> {
        self.with(name, |m| {
            m.pending.remove(&chat);
            m.done.insert(chat, outcome);
        })
    }
    fn summary<'a>(&'a self, name: &'a str) -> StoreFuture<'a, Summary> {
        self.with(name, |m| {
            let mut summary = Summary {
                pending: m.pending.len() as u64,
                ..Default::default()
            };
            m.done.values().for_each(|outcome| summary.add(*outcome, 1));
            summary
        })
    }
    fn blocked<'a>(&'a self, name: &'a str) -> StoreFuture<'a, Vec<i64>> {
        self.with(name, |m| {
            let done = m.done.iter();
            done.filter(|(_, outcome)| **outcome == Outcome::Blocked)
                .map(|(chat, _)| *chat)
                .collect()
        })
    }
}
