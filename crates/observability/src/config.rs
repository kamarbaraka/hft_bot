use crate::error::{ObservabilityError, Result};
use std::env;

#[derive(Debug, Clone)]
pub struct ObservabilityConfig {
    pub log_level: String,
    pub log_format: String, // "json" or "text"
    pub metrics_flush_interval_ms: u64,
    pub metrics_buffer_size: usize,
    pub metrics_enabled: bool,
}

impl ObservabilityConfig {
    pub fn load_from_env() -> Result<Self> {
        let log_level = env::var("OBSERVABILITY_LOG_LEVEL")
            .unwrap_or_else(|_| "INFO".to_string());
        let log_format = env::var("OBSERVABILITY_LOG_FORMAT")
            .unwrap_or_else(|_| "json".to_string());
        let metrics_flush_interval_ms = env::var("OBSERVABILITY_METRICS_FLUSH_INTERVAL_MS")
            .ok().and_then(|s| s.parse().ok()).unwrap_or(5000);
        let metrics_buffer_size = env::var("OBSERVABILITY_METRICS_BUFFER_SIZE")
            .ok().and_then(|s| s.parse().ok()).unwrap_or(65536);
        let metrics_enabled = env::var("OBSERVABILITY_METRICS_ENABLED")
            .ok().map(|s| s == "true").unwrap_or(true);

        let cfg = Self {
            log_level,
            log_format,
            metrics_flush_interval_ms,
            metrics_buffer_size,
            metrics_enabled,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if self.metrics_buffer_size == 0 {
            return Err(ObservabilityError::Config("Metrics buffer size must be > 0"));
        }
        Ok(())
    }
}
