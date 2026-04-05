use std::fmt::{Display, Formatter, Result as FmtResult};
use std::result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RiskError {
    Config(&'static str),
    ChannelClosed,
    InvalidInput(&'static str),
}

impl Display for RiskError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            RiskError::Config(s) => write!(f, "risk config error: {}", s),
            RiskError::ChannelClosed => write!(f, "risk channel closed"),
            RiskError::InvalidInput(s) => write!(f, "invalid input: {}", s),
        }
    }
}

impl std::error::Error for RiskError {}

pub type Result<T, E = RiskError> = result::Result<T, E>;
