use std::fmt::{Display, Formatter, Result as FmtResult};
use std::result;

#[derive(Debug, Clone)]
pub enum PersistenceError {
    Config(&'static str),
    Io(String),
    Serialization(String),
    Database(String),
    ChannelClosed,
    SessionNotFound(String),
    SyncInProgress,
}

impl Display for PersistenceError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            PersistenceError::Config(s) => write!(f, "persistence config error: {}", s),
            PersistenceError::Io(s) => write!(f, "io error: {}", s),
            PersistenceError::Serialization(s) => write!(f, "serialization error: {}", s),
            PersistenceError::Database(s) => write!(f, "database error: {}", s),
            PersistenceError::ChannelClosed => write!(f, "persistence channel closed"),
            PersistenceError::SessionNotFound(s) => write!(f, "session not found: {}", s),
            PersistenceError::SyncInProgress => write!(f, "sync already in progress for this session"),
        }
    }
}

impl std::error::Error for PersistenceError {}

impl From<std::io::Error> for PersistenceError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

impl From<serde_json::Error> for PersistenceError {
    fn from(e: serde_json::Error) -> Self {
        Self::Serialization(e.to_string())
    }
}

impl From<tokio_postgres::Error> for PersistenceError {
    fn from(e: tokio_postgres::Error) -> Self {
        Self::Database(e.to_string())
    }
}

pub type Result<T, E = PersistenceError> = result::Result<T, E>;
