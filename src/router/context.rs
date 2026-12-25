use crate::storage::{DialogKey, DialogStore};
use crate::{
    Bot, Error, MaybeInaccessibleMessage, MessageOrTrue,
    methods::{
        AnswerCallbackQuery, AnswerInlineQuery, AnswerPreCheckoutQuery, EditMessageText,
        SendMessage,
    },
    types::{InlineQueryResult, Message, Update, User},
};

/// The current bot and complete typed update. Capture application state in handlers.
pub struct Context {
    pub bot: Bot,
    pub update: Update,
    pub(super) username: Option<std::sync::Arc<str>>,
    pub(super) dialog: Option<Dialog>,
}

/// Conversation loaded before routing. Handlers of one chat never overlap.
pub(super) struct Dialog {
    pub store: std::sync::Arc<dyn DialogStore>,
    pub key: DialogKey,
    pub state: std::sync::Mutex<Option<String>>,
}

/// Parsed from a new text message, borrowing its contents.
#[derive(Debug, PartialEq, Eq)]
pub struct Command<'a> {
    pub name: &'a str,
    pub args: &'a str,
}

fn message(u: &Update) -> Option<&Message> {
    u.message
        .as_deref()
        .or(u.edited_message.as_deref())
        .or(u.channel_post.as_deref())
        .or(u.edited_channel_post.as_deref())
        .or(u.business_message.as_deref())
        .or(u.edited_business_message.as_deref())
        .or(u.guest_message.as_deref())
}

pub(super) fn chat_id(u: &Update) -> Option<i64> {
    if let Some(m) = message(u) {
        return Some(m.chat.id);
    }
    if let Some(q) = &u.callback_query {
        return q.message.as_ref().map(|m| match m {
            MaybeInaccessibleMessage::Message(m) => m.chat.id,
            MaybeInaccessibleMessage::Inaccessible(m) => m.chat.id,
        });
    }
    if let Some(q) = &u.widget_query {
        return q.chat.as_ref().map(|c| c.id);
    }
    if let Some(b) = &u.business_connection {
        return Some(b.user_chat_id);
    }
    macro_rules! chat {($($field:ident),*)=>{$(
        if let Some(v)=&u.$field{return Some(v.chat.id);}
    )*}}
    chat!(
        chat_join_request,
        chat_member,
        my_chat_member,
        deleted_business_messages,
        message_reaction,
        message_reaction_count,
        chat_boost,
        removed_chat_boost,
        stopped_message_generation
    );
    None
}

pub(super) fn user(u: &Update) -> Option<&User> {
    if let Some(m) = message(u) {
        return m.from.as_ref();
    }
    macro_rules! sender {($($field:ident),*)=>{$(
        if let Some(v)=&u.$field{return Some(&v.from);}
    )*}}
    sender!(
        callback_query,
        chat_join_request,
        chat_member,
        my_chat_member,
        inline_query,
        chosen_inline_result,
        widget_query,
        shared_widget_query,
        shipping_query,
        pre_checkout_query,
        purchased_paid_media
    );
    if let Some(r) = &u.message_reaction {
        return r.user.as_ref();
    }
    if let Some(a) = &u.poll_answer {
        return a.user.as_ref();
    }
    if let Some(b) = &u.business_connection {
        return Some(&b.user);
    }
    if let Some(m) = &u.managed_bot {
        return Some(&m.user);
    }
    u.subscription.as_ref().map(|s| &s.user)
}

/// When Telegram recorded the event. Edits use the edit time.
#[cfg(feature = "multibot")]
pub(crate) fn sent_at(u: &Update) -> Option<i64> {
    if let Some(m) = message(u) {
        return Some(m.edit_date.unwrap_or(m.date));
    }
    None.or(u.chat_join_request.as_ref().map(|v| v.date))
        .or(u.chat_member.as_ref().map(|v| v.date))
        .or(u.my_chat_member.as_ref().map(|v| v.date))
        .or(u.message_reaction.as_ref().map(|v| v.date))
}

