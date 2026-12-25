#![cfg_attr(feature = "files", doc = include_str!("../README.md"))]
#![cfg_attr(all(feature = "files", doctest), doc = include_str!("../README.ru.md"))]
#![cfg_attr(not(feature = "files"), doc = "Async Telegram Bot API client.")]
#![forbid(unsafe_code)]
// Expands to nothing without the tracing feature. Never pass tokens, URLs or user content.
macro_rules! event {
    ($level:ident, $($fields:tt)*) => {
        #[cfg(feature = "tracing")]
        tracing::$level!(target: "tgbot_rs", $($fields)*);
    };
}
#[cfg(feature = "hyper")]
mod direct;
use bytes::Bytes;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{sync::Arc, time::Duration};

#[cfg(feature = "files")]
mod files;
#[cfg(feature = "files")]
pub use files::Upload;
#[cfg(feature = "limits")]
pub mod limits;
#[cfg(feature = "polling")]
pub mod polling;
#[cfg(feature = "webhook")]
pub mod webhook;

/// Unparsed JSON for custom methods.
pub type Raw = Box<serde_json::value::RawValue>;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChatId {
    Id(i64),
    Username(String),
}

impl From<i64> for ChatId {
    fn from(id: i64) -> Self {
        Self::Id(id)
    }
}
impl From<String> for ChatId {
    fn from(name: String) -> Self {
        Self::Username(name)
    }
}
impl From<&str> for ChatId {
    fn from(name: &str) -> Self {
        Self::Username(name.into())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum MessageOrTrue {
    Updated(Box<types::Message>),
    Inline(bool),
}

/// Wire method and result type. Custom methods may implement this trait.
pub trait Request: Serialize {
    const NAME: &'static str;
    type Output: DeserializeOwned;
    /// Check known conditional parameters before making a network request.
    fn validate(&self) -> Result<(), Error> {
        Ok(())
    }
    /// Chat that receives a message, for per-chat limits. None for other methods.
    fn target_chat(&self) -> Option<ChatId> {
        None
    }
}

impl<R: Request> Request for &R {
    const NAME: &'static str = R::NAME;
    type Output = R::Output;
    fn validate(&self) -> Result<(), Error> {
        R::validate(*self)
    }
    fn target_chat(&self) -> Option<ChatId> {
        R::target_chat(*self)
    }
}

fn valid_secret(s: &str) -> bool {
    (1..=256).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

pub mod borrowed;
#[cfg(feature = "broadcast")]
pub mod broadcast;
mod incoming;
mod stats;
#[cfg(feature = "router")]
pub mod storage;
pub mod text;
pub use incoming::RawUpdate;
pub use stats::Stats;
#[cfg(feature = "multibot")]
pub mod multibot;
#[cfg(feature = "router")]
pub mod router;
pub use borrowed::{
    CallbackUpdateRef, JoinRequestUpdateRef, MessageUpdateRef, RoutedEvent, RoutedUpdate,
};
#[cfg(feature = "simd")]
pub mod simd;
pub use borrowed::{CallbackQueryRef, ChatJoinRequestRef, ChatRef, MessageRef, UpdateRef, UserRef};
mod generated;
pub use generated::{API_VERSION, UpdateKind, UpdateView, methods, types};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid argument: {0}")]
    Invalid(&'static str),
    #[error("response exceeds the configured byte limit")]
    TooLarge,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid Telegram bot token")]
    Token,
    #[error("invalid Bot API endpoint")]
    Endpoint,
    #[error("HTTP transport failed")]
    Transport(#[source] reqwest::Error),
    #[error("unexpected HTTP status {0}")]
    Http(u16),
    #[error("invalid JSON payload: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Telegram error {code}: {description}")]
    Api {
        code: i64,
        description: String,
        retry_after: Option<i64>,
        migrate_to_chat_id: Option<i64>,
    },
    #[error("file size mismatch: expected {expected} bytes, received {actual}")]
    FileSize { expected: u64, actual: u64 },
    #[error("incomplete Telegram response")]
    InvalidResponse,
}

fn transport(error: reqwest::Error) -> Error {
    Error::Transport(error.without_url())
}

#[derive(Deserialize)]
struct Envelope<T> {
    ok: bool,
    result: Option<T>,
    error_code: Option<i64>,
    description: Option<String>,
    parameters: Option<types::ResponseParameters>,
}

/// A reusable connection pool for multiple bots.
#[derive(Clone)]
pub struct Client {
    pool: Arc<Pool>,
    endpoint: reqwest::Url,
}

#[derive(Clone)]
struct Pool {
    http: reqwest::Client,
    stats: Arc<stats::Counters>,
    max_response: usize,
    #[cfg(feature = "hyper")]
    connect: Duration,
    #[cfg(feature = "hyper")]
    direct: Option<direct::Direct>,
    timeout: Duration,
    #[cfg(feature = "files")]
    file_idle: Duration,
}

impl Client {
    pub fn new() -> Result<Self, Error> {
        Self::with_endpoint("https://api.telegram.org")
    }

    /// Use a trusted Bot API server. HTTP is only permitted on loopback.
    pub fn with_endpoint(endpoint: &str) -> Result<Self, Error> {
        Self::configured(
            endpoint,
            Duration::from_secs(10),
            Duration::from_secs(90),
            16 * 1024 * 1024,
        )
    }

    pub fn configured(
        endpoint: &str,
        connect: Duration,
        timeout: Duration,
        max_response: usize,
    ) -> Result<Self, Error> {
        if connect.is_zero() || timeout.is_zero() || max_response == 0 {
            return Err(Error::Invalid("timeout or response size"));
        }
        let endpoint = reqwest::Url::parse(endpoint).map_err(|_| Error::Endpoint)?;
        let local = matches!(
            endpoint.host_str(),
            Some("localhost" | "127.0.0.1" | "[::1]")
        );
        if !(endpoint.scheme() == "https" || local && endpoint.scheme() == "http")
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
        {
            return Err(Error::Endpoint);
        }
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(connect)
            .build()
            .map_err(transport)?;
        Ok(Self {
            endpoint,
            pool: Arc::new(Pool {
                http,
                stats: Arc::default(),
                max_response,
                #[cfg(feature = "hyper")]
                connect,
                #[cfg(feature = "hyper")]
                direct: None,
                timeout,
                #[cfg(feature = "files")]
                file_idle: timeout,
            }),
        })
    }

    /// Set the maximum wait for file transfer progress. Defaults to the JSON timeout.
    #[cfg(feature = "files")]
    pub fn with_file_idle_timeout(mut self, idle: Duration) -> Result<Self, Error> {
        if idle.is_zero() {
            return Err(Error::Invalid("file idle timeout"));
        }
        Arc::make_mut(&mut self.pool).file_idle = idle;
        Ok(self)
    }

    /// Use a direct pooled Hyper HTTP/1.1 client for JSON, including long polling.
    /// Files continue to use reqwest. The direct client does not use environment proxies.
    #[cfg(feature = "hyper")]
    pub fn with_hyper(self) -> Result<Self, Error> {
        self.with_hyper_pool(usize::MAX, Duration::from_secs(90))
    }

    /// Create a new independent Hyper pool for JSON. Cloning the resulting client shares it.
    /// For dedicated workers, call this once on each clone of the original client.
    /// The idle cap applies per origin, not to active requests. Zero disables reuse.
    #[cfg(feature = "hyper")]
    pub fn with_hyper_pool(
        mut self,
        max_idle_per_host: usize,
        idle_timeout: Duration,
    ) -> Result<Self, Error> {
        if idle_timeout.is_zero() {
            return Err(Error::Invalid("pool idle timeout"));
        }

        let pool = Arc::make_mut(&mut self.pool);
        pool.direct = Some(direct::Direct::new(
            pool.connect,
            max_idle_per_host,
            idle_timeout,
        )?);
        Ok(self)
    }

    /// Counters for all requests made through this client.
    pub fn stats(&self) -> Stats {
        self.pool.stats.snapshot()
    }

    pub fn bot(&self, token: &str) -> Result<Bot, Error> {
        let (id, secret) = token.split_once(':').ok_or(Error::Token)?;
        if id.is_empty()
            || !id.bytes().all(|b| b.is_ascii_digit())
            || secret.is_empty()
            || !secret
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err(Error::Token);
        }
        Ok(Bot {
            id: id.parse().map_err(|_| Error::Token)?,
            pool: self.pool.clone(),
            base: format!(
                "{}/bot{token}/",
                self.endpoint.as_str().trim_end_matches('/')
            )
            .into(),
            #[cfg(feature = "limits")]
            limiter: None,
        })
    }
}

#[derive(Clone)]
pub struct Bot {
    id: i64,
    pool: Arc<Pool>,
    base: Arc<str>,
    #[cfg(feature = "limits")]
    limiter: Option<Arc<limits::Limiter>>,
}

/// Immutable, pre-serialized JSON for repeated calls with identical arguments.
/// Does not contain a bot token unless one was explicitly present in the payload.
pub struct Prepared<T> {
    name: &'static str,
    body: Bytes,
    chat: Option<ChatId>,
    output: std::marker::PhantomData<fn() -> T>,
}

impl<T> Clone for Prepared<T> {
    fn clone(&self) -> Self {
        Self {
            name: self.name,
            body: self.body.clone(),
            chat: self.chat.clone(),
            output: std::marker::PhantomData,
        }
    }
}
impl<T: DeserializeOwned> Prepared<T> {
    pub fn new<R: Request<Output = T>>(request: &R) -> Result<Self, Error> {
        request.validate()?;
        check_name(R::NAME)?;
        Ok(Self {
            name: R::NAME,
            body: serde_json::to_vec(request)?.into(),
            chat: request.target_chat(),
            output: std::marker::PhantomData,
        })
    }
}

fn check_name(name: &str) -> Result<(), Error> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(Error::Invalid("method name"));
    }
    Ok(())
}

/// Reusable JSON body and parsed destination for one bot. Holds the token privately.
/// Every execute call performs a new request. No response is cached.
pub struct BoundRequest<'a, T> {
    bot: &'a Bot,
    name: &'static str,
    body: Bytes,
    chat: Option<ChatId>,
    destination: Destination,
    output: std::marker::PhantomData<fn() -> T>,
}

