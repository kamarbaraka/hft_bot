use hft_performance::{PerformanceConfig, LoadTest, PerformanceReport, PerfSink, report::{ModuleResult, LatencyStats, ResourceUsage}};
use tracing::{info, error};
use std::collections::HashMap;
use hft_core::metrics;
use procfs::process::Process;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = PerformanceConfig::from_env()?;
    let sink: &'static PerfSink = Box::leak(Box::new(PerfSink::new()));
    let _ = metrics::init_metrics(sink);
    info!("Starting Performance Testing Suite");
    let load_test = LoadTest::new(cfg.clone());
    if let Err(e) = load_test.run().await {
        error!("Load test failed: {}", e);
        return Err(e);
    }
    info!("Performance Testing Suite Completed");
    let mut module_results = HashMap::new();
    let lat = sink.snapshot_latencies();
    let mut risk_lat = LatencyStats::default();
    let mut exec_lat = LatencyStats::default();
    if let Some(v) = lat.get("risk.latency") {
        let us = to_us(v);
        risk_lat = stats(&us);
    }
    if let Some(v) = lat.get("exec.latency") {
        let us = to_us(v);
        exec_lat = stats(&us);
    }
    let risk_throughput = count_per_sec(lat.get("risk.latency").map(|v| v.len()).unwrap_or(0), cfg.test_duration_secs);
    let exec_throughput = count_per_sec(lat.get("exec.latency").map(|v| v.len()).unwrap_or(0), cfg.test_duration_secs);
    let mut bottlenecks = Vec::new();
    if (exec_lat.avg_us / 1000.0) > cfg.latency_threshold_ms as f64 {
        bottlenecks.push("Execution latency above threshold".to_string());
    }
    if (risk_lat.avg_us / 1000.0) > cfg.latency_threshold_ms as f64 {
        bottlenecks.push("Risk latency above threshold".to_string());
    }
    module_results.insert("risk".to_string(), ModuleResult { name: "Risk".to_string(), latency_us: risk_lat, throughput_rps: risk_throughput });
    module_results.insert("execution".to_string(), ModuleResult { name: "Execution".to_string(), latency_us: exec_lat, throughput_rps: exec_throughput });
    let me = Process::myself()?;
    let mem_mb = me.statm()?.resident as f64 * (procfs::page_size() as f64) / (1024.0 * 1024.0);
    let ru = ResourceUsage { cpu_usage_pct: 0.0, memory_usage_mb: mem_mb, io_utilization_pct: 0.0 };

    let report = PerformanceReport {
        module_results,
        e2e_latency_ms: LatencyStats::default(),
        throughput_tps: exec_throughput,
        resource_usage: ru,
        bottlenecks,
        recommendations: Vec::new(),
    };

    println!("\n--- PERFORMANCE REPORT ---\n");
    println!("{}", serde_json::to_string_pretty(&report)?);
    
    Ok(())
}

fn to_us(v: &[Duration]) -> Vec<f64> {
    v.iter().map(|d| d.as_micros() as f64).collect()
}
fn stats(us: &[f64]) -> LatencyStats {
    if us.is_empty() { return LatencyStats::default(); }
    let mut s = us.to_vec();
    s.sort_by(|a,b| a.partial_cmp(b).unwrap());
    let n = s.len();
    let sum: f64 = s.iter().sum();
    let p95 = s[((n as f64 * 0.95).floor() as usize).min(n - 1)];
    let p99 = s[((n as f64 * 0.99).floor() as usize).min(n - 1)];
    LatencyStats {
        min_us: s[0],
        max_us: s[n-1],
        avg_us: sum / n as f64,
        p95_us: p95,
        p99_us: p99,
    }
}
fn count_per_sec(count: usize, secs: u64) -> f64 {
    if secs == 0 { 0.0 } else { count as f64 / secs as f64 }
}
