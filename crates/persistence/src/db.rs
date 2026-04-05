use crate::config::PersistenceConfig;
use crate::error::{PersistenceError, Result};
use crate::types::PersistEvent;
use tokio::fs::File;
use tokio::io::{AsyncBufReadExt, BufReader};
use tracing::info;
use uuid::Uuid;
use tokio_postgres::{Client, NoTls};

pub struct DatabaseSync {
    cfg: PersistenceConfig,
}

impl DatabaseSync {
    pub fn new(cfg: PersistenceConfig) -> Self {
        Self { cfg }
    }

    pub async fn sync_session(&self, session_id: Uuid) -> Result<()> {
        info!("Starting database sync for session: {}", session_id);
        
        let session_dir = self.cfg.session_storage_path.join(session_id.to_string());
        let log_file_path = session_dir.join("events.log");
        
        if !log_file_path.exists() {
            return Err(PersistenceError::SessionNotFound(session_id.to_string()));
        }

        let (client, connection) = tokio_postgres::connect(&self.cfg.db_url, NoTls).await
            .map_err(|e| PersistenceError::Database(e.to_string()))?;

        tokio::spawn(async move {
            if let Err(e) = connection.await {
                eprintln!("connection error: {}", e);
            }
        });

        let file = File::open(&log_file_path).await?;
        let reader = BufReader::new(file);
        let mut lines = reader.lines();
        
        let mut batch = Vec::with_capacity(self.cfg.sync_batch_size);
        
        while let Some(line) = lines.next_line().await? {
            let event: PersistEvent = serde_json::from_str(&line)?;
            batch.push(event);
            
            if batch.len() >= self.cfg.sync_batch_size {
                self.persist_batch(&client, session_id, &batch).await?;
                batch.clear();
            }
        }
        
        if !batch.is_empty() {
            self.persist_batch(&client, session_id, &batch).await?;
        }

        client.execute(
            "UPDATE sessions SET synced = true WHERE id = $1",
            &[&session_id]
        ).await.map_err(|e| PersistenceError::Database(e.to_string()))?;

        info!("Database sync completed for session: {}", session_id);
        Ok(())
    }

    async fn persist_batch(&self, client: &Client, session_id: Uuid, batch: &[PersistEvent]) -> Result<()> {
        for event in batch {
            match event {
                PersistEvent::Signal(d) => {
                    client.execute(
                        "INSERT INTO signals (session_id, ts, symbol, action, score, size_frac) VALUES ($1, $2, $3, $4, $5, $6)",
                        &[&session_id, &(d.ts as i64), &(d.symbol as i32), &format!("{:?}", d.action), &d.score, &d.size_frac]
                    ).await.map_err(|e| PersistenceError::Database(e.to_string()))?;
                }
                PersistEvent::Risk(_v) => {
                    // Risk persistence logic
                }
                PersistEvent::Trade(o) => {
                    client.execute(
                        "INSERT INTO trades (session_id, symbol, ts, action, state, signature, retried) VALUES ($1, $2, $3, $4, $5, $6, $7)",
                        &[&session_id, &(o.id.symbol as i32), &(o.id.ts as i64), &format!("{:?}", o.id.action), &format!("{:?}", o.state), &o.signature, &(o.retried as i32)]
                    ).await.map_err(|e| PersistenceError::Database(e.to_string()))?;
                }
            }
        }
        Ok(())
    }
}
