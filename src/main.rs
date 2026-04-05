use hft_core::config::{Config, StdEnv};
use hft_core::telemetry::{init_logging, LogLevel};
use tracing::{error, info};

fn main() {
    let env = StdEnv;
    let cfg = match Config::load_from_env(&env) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("CONFIG_ERROR {}", e);
            std::process::exit(2);
        }
    };
    if let Err(e) = init_logging(cfg.log_level) {
        eprintln!("LOG_INIT_ERROR {}", e);
        std::process::exit(2);
    }
    info!("core module initialized");
    info!(
        max_positions = cfg.max_positions,
        risk_limit_pct = cfg.risk_limit_pct
    );
    if cfg.metrics_enabled {
        info!("metrics enabled");
    }
}
