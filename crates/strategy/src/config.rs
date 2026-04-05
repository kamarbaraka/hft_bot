use crate::error::{Result, StrategyError};

#[derive(Debug, Clone, PartialEq)]
pub struct StrategyConfig {
    pub enabled: bool,
    pub mode: Mode,
    pub queue_capacity: usize,
    pub max_symbols: usize,
    pub w_vel: f64,
    pub w_acc: f64,
    pub w_z: f64,
    pub w_vol: f64,
    pub w_slip: f64,
    pub buy_threshold: f64,
    pub sell_threshold: f64,
    pub min_ticks_between_actions: u64,
    pub top_k: usize,
    pub size_per_score: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Live,
    Paper,
    Backtest,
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

const K_ENABLED: &str = "STRAT_ENABLED";
const K_MODE: &str = "STRAT_MODE";
const K_QUEUE_CAP: &str = "STRAT_QUEUE_CAPACITY";
const K_MAX_SYMBOLS: &str = "STRAT_MAX_SYMBOLS";
const K_W_VEL: &str = "STRAT_W_VEL";
const K_W_ACC: &str = "STRAT_W_ACC";
const K_W_Z: &str = "STRAT_W_Z";
const K_W_VOL: &str = "STRAT_W_VOL";
const K_W_SLIP: &str = "STRAT_W_SLIP";
const K_BUY_TH: &str = "STRAT_BUY_THRESHOLD";
const K_SELL_TH: &str = "STRAT_SELL_THRESHOLD";
const K_MIN_TICKS: &str = "STRAT_MIN_TICKS_BETWEEN_ACTIONS";
const K_TOP_K: &str = "STRAT_TOP_K";
const K_SIZE_PER_SCORE: &str = "STRAT_SIZE_PER_SCORE";

impl StrategyConfig {
    pub fn load_from_env<E: Env>(env: &E) -> Result<Self> {
        let enabled = env
            .get(K_ENABLED)
            .map(|s| parse_bool(K_ENABLED, &s))
            .transpose()?
            .unwrap_or(true);
        let mode = env
            .get(K_MODE)
            .as_deref()
            .and_then(|s| match s.to_ascii_uppercase().as_str() {
                "LIVE" => Some(Mode::Live),
                "PAPER" => Some(Mode::Paper),
                "BACKTEST" => Some(Mode::Backtest),
                _ => None,
            })
            .unwrap_or(Mode::Paper);
        let queue_capacity = env
            .get(K_QUEUE_CAP)
            .map(|s| parse_usize(K_QUEUE_CAP, &s))
            .transpose()?
            .unwrap_or(16_384);
        let max_symbols = env
            .get(K_MAX_SYMBOLS)
            .map(|s| parse_usize(K_MAX_SYMBOLS, &s))
            .transpose()?
            .unwrap_or(1024);
        let w_vel = env.get(K_W_VEL).map(|s| parse_f64(K_W_VEL, &s)).transpose()?.unwrap_or(1.0);
        let w_acc = env.get(K_W_ACC).map(|s| parse_f64(K_W_ACC, &s)).transpose()?.unwrap_or(0.5);
        let w_z = env.get(K_W_Z).map(|s| parse_f64(K_W_Z, &s)).transpose()?.unwrap_or(1.0);
        let w_vol = env.get(K_W_VOL).map(|s| parse_f64(K_W_VOL, &s)).transpose()?.unwrap_or(0.5);
        let w_slip = env.get(K_W_SLIP).map(|s| parse_f64(K_W_SLIP, &s)).transpose()?.unwrap_or(0.0);
        let buy_threshold = env.get(K_BUY_TH).map(|s| parse_f64(K_BUY_TH, &s)).transpose()?.unwrap_or(0.5);
        let sell_threshold = env.get(K_SELL_TH).map(|s| parse_f64(K_SELL_TH, &s)).transpose()?.unwrap_or(-0.5);
        let min_ticks_between_actions = env
            .get(K_MIN_TICKS)
            .map(|s| parse_u64(K_MIN_TICKS, &s))
            .transpose()?
            .unwrap_or(3);
        let top_k = env.get(K_TOP_K).map(|s| parse_usize(K_TOP_K, &s)).transpose()?.unwrap_or(8);
        let size_per_score = env
            .get(K_SIZE_PER_SCORE)
            .map(|s| parse_f64(K_SIZE_PER_SCORE, &s))
            .transpose()?
            .unwrap_or(0.1);
        let cfg = Self {
            enabled,
            mode,
            queue_capacity,
            max_symbols,
            w_vel,
            w_acc,
            w_z,
            w_vol,
            w_slip,
            buy_threshold,
            sell_threshold,
            min_ticks_between_actions,
            top_k,
            size_per_score,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if self.queue_capacity < 1024 || !is_power_of_two(self.queue_capacity) {
            return Err(StrategyError::Config(K_QUEUE_CAP));
        }
        if self.max_symbols < 16 || !is_power_of_two(self.max_symbols) {
            return Err(StrategyError::Config(K_MAX_SYMBOLS));
        }
        if self.buy_threshold <= self.sell_threshold {
            return Err(StrategyError::Config("STRAT thresholds invalid"));
        }
        if self.min_ticks_between_actions == 0 {
            return Err(StrategyError::Config(K_MIN_TICKS));
        }
        if self.top_k == 0 {
            return Err(StrategyError::Config(K_TOP_K));
        }
        if self.size_per_score <= 0.0 {
            return Err(StrategyError::Config(K_SIZE_PER_SCORE));
        }
        Ok(())
    }
}

fn parse_bool(key: &'static str, s: &str) -> Result<bool> {
    match s.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(StrategyError::Config(key)),
    }
}
fn parse_usize(key: &'static str, s: &str) -> Result<usize> {
    s.parse::<usize>().map_err(|_| StrategyError::Config(key))
}
fn parse_u64(key: &'static str, s: &str) -> Result<u64> {
    s.parse::<u64>().map_err(|_| StrategyError::Config(key))
}
fn parse_f64(key: &'static str, s: &str) -> Result<f64> {
    s.parse::<f64>().map_err(|_| StrategyError::Config(key))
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
        let cfg = StrategyConfig::load_from_env(&env).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.mode as u8, Mode::Paper as u8);
        assert_eq!(cfg.queue_capacity, 16_384);
        assert_eq!(cfg.max_symbols, 1024);
    }
}
