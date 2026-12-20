//! FIFO locks shared by clones. Keep entries only while handlers or waiters exist.
use super::context::{chat_id, user};
use crate::types::Update;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::sync::Mutex as AsyncMutex;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Key {
    Chat(i64),
    User(i64),
    Event(i64),
}
pub(super) fn key(update: &Update) -> Key {
    if let Some(id) = chat_id(update) {
        Key::Chat(id)
    } else if let Some(u) = user(update) {
        Key::User(u.id)
    } else {
        Key::Event(update.update_id)
    }
}

#[derive(Default)]
pub(super) struct Lanes(Mutex<HashMap<Key, Entry>>);
#[derive(Default)]
struct Entry {
    lock: Arc<AsyncMutex<()>>,
    references: usize,
}

pub(super) struct Ticket<'a> {
    lanes: &'a Lanes,
    key: Key,
    pub lock: Arc<AsyncMutex<()>>,
}
impl Lanes {
    pub fn reserve(&self, key: Key) -> Ticket<'_> {
        let mut entries = self.0.lock().unwrap();
        let entry = entries.entry(key).or_default();
        entry.references += 1;
        Ticket {
            lanes: self,
            key,
            lock: entry.lock.clone(),
        }
    }
}
impl Drop for Ticket<'_> {
    fn drop(&mut self) {
        let mut entries = self.lanes.0.lock().unwrap();
        let entry = entries.get_mut(&self.key).unwrap();
        entry.references -= 1;
        if entry.references == 0 {
            entries.remove(&self.key);
        }
    }
}

#[cfg(test)]
#[test]
fn cleanup() {
    let lanes = Lanes::default();
    let a = lanes.reserve(Key::Chat(1));
    let b = lanes.reserve(Key::Chat(1));
    assert!(Arc::ptr_eq(&a.lock, &b.lock));
    drop(a);
    assert_eq!(lanes.0.lock().unwrap().len(), 1);
    drop(b);
    assert!(lanes.0.lock().unwrap().is_empty());
}
