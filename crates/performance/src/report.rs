use serde::{Serialize, Deserialize};
use std::collections::HashMap;

#[derive(Debug, Serialize, Deserialize)]
pub struct PerformanceReport {
    pub module_results: HashMap<String, ModuleResult>,
    pub e2e_latency_ms: LatencyStats,
    pub throughput_tps: f64,
    pub resource_usage: ResourceUsage,
    pub bottlenecks: Vec<String>,
    pub recommendations: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ModuleResult {
    pub name: String,
    pub latency_us: LatencyStats,
    pub throughput_rps: f64,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct LatencyStats {
    pub min_us: f64,
    pub max_us: f64,
    pub avg_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ResourceUsage {
    pub cpu_usage_pct: f64,
    pub memory_usage_mb: f64,
    pub io_utilization_pct: f64,
}

impl PerformanceReport {
    pub fn new() -> Self {
        Self {
            module_results: HashMap::new(),
            e2e_latency_ms: LatencyStats::default(),
            throughput_tps: 0.0,
            resource_usage: ResourceUsage {
                cpu_usage_pct: 0.0,
                memory_usage_mb: 0.0,
                io_utilization_pct: 0.0,
            },
            bottlenecks: Vec::new(),
            recommendations: Vec::new(),
        }
    }
}
