use reqwest::header;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

pub(super) struct Provider {
    pub(super) origin: &'static str,
    // Cooldown after HTTP 429.
    retry_at: Mutex<Instant>,
    // Earliest start of the next request. Requests reserve a slot here, so the
    // quote, chart and list workers cannot fire at the same moment.
    next_at: Mutex<Instant>,
    // Minimum spacing between request starts (zero = unlimited).
    gap: Duration,
    // Consecutive 429s. Reset by a successful response.
    strikes: AtomicU32,
}

impl Provider {
    pub(super) fn new(origin: &'static str) -> Self {
        Self::spaced(origin, Duration::ZERO)
    }

    pub(super) fn spaced(origin: &'static str, gap: Duration) -> Self {
        Self {
            origin,
            retry_at: Mutex::new(Instant::now()),
            next_at: Mutex::new(Instant::now()),
            gap,
            strikes: AtomicU32::new(0),
        }
    }

    pub(super) fn ready(&self) -> bool {
        Instant::now() >= *self.retry_at.lock().unwrap()
    }

    // Reserve the next request slot. None means the provider is cooling down or
    // the slot is further away than `patience`. Callers treat None as "no data".
    pub(super) fn reserve(&self, patience: Duration) -> Option<Instant> {
        let now = Instant::now();
        if now < *self.retry_at.lock().unwrap() {
            return None;
        }
        let mut next = self.next_at.lock().unwrap();
        let start = (*next).max(now);
        if start - now > patience {
            return None;
        }
        *next = start + self.gap;
        Some(start)
    }

    pub(super) fn succeeded(&self) {
        self.strikes.store(0, Ordering::Relaxed);
    }

    pub(super) fn throttle(&self, retry_after: Option<&header::HeaderValue>, what: &str) {
        let header = retry_after
            .and_then(|value| value.to_str().ok())
            .and_then(|value| {
                value.parse::<u64>().ok().or_else(|| {
                    let delay = httpdate::parse_http_date(value)
                        .ok()?
                        .duration_since(SystemTime::now())
                        .ok()?;
                    Some(delay.as_secs() + u64::from(delay.subsec_nanos() != 0))
                })
            });
        let delay = self.backoff(header);
        diag!(
            "throttle origin={} what={what} header={header:?} pause_s={delay}",
            self.origin
        );
    }

    // A short or missing Retry-After must not turn into a retry loop: pause for
    // the larger of the header and a local 10, 20, 40, 80, 120 s ladder.
    pub(super) fn backoff(&self, header: Option<u64>) -> u64 {
        let strikes = self.strikes.fetch_add(1, Ordering::Relaxed).min(5);
        let local = (10u64 << strikes.min(4)).min(120);
        let delay = header.unwrap_or(60).max(local).clamp(1, 3600);
        let until = Instant::now() + Duration::from_secs(delay);
        let mut retry_at = self.retry_at.lock().unwrap();
        *retry_at = (*retry_at).max(until);
        delay
    }
}
