use crate::error::{CoreError, Result};
use std::sync::OnceLock;
use std::time::Duration;

pub trait MetricsSink: Send + Sync + 'static {
    fn inc_counter(&self, name: &'static str);
    fn add_counter(&self, name: &'static str, value: u64);
    fn record_latency(&self, name: &'static str, value: Duration);
    fn record_gauge(&self, name: &'static str, value: f64);
}

struct Noop;
impl MetricsSink for Noop {
    fn inc_counter(&self, _name: &'static str) {}
    fn add_counter(&self, _name: &'static str, _value: u64) {}
    fn record_latency(&self, _name: &'static str, _value: Duration) {}
    fn record_gauge(&self, _name: &'static str, _value: f64) {}
}

static SINK: OnceLock<&'static dyn MetricsSink> = OnceLock::new();
static NOOP: Noop = Noop;

pub fn init_metrics(sink: &'static dyn MetricsSink) -> Result<()> {
    SINK.set(sink).map_err(|_| CoreError::AlreadyInitialized("metrics"))
}

fn get() -> &'static dyn MetricsSink {
    SINK.get().copied().unwrap_or(&NOOP)
}

pub fn inc(name: &'static str) {
    get().inc_counter(name);
}

pub fn add(name: &'static str, value: u64) {
    get().add_counter(name, value);
}

pub fn latency(name: &'static str, value: Duration) {
    get().record_latency(name, value);
}

pub fn gauge(name: &'static str, value: f64) {
    get().record_gauge(name, value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TestSink {
        hits: AtomicU64,
    }
    impl MetricsSink for TestSink {
        fn inc_counter(&self, _name: &'static str) {
            self.hits.fetch_add(1, Ordering::Relaxed);
        }
        fn add_counter(&self, _name: &'static str, value: u64) {
            self.hits.fetch_add(value, Ordering::Relaxed);
        }
        fn record_latency(&self, _name: &'static str, v: Duration) {
            let _ = v;
            self.hits.fetch_add(1, Ordering::Relaxed);
        }
        fn record_gauge(&self, _name: &'static str, _value: f64) {
            self.hits.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn metrics_noop_by_default() {
        inc("x");
        add("y", 5);
        latency("z", Duration::from_nanos(1));
        gauge("g", 1.0);
    }

    #[test]
    fn metrics_custom_sink() {
        static S: TestSink = TestSink {
            hits: AtomicU64::new(0),
        };
        let _ = init_metrics(&S);
        inc("a");
        add("b", 2);
        latency("c", Duration::from_nanos(2));
        gauge("d", 1.0);
        assert!(S.hits.load(Ordering::Relaxed) >= 4);
    }
}
