use std::fmt::{Display, Formatter, Result as FmtResult};
use std::result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StrategyError {
    Config(&'static str),
    ChannelClosed,
    InvalidInput(&'static str),
}

impl Display for StrategyError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            StrategyError::Config(s) => write!(f, "strategy config error: {}", s),
            StrategyError::ChannelClosed => write!(f, "strategy channel closed"),
            StrategyError::InvalidInput(s) => write!(f, "invalid input: {}", s),
        }
    }
}

impl std::error::Error for StrategyError {}

pub type Result<T, E = StrategyError> = result::Result<T, E>;
