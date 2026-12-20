use tgbot_rs::{Bot, methods::CreateChatInviteLink};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bot = Bot::new(&std::env::var("BOT_TOKEN")?)?;
    let chat_id: i64 = std::env::var("CHAT_ID")?.parse()?;
    let mut invite = CreateChatInviteLink::new(chat_id.into());
    invite.member_limit = Some(1);
    let result = bot.execute(invite).await?;
    println!("{}", result.invite_link);
    Ok(())
}
