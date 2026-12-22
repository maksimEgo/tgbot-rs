use tgbot_rs::{
    Bot, Error,
    methods::{GetChatMember, SendMessage},
    router::{Context, Router},
    types::{ChatMember, InlineKeyboardButton, InlineKeyboardMarkup},
};

async fn start(ctx: Context) -> Result<(), Error> {
    let chat = ctx.chat_id().ok_or(Error::Invalid("missing chat"))?;
    let check =
        InlineKeyboardButton::new("Проверить подписку".into()).callback_data("check".to_owned());
    let keyboard = InlineKeyboardMarkup::new(vec![vec![check]]);
    ctx.bot
        .execute(
            SendMessage::new("Нажмите кнопку, чтобы проверить подписку на канал.".into())
                .chat_id(chat)
                .reply_markup(keyboard),
        )
        .await?;
    Ok(())
}

async fn check(ctx: Context, channel: i64) -> Result<(), Error> {
    let user = ctx.user_id().ok_or(Error::Invalid("missing sender"))?;
    let result = ctx
        .bot
        .execute(GetChatMember::new(channel.into(), user))
        .await;
    let subscribed = match result {
        Ok(
            ChatMember::ChatMemberOwner(_)
            | ChatMember::ChatMemberAdministrator(_)
            | ChatMember::ChatMemberMember(_),
        ) => true,
        Ok(ChatMember::ChatMemberRestricted(member)) => member.is_member,
        Ok(ChatMember::ChatMemberLeft(_) | ChatMember::ChatMemberBanned(_)) => false,
        Ok(ChatMember::Unknown) | Err(_) => {
            ctx.answer_callback(Some("Не удалось проверить подписку. Попробуйте позже."))
                .await?;
            return Ok(());
        }
    };
    let text = if subscribed {
        "Подписка подтверждена."
    } else {
        "Подписка не найдена."
    };
    ctx.answer_callback(Some(text)).await?;
    Ok(())
}

pub fn subscription(bot: Bot, channel: i64) -> Router {
    bot.router()
        .on_error(|id, err| async move {
            eprintln!("Не удалось ответить на обновление {id}: {err}");
            Ok(())
        })
        .filter(|ctx| ctx.user().is_some_and(|u| !u.is_bot) && ctx.user_id() == ctx.chat_id())
        .on_command("start", start)
        .on_callback_data("check", move |ctx| check(ctx, channel))
        .on_callback(|ctx| async move {
            ctx.answer_callback(Some("Кнопка устарела. Отправьте /start."))
                .await?;
            Ok(())
        })
}
