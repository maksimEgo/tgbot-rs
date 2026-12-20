//! Persistent next-update offsets. One active poller per bot is required.
use futures_util::future::BoxFuture;
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::{sync::Mutex, task::spawn_blocking};

/// The manager loads before polling and waits for a successful save before
/// acknowledging updates. Implementations must serialize writes with later
/// reads even if the calling task is cancelled. Only missing keys return None.
pub trait OffsetStore: Send + Sync + 'static {
    fn load(&self, bot_id: i64) -> BoxFuture<'_, io::Result<Option<i64>>>;
    fn save(&self, bot_id: i64, next: i64) -> BoxFuture<'_, io::Result<()>>;
}

/// Atomic file replacement in a trusted local directory owned by one process.
/// Files survive removal of a bot. Use separate directories for separate environments.
#[derive(Clone, Debug)]
pub struct FileOffsets(Arc<Path>);

// An aborted async task cannot stop an in-flight blocking rename. Keep the
// lock inside the blocking job so a restarted worker waits for that rename.
static LOCKS: [Mutex<()>; 128] = [const { Mutex::const_new(()) }; 128];

impl FileOffsets {
    /// The directory is created lazily on the first load or save.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self(Arc::from(dir.into()))
    }

    async fn access<T: Send + 'static>(
        &self,
        id: i64,
        op: impl FnOnce(&Path) -> io::Result<T> + Send + 'static,
    ) -> io::Result<T> {
        let dir = self.0.clone();
        let guard = LOCKS[id as usize % LOCKS.len()].lock().await;
        spawn_blocking(move || {
            let _guard = guard;
            fs::create_dir_all(&dir)?;
            op(&dir.join(format!("{id}.offset")))
        })
        .await
        .map_err(io::Error::other)?
    }
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid bot offset")
}

impl OffsetStore for FileOffsets {
    fn load(&self, id: i64) -> BoxFuture<'_, io::Result<Option<i64>>> {
        Box::pin(self.access(id, move |path| {
            let file = match File::open(path) {
                Ok(f) => f,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(e),
            };
            let mut data = String::new();
            file.take(65).read_to_string(&mut data)?;
            let (key, value) = data
                .strip_suffix('\n')
                .and_then(|s| s.split_once(' '))
                .ok_or_else(invalid)?;
            let next = value.parse::<i64>().map_err(|_| invalid())?;
            if data.len() > 64 || key != id.to_string() || next <= 0 {
                return Err(invalid());
            }
            Ok(Some(next))
        }))
    }
    fn save(&self, id: i64, next: i64) -> BoxFuture<'_, io::Result<()>> {
        Box::pin(self.access(id, move |path| {
            if next <= 0 {
                return Err(invalid());
            }
            let tmp = path.with_extension("offset.tmp");
            match fs::remove_file(&tmp) {
                Ok(()) => (),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
            let mut file = File::create_new(&tmp)?;
            writeln!(file, "{id} {next}")?;
            file.sync_all()?;
            drop(file);
            fs::rename(tmp, path)?;
            #[cfg(unix)]
            File::open(path.parent().unwrap())?.sync_all()?;
            Ok(())
        }))
    }
}
