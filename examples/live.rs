//! Explicitly invoked read-only checks against Telegram. Read the token from a pipe.
use std::{io::IsTerminal, process::ExitCode, time::Instant};
use tgbot_rs::{Bot, Error, Request, methods::*};

fn report<T>(name: &str, result: Result<T, Error>, start: Instant) -> Result<T, ()> {
    match result {
        Ok(v) => {
            println!("{name} OK ({} ms)", start.elapsed().as_millis());
            Ok(v)
        }
        Err(e) => {
            // Avoid logging arbitrary server responses and request URLs.
            let reason = match e {
                Error::Api { code, .. } => format!("API {code}"),
                Error::Http(status) => format!("HTTP {status}"),
                Error::Json(e) => format!("JSON {:?} at {}:{}", e.classify(), e.line(), e.column()),
                Error::Transport(e) if e.is_timeout() => "timeout".into(),
                Error::Transport(e) if e.is_connect() => "connection/TLS".into(),
                _ => "request failed".into(),
            };
            eprintln!("{name} FAILED ({reason})");
            Err(())
        }
    }
}

async fn check<R: Request>(bot: &Bot, req: R) -> Result<R::Output, ()> {
    let start = Instant::now();
    report(R::NAME, bot.execute(req).await, start)
}

async fn run() -> Result<(), ()> {
    if std::io::stdin().is_terminal() {
        eprintln!("Use ./tools/live for hidden input");
        return Err(());
    }
    let mut token = String::new();
    std::io::stdin().read_line(&mut token).map_err(|_| ())?;
    let client = tgbot_rs::Client::new().map_err(|_| eprintln!("Cannot initialize client"))?;
    #[cfg(feature = "hyper")]
    let client = client
        .with_hyper()
        .map_err(|_| eprintln!("Cannot initialize Hyper"))?;
    let bot = client
        .bot(token.trim())
        .map_err(|_| eprintln!("Cannot initialize bot"))?;
    let me = check(&bot, GetMe::default()).await?;
    if !me.is_bot || token.split(':').next() != Some(&me.id.to_string()) {
        eprintln!("Unexpected bot identity");
        return Err(());
    }
    drop(token);
    let mut failed = false;
    macro_rules! probe {
        ($ty:ty) => {
            failed |= check(&bot, <$ty>::default()).await.is_err()
        };
    }
    probe!(GetWebhookInfo);
    probe!(GetMyName);
    let start = Instant::now();
    let response = bot
        .multipart(GetMyName::default().language_code("en"), [])
        .await;
    failed |= report("getMyName multipart", response, start).is_err();
    probe!(GetMyDescription);
    probe!(GetMyShortDescription);
    probe!(GetMyCommands);
    probe!(GetChatMenuButton);
    probe!(GetMyDefaultAdministratorRights);
    probe!(GetChatShareThemeBackdrops);
    probe!(GetAvailableGifts);
    let stickers = check(&bot, GetForumTopicIconStickers::default()).await?;
    let icon = stickers
        .into_iter()
        .next()
        .ok_or_else(|| eprintln!("Missing sample sticker"))?;
    let file = check(&bot, GetFile::new(icon.file_id)).await?;

    let start = Instant::now();
    let size = report(
        "download",
        bot.download_file(&file, &mut tokio::io::sink(), 4 * 1024 * 1024)
            .await,
        start,
    )?;
    if size == 0 || file.file_unique_id != icon.file_unique_id {
        eprintln!("File identity or length mismatch");
        return Err(());
    }
    if failed { Err(()) } else { Ok(()) }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    if run().await.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
