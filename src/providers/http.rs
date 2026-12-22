use super::*;
use reqwest::{header, StatusCode};
const JSON_LIMIT: usize = 2 * 1024 * 1024;

// How long a caller is willing to queue for a provider slot before giving up.
pub(super) const PATIENCE: Duration = Duration::from_secs(3);

struct HttpTrace<'a> {
    origin: &'a str,
    #[cfg(test)]
    path: &'a str,
    started: Instant,
    status: u16,
    complete: bool,
    bytes: usize,
}

impl Drop for HttpTrace<'_> {
    fn drop(&mut self) {
        diag!(
            "http origin={} status={} complete={} bytes={} ms={:.2}",
            self.origin,
            self.status,
            self.complete,
            self.bytes,
            self.started.elapsed().as_secs_f64() * 1000.0
        );
        #[cfg(test)]
        eprintln!(
            "HTTP {}{} status={} complete={} bytes={} elapsed={:?}",
            self.origin,
            self.path,
            self.status,
            self.complete,
            self.bytes,
            self.started.elapsed()
        );
    }
}

pub(super) enum Download {
    Body(Vec<u8>),
    Redirect(String),
}

impl Market {
    pub(super) async fn download(
        &self,
        provider: &Provider,
        path: &str,
        accept: &str,
        limit: usize,
        patience: Duration,
    ) -> Option<Download> {
        let client = self.client.as_ref()?;
        let start = provider.reserve(patience)?;
        let wait = start.saturating_duration_since(Instant::now());
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
        let mut trace = HttpTrace {
            origin: provider.origin,
            #[cfg(test)]
            path,
            started: Instant::now(),
            status: 0,
            complete: false,
            bytes: 0,
        };
        let request = client
            .get(format!("{}{path}", provider.origin))
            .header(header::ACCEPT, accept);
        // Reusing the ticker connection can stall the next focused quote.
        let request = if std::ptr::eq(provider, &self.kraken) {
            request.header(header::CONNECTION, "close")
        } else {
            request
        };
        let mut response = request
            .send()
            .await
            .inspect_err(|e| {
                diag!(
                    "http.error timeout={} connect={}",
                    e.is_timeout(),
                    e.is_connect()
                );
                #[cfg(test)]
                eprintln!("{e:?}");
            })
            .ok()?;
        let status = response.status();
        {
            trace.status = status.as_u16();
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            let what = path.split('?').next().unwrap_or_default();
            provider.throttle(
                response.headers().get(header::RETRY_AFTER),
                &what[..what.len().min(64)],
            );
        }
        if status == StatusCode::OK {
            provider.succeeded();
        }
        if status.is_redirection() {
            let location = response.headers().get(header::LOCATION)?.to_str().ok()?;
            return (location.len() < 512).then(|| Download::Redirect(location.to_owned()));
        }
        if status != StatusCode::OK || response.content_length().is_some_and(|n| n > limit as u64) {
            return None;
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.ok()? {
            if chunk.len() > limit - body.len() {
                return None;
            }
            body.extend_from_slice(&chunk);
        }
        {
            trace.complete = true;
            trace.bytes = body.len();
        }
        Some(Download::Body(body))
    }

    pub(super) async fn get(&self, provider: &Provider, path: &str) -> Value {
        self.get_within(provider, path, PATIENCE).await
    }

    pub(super) async fn get_within(
        &self,
        provider: &Provider,
        path: &str,
        patience: Duration,
    ) -> Value {
        if let Some(Download::Body(body)) = self
            .download(provider, path, "application/json", JSON_LIMIT, patience)
            .await
        {
            serde_json::from_slice(&body).unwrap_or_default()
        } else {
            Value::Null
        }
    }
}
