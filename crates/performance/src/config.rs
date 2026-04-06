use serde::Deserialize;
use std::env;
use hft_core::error::CoreError;

#[derive(Debug, Clone, Deserialize)]
pub struct PerformanceConfig {
    pub concurrency_level: usize,
    pub num_simulated_tokens: usize,
    pub test_duration_secs: u64,
    pub latency_threshold_ms: u64,
    pub rpc_endpoint: String,
    pub buffer_size: usize,
    pub queue_capacity: usize,
    pub max_retries: u32,
    pub timeout_ms: u64,
    pub backoff_min_ms: u64,
    pub backoff_max_ms: u64,
}

impl PerformanceConfig {
    pub fn from_env() -> Result<Self, CoreError> {
        dotenvy::dotenv().ok();
        let concurrency_level = env::var("PERF_CONCURRENCY_LEVEL")
            .unwrap_or_else(|_| "100".to_string())
            .parse::<usize>()
            .map_err(|_| CoreError::ConfigInvalid { key: "PERF_CONCURRENCY_LEVEL", message: "expected usize".to_string() })?;
        let num_simulated_tokens = env::var("PERF_NUM_SIMULATED_TOKENS")
            .unwrap_or_else(|_| "1000".to_string())
            .parse::<usize>()
            .map_err(|_| CoreError::ConfigInvalid { key: "PERF_NUM_SIMULATED_TOKENS", message: "expected usize".to_string() })?;
        let test_duration_secs = env::var("PERF_TEST_DURATION_SECS")
            .unwrap_or_else(|_| "30".to_string())
            .parse::<u64>()
            .map_err(|_| CoreError::ConfigInvalid { key: "PERF_TEST_DURATION_SECS", message: "expected u64".to_string() })?;
        let latency_threshold_ms = env::var("PERF_LATENCY_THRESHOLD_MS")
            .unwrap_or_else(|_| "50".to_string())
            .parse::<u64>()
            .map_err(|_| CoreError::ConfigInvalid { key: "PERF_LATENCY_THRESHOLD_MS", message: "expected u64".to_string() })?;
        let rpc_endpoint = env::var("PERF_RPC_ENDPOINT").unwrap_or_else(|_| "http://localhost:8899".to_string());
        let buffer_size = env::var("PERF_BUFFER_SIZE")
            .unwrap_or_else(|_| "1048576".to_string())
            .parse::<usize>()
            .map_err(|_| CoreError::ConfigInvalid { key: "PERF_BUFFER_SIZE", message: "expected usize".to_string() })?;
        let queue_capacity = env::var("PERF_QUEUE_CAPACITY")
            .unwrap_or_else(|_| "4096".to_string())
            .parse::<usize>()
            .map_err(|_| CoreError::ConfigInvalid { key: "PERF_QUEUE_CAPACITY", message: "expected usize".to_string() })?;
        let max_retries = env::var("PERF_MAX_RETRIES")
            .unwrap_or_else(|_| "3".to_string())
            .parse::<u32>()
            .map_err(|_| CoreError::ConfigInvalid { key: "PERF_MAX_RETRIES", message: "expected u32".to_string() })?;
        let timeout_ms = env::var("PERF_TIMEOUT_MS")
            .unwrap_or_else(|_| "1000".to_string())
            .parse::<u64>()
            .map_err(|_| CoreError::ConfigInvalid { key: "PERF_TIMEOUT_MS", message: "expected u64".to_string() })?;
        let backoff_min_ms = env::var("PERF_BACKOFF_MIN_MS")
            .unwrap_or_else(|_| "10".to_string())
            .parse::<u64>()
            .map_err(|_| CoreError::ConfigInvalid { key: "PERF_BACKOFF_MIN_MS", message: "expected u64".to_string() })?;
        let backoff_max_ms = env::var("PERF_BACKOFF_MAX_MS")
            .unwrap_or_else(|_| "100".to_string())
            .parse::<u64>()
            .map_err(|_| CoreError::ConfigInvalid { key: "PERF_BACKOFF_MAX_MS", message: "expected u64".to_string() })?;
        let cfg = Self {
            concurrency_level,
            num_simulated_tokens,
            test_duration_secs,
            latency_threshold_ms,
            rpc_endpoint,
            buffer_size,
            queue_capacity,
            max_retries,
            timeout_ms,
            backoff_min_ms,
            backoff_max_ms,
        };
        if cfg.concurrency_level == 0 {
            return Err(CoreError::ConfigInvalid { key: "PERF_CONCURRENCY_LEVEL", message: "must be >= 1".to_string() });
        }
        if cfg.num_simulated_tokens == 0 {
            return Err(CoreError::ConfigInvalid { key: "PERF_NUM_SIMULATED_TOKENS", message: "must be >= 1".to_string() });
        }
        Ok(cfg)
    }
}
