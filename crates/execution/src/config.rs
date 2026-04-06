use crate::error::{ExecutionError, Result};

#[derive(Debug, Clone, PartialEq)]
pub struct ExecutionConfig {
    pub rpc_endpoints: Vec<String>,
    pub queue_capacity: usize,
    pub max_retries: u32,
    pub timeout_ms: u64,
    pub backoff_min_ms: u64,
    pub backoff_max_ms: u64,
    pub confirm: bool,
    pub max_inflight: usize,
    pub idempotency_cache: usize,
}

pub trait Env {
    fn get(&self, key: &str) -> Option<String>;
}

pub struct StdEnv;
impl Env for StdEnv {
    fn get(&self, key: &str) -> Option<String> {
        std::env::var(key).ok()
    }
}

const K_RPC_ENDPOINTS: &str = "EXE_RPC_ENDPOINTS";
const K_QUEUE_CAP: &str = "EXE_QUEUE_CAPACITY";
const K_MAX_RETRIES: &str = "EXE_MAX_RETRIES";
const K_TIMEOUT_MS: &str = "EXE_TIMEOUT_MS";
const K_BACKOFF_MIN_MS: &str = "EXE_BACKOFF_MIN_MS";
const K_BACKOFF_MAX_MS: &str = "EXE_BACKOFF_MAX_MS";
const K_CONFIRM: &str = "EXE_CONFIRM";
const K_MAX_INFLIGHT: &str = "EXE_MAX_INFLIGHT";
const K_IDEMPOTENCY_CACHE: &str = "EXE_IDEMPOTENCY_CACHE";

impl Default for ExecutionConfig {
    fn default() -> Self {
        Self {
            rpc_endpoints: vec!["http://localhost:8899".to_string()],
            queue_capacity: 4096,
            max_retries: 3,
            timeout_ms: 1500,
            backoff_min_ms: 50,
            backoff_max_ms: 1000,
            confirm: true,
            max_inflight: 64,
            idempotency_cache: 8192,
        }
    }
}

impl ExecutionConfig {
    pub fn load_from_env<E: Env>(env: &E) -> Result<Self> {
        let rpc_endpoints = env.get(K_RPC_ENDPOINTS).map(parse_csv).unwrap_or_default();
        if rpc_endpoints.is_empty() {
            return Err(ExecutionError::Config(K_RPC_ENDPOINTS));
        }
        let queue_capacity = env.get(K_QUEUE_CAP).map(|s| parse_usize(K_QUEUE_CAP, &s)).transpose()?.unwrap_or(4096);
        let max_retries = env.get(K_MAX_RETRIES).map(|s| parse_u32(K_MAX_RETRIES, &s)).transpose()?.unwrap_or(3);
        let timeout_ms = env.get(K_TIMEOUT_MS).map(|s| parse_u64(K_TIMEOUT_MS, &s)).transpose()?.unwrap_or(1500);
        let backoff_min_ms = env.get(K_BACKOFF_MIN_MS).map(|s| parse_u64(K_BACKOFF_MIN_MS, &s)).transpose()?.unwrap_or(50);
        let backoff_max_ms = env.get(K_BACKOFF_MAX_MS).map(|s| parse_u64(K_BACKOFF_MAX_MS, &s)).transpose()?.unwrap_or(1000);
        let confirm = env.get(K_CONFIRM).map(|s| parse_bool(K_CONFIRM, &s)).transpose()?.unwrap_or(true);
        let max_inflight = env.get(K_MAX_INFLIGHT).map(|s| parse_usize(K_MAX_INFLIGHT, &s)).transpose()?.unwrap_or(64);
        let idempotency_cache = env.get(K_IDEMPOTENCY_CACHE).map(|s| parse_usize(K_IDEMPOTENCY_CACHE, &s)).transpose()?.unwrap_or(8192);
        let cfg = Self {
            rpc_endpoints,
            queue_capacity,
            max_retries,
            timeout_ms,
            backoff_min_ms,
            backoff_max_ms,
            confirm,
            max_inflight,
            idempotency_cache,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if self.queue_capacity < 1024 || !is_power_of_two(self.queue_capacity) {
            return Err(ExecutionError::Config(K_QUEUE_CAP));
        }
        if self.backoff_min_ms == 0 || self.backoff_max_ms < self.backoff_min_ms {
            return Err(ExecutionError::Config("EXE_BACKOFF_WINDOW"));
        }
        if self.max_inflight == 0 {
            return Err(ExecutionError::Config(K_MAX_INFLIGHT));
        }
        if self.idempotency_cache < 1024 || !is_power_of_two(self.idempotency_cache) {
            return Err(ExecutionError::Config(K_IDEMPOTENCY_CACHE));
        }
        Ok(())
    }
}

fn parse_csv(s: String) -> Vec<String> {
    s.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}
fn parse_usize(key: &'static str, s: &str) -> Result<usize> {
    s.parse::<usize>().map_err(|_| ExecutionError::Config(key))
}
fn parse_u32(key: &'static str, s: &str) -> Result<u32> {
    s.parse::<u32>().map_err(|_| ExecutionError::Config(key))
}
fn parse_u64(key: &'static str, s: &str) -> Result<u64> {
    s.parse::<u64>().map_err(|_| ExecutionError::Config(key))
}
fn parse_bool(key: &'static str, s: &str) -> Result<bool> {
    match s.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(ExecutionError::Config(key)),
    }
}
fn is_power_of_two(v: usize) -> bool {
    v != 0 && (v & (v - 1)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MapEnv(std::collections::HashMap<&'static str, &'static str>);
    impl Env for MapEnv {
        fn get(&self, key: &str) -> Option<String> {
            self.0.get(key).copied().map(|s| s.to_string())
        }
    }

    #[test]
    fn valid_cfg() {
        let mut m = std::collections::HashMap::new();
        m.insert(K_RPC_ENDPOINTS, "https://a,https://b");
        m.insert(K_QUEUE_CAP, "4096");
        let env = MapEnv(m);
        let cfg = ExecutionConfig::load_from_env(&env).unwrap();
        assert_eq!(cfg.rpc_endpoints.len(), 2);
        assert_eq!(cfg.queue_capacity, 4096);
    }
}
