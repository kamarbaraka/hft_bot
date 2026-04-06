use hft_core::config::{Config, Env, MapEnv};
use hft_market_data::engine::MarketDataEngine;
use hft_signal::engine::SignalEngine;
use hft_strategy::engine::StrategyEngine;
use hft_risk::engine::RiskEngine;
use hft_execution::engine::ExecutionEngine;
use hft_execution::rpc::FakeRpc;
use hft_execution::signer::MockSigner;
use hft_execution::builder::TemplateBuilder;
use hft_persistence::engine::PersistenceEngine;
use hft_observability::engine::ObservabilityEngine;
use hft_wallet::engine::WalletEngine;
use hft_networking::engine::NetworkingEngine;

use tokio::sync::{broadcast, mpsc};
use std::sync::Arc;
use tokio::task::JoinHandle;
use std::collections::HashMap;

pub struct TestHarness {
    pub market_data: Option<MarketDataEngine>,
    pub signal: Option<SignalEngine>,
    pub strategy: Option<StrategyEngine>,
    pub risk: Option<RiskEngine>,
    pub execution: Option<ExecutionEngine<FakeRpc, MockSigner, TemplateBuilder>>,
    pub persistence: Option<PersistenceEngine>,
    pub observability: Option<ObservabilityEngine>,
    pub wallet: Option<WalletEngine>,
    pub networking: Option<NetworkingEngine>,
    
    pub handles: Vec<JoinHandle<()>>,
}

impl TestHarness {
    pub async fn new_with_defaults() -> Self {
        let mut m = HashMap::new();
        m.insert("HFT_MAX_POSITIONS", "8");
        m.insert("HFT_RISK_LIMIT_PCT", "0.05");
        m.insert("HFT_RING_BUFFER_CAPACITY", "1024");
        
        // Market Data
        m.insert("MD_WS_ENDPOINTS", "ws://localhost:8080");
        m.insert("MD_QUEUE_CAPACITY", "1024");
        
        // Signal
        m.insert("SIG_QUEUE_CAPACITY", "1024");
        
        // Strategy
        m.insert("STRAT_QUEUE_CAPACITY", "1024");
        m.insert("STRAT_MAX_SYMBOLS", "128");
        
        // Risk
        m.insert("RISK_QUEUE_CAPACITY", "1024");
        m.insert("RISK_MAX_SYMBOLS", "128");
        
        // Execution
        m.insert("EXE_RPC_ENDPOINTS", "http://localhost:8899");
        m.insert("EXE_QUEUE_CAPACITY", "1024");
        m.insert("EXE_IDEMPOTENCY_CACHE", "1024");
        
        // Networking
        m.insert("NETWORKING_RPC_ENDPOINTS", "http://localhost:8899");
        
        // Persistence
        m.insert("DATABASE_URL", "postgres://localhost/hft_bot");
        
        let kp = solana_sdk::signature::Keypair::new();
        let kp_base58 = bs58::encode(kp.to_bytes()).into_string();
        m.insert("WALLET_PRIVATE_KEY", &kp_base58);
        
        // Set all these in real env because StdEnv is being used by crates
        unsafe {
            for (k, v) in &m {
                std::env::set_var(k, v);
            }
            std::env::set_var("OBSERVABILITY_LOG_LEVEL", "INFO");
            std::env::set_var("OBSERVABILITY_LOG_FORMAT", "text");
            std::env::set_var("OBSERVABILITY_METRICS_ENABLED", "true");
        }
        
        // Use StdEnv since MapEnv is not implemented for individual crate Env traits
        let observability = {
            let obs_cfg = hft_observability::config::ObservabilityConfig::load_from_env().unwrap();
            let observability = hft_observability::engine::ObservabilityEngine::new(obs_cfg).unwrap();
            let _ = observability.init_telemetry();
            observability
        };

        let market_data = {
            let market_data_cfg = hft_market_data::config::MarketDataConfig::load_from_env(&hft_market_data::config::StdEnv).unwrap();
            hft_market_data::engine::MarketDataEngine::new(market_data_cfg)
        };

        let signal = {
            let signal_cfg = hft_signal::config::SignalConfig::load_from_env(&hft_signal::config::StdEnv).unwrap();
            hft_signal::engine::SignalEngine::new(signal_cfg)
        };

        let strategy = {
            let strategy_cfg = hft_strategy::config::StrategyConfig::load_from_env(&hft_strategy::config::StdEnv).unwrap();
            hft_strategy::engine::StrategyEngine::new(strategy_cfg)
        };

        let risk = {
            let risk_cfg = hft_risk::config::RiskConfig::load_from_env(&hft_risk::config::StdEnv).unwrap();
            hft_risk::engine::RiskEngine::new(risk_cfg)
        };
        
        let execution = {
            let exec_cfg = hft_execution::config::ExecutionConfig::load_from_env(&hft_execution::config::StdEnv).unwrap();
            let exec_rpc = hft_execution::rpc::FakeRpc::new(0);
            hft_execution::engine::ExecutionEngine::new(exec_cfg, exec_rpc, hft_execution::signer::MockSigner, hft_execution::builder::TemplateBuilder)
        };
        
        let persistence = {
            let persistence_cfg = hft_persistence::config::PersistenceConfig::load_from_env().unwrap();
            hft_persistence::engine::PersistenceEngine::new(persistence_cfg)
        };
        
        let wallet = {
            let wallet_cfg = hft_wallet::config::WalletConfig::load_from_env().unwrap();
            hft_wallet::engine::WalletEngine::new(wallet_cfg).unwrap()
        };
        
        let networking = {
            let net_cfg = hft_networking::config::NetworkingConfig::load_from_env().unwrap();
            hft_networking::engine::NetworkingEngine::new(net_cfg)
        };

        Self {
            market_data: Some(market_data),
            signal: Some(signal),
            strategy: Some(strategy),
            risk: Some(risk),
            execution: Some(execution),
            persistence: Some(persistence),
            observability: Some(observability),
            wallet: Some(wallet),
            networking: Some(networking),
            handles: Vec::new(),
        }
    }

    pub fn spawn_all(&mut self) {
        if let Some(o) = self.observability.take() { self.handles.push(o.spawn()); }
        if let Some(m) = self.market_data.take() { self.handles.push(m.spawn()); }
        if let Some(s) = self.signal.take() { self.handles.push(s.spawn()); }
        if let Some(st) = self.strategy.take() { self.handles.push(st.spawn()); }
        if let Some(r) = self.risk.take() { self.handles.push(r.spawn()); }
        if let Some(e) = self.execution.take() { self.handles.push(e.spawn()); }
        if let Some(p) = self.persistence.take() { self.handles.push(p.spawn()); }
        if let Some(w) = self.wallet.take() { self.handles.push(w.spawn()); }
        if let Some(n) = self.networking.take() { self.handles.push(n.spawn()); }
    }

    pub async fn shutdown(mut self) {
        for h in self.handles {
            h.abort();
        }
    }
}
