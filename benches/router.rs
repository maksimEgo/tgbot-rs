//! Dispatch only. Create owned updates before starting the clock. No HTTP calls.
use std::{hint::black_box, time::Instant};
use tgbot_rs::{Bot, Error, router::Context, types::Update};

async fn handle(ctx: Context) -> Result<(), Error> {
    black_box(ctx.update.update_id);
    Ok(())
}
#[tokio::main(flavor = "current_thread")]
async fn main() {
    const N: usize = 1024;
    let bot = Bot::new("1:test").unwrap();
    for size in [1, 16, 128, 512] {
        let mut router = bot.clone().router();
        for i in 0..size - 1 {
            router = router.on_command(&format!("cmd{i}"), handle);
        }
        let router = router
            .on_command("start", handle)
            .fallback(|_| async { Err(Error::InvalidResponse) });
        let mut times = Vec::new();
        for batch in 0..12 {
            let updates:Vec<Update>=(0..N).map(|_|serde_json::from_slice(br#"{"update_id":1,"message":{"message_id":2,"date":1,"chat":{"id":12,"type":"private"},"text":"/start invite"}}"#).unwrap()).collect();
            let start = Instant::now();
            for update in updates {
                router.dispatch(black_box(update)).await.unwrap();
            }
            let ns = start.elapsed().as_nanos() / N as u128;
            if batch > 0 {
                times.push(ns);
            }
        }
        times.sort_unstable();
        println!("commands={size} median_ns={}", times[5]);
    }
}
