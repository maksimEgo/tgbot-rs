use super::{BroadcastStore, Outcome, Summary};
use crate::storage::StoreFuture;
use std::io;

/// One PostgreSQL row per recipient, in the application's current schema.
/// The caller drives the client connection and deletes finished mailings.
#[cfg(feature = "postgres")]
pub struct PostgresBroadcasts {
    client: std::sync::Arc<tokio_postgres::Client>,
    namespace: String,
    pending: tokio_postgres::Statement,
    record: tokio_postgres::Statement,
}
#[cfg(feature = "postgres")]
impl PostgresBroadcasts {
    /// Apply once before constructing the adapter. No DDL runs on startup.
    /// Outcome codes: 0 sent, 1 blocked, 2 unknown, otherwise a Telegram error code.
    pub const SCHEMA: &'static str = "CREATE TABLE IF NOT EXISTS tgbot_broadcasts (
        namespace TEXT NOT NULL, name TEXT NOT NULL, chat_id BIGINT NOT NULL,
        outcome BIGINT, updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
        PRIMARY KEY (namespace,name,chat_id));
        CREATE INDEX IF NOT EXISTS tgbot_broadcasts_pending
        ON tgbot_broadcasts (namespace,name,chat_id) WHERE outcome IS NULL";
    pub async fn new(
        client: std::sync::Arc<tokio_postgres::Client>,
        namespace: impl Into<String>,
    ) -> Result<Self, tokio_postgres::Error> {
        let pending = client
            .prepare(
                "SELECT chat_id FROM tgbot_broadcasts
                WHERE namespace=$1 AND name=$2 AND outcome IS NULL ORDER BY chat_id LIMIT $3",
            )
            .await?;
        let record = client
            .prepare(
                "UPDATE tgbot_broadcasts SET outcome=$4, updated_at=now()
                WHERE namespace=$1 AND name=$2 AND chat_id=$3",
            )
            .await?;
        Ok(Self {
            client,
            namespace: namespace.into(),
            pending,
            record,
        })
    }
}
#[cfg(feature = "postgres")]
impl BroadcastStore for PostgresBroadcasts {
    fn add<'a>(&'a self, name: &'a str, chats: &'a [i64]) -> StoreFuture<'a, ()> {
        Box::pin(async move {
            self.client
                .execute(
                    "INSERT INTO tgbot_broadcasts (namespace,name,chat_id)
                    SELECT $1, $2, chat FROM unnest($3::bigint[]) AS chat ON CONFLICT DO NOTHING",
                    &[&self.namespace, &name, &chats],
                )
                .await
                .map_err(io::Error::other)?;
            Ok(())
        })
    }
    fn pending<'a>(&'a self, name: &'a str, limit: usize) -> StoreFuture<'a, Vec<i64>> {
        Box::pin(async move {
            let rows = self
                .client
                .query(
                    &self.pending,
                    &[
                        &self.namespace,
                        &name,
                        &i64::try_from(limit).unwrap_or(i64::MAX),
                    ],
                )
                .await
                .map_err(io::Error::other)?;
            rows.iter()
                .map(|row| row.try_get(0).map_err(io::Error::other))
                .collect()
        })
    }
    fn record<'a>(&'a self, name: &'a str, chat: i64, outcome: Outcome) -> StoreFuture<'a, ()> {
        Box::pin(async move {
            self.client
                .execute(
                    &self.record,
                    &[&self.namespace, &name, &chat, &outcome.code()],
                )
                .await
                .map_err(io::Error::other)?;
            Ok(())
        })
    }
    fn summary<'a>(&'a self, name: &'a str) -> StoreFuture<'a, Summary> {
        Box::pin(async move {
            let rows = self
                .client
                .query(
                    "SELECT outcome, count(*) FROM tgbot_broadcasts
                    WHERE namespace=$1 AND name=$2 GROUP BY outcome",
                    &[&self.namespace, &name],
                )
                .await
                .map_err(io::Error::other)?;
            let mut summary = Summary::default();
            for row in rows {
                let code: Option<i64> = row.try_get(0).map_err(io::Error::other)?;
                let count = row.try_get::<_, i64>(1).map_err(io::Error::other)? as u64;
                match code {
                    None => summary.pending = count,
                    Some(code) => summary.add(Outcome::from_code(code), count),
                }
            }
            Ok(summary)
        })
    }
    fn blocked<'a>(&'a self, name: &'a str) -> StoreFuture<'a, Vec<i64>> {
        Box::pin(async move {
            let rows = self
                .client
                .query(
                    "SELECT chat_id FROM tgbot_broadcasts
                    WHERE namespace=$1 AND name=$2 AND outcome=1",
                    &[&self.namespace, &name],
                )
                .await
                .map_err(io::Error::other)?;
            rows.iter()
                .map(|row| row.try_get(0).map_err(io::Error::other))
                .collect()
        })
    }
}

