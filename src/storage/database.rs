use super::{DialogKey, DialogStore, StoreFuture};
use std::io;

/// PostgreSQL conversations in the application's current schema. Use a separate
/// namespace per environment. The caller drives the client connection.
#[cfg(feature = "postgres")]
pub struct PostgresDialogs {
    client: std::sync::Arc<tokio_postgres::Client>,
    namespace: String,
    load: tokio_postgres::Statement,
    save: tokio_postgres::Statement,
    remove: tokio_postgres::Statement,
}
#[cfg(feature = "postgres")]
impl PostgresDialogs {
    /// Apply once before constructing the adapter. No DDL runs on startup.
    pub const SCHEMA: &'static str = "CREATE TABLE IF NOT EXISTS tgbot_dialogs (
        namespace TEXT NOT NULL, bot_id BIGINT NOT NULL, chat_id BIGINT NOT NULL,
        user_id BIGINT NOT NULL, state TEXT NOT NULL,
        updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
        PRIMARY KEY (namespace,bot_id,chat_id,user_id))";
    pub async fn new(
        client: std::sync::Arc<tokio_postgres::Client>,
        namespace: impl Into<String>,
    ) -> Result<Self, tokio_postgres::Error> {
        let load = client
            .prepare(
                "SELECT state FROM tgbot_dialogs
                WHERE namespace=$1 AND bot_id=$2 AND chat_id=$3 AND user_id=$4",
            )
            .await?;
        let save = client
            .prepare(
                "INSERT INTO tgbot_dialogs (namespace,bot_id,chat_id,user_id,state)
                VALUES ($1,$2,$3,$4,$5) ON CONFLICT (namespace,bot_id,chat_id,user_id)
                DO UPDATE SET state=EXCLUDED.state, updated_at=now()",
            )
            .await?;
        let remove = client
            .prepare(
                "DELETE FROM tgbot_dialogs
                WHERE namespace=$1 AND bot_id=$2 AND chat_id=$3 AND user_id=$4",
            )
            .await?;
        Ok(Self {
            client,
            namespace: namespace.into(),
            load,
            save,
            remove,
        })
    }
}
#[cfg(feature = "postgres")]
impl DialogStore for PostgresDialogs {
    fn load(&self, key: DialogKey) -> StoreFuture<'_, Option<String>> {
        Box::pin(async move {
            let row = self
                .client
                .query_opt(
                    &self.load,
                    &[&self.namespace, &key.bot_id, &key.chat_id, &key.user_id],
                )
                .await
                .map_err(io::Error::other)?;
            row.map(|row| row.try_get(0).map_err(io::Error::other))
                .transpose()
        })
    }
    fn save(&self, key: DialogKey, state: String) -> StoreFuture<'_, ()> {
        Box::pin(async move {
            self.client
                .execute(
                    &self.save,
                    &[
                        &self.namespace,
                        &key.bot_id,
                        &key.chat_id,
                        &key.user_id,
                        &state,
                    ],
                )
                .await
                .map_err(io::Error::other)?;
            Ok(())
        })
    }
    fn remove(&self, key: DialogKey) -> StoreFuture<'_, ()> {
        Box::pin(async move {
            self.client
                .execute(
                    &self.remove,
                    &[&self.namespace, &key.bot_id, &key.chat_id, &key.user_id],
                )
                .await
                .map_err(io::Error::other)?;
            Ok(())
        })
    }
}

/// One Redis string per conversation. Each save restarts the expiration time.
#[cfg(feature = "redis")]
pub struct RedisDialogs {
    connection: redis::aio::MultiplexedConnection,
    prefix: String,
    ttl: Option<u64>,
}
#[cfg(feature = "redis")]
impl RedisDialogs {
    /// Keys have the form `prefix:bot:chat:user`. None keeps unfinished dialogs forever.
    /// A TTL below one second is rounded up.
    pub fn new(
        connection: redis::aio::MultiplexedConnection,
        prefix: impl Into<String>,
        ttl: Option<std::time::Duration>,
    ) -> Self {
        Self {
            connection,
            prefix: prefix.into(),
            ttl: ttl.map(|ttl| ttl.as_secs().max(1)),
        }
    }
    fn key(&self, key: DialogKey) -> String {
        let DialogKey {
            bot_id,
            chat_id,
            user_id,
        } = key;
        format!("{}:{bot_id}:{chat_id}:{user_id}", self.prefix)
    }
}
#[cfg(feature = "redis")]
impl DialogStore for RedisDialogs {
    fn load(&self, key: DialogKey) -> StoreFuture<'_, Option<String>> {
        Box::pin(async move {
            redis::cmd("GET")
                .arg(self.key(key))
                .query_async(&mut self.connection.clone())
                .await
                .map_err(io::Error::other)
        })
    }
    fn save(&self, key: DialogKey, state: String) -> StoreFuture<'_, ()> {
        Box::pin(async move {
            let mut cmd = redis::cmd("SET");
            cmd.arg(self.key(key)).arg(state);
            if let Some(ttl) = self.ttl {
                cmd.arg("EX").arg(ttl);
            }
            cmd.query_async(&mut self.connection.clone())
                .await
                .map_err(io::Error::other)
        })
    }
    fn remove(&self, key: DialogKey) -> StoreFuture<'_, ()> {
        Box::pin(async move {
            redis::cmd("DEL")
                .arg(self.key(key))
                .query_async(&mut self.connection.clone())
                .await
                .map_err(io::Error::other)
        })
    }
}
