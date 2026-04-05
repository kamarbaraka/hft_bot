use crate::compute::{IndicatorParams, IndicatorState};
use crate::config::SignalConfig;
use crate::error::{Result, SignalError};
use crate::types::Signal;
use hft_core::metrics;
use hft_market_data::types::Tick;
use tokio::sync::{broadcast, mpsc};
use tokio::time::Instant;
use tracing::{info, warn};

pub struct SignalEngine {
    cfg: SignalConfig,
    tx_signals: broadcast::Sender<Signal>,
    attach_rx: mpsc::UnboundedReceiver<mpsc::Receiver<Tick>>,
    attach_tx: mpsc::UnboundedSender<mpsc::Receiver<Tick>>,
}

pub struct SignalHandle {
    tx_signals: broadcast::Sender<Signal>,
    attach_tx: mpsc::UnboundedSender<mpsc::Receiver<Tick>>,
}

impl SignalEngine {
    pub fn new(cfg: SignalConfig) -> Self {
        let (tx_signals, _rx) = broadcast::channel(cfg.queue_capacity);
        let (attach_tx, attach_rx) = mpsc::unbounded_channel();
        Self {
            cfg,
            tx_signals,
            attach_rx,
            attach_tx,
        }
    }

    pub fn handle(&self) -> SignalHandle {
        SignalHandle {
            tx_signals: self.tx_signals.clone(),
            attach_tx: self.attach_tx.clone(),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Signal> {
        self.tx_signals.subscribe()
    }

    pub fn attach_tick_source(&self, rx: mpsc::Receiver<Tick>) -> Result<()> {
        self.attach_tx
            .send(rx)
            .map_err(|_| SignalError::ChannelClosed)
    }

    pub fn spawn(mut self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let params = IndicatorParams {
                price_ema_alpha: self.cfg.price_ema_alpha,
                return_ema_alpha: self.cfg.return_ema_alpha,
                var_beta: self.cfg.var_beta,
                z_upper: self.cfg.z_upper,
                z_lower: self.cfg.z_lower,
                min_ticks_between_signals: self.cfg.min_ticks_between_signals,
                max_stale_ms: self.cfg.max_stale_ms,
            };
            let mut state = IndicatorState::new();
            let mut tick_seq: u64 = 0;
            loop {
                let mut rx = match self.attach_rx.recv().await {
                    Some(r) => r,
                    None => break,
                };
                info!("signal engine attached tick source");
                loop {
                    match rx.recv().await {
                        Some(t) => {
                            let start = Instant::now();
                            tick_seq += 1;
                            if let Some(sig) = state.update(tick_seq, &t, params) {
                                if sig.valid() {
                                    let _ = self.tx_signals.send(sig);
                                    metrics::inc("sig.ok");
                                } else {
                                    metrics::inc("sig.invalid");
                                }
                            }
                            let dur = start.elapsed();
                            metrics::latency("sig.latency", dur);
                        }
                        None => {
                            warn!("signal engine tick source closed");
                            break;
                        }
                    }
                }
            }
        })
    }
}

impl SignalHandle {
    pub fn subscribe(&self) -> broadcast::Receiver<Signal> {
        self.tx_signals.subscribe()
    }
    pub fn attach_tick_source(&self, rx: mpsc::Receiver<Tick>) -> Result<()> {
        self.attach_tx
            .send(rx)
            .map_err(|_| SignalError::ChannelClosed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::timeout;

    fn cfg() -> SignalConfig {
        SignalConfig {
            price_ema_alpha: 0.2,
            return_ema_alpha: 0.2,
            var_beta: 0.2,
            z_upper: 0.5,
            z_lower: -0.5,
            min_ticks_between_signals: 2,
            queue_capacity: 4096,
            max_stale_ms: 10_000,
            enabled: true,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn emits_signals() {
        let engine = SignalEngine::new(cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let mut sub = handle.subscribe();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_tick_source(rx).unwrap();
        for i in 0..100u64 {
            let price = 100.0 + (i as f64) * 0.1;
            let _ = tx.send(Tick { ts: i + 1, symbol: 1, price, size: 1.0 }).await;
        }
        let first = timeout(std::time::Duration::from_millis(100), sub.recv()).await.unwrap().unwrap();
        assert!(first.valid());
        join.abort();
    }
}
