//! Mount behind an HTTPS proxy. Use the same secret in setWebhook.
use tgbot_rs::webhook::Webhook;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let webhook = Webhook::new(&std::env::var("WEBHOOK_SECRET")?, 2 * 1024 * 1024, 64)?;
    let app = webhook.router(|update| async move {
        println!("Received update {}", update.update_id);
        Ok(())
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
    axum::serve(listener, app).await?;
    Ok(())
}
