use hft_core::config::{Config, MapEnv};
use std::collections::HashMap;

#[test]
fn integration_config_loads_and_validates() {
    let mut m = HashMap::new();
    m.insert("HFT_MAX_POSITIONS", "16");
    m.insert("HFT_RISK_LIMIT_PCT", "0.02");
    m.insert("HFT_LOG_LEVEL", "DEBUG");
    m.insert("HFT_RING_BUFFER_CAPACITY", "32768");
    let env = MapEnv::new(&m);
    let cfg = Config::load_from_env(&env).unwrap();
    assert_eq!(cfg.max_positions, 16);
    assert_eq!(cfg.risk_limit_pct, 0.02);
    assert_eq!(cfg.ring_buffer_capacity, 32768);
}
