//! Multipart requests and bounded streaming downloads.
use crate::{Bot, Error, Request, transport};
use http_body_util::BodyExt;
use reqwest::multipart::{Form, Part};
use std::{path::Path, sync::Arc};
use tokio::io::{AsyncWrite, AsyncWriteExt};
use tokio::{sync::Notify, time::timeout};

const CHUNK: usize = 128 * 1024;

/// A named multipart part. Reference it with InputFile::attach or attach://name.
pub struct Upload {
    name: String,
    part: Part,
}
impl Upload {
    pub fn bytes(name: &str, filename: &str, bytes: Vec<u8>) -> Self {
        let part = if bytes.len() <= CHUNK {
            Part::bytes(bytes)
        } else {
            // Expose progress without copying large in-memory uploads.
            let length = bytes.len() as u64;
            let mut data = bytes::Bytes::from(bytes);
            let chunks = std::iter::from_fn(move || {
                (!data.is_empty())
                    .then(|| Ok::<_, std::io::Error>(data.split_to(CHUNK.min(data.len()))))
            });
            let body = reqwest::Body::wrap_stream(futures_util::stream::iter(chunks));
            Part::stream_with_length(body, length)
        };
        Self {
            name: name.into(),
            part: part.file_name(filename.to_owned()),
        }
    }
    /// Opens the file asynchronously. The HTTP client streams its contents.
    pub async fn path(name: &str, path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let file = tokio::fs::File::open(path).await?;
        let length = file.metadata().await?.len();
        let filename = path
            .file_name()
            .ok_or(Error::Invalid("missing filename"))?
            .to_string_lossy();
        let mime = mime_guess::from_path(path).first_or_octet_stream();
        Self::reader(name, &filename, file, Some(length)).mime(mime.as_ref())
    }

    /// Stream an asynchronous reader. Pass the exact byte count when known.
    pub fn reader<R>(name: &str, filename: &str, reader: R, length: Option<u64>) -> Self
    where
        R: tokio::io::AsyncRead + Send + 'static,
    {
        // Amortize blocking pool handoffs on disk reads; small uploads use less space.
        let capacity = length.unwrap_or(CHUNK as u64).clamp(1, CHUNK as u64) as usize;
        let body = reqwest::Body::wrap_stream(tokio_util::io::ReaderStream::with_capacity(
            reader, capacity,
        ));
        let part = match length {
            Some(n) => Part::stream_with_length(body, n),
            None => Part::stream(body),
        };
        Self {
            name: name.into(),
            part: part.file_name(filename.to_owned()),
        }
    }

    pub fn mime(mut self, mime: &str) -> Result<Self, Error> {
        self.part = self.part.mime_str(mime).map_err(transport)?;
        Ok(self)
    }
}
impl Bot {
    /// Non-file fields are sent as text, with complex values encoded as JSON.
    pub async fn multipart<R: Request>(
        &self,
        req: R,
        uploads: impl IntoIterator<Item = Upload>,
    ) -> Result<R::Output, Error> {
        req.validate()?;
        #[cfg(feature = "limits")]
        let chat = self.limiter.as_ref().and_then(|_| req.target_chat());
        let serde_json::Value::Object(fields) = serde_json::to_value(req)? else {
            return Err(Error::Invalid("expected object"));
        };
        let mut form = Form::new();
        let mut names = std::collections::HashSet::new();
        for Upload { name, part } in uploads {
            if name.is_empty()
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || !names.insert(name.clone())
            {
                return Err(Error::Invalid("invalid or duplicate multipart field"));
            }
            form = form.part(name, part);
        }
        for (field, value) in fields {
            if value.is_null() {
                continue;
            }
            let text = match value {
                serde_json::Value::String(v) => v,
                _ => value.to_string(),
            };
            if names.contains(&field) {
                if text.strip_prefix("attach://") == Some(field.as_str()) {
                    continue;
                }
                return Err(Error::Invalid("multipart value conflicts with upload"));
            }
            form = form.text(field, text);
        }
        // Observe multipart frames after reqwest computes the boundary and length.
        let mut request = self
            .post::<R>()?
            .multipart(form)
            .build()
            .map_err(transport)?;
        let progress = Arc::new(Notify::new());
        if let Some(body) = request.body_mut().take() {
            let signal = progress.clone();
            *request.body_mut() = Some(reqwest::Body::wrap(body.map_frame(move |frame| {
                signal.notify_one();
                frame
            })));
        }
        let builder = reqwest::RequestBuilder::from_parts(self.pool.http.clone(), request);
        #[cfg(feature = "limits")]
        let _permit = match &self.limiter {
            Some(limiter) => Some(limiter.permit(chat.as_ref()).await),
            None => None,
        };
        let transfer = self.finish(builder, || progress.notify_one());
        let transfer = async {
            tokio::pin!(transfer);
            loop {
                tokio::select! {
                    result = &mut transfer => break result,
                    result = timeout(self.pool.file_idle, progress.notified()) => {
                        if let Err(elapsed) = result {
                            break Err(std::io::Error::from(elapsed).into());
                        }
                    }
                }
            }
        };
        let (status, bytes) = self.pool.stats.measure(self.id, R::NAME, transfer).await?;
        let result = crate::decode(status, &bytes);
        #[cfg(feature = "limits")]
        if let Some(limiter) = &self.limiter {
            limiter.observe(&result).await;
        }
        result
    }

