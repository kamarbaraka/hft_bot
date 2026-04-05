use std::fmt::{Display, Formatter, Result as FmtResult};
use std::result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignalError {
    Config(&'static str),
    ChannelClosed,
    InvalidInput(&'static str),
    AlreadyInitialized(&'static str),
}

impl Display for SignalError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            SignalError::Config(s) => write!(f, "signal config error: {}", s),
            SignalError::ChannelClosed => write!(f, "signal channel closed"),
            SignalError::InvalidInput(s) => write!(f, "invalid input: {}", s),
            SignalError::AlreadyInitialized(s) => write!(f, "{} already initialized", s),
        }
    }
}

impl std::error::Error for SignalError {}

pub type Result<T, E = SignalError> = result::Result<T, E>;
