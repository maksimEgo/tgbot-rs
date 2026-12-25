use super::{DialogKey, DialogStore, StoreFuture};
use std::{collections::HashMap, future::ready, sync::Mutex};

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
