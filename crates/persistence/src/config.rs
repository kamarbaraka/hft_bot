use crate::error::{PersistenceError, Result};
use std::env;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct PersistenceConfig {
    pub session_storage_path: PathBuf,
    pub db_url: String,
    pub buffer_size: usize,
    pub flush_interval_ms: u64,
    pub max_file_size_bytes: u64,
    pub sync_batch_size: usize,
    pub sync_retry_count: u32,
}

impl Default for PersistenceConfig {
    fn default() -> Self {
        Self {
            session_storage_path: PathBuf::from("./data/sessions"),
            db_url: "postgres://localhost/hft".to_string(),
            buffer_size: 1024 * 1024,
            flush_interval_ms: 1000,
            max_file_size_bytes: 100 * 1024 * 1024,
            sync_batch_size: 1000,
            sync_retry_count: 3,
        }
    }
}

impl PersistenceConfig {
    pub fn load_from_env() -> Result<Self> {
        let session_storage_path = env::var("PERSISTENCE_STORAGE_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("./data/sessions"));
            
        let db_url = env::var("DATABASE_URL")
            .map_err(|_| PersistenceError::Config("DATABASE_URL missing"))?;
            
        let buffer_size = env::var("PERSISTENCE_BUFFER_SIZE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1024 * 1024); // 1MB default
            
        let flush_interval_ms = env::var("PERSISTENCE_FLUSH_INTERVAL_MS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1000);
            
        let max_file_size_bytes = env::var("PERSISTENCE_MAX_FILE_SIZE_BYTES")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(100 * 1024 * 1024); // 100MB default
            
        let sync_batch_size = env::var("PERSISTENCE_SYNC_BATCH_SIZE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1000);
            
        let sync_retry_count = env::var("PERSISTENCE_SYNC_RETRY_COUNT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3);

        let cfg = Self {
            session_storage_path,
            db_url,
            buffer_size,
            flush_interval_ms,
            max_file_size_bytes,
            sync_batch_size,
            sync_retry_count,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if self.db_url.is_empty() {
            return Err(PersistenceError::Config("DATABASE_URL empty"));
        }
        Ok(())
    }
}
