use crate::builder::{sign_request, TxBuilder, TemplateBuilder};
use crate::config::ExecutionConfig;
use crate::error::{ExecutionError, Result};
use crate::rpc::{FakeRpc, RpcClient};
use crate::signer::{MockSigner, Signer};
use crate::types::{ExecutionOutcome, ExecutionRequest, SignedTx, TxId, TxState};
use ahash::AHashSet;
use hft_core::metrics;
use hft_strategy::types::Decision;
use tokio::sync::{broadcast, mpsc};
use tokio::time::{sleep, Duration, Instant};
use tracing::{info, warn};

pub struct ExecutionEngine<Rpc: RpcClient, S: Signer, B: TxBuilder> {
    cfg: ExecutionConfig,
    rpc: Rpc,
    signer: S,
    builder: B,
    tx_outcomes: broadcast::Sender<ExecutionOutcome>,
    attach_rx: mpsc::UnboundedReceiver<mpsc::Receiver<Decision>>,
    attach_tx: mpsc::UnboundedSender<mpsc::Receiver<Decision>>,
}

pub type DefaultEngine = ExecutionEngine<FakeRpc, MockSigner, TemplateBuilder>;

impl Default for TemplateBuilder {
    fn default() -> Self { TemplateBuilder }
}

impl Default for MockSigner {
    fn default() -> Self { MockSigner }
}

impl Default for FakeRpc {
    fn default() -> Self { FakeRpc::new(0) }
}

impl<Rpc: RpcClient, S: Signer, B: TxBuilder> ExecutionEngine<Rpc, S, B> {
    pub fn new(cfg: ExecutionConfig, rpc: Rpc, signer: S, builder: B) -> Self {
        let (tx_outcomes, _rx) = broadcast::channel(cfg.queue_capacity);
        let (attach_tx, attach_rx) = mpsc::unbounded_channel();
        Self { cfg, rpc, signer, builder, tx_outcomes, attach_rx, attach_tx }
    }
    pub fn handle(&self) -> ExecutionHandle {
        ExecutionHandle { tx_outcomes: self.tx_outcomes.clone(), attach_tx: self.attach_tx.clone() }
    }
    pub fn subscribe(&self) -> broadcast::Receiver<ExecutionOutcome> {
        self.tx_outcomes.subscribe()
    }
    pub fn attach_decision_source(&self, rx: mpsc::Receiver<Decision>) -> Result<()> {
        self.attach_tx.send(rx).map_err(|_| ExecutionError::ChannelClosed)
    }
    pub fn spawn(mut self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut idem: AHashSet<(u32, u64, u8)> = AHashSet::with_capacity(self.cfg.idempotency_cache);
            let mut backoff0 = self.cfg.backoff_min_ms;
            loop {
                let mut rx = match self.attach_rx.recv().await {
                    Some(r) => r,
                    None => break,
                };
                info!("execution engine attached decision source");
                loop {
                    let d = match rx.recv().await {
                        Some(v) => v,
                        None => {
                            warn!("execution decision source closed");
                            break;
                        }
                    };
                    let key = (d.symbol, d.ts, d.action as u8);
                    if idem.contains(&key) {
                        metrics::inc("exec.duplicate");
                        let _ = self.tx_outcomes.send(ExecutionOutcome { id: TxId::from_decision(&d), state: TxState::Failed, signature: None, retried: 0 });
                        continue;
                    }
                    if idem.len() >= self.cfg.idempotency_cache {
                        idem.clear();
                    }
                    idem.insert(key);
                    let start = Instant::now();
                    match self.process_decision(d).await {
                        Ok(out) => {
                            let _ = self.tx_outcomes.send(out);
                        }
                        Err(_) => {
                            let _ = self.tx_outcomes.send(ExecutionOutcome { id: key_into_id(key), state: TxState::Failed, signature: None, retried: self.cfg.max_retries });
                        }
                    }
                    metrics::latency("exec.latency", start.elapsed());
                    backoff0 = self.cfg.backoff_min_ms;
                }
            }
        })
    }
    pub async fn process_decision_bench(&self, d: Decision) -> Result<ExecutionOutcome> {
        self.process_decision(d).await
    }

    async fn process_decision(&self, d: Decision) -> Result<ExecutionOutcome> {
        if !d.valid() || d.size_frac <= 0.0 {
            return Err(ExecutionError::InvalidInput("decision"));
        }
        let req = self.builder.build(&d)?;
        let signed = sign_request(&req.payload, &self.signer, req.id)?;
        let state1 = ExecutionOutcome { id: signed.id.clone(), state: TxState::Signed, signature: None, retried: 0 };
        let _ = self.tx_outcomes.send(state1);
        let mut retries = 0u32;
        let mut backoff = self.cfg.backoff_min_ms;
        loop {
            match self.rpc.send_tx(&signed.bytes).await {
                Ok(sig) => {
                    if self.cfg.confirm {
                        let ok = self.rpc.confirm(&sig, self.cfg.timeout_ms).await?;
                        if ok {
                            metrics::inc("exec.confirmed");
                            return Ok(ExecutionOutcome { id: signed.id, state: TxState::Confirmed, signature: Some(sig), retried: retries });
                        } else {
                            metrics::inc("exec.confirm.failed");
                            return Err(ExecutionError::Rpc("confirm_failed"));
                        }
                    } else {
                        metrics::inc("exec.submitted");
                        return Ok(ExecutionOutcome { id: signed.id, state: TxState::Submitted, signature: Some(sig), retried: retries });
                    }
                }
                Err(_) => {
                    retries += 1;
                    metrics::inc("exec.retry");
                    if retries > self.cfg.max_retries {
                        return Err(ExecutionError::Rpc("max_retries"));
                    }
                    sleep(Duration::from_millis(backoff)).await;
                    backoff = (backoff.saturating_mul(2)).min(self.cfg.backoff_max_ms);
                }
            }
        }
    }
}

