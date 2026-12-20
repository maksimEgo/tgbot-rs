//! Compact event routing and projections of frequently accessed fields.
//! These views borrow the input. Escaped JSON strings are decoded into owned strings.
use crate::UpdateKind;
use serde::{
    Deserialize, Deserializer,
    de::{Error as _, MapAccess, Visitor},
};
use std::{borrow::Cow, fmt};

#[derive(Deserialize)]
struct Text<'a>(#[serde(borrow)] Cow<'a, str>);

fn optional_text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Cow<'de, str>>, D::Error> {
    Ok(Option::<Text<'de>>::deserialize(d)?.map(|s| s.0))
}

/// A compact alternative to UpdateView. Match on kind and deserialize just the payload you need.
#[derive(Debug)]
pub struct UpdateRef<'a> {
    pub update_id: i64,
    pub kind: UpdateKind<'a>,
}

impl<'a> UpdateRef<'a> {
    pub fn parse(bytes: &'a [u8]) -> serde_json::Result<Self> {
        serde_json::from_slice(bytes)
    }
    /// Decode one event's payload into a borrowed projection or a complete owned model.
    pub fn payload<T: Deserialize<'a>>(&self) -> serde_json::Result<Option<T>> {
        self.kind
            .payload()
            .map(|raw| serde_json::from_str(raw.get()))
            .transpose()
    }
}

/// Single-pass routing for mixed subscription bot traffic.
#[derive(Debug)]
pub struct RoutedUpdate<'a> {
    pub update_id: i64,
    pub event: RoutedEvent<'a>,
}

/// Frequently used event projections. Other events retain their original payload.
#[derive(Debug)]
#[non_exhaustive]
pub enum RoutedEvent<'a> {
    Message(MessageRef<'a>),
    CallbackQuery(CallbackQueryRef<'a>),
    ChatJoinRequest(ChatJoinRequestRef<'a>),
    Other(UpdateKind<'a>),
}

impl<'a> RoutedUpdate<'a> {
    /// Borrow strings from the supplied JSON whenever no unescaping is needed.
    pub fn parse(bytes: &'a [u8]) -> serde_json::Result<Self> {
        serde_json::from_slice(bytes)
    }
}

trait Route<'de>: Sized {
    type Event;
    fn read<M: MapAccess<'de>>(
        key: Cow<'de, str>,
        map: &mut M,
    ) -> Result<Option<Self::Event>, M::Error>;
    fn unknown(event: &Self::Event) -> bool;
    fn finish(update_id: i64, event: Option<Self::Event>) -> Self;
}

impl<'de> Route<'de> for UpdateRef<'de> {
    type Event = UpdateKind<'de>;
    fn read<M: MapAccess<'de>>(
        key: Cow<'de, str>,
        map: &mut M,
    ) -> Result<Option<Self::Event>, M::Error> {
        Ok(map
            .next_value::<Option<&serde_json::value::RawValue>>()?
            .map(|raw| UpdateKind::event(key, raw)))
    }
    fn unknown(event: &Self::Event) -> bool {
        matches!(event, UpdateKind::Unknown(..))
    }
    fn finish(update_id: i64, event: Option<Self::Event>) -> Self {
        Self {
            update_id,
            kind: event.unwrap_or(UpdateKind::Empty),
        }
    }
}

impl<'de> Route<'de> for RoutedUpdate<'de> {
    type Event = RoutedEvent<'de>;
    fn read<M: MapAccess<'de>>(
        key: Cow<'de, str>,
        map: &mut M,
    ) -> Result<Option<Self::Event>, M::Error> {
        Ok(match key.as_ref() {
            "message" => map.next_value::<Option<_>>()?.map(RoutedEvent::Message),
            "callback_query" => map
                .next_value::<Option<_>>()?
                .map(RoutedEvent::CallbackQuery),
            "chat_join_request" => map
                .next_value::<Option<_>>()?
                .map(RoutedEvent::ChatJoinRequest),
            _ => UpdateRef::read(key, map)?.map(RoutedEvent::Other),
        })
    }
    fn unknown(event: &Self::Event) -> bool {
        matches!(event, RoutedEvent::Other(UpdateKind::Unknown(..)))
    }
    fn finish(update_id: i64, event: Option<Self::Event>) -> Self {
        Self {
            update_id,
            event: event.unwrap_or(RoutedEvent::Other(UpdateKind::Empty)),
        }
    }
}