enum Destination {
    Standard(reqwest::Url),
    #[cfg(feature = "hyper")]
    Hyper(http::Uri),
}

impl<T: DeserializeOwned> BoundRequest<'_, T> {
    pub async fn execute(&self) -> Result<T, Error> {
        self.bot
            .limited(self.chat.as_ref(), || {
                let send = async {
                    match &self.destination {
                        Destination::Standard(url) => {
                            self.bot
                                .standard(url.clone(), self.body.clone(), None)
                                .await
                        }
                        #[cfg(feature = "hyper")]
                        Destination::Hyper(uri) => {
                            self.bot
                                .send_direct(uri.clone(), self.body.clone(), None)
                                .await
                        }
                    }
                };
                self.bot.pool.stats.measure(self.bot.id, self.name, send)
            })
            .await
    }
}

impl Bot {
    /// Numeric token prefix, equal to the bot's user ID.
    pub fn id(&self) -> i64 {
        self.id
    }

    /// Validate and serialize once, then cache this bot's parsed method URL.
    pub fn bind<R: Request>(&self, request: &R) -> Result<BoundRequest<'_, R::Output>, Error> {
        let prepared = Prepared::new(request)?;
        let url = self.url(prepared.name);
        let standard = || {
            reqwest::Url::parse(&url)
                .map(Destination::Standard)
                .map_err(|_| Error::Endpoint)
        };
        #[cfg(feature = "hyper")]
        let destination = if self.pool.direct.is_some() {
            Destination::Hyper(http::Uri::try_from(url).map_err(|_| Error::Endpoint)?)
        } else {
            standard()?
        };
        #[cfg(not(feature = "hyper"))]
        let destination = standard()?;
        Ok(BoundRequest {
            bot: self,
            name: prepared.name,
            body: prepared.body,
            chat: prepared.chat,
            destination,
            output: std::marker::PhantomData,
        })
    }

    pub fn new(token: &str) -> Result<Self, Error> {
        Client::new()?.bot(token)
    }

    /// Send one JSON request. No automatic retry on ambiguous network failures.
    pub async fn execute<R: Request>(&self, request: R) -> Result<R::Output, Error> {
        self.call(&request).await
    }

    async fn call<R: Request, T: DeserializeOwned>(&self, request: &R) -> Result<T, Error> {
        request.validate()?;
        check_name(R::NAME)?;
        let body = Bytes::from(serde_json::to_vec(request)?);
        #[cfg(feature = "limits")]
        let chat = self.limiter.as_ref().and_then(|_| request.target_chat());
        #[cfg(not(feature = "limits"))]
        let chat = None;
        self.limited(chat.as_ref(), || {
            self.dispatch_json(R::NAME, body.clone(), None)
        })
        .await
    }

    /// Send through the limiter when one is attached.
    async fn limited<T, Fut>(
        &self,
        #[cfg_attr(not(feature = "limits"), allow(unused_variables))] chat: Option<&ChatId>,
        send: impl Fn() -> Fut,
    ) -> Result<T, Error>
    where
        T: DeserializeOwned,
        Fut: Future<Output = Result<(reqwest::StatusCode, Bytes), Error>>,
    {
        let attempt = || async {
            let (status, bytes) = send().await?;
            decode(status, &bytes)
        };
        #[cfg(feature = "limits")]
        if let Some(limiter) = &self.limiter {
            return limiter.run(chat, attempt).await;
        }
        attempt().await
    }

    /// Preserve the original result, including fields added after this API release.
    pub async fn execute_raw<R: Request>(&self, request: R) -> Result<Raw, Error> {
        self.call(&request).await
    }

    pub async fn execute_prepared<T: DeserializeOwned>(
        &self,
        prepared: &Prepared<T>,
    ) -> Result<T, Error> {
        self.limited(prepared.chat.as_ref(), || {
            self.dispatch_json(prepared.name, prepared.body.clone(), None)
        })
        .await
    }

    /// Bypasses limits: a long poll must not hold a slot needed for replies.
    #[cfg(feature = "polling")]
    async fn send_json<R: Request, T: DeserializeOwned>(
        &self,
        request: &R,
        timeout: Option<Duration>,
    ) -> Result<T, Error> {
        let (status, bytes) = self.request_bytes(request, timeout).await?;
        decode(status, &bytes)
    }

    #[cfg(feature = "polling")]
    async fn request_bytes<R: Request>(
        &self,
        request: &R,
        timeout: Option<Duration>,
    ) -> Result<(reqwest::StatusCode, Bytes), Error> {
        request.validate()?;
        check_name(R::NAME)?;
        self.dispatch_json(R::NAME, serde_json::to_vec(request)?.into(), timeout)
            .await
    }

    fn url(&self, name: &str) -> String {
        let mut url = String::with_capacity(self.base.len() + name.len());
        url.push_str(&self.base);
        url.push_str(name);
        url
    }

    async fn dispatch_json(
        &self,
        name: &str,
        body: Bytes,
        timeout: Option<Duration>,
    ) -> Result<(reqwest::StatusCode, Bytes), Error> {
        let send = async {
            let url = self.url(name);
            #[cfg(feature = "hyper")]
            if self.pool.direct.is_some() {
                let uri = http::Uri::try_from(url).map_err(|_| Error::Endpoint)?;
                return self.send_direct(uri, body, timeout).await;
            }
            self.standard(url, body, timeout).await
        };
        self.pool.stats.measure(self.id, name, send).await
    }

    #[cfg(feature = "hyper")]
    async fn send_direct(
        &self,
        uri: http::Uri,
        body: Bytes,
        timeout: Option<Duration>,
    ) -> Result<(reqwest::StatusCode, Bytes), Error> {
        let direct = self.pool.direct.as_ref().ok_or(Error::Endpoint)?;
        direct
            .send(
                uri,
                body,
                timeout.unwrap_or(self.pool.timeout),
                self.pool.max_response,
            )
            .await
    }

    async fn standard(
        &self,
        url: impl reqwest::IntoUrl,
        body: Bytes,
        timeout: Option<Duration>,
    ) -> Result<(reqwest::StatusCode, Bytes), Error> {
        let builder = self
            .pool
            .http
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body)
            .timeout(timeout.unwrap_or(self.pool.timeout));
        self.finish(builder, || {}).await
    }

    #[cfg(feature = "files")]
    fn post<R: Request>(&self) -> Result<reqwest::RequestBuilder, Error> {
        check_name(R::NAME)?;
        Ok(self.pool.http.post(self.url(R::NAME)))
    }

    async fn finish(
        &self,
        builder: reqwest::RequestBuilder,
        progress: impl Fn(),
    ) -> Result<(reqwest::StatusCode, Bytes), Error> {
        let mut response = builder.send().await.map_err(transport)?;
        progress();
        let status = response.status();
        if response
            .content_length()
            .is_some_and(|len| len > self.pool.max_response as u64)
        {
            return Err(Error::TooLarge);
        }
        let first = response
            .chunk()
            .await
            .map_err(transport)?
            .unwrap_or_default();
        progress();
        if first.len() > self.pool.max_response {
            return Err(Error::TooLarge);
        }
        let mut extra = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(transport)? {
            progress();
            if extra.is_empty() {
                extra.extend_from_slice(&first);
            }
            if chunk.len() > self.pool.max_response - extra.len() {
                return Err(Error::TooLarge);
            }
            extra.extend_from_slice(&chunk);
        }
        let bytes = if extra.is_empty() {
            first
        } else {
            Bytes::from(extra)
        };
        Ok((status, bytes))
    }

    pub async fn get_me(&self) -> Result<types::BotFullInfo, Error> {
        self.execute(methods::GetMe {}).await
    }

    pub async fn send_message(
        &self,
        chat: impl Into<ChatId>,
        text: impl Into<String>,
    ) -> Result<types::Message, Error> {
        let mut req = methods::SendMessage::new(text.into());
        req.chat_id = Some(chat.into());
        self.execute(req).await
    }
}

