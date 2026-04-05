use crate::error::{CoreError, Result};
use crate::telemetry::LogLevel;

#[repr(C, align(64))]
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub max_positions: u8,
    pub risk_limit_pct: f64,
    pub log_level: LogLevel,
    pub rpc_endpoints: Vec<String>,
    pub metrics_enabled: bool,
    pub ring_buffer_capacity: u32,
    pub environment: String,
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

pub struct MapEnv<'a> {
    inner: &'a std::collections::HashMap<&'a str, &'a str>,
}
impl<'a> MapEnv<'a> {
    pub fn new(inner: &'a std::collections::HashMap<&'a str, &'a str>) -> Self {
        Self { inner }
    }
}
impl<'a> Env for MapEnv<'a> {
    fn get(&self, key: &str) -> Option<String> {
        self.inner.get(key).map(|s| s.to_string())
    }
}

const K_MAX_POSITIONS: &str = "HFT_MAX_POSITIONS";
const K_RISK_LIMIT: &str = "HFT_RISK_LIMIT_PCT";
const K_LOG_LEVEL: &str = "HFT_LOG_LEVEL";
const K_RPC_ENDPOINTS: &str = "HFT_RPC_ENDPOINTS";
const K_METRICS_ENABLED: &str = "HFT_METRICS_ENABLED";
const K_RING_BUFFER_CAPACITY: &str = "HFT_RING_BUFFER_CAPACITY";
const K_ENVIRONMENT: &str = "HFT_ENV";

impl Config {
    pub fn load_from_env<E: Env>(env: &E) -> Result<Self> {
        let max_positions = parse_required_u8(env, K_MAX_POSITIONS)?;
        let risk_limit_pct = parse_required_f64(env, K_RISK_LIMIT)?;
        let log_level = env
            .get(K_LOG_LEVEL)
            .and_then(|s| LogLevel::from_str(&s))
            .unwrap_or(LogLevel::Info);
        let rpc_endpoints = env
            .get(K_RPC_ENDPOINTS)
            .map(|s| {
                s.split(',')
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(Vec::new);
        let metrics_enabled = env
            .get(K_METRICS_ENABLED)
            .map(|s| parse_bool(K_METRICS_ENABLED, &s))
            .transpose()?
            .unwrap_or(false);
        let ring_buffer_capacity = env
            .get(K_RING_BUFFER_CAPACITY)
            .map(|s| parse_u32(K_RING_BUFFER_CAPACITY, &s))
            .transpose()?
            .unwrap_or(65536);
        let environment = env
            .get(K_ENVIRONMENT)
            .unwrap_or_else(|| "dev".to_string());
        let cfg = Self {
            max_positions,
            risk_limit_pct,
            log_level,
            rpc_endpoints,
            metrics_enabled,
            ring_buffer_capacity,
            environment,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if self.max_positions == 0 {
            return Err(CoreError::ConfigInvalid {
                key: K_MAX_POSITIONS,
                message: "must be >= 1".to_string(),
            });
        }
        if !(0.0..=1.0).contains(&self.risk_limit_pct) || self.risk_limit_pct <= 0.0 {
            return Err(CoreError::ConfigInvalid {
                key: K_RISK_LIMIT,
                message: "must be in (0,1]".to_string(),
            });
        }
        if self.ring_buffer_capacity < 1024 || !is_power_of_two(self.ring_buffer_capacity) {
            return Err(CoreError::ConfigInvalid {
                key: K_RING_BUFFER_CAPACITY,
                message: "must be power-of-two and >= 1024".to_string(),
            });
        }
        Ok(())
    }
}

fn parse_required_u8<E: Env>(env: &E, key: &'static str) -> Result<u8> {
    match env.get(key) {
        Some(v) => parse_u8(key, &v),
        None => Err(CoreError::ConfigMissing { key }),
    }
}

fn parse_required_f64<E: Env>(env: &E, key: &'static str) -> Result<f64> {
    match env.get(key) {
        Some(v) => parse_f64(key, &v),
        None => Err(CoreError::ConfigMissing { key }),
    }
}

fn parse_bool(key: &'static str, s: &str) -> Result<bool> {
    match s.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(CoreError::ConfigInvalid {
            key,
            message: "expected boolean".to_string(),
        }),
    }
}

fn parse_u8(key: &'static str, s: &str) -> Result<u8> {
    s.parse::<u8>().map_err(|_| CoreError::ConfigInvalid {
        key,
        message: "expected u8".to_string(),
    })
}

fn parse_u32(key: &'static str, s: &str) -> Result<u32> {
    s.parse::<u32>().map_err(|_| CoreError::ConfigInvalid {
        key,
        message: "expected u32".to_string(),
    })
}

fn parse_f64(key: &'static str, s: &str) -> Result<f64> {
    s.parse::<f64>().map_err(|_| CoreError::ConfigInvalid {
        key,
        message: "expected f64".to_string(),
    })
}

fn is_power_of_two(v: u32) -> bool {
    v != 0 && (v & (v - 1)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn base_env() -> HashMap<&'static str, &'static str> {
        let mut m = HashMap::new();
        m.insert(K_MAX_POSITIONS, "8");
        m.insert(K_RISK_LIMIT, "0.05");
        m
    }

    #[test]
    fn valid_config_defaults() {
        let m = base_env();
        let env = MapEnv::new(&m);
        let cfg = Config::load_from_env(&env).unwrap();
        assert_eq!(cfg.max_positions, 8);
        assert_eq!(cfg.risk_limit_pct, 0.05);
        assert_eq!(cfg.log_level, LogLevel::Info);
        assert_eq!(cfg.ring_buffer_capacity, 65536);
        assert_eq!(cfg.metrics_enabled, false);
    }

    #[test]
    fn missing_field_error() {
        let mut m = HashMap::new();
        m.insert(K_MAX_POSITIONS, "4");
        let env = MapEnv::new(&m);
        let err = Config::load_from_env(&env).err().unwrap();
        match err {
            CoreError::ConfigMissing { key } => assert_eq!(key, K_RISK_LIMIT),
            _ => panic!("unexpected error"),
        }
    }

    #[test]
    fn invalid_type_error() {
        let mut m = base_env();
        m.insert(K_RISK_LIMIT, "abc");
        let env = MapEnv::new(&m);
        let err = Config::load_from_env(&env).err().unwrap();
        match err {
            CoreError::ConfigInvalid { key, .. } => assert_eq!(key, K_RISK_LIMIT),
            _ => panic!("unexpected error"),
        }
    }

    #[test]
    fn invalid_ring_buffer_capacity() {
        let mut m = base_env();
        m.insert(K_RING_BUFFER_CAPACITY, "1000");
        let env = MapEnv::new(&m);
        let err = Config::load_from_env(&env).err().unwrap();
        match err {
            CoreError::ConfigInvalid { key, .. } => assert_eq!(key, K_RING_BUFFER_CAPACITY),
            _ => panic!("unexpected error"),
        }
    }

    #[test]
    fn parse_endpoints_and_metrics() {
        let mut m = base_env();
        m.insert(K_RPC_ENDPOINTS, "https://a, https://b , ,");
        m.insert(K_METRICS_ENABLED, "true");
        let env = MapEnv::new(&m);
        let cfg = Config::load_from_env(&env).unwrap();
        assert_eq!(cfg.rpc_endpoints.len(), 2);
        assert!(cfg.metrics_enabled);
    }
}
