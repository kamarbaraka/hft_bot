use crate::config::RiskConfig;
use crate::error::{Result, RiskError};
use crate::types::{RiskControl, RiskRejectReason, RiskVerdict};
use hft_core::metrics;
use hft_strategy::types::Decision;
use tokio::sync::{broadcast, mpsc};
use tokio::time::Instant;
use tracing::info;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::{StreamExt, StreamMap};

pub struct RiskEngine {
    cfg: RiskConfig,
    tx_verdicts: broadcast::Sender<RiskVerdict>,
    attach_rx: mpsc::UnboundedReceiver<mpsc::Receiver<Decision>>,
    attach_tx: mpsc::UnboundedSender<mpsc::Receiver<Decision>>,
    ctrl_rx: mpsc::UnboundedReceiver<mpsc::Receiver<RiskControl>>,
    ctrl_tx: mpsc::UnboundedSender<mpsc::Receiver<RiskControl>>,
}

#[derive(Clone)]
pub struct RiskHandle {
    tx_verdicts: broadcast::Sender<RiskVerdict>,
    attach_tx: mpsc::UnboundedSender<mpsc::Receiver<Decision>>,
    ctrl_tx: mpsc::UnboundedSender<mpsc::Receiver<RiskControl>>,
}

#[derive(Clone)]
struct SymbolState {
    exposure: f64,
    last_ts: u64,
    last_buy_ts: u64,
    last_sell_ts: u64,
}

struct State {
    halted: bool,
    pnl: f64,
    total_exposure: f64,
    symbols: Vec<SymbolState>,
    tokens: u32,
    last_refill_ts: u64,
    last_seen_ts: u64,
}

