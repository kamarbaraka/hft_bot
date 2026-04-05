use crate::error::{Result, SignalError};

#[derive(Debug, Clone, PartialEq)]
pub struct SignalConfig {
    pub price_ema_alpha: f64,
    pub return_ema_alpha: f64,
    pub var_beta: f64,
    pub z_upper: f64,
    pub z_lower: f64,
    pub min_ticks_between_signals: u64,
    pub queue_capacity: usize,
    pub max_stale_ms: u64,
    pub enabled: bool,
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

const K_PRICE_EMA_ALPHA: &str = "SIG_PRICE_EMA_ALPHA";
const K_RETURN_EMA_ALPHA: &str = "SIG_RETURN_EMA_ALPHA";
const K_VAR_BETA: &str = "SIG_VAR_BETA";
const K_Z_UPPER: &str = "SIG_Z_UPPER";
const K_Z_LOWER: &str = "SIG_Z_LOWER";
const K_MIN_TICKS_BETWEEN: &str = "SIG_MIN_TICKS_BETWEEN_SIGNALS";
const K_QUEUE_CAPACITY: &str = "SIG_QUEUE_CAPACITY";
const K_MAX_STALE_MS: &str = "SIG_MAX_STALE_MS";
const K_ENABLED: &str = "SIG_ENABLED";

impl SignalConfig {
    pub fn load_from_env<E: Env>(env: &E) -> Result<Self> {
        let price_ema_alpha = env
            .get(K_PRICE_EMA_ALPHA)
            .map(|s| parse_f64(K_PRICE_EMA_ALPHA, &s))
            .transpose()?
            .unwrap_or(0.2);
        let return_ema_alpha = env
            .get(K_RETURN_EMA_ALPHA)
            .map(|s| parse_f64(K_RETURN_EMA_ALPHA, &s))
            .transpose()?
            .unwrap_or(0.2);
        let var_beta = env
            .get(K_VAR_BETA)
            .map(|s| parse_f64(K_VAR_BETA, &s))
            .transpose()?
            .unwrap_or(0.2);
        let z_upper = env
            .get(K_Z_UPPER)
            .map(|s| parse_f64(K_Z_UPPER, &s))
            .transpose()?
            .unwrap_or(2.0);
        let z_lower = env
            .get(K_Z_LOWER)
            .map(|s| parse_f64(K_Z_LOWER, &s))
            .transpose()?
            .unwrap_or(-2.0);
        let min_ticks_between_signals = env
            .get(K_MIN_TICKS_BETWEEN)
            .map(|s| parse_u64(K_MIN_TICKS_BETWEEN, &s))
            .transpose()?
            .unwrap_or(10);
        let queue_capacity = env
            .get(K_QUEUE_CAPACITY)
            .map(|s| parse_usize(K_QUEUE_CAPACITY, &s))
            .transpose()?
            .unwrap_or(16_384);
        let max_stale_ms = env
            .get(K_MAX_STALE_MS)
            .map(|s| parse_u64(K_MAX_STALE_MS, &s))
            .transpose()?
            .unwrap_or(2_000);
        let enabled = env
            .get(K_ENABLED)
            .map(|s| parse_bool(K_ENABLED, &s))
            .transpose()?
            .unwrap_or(true);
        let cfg = Self {
            price_ema_alpha,
            return_ema_alpha,
            var_beta,
            z_upper,
            z_lower,
            min_ticks_between_signals,
            queue_capacity,
            max_stale_ms,
            enabled,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if !(0.0..=1.0).contains(&self.price_ema_alpha) || self.price_ema_alpha <= 0.0 {
            return Err(SignalError::Config(K_PRICE_EMA_ALPHA));
        }
        if !(0.0..=1.0).contains(&self.return_ema_alpha) || self.return_ema_alpha <= 0.0 {
            return Err(SignalError::Config(K_RETURN_EMA_ALPHA));
        }
        if !(0.0..=1.0).contains(&self.var_beta) || self.var_beta <= 0.0 {
            return Err(SignalError::Config(K_VAR_BETA));
        }
        if self.z_upper <= self.z_lower {
            return Err(SignalError::Config("SIG_Z_UPPER <= SIG_Z_LOWER"));
        }
        if self.min_ticks_between_signals == 0 {
            return Err(SignalError::Config(K_MIN_TICKS_BETWEEN));
        }
        if self.queue_capacity < 1024 || !is_power_of_two(self.queue_capacity) {
            return Err(SignalError::Config(K_QUEUE_CAPACITY));
        }
        if self.max_stale_ms == 0 {
            return Err(SignalError::Config(K_MAX_STALE_MS));
        }
        Ok(())
    }
}

fn parse_bool(key: &'static str, s: &str) -> Result<bool> {
    match s.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(SignalError::Config(key)),
    }
}
fn parse_usize(key: &'static str, s: &str) -> Result<usize> {
    s.parse::<usize>().map_err(|_| SignalError::Config(key))
}
fn parse_u64(key: &'static str, s: &str) -> Result<u64> {
    s.parse::<u64>().map_err(|_| SignalError::Config(key))
}
fn parse_f64(key: &'static str, s: &str) -> Result<f64> {
    s.parse::<f64>().map_err(|_| SignalError::Config(key))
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
    fn defaults_ok() {
        let env = MapEnv(std::collections::HashMap::new());
        let cfg = SignalConfig::load_from_env(&env).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.queue_capacity, 16_384);
    }

    #[test]
    fn invalid_upper_lower() {
        let mut map = std::collections::HashMap::new();
        map.insert("SIG_Z_UPPER", "-1.0");
        map.insert("SIG_Z_LOWER", "1.0");
        let env = MapEnv(map);
        assert!(SignalConfig::load_from_env(&env).is_err());
    }
}
