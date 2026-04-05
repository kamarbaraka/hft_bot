use hft_strategy::types::Decision;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskRejectReason {
    CircuitBreaker,
    RateLimited,
    Duplicate,
    StaleData,
    ExceedsPerOrderLimit,
    ExceedsPerAssetExposure,
    ExceedsTotalExposure,
    SymbolOutOfRange,
    InvalidInput,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RiskVerdict {
    Approved(Decision),
    Rejected { decision: Decision, reason: RiskRejectReason },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RiskControl {
    PnLUpdate { delta: f64 },
    ExposureUpdate { symbol: u32, exposure_delta: f64 },
    Halt,
    Resume,
}