impl Context {
    /// The event's chat, including the origin of an attached callback.
    pub fn chat_id(&self) -> Option<i64> {
        chat_id(&self.update)
    }
    /// Actor or sender when available.
    pub fn user(&self) -> Option<&User> {
        user(&self.update)
    }
    pub fn user_id(&self) -> Option<i64> {
        self.user().map(|u| u.id)
    }
    /// Text of an ordinary new message. Edits and channel posts are separate events.
    pub fn text(&self) -> Option<&str> {
        self.update.message.as_ref()?.text.as_deref()
    }
    pub fn callback_data(&self) -> Option<&str> {
        self.update.callback_query.as_ref()?.data.as_deref()
    }
    /// Accept bare commands and commands explicitly addressed to the configured username.
    pub fn command(&self) -> Option<Command<'_>> {
        let body = self.text()?.strip_prefix('/')?;
        let (head, args) = body.split_once(char::is_whitespace).unwrap_or((body, ""));
        let name = if let Some((name, target)) = head.split_once('@') {
            if target.is_empty() || !target.eq_ignore_ascii_case(self.username.as_deref()?) {
                return None;
            }
            name
        } else {
            head
        };
        if name.is_empty()
            || name.len() > 32
            || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return None;
        }
        Some(Command {
            name,
            args: args.trim_start(),
        })
    }
    /// Current conversation state, or None before the first `set_state`. Fails if the
    /// saved value belongs to another type or an incompatible version.
    pub fn state<S: serde::de::DeserializeOwned>(&self) -> Result<Option<S>, Error> {
        let Some(dialog) = &self.dialog else {
            return Ok(None);
        };
        let state = dialog.state.lock().unwrap();
        Ok(state.as_deref().map(serde_json::from_str).transpose()?)
    }
    /// Save the next conversation step. Requires `Router::dialogs` and an event with
    /// both a chat and a user. Saved at once, even if the handler fails later.
    pub async fn set_state<S: serde::Serialize>(&self, state: &S) -> Result<(), Error> {
        let dialog = self.dialog()?;
        let state = serde_json::to_string(state)?;
        dialog.store.save(dialog.key, state.clone()).await?;
        *dialog.state.lock().unwrap() = Some(state);
        Ok(())
    }
    /// Finish the conversation.
    pub async fn clear_state(&self) -> Result<(), Error> {
        let dialog = self.dialog()?;
        dialog.store.remove(dialog.key).await?;
        *dialog.state.lock().unwrap() = None;
        Ok(())
    }
    fn dialog(&self) -> Result<&Dialog, Error> {
        self.dialog
            .as_ref()
            .ok_or(Error::Invalid("no dialog store, chat or user"))
    }
    /// Preserve the source message's topic and business connection when available.
    pub async fn reply(&self, text: impl Into<String>) -> Result<Message, Error> {
        self.bot.execute(self.reply_request(text)?).await
    }
    /// The request behind `reply`, for adding a keyboard or parse mode before sending.
    pub fn reply_request(&self, text: impl Into<String>) -> Result<SendMessage, Error> {
        let chat = self.chat_id().ok_or(Error::Invalid("event has no chat"))?;
        let mut req = SendMessage::new(text.into()).chat_id(chat);
        let source = message(&self.update).or_else(|| {
            match self.update.callback_query.as_ref()?.message.as_ref()? {
                MaybeInaccessibleMessage::Message(m) => Some(m.as_ref()),
                MaybeInaccessibleMessage::Inaccessible(_) => None,
            }
        });
        if let Some(m) = source {
            req.message_thread_id = m.message_thread_id;
            req.business_connection_id
                .clone_from(&m.business_connection_id);
            req.direct_messages_topic_id = m.direct_messages_topic.as_ref().map(|t| t.topic_id);
        }
        Ok(req)
    }
    /// Replace the text of the message that carries the pressed button. Its keyboard is
    /// removed. Use `edit_request` to keep or change it.
    pub async fn edit_text(&self, text: impl Into<String>) -> Result<MessageOrTrue, Error> {
        self.bot.execute(self.edit_request(text)?).await
    }
    /// The request behind `edit_text`. Supports inline and business messages.
    pub fn edit_request(&self, text: impl Into<String>) -> Result<EditMessageText, Error> {
        let query = self
            .update
            .callback_query
            .as_ref()
            .ok_or(Error::Invalid("not a callback query"))?;
        let mut req = EditMessageText::default().text(text);
        match &query.message {
            Some(MaybeInaccessibleMessage::Message(m)) => {
                req.chat_id = Some(m.chat.id.into());
                req.message_id = Some(m.message_id);
                req.business_connection_id
                    .clone_from(&m.business_connection_id);
            }
            Some(MaybeInaccessibleMessage::Inaccessible(m)) => {
                req.chat_id = Some(m.chat.id.into());
                req.message_id = Some(m.message_id);
            }
            None => req.inline_message_id.clone_from(&query.inline_message_id),
        }
        Ok(req)
    }
    /// Answer an inline query with Telegram's default caching.
    pub async fn answer_inline(&self, results: Vec<InlineQueryResult>) -> Result<bool, Error> {
        let query = self
            .update
            .inline_query
            .as_ref()
            .ok_or(Error::Invalid("not an inline query"))?;
        self.bot
            .execute(AnswerInlineQuery::new(query.id.clone(), results))
            .await
    }
    /// Approve a payment, or reject it with a reason shown to the user.
    /// Telegram requires an answer within 10 seconds.
    pub async fn answer_pre_checkout(&self, decision: Result<(), &str>) -> Result<bool, Error> {
        let query = self
            .update
            .pre_checkout_query
            .as_ref()
            .ok_or(Error::Invalid("not a pre-checkout query"))?;
        let mut req = AnswerPreCheckoutQuery::new(query.id.clone(), decision.is_ok());
        req.error_message = decision.err().map(str::to_owned);
        self.bot.execute(req).await
    }
    /// Acknowledge a callback explicitly, optionally displaying a notification.
    pub async fn answer_callback(&self, text: Option<&str>) -> Result<bool, Error> {
        let q = self
            .update
            .callback_query
            .as_ref()
            .ok_or(Error::Invalid("not a callback query"))?;
        let mut req = AnswerCallbackQuery::new(q.id.clone());
        req.text = text.map(str::to_owned);
        self.bot.execute(req).await
    }
}
