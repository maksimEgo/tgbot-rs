//! Loopback only. The Axum server is a separate process with four Tokio workers.
#[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOC: tgbot_rs::MiMalloc = tgbot_rs::MiMalloc;
use axum::{Router, body::Bytes, routing::post};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};
use tgbot_rs::{Bot, Client, methods::GetChatMemberCount};
use tokio::{runtime::Builder, task::JoinSet};

const TASKS: usize = 64;
const N: usize = 64000;
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
async fn serve() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let app = Router::new().route(
        "/{bot}/getChatMemberCount",
        post(|_: Bytes| async { r#"{"ok":true,"result":100}"# }),
    );
    println!("http://{}", listener.local_addr().unwrap());
    axum::serve(listener, app).await.unwrap();
}
async fn load(bots: Arc<Vec<Bot>>, count: usize) -> Vec<u64> {
    let mut jobs = JoinSet::new();
    for task in 0..TASKS {
        let bots = bots.clone();
        jobs.spawn(async move {
            let mut latencies = Vec::with_capacity(count / TASKS);
            for i in (task..count).step_by(TASKS) {
                let start = Instant::now();
                let result = bots[i % bots.len()]
                    .execute(GetChatMemberCount::new(42.into()))
                    .await
                    .unwrap();
                assert_eq!(result, 100);
                latencies.push(start.elapsed().as_micros() as u64);
            }
            latencies
        });
    }
    let mut samples = Vec::with_capacity(count);
    while let Some(job) = jobs.join_next().await {
        samples.extend(job.unwrap());
    }
    samples
}
async fn measure(base: &str, threads: usize, pools: usize) {
    let root = Client::with_endpoint(base).unwrap();
    let clients: Vec<_> = (0..pools)
        .map(|_| {
            root.clone()
                .with_hyper_pool(TASKS / pools, Duration::from_secs(90))
                .unwrap()
        })
        .collect();
    let bots: Arc<Vec<Bot>> = Arc::new(
        (0..10000)
            .map(|i| clients[i % pools].bot(&format!("{}:test", i + 1)).unwrap())
            .collect(),
    );
    load(bots.clone(), 3200).await;
    let start = Instant::now();
    let mut samples = load(bots, N).await;
    let rps = N as f64 / start.elapsed().as_secs_f64();
    assert_eq!(samples.len(), N);
    samples.sort_unstable();
    println!(
        "threads={threads} pools={pools} rps={rps:.0} p50={} p95={} p99={}",
        samples[N / 2],
        samples[N * 95 / 100],
        samples[N * 99 / 100]
    );
}
fn main() {
    let runtime = |n| {
        Builder::new_multi_thread()
            .worker_threads(n)
            .enable_all()
            .build()
            .unwrap()
    };
    if std::env::args().any(|arg| arg == "--server") {
        return runtime(4).block_on(serve());
    }
    let exe = std::env::current_exe().unwrap();
    let mut command = if let Ok(cpus) = std::env::var("TG_SERVER_CPUS") {
        let mut cmd = Command::new("taskset");
        cmd.arg("-c").arg(cpus).arg(exe);
        cmd
    } else {
        Command::new(exe)
    };
    let mut server = Server(
        command
            .arg("--server")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut base = String::new();
    BufReader::new(server.0.stdout.take().unwrap())
        .read_line(&mut base)
        .unwrap();
    let mut modes = [(1, 1), (2, 1), (4, 1), (2, 2), (4, 4)];
    for round in 1..=5 {
        println!("round {round}");
        for (threads, pools) in modes {
            runtime(threads).block_on(measure(base.trim(), threads, pools));
        }
        modes.rotate_left(1);
    }
}