/// A set of pending recipients and a hash of outcomes per mailing. `summary` and
/// `blocked` read all outcomes. Do not call `add` for a mailing that is running.
#[cfg(feature = "redis")]
pub struct RedisBroadcasts {
    connection: redis::aio::MultiplexedConnection,
    prefix: String,
}
#[cfg(feature = "redis")]
impl RedisBroadcasts {
    /// Keys are `prefix:name:pending` and `prefix:name:done`. They do not expire.
    pub fn new(connection: redis::aio::MultiplexedConnection, prefix: impl Into<String>) -> Self {
        Self {
            connection,
            prefix: prefix.into(),
        }
    }
    fn keys(&self, name: &str) -> [String; 2] {
        ["pending", "done"].map(|kind| format!("{}:{name}:{kind}", self.prefix))
    }
}
#[cfg(feature = "redis")]
impl BroadcastStore for RedisBroadcasts {
    fn add<'a>(&'a self, name: &'a str, chats: &'a [i64]) -> StoreFuture<'a, ()> {
        Box::pin(async move {
            let [pending, done] = self.keys(name);
            let mut connection = self.connection.clone();
            for chunk in chats.chunks(1000) {
                let known: Vec<Option<i64>> = redis::cmd("HMGET")
                    .arg(&done)
                    .arg(chunk)
                    .query_async(&mut connection)
                    .await
                    .map_err(io::Error::other)?;
                let new: Vec<i64> = chunk
                    .iter()
                    .zip(known)
                    .filter_map(|(chat, outcome)| outcome.is_none().then_some(*chat))
                    .collect();
                if !new.is_empty() {
                    redis::cmd("SADD")
                        .arg(&pending)
                        .arg(new)
                        .query_async::<()>(&mut connection)
                        .await
                        .map_err(io::Error::other)?;
                }
            }
            Ok(())
        })
    }
    fn pending<'a>(&'a self, name: &'a str, limit: usize) -> StoreFuture<'a, Vec<i64>> {
        Box::pin(async move {
            redis::cmd("SRANDMEMBER")
                .arg(&self.keys(name)[0])
                .arg(limit)
                .query_async(&mut self.connection.clone())
                .await
                .map_err(io::Error::other)
        })
    }
    fn record<'a>(&'a self, name: &'a str, chat: i64, outcome: Outcome) -> StoreFuture<'a, ()> {
        Box::pin(async move {
            let [pending, done] = self.keys(name);
            let mut pipe = redis::pipe();
            pipe.atomic();
            pipe.cmd("HSET").arg(done).arg(chat).arg(outcome.code());
            pipe.cmd("SREM").arg(pending).arg(chat);
            pipe.query_async::<(i64, i64)>(&mut self.connection.clone())
                .await
                .map_err(io::Error::other)?;
            Ok(())
        })
    }
    fn summary<'a>(&'a self, name: &'a str) -> StoreFuture<'a, Summary> {
        Box::pin(async move {
            let [pending, done] = self.keys(name);
            let mut pipe = redis::pipe();
            pipe.cmd("SCARD").arg(pending);
            pipe.cmd("HVALS").arg(done);
            let (pending, codes): (u64, Vec<i64>) = pipe
                .query_async(&mut self.connection.clone())
                .await
                .map_err(io::Error::other)?;
            let mut summary = Summary {
                pending,
                ..Default::default()
            };
            for code in codes {
                summary.add(Outcome::from_code(code), 1);
            }
            Ok(summary)
        })
    }
    fn blocked<'a>(&'a self, name: &'a str) -> StoreFuture<'a, Vec<i64>> {
        Box::pin(async move {
            let done: Vec<(i64, i64)> = redis::cmd("HGETALL")
                .arg(&self.keys(name)[1])
                .query_async(&mut self.connection.clone())
                .await
                .map_err(io::Error::other)?;
            let blocked = done
                .into_iter()
                .filter(|(_, code)| Outcome::from_code(*code) == Outcome::Blocked);
            Ok(blocked.map(|(chat, _)| chat).collect())
        })
    }
}
