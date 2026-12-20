//! Opt-in writes for a dedicated staging bot. Read a token from a pipe.
use std::{io::IsTerminal, process::ExitCode};
use tgbot_rs::{Bot, Error, MessageOrTrue, methods::*, types::BotCommand};

async fn commands(bot: &Bot) -> Result<(), Error> {
    let before = bot.execute(GetMyCommands::default()).await?;
    if !before.is_empty() {
        println!("Existing commands left intact");
        return Ok(());
    }
    let marker = "tgbot_probe";
    let label = "Temporary connection check";
    let set = bot
        .execute(SetMyCommands::new(vec![BotCommand::new(
            marker.into(),
            label.into(),
        )]))
        .await;
    // Even a transport error can mean the write reached Telegram.
    let mut last = Error::InvalidResponse;
    for _ in 0..3 {
        match bot.execute(GetMyCommands::default()).await {
            Ok(items) if items.is_empty() => {
                return Err(set.err().unwrap_or(Error::InvalidResponse));
            }
            Ok(items)
                if items.len() == 1
                    && items[0].command == marker
                    && items[0].description == label =>
            {
                match bot.execute(DeleteMyCommands::default()).await {
                    Ok(true) => break,
                    Err(e) => last = e,
                    _ => {}
                }
            }
            Ok(_) => return Err(Error::Invalid("concurrent command change")),
            Err(e) => last = e,
        }
    }
    if !bot.execute(GetMyCommands::default()).await?.is_empty() {
        return Err(last);
    }
    if !set? {
        return Err(Error::InvalidResponse);
    }
    println!("setMyCommands, getMyCommands, deleteMyCommands, restoration OK");
    Ok(())
}

async fn exchange(bot: &Bot, chat: i64) -> Result<(), Error> {
    let sent = bot
        .send_message(chat, "Проверяю работу Telegram Bot API…")
        .await?;
    let id = sent.message_id;
    let text = "Проверка редактирования завершена.";
    let edit = bot
        .execute(
            EditMessageText::default()
                .text(text)
                .chat_id(chat)
                .message_id(id),
        )
        .await;
    let removed = bot.execute(DeleteMessage::new(chat.into(), id)).await?;
    if !removed
        || !matches!(edit?, MessageOrTrue::Updated(m) if m.message_id==id && m.text.as_deref()==Some(text))
    {
        return Err(Error::InvalidResponse);
    }
    println!("sendMessage, editMessageText, deleteMessage OK");
    Ok(())
}

async fn run() -> Result<(), Error> {
    if std::io::stdin().is_terminal() {
        return Err(Error::Invalid("pipe required"));
    }
    let mut token = String::new();
    std::io::stdin().read_line(&mut token)?;
    let bot = Bot::new(token.trim())?;
    drop(token);
    let mode = std::env::args().nth(1).unwrap_or_default();
    if mode == "--commands" {
        return commands(&bot).await;
    }
    if !mode.starts_with("/test_")
        || mode.len() < 11
        || !mode.bytes().skip(6).all(|b| b.is_ascii_alphanumeric())
    {
        return Err(Error::Invalid("expected /test_ followed by a nonce"));
    }
    if !bot.execute(GetWebhookInfo::default()).await?.url.is_empty() {
        return Err(Error::Invalid("webhook active"));
    }
    // No offset or allowed_updates: do not acknowledge unrelated events or change the subscription.
    let updates = bot.execute(GetUpdates::default().timeout(2)).await?;
    println!("getUpdates OK");
    for u in updates.into_iter().rev() {
        if let Some(m) = u.message
            && m.chat.r#type == "private"
            && m.from
                .as_ref()
                .is_some_and(|user| !user.is_bot && user.id == m.chat.id)
            && m.text.as_deref() == Some(&mode)
        {
            return exchange(&bot, m.chat.id).await;
        }
    }
    println!("No matching request. No message sent.");
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            match e {
                Error::Api { code, .. } => eprintln!("API {code}"),
                Error::Invalid(s) => eprintln!("{s}"),
                Error::Json(e) => eprintln!("JSON at {}:{}", e.line(), e.column()),
                _ => eprintln!("Check failed. Verify the bot state."),
            }
            ExitCode::FAILURE
        }
    }
}