impl RiskEngine {
    pub fn new(cfg: RiskConfig) -> Self {
        let (tx_verdicts, _rx) = broadcast::channel(cfg.queue_capacity);
        let (attach_tx, attach_rx) = mpsc::unbounded_channel();
        let (ctrl_tx, ctrl_rx) = mpsc::unbounded_channel();
        Self { cfg, tx_verdicts, attach_rx, attach_tx, ctrl_rx, ctrl_tx }
    }
    pub fn handle(&self) -> RiskHandle {
        RiskHandle { tx_verdicts: self.tx_verdicts.clone(), attach_tx: self.attach_tx.clone(), ctrl_tx: self.ctrl_tx.clone() }
    }
    pub fn subscribe(&self) -> broadcast::Receiver<RiskVerdict> {
        self.tx_verdicts.subscribe()
    }
    pub fn attach_decision_source(&self, rx: mpsc::Receiver<Decision>) -> Result<()> {
        self.attach_tx.send(rx).map_err(|_| RiskError::ChannelClosed)
    }
    pub fn attach_control_source(&self, rx: mpsc::Receiver<RiskControl>) -> Result<()> {
        self.ctrl_tx.send(rx).map_err(|_| RiskError::ChannelClosed)
    }
    pub fn spawn(mut self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut st = State {
                halted: false,
                pnl: 0.0,
                total_exposure: 0.0,
                symbols: vec![SymbolState { exposure: 0.0, last_ts: 0, last_buy_ts: 0, last_sell_ts: 0 }; self.cfg.max_symbols],
                tokens: self.cfg.order_burst,
                last_refill_ts: 0,
                last_seen_ts: 0,
            };

            let mut decision_sources = StreamMap::new();
            let mut control_sources = StreamMap::new();
            let mut next_decision_id = 0;
            let mut next_control_id = 0;

            loop {
                tokio::select! {
                    Some(rx) = self.attach_rx.recv() => {
                        info!("risk engine attached decision source");
                        decision_sources.insert(next_decision_id, ReceiverStream::new(rx));
                        next_decision_id += 1;
                    }
                    Some(rx) = self.ctrl_rx.recv() => {
                        info!("risk engine attached control source");
                        control_sources.insert(next_control_id, ReceiverStream::new(rx));
                        next_control_id += 1;
                    }
                    Some((_id, ctrl)) = control_sources.next() => {
                        self.handle_control(&mut st, ctrl);
                    }
                    Some((_id, d)) = decision_sources.next() => {
                        self.on_decision(&mut st, d);
                    }
                    else => break,
                }
            }
        })
    }

    fn handle_control(&self, st: &mut State, ctrl: RiskControl) {
        match ctrl {
            RiskControl::PnLUpdate { delta } => {
                st.pnl += delta;
                let drawdown = (-st.pnl).max(0.0) / self.cfg.initial_balance;
                if drawdown >= self.cfg.circuit_breaker_drawdown_pct {
                    if !st.halted {
                        st.halted = true;
                        metrics::inc("risk.cb.halt");
                        info!("risk engine halted due to drawdown: {:.2}%", drawdown * 100.0);
                    }
                }
            }
            RiskControl::ExposureUpdate { symbol, exposure_delta } => {
                if (symbol as usize) < st.symbols.len() {
                    st.symbols[symbol as usize].exposure += exposure_delta;
                    st.total_exposure += exposure_delta;
                }
            }
            RiskControl::Halt => {
                st.halted = true;
                metrics::inc("risk.cb.halt");
                info!("risk engine manually halted");
            }
            RiskControl::Resume => {
                st.halted = false;
                metrics::inc("risk.cb.resume");
                info!("risk engine manually resumed");
            }
        }
    }

    fn on_decision(&self, st: &mut State, d: Decision) {
        let start = Instant::now();
        let verdict = self.evaluate(st, d);
        let _ = self.tx_verdicts.send(verdict);
        metrics::latency("risk.latency", start.elapsed());
    }

    pub fn evaluate_bench(&self, d: Decision) -> RiskVerdict {
        let mut st = State {
            halted: false,
            pnl: 0.0,
            total_exposure: 0.0,
            symbols: vec![SymbolState { exposure: 0.0, last_ts: 0, last_buy_ts: 0, last_sell_ts: 0 }; self.cfg.max_symbols],
            tokens: self.cfg.order_burst,
            last_refill_ts: 0,
            last_seen_ts: 0,
        };
        self.evaluate(&mut st, d)
    }

    fn evaluate(&self, st: &mut State, d: Decision) -> RiskVerdict {
        if !self.cfg.enabled {
            return RiskVerdict::Approved(d);
        }
        if st.halted {
            metrics::inc("risk.reject.cb");
            return RiskVerdict::Rejected { decision: d, reason: RiskRejectReason::CircuitBreaker };
        }
        if d.symbol as usize >= self.cfg.max_symbols {
            metrics::inc("risk.reject.symbol");
            return RiskVerdict::Rejected { decision: d, reason: RiskRejectReason::SymbolOutOfRange };
        }
        if !d.valid() || d.size_frac <= 0.0 {
            metrics::inc("risk.reject.invalid");
            return RiskVerdict::Rejected { decision: d, reason: RiskRejectReason::InvalidInput };
        }

        let sym = d.symbol as usize;
        let s = d.size_frac;
        if s > self.cfg.max_pos_size_pct {
            metrics::inc("risk.reject.per_order");
            return RiskVerdict::Rejected { decision: d, reason: RiskRejectReason::ExceedsPerOrderLimit };
        }

        let sd = &mut st.symbols[sym];
        
        // Update global last seen timestamp and check for staleness
        let now = d.ts;
        if now > st.last_seen_ts {
            st.last_seen_ts = now;
        } else if st.last_seen_ts.saturating_sub(now) > self.cfg.market_max_staleness_ms {
            metrics::inc("risk.reject.stale");
            return RiskVerdict::Rejected { decision: d, reason: RiskRejectReason::StaleData };
        }
        
        // Rate limiting (token bucket)
        if st.last_refill_ts == 0 {
            st.last_refill_ts = now;
        }
        let elapsed_ms = now.saturating_sub(st.last_refill_ts);
        if elapsed_ms >= 1000 {
            let secs = elapsed_ms / 1000;
            let add = secs as u32 * self.cfg.orders_per_sec;
            let cap = self.cfg.order_burst;
            st.tokens = (st.tokens.saturating_add(add)).min(cap);
            st.last_refill_ts = st.last_refill_ts + secs * 1000;
        }
        if st.tokens == 0 {
            metrics::inc("risk.reject.ratelimit");
            return RiskVerdict::Rejected { decision: d, reason: RiskRejectReason::RateLimited };
        }

        // Duplicate check
        let last_same = match d.action {
            hft_strategy::types::Action::Buy => sd.last_buy_ts,
            hft_strategy::types::Action::Sell => sd.last_sell_ts,
            _ => 0,
        };
        if last_same != 0 && now.saturating_sub(last_same) < self.cfg.duplicate_window_ticks {
            metrics::inc("risk.reject.duplicate");
            return RiskVerdict::Rejected { decision: d, reason: RiskRejectReason::Duplicate };
        }

        // Exposure checks
        let asset_after = sd.exposure + s;
        if asset_after > self.cfg.max_asset_exposure_pct {
            metrics::inc("risk.reject.asset_exposure");
            return RiskVerdict::Rejected { decision: d, reason: RiskRejectReason::ExceedsPerAssetExposure };
        }
        let total_after = st.total_exposure + s;
        if total_after > self.cfg.max_total_exposure_pct {
            metrics::inc("risk.reject.total_exposure");
            return RiskVerdict::Rejected { decision: d, reason: RiskRejectReason::ExceedsTotalExposure };
        }

        // Approved
        st.tokens -= 1;
        sd.exposure = asset_after;
        st.total_exposure = total_after;
        sd.last_ts = now;
        match d.action {
            hft_strategy::types::Action::Buy => sd.last_buy_ts = now,
            hft_strategy::types::Action::Sell => sd.last_sell_ts = now,
            _ => {}
        }
        metrics::inc("risk.approved");
        RiskVerdict::Approved(d)
    }
}

