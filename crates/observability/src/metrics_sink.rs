use hft_core::metrics::MetricsSink;
use crossbeam_queue::ArrayQueue;
use std::time::Duration;
use std::sync::Arc;

pub enum MetricEvent {
    Inc(&'static str),
    Add(&'static str, u64),
    Latency(&'static str, Duration),
    Gauge(&'static str, f64),
}

pub struct AsyncMetricsSink {
    queue: Arc<ArrayQueue<MetricEvent>>,
}

impl AsyncMetricsSink {
    pub fn new(capacity: usize) -> Self {
        Self {
            queue: Arc::new(ArrayQueue::new(capacity)),
        }
    }

    pub fn pop(&self) -> Option<MetricEvent> {
        self.queue.pop()
    }
}

impl MetricsSink for AsyncMetricsSink {
    fn inc_counter(&self, name: &'static str) {
        let _ = self.queue.push(MetricEvent::Inc(name));
    }

    fn add_counter(&self, name: &'static str, value: u64) {
        let _ = self.queue.push(MetricEvent::Add(name, value));
    }

    fn record_latency(&self, name: &'static str, value: Duration) {
        let _ = self.queue.push(MetricEvent::Latency(name, value));
    }

    fn record_gauge(&self, name: &'static str, value: f64) {
        let _ = self.queue.push(MetricEvent::Gauge(name, value));
    }
}