struct EventVisitor<T>(std::marker::PhantomData<T>);
impl<'de, T: Route<'de>> Visitor<'de> for EventVisitor<T> {
    type Value = T;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Telegram update object")
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<T, M::Error> {
        let mut id = None;
        let mut event = None;
        while let Some(Text(key)) = map.next_key::<Text<'de>>()? {
            if key == "update_id" {
                if id.is_some() {
                    return Err(M::Error::duplicate_field("update_id"));
                }
                id = Some(map.next_value()?);
            } else if let Some(next) = T::read(key, &mut map)? {
                // Prefer known events over future envelope metadata.
                if let Some(previous) = &event {
                    if T::unknown(&next) {
                        continue;
                    }
                    if !T::unknown(previous) {
                        return Err(M::Error::custom("multiple Telegram events"));
                    }
                }
                event = Some(next);
            }
        }
        Ok(T::finish(
            id.ok_or_else(|| M::Error::missing_field("update_id"))?,
            event,
        ))
    }
}
impl<'de: 'a, 'a> Deserialize<'de> for UpdateRef<'a> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_map(EventVisitor::<UpdateRef<'de>>(std::marker::PhantomData))
    }
}
impl<'de: 'a, 'a> Deserialize<'de> for RoutedUpdate<'a> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_map(EventVisitor::<RoutedUpdate<'de>>(std::marker::PhantomData))
    }
}

#[derive(Debug, Deserialize)]
pub struct UserRef<'a> {
    pub id: i64,
    pub is_bot: bool,
    #[serde(borrow)]
    pub first_name: Cow<'a, str>,
    #[serde(borrow, default, deserialize_with = "optional_text")]
    pub username: Option<Cow<'a, str>>,
}
#[derive(Debug, Deserialize)]
pub struct ChatRef<'a> {
    pub id: i64,
    #[serde(borrow, rename = "type")]
    pub kind: Cow<'a, str>,
}
#[derive(Debug, Deserialize)]
pub struct MessageRef<'a> {
    pub message_id: i64,
    pub date: i64,
    #[serde(borrow)]
    pub chat: ChatRef<'a>,
    #[serde(borrow)]
    pub from: Option<UserRef<'a>>,
    #[serde(borrow, default, deserialize_with = "optional_text")]
    pub text: Option<Cow<'a, str>>,
    #[serde(borrow, default, deserialize_with = "optional_text")]
    pub caption: Option<Cow<'a, str>>,
}
#[derive(Debug, Deserialize)]
pub struct CallbackQueryRef<'a> {
    #[serde(borrow)]
    pub id: Cow<'a, str>,
    #[serde(borrow)]
    pub from: UserRef<'a>,
    #[serde(borrow, default, deserialize_with = "optional_text")]
    pub data: Option<Cow<'a, str>>,
    #[serde(borrow, default, deserialize_with = "optional_text")]
    pub inline_message_id: Option<Cow<'a, str>>,
    #[serde(borrow)]
    pub message: Option<&'a serde_json::value::RawValue>,
}
#[derive(Debug, Deserialize)]
pub struct ChatJoinRequestRef<'a> {
    #[serde(borrow)]
    pub chat: ChatRef<'a>,
    #[serde(borrow)]
    pub from: UserRef<'a>,
    pub user_chat_id: i64,
    pub date: i64,
}

/// Direct single-pass projection for a stream of text/media message events.
/// Requires the message key. For mixed streams use UpdateRef instead.
#[derive(Debug, Deserialize)]
pub struct MessageUpdateRef<'a> {
    pub update_id: i64,
    #[serde(borrow)]
    pub message: MessageRef<'a>,
}

/// Direct single-pass projection of inline button presses.
#[derive(Debug, Deserialize)]
pub struct CallbackUpdateRef<'a> {
    pub update_id: i64,
    #[serde(borrow)]
    pub callback_query: CallbackQueryRef<'a>,
}

/// Direct single-pass projection of join requests.
#[derive(Debug, Deserialize)]
pub struct JoinRequestUpdateRef<'a> {
    pub update_id: i64,
    #[serde(borrow)]
    pub chat_join_request: ChatJoinRequestRef<'a>,
}

mod keys;
pub use keys::{EventKey, KeyBuffer, KeyEvent};
