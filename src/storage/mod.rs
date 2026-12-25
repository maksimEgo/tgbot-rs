//! Durable router state: conversation steps and handled updates.
//! One process must own a bot's updates. The router serializes them by chat.
#[cfg(any(feature = "postgres", feature = "redis"))]
mod database;
mod memory;
#[cfg(feature = "postgres")]
pub use database::{PostgresDedup, PostgresDialogs};
#[cfg(feature = "redis")]
pub use database::{RedisDedup, RedisDialogs};
pub use memory::{MemoryDedup, MemoryDialogs};

use std::{io, pin::Pin};

/// Return `Box::pin(async move { ... })` from custom stores.
pub type StoreFuture<'a, T> = Pin<Box<dyn Future<Output = io::Result<T>> + Send + 'a>>;

/// A conversation belongs to one user in one chat. Forum topics share it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DialogKey {
    pub bot_id: i64,
    pub chat_id: i64,
    pub user_id: i64,
}

/// Conversation state as JSON text. Values may contain personal data entered by users.
pub trait DialogStore: Send + Sync + 'static {
    fn load(&self, key: DialogKey) -> StoreFuture<'_, Option<String>>;
    fn save(&self, key: DialogKey, state: String) -> StoreFuture<'_, ()>;
    fn remove(&self, key: DialogKey) -> StoreFuture<'_, ()>;
}

/// Successfully handled updates, keyed by bot and update ID.
pub trait DedupStore: Send + Sync + 'static {
    fn contains(&self, bot_id: i64, update_id: i64) -> StoreFuture<'_, bool>;
    fn insert(&self, bot_id: i64, update_id: i64) -> StoreFuture<'_, ()>;
}
