//! Per-update decoding. One malformed event must not block the rest of the page.
use crate::{Error, Raw, UpdateView};
use serde::Deserialize;

/// An owned event. Only the envelope ID must be known to this API version.
#[derive(Debug, Clone)]
pub struct RawUpdate {
    pub update_id: i64,
    pub json: Raw,
}
impl RawUpdate {
    /// Route this event without allocating a full typed update.
    pub fn compact(&self) -> Result<crate::UpdateRef<'_>, Error> {
        Ok(serde_json::from_str(self.json.get())?)
    }

    /// Borrow known payloads without constructing the nested Telegram objects.
    pub fn view(&self) -> Result<UpdateView<'_>, Error> {
        Ok(serde_json::from_str(self.json.get())?)
    }
}

impl<'de> Deserialize<'de> for RawUpdate {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Id {
            update_id: i64,
        }
        let json = Raw::deserialize(d)?;
        let Id { update_id } =
            serde_json::from_str(json.get()).map_err(serde::de::Error::custom)?;
        Ok(Self { update_id, json })
    }
}

#[cfg(any(feature = "polling", feature = "webhook"))]
mod typed {
    use super::RawUpdate;
    use crate::{Error, types::Update};
    use std::{pin::Pin, sync::Arc};

    type Task = Pin<Box<dyn Future<Output = Result<(), Error>> + Send>>;

    /// What to do with an update that has an ID but does not match the typed model.
    #[derive(Clone, Default)]
    pub(crate) struct DecodeHook(Option<Arc<dyn Fn(RawUpdate, Error) -> Task + Send + Sync>>);
    impl DecodeHook {
        pub fn new<F, Fut>(hook: F) -> Self
        where
            F: Fn(RawUpdate, Error) -> Fut + Send + Sync + 'static,
            Fut: Future<Output = Result<(), Error>> + Send + 'static,
        {
            Self(Some(Arc::new(move |raw, err| Box::pin(hook(raw, err)))))
        }
        /// Without a hook the update is skipped and acknowledged.
        pub async fn handle(&self, raw: RawUpdate, error: Error) -> Result<(), Error> {
            match &self.0 {
                Some(hook) => hook(raw, error).await,
                None => {
                    event!(warn, update_id = raw.update_id, %error, "undecodable update skipped");
                    Ok(())
                }
            }
        }
    }

    pub(crate) enum Incoming {
        Typed(Update),
        Raw(RawUpdate, Error),
    }
    impl From<RawUpdate> for Incoming {
        fn from(raw: RawUpdate) -> Self {
            match serde_json::from_str(raw.json.get()) {
                Ok(update) => Self::Typed(update),
                Err(err) => Self::Raw(raw, err.into()),
            }
        }
    }
    impl Incoming {
        #[cfg(feature = "webhook")]
        pub fn parse(body: &[u8]) -> Result<Self, Error> {
            match serde_json::from_slice(body) {
                Ok(update) => Ok(Self::Typed(update)),
                Err(_) => Ok(serde_json::from_slice::<RawUpdate>(body)?.into()),
            }
        }
        /// Decode the page at once. Only a failure pays for the per-update pass.
        #[cfg(feature = "polling")]
        pub fn page(status: reqwest::StatusCode, bytes: &[u8]) -> Result<Vec<Self>, Error> {
            match crate::decode::<Vec<Update>>(status, bytes) {
                Ok(updates) => Ok(updates.into_iter().map(Self::Typed).collect()),
                Err(Error::Json(_)) => {
                    let page: Vec<RawUpdate> = crate::decode(status, bytes)?;
                    Ok(page.into_iter().map(Self::from).collect())
                }
                Err(err) => Err(err),
            }
        }
        #[cfg(feature = "polling")]
        pub fn id(&self) -> i64 {
            match self {
                Self::Typed(update) => update.update_id,
                Self::Raw(raw, _) => raw.update_id,
            }
        }
    }
}
#[cfg(any(feature = "polling", feature = "webhook"))]
pub(crate) use typed::{DecodeHook, Incoming};
