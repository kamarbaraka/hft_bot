use crate::config::PerformanceConfig;
use hft_execution::{config::ExecutionConfig, engine::ExecutionEngine, rpc::FakeRpc, signer::MockSigner, builder::TemplateBuilder};
use hft_risk::{config::RiskConfig, engine::RiskEngine};
use hft_strategy::types::{Action, Decision};
use tokio::sync::mpsc;
use tokio::time::{Duration, Instant};
use tracing::info;
use tokio::task::JoinHandle;

pub struct LoadTest {
    cfg: PerformanceConfig,
}

impl LoadTest {
    pub fn new(cfg: PerformanceConfig) -> Self {
        Self { cfg }
    }

    pub async fn run(&self) -> Result<(), Box<dyn std::error::Error>> {
        info!("Starting load test with concurrency={}", self.cfg.concurrency_level);
        let risk_cfg = RiskConfig {
            enabled: true,
            max_symbols: self.cfg.num_simulated_tokens,
            initial_balance: 1000000.0,
            max_pos_size_pct: 0.1,
            max_asset_exposure_pct: 0.4,
            max_total_exposure_pct: 0.8,
            circuit_breaker_drawdown_pct: 0.2,
            orders_per_sec: 1000,
            order_burst: 100,
            duplicate_window_ticks: 2,
            market_max_staleness_ms: 5000,
            queue_capacity: self.cfg.queue_capacity,
        };
        let risk_engine = RiskEngine::new(risk_cfg);
        let risk_handle = risk_engine.handle();
        let risk_join = risk_engine.spawn();

        let exec_cfg = ExecutionConfig {
            rpc_endpoints: vec![self.cfg.rpc_endpoint.clone()],
            queue_capacity: self.cfg.queue_capacity,
            max_retries: self.cfg.max_retries,
            timeout_ms: self.cfg.timeout_ms,
            backoff_min_ms: self.cfg.backoff_min_ms,
            backoff_max_ms: self.cfg.backoff_max_ms,
            confirm: false,
            max_inflight: self.cfg.concurrency_level,
            idempotency_cache: self.cfg.num_simulated_tokens * 2,
        };
        let exec_engine = ExecutionEngine::new(exec_cfg, FakeRpc::new(0), MockSigner, TemplateBuilder);
        let exec_handle = exec_engine.handle();
        let exec_join = exec_engine.spawn();

        let mut risk_sub = risk_handle.subscribe();
        let (exec_tx, exec_rx) = mpsc::channel(self.cfg.queue_capacity);
        exec_handle.attach_decision_source(exec_rx)?;

        tokio::spawn(async move {
            while let Ok(verdict) = risk_sub.recv().await {
                if let hft_risk::types::RiskVerdict::Approved(d) = verdict {
                    let _ = exec_tx.send(d).await;
                }
            }
        });

        let mut generators = Vec::new();
        let (decision_tx, decision_rx) = mpsc::channel(self.cfg.queue_capacity);
        risk_handle.attach_decision_source(decision_rx)?;

        let start_time = Instant::now();
        let duration = Duration::from_secs(self.cfg.test_duration_secs);

        for i in 0..self.cfg.concurrency_level {
            let tx = decision_tx.clone();
            let num_tokens = self.cfg.num_simulated_tokens;
            let gen_handle: JoinHandle<()> = tokio::spawn(async move {
                let mut count = 0;
                while start_time.elapsed() < duration {
                    let d = Decision {
                        ts: (start_time.elapsed().as_millis() as u64),
                        symbol: (count % num_tokens) as u32,
                        action: if count % 2 == 0 { Action::Buy } else { Action::Sell },
                        score: 0.8,
                        size_frac: 0.01,
                    };
                    if let Err(_) = tx.send(d).await {
                        break;
                    }
                    count += 1;
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            });
            generators.push(gen_handle);
        }

        for g in generators {
            let _ = g.await;
        }

        let total_time = start_time.elapsed();
        info!("Load test completed in {:?}", total_time);

        risk_join.abort();
        exec_join.abort();

        Ok(())
    }
}
