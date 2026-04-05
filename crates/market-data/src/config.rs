use crate::error::{MarketDataError, Result};

#[derive(Debug, Clone, PartialEq)]
pub struct MarketDataConfig {
    pub ws_endpoints: Vec<String>,
    pub rpc_endpoints: Vec<String>,
    pub heartbeat_ms: u64,
    pub reconnect_min_ms: u64,
    pub reconnect_max_ms: u64,
    pub queue_capacity: usize,
    pub enable_rpc_fallback: bool,
    pub subscribe_symbols: Vec<String>,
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

const K_WS_ENDPOINTS: &str = "MD_WS_ENDPOINTS";
const K_RPC_ENDPOINTS: &str = "MD_RPC_ENDPOINTS";
const K_HEARTBEAT_MS: &str = "MD_HEARTBEAT_MS";
const K_RECONNECT_MIN_MS: &str = "MD_RECONNECT_MIN_MS";
const K_RECONNECT_MAX_MS: &str = "MD_RECONNECT_MAX_MS";
const K_QUEUE_CAPACITY: &str = "MD_QUEUE_CAPACITY";
const K_ENABLE_RPC_FALLBACK: &str = "MD_ENABLE_RPC_FALLBACK";
const K_SUBSCRIBE_SYMBOLS: &str = "MD_SUBSCRIBE_SYMBOLS";

impl MarketDataConfig {
    pub fn load_from_env<E: Env>(env: &E) -> Result<Self> {
        let ws_endpoints = env
            .get(K_WS_ENDPOINTS)
            .map(parse_csv)
            .unwrap_or_default();
        let rpc_endpoints = env
            .get(K_RPC_ENDPOINTS)
            .map(parse_csv)
            .unwrap_or_default();
        if ws_endpoints.is_empty() && rpc_endpoints.is_empty() {
            return Err(MarketDataError::Init("no endpoints configured"));
        }
        let heartbeat_ms = env
            .get(K_HEARTBEAT_MS)
            .map(|s| parse_u64(K_HEARTBEAT_MS, &s))
            .transpose()?
            .unwrap_or(5_000);
        let reconnect_min_ms = env
            .get(K_RECONNECT_MIN_MS)
            .map(|s| parse_u64(K_RECONNECT_MIN_MS, &s))
            .transpose()?
            .unwrap_or(100);
        let reconnect_max_ms = env
            .get(K_RECONNECT_MAX_MS)
            .map(|s| parse_u64(K_RECONNECT_MAX_MS, &s))
            .transpose()?
            .unwrap_or(2_000);
        let queue_capacity = env
            .get(K_QUEUE_CAPACITY)
            .map(|s| parse_usize(K_QUEUE_CAPACITY, &s))
            .transpose()?
            .unwrap_or(65_536);
        let enable_rpc_fallback = env
            .get(K_ENABLE_RPC_FALLBACK)
            .map(|s| parse_bool(K_ENABLE_RPC_FALLBACK, &s))
            .transpose()?
            .unwrap_or(true);
        let subscribe_symbols = env
            .get(K_SUBSCRIBE_SYMBOLS)
            .map(parse_csv)
            .unwrap_or_default();
        let cfg = Self {
            ws_endpoints,
            rpc_endpoints,
            heartbeat_ms,
            reconnect_min_ms,
            reconnect_max_ms,
            queue_capacity,
            enable_rpc_fallback,
            subscribe_symbols,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if self.queue_capacity < 1024 || !is_power_of_two(self.queue_capacity) {
            return Err(MarketDataError::InvalidData("MD_QUEUE_CAPACITY must be power-of-two and >= 1024"));
        }
        if self.heartbeat_ms == 0 {
            return Err(MarketDataError::InvalidData("MD_HEARTBEAT_MS must be > 0"));
        }
        if self.reconnect_min_ms == 0 || self.reconnect_max_ms < self.reconnect_min_ms {
            return Err(MarketDataError::InvalidData("invalid reconnect backoff window"));
        }
        Ok(())
    }
}

fn parse_csv(s: String) -> Vec<String> {
    s.split(',')
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

fn parse_bool(key: &'static str, s: &str) -> Result<bool> {
    match s.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(MarketDataError::InvalidData(key)),
    }
}

fn parse_u64(key: &'static str, s: &str) -> Result<u64> {
    s.parse::<u64>()
        .map_err(|_| MarketDataError::InvalidData(key))
}

fn parse_usize(key: &'static str, s: &str) -> Result<usize> {
    s.parse::<usize>()
        .map_err(|_| MarketDataError::InvalidData(key))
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

    fn base_env() -> MapEnv {
        let mut m = std::collections::HashMap::new();
        m.insert(K_WS_ENDPOINTS, "wss://x, wss://y");
        m.insert(K_QUEUE_CAPACITY, "16384");
        MapEnv(m)
    }

    #[test]
    fn valid_config() {
        let cfg = MarketDataConfig::load_from_env(&base_env()).unwrap();
        assert_eq!(cfg.ws_endpoints.len(), 2);
        assert_eq!(cfg.queue_capacity, 16384);
        assert_eq!(cfg.enable_rpc_fallback, true);
    }

    #[test]
    fn invalid_capacity() {
        let mut env = base_env();
        env.0.insert(K_QUEUE_CAPACITY, "1000");
        let err = MarketDataConfig::load_from_env(&env).err().unwrap();
        match err {
            MarketDataError::InvalidData(_) => {}
            _ => panic!(),
        }
    }
}