fn key_into_id(k: (u32, u64, u8)) -> TxId {
    use hft_strategy::types::Action;
    let action = match k.2 {
        0 => Action::Buy,
        1 => Action::Sell,
        _ => Action::Hold,
    };
    TxId { symbol: k.0, ts: k.1, action }
}

#[derive(Clone)]
pub struct ExecutionHandle {
    tx_outcomes: broadcast::Sender<ExecutionOutcome>,
    attach_tx: mpsc::UnboundedSender<mpsc::Receiver<Decision>>,
}

impl ExecutionHandle {
    pub fn subscribe(&self) -> broadcast::Receiver<ExecutionOutcome> {
        self.tx_outcomes.subscribe()
    }
    pub fn attach_decision_source(&self, rx: mpsc::Receiver<Decision>) -> Result<()> {
        self.attach_tx.send(rx).map_err(|_| ExecutionError::ChannelClosed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hft_strategy::types::{Action, Decision};
    use tokio::time::timeout;

    fn cfg() -> ExecutionConfig {
        ExecutionConfig {
            rpc_endpoints: vec!["https://a".to_string()],
            queue_capacity: 4096,
            max_retries: 3,
            timeout_ms: 100,
            backoff_min_ms: 10,
            backoff_max_ms: 80,
            confirm: true,
            max_inflight: 64,
            idempotency_cache: 2048,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn end_to_end_confirmed() {
        let engine: ExecutionEngine<FakeRpc, MockSigner, TemplateBuilder> = ExecutionEngine::new(cfg(), FakeRpc::new(0), MockSigner, TemplateBuilder);
        let handle = engine.handle();
        let join = engine.spawn();
        let mut sub = handle.subscribe();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let d = Decision { ts: 1, symbol: 7, action: Action::Buy, score: 0.3, size_frac: 0.2 };
        let _ = tx.send(d).await;
        loop {
            let out = timeout(Duration::from_millis(200), sub.recv()).await.unwrap().unwrap();
            if matches!(out.state, TxState::Confirmed) { break; }
        }
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn retry_then_success() {
        let engine: ExecutionEngine<FakeRpc, MockSigner, TemplateBuilder> = ExecutionEngine::new(cfg(), FakeRpc::new(1), MockSigner, TemplateBuilder);
        let handle = engine.handle();
        let join = engine.spawn();
        let mut sub = handle.subscribe();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let d = Decision { ts: 2, symbol: 7, action: Action::Sell, score: -0.3, size_frac: 0.2 };
        let _ = tx.send(d).await;
        loop {
            let out = tokio::time::timeout(Duration::from_millis(300), sub.recv()).await.unwrap().unwrap();
            if matches!(out.state, TxState::Confirmed) { break; }
        }
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn idempotency_duplicate() {
        let engine: ExecutionEngine<FakeRpc, MockSigner, TemplateBuilder> = ExecutionEngine::new(cfg(), FakeRpc::new(0), MockSigner, TemplateBuilder);
        let handle = engine.handle();
        let join = engine.spawn();
        let mut sub = handle.subscribe();
        let (tx, rx) = mpsc::channel(1024);
        handle.attach_decision_source(rx).unwrap();
        let d = Decision { ts: 3, symbol: 1, action: Action::Buy, score: 0.3, size_frac: 0.2 };
        let _ = tx.send(d).await;
        let _ = tx.send(d).await;
        let mut saw_fail_dup = false;
        let mut saw_confirm = false;
        for _ in 0..3 {
            let out = tokio::time::timeout(Duration::from_millis(200), sub.recv()).await.unwrap().unwrap();
            match out.state {
                TxState::Failed if out.signature.is_none() => saw_fail_dup = true,
                TxState::Confirmed => saw_confirm = true,
                _ => {}
            }
        }
        assert!(saw_fail_dup);
        assert!(saw_confirm);
        join.abort();
    }
}
