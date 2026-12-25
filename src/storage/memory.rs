use super::{DedupStore, DialogKey, DialogStore, StoreFuture};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    future::ready,
    sync::Mutex,
};

/// Conversations are lost on restart. Entries stay until the dialog is cleared.
#[derive(Debug, Default)]
pub struct MemoryDialogs(Mutex<HashMap<DialogKey, String>>);

impl DialogStore for MemoryDialogs {
    fn load(&self, key: DialogKey) -> StoreFuture<'_, Option<String>> {
        Box::pin(ready(Ok(self.0.lock().unwrap().get(&key).cloned())))
    }
    fn save(&self, key: DialogKey, state: String) -> StoreFuture<'_, ()> {
        self.0.lock().unwrap().insert(key, state);
        Box::pin(ready(Ok(())))
    }
    fn remove(&self, key: DialogKey) -> StoreFuture<'_, ()> {
        self.0.lock().unwrap().remove(&key);
        Box::pin(ready(Ok(())))
    }
}

/// Remembers the most recent updates of all bots. Lost on restart.
#[derive(Debug)]
pub struct MemoryDedup {
    capacity: usize,
    seen: Mutex<Seen>,
}
#[derive(Debug, Default)]
struct Seen {
    ids: HashSet<(i64, i64)>,
    order: VecDeque<(i64, i64)>,
}
impl MemoryDedup {
    /// The oldest update is forgotten once `capacity` is reached.
    pub fn new(capacity: std::num::NonZeroUsize) -> Self {
        Self {
            capacity: capacity.get(),
            seen: Mutex::default(),
        }
    }
}
impl DedupStore for MemoryDedup {
    fn contains(&self, bot_id: i64, update_id: i64) -> StoreFuture<'_, bool> {
        let found = self.seen.lock().unwrap().ids.contains(&(bot_id, update_id));
        Box::pin(ready(Ok(found)))
    }
    fn insert(&self, bot_id: i64, update_id: i64) -> StoreFuture<'_, ()> {
        let mut seen = self.seen.lock().unwrap();
        let Seen { ids, order } = &mut *seen;
        if ids.insert((bot_id, update_id)) {
            order.push_back((bot_id, update_id));
            if order.len() > self.capacity
                && let Some(oldest) = order.pop_front()
            {
                ids.remove(&oldest);
            }
        }
        Box::pin(ready(Ok(())))
    }
}
