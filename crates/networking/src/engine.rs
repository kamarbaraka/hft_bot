use crate::config::NetworkingConfig;
use crate::error::{NetworkingError, Result};
use crate::pool::RpcPool;
use std::sync::Arc;
use tokio::time::{interval, sleep, Duration, Instant};
use tracing::warn;
use reqwest::Client;
use serde_json::Value;

pub struct NetworkingEngine {
    cfg: NetworkingConfig,
    pool: Arc<RpcPool>,
    client: Client,
}

pub struct NetworkingHandle {
    pool: Arc<RpcPool>,
    client: Client,
    cfg: NetworkingConfig,
}

impl NetworkingEngine {
    pub fn new(cfg: NetworkingConfig) -> Self {
        let pool = Arc::new(RpcPool::new(cfg.rpc_endpoints.clone(), cfg.failure_threshold));
        let client = Client::builder()
            .timeout(Duration::from_millis(cfg.request_timeout_ms))
            .tcp_keepalive(Duration::from_secs(60))
            .build()
            .expect("Failed to create reqwest client");

        Self { cfg, pool, client }
    }

    pub fn handle(&self) -> NetworkingHandle {
        NetworkingHandle {
            pool: self.pool.clone(),
            client: self.client.clone(),
            cfg: self.cfg.clone(),
        }
    }

    pub fn spawn(self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut health_check_interval = interval(Duration::from_millis(self.cfg.health_check_interval_ms));
            loop {
                health_check_interval.tick().await;
                self.perform_health_checks().await;
            }
        })
    }

    async fn perform_health_checks(&self) {
        let endpoints = self.pool.get_endpoints();
        for endpoint in endpoints {
            let start = Instant::now();
            let res = self.client
                .post(&endpoint.url)
                .json(&serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "getHealth"
                }))
                .send()
                .await;

            match res {
                Ok(resp) if resp.status().is_success() => {
                    self.pool.update_stats(&endpoint.url, start.elapsed().as_millis() as f64, true);
                }
                _ => {
                    self.pool.update_stats(&endpoint.url, 0.0, false);
                    warn!("Health check failed for RPC: {}", endpoint.url);
                }
            }
        }
    }
}

impl NetworkingHandle {
    pub async fn execute_rpc<T>(&self, method: &str, params: Value) -> Result<T>
    where
        T: serde::de::DeserializeOwned,
    {
        let mut attempts = 0;
        let mut backoff = self.cfg.backoff_min_ms;

        while attempts < self.cfg.max_retries {
            let endpoint = self.pool.select_best()?;
            let start = Instant::now();

            let res = self.client
                .post(&endpoint.url)
                .json(&serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": method,
                    "params": params
                }))
                .send()
                .await;

            match res {
                Ok(resp) => {
                    let latency = start.elapsed().as_millis() as f64;
                    if resp.status().is_success() {
                        let json: Value = resp.json().await.map_err(|e| NetworkingError::Serialization(e.to_string()))?;
                        if let Some(error) = json.get("error") {
                            self.pool.update_stats(&endpoint.url, latency, false);
                            return Err(NetworkingError::RpcFailure { 
                                endpoint: endpoint.url, 
                                reason: error.to_string() 
                            });
                        }
                        if let Some(result) = json.get("result") {
                            self.pool.update_stats(&endpoint.url, latency, true);
                            return serde_json::from_value(result.clone())
                                .map_err(|e| NetworkingError::Serialization(e.to_string()));
                        }
                    }
                    self.pool.update_stats(&endpoint.url, latency, false);
                }
                Err(e) => {
                    self.pool.update_stats(&endpoint.url, 0.0, false);
                    if e.is_timeout() {
                        warn!("RPC timeout for {}: {}", endpoint.url, e);
                    } else {
                        warn!("RPC error for {}: {}", endpoint.url, e);
                    }
                }
            }

            attempts += 1;
            if attempts < self.cfg.max_retries {
                sleep(Duration::from_millis(backoff)).await;
                backoff = (backoff * 2).min(self.cfg.backoff_max_ms);
            }
        }

        Err(NetworkingError::MaxRetriesExceeded { attempts })
    }
}
