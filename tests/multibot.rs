#![cfg(feature = "multibot")]
use std::time::Duration;
use tgbot_rs::{
    Bot, Client, Error,
    methods::GetUpdates,
    multibot::{Config, MultiBotManager, State},
};

fn local() -> Client {
    Client::with_endpoint("http://127.0.0.1:1").unwrap()
}

#[test]
fn reject_bad_budgets_and_missing_runtime() {
    for cfg in [
        Config {
            max_handlers: 0,
            ..Config::default()
        },
        Config {
            max_polls: 0,
            ..Config::default()
        },
        Config {
            max_bots: 0,
            ..Config::default()
        },
    ] {
        assert!(MultiBotManager::new(local(), cfg).is_err());
    }
    assert!(MultiBotManager::with_clients(vec![], Config::default()).is_err());
    let mut m = MultiBotManager::new(local(), Config::default()).unwrap();
    assert!(matches!(
        m.add("1:test", Bot::router),
        Err(Error::Invalid(_))
    ));
    assert!(m.is_empty());
}

#[tokio::test]
async fn registration_capacity_and_balancing() {
    let mut m = MultiBotManager::with_clients(
        vec![local(), local()],
        Config {
            max_bots: 3,
            ..Config::default()
        },
    )
    .unwrap();
    for bad in [
        "x:token",
        "1:",
        "0:secret",
        "99999999999999999999999999:abc",
    ] {
        assert!(matches!(m.add(bad, Bot::router), Err(Error::Token)));
    }
    assert!(
        m.add_with("1:test", GetUpdates::default().limit(0), Bot::router)
            .is_err()
    );
    assert!(
        m.add("1:test", |_| local().bot("9:test").unwrap().router())
            .is_err()
    );
    assert_eq!(m.add("1:secret", Bot::router).unwrap(), 1);
    assert!(m.add("001:different", Bot::router).is_err());
    m.add("2:abc", Bot::router).unwrap();
    m.add("3:def", Bot::router).unwrap();
    assert_eq!(m.status(1).unwrap().pool, 0);
    assert_eq!(m.status(2).unwrap().pool, 1);
    assert_eq!(m.status(3).unwrap().pool, 0);
    assert!(m.add("4:ghi", Bot::router).is_err());
    assert_eq!(m.len(), 3);
    assert_eq!(m.statuses().count(), 3);
    assert!(!format!("{:?}", m.status(1)).contains("secret"));
    m.remove(2).await.unwrap();
    assert!(m.status(2).is_none());
    m.add("4:ghi", Bot::router).unwrap();
    assert_eq!(m.status(4).unwrap().pool, 1);
    let reports = m.shutdown().await;
    assert_eq!(reports.iter().map(|s| s.id).collect::<Vec<_>>(), [1, 3, 4]);
    assert!(m.is_empty());
    assert!(m.shutdown().await.is_empty());
    assert!(m.add("5:last", Bot::router).is_err());
}

#[cfg(feature = "webhook")]
mod http {
    use super::*;
    use axum::{Router, body::Bytes, extract::Path, routing::post};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tgbot_rs::multibot::{Failure, Status};
    use tokio::{
        sync::{Notify, Semaphore},
        time::{Instant, sleep, timeout},
    };

    const PAGE: &str = r#"{"ok":true,"result":[{"update_id":10},{"update_id":11}]}"#;
    const ONE: &str = r#"{"ok":true,"result":[{"update_id":10}]}"#;

