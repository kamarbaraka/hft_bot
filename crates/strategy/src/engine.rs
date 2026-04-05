use crate::compute::{score_signal, PerSymbolState, ScoreParams};
use crate::config::StrategyConfig;
use crate::error::{Result, StrategyError};
use crate::types::Decision;
use hft_core::metrics;
use hft_signal::types::Signal;
use tokio::sync::{broadcast, mpsc};
use tokio::time::Instant;
use tracing::{info, warn};

pub struct StrategyEngine {
    cfg: StrategyConfig,
    tx_decisions: broadcast::Sender<Decision>,
    attach_rx: mpsc::UnboundedReceiver<mpsc::Receiver<Signal>>,
    attach_tx: mpsc::UnboundedSender<mpsc::Receiver<Signal>>,
}

pub struct StrategyHandle {
    tx_decisions: broadcast::Sender<Decision>,
    attach_tx: mpsc::UnboundedSender<mpsc::Receiver<Signal>>,
}

impl StrategyEngine {
    pub fn new(cfg: StrategyConfig) -> Self {
        let (tx_decisions, _rx) = broadcast::channel(cfg.queue_capacity);
        let (attach_tx, attach_rx) = mpsc::unbounded_channel();
        Self { cfg, tx_decisions, attach_rx, attach_tx }
    }

    pub fn handle(&self) -> StrategyHandle {
        StrategyHandle { tx_decisions: self.tx_decisions.clone(), attach_tx: self.attach_tx.clone() }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Decision> {
        self.tx_decisions.subscribe()
    }

    pub fn attach_signal_source(&self, rx: mpsc::Receiver<Signal>) -> Result<()> {
        self.attach_tx.send(rx).map_err(|_| StrategyError::ChannelClosed)
    }

    pub fn spawn(mut self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let params = ScoreParams {
                w_vel: self.cfg.w_vel,
                w_acc: self.cfg.w_acc,
                w_z: self.cfg.w_z,
                w_vol: self.cfg.w_vol,
                w_slip: self.cfg.w_slip,
                buy_threshold: self.cfg.buy_threshold,
                sell_threshold: self.cfg.sell_threshold,
                min_ticks_between_actions: self.cfg.min_ticks_between_actions,
                size_per_score: self.cfg.size_per_score,
            };
            let mut states = vec![PerSymbolState::new(); self.cfg.max_symbols];
            let mut tick_seq: u64 = 0;
            loop {
                let mut rx = match self.attach_rx.recv().await {
                    Some(r) => r,
                    None => break,
                };
                info!("strategy engine attached signal source");
                loop {
                    match rx.recv().await {
                        Some(sig) => {
                            let start = Instant::now();
                            tick_seq += 1;
                            let idx = sig.symbol as usize;
                            if idx >= states.len() {
                                metrics::inc("strat.symbol.out_of_range");
                                continue;
                            }
                            let d = score_signal(tick_seq, &sig, &mut states[idx], &params);
                            if d.valid() {
                                let _ = self.tx_decisions.send(d);
                                metrics::inc("strat.decision.ok");
                            } else {
                                metrics::inc("strat.decision.invalid");
                            }
                            metrics::latency("strat.latency", start.elapsed());
                        }
                        None => {
                            warn!("strategy engine signal source closed");
                            break;
                        }
                    }
                }
            }
        })
    }
}

impl StrategyHandle {
    pub fn subscribe(&self) -> broadcast::Receiver<Decision> {
        self.tx_decisions.subscribe()
    }
    pub fn attach_signal_source(&self, rx: mpsc::Receiver<Signal>) -> Result<()> {
        self.attach_tx.send(rx).map_err(|_| StrategyError::ChannelClosed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hft_signal::types::{Decision as SDecision, Signal};
    use tokio::time::timeout;

    fn cfg() -> StrategyConfig {
        StrategyConfig {
            enabled: true,
            mode: crate::config::Mode::Backtest,
            queue_capacity: 4096,
            max_symbols: 128,
            w_vel: 1.0,
            w_acc: 0.5,
            w_z: 1.0,
            w_vol: 0.5,
            w_slip: 0.0,
            buy_threshold: 0.2,
            sell_threshold: -0.2,
            min_ticks_between_actions: 2,
            top_k: 8,
            size_per_score: 0.1,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn emits_decision() {
        let engine = StrategyEngine::new(cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_signal_source(rx).unwrap();
        let mut sub = handle.subscribe();
        for i in 0..10u64 {
            let price = 100.0 + 0.05 * (i as f64);
            let sig = Signal { ts: i + 1, symbol: 1, decision: SDecision::Hold, score: 0.0, zscore: 0.3, ema_price: price };
            let _ = tx.send(sig).await;
        }
        let d = timeout(std::time::Duration::from_millis(100), sub.recv()).await.unwrap().unwrap();
        assert!(d.valid());
        join.abort();
    }
}
