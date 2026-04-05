use std::fmt::{Display, Formatter, Result as FmtResult};
use std::result;

#[derive(Debug, Clone)]
pub enum NetworkingError {
    Config(&'static str),
    RpcPoolEmpty,
    RpcFailure { endpoint: String, reason: String },
    Timeout { endpoint: String },
    MaxRetriesExceeded { attempts: u32 },
    Serialization(String),
    Network(String),
}

impl Display for NetworkingError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            NetworkingError::Config(s) => write!(f, "networking config error: {}", s),
            NetworkingError::RpcPoolEmpty => write!(f, "no healthy rpc endpoints available"),
            NetworkingError::RpcFailure { endpoint, reason } => write!(f, "rpc failure at {}: {}", endpoint, reason),
            NetworkingError::Timeout { endpoint } => write!(f, "rpc request timed out for {}", endpoint),
            NetworkingError::MaxRetriesExceeded { attempts } => write!(f, "maximum rpc retries ({}) exceeded", attempts),
            NetworkingError::Serialization(s) => write!(f, "serialization error: {}", s),
            NetworkingError::Network(s) => write!(f, "network error: {}", s),
        }
    }
}

impl std::error::Error for NetworkingError {}

pub type Result<T, E = NetworkingError> = result::Result<T, E>;
