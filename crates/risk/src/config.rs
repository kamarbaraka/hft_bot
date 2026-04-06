use crate::error::{Result, RiskError};

#[derive(Debug, Clone, PartialEq)]
pub struct RiskConfig {
    pub enabled: bool,
    pub max_symbols: usize,
    pub max_pos_size_pct: f64,
    pub max_asset_exposure_pct: f64,
    pub max_total_exposure_pct: f64,
    pub orders_per_sec: u32,
    pub order_burst: u32,
    pub duplicate_window_ticks: u64,
    pub market_max_staleness_ms: u64,
    pub circuit_breaker_drawdown_pct: f64,
    pub initial_balance: f64,
    pub queue_capacity: usize,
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

const K_ENABLED: &str = "RISK_ENABLED";
const K_MAX_SYMBOLS: &str = "RISK_MAX_SYMBOLS";
const K_MAX_POS_SIZE: &str = "RISK_MAX_POS_SIZE_PCT";
const K_MAX_ASSET_EXP: &str = "RISK_MAX_ASSET_EXPOSURE_PCT";
const K_MAX_TOTAL_EXP: &str = "RISK_MAX_TOTAL_EXPOSURE_PCT";
const K_ORDERS_PER_SEC: &str = "RISK_ORDERS_PER_SEC";
const K_ORDER_BURST: &str = "RISK_ORDER_BURST";
const K_DUP_WINDOW: &str = "RISK_DUPLICATE_WINDOW_TICKS";
const K_STALE_MS: &str = "RISK_MARKET_MAX_STALENESS_MS";
const K_CB_DRAWDOWN: &str = "RISK_CIRCUIT_BREAKER_DRAWDOWN_PCT";
const K_INITIAL_BAL: &str = "RISK_INITIAL_BALANCE";
const K_QUEUE_CAP: &str = "RISK_QUEUE_CAPACITY";

impl Default for RiskConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_symbols: 1024,
            max_pos_size_pct: 0.1,
            max_asset_exposure_pct: 0.5,
            max_total_exposure_pct: 0.8,
            orders_per_sec: 10,
            order_burst: 10,
            duplicate_window_ticks: 2,
            market_max_staleness_ms: 5_000,
            circuit_breaker_drawdown_pct: 0.1,
            initial_balance: 10_000.0,
            queue_capacity: 8192,
        }
    }
}

impl RiskConfig {
    pub fn load_from_env<E: Env>(env: &E) -> Result<Self> {
        let enabled = env.get(K_ENABLED).map(|s| parse_bool(K_ENABLED, &s)).transpose()?.unwrap_or(true);
        let max_symbols = env.get(K_MAX_SYMBOLS).map(|s| parse_usize(K_MAX_SYMBOLS, &s)).transpose()?.unwrap_or(1024);
        let max_pos_size_pct = env.get(K_MAX_POS_SIZE).map(|s| parse_f64(K_MAX_POS_SIZE, &s)).transpose()?.unwrap_or(0.1);
        let max_asset_exposure_pct = env.get(K_MAX_ASSET_EXP).map(|s| parse_f64(K_MAX_ASSET_EXP, &s)).transpose()?.unwrap_or(0.5);
        let max_total_exposure_pct = env.get(K_MAX_TOTAL_EXP).map(|s| parse_f64(K_MAX_TOTAL_EXP, &s)).transpose()?.unwrap_or(0.8);
        let orders_per_sec = env.get(K_ORDERS_PER_SEC).map(|s| parse_u32(K_ORDERS_PER_SEC, &s)).transpose()?.unwrap_or(10);
        let order_burst = env.get(K_ORDER_BURST).map(|s| parse_u32(K_ORDER_BURST, &s)).transpose()?.unwrap_or(10);
        let duplicate_window_ticks = env.get(K_DUP_WINDOW).map(|s| parse_u64(K_DUP_WINDOW, &s)).transpose()?.unwrap_or(2);
        let market_max_staleness_ms = env.get(K_STALE_MS).map(|s| parse_u64(K_STALE_MS, &s)).transpose()?.unwrap_or(5_000);
        let circuit_breaker_drawdown_pct = env.get(K_CB_DRAWDOWN).map(|s| parse_f64(K_CB_DRAWDOWN, &s)).transpose()?.unwrap_or(0.1);
        let initial_balance = env.get(K_INITIAL_BAL).map(|s| parse_f64(K_INITIAL_BAL, &s)).transpose()?.unwrap_or(10_000.0);
        let queue_capacity = env.get(K_QUEUE_CAP).map(|s| parse_usize(K_QUEUE_CAP, &s)).transpose()?.unwrap_or(8_192);
        let cfg = Self {
            enabled,
            max_symbols,
            max_pos_size_pct,
            max_asset_exposure_pct,
            max_total_exposure_pct,
            orders_per_sec,
            order_burst,
            duplicate_window_ticks,
            market_max_staleness_ms,
            circuit_breaker_drawdown_pct,
            initial_balance,
            queue_capacity,
        };
        cfg.validate()?;
        Ok(cfg)
    }
    fn validate(&self) -> Result<()> {
        if self.max_symbols < 16 || !is_power_of_two(self.max_symbols) {
            return Err(RiskError::Config(K_MAX_SYMBOLS));
        }
        for (k, v) in [
            (K_MAX_POS_SIZE, self.max_pos_size_pct),
            (K_MAX_ASSET_EXP, self.max_asset_exposure_pct),
            (K_MAX_TOTAL_EXP, self.max_total_exposure_pct),
            (K_CB_DRAWDOWN, self.circuit_breaker_drawdown_pct),
        ] {
            if !(0.0..=1.0).contains(&v) || v <= 0.0 {
                return Err(RiskError::Config(k));
            }
        }
        if self.max_total_exposure_pct < self.max_asset_exposure_pct {
            return Err(RiskError::Config("RISK_TOTAL_LT_ASSET"));
        }
        if self.orders_per_sec == 0 || self.order_burst == 0 {
            return Err(RiskError::Config("RISK_ORDERS_PER_SEC_BURST"));
        }
        if self.queue_capacity < 1024 || !is_power_of_two(self.queue_capacity) {
            return Err(RiskError::Config(K_QUEUE_CAP));
        }
        if self.initial_balance <= 0.0 {
            return Err(RiskError::Config(K_INITIAL_BAL));
        }
        Ok(())
    }
}

fn parse_bool(key: &'static str, s: &str) -> Result<bool> {
    match s.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(RiskError::Config(key)),
    }
}
fn parse_usize(key: &'static str, s: &str) -> Result<usize> {
    s.parse::<usize>().map_err(|_| RiskError::Config(key))
}
fn parse_u32(key: &'static str, s: &str) -> Result<u32> {
    s.parse::<u32>().map_err(|_| RiskError::Config(key))
}
fn parse_u64(key: &'static str, s: &str) -> Result<u64> {
    s.parse::<u64>().map_err(|_| RiskError::Config(key))
}
fn parse_f64(key: &'static str, s: &str) -> Result<f64> {
    s.parse::<f64>().map_err(|_| RiskError::Config(key))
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
        let cfg = RiskConfig::load_from_env(&env).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.max_symbols, 1024);
    }
}
