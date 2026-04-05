use crate::error::{NetworkingError, Result};
use std::env;

#[derive(Debug, Clone)]
pub struct NetworkingConfig {
    pub rpc_endpoints: Vec<String>,
    pub request_timeout_ms: u64,
    pub max_retries: u32,
    pub backoff_min_ms: u64,
    pub backoff_max_ms: u64,
    pub health_check_interval_ms: u64,
    pub failure_threshold: u32,
    pub cooldown_ms: u64,
}

impl NetworkingConfig {
    pub fn load_from_env() -> Result<Self> {
        let rpc_endpoints_str = env::var("NETWORKING_RPC_ENDPOINTS")
            .map_err(|_| NetworkingError::Config("NETWORKING_RPC_ENDPOINTS missing"))?;
        let rpc_endpoints: Vec<String> = rpc_endpoints_str
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        
        if rpc_endpoints.is_empty() {
            return Err(NetworkingError::Config("No RPC endpoints provided"));
        }

        let request_timeout_ms = env::var("NETWORKING_REQUEST_TIMEOUT_MS")
            .ok().and_then(|s| s.parse().ok()).unwrap_or(2000);
        let max_retries = env::var("NETWORKING_MAX_RETRIES")
            .ok().and_then(|s| s.parse().ok()).unwrap_or(3);
        let backoff_min_ms = env::var("NETWORKING_BACKOFF_MIN_MS")
            .ok().and_then(|s| s.parse().ok()).unwrap_or(10);
        let backoff_max_ms = env::var("NETWORKING_BACKOFF_MAX_MS")
            .ok().and_then(|s| s.parse().ok()).unwrap_or(500);
        let health_check_interval_ms = env::var("NETWORKING_HEALTH_CHECK_INTERVAL_MS")
            .ok().and_then(|s| s.parse().ok()).unwrap_or(30000);
        let failure_threshold = env::var("NETWORKING_FAILURE_THRESHOLD")
            .ok().and_then(|s| s.parse().ok()).unwrap_or(3);
        let cooldown_ms = env::var("NETWORKING_COOLDOWN_MS")
            .ok().and_then(|s| s.parse().ok()).unwrap_or(60000);

        let cfg = Self {
            rpc_endpoints,
            request_timeout_ms,
            max_retries,
            backoff_min_ms,
            backoff_max_ms,
            health_check_interval_ms,
            failure_threshold,
            cooldown_ms,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if self.rpc_endpoints.is_empty() {
            return Err(NetworkingError::Config("RPC pool cannot be empty"));
        }
        Ok(())
    }
}
