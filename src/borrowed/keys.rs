//! Identifier-only projection for indexing and deduplication.
use super::{EventVisitor, Route, UpdateRef};
use crate::{Error, UpdateKind};
use serde::{
    Deserialize, Deserializer,
    de::{DeserializeSeed, Error as _, IgnoredAny, MapAccess, SeqAccess, Visitor},
};
use smallvec::SmallVec;
use std::{borrow::Cow, fmt, marker::PhantomData};

/// Minimal, owned event. Other variants intentionally omit their payload.
/// Use RoutedUpdate or UpdateRef when the handler needs additional fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventKey {
    pub update_id: i64,
    pub event: KeyEvent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyEvent {
    Message { chat_id: i64, user_id: Option<i64> },
    CallbackQuery { user_id: i64, chat_id: Option<i64> },
    ChatJoinRequest { user_id: i64, chat_id: i64 },
    Other,
    Unknown,
    Empty,
}

#[derive(Deserialize)]
struct Id {
    id: i64,
}
#[derive(Deserialize)]
struct Message {
    chat: Id,
    from: Option<Id>,
}
#[derive(Deserialize)]
struct Origin {
    chat: Id,
}
#[derive(Deserialize)]
struct Callback {
    from: Id,
    message: Option<Origin>,
}
#[derive(Deserialize)]
struct Join {
    from: Id,
    chat: Id,
}

impl<'de> Route<'de> for EventKey {
    type Event = KeyEvent;
    fn read<M: MapAccess<'de>>(
        key: Cow<'de, str>,
        map: &mut M,
    ) -> Result<Option<KeyEvent>, M::Error> {
        Ok(match key.as_ref() {
            "message" => map
                .next_value::<Option<Message>>()?
                .map(|m| KeyEvent::Message {
                    chat_id: m.chat.id,
                    user_id: m.from.map(|u| u.id),
                }),
            "callback_query" => {
                map.next_value::<Option<Callback>>()?
                    .map(|q| KeyEvent::CallbackQuery {
                        user_id: q.from.id,
                        chat_id: q.message.map(|m| m.chat.id),
                    })
            }
            "chat_join_request" => {
                map.next_value::<Option<Join>>()?
                    .map(|j| KeyEvent::ChatJoinRequest {
                        user_id: j.from.id,
                        chat_id: j.chat.id,
                    })
            }
            _ => UpdateRef::read(key, map)?.map(|kind| match kind {
                UpdateKind::Unknown(..) => KeyEvent::Unknown,
                _ => KeyEvent::Other,
            }),
        })
    }
    fn unknown(event: &KeyEvent) -> bool {
        matches!(event, KeyEvent::Unknown)
    }
    fn finish(update_id: i64, event: Option<KeyEvent>) -> Self {
        Self {
            update_id,
            event: event.unwrap_or(KeyEvent::Empty),
        }
    }
}

impl<'de> Deserialize<'de> for EventKey {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_map(EventVisitor::<Self>(PhantomData))
    }
}

impl EventKey {
    /// Validate the selected IDs of one webhook update. Other fields are skipped.
    pub fn parse(bytes: &[u8]) -> serde_json::Result<Self> {
        serde_json::from_slice(bytes)
    }
}

/// Reusable scratch space for a getUpdates response. The first four keys are inline.
/// The returned slice is valid until the next mutable access to this buffer.
#[derive(Default)]
pub struct KeyBuffer {
    keys: SmallVec<[EventKey; 4]>,
}

impl KeyBuffer {
    /// Decode a JSON response envelope with up to 100 updates.
    pub fn decode(&mut self, bytes: &[u8]) -> Result<&[EventKey], Error> {
        self.decode_response(reqwest::StatusCode::OK, bytes)
    }

    pub(crate) fn decode_response(
        &mut self,
        status: reqwest::StatusCode,
        bytes: &[u8],
    ) -> Result<&[EventKey], Error> {
        self.keys.clear();
        if status.is_success() {
            let mut de = serde_json::Deserializer::from_slice(bytes);
            match (&mut de).deserialize_map(Page(self)) {
                Ok(true) => {
                    de.end()?;
                    return Ok(&self.keys);
                }
                Ok(false) => {}
                Err(error) => {
                    // An API error can have a null result instead of an array.
                    if let Err(api @ Error::Api { .. }) = crate::decode::<IgnoredAny>(status, bytes)
                    {
                        return Err(api);
                    }
                    return Err(error.into());
                }
            }
        }
        // Keep all error details and status handling on the common cold path.
        crate::decode::<IgnoredAny>(status, bytes)?;
        Err(Error::InvalidResponse)
    }
}

#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "snake_case")]
enum Field {
    Ok,
    Result,
    #[serde(other)]
    Other,
}
struct Page<'a>(&'a mut KeyBuffer);
impl<'de> Visitor<'de> for Page<'_> {
    type Value = bool;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("getUpdates response")
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<bool, M::Error> {
        let mut ok = None;
        let mut seen = false;
        while let Some(field) = map.next_key::<Field>()? {
            match field {
                Field::Ok => {
                    if ok.is_some() {
                        return Err(M::Error::duplicate_field("ok"));
                    }
                    ok = Some(map.next_value::<bool>()?);
                }
                Field::Result => {
                    if seen {
                        return Err(M::Error::duplicate_field("result"));
                    }
                    seen = true;
                    map.next_value_seed(Keys(self.0))?;
                }
                Field::Other => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(ok == Some(true) && seen)
    }
}
struct Keys<'a>(&'a mut KeyBuffer);
impl<'de> DeserializeSeed<'de> for Keys<'_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for Keys<'_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("array of at most 100 updates")
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<(), S::Error> {
        let keys = &mut self.0.keys;
        while let Some(key) = seq.next_element()? {
            if keys.len() == 100 {
                return Err(S::Error::custom("too many updates"));
            }
            if keys.len() == 4 && !keys.spilled() {
                keys.reserve_exact(96);
            }
            keys.push(key);
        }
        Ok(())
    }
}