    async fn server(app: Router, cfg: Config) -> MultiBotManager {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client =
            Client::with_endpoint(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        MultiBotManager::new(client, cfg).unwrap()
    }
    async fn until(m: &MultiBotManager, id: i64, predicate: impl Fn(Status) -> bool) -> Status {
        let mut rx = m.monitor(id).unwrap();
        timeout(Duration::from_secs(6), async {
            let mut status = rx.snapshot();
            while !predicate(status) {
                status = rx.changed().await.unwrap();
            }
            status
        })
        .await
        .expect("worker did not reach expected state")
    }

    #[tokio::test]
    async fn isolates_panic_unauthorized_and_handler_failure() {
        let app = Router::new().route(
            "/{bot}/getUpdates",
            post(|Path(bot): Path<String>, body: Bytes| async move {
                if bot == "bot1:test" {
                    return r#"{"ok":false,"error_code":401,"description":"sensitive"}"#;
                }
                let q: serde_json::Value = serde_json::from_slice(&body).unwrap();
                if q["offset"] == 12 {
                    std::future::pending::<()>().await;
                }
                PAGE
            }),
        );
        let mut m = server(app, Config::default()).await;
        m.add("1:test", Bot::router).unwrap();
        m.add("2:test", |b| {
            b.router()
                .fallback(|_| async { panic!("controlled test panic") })
        })
        .unwrap();
        m.add("3:test", |b| {
            b.router()
                .with_concurrency(1)
                .unwrap()
                .fallback(|ctx| async move {
                    if ctx.update.update_id == 11 {
                        Err(Error::Http(503))
                    } else {
                        Ok(())
                    }
                })
        })
        .unwrap();
        m.add("4:test", Bot::router).unwrap();
        let auth = until(&m, 1, |s| s.state == State::Failed(Failure::Api(401))).await;
        assert!(!format!("{auth:?}").contains("sensitive"));
        until(&m, 2, |s| s.state == State::Failed(Failure::Panic)).await;
        let failed = until(&m, 3, |s| s.state == State::Failed(Failure::Handler)).await;
        assert_eq!(
            (failed.offset, failed.committed, failed.retries),
            (Some(11), 1, 0)
        );
        until(&m, 4, |s| s.committed == 2).await;
        assert_eq!(m.shutdown().await[3].state, State::Stopped);
    }

    #[tokio::test]
    async fn recovery_backoff_releases_poll_slot() {
        let n = Arc::new(AtomicUsize::new(0));
        let calls = n.clone();
        let app = Router::new().route(
            "/{bot}/getUpdates",
            post(move |Path(bot): Path<String>| {
                let n = calls.clone();
                async move {
                    if bot == "bot2:test" {
                        return r#"{"ok":false,"error_code":409}"#;
                    }
                    match n.fetch_add(1, Ordering::SeqCst) {
                        0 => r#"{"ok":false,"error_code":502}"#,
                        1 => r#"{"ok":false,"error_code":429,"parameters":{"retry_after":1}}"#,
                        2 => ONE,
                        _ => std::future::pending().await,
                    }
                }
            }),
        );
        let mut m = server(
            app,
            Config {
                max_polls: 1,
                ..Config::default()
            },
        )
        .await;
        let start = Instant::now();
        m.add("1:test", Bot::router).unwrap();
        until(&m, 1, |s| s.retries == 1).await;
        m.add("2:test", Bot::router).unwrap();
        until(&m, 2, |s| s.state == State::Failed(Failure::Api(409))).await;
        let status = until(&m, 1, |s| s.committed == 1).await;
        assert!(start.elapsed() >= Duration::from_secs(2));
        assert_eq!((status.retries, status.offset), (2, Some(11)));
        m.shutdown().await;
    }

    #[tokio::test]
    async fn restart_resumes_and_monitor_survives() {
        let app = Router::new().route(
            "/{bot}/getUpdates",
            post(|body: Bytes| async move {
                let q: serde_json::Value = serde_json::from_slice(&body).unwrap();
                match q["offset"].as_i64() {
                    Some(10) => PAGE,
                    Some(11) => r#"{"ok":true,"result":[{"update_id":11}]}"#,
                    _ => std::future::pending().await,
                }
            }),
        );
        let mut m = server(app, Config::default()).await;
        let calls = Arc::new(AtomicUsize::new(0));
        m.add_with("1:test", GetUpdates::default().offset(10), move |b| {
            b.router().with_concurrency(1).unwrap().fallback(move |_| {
                let order = calls.fetch_add(1, Ordering::SeqCst);
                async move {
                    if order == 1 {
                        Err(Error::InvalidResponse)
                    } else {
                        Ok(())
                    }
                }
            })
        })
        .unwrap();
        let mut monitor = m.monitor(1).unwrap();
        let first = until(&m, 1, |s| s.state == State::Failed(Failure::Handler)).await;
        assert_eq!(first.offset, Some(11));
        m.restart(1).await.unwrap();
        until(&m, 1, |s| s.committed == 2).await;
        let last = timeout(Duration::from_secs(1), m.remove(1))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            (last.restarts, last.offset, last.state),
            (1, Some(12), State::Stopped)
        );
        assert_eq!(monitor.snapshot(), last);
        assert_eq!(monitor.changed().await, Some(last));
        assert_eq!(monitor.changed().await, None);
    }

