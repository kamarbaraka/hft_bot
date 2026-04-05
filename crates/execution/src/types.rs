use hft_strategy::types::{Action, Decision};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxState {
    Created,
    Signed,
    Submitted,
    Confirmed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxId {
    pub symbol: u32,
    pub ts: u64,
    pub action: Action,
}

#[derive(Debug, Clone)]
pub struct ExecutionRequest {
    pub id: TxId,
    pub decision: Decision,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct SignedTx {
    pub id: TxId,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ExecutionOutcome {
    pub id: TxId,
    pub state: TxState,
    pub signature: Option<String>,
    pub retried: u32,
}

impl TxId {
    pub fn from_decision(d: &Decision) -> Self {
        Self { symbol: d.symbol, ts: d.ts, action: d.action }
    }
}
