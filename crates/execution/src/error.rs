use std::fmt::{Display, Formatter, Result as FmtResult};
use std::result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionError {
    Config(&'static str),
    ChannelClosed,
    InvalidInput(&'static str),
    Rpc(&'static str),
    Signer(&'static str),
    Duplicate(&'static str),
}

impl Display for ExecutionError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            ExecutionError::Config(s) => write!(f, "execution config error: {}", s),
            ExecutionError::ChannelClosed => write!(f, "execution channel closed"),
            ExecutionError::InvalidInput(s) => write!(f, "invalid input: {}", s),
            ExecutionError::Rpc(s) => write!(f, "rpc error: {}", s),
            ExecutionError::Signer(s) => write!(f, "signer error: {}", s),
            ExecutionError::Duplicate(s) => write!(f, "duplicate: {}", s),
        }
    }
}

impl std::error::Error for ExecutionError {}

pub type Result<T, E = ExecutionError> = result::Result<T, E>;