/// File ID, URL or a named part of a multipart request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InputFile(String);
impl From<String> for InputFile {
    fn from(value: String) -> Self {
        Self(value)
    }
}
impl From<&str> for InputFile {
    fn from(value: &str) -> Self {
        Self(value.into())
    }
}
impl InputFile {
    pub fn attach(name: &str) -> Self {
        Self(format!("attach://{name}"))
    }
}

/// Telegram marks inaccessible messages with date zero.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum MaybeInaccessibleMessage {
    Message(Box<types::Message>),
    Inaccessible(Box<types::InaccessibleMessage>),
}
impl<'de> Deserialize<'de> for MaybeInaccessibleMessage {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let msg = Box::<types::Message>::deserialize(d)?;
        if msg.date == 0 {
            Ok(Self::Inaccessible(Box::new(types::InaccessibleMessage {
                chat: msg.chat,
                message_id: msg.message_id,
                date: 0,
            })))
        } else {
            Ok(Self::Message(msg))
        }
    }
}

fn decode<'a, T: Deserialize<'a>>(
    status: reqwest::StatusCode,
    bytes: &'a [u8],
) -> Result<T, Error> {
    let envelope: Envelope<T> = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(_) if !status.is_success() => return Err(Error::Http(status.as_u16())),
        Err(e) => return Err(e.into()),
    };
    if !envelope.ok {
        let params = envelope.parameters.unwrap_or_default();
        return Err(Error::Api {
            code: envelope.error_code.unwrap_or(status.as_u16().into()),
            description: envelope.description.unwrap_or_default(),
            retry_after: params.retry_after,
            migrate_to_chat_id: params.migrate_to_chat_id,
        });
    }
    if !status.is_success() {
        return Err(Error::Http(status.as_u16()));
    }
    envelope.result.ok_or(Error::InvalidResponse)
}

pub use borrowed::{EventKey, KeyBuffer, KeyEvent};
/// Optional allocator. The application decides whether to install it.
#[cfg(feature = "mimalloc")]
pub use mimalloc::MiMalloc;