    #[tokio::test]
    async fn pending_poll_budget_and_immediate_stop() {
        let starts = Arc::new(AtomicUsize::new(0));
        let hits = starts.clone();
        let app = Router::new().route(
            "/{bot}/getUpdates",
            post(move || {
                hits.fetch_add(1, Ordering::SeqCst);
                async { std::future::pending::<&'static str>().await }
            }),
        );
        let mut m = server(
            app,
            Config {
                max_polls: 1,
                ..Config::default()
            },
        )
        .await;
        m.add("1:test", Bot::router).unwrap();
        until(&m, 1, |s| s.state == State::Polling).await;
        m.add("2:test", Bot::router).unwrap();
        sleep(Duration::from_millis(20)).await;
        assert_eq!(m.status(2).unwrap().state, State::Waiting);
        assert!(starts.load(Ordering::SeqCst) <= 1);
        let stop = timeout(Duration::from_secs(1), m.stop(1))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stop.state, State::Stopped);
        until(&m, 2, |s| s.state == State::Polling).await;
        m.shutdown().await;
    }

    #[tokio::test]
    async fn shared_handler_budget_and_drain() {
        let app = Router::new().route("/{bot}/getUpdates", post(|| async { ONE }));
        let mut m = server(
            app,
            Config {
                max_handlers: 1,
                ..Config::default()
            },
        )
        .await;
        let gate = Arc::new(Semaphore::new(0));
        let started = Arc::new(AtomicUsize::new(0));
        for id in 1..=3 {
            let gate = gate.clone();
            let count = started.clone();
            m.add(&format!("{id}:test"), move |b| {
                b.router().fallback(move |_| {
                    let gate = gate.clone();
                    count.fetch_add(1, Ordering::SeqCst);
                    async move {
                        gate.acquire().await.unwrap().forget();
                        Ok(())
                    }
                })
            })
            .unwrap();
        }
        for id in 1..=3 {
            until(&m, id, |s| s.state == State::Handling).await;
        }
        assert_eq!(started.load(Ordering::SeqCst), 1);
        let mut draining = Box::pin(m.shutdown());
        assert!(
            timeout(Duration::from_millis(20), &mut draining)
                .await
                .is_err()
        );
        gate.add_permits(3);
        let final_states = timeout(Duration::from_secs(1), draining).await.unwrap();
        assert_eq!(started.load(Ordering::SeqCst), 3);
        assert!(
            final_states
                .iter()
                .all(|s| s.committed == 1 && s.state == State::Stopped)
        );
    }

    #[tokio::test]
    async fn common_deadline_cancels_stuck_work() {
        let app = Router::new().route("/{bot}/getUpdates", post(|| async { PAGE }));
        let mut m = server(
            app,
            Config {
                drain_timeout: Duration::from_millis(60),
                ..Config::default()
            },
        )
        .await;
        let dir = Temp::new("abort");
        let files = Arc::new(FileOffsets::new(&dir.0));
        m.set_offset_store(files.clone()).unwrap();
        for id in 1..=12 {
            m.add(&format!("{id}:test"), |b| {
                b.router()
                    .with_concurrency(1)
                    .unwrap()
                    .fallback(|ctx| async move {
                        if ctx.update.update_id == 11 {
                            std::future::pending::<()>().await;
                        }
                        Ok(())
                    })
            })
            .unwrap();
        }
        for id in 1..=12 {
            until(&m, id, |s| s.committed == 1).await;
        }
        let reports = timeout(Duration::from_millis(500), m.shutdown())
            .await
            .unwrap();
        assert!(
            reports
                .iter()
                .all(|s| s.state == State::Aborted && s.offset == Some(11))
        );
        for id in 1..=12 {
            assert_eq!(files.load(id).await.unwrap(), Some(11));
        }
    }

