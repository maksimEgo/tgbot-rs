use bytes::Bytes;
pub fn page(start: usize) -> Bytes {
    let events=(start..start+100).map(|id|{
 let event=match id%4{
 0=>r#""callback_query":{"id":"x","from":{"id":5,"first_name":"A","is_bot":false},"data":"paid","chat_instance":"1"}"#,
 1=>r#""chat_join_request":{"date":3,"user_chat_id":45,"from":{"id":5,"first_name":"A","is_bot":false},"chat":{"id":-1001111111111,"type":"channel"}}"#,
 _=>r#""message":{"message_id":1,"date":2,"chat":{"id":3,"type":"private"},"from":{"id":5,"first_name":"A","is_bot":false},"text":"hello"}"#,
 };
 format!(r#"{{"update_id":{id},{event}}}"#)
 }).collect::<Vec<_>>().join(",");
    format!(r#"{{"ok":true,"result":[{events}]}}"#).into()
}
