//! Measure local offset storage separately from transport and handlers.
use futures_util::{StreamExt, stream};
use std::{
    fs,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tgbot_rs::multibot::{FileOffsets, OffsetStore};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let count = 1000;
    let parallel = 32;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("tgbot-offsets-{}-{nonce}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let store = &FileOffsets::new(&path);
    for round in 1..=5 {
        let start = Instant::now();
        stream::iter(1..=count)
            .for_each_concurrent(parallel, |id| async move {
                store.save(id, id + round).await.unwrap();
            })
            .await;
        let save = start.elapsed();
        let start = Instant::now();
        stream::iter(1..=count)
            .for_each_concurrent(parallel, |id| async move {
                assert_eq!(store.load(id).await.unwrap(), Some(id + round));
            })
            .await;
        let load = start.elapsed();
        println!(
            "round={round} bots={count} parallel={parallel} save_us={} load_us={}",
            save.as_micros(),
            load.as_micros()
        );
    }
    fs::remove_dir_all(path).unwrap();
}