impl RiskHandle {
    pub fn subscribe(&self) -> broadcast::Receiver<RiskVerdict> {
        self.tx_verdicts.subscribe()
    }
    pub fn attach_decision_source(&self, rx: mpsc::Receiver<Decision>) -> Result<()> {
        self.attach_tx.send(rx).map_err(|_| crate::error::RiskError::ChannelClosed)
    }
    pub fn attach_control_source(&self, rx: mpsc::Receiver<RiskControl>) -> Result<()> {
        self.ctrl_tx.send(rx).map_err(|_| crate::error::RiskError::ChannelClosed)
    }
    pub fn send_control(&self, ctrl: RiskControl) -> Result<()> {
        let (tx, rx) = mpsc::channel(1);
        let _ = tx.try_send(ctrl);
        self.attach_control_source(rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hft_strategy::types::{Action, Decision};
    use tokio::time::{timeout, Duration};

    fn cfg() -> RiskConfig {
        RiskConfig {
            enabled: true,
            max_symbols: 128,
            max_pos_size_pct: 0.2,
            max_asset_exposure_pct: 0.5,
            max_total_exposure_pct: 0.7,
            orders_per_sec: 1000,
            order_burst: 1000,
            duplicate_window_ticks: 2,
            market_max_staleness_ms: 10_000,
            circuit_breaker_drawdown_pct: 0.1,
            initial_balance: 10_000.0,
            queue_capacity: 4096,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn approves_within_limits() {
        let engine = RiskEngine::new(cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let mut sub = handle.subscribe();
        let d = Decision { ts: 1000, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.1 };
        let _ = tx.send(d).await;
        let v = timeout(Duration::from_millis(100), sub.recv()).await.unwrap().unwrap();
        match v {
            RiskVerdict::Approved(_) => {}
            _ => panic!(),
        }
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn per_order_limit_reject() {
        let engine = RiskEngine::new(cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let mut sub = handle.subscribe();
        let d = Decision { ts: 1000, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.3 };
        let _ = tx.send(d).await;
        let v = timeout(Duration::from_millis(100), sub.recv()).await.unwrap().unwrap();
        match v {
            RiskVerdict::Rejected{ reason: RiskRejectReason::ExceedsPerOrderLimit, .. } => {}
            _ => panic!(),
        }
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn asset_exposure_reject() {
        let engine = RiskEngine::new(cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let mut sub = handle.subscribe();
        for i in 0..6 {
            let ts = 1000 + i*1000;
            let d = Decision { ts: ts as u64, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.1 };
            let _ = tx.send(d).await;
            let _ = sub.recv().await.unwrap();
        }
        let d = Decision { ts: 8000, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.1 };
        let _ = tx.send(d).await;
        let v = sub.recv().await.unwrap();
        match v {
            RiskVerdict::Rejected{ reason: RiskRejectReason::ExceedsPerAssetExposure, .. } => {}
            _ => panic!(),
        }
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn total_exposure_reject() {
        let engine = RiskEngine::new(cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let mut sub = handle.subscribe();
        for sym in 1..=6u32 {
            let ts = 1000 + sym as u64 * 1000;
            let d = Decision { ts, symbol: sym, action: Action::Buy, score: 0.3, size_frac: 0.1 };
            let _ = tx.send(d).await;
            let _ = sub.recv().await.unwrap();
        }
        let d = Decision { ts: 9000, symbol: 7, action: Action::Buy, score: 0.3, size_frac: 0.2 };
        let _ = tx.send(d).await;
        let v = sub.recv().await.unwrap();
        match v {
            RiskVerdict::Rejected{ reason: RiskRejectReason::ExceedsTotalExposure, .. } => {}
            _ => panic!(),
        }
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn rate_limit_reject() {
        let mut c = cfg();
        c.orders_per_sec = 2;
        c.order_burst = 1;
        let engine = RiskEngine::new(c);
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let mut sub = handle.subscribe();
        let d1 = Decision { ts: 1000, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.1 };
        let d2 = Decision { ts: 1000, symbol: 2, action: Action::Buy, score: 0.3, size_frac: 0.1 };
        let _ = tx.send(d1).await;
        let _ = tx.send(d2).await;
        let _ = sub.recv().await.unwrap();
        let v2 = sub.recv().await.unwrap();
        match v2 {
            RiskVerdict::Rejected{ reason: RiskRejectReason::RateLimited, .. } => {}
            _ => panic!("Expected rejection due to rate limit, got {:?}", v2),
        }
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn duplicate_reject() {
        let engine = RiskEngine::new(cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let mut sub = handle.subscribe();
        let d1 = Decision { ts: 1000, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.1 };
        let d2 = Decision { ts: 1001, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.1 };
        let _ = tx.send(d1).await;
        let _ = tx.send(d2).await;
        let _ = sub.recv().await.unwrap();
        let v2 = sub.recv().await.unwrap();
        match v2 {
            RiskVerdict::Rejected{ reason: RiskRejectReason::Duplicate, .. } => {}
            _ => panic!(),
        }
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn circuit_breaker_halts() {
        let engine = RiskEngine::new(cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let (txc, rxc) = mpsc::channel(16);
        handle.attach_control_source(rxc).unwrap();
        let mut sub = handle.subscribe();
        
        // Trigger circuit breaker via PnL update
        let _ = txc.send(RiskControl::PnLUpdate { delta: -2000.0 }).await;
        
        // Wait a bit for the control message to be processed
        tokio::time::sleep(Duration::from_millis(50)).await;
        
        let d = Decision { ts: 1000, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.1 };
        let _ = tx.send(d).await;
        let v = timeout(Duration::from_millis(100), sub.recv()).await.unwrap().unwrap();
        match v {
            RiskVerdict::Rejected { reason: RiskRejectReason::CircuitBreaker, .. } => {}
            _ => panic!("Expected rejection due to circuit breaker, got {:?}", v),
        }
        
        // Resume trading
        let _ = txc.send(RiskControl::Resume).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        
        let _ = tx.send(d).await;
        let v2 = timeout(Duration::from_millis(100), sub.recv()).await.unwrap().unwrap();
        match v2 {
            RiskVerdict::Approved(_) => {}
            _ => panic!("Expected approval after resume, got {:?}", v2),
        }
        
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn exposure_update_works() {
        let engine = RiskEngine::new(cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let (txc, rxc) = mpsc::channel(16);
        handle.attach_control_source(rxc).unwrap();
        let mut sub = handle.subscribe();
        
        // Fill up asset exposure
        for i in 0..5 {
            let d = Decision { ts: 1000 + i*10, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.1 };
            let _ = tx.send(d).await;
            let _ = sub.recv().await.unwrap();
        }
        
        // Next one should be rejected
        let d_reject = Decision { ts: 1100, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.1 };
        let _ = tx.send(d_reject).await;
        let v = sub.recv().await.unwrap();
        assert!(matches!(v, RiskVerdict::Rejected { reason: RiskRejectReason::ExceedsPerAssetExposure, .. }));
        
        // Close some exposure
        let _ = txc.send(RiskControl::ExposureUpdate { symbol: 1, exposure_delta: -0.2 }).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        
        // Now it should be approved
        let _ = tx.send(d_reject).await;
        let v2 = sub.recv().await.unwrap();
        assert!(matches!(v2, RiskVerdict::Approved(_)));
        
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn stale_data_reject() {
        let engine = RiskEngine::new(cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let mut sub = handle.subscribe();
        
        // First decision sets last_seen_ts to 20000
        let d1 = Decision { ts: 20000, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.1 };
        let _ = tx.send(d1).await;
        let _ = sub.recv().await.unwrap();
        
        // Second decision with ts 5000 is too old (staleness limit is 10000)
        let d2 = Decision { ts: 5000, symbol: 2, action: Action::Buy, score: 0.3, size_frac: 0.1 };
        let _ = tx.send(d2).await;
        let v = sub.recv().await.unwrap();
        match v {
            RiskVerdict::Rejected { reason: RiskRejectReason::StaleData, .. } => {}
            _ => panic!("Expected rejection due to stale data, got {:?}", v),
        }
        
        join.abort();
    }
}
