//! POST / webhook router for mounting in an Axum service behind HTTPS.
use crate::{Error, types::Update};
use axum::{
    Router,
    body::{Bytes, to_bytes},
    extract::Request,
    http::StatusCode,
    routing::post,
};
use std::sync::Arc;
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

pub struct Webhook {
    secret: Arc<str>,
    limit: usize,
    slots: Arc<Semaphore>,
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
        })
    }

    /// Return HTTP 200 only when the callback completes successfully.
    pub fn router<F, Fut>(self, handler: F) -> Router
    where
        F: Fn(Update) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Error>> + Send + 'static,
    {
        let handler = Arc::new(handler);
        self.raw_router(move |body| {
            let handler = handler.clone();
            async move {
                let Ok(update) = serde_json::from_slice(&body) else {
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
                    let Some(token) = request.headers().get("x-telegram-bot-api-secret-token")
                    else {
                        return StatusCode::UNAUTHORIZED;
                    };
                    if !bool::from(config.secret.as_bytes().ct_eq(token.as_bytes())) {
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
