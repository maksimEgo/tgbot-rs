//! Echo private text messages. Use only on a bot with no active webhook.
use tgbot_rs::{Bot, methods::GetUpdates, polling::Poller};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bot = Bot::new(&std::env::var("BOT_TOKEN")?)?;
    let config = GetUpdates::default()
        .timeout(30)
        .allowed_updates(vec!["message".to_owned()]);
    let mut poller = Poller::new(bot.clone(), config)?;
    poller
        .run(|update| {
            let bot = bot.clone();
            async move {
                if let Some(msg) = update.message
                    && msg.chat.r#type == "private"
                    && let Some(text) = msg.text
                    && let Err(err) = bot.send_message(msg.chat.id, text).await
                {
                    eprintln!("Echo failed for update {}: {err}", update.update_id);
                }
                Ok(())
            }
        })
        .await?;
    Ok(())
}
