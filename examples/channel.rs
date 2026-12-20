//! Explicit opt-in tests for an empty, disposable private channel with the expected name.
//! Never run against a channel with members. A failed test may leave test messages.
use std::{io::IsTerminal, process::ExitCode};
use tgbot_rs::{Bot, Error, InputFile, Request, Upload, methods::*, types::InputPollOption};

async fn api<R: Request>(bot: &Bot, request: R) -> Result<R::Output, Error> {
    let result = bot.execute(request).await;
    println!(
        "{} {}",
        R::NAME,
        if result.is_ok() { "OK" } else { "FAILED" }
    );
    result
}
async fn run() -> Result<(), Error> {
    if std::io::stdin().is_terminal() {
        return Err(Error::Invalid("pipe required"));
    }
    let chat: i64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or(Error::Invalid("chat id"))?;
    let mut token = String::new();
    std::io::stdin().read_line(&mut token)?;
    let bot = Bot::new(token.trim())?;
    drop(token);
    let me = bot.get_me().await?;
    let info = api(&bot, GetChat::new(chat.into())).await?;
    let count = api(&bot, GetChatMemberCount::new(chat.into())).await?;
    if info.id != chat
        || info.r#type != "channel"
        || info.title.as_deref() != Some("tgbot-rs QA temporary")
        || info.username.is_some()
        || count > 2
    {
        return Err(Error::Invalid("expected dedicated private test channel"));
    }
    api(&bot, GetChatAdministrators::new(chat.into())).await?;
    api(&bot, GetChatMember::new(chat.into(), me.id)).await?;
    let link = api(
        &bot,
        CreateChatInviteLink::new(chat.into())
            .name("QA")
            .member_limit(1),
    )
    .await?;
    let edit = api(
        &bot,
        EditChatInviteLink::new(chat.into(), link.invite_link.clone())
            .name("QA-check")
            .member_limit(2),
    )
    .await;
    let revoked = api(
        &bot,
        RevokeChatInviteLink::new(chat.into(), link.invite_link),
    )
    .await?;
    if !revoked.is_revoked || edit?.member_limit != Some(2) {
        return Err(Error::InvalidResponse);
    }
    let join = api(
        &bot,
        CreateChatInviteLink::new(chat.into()).creates_join_request(true),
    )
    .await?;
    let revoked = api(
        &bot,
        RevokeChatInviteLink::new(chat.into(), join.invite_link),
    )
    .await?;
    if !join.creates_join_request || !revoked.is_revoked {
        return Err(Error::InvalidResponse);
    }
    let message = api(
        &bot,
        SendMessage::new("Test post".into())
            .chat_id(chat)
            .disable_notification(true),
    )
    .await?;
    let id = message.message_id;
    api(
        &bot,
        PinChatMessage::new(chat.into(), id).disable_notification(true),
    )
    .await?;
    api(&bot, UnpinChatMessage::new(chat.into()).message_id(id)).await?;
    let data = b"tgbot-rs file round trip\n".to_vec();
    let upload = Upload::reader(
        "doc",
        "test.txt",
        std::io::Cursor::new(data.clone()),
        Some(data.len() as u64),
    );
    let doc = bot
        .multipart(
            SendDocument::new(InputFile::attach("doc")).chat_id(chat),
            [upload],
        )
        .await?;
    let file = api(
        &bot,
        GetFile::new(doc.document.ok_or(Error::InvalidResponse)?.file_id),
    )
    .await?;
    let mut output = Vec::new();
    bot.download_file(&file, &mut output, 1024).await?;
    if output != data {
        return Err(Error::InvalidResponse);
    }
    println!("sendDocument and byte comparison OK");
    let options = ["A", "B"].map(|s| InputPollOption::new(s.into())).into();
    let poll = api(&bot, SendPoll::new(chat.into(), "QA?".into(), options)).await?;
    let stopped = api(&bot, StopPoll::new(chat.into(), poll.message_id)).await?;
    if !stopped.is_closed {
        return Err(Error::InvalidResponse);
    }
    if !api(
        &bot,
        DeleteMessages::new(chat.into(), vec![id, doc.message_id, poll.message_id]),
    )
    .await?
    {
        return Err(Error::InvalidResponse);
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            match error {
                Error::Api { code, .. } => eprintln!("API {code}"),
                Error::Invalid(s) => eprintln!("{s}"),
                Error::Json(e) => eprintln!("JSON {e}"),
                _ => eprintln!("Check failed"),
            }
            ExitCode::FAILURE
        }
    }
}
