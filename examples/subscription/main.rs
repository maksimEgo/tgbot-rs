//! Dedicated polling bot. Set BOT_TOKEN and a numeric CHANNEL_ID.
mod handlers;

use tgbot_rs::{Bot, methods::GetUpdates};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let channel = std::env::var("CHANNEL_ID")?.parse::<i64>()?;
    let bot = Bot::new(&std::env::var("BOT_TOKEN")?)?;
    let me = bot.get_me().await?;
    let mut router = handlers::subscription(bot, channel);
    if let Some(username) = me.username {
        router = router.username(&username);
    }
    let config =
        GetUpdates::default().allowed_updates(vec!["message".into(), "callback_query".into()]);
    router.with_concurrency(16)?.run_with(config).await?;
    Ok(())
}
