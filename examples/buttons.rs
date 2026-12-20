//! On a dedicated bot, send /qa_<nonce> in private before running this example.
//! Click the returned button within 30 seconds. No queue offset is advanced.
use std::{io::IsTerminal, process::ExitCode, time::Duration};
use tgbot_rs::{
    Bot, Error,
    methods::*,
    types::{InlineKeyboardButton, InlineKeyboardMarkup, MaybeInaccessibleMessage},
};

async fn run() -> Result<(), Error> {
    let nonce = std::env::args().nth(1).ok_or(Error::Invalid("nonce"))?;
    if !(12..=40).contains(&nonce.len())
        || !nonce.bytes().all(|c| c.is_ascii_alphanumeric())
        || std::io::stdin().is_terminal()
    {
        return Err(Error::Invalid("use a pipe and 12-40 alphanumeric nonce"));
    }
    let mut token = String::new();
    std::io::stdin().read_line(&mut token)?;
    let bot = Bot::new(token.trim())?;
    drop(token);
    if !bot.execute(GetWebhookInfo::default()).await?.url.is_empty() {
        return Err(Error::Invalid("active webhook"));
    }
    let command = format!("/qa_{nonce}");
    let updates = bot.execute(GetUpdates::default().timeout(1)).await?;
    let chat = updates
        .into_iter()
        .rev()
        .filter_map(|u| u.message)
        .find(|m| {
            m.chat.r#type == "private"
                && m.from
                    .as_ref()
                    .is_some_and(|user| !user.is_bot && user.id == m.chat.id)
                && m.text.as_deref() == Some(&command)
        })
        .ok_or(Error::Invalid("missing matching private message"))?
        .chat
        .id;
    let button = InlineKeyboardButton::new("QA".into()).callback_data(nonce.clone());
    let keyboard = InlineKeyboardMarkup::new(vec![vec![button]]);
    let sent = bot
        .execute(
            SendMessage::new(command)
                .chat_id(chat)
                .reply_markup(keyboard),
        )
        .await?;
    println!("Keyboard sent");
    let result=async{
        let end=tokio::time::Instant::now()+Duration::from_secs(30);
        while tokio::time::Instant::now()<end{
            let updates=bot.execute(GetUpdates::default().timeout(1)).await?;
            for q in updates.into_iter().filter_map(|u|u.callback_query){
                if q.from.id==chat && q.data.as_deref()==Some(&nonce)
                    && matches!(q.message,Some(MaybeInaccessibleMessage::Message(m)) if m.chat.id==chat && m.message_id==sent.message_id)
                {
                    let ok=bot.execute(AnswerCallbackQuery::new(q.id).text("Verified")).await?;
                    if ok {println!("Callback acknowledged");return Ok(());}
                    return Err(Error::InvalidResponse);
                }
            }
            tokio::time::sleep(Duration::from_millis(800)).await;
        }
        Err(Error::Invalid("callback timeout"))
    }.await;
    if !bot
        .execute(DeleteMessage::new(chat.into(), sent.message_id))
        .await?
    {
        return Err(Error::InvalidResponse);
    }
    println!("Keyboard removed");
    result
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            match e {
                Error::Api { code, .. } => eprintln!("API {code}"),
                Error::Invalid(msg) => eprintln!("{msg}"),
                _ => eprintln!("Request failed"),
            }
            ExitCode::FAILURE
        }
    }
}
