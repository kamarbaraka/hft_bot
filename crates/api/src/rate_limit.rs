use axum::http::StatusCode;
use dashmap::DashMap;
use std::time::{Instant, Duration};

#[derive(Clone)]
pub struct RateLimiter {
    inner: DashMap<String, Bucket>,
    rate_per_sec: u32,
    burst: u32,
}

#[derive(Clone)]
struct Bucket {
    tokens: u32,
    last_refill: Instant,
}

impl RateLimiter {
    pub fn new(rate_per_sec: u32, burst: u32) -> Self {
        Self { inner: DashMap::new(), rate_per_sec, burst }
    }
    pub fn check(&self, key: &str) -> Result<(), StatusCode> {
        let now = Instant::now();
        let mut entry = self.inner.entry(key.to_string()).or_insert(Bucket { tokens: self.burst, last_refill: now });
        let elapsed = now.duration_since(entry.last_refill);
        if elapsed >= Duration::from_secs(1) {
            let add = (elapsed.as_secs() as u32) * self.rate_per_sec;
            entry.tokens = (entry.tokens.saturating_add(add)).min(self.burst);
            entry.last_refill = now;
        }
        if entry.tokens == 0 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        entry.tokens -= 1;
        Ok(())
    }
}