    #[tokio::test]
    async fn panic_keeps_durable_prefix() {
        let dir = Temp::new("panic");
        let files = Arc::new(FileOffsets::new(&dir.0));
        let app = Router::new().route("/{bot}/getUpdates", post(|| async { PAGE }));
        let mut m = server(app, Config::default()).await;
        m.set_offset_store(files.clone()).unwrap();
        m.add("1:test", |b| {
            b.router()
                .with_concurrency(1)
                .unwrap()
                .fallback(|ctx| async move {
                    assert_eq!(ctx.update.update_id, 10);
                    Ok(())
                })
        })
        .unwrap();
        let failed = until(&m, 1, |s| s.state == State::Failed(Failure::Panic)).await;
        assert_eq!((failed.offset, failed.committed), (Some(11), 1));
        assert_eq!(files.load(1).await.unwrap(), Some(11));
    }

    #[tokio::test]
    async fn flood_without_delay_backs_off() {
        let app = Router::new().route(
            "/{bot}/getUpdates",
            post(|| async { r#"{"ok":false,"error_code":429}"# }),
        );
        let mut m = server(app, Config::default()).await;
        m.add("1:test", Bot::router).unwrap();
        let s = until(&m, 1, |s| s.retries == 1).await;
        assert!(
            matches!(s.state, State::Backoff { reason: Failure::Api(429), delay } if delay >= Duration::from_secs(1))
        );
        m.shutdown().await;
    }

    #[tokio::test]
    async fn stop_interrupts_flood_wait() {
        let app = Router::new().route(
            "/{bot}/getUpdates",
            post(|| async { r#"{"ok":false,"error_code":429,"parameters":{"retry_after":3600}}"# }),
        );
        let mut m = server(app, Config::default()).await;
        m.add("3:test", Bot::router).unwrap();
        until(&m, 3, |s| s.retries == 1).await;
        assert_eq!(
            timeout(Duration::from_secs(1), m.stop(3))
                .await
                .unwrap()
                .unwrap()
                .state,
            State::Stopped
        );
    }

    #[tokio::test]
    async fn drop_cancels_instead_of_detaching() {
        let wake = Arc::new(Notify::new());
        struct Cleanup(Arc<Notify>);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                self.0.notify_one();
            }
        }
        let app = Router::new().route("/{bot}/getUpdates", post(|| async { ONE }));
        let mut m = server(app, Config::default()).await;
        let signal = wake.clone();
        m.add("1:test", move |b| {
            b.router().fallback(move |_| {
                let guard = Cleanup(signal.clone());
                async move {
                    let _guard = guard;
                    std::future::pending().await
                }
            })
        })
        .unwrap();
        until(&m, 1, |s| s.state == State::Handling).await;
        let mut monitor = m.monitor(1).unwrap();
        drop(m);
        assert_eq!(
            timeout(Duration::from_secs(1), monitor.changed())
                .await
                .unwrap()
                .unwrap()
                .state,
            State::Aborted
        );
        timeout(Duration::from_secs(1), wake.notified())
            .await
            .unwrap();
    }

    use std::{fs, io, path::PathBuf};
    use tgbot_rs::multibot::{FileOffsets, OffsetStore};
    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "tgbot-{name}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[tokio::test]
    async fn recover_prefix_after_new_manager_and_token_rotation() {
        const CHILD: &str = "TGBOT_RS_TEST_OFFSET_CHILD";
        if std::env::var_os(CHILD).is_some() {
            let mut first = server(
                Router::new().route("/{bot}/getUpdates", post(|| async { PAGE })),
                Config::default(),
            )
            .await;
            first
                .set_offset_store(Arc::new(FileOffsets::new(".")))
                .unwrap();
            first
                .add("1:test", |b| {
                    b.router()
                        .with_concurrency(1)
                        .unwrap()
                        .fallback(|ctx| async move {
                            if ctx.update.update_id == 11 {
                                Err(Error::Http(503))
                            } else {
                                Ok(())
                            }
                        })
                })
                .unwrap();
            assert!(
                first
                    .set_offset_store(Arc::new(FileOffsets::new(".")))
                    .is_err()
            );
            let failed = until(&first, 1, |s| s.state == State::Failed(Failure::Handler)).await;
            assert_eq!((failed.offset, failed.committed), (Some(11), 1));
            return;
        }
        let dir = Temp::new("recover");
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "http::recover_prefix_after_new_manager_and_token_rotation",
            ])
            .current_dir(&dir.0)
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(child.status.success(), "{child:?}");
        assert_eq!(
            fs::read_to_string(dir.0.join("1.offset")).unwrap(),
            "1 11\n"
        );
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let app = Router::new().route(
            "/{bot}/getUpdates",
            post(move |body: Bytes| {
                let tx = tx.clone();
                async move {
                    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                    tx.send(v["offset"].as_i64()).unwrap();
                    if v["offset"] == 11 {
                        r#"{"ok":true,"result":[{"update_id":11}]}"#
                    } else {
                        std::future::pending().await
                    }
                }
            }),
        );
        let mut second = server(app, Config::default()).await;
        let files = Arc::new(FileOffsets::new(&dir.0));
        second.set_offset_store(files.clone()).unwrap();
        second
            .add_with("1:rotated", GetUpdates::default().offset(5), Bot::router)
            .unwrap();
        for expected in [11, 12] {
            assert_eq!(
                timeout(Duration::from_secs(3), rx.recv()).await.unwrap(),
                Some(Some(expected))
            );
        }
        assert_eq!(files.load(1).await.unwrap(), Some(12));
        assert_eq!(second.remove(1).await.unwrap().committed, 1);
        assert_eq!(files.load(1).await.unwrap(), Some(12));
    }

