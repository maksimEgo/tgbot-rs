use super::BatchStore;
use std::io;

/// PostgreSQL offsets in the application's current schema. Use a separate
/// namespace per environment. The caller drives the client connection.
#[cfg(feature = "postgres")]
pub struct PostgresOffsets {
    client: tokio_postgres::Client,
    namespace: String,
    load: tokio_postgres::Statement,
    save: tokio_postgres::Statement,
}
#[cfg(feature = "postgres")]
impl PostgresOffsets {
    /// Apply once before constructing the adapter. No DDL runs on startup.
    pub const SCHEMA:&'static str="CREATE TABLE IF NOT EXISTS tgbot_offsets (
        namespace TEXT NOT NULL, bot_id BIGINT NOT NULL, next_offset BIGINT NOT NULL CHECK (next_offset > 0),
        PRIMARY KEY (namespace,bot_id))";
    pub async fn new(
        client: tokio_postgres::Client,
        namespace: impl Into<String>,
    ) -> Result<Self, tokio_postgres::Error> {
        let load = client
            .prepare(
                "SELECT o.next_offset FROM unnest($2::bigint[]) WITH ORDINALITY AS ids(id,ord)
              LEFT JOIN tgbot_offsets o ON o.namespace=$1 AND o.bot_id=ids.id ORDER BY ids.ord",
            )
            .await?;
        let save = client
            .prepare(
                "INSERT INTO tgbot_offsets (namespace,bot_id,next_offset)
            SELECT $1, id, off FROM unnest($2::bigint[],$3::bigint[]) AS incoming(id,off)
            ON CONFLICT (namespace,bot_id) DO UPDATE SET next_offset=EXCLUDED.next_offset",
            )
            .await?;
        Ok(Self {
            client,
            namespace: namespace.into(),
            load,
            save,
        })
    }
}
#[cfg(feature = "postgres")]
impl BatchStore for PostgresOffsets {
    async fn load_many(&mut self, ids: &[i64]) -> io::Result<Vec<Option<i64>>> {
        let rows = self
            .client
            .query(&self.load, &[&self.namespace, &ids])
            .await
            .map_err(io::Error::other)?;
        rows.iter()
            .map(|row| row.try_get(0).map_err(io::Error::other))
            .collect()
    }
    async fn save_many(&mut self, rows: &[(i64, i64)]) -> io::Result<()> {
        let (ids, offsets): (Vec<_>, Vec<_>) = rows.iter().copied().unzip();
        self.client
            .execute(&self.save, &[&self.namespace, &ids, &offsets])
            .await
            .map_err(io::Error::other)?;
        Ok(())
    }
}

/// Redis hash, with one field per bot. Configure persistence and eviction
/// on the server according to the application's durability requirements.
#[cfg(feature = "redis")]
pub struct RedisOffsets {
    connection: redis::aio::MultiplexedConnection,
    key: String,
}
#[cfg(feature = "redis")]
impl RedisOffsets {
    pub fn new(connection: redis::aio::MultiplexedConnection, key: impl Into<String>) -> Self {
        Self {
            connection,
            key: key.into(),
        }
    }
}
#[cfg(feature = "redis")]
impl BatchStore for RedisOffsets {
    async fn load_many(&mut self, ids: &[i64]) -> io::Result<Vec<Option<i64>>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        redis::cmd("HMGET")
            .arg(&self.key)
            .arg(ids)
            .query_async(&mut self.connection)
            .await
            .map_err(io::Error::other)
    }
    async fn save_many(&mut self, rows: &[(i64, i64)]) -> io::Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let mut cmd = redis::cmd("HSET");
        cmd.arg(&self.key);
        for (id, next) in rows {
            cmd.arg(id).arg(next);
        }
        cmd.query_async::<i64>(&mut self.connection)
            .await
            .map_err(io::Error::other)?;
        Ok(())
    }
}
