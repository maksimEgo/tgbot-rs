//! POST / webhook router for mounting in an Axum service behind HTTPS.
use crate::{
    Error, RawUpdate,
    incoming::{DecodeHook, Incoming},
    types::Update,
};
use axum::{
    Router,
    body::{Bytes, to_bytes},
    extract::Request,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use std::sync::Arc;
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

pub struct Webhook {
    secret: Arc<str>,
    limit: usize,
    slots: Arc<Semaphore>,
    undecodable: DecodeHook,
}

pub(crate) fn authorized(headers: &HeaderMap, secret: &str) -> bool {
    headers
        .get("x-telegram-bot-api-secret-token")
        .is_some_and(|token| secret.as_bytes().ct_eq(token.as_bytes()).into())
}

impl Webhook {
    pub fn new(secret: &str, max_body: usize, concurrency: usize) -> Result<Self, Error> {
        if !crate::valid_secret(secret) {
            return Err(Error::Invalid("webhook secret"));
        }
        if max_body == 0 || !(1..=Semaphore::MAX_PERMITS).contains(&concurrency) {
            return Err(Error::Invalid("webhook limits"));
        }
        Ok(Self {
            secret: secret.into(),
            limit: max_body,
            slots: Arc::new(Semaphore::new(concurrency)),
            undecodable: DecodeHook::default(),
        })
    }

    /// Handle updates that do not match this version's typed model in `router`.
    /// Return Ok(()) to acknowledge with HTTP 200 or Err to request redelivery.
    /// By default they are skipped. `Router::webhook` uses `Router::on_decode_error`.
    #[must_use]
    pub fn on_decode_error<F, Fut>(mut self, hook: F) -> Self
    where
        F: Fn(RawUpdate, Error) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.undecodable = DecodeHook::new(hook);
        self
    }

    /// Return HTTP 200 only when the callback completes successfully.
    pub fn router<F, Fut>(self, handler: F) -> Router
    where
        F: Fn(Update) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        let handler = Arc::new(handler);
        let undecodable = self.undecodable.clone();
        self.incoming_router(move |incoming| {
            let (handler, undecodable) = (handler.clone(), undecodable.clone());
            async move {
                match incoming {
                    Incoming::Typed(update) => handler(update).await,
                    Incoming::Raw(raw, err) => undecodable.handle(raw, err).await,
                }
            }
        })
    }

    pub(crate) fn incoming_router<F, Fut>(self, handler: F) -> Router
    where
        F: Fn(Incoming) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        let handler = Arc::new(handler);
        self.raw_router(move |body| {
            let handler = handler.clone();
            async move {
                let Ok(update) = Incoming::parse(&body) else {
                    return StatusCode::BAD_REQUEST;
                };
                match handler(update).await {
                    Ok(()) => StatusCode::OK,
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
                }
            }
        })
    }

    /// Use UpdateView on the borrowed body, or persist it before acknowledging.
    /// Once the body is accepted, disconnects leave the task and its slot active
    /// until completion. Telegram may retry, so make side effects idempotent.
    pub fn raw_router<F, Fut>(self, handler: F) -> Router
    where
        F: Fn(Bytes) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = StatusCode> + Send + 'static,
    {
        let handler = Arc::new(handler);
        let shared = Arc::new(self);
        Router::new().route(
            "/",
            post(move |request: Request| {
                let handler = handler.clone();
                let config = shared.clone();
                async move {
                    if !authorized(request.headers(), &config.secret) {
                        return StatusCode::UNAUTHORIZED;
                    }
                    let Ok(permit) = config.slots.clone().try_acquire_owned() else {
                        return StatusCode::SERVICE_UNAVAILABLE;
                    };
                    let Ok(body) = to_bytes(request.into_body(), config.limit).await else {
                        return StatusCode::PAYLOAD_TOO_LARGE;
                    };
                    tokio::spawn(async move {
                        let _permit = permit;
                        handler(body).await
                    })
                    .await
                    .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
                }
            }),
        )
    }
}
