//! Local control console for a fleet of subscription bots. Tokens stay in environment
//! variables TG_BOT_<alias>. To drain all workers, send quit or close stdin.
#[path = "subscription/handlers.rs"]
mod handlers;

use std::io;
use tgbot_rs::{
    Client,
    methods::GetUpdates,
    multibot::{Config, MultiBotManager},
};

async fn command(m: &mut MultiBotManager, line: &str) -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = line.split_whitespace().collect();
    match args.as_slice() {
        ["add", alias, channel]
            if alias
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_') =>
        {
            let channel = channel.parse::<i64>()?;
            let token = std::env::var(format!("TG_BOT_{alias}"))
                .map_err(|_| "Переменная с токеном не задана")?;
            let config = GetUpdates::default()
                .allowed_updates(vec!["message".into(), "callback_query".into()]);
            let id = m.add_with(&token, config, |bot| handlers::subscription(bot, channel))?;
            println!("Бот {id} зарегистрирован. Состояние подключения покажет list.");
        }
        ["list"] => {
            for s in m.statuses() {
                println!("{s:?}");
            }
        }
        ["stop", id] => println!("{:?}", m.stop(id.parse()?).await?),
        ["restart", id] => m.restart(id.parse()?).await?,
        ["remove", id] => println!("{:?}", m.remove(id.parse()?).await?),
        [] => {}
        _ => {
            return Err(
                "Доступны add NAME CHANNEL_ID, list, stop ID, restart ID, remove ID, quit".into(),
            );
        }
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut m = MultiBotManager::new(Client::new()?, Config::default())?;
    if let Some(dir) = std::env::var_os("TG_OFFSET_DIR") {
        m.set_offset_store(std::sync::Arc::new(tgbot_rs::multibot::FileOffsets::new(
            dir,
        )))?;
    }
    loop {
        let input = tokio::task::spawn_blocking(|| {
            let mut line = String::new();
            io::stdin().read_line(&mut line).map(|n| (n, line))
        })
        .await?;
        let (n, line) = match input {
            Ok(data) => data,
            Err(e) => {
                eprintln!("{e}");
                break;
            }
        };
        if n == 0 || line.trim() == "quit" {
            break;
        }
        if let Err(err) = command(&mut m, &line).await {
            eprintln!("{err}");
        }
    }
    for status in m.shutdown().await {
        println!("{status:?}");
    }
    Ok(())
}
