use std::time::Instant;

#[derive(Debug, Clone)]
pub struct RpcEndpoint {
    pub url: String,
    pub weight: f64,
    pub avg_latency_ms: f64,
    pub success_rate: f64,
    pub failure_count: u32,
    pub last_failure_ts: Option<Instant>,
    pub is_healthy: bool,
}

impl RpcEndpoint {
    pub fn new(url: String) -> Self {
        Self {
            url,
            weight: 1.0,
            avg_latency_ms: 0.0,
            success_rate: 1.0,
            failure_count: 0,
            last_failure_ts: None,
            is_healthy: true,
        }
    }

    pub fn score(&self) -> f64 {
        if !self.is_healthy {
            return 0.0;
        }
        // Simplified scoring: higher is better.
        // Base score is success rate.
        // Penalty for high latency.
        let latency_penalty = if self.avg_latency_ms > 0.0 {
            (self.avg_latency_ms / 1000.0).min(0.5)
        } else {
            0.0
        };
        (self.success_rate - latency_penalty).max(0.01) * self.weight
    }
}
