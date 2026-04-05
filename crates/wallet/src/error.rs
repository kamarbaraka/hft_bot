use std::fmt::{Display, Formatter, Result as FmtResult};
use std::result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WalletError {
    Config(&'static str),
    ChannelClosed,
    InvalidInput(&'static str),
    Rpc(String),
    KeyLeak,
    SigningFailed(String),
    InconsistentBalance,
}

impl Display for WalletError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            WalletError::Config(s) => write!(f, "wallet config error: {}", s),
            WalletError::ChannelClosed => write!(f, "wallet channel closed"),
            WalletError::InvalidInput(s) => write!(f, "invalid input: {}", s),
            WalletError::Rpc(s) => write!(f, "rpc error: {}", s),
            WalletError::KeyLeak => write!(f, "CRITICAL: possible key leak detected"),
            WalletError::SigningFailed(s) => write!(f, "signing failed: {}", s),
            WalletError::InconsistentBalance => write!(f, "inconsistent balance state"),
        }
    }
}

impl std::error::Error for WalletError {}

pub type Result<T, E = WalletError> = result::Result<T, E>;
