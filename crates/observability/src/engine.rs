use crate::config::ObservabilityConfig;
use crate::error::{ObservabilityError, Result};
use crate::metrics_sink::{AsyncMetricsSink, MetricEvent};
use hft_core::telemetry::{init_logging, LogLevel};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::time::{interval, Duration};
use tracing::info;
use tracing_subscriber::fmt;
use tracing_subscriber::prelude::*;
use tracing_subscriber::EnvFilter;

pub struct ObservabilityEngine {
    cfg: ObservabilityConfig,
    metrics_sink: Arc<AsyncMetricsSink>,
}

impl ObservabilityEngine {
    pub fn new(cfg: ObservabilityConfig) -> Result<Self> {
        let metrics_sink = Arc::new(AsyncMetricsSink::new(cfg.metrics_buffer_size));
        Ok(Self { cfg, metrics_sink })
    }

    pub fn init_telemetry(&self) -> Result<()> {
        // Initialize logging
        let level = LogLevel::from_str(&self.cfg.log_level)
            .unwrap_or(LogLevel::Info);
        
        // Custom initialization for structured logging if JSON is requested
        if self.cfg.log_format == "json" {
            let filter = EnvFilter::from_default_env()
                .add_directive(self.cfg.log_level.parse().unwrap_or(tracing::Level::INFO.into()));
            
            let fmt_layer = fmt::layer()
                .json()
                .with_ansi(false)
                .with_timer(fmt::time::ChronoUtc::rfc_3339())
                .with_target(true)
                .with_thread_ids(true)
                .with_line_number(true)
                .with_file(true);

            tracing_subscriber::registry()
                .with(filter)
                .with(fmt_layer)
                .try_init()
                .map_err(|_| ObservabilityError::AlreadyInitialized("logging"))?;
        } else {
            init_logging(level).map_err(|_| ObservabilityError::AlreadyInitialized("logging"))?;
        }

        // Initialize metrics in hft_core
        // Note: AsyncMetricsSink implements MetricsSink. We leak it to satisfy the 'static requirement
        // in hft_core::metrics::init_metrics. This is acceptable for a long-running engine.
        let leaked_sink: &'static AsyncMetricsSink = Box::leak(Box::new(AsyncMetricsSink::new(self.cfg.metrics_buffer_size)));
        hft_core::metrics::init_metrics(leaked_sink).map_err(|_| ObservabilityError::AlreadyInitialized("metrics"))?;

        info!("Observability module initialized (logs={}, metrics={})", self.cfg.log_format, self.cfg.metrics_enabled);
        Ok(())
    }

    pub fn spawn(self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut flush_interval = interval(Duration::from_millis(self.cfg.metrics_flush_interval_ms));
            let mut stats: HashMap<&'static str, MetricStats> = HashMap::new();

            loop {
                flush_interval.tick().await;
                
                // Aggregate metrics from the sink
                let mut count = 0;
                while let Some(event) = self.metrics_sink.pop() {
                    count += 1;
                    match event {
                        MetricEvent::Inc(name) => {
                            stats.entry(name).or_default().count += 1;
                        }
                        MetricEvent::Add(name, val) => {
                            stats.entry(name).or_default().count += val;
                        }
                        MetricEvent::Latency(name, val) => {
                            let s = stats.entry(name).or_default();
                            s.count += 1;
                            s.sum += val.as_micros() as f64;
                            s.min = s.min.min(val.as_micros() as f64);
                            s.max = s.max.max(val.as_micros() as f64);
                        }
                        MetricEvent::Gauge(name, val) => {
                            stats.entry(name).or_default().last_gauge = Some(val);
                        }
                    }
                    
                    if count > 10000 { break; } // Safety break
                }

                if count > 0 {
                    self.report_metrics(&stats);
                    // Reset stats for counters/histograms but keep gauges if needed?
                    // For now we reset for simplicity.
                    stats.clear();
                }
            }
        })
    }

    fn report_metrics(&self, stats: &HashMap<&'static str, MetricStats>) {
        for (name, s) in stats {
            if s.sum > 0.0 {
                // This is a latency metric
                let avg = s.sum / s.count as f64;
                info!(
                    metric = name,
                    count = s.count,
                    avg_us = avg,
                    min_us = s.min,
                    max_us = s.max,
                    "metrics_report"
                );
            } else if let Some(g) = s.last_gauge {
                info!(
                    metric = name,
                    value = g,
                    "metrics_report"
                );
            } else {
                info!(
                    metric = name,
                    count = s.count,
                    "metrics_report"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hft_core::metrics;
    use std::time::Duration;
    use tokio::time::sleep;

    #[tokio::test]
    async fn test_observability_pipeline() {
        let cfg = ObservabilityConfig {
            log_level: "INFO".to_string(),
            log_format: "text".to_string(),
            metrics_flush_interval_ms: 100,
            metrics_buffer_size: 1024,
            metrics_enabled: true,
        };

        let engine = ObservabilityEngine::new(cfg).unwrap();
        engine.init_telemetry().unwrap();
        let _handle = engine.spawn();

        // Record some metrics
        metrics::inc("test_counter");
        metrics::add("test_add", 5);
        metrics::latency("test_latency", Duration::from_micros(100));
        metrics::gauge("test_gauge", 42.0);

        // Wait for flush
        sleep(Duration::from_millis(200)).await;
    }
}

#[derive(Default)]
struct MetricStats {
    count: u64,
    sum: f64,
    min: f64,
    max: f64,
    last_gauge: Option<f64>,
}
