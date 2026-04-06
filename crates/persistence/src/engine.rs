use crate::config::PersistenceConfig;
use crate::error::{PersistenceError, Result};
use crate::types::{PersistEvent, Session};
use tokio::fs::{self, File, OpenOptions};
use tokio::io::{AsyncWriteExt, BufWriter};
use tokio::sync::mpsc;
use tokio::time::{interval, Duration};
use tracing::{error, info, warn};
use uuid::Uuid;
use chrono::Utc;

pub struct PersistenceEngine {
    cfg: PersistenceConfig,
    event_rx: mpsc::UnboundedReceiver<PersistEvent>,
    event_tx: mpsc::UnboundedSender<PersistEvent>,
    current_session: Option<Session>,
    writer: Option<BufWriter<File>>,
}

#[derive(Clone)]
pub struct PersistenceHandle {
    event_tx: mpsc::UnboundedSender<PersistEvent>,
}

impl PersistenceEngine {
    pub fn new(cfg: PersistenceConfig) -> Self {
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        Self {
            cfg,
            event_rx,
            event_tx,
            current_session: None,
            writer: None,
        }
    }

    pub fn handle(&self) -> PersistenceHandle {
        PersistenceHandle {
            event_tx: self.event_tx.clone(),
        }
    }

    pub fn spawn(mut self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut flush_interval = interval(Duration::from_millis(self.cfg.flush_interval_ms));
            
            loop {
                tokio::select! {
                    Some(event) = self.event_rx.recv() => {
                        if let Err(e) = self.handle_event(event).await {
                            error!("Failed to persist event: {}", e);
                        }
                    }
                    _ = flush_interval.tick() => {
                        if let Some(ref mut writer) = self.writer {
                            if let Err(e) = writer.flush().await {
                                error!("Failed to flush persistence writer: {}", e);
                            }
                        }
                    }
                    else => break,
                }
            }
            
            // Final flush
            if let Some(mut writer) = self.writer.take() {
                let _ = writer.flush().await;
            }
        })
    }

    pub async fn start_session(&mut self) -> Result<Uuid> {
        if self.current_session.is_some() {
            return Err(PersistenceError::Config("Session already active"));
        }

        let session_id = Uuid::new_v4();
        let session = Session {
            id: session_id,
            start_time: Utc::now(),
            end_time: None,
            synced: false,
        };

        let session_dir = self.cfg.session_storage_path.join(session_id.to_string());
        fs::create_dir_all(&session_dir).await?;

        let log_file_path = session_dir.join("events.log");
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_file_path)
            .await?;

        self.writer = Some(BufWriter::with_capacity(self.cfg.buffer_size, file));
        self.current_session = Some(session);

        info!("Persistence session started: {}", session_id);
        Ok(session_id)
    }

    pub async fn end_session(&mut self) -> Result<()> {
        if let Some(mut session) = self.current_session.take() {
            session.end_time = Some(Utc::now());
            
            if let Some(mut writer) = self.writer.take() {
                writer.flush().await?;
            }
            
            info!("Persistence session ended: {}", session.id);
        }
        Ok(())
    }

    async fn handle_event(&mut self, event: PersistEvent) -> Result<()> {
        if let Some(ref mut writer) = self.writer {
            let mut line = serde_json::to_vec(&event)?;
            line.push(b'\n');
            writer.write_all(&line).await?;
        } else {
            warn!("Event received but no active session/writer");
        }
        Ok(())
    }
}

impl PersistenceHandle {
    pub fn persist(&self, event: PersistEvent) -> Result<()> {
        self.event_tx.send(event).map_err(|_| PersistenceError::ChannelClosed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PersistenceConfig;
    use hft_strategy::types::{Action, Decision};
    use tempfile::tempdir;
    use tokio::time::{sleep, Duration};

    fn test_cfg(path: std::path::PathBuf) -> PersistenceConfig {
        PersistenceConfig {
            session_storage_path: path,
            db_url: "postgres://localhost/test".to_string(),
            buffer_size: 1024,
            flush_interval_ms: 10,
            max_file_size_bytes: 1024 * 1024,
            sync_batch_size: 10,
            sync_retry_count: 1,
        }
    }

    #[tokio::test]
    async fn test_persistence_flow() {
        let dir = tempdir().unwrap();
        let cfg = test_cfg(dir.path().to_path_buf());
        let mut engine = PersistenceEngine::new(cfg);
        let handle = engine.handle();
        
        let session_id = engine.start_session().await.unwrap();
        let _join = engine.spawn();
        
        let decision = Decision {
            ts: 12345,
            symbol: 1,
            action: Action::Buy,
            score: 0.8,
            size_frac: 0.1,
        };
        
        handle.persist(PersistEvent::Signal(decision)).unwrap();
        
        // Wait for flush
        sleep(Duration::from_millis(50)).await;
        
        let log_file = dir.path().join(session_id.to_string()).join("events.log");
        assert!(log_file.exists());
        
        let content = fs::read_to_string(log_file).await.unwrap();
        assert!(content.contains("Signal"));
        assert!(content.contains("12345"));
    }
}
