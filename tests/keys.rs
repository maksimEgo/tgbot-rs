use tgbot_rs::{Error, EventKey, KeyBuffer, KeyEvent};

#[test]
fn selected_fields_and_missing_sender() {
    let message=br#"{"meta":{},"update_id":7,"mess\u0061ge":{"text":"\uD83E\uDD80","chat":{"id":-1001111111111}}}"#;
    assert_eq!(
        EventKey::parse(message).unwrap(),
        EventKey {
            update_id: 7,
            event: KeyEvent::Message {
                chat_id: -1001111111111,
                user_id: None
            }
        }
    );
    let mut b = KeyBuffer::default();
    let keys = b
        .decode(
            br#"{"result":[
        {"update_id":1,"message":{"chat":{"id":42},"from":{"id":12}}},
        {"update_id":2,"callback_query":{"from":{"id":10},"message":{"chat":{"id":-123}}}},
        {"update_id":3,"callback_query":{"from":{"id":9},"inline_message_id":"abc"}},
        {"update_id":4,"chat_join_request":{"from":{"id":6},"chat":{"id":-100}}}
    ],"meta":1,"ok":true}"#,
        )
        .unwrap();
    assert_eq!(
        keys[0].event,
        KeyEvent::Message {
            user_id: Some(12),
            chat_id: 42
        }
    );
    assert_eq!(
        keys[1].event,
        KeyEvent::CallbackQuery {
            user_id: 10,
            chat_id: Some(-123)
        }
    );
    assert_eq!(
        keys[2].event,
        KeyEvent::CallbackQuery {
            user_id: 9,
            chat_id: None
        }
    );
    assert_eq!(
        keys[3].event,
        KeyEvent::ChatJoinRequest {
            user_id: 6,
            chat_id: -100
        }
    );
}

#[test]
fn preserve_routing_rules() {
    let mut b = KeyBuffer::default();
    let keys=b.decode(br#"{"ok":true,"result":[{"update_id":5,"future":{}},{"update_id":6,"poll":{},"meta":{}},{"update_id":7,"message":null}]}"#).unwrap();
    assert_eq!(keys[0].event, KeyEvent::Unknown);
    assert_eq!(keys[1].event, KeyEvent::Other);
    assert_eq!(keys[2].event, KeyEvent::Empty);
    for bad in [
        r#"{"update_id":5,"message":{"chat":{}}}"#,
        r#"{"update_id":6,"poll":{},"message":{"chat":{"id":2}}}"#,
        r#"{"update_id":7,"update_id":8}"#,
        r#"{"chat_join_request":{}}"#,
    ] {
        assert!(EventKey::parse(bad.as_bytes()).is_err());
    }
}

#[test]
fn reuse_after_partial_failure_and_overflow() {
    let mut b = KeyBuffer::default();
    let page = |n| {
        format!(
            r#"{{"ok":true,"result":[{}]}}"#,
            (0..n)
                .map(|id| format!(r#"{{"update_id":{id}}}"#))
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    let old = b.decode(page(100).as_bytes()).unwrap();
    assert_eq!(old[99].update_id, 99);
    let allocation = old.as_ptr();
    assert!(b.decode(page(101).as_bytes()).is_err());
    for bad in [
        r#"{"ok":true,"result":[{"update_id":1},{}]}"#,
        r#"{"result":[]}"#,
        r#"{"ok":true,"result":[],"result":[]}"#,
        r#"{"ok":true,"ok":false,"result":[]}"#,
        r#"{"ok":true,"result":[]}{}"#,
        r#"{"ok":true}"#,
    ] {
        assert!(b.decode(bad.as_bytes()).is_err());
    }
    assert!(b.decode(page(0).as_bytes()).unwrap().is_empty());
    let next = b.decode(page(100).as_bytes()).unwrap();
    assert_eq!(allocation, next.as_ptr());
    assert_eq!(next.len(), 100);
}

#[test]
fn telegram_error_is_preserved() {
    let mut b = KeyBuffer::default();
    assert!(matches!(
        b.decode(br#"{"ok":false,"error_code":429,"parameters":{"retry_after":5}}"#),
        Err(Error::Api {
            code: 429,
            retry_after: Some(5),
            ..
        })
    ));
}

#[test]
fn error_with_null_result() {
    let mut buffer = KeyBuffer::default();
    assert!(matches!(
        buffer.decode(br#"{"result":null,"ok":false,"error_code":400}"#),
        Err(Error::Api { code: 400, .. })
    ));
}