    /// Download a relative Telegram file_path. A failed write may leave a partial file.
    pub async fn download<W: AsyncWrite + Unpin>(
        &self,
        path: &str,
        out: &mut W,
        limit: u64,
    ) -> Result<u64, Error> {
        self.stream_file(path, out, limit, None).await
    }

    /// Validate metadata from getFile and check the length before and after transferring.
    /// Writes are not transactional. Use a temporary destination for atomic publication.
    pub async fn download_file<W: AsyncWrite + Unpin>(
        &self,
        file: &crate::types::File,
        out: &mut W,
        limit: u64,
    ) -> Result<u64, Error> {
        let path = file
            .file_path
            .as_deref()
            .ok_or(Error::Invalid("file_path missing"))?;
        let expected = file
            .file_size
            .map(u64::try_from)
            .transpose()
            .map_err(|_| Error::Invalid("negative file size"))?;
        if expected.is_some_and(|n| n > limit) {
            return Err(Error::TooLarge);
        }
        self.stream_file(path, out, limit, expected).await
    }

    async fn stream_file<W: AsyncWrite + Unpin>(
        &self,
        path: &str,
        out: &mut W,
        limit: u64,
        expected: Option<u64>,
    ) -> Result<u64, Error> {
        if path.split('/').any(|p| {
            matches!(p, "" | "." | "..")
                || p.contains(['%', '\\', '?', '#', ':'])
                || p.chars().any(char::is_control)
        }) {
            return Err(Error::Invalid("relative Telegram file_path required"));
        }
        let (root, token) = self.base.rsplit_once("/bot").ok_or(Error::Endpoint)?;
        let idle = self.pool.file_idle;
        let mut response = timeout(
            idle,
            self.pool
                .http
                .get(format!("{root}/file/bot{token}{path}"))
                .send(),
        )
        .await
        .map_err(std::io::Error::from)?
        .map_err(transport)?;
        if !response.status().is_success() {
            return Err(Error::Http(response.status().as_u16()));
        }
        if response.content_length().is_some_and(|n| n > limit) {
            return Err(Error::TooLarge);
        }
        if let (Some(expected), Some(actual)) = (expected, response.content_length())
            && expected != actual
        {
            return Err(Error::FileSize { expected, actual });
        }
        let mut written = 0;
        while let Some(bytes) = timeout(idle, response.chunk())
            .await
            .map_err(std::io::Error::from)?
            .map_err(transport)?
        {
            if bytes.len() as u64 > limit - written {
                return Err(Error::TooLarge);
            }
            if let Some(expected) = expected
                && bytes.len() as u64 > expected - written
            {
                return Err(Error::FileSize {
                    expected,
                    actual: written + bytes.len() as u64,
                });
            }
            out.write_all(&bytes).await?;
            written += bytes.len() as u64;
        }
        if let Some(expected) = expected
            && expected != written
        {
            return Err(Error::FileSize {
                expected,
                actual: written,
            });
        }
        out.flush().await?;
        Ok(written)
    }
}
