use crate::Error;
use serde::{Serialize, de::DeserializeOwned};

/// Typed button data, encoded as `PREFIX:JSON`. Telegram allows 64 bytes, so prefer
/// tuple structs, which are written without field names: `Buy(42, 3)` is `buy:[42,3]`.
///
/// Users can send arbitrary callback data. Check permissions in the handler.
pub trait CallbackData: Serialize + DeserializeOwned + Send + 'static {
    /// Unique per router and without a colon.
    const PREFIX: &'static str;

    /// Encode for `InlineKeyboardButton::callback_data`.
    fn pack(&self) -> Result<String, Error> {
        if Self::PREFIX.is_empty() || Self::PREFIX.contains(':') {
            return Err(Error::Invalid("callback prefix"));
        }
        let data = format!("{}:{}", Self::PREFIX, serde_json::to_string(self)?);
        if data.len() > 64 {
            return Err(Error::Invalid("callback data exceeds 64 bytes"));
        }
        Ok(data)
    }

    /// None for a different prefix or an incompatible value, such as an outdated button.
    fn unpack(data: &str) -> Option<Self> {
        let json = data.strip_prefix(Self::PREFIX)?.strip_prefix(':')?;
        serde_json::from_str(json).ok()
    }
}
