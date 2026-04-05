use std::fmt;
use std::fmt::Display;
use std::fmt::Formatter;
use std::result;
use std::str::FromStr;
use hft_core::error::CoreError;

#[derive(Debug)]
pub enum MarketDataError {
    Config(CoreError),
    ChannelClosed,
    InvalidData(&'static str),
    Init(&'static str),
    Internal(&'static str),
}

impl Display for MarketDataError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            MarketDataError::Config(e) => Display::fmt(e, f),
            MarketDataError::ChannelClosed => write!(f, "channel closed"),
            MarketDataError::InvalidData(s) => write!(f, "invalid data: {}", s),
            MarketDataError::Init(s) => write!(f, "init error: {}", s),
            MarketDataError::Internal(s) => write!(f, "internal error: {}", s),
        }
    }
}

impl std::error::Error for MarketDataError {}

impl From<CoreError> for MarketDataError {
    fn from(e: CoreError) -> Self {
        MarketDataError::Config(e)
    }
}

pub type Result<T, E = MarketDataError> = result::Result<T, E>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackoffKind {
    Exponential,
}

impl FromStr for BackoffKind {
    type Err = ();
    fn from_str(s: &str) -> result::Result<Self, Self::Err> {
        match s.to_ascii_uppercase().as_str() {
            "EXPONENTIAL" => Ok(Self::Exponential),
            _ => Err(()),
        }
    }
}
