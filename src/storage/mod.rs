//! Durable router state: conversation steps.
//! One process must own a bot's updates. The router serializes them by chat.
#[cfg(any(feature = "postgres", feature = "redis"))]
mod database;
mod memory;
#[cfg(feature = "postgres")]
pub use database::PostgresDialogs;
#[cfg(feature = "redis")]
pub use database::RedisDialogs;
pub use memory::MemoryDialogs;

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
