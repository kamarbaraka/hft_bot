use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    ConfigMissing { key: &'static str },
    ConfigInvalid { key: &'static str, message: String },
    AlreadyInitialized(&'static str),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::ConfigMissing { key } => write!(f, "missing required config: {}", key),
            CoreError::ConfigInvalid { key, message } => {
                write!(f, "invalid config for {}: {}", key, message)
            }
            CoreError::AlreadyInitialized(what) => write!(f, "{} already initialized", what),
        }
    }
}

impl std::error::Error for CoreError {}

pub type Result<T, E = CoreError> = std::result::Result<T, E>;
