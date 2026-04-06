use hft_core::metrics::MetricsSink;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
pub struct PerfSink {
    counters: Mutex<HashMap<&'static str, u64>>,
    latencies: Mutex<HashMap<&'static str, Vec<Duration>>>,
    gauges: Mutex<HashMap<&'static str, f64>>,
}

impl PerfSink {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn snapshot_counters(&self) -> HashMap<&'static str, u64> {
        self.counters.lock().unwrap().clone()
    }
    pub fn snapshot_latencies(&self) -> HashMap<&'static str, Vec<Duration>> {
        self.latencies.lock().unwrap().clone()
    }
    pub fn snapshot_gauges(&self) -> HashMap<&'static str, f64> {
        self.gauges.lock().unwrap().clone()
    }
}

impl MetricsSink for PerfSink {
    fn inc_counter(&self, name: &'static str) {
        let mut m = self.counters.lock().unwrap();
        *m.entry(name).or_insert(0) += 1;
    }
    fn add_counter(&self, name: &'static str, value: u64) {
        let mut m = self.counters.lock().unwrap();
        *m.entry(name).or_insert(0) += value;
    }
    fn record_latency(&self, name: &'static str, value: Duration) {
        let mut m = self.latencies.lock().unwrap();
        m.entry(name).or_insert_with(Vec::new).push(value);
    }
    fn record_gauge(&self, name: &'static str, value: f64) {
        let mut m = self.gauges.lock().unwrap();
        m.insert(name, value);
    }
}