    #[tokio::test]
    async fn malformed_files_stop_only_affected_bot() {
        let dir = Temp::new("invalid");
        let store = Arc::new(FileOffsets::new(&dir.0));
        assert_eq!(store.load(1).await.unwrap(), None);
        for bad in ["", "1 11", "1 0\n", "2 11\n", "1 -1\n", "1 10\nextra\n"] {
            fs::write(dir.0.join("1.offset"), bad).unwrap();
            assert_eq!(
                store.load(1).await.unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
        let app = Router::new().route(
            "/{bot}/getUpdates",
            post(|| async { r#"{"ok":false,"error_code":401,"description":"test"}"# }),
        );
        let mut m = server(app, Config::default()).await;
        m.set_offset_store(store.clone()).unwrap();
        for token in ["1:test", "2:test"] {
            m.add(token, Bot::router).unwrap();
        }
        until(&m, 1, |s| s.state == State::Failed(Failure::OffsetLoad)).await;
        until(&m, 2, |s| s.state == State::Failed(Failure::Api(401))).await;
        store.save(1, 45).await.unwrap();
        m.restart(1).await.unwrap();
        assert_eq!(
            until(&m, 1, |s| s.state == State::Failed(Failure::Api(401)))
                .await
                .offset,
            Some(45)
        );
        m.shutdown().await;
    }

    #[tokio::test]
    async fn failed_save_prevents_followup_poll() {
        let dir = Temp::new("write");
        let files = Arc::new(FileOffsets::new(&dir.0));
        files.save(1, 10).await.unwrap();
        fs::create_dir(dir.0.join("1.offset.tmp")).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let app = Router::new().route(
            "/{bot}/getUpdates",
            post(move || {
                counter.fetch_add(1, Ordering::Relaxed);
                async { PAGE }
            }),
        );
        let mut m = server(app, Config::default()).await;
        m.set_offset_store(files.clone()).unwrap();
        let handled = Arc::new(AtomicUsize::new(0));
        let count = handled.clone();
        m.add("1:test", move |bot| {
            bot.router().fallback(move |_| {
                count.fetch_add(1, Ordering::Relaxed);
                async { Ok(()) }
            })
        })
        .unwrap();
        let failed = until(&m, 1, |s| s.state == State::Failed(Failure::OffsetSave)).await;
        assert_eq!((failed.offset, failed.committed), (Some(10), 0));
        assert_eq!(handled.load(Ordering::Relaxed), 1);
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(files.load(1).await.unwrap(), Some(10));
        fs::remove_dir(dir.0.join("1.offset.tmp")).unwrap();
        m.restart(1).await.unwrap();
        let retried = until(&m, 1, |s| s.offset == Some(12)).await;
        // The first failed checkpoint stops delivery before the second update.
        assert!(retried.duplicates >= 1);
        assert_eq!(handled.load(Ordering::Relaxed), 2);
        assert_eq!(files.load(1).await.unwrap(), Some(12));
        m.shutdown().await;
    }

    #[tokio::test]
    async fn skips_stale_and_in_page_duplicates_per_bot() {
        let app=Router::new().route("/{bot}/getUpdates",post(|body:Bytes|async move{
            let v:serde_json::Value=serde_json::from_slice(&body).unwrap();
            if v["offset"]==13 {std::future::pending::<()>().await;}
            r#"{"ok":true,"result":[{"update_id":10},{"update_id":11},{"update_id":12},{"update_id":11}]}"#
        }));
        let mut m = server(app, Config::default()).await;
        let calls = Arc::new(AtomicUsize::new(0));
        for token in ["1:test", "2:test"] {
            let counter = calls.clone();
            m.add_with(token, GetUpdates::default().offset(11), move |bot| {
                bot.router().fallback(move |_| {
                    counter.fetch_add(1, Ordering::Relaxed);
                    async { Ok(()) }
                })
            })
            .unwrap();
        }
        for id in [1, 2] {
            let s = until(&m, id, |s| s.offset == Some(13)).await;
            assert_eq!((s.duplicates, s.committed), (2, 2));
        }
        assert_eq!(calls.load(Ordering::Relaxed), 4);
        m.shutdown().await;
    }

    #[tokio::test]
    async fn successful_parallel_handler_survives_restart_after_gap() {
        let app = Router::new().route(
            "/{bot}/getUpdates",
            post(|body: Bytes| async move {
                let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                if v["offset"] == 12 {
                    std::future::pending::<()>().await;
                }
                PAGE
            }),
        );
        let mut m = server(app, Config::default()).await;
        let first = Arc::new(AtomicUsize::new(0));
        let second = Arc::new(AtomicUsize::new(0));
        let gate = Arc::new(Notify::new());
        let (a, b) = (first.clone(), second.clone());
        m.add("1:test", move |bot| {
            bot.router().fallback(move |ctx| {
                let (a, b, gate) = (a.clone(), b.clone(), gate.clone());
                async move {
                    if ctx.update.update_id == 10 {
                        if a.fetch_add(1, Ordering::Relaxed) == 0 {
                            gate.notified().await;
                            return Err(Error::Http(500));
                        }
                    } else {
                        b.fetch_add(1, Ordering::Relaxed);
                        gate.notify_one();
                    }
                    Ok(())
                }
            })
        })
        .unwrap();
        assert_eq!(
            until(&m, 1, |s| s.state == State::Failed(Failure::Handler))
                .await
                .offset,
            None
        );
        m.restart(1).await.unwrap();
        let s = until(&m, 1, |s| s.offset == Some(12)).await;
        assert_eq!((s.duplicates, s.committed), (1, 2));
        assert_eq!(
            (
                first.load(Ordering::Relaxed),
                second.load(Ordering::Relaxed)
            ),
            (2, 1)
        );
        m.shutdown().await;
    }
}
