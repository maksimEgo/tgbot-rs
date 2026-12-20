use std::borrow::Cow;
use tgbot_rs::{
    CallbackQueryRef, ChatJoinRequestRef, MessageRef, UpdateKind, UpdateRef, types::Message,
};

#[test]
fn compact_borrows_text() {
    let json=br#"{"message":{"message_id":1,"date":5,"chat":{"id":7,"type":"private"},"from":{"id":1,"first_name":"Alice","is_bot":false},"text":"hello"},"update_id":15}"#;
    let direct: tgbot_rs::MessageUpdateRef = serde_json::from_slice(json).unwrap();
    assert!(matches!(direct.message.text, Some(Cow::Borrowed("hello"))));
    let update = UpdateRef::parse(json).unwrap();
    assert_eq!(update.update_id, 15);
    assert!(matches!(update.kind, UpdateKind::Message(_)));
    let msg = update.payload::<MessageRef>().unwrap().unwrap();
    assert!(matches!(
        msg.from.unwrap().first_name,
        Cow::Borrowed("Alice")
    ));
    let Cow::Borrowed(text) = msg.text.unwrap() else {
        panic!("unexpected copy")
    };
    assert!(json.as_ptr_range().contains(&text.as_ptr()));
    assert_eq!(text, "hello");
    assert_eq!(update.payload::<Message>().unwrap().unwrap().message_id, 1);
    assert!(size_of::<UpdateRef>() <= 64);
}

#[test]
fn escaped_strings_are_decoded_and_nulls_supported() {
    let raw=br#"{"update_id":42,"mess\u0061ge":{"message_id":1,"date":2,"chat":{"id":3,"type":"private"},"text":"\uD83E\uDD80\nHello","caption":null}}"#;
    let update = UpdateRef::parse(raw).unwrap();
    assert!(matches!(update.kind, UpdateKind::Message(_)));
    let msg = update.payload::<MessageRef>().unwrap().unwrap();
    assert_eq!(msg.text.as_deref(), Some("🦀\nHello"));
    assert!(matches!(msg.text, Some(Cow::Owned(_))));
    assert!(msg.caption.is_none());
}

