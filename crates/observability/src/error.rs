use std::fmt::{Display, Formatter, Result as FmtResult};
use std::result;

#[derive(Debug, Clone)]
pub enum ObservabilityError {
    Config(&'static str),
    AlreadyInitialized(&'static str),
    BufferFull,
    Internal(String),
}

impl Display for ObservabilityError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            ObservabilityError::Config(s) => write!(f, "observability config error: {}", s),
            ObservabilityError::AlreadyInitialized(s) => write!(f, "{} is already initialized", s),
            ObservabilityError::BufferFull => write!(f, "metrics buffer is full, dropping records"),
            ObservabilityError::Internal(s) => write!(f, "internal observability error: {}", s),
        }
    }
}

impl std::error::Error for ObservabilityError {}

pub type Result<T, E = ObservabilityError> = result::Result<T, E>;
