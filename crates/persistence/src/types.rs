use hft_strategy::types::Decision;
use hft_risk::types::RiskVerdict;
use hft_execution::types::ExecutionOutcome;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    pub start_time: DateTime<Utc>,
    pub end_time: Option<DateTime<Utc>>,
    pub synced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum PersistEvent {
    Signal(Decision),
    Risk(RiskVerdict),
    Trade(ExecutionOutcome),
}

impl PersistEvent {
    pub fn session_id(&self) -> Option<Uuid> {
        // In a real system, events might carry session IDs.
        // For now, they are categorized by session files.
        None
    }
}
