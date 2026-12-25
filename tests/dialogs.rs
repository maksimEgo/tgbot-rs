#![cfg(feature = "router")]
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    io,
    sync::{Arc, Mutex},
};
use tgbot_rs::{
    Bot, Error,
    router::Router,
    storage::{DialogKey, DialogStore, MemoryDialogs, StoreFuture},
    types::Update,
};

#[derive(Serialize, Deserialize)]
enum Step {
    Name,
    Age { name: String },
}
type Log = Arc<Mutex<Vec<String>>>;

fn text(chat: i64, user: i64, body: &str) -> Update {
    serde_json::from_value(json!({"update_id":2,"message":{"message_id":1,"date":1,
        "chat":{"id":chat,"type":"group"},"from":{"id":user,"is_bot":false,"first_name":"A"},"text":body}}))
    .unwrap()
}
fn form(store: Arc<dyn DialogStore>, log: Log) -> Router {
    Bot::new("1:test")
        .unwrap()
        .on_command(
            "start",
            |ctx| async move { ctx.set_state(&Step::Name).await },
        )
        .on_command("cancel", |ctx| async move { ctx.clear_state().await })
        .on_state(
            |step| matches!(step, Step::Name),
            |ctx, _| async move {
                let name = ctx.text().unwrap_or_default().to_owned();
                ctx.set_state(&Step::Age { name }).await?;
                assert!(matches!(ctx.state::<Step>()?, Some(Step::Age { .. })));
                Ok(())
            },
        )
        .on_state(
            |step| matches!(step, Step::Age { .. }),
            move |ctx, step| {
                let log = log.clone();
                async move {
                    if let Step::Age { name } = step {
                        log.lock()
                            .unwrap()
                            .push(format!("{name} {}", ctx.text().unwrap()));
                    }
                    ctx.clear_state().await
                }
            },
        )
        .dialogs(store)
}

#[tokio::test]
async fn conversation_survives_a_new_router() {
    let (store, log) = (Arc::new(MemoryDialogs::default()), Log::default());
    let send = async |chat, user, body: &str| {
        // A new router per update shows that state lives only in the store.
        let router = form(store.clone(), log.clone());
        router.dispatch(text(chat, user, body)).await.unwrap();
    };
    send(1, 7, "/start").await;
    send(1, 8, "not in a dialog").await;
    send(2, 7, "another chat").await;
    send(1, 7, "Ann").await;
    send(1, 7, "30").await;
    send(1, 7, "finished").await;
    send(1, 7, "/start").await;
    send(1, 7, "/cancel").await;
    send(1, 7, "cancelled").await;
    assert_eq!(*log.lock().unwrap(), ["Ann 30"]);
}

struct Broken;
impl DialogStore for Broken {
    fn load(&self, _: DialogKey) -> StoreFuture<'_, Option<String>> {
        Box::pin(async { Err(io::Error::other("down")) })
    }
    fn save(&self, _: DialogKey, _: String) -> StoreFuture<'_, ()> {
        unreachable!()
    }
    fn remove(&self, _: DialogKey) -> StoreFuture<'_, ()> {
        unreachable!()
    }
}

#[tokio::test]
async fn storage_errors_reach_the_policy() {
    let router = form(Arc::new(Broken), Log::default());
    let result = router.dispatch(text(1, 7, "/start")).await;
    assert!(matches!(result, Err(Error::Io(_))));
    let router = router.on_error(|_, err| async move {
        assert!(matches!(err, Error::Io(_)));
        Ok(())
    });
    router.dispatch(text(1, 7, "/start")).await.unwrap();
}

#[tokio::test]
async fn state_without_a_store_is_an_error() {
    let router = Bot::new("1:test")
        .unwrap()
        .on_command("start", |ctx| async move {
            assert!(ctx.state::<Step>()?.is_none());
            ctx.set_state(&Step::Name).await
        });
    let result = router.dispatch(text(1, 7, "/start")).await;
    assert!(matches!(result, Err(Error::Invalid(_))));
}
