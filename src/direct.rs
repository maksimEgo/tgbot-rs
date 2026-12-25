//! Opt-in JSON transport. Keep the request URL out of diagnostics.
use crate::Error;
use bytes::Bytes;
use http_body::Body;
use http_body_util::{BodyExt, Full};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::{TokioExecutor, TokioTimer},
};
use std::{io, time::Duration};
use tower::{Service, timeout::Timeout, util::BoxCloneSyncService};

type Connection = <HttpsConnector<HttpConnector> as Service<http::Uri>>::Response;
type Connector = BoxCloneSyncService<http::Uri, Connection, tower::BoxError>;

#[derive(Clone)]
pub(super) struct Direct(Client<Connector, Full<Bytes>>);

impl Direct {
    pub fn new(connect: Duration, max_idle: usize, idle_timeout: Duration) -> Result<Self, Error> {
        let mut tcp = HttpConnector::new();
        tcp.enforce_http(false);
        tcp.set_nodelay(true);
        // Match reqwest's ring fallback if the application has not installed a provider.
        // Resolve explicitly, since multiple providers can be enabled by downstream crates.
        #[allow(deprecated)]
        let provider = rustls::crypto::CryptoProvider::get_default()
            .map(|p| p.as_ref().clone())
            .unwrap_or_else(rustls::crypto::ring::default_provider);
        let https = HttpsConnectorBuilder::new()
            .with_provider_and_webpki_roots(provider)
            .map_err(|_| Error::Invalid("TLS provider"))?
            .https_or_http()
            .enable_http1()
            .wrap_connector(tcp);
        let client = Client::builder(TokioExecutor::new())
            .pool_timer(TokioTimer::new())
            .pool_idle_timeout(idle_timeout)
            .pool_max_idle_per_host(max_idle)
            .retry_canceled_requests(false)
            .build(Connector::new(Timeout::new(https, connect)));
        Ok(Self(client))
    }

    pub async fn send(
        &self,
        url: http::Uri,
        body: Bytes,
        timeout: Duration,
        max: usize,
    ) -> Result<(http::StatusCode, Bytes), Error> {
        let req = http::Request::post(url)
            .header(http::header::CONTENT_TYPE, "application/json")
            .body(Full::new(body))
            .map_err(|_| Error::Endpoint)?;
        tokio::time::timeout(timeout, async {
            let response = self.0.request(req).await.map_err(|error| {
                // Tell callers when the request certainly was not sent.
                let kind = if error.is_connect() {
                    io::ErrorKind::NotConnected
                } else {
                    io::ErrorKind::Other
                };
                io::Error::new(kind, "HTTP transport failed")
            })?;
            let status = response.status();
            let declared = response
                .headers()
                .get(http::header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
            if declared.is_some_and(|len| len > max as u64) {
                return Err(Error::TooLarge);
            }
            let mut body = response.into_body();
            let mut first = Bytes::new();
            let mut extra = Vec::new();
            let mut remaining = max;
            while let Some(frame) = body.frame().await {
                let frame = frame.map_err(|_| io::Error::other("HTTP response interrupted"))?;
                let Ok(chunk) = frame.into_data() else {
                    continue;
                };
                remaining = remaining.checked_sub(chunk.len()).ok_or(Error::TooLarge)?;
                if first.is_empty() {
                    if body.is_end_stream() {
                        return Ok((status, chunk));
                    }
                    first = chunk;
                } else {
                    if extra.is_empty() {
                        // Reserve on the second frame only. Never allocate a large advertised
                        // length before enough bytes arrive to warrant it.
                        let received = first.len() + chunk.len();
                        let hint = declared.map_or(received, |n| (n as usize).min(64 * 1024));
                        extra.reserve_exact(hint.max(received));
                        extra.extend_from_slice(&first);
                    }
                    extra.extend_from_slice(&chunk);
                }
            }
            Ok((
                status,
                if extra.is_empty() {
                    first
                } else {
                    Bytes::from(extra)
                },
            ))
        })
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
    }
}
