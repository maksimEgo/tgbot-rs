use serde_json::{from_value, json, to_value};
use tgbot_rs::{methods::*, types::*};

#[test]
fn member_discriminator() {
    let data =
        json!({"status":"kicked","user":{"id":43,"first_name":"A","is_bot":false},"until_date":0});
    let member: ChatMember = from_value(data.clone()).unwrap();
    assert!(matches!(member, ChatMember::ChatMemberBanned(_)));
    assert_eq!(to_value(member).unwrap(), data);
}

#[test]
fn rich_text() {
    let data = json!(["plain",{"type":"bold","text":{"type":"italic","text":"hi"}}]);
    let text: RichText = from_value(data.clone()).unwrap();
    assert_eq!(to_value(text).unwrap(), data);
}

#[test]
fn inaccessible() {
    let data = json!({"date":0,"chat":{"id":123,"type":"private"},"message_id":1});
    let value: MaybeInaccessibleMessage = from_value(data.clone()).unwrap();
    assert!(matches!(value, MaybeInaccessibleMessage::Inaccessible(_)));
    assert_eq!(to_value(value).unwrap(), data);
}

#[test]
fn inline_buttons() {
    let markup = InlineKeyboardMarkup {
        inline_keyboard: vec![],
        force_reply: None,
    };
    let request = SendMessage::new("hello".into())
        .chat_id("@name")
        .reply_markup(markup)
        .disable_notification(true);
    assert_eq!(
        to_value(request).unwrap(),
        json!({"chat_id":"@name","text":"hello","reply_markup":{"inline_keyboard":[]},"disable_notification":true})
    );
}

#[test]
fn album_tag() {
    let data = json!({"type":"photo","media":"attach://one"});
    let photo: AlbumMedia = from_value(data.clone()).unwrap();
    assert_eq!(to_value(photo).unwrap(), data);
}

#[test]
fn inline_cached_result() {
    let data = json!({"type":"photo","id":"123","photo_file_id":"abc"});
    let result: InlineQueryResult = from_value(data.clone()).unwrap();
    assert!(matches!(
        result,
        InlineQueryResult::InlineQueryResultCachedPhoto(_)
    ));
    assert_eq!(to_value(result).unwrap(), data);
}

#[test]
fn update_memory_budget() {
    assert!(size_of::<Update>() <= 512);
    assert!(size_of::<Message>() <= 2048);
}

#[test]
fn validate_targets() {
    use tgbot_rs::Request;
    let req = SendMessage::new("test".into());
    assert!(req.validate().is_err());
    assert!(
        req.ephemeral_message_parameters(EphemeralMessageParameters {
            callback_query_id: Some("1".into()),
            ..Default::default()
        })
        .validate()
        .is_ok()
    );
    assert!(
        EditMessageText::default()
            .text("test")
            .chat_id(42_i64)
            .validate()
            .is_err()
    );
    assert!(
        EditMessageText::default()
            .text("test")
            .inline_message_id("ref")
            .validate()
            .is_ok()
    );
}

#[test]
fn validate_invites_and_polling() {
    use tgbot_rs::Request;
    assert!(
        CreateChatInviteLink::new(42.into())
            .creates_join_request(true)
            .member_limit(1)
            .validate()
            .is_err()
    );
    assert!(GetUpdates::default().limit(101).validate().is_err());
    assert!(
        SetWebhook::new("https://example.org".into())
            .secret_token("bad token")
            .validate()
            .is_err()
    );
    assert!(SendMediaGroup::new(42.into(), vec![]).validate().is_err());
}

#[test]
fn unknown_discriminators_keep_typed_pages_readable() {
    let mut page: Vec<Update> = serde_json::from_value(json!([
        {"update_id":1,"message":{"message_id":2,"date":3,"chat":{"id":4,"type":"private"},
          "forward_origin":{"type":"future","payload":{"new":true}}}},
        {"update_id":2}
    ]))
    .unwrap();
    assert_eq!(page.pop().unwrap().update_id, 2);
    assert!(matches!(
        page.pop().unwrap().message.unwrap().forward_origin,
        Some(MessageOrigin::Unknown)
    ));
    let member: ChatMember = from_value(json!({"status":"future"})).unwrap();
    assert!(matches!(member, ChatMember::Unknown));
    assert!(to_value(member).is_err());
    assert!(from_value::<ChatMember>(json!({"status":"kicked"})).is_err());
}

#[test]
fn updates_can_be_cloned_and_logged() {
    let update: tgbot_rs::types::Update = serde_json::from_str(
        r#"{"update_id":5,"message":{"message_id":1,"date":1,"chat":{"id":2,"type":"private"},"text":"hi"}}"#,
    )
    .unwrap();
    let copy = update.clone();
    assert_eq!(copy.message.as_ref().unwrap().text.as_deref(), Some("hi"));
    assert_eq!(format!("{update:?}"), format!("{copy:?}"));
}

#[test]
fn debug_hides_credentials() {
    use tgbot_rs::methods::SetWebhook;
    let request = SetWebhook::new("https://example.com".into()).secret_token("hunter2".to_owned());
    let text = format!("{request:?}");
    assert!(text.contains("example.com") && text.contains("[redacted]"));
    assert!(!text.contains("hunter2"));
}
