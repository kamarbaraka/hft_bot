use crate::error::{NetworkingError, Result};
use crate::types::RpcEndpoint;
use std::sync::Arc;
use arc_swap::ArcSwap;
use std::time::Instant;

pub struct RpcPool {
    endpoints: ArcSwap<Vec<RpcEndpoint>>,
    failure_threshold: u32,
}

impl RpcPool {
    pub fn new(endpoints: Vec<String>, failure_threshold: u32) -> Self {
        let rpc_endpoints = endpoints.into_iter().map(RpcEndpoint::new).collect();
        Self {
            endpoints: ArcSwap::from_pointee(rpc_endpoints),
            failure_threshold,
        }
    }

    pub fn select_best(&self) -> Result<RpcEndpoint> {
        let endpoints = self.endpoints.load();
        endpoints
            .iter()
            .filter(|e| e.is_healthy)
            .max_by(|a, b| a.score().partial_cmp(&b.score()).unwrap())
            .cloned()
            .ok_or(NetworkingError::RpcPoolEmpty)
    }

    pub fn update_stats(&self, url: &str, latency_ms: f64, success: bool) {
        let mut endpoints = (**self.endpoints.load()).clone();
        if let Some(e) = endpoints.iter_mut().find(|e| e.url == url) {
            if success {
                // Moving average for latency
                if e.avg_latency_ms == 0.0 {
                    e.avg_latency_ms = latency_ms;
                } else {
                    e.avg_latency_ms = e.avg_latency_ms * 0.9 + latency_ms * 0.1;
                }
                e.success_rate = e.success_rate * 0.95 + 0.05;
                e.failure_count = 0;
                e.is_healthy = true;
            } else {
                e.success_rate = e.success_rate * 0.95;
                e.failure_count += 1;
                e.last_failure_ts = Some(Instant::now());
                if e.failure_count >= self.failure_threshold {
                    e.is_healthy = false;
                }
            }
        }
        self.endpoints.store(Arc::new(endpoints));
    }

    pub fn get_endpoints(&self) -> Vec<RpcEndpoint> {
        (**self.endpoints.load()).clone()
    }

    pub fn mark_healthy(&self, url: &str) {
        let mut endpoints = (**self.endpoints.load()).clone();
        if let Some(e) = endpoints.iter_mut().find(|e| e.url == url) {
            e.is_healthy = true;
            e.failure_count = 0;
        }
        self.endpoints.store(Arc::new(endpoints));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rpc_selection_logic() {
        let urls = vec![
            "http://rpc1.com".to_string(),
            "http://rpc2.com".to_string(),
        ];
        let pool = RpcPool::new(urls, 3);
        
        // Initially both are healthy and have same score
        let best = pool.select_best().unwrap();
        assert!(best.url == "http://rpc1.com" || best.url == "http://rpc2.com");
        
        // Update stats for rpc1 to be better (lower latency)
        pool.update_stats("http://rpc1.com", 10.0, true);
        pool.update_stats("http://rpc2.com", 100.0, true);
        
        let best = pool.select_best().unwrap();
        assert_eq!(best.url, "http://rpc1.com");
        
        // Make rpc1 fail until unhealthy
        pool.update_stats("http://rpc1.com", 0.0, false);
        pool.update_stats("http://rpc1.com", 0.0, false);
        pool.update_stats("http://rpc1.com", 0.0, false);
        
        let best = pool.select_best().unwrap();
        assert_eq!(best.url, "http://rpc2.com");
    }
}
