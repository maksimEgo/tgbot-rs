//! Several bots behind one HTTPS proxy that forwards PUBLIC_URL to 127.0.0.1:8080.
//! BOT_TOKENS is a comma-separated list. WEBHOOK_SECRET is shared by these bots.
use std::future::IntoFuture;
use tgbot_rs::{
    Client,
    multibot::{WebhookConfig, WebhookManager},
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let hub = WebhookManager::new(Client::new()?, WebhookConfig::default())?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
    let server = tokio::spawn(axum::serve(listener, hub.router()).into_future());

    let (url, secret) = (
        std::env::var("PUBLIC_URL")?,
        std::env::var("WEBHOOK_SECRET")?,
    );
    for token in std::env::var("BOT_TOKENS")?.split(',') {
        let id = hub.add(token.trim(), &secret, |bot| {
            bot.on_command("start", |ctx| async move {
                ctx.reply("Welcome!").await.map(|_| ())
            })
        })?;
        hub.connect(id, &url, |request| {
            request.allowed_updates(vec!["message".to_owned()])
        })
        .await?;
        println!("Bot {id} connected");
    }

    println!("Press Enter to stop");
    tokio::task::spawn_blocking(|| std::io::stdin().read_line(&mut String::new())).await??;
    println!("All updates finished: {}", hub.shutdown().await);
    for status in hub.statuses() {
        println!("{status:?}");
    }
    server.abort();
    Ok(())
}