#[test]
fn callback_and_join() {
    let cb=br#"{"update_id":1,"callback_query":{"id":"x","from":{"id":5,"first_name":"A","is_bot":false},"data":"paid","message":{"date":0}}}"#;
    assert!(
        matches!(tgbot_rs::RoutedUpdate::parse(cb).unwrap().event,tgbot_rs::RoutedEvent::CallbackQuery(x) if x.data.as_deref()==Some("paid"))
    );
    let direct: tgbot_rs::CallbackUpdateRef = serde_json::from_slice(cb).unwrap();
    assert_eq!(direct.callback_query.id, "x");
    assert!(serde_json::from_slice::<tgbot_rs::MessageUpdateRef>(cb).is_err());
    let update = UpdateRef::parse(cb).unwrap();
    let UpdateKind::CallbackQuery(raw) = update.kind else {
        panic!()
    };
    let callback: CallbackQueryRef = serde_json::from_str(raw.get()).unwrap();
    assert!(matches!(callback.data, Some(Cow::Borrowed("paid"))));
    assert_eq!(callback.message.unwrap().get(), r#"{"date":0}"#);
    let join=br#"{"update_id":2,"chat_join_request":{"date":3,"user_chat_id":45,"from":{"id":5,"first_name":"A","is_bot":false},"chat":{"id":-1001111111111,"type":"channel"}}}"#;
    assert!(
        matches!(tgbot_rs::RoutedUpdate::parse(join).unwrap().event,tgbot_rs::RoutedEvent::ChatJoinRequest(x) if x.user_chat_id==45)
    );
    let direct: tgbot_rs::JoinRequestUpdateRef = serde_json::from_slice(join).unwrap();
    assert_eq!(direct.chat_join_request.user_chat_id, 45);
    let update = UpdateRef::parse(join).unwrap();
    assert!(matches!(update.kind, UpdateKind::ChatJoinRequest(_)));
    assert_eq!(
        update
            .payload::<ChatJoinRequestRef>()
            .unwrap()
            .unwrap()
            .chat
            .id,
        -1001111111111
    );
}

#[test]
fn unknown_and_empty() {
    let u = UpdateRef::parse(br#"{"update_id":0,"new_event":{"key":1}}"#).unwrap();
    let UpdateKind::Unknown(name, payload) = u.kind else {
        panic!()
    };
    assert_eq!(name, "new_event");
    assert_eq!(payload.get(), r#"{"key":1}"#);
    assert!(matches!(
        UpdateRef::parse(br#"{"update_id":9,"message":null}"#)
            .unwrap()
            .kind,
        UpdateKind::Empty
    ));
    assert!(matches!(
        UpdateRef::parse(br#"{"meta":{},"update_id":9,"poll":{},"extra":{}}"#)
            .unwrap()
            .kind,
        UpdateKind::Poll(_)
    ));
}

#[test]
fn malformed_or_ambiguous_events() {
    for s in [
        "{}",
        r#"{"update_id":1,"update_id":1}"#,
        r#"{"update_id":3,"message":{},"poll":{}}"#,
        r#"{"update_id":1}{}"#,
    ] {
        assert!(UpdateRef::parse(s.as_bytes()).is_err());
    }
}

#[cfg(feature = "simd")]
#[test]
fn simd_reuse_after_error() {
    let raw=br#"{"update_id":17,"message":{"message_id":1,"date":2,"chat":{"id":-1001111111111,"type":"group"},"text":"\uD83E\uDD80\nHello"}}"#;
    let expected: tgbot_rs::types::Update = serde_json::from_slice(raw).unwrap();
    let mut decoder = tgbot_rs::simd::SimdDecoder::new(1);
    for _ in 0..2 {
        let update = decoder.decode(&mut raw.to_vec()).unwrap();
        assert_eq!(
            serde_json::to_value(update).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
        assert!(decoder.decode(&mut b"{".to_vec()).is_err());
    }
}

#[test]
fn routed_message_and_metadata() {
    use tgbot_rs::{RoutedEvent, RoutedUpdate};
    let body=br#"{"meta":{},"mess\u0061ge":{"message_id":9,"date":2,"chat":{"id":3,"type":"private"},"text":"hello","caption":"a\nb"},"update_id":17,"other":{}}"#;
    let u = RoutedUpdate::parse(body).unwrap();
    assert_eq!(u.update_id, 17);
    let RoutedEvent::Message(m) = u.event else {
        panic!()
    };
    assert!(matches!(m.text, Some(Cow::Borrowed("hello"))));
    assert_eq!(m.caption.as_deref(), Some("a\nb"));
    for bad in [
        r#"{"update_id":1,"message":{}}"#,
        r#"{"update_id":2,"poll":{},"edited_message":{}}"#,
        r#"{"update_id":3,"update_id":4}"#,
        r#"{"message":null}"#,
    ] {
        assert!(RoutedUpdate::parse(bad.as_bytes()).is_err());
    }
}

#[test]
fn routed_fallback() {
    use tgbot_rs::{RoutedEvent, RoutedUpdate};
    for (raw, want) in [
        (r#"{"update_id":1,"poll":{"foo":2}}"#, r#"{"foo":2}"#),
        (r#"{"update_id":2,"new":[1, 2]}"#, "[1, 2]"),
    ] {
        let RoutedEvent::Other(other) = RoutedUpdate::parse(raw.as_bytes()).unwrap().event else {
            panic!()
        };
        assert_eq!(other.payload().unwrap().get(), want);
    }
    assert!(matches!(
        RoutedUpdate::parse(br#"{"update_id":0,"message":null}"#)
            .unwrap()
            .event,
        RoutedEvent::Other(UpdateKind::Empty)
    ));
}
