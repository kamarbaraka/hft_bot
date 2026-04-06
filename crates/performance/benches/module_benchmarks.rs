use criterion::{black_box, criterion_group, criterion_main, Criterion};
use hft_networking::{NetworkingConfig, NetworkingEngine, RpcEndpoint};
use hft_execution::{config::ExecutionConfig, engine::ExecutionEngine, rpc::FakeRpc, signer::MockSigner, builder::TemplateBuilder};
use hft_risk::{config::RiskConfig, engine::RiskEngine};
use hft_wallet::{WalletConfig, WalletEngine};
use hft_persistence::{PersistenceConfig, PersistenceEngine, types::PersistEvent};
use hft_strategy::types::{Action, Decision};
use tokio::runtime::Runtime;
use tempfile::tempdir;
use hft_core::metrics;
use hft_observability::metrics_sink::AsyncMetricsSink;

fn networking_benchmark(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let cfg = NetworkingConfig {
        rpc_endpoints: vec!["http://localhost:8899".to_string()],
        request_timeout_ms: 1000,
        max_retries: 3,
        backoff_min_ms: 10,
        backoff_max_ms: 100,
        health_check_interval_ms: 10000,
        failure_threshold: 3,
        cooldown_ms: 60000,
    };
    let engine = NetworkingEngine::new(cfg);

    c.bench_function("networking_select_best", |b| {
        b.to_async(&rt).iter(|| async {
            black_box(engine.handle());
        })
    });
}

fn execution_benchmark(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let cfg = ExecutionConfig {
        rpc_endpoints: vec!["http://localhost:8899".to_string()],
        queue_capacity: 4096,
        max_retries: 3,
        timeout_ms: 1000,
        backoff_min_ms: 10,
        backoff_max_ms: 100,
        confirm: false,
        max_inflight: 64,
        idempotency_cache: 2048,
    };
    let engine: ExecutionEngine<FakeRpc, MockSigner, TemplateBuilder> = ExecutionEngine::new(cfg, FakeRpc::new(0), MockSigner, TemplateBuilder);

    c.bench_function("execution_process_decision", |b| {
        b.to_async(&rt).iter(|| async {
            let d = Decision {
                ts: 12345,
                symbol: 1,
                action: Action::Buy,
                score: 0.8,
                size_frac: 0.1,
            };
            let _ = engine.process_decision_bench(d).await;
        })
    });
}

fn risk_benchmark(c: &mut Criterion) {
    let cfg = RiskConfig {
        enabled: true,
        max_symbols: 1000,
        initial_balance: 10000.0,
        max_pos_size_pct: 0.1,
        max_asset_exposure_pct: 0.4,
        max_total_exposure_pct: 0.5,
        circuit_breaker_drawdown_pct: 0.1,
        orders_per_sec: 100,
        order_burst: 10,
        duplicate_window_ticks: 2,
        market_max_staleness_ms: 1000,
        queue_capacity: 4096,
    };
    let engine = RiskEngine::new(cfg);

    c.bench_function("risk_evaluation", |b| {
        b.iter(|| {
            let d = Decision {
                ts: 12345,
                symbol: 1,
                action: Action::Buy,
                score: 0.8,
                size_frac: 0.05,
            };
            black_box(engine.evaluate_bench(d));
        })
    });
}

fn wallet_benchmark(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let key = solana_sdk::signature::Keypair::new();
    let cfg = WalletConfig {
        key_base58: bs58::encode(key.to_bytes()).into_string(),
        rpc_url: "http://localhost:8899".to_string(),
        balance_refresh_ms: 10000,
        timeout_ms: 1000,
    };
    let engine = WalletEngine::new(cfg).unwrap();
    let handle = engine.handle();

    c.bench_function("wallet_signing", |b| {
        b.to_async(&rt).iter(|| async {
            let msg = vec![1, 2, 3, 4];
            black_box(handle.request_signature(msg).unwrap());
        })
    });
}

fn persistence_benchmark(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let dir = tempdir().unwrap();
    let cfg = PersistenceConfig {
        session_storage_path: dir.path().to_path_buf(),
        db_url: "postgres://localhost/test".to_string(),
        buffer_size: 1048576,
        flush_interval_ms: 1000,
        max_file_size_bytes: 1024 * 1024 * 10,
        sync_batch_size: 100,
        sync_retry_count: 3,
    };
    let engine = PersistenceEngine::new(cfg);
    let handle = engine.handle();

    c.bench_function("persistence_persist_event", |b| {
        b.iter(|| {
            let d = Decision {
                ts: 12345,
                symbol: 1,
                action: Action::Buy,
                score: 0.8,
                size_frac: 0.1,
            };
            black_box(handle.persist(PersistEvent::Signal(d)).unwrap());
        })
    });
}

fn observability_benchmark(c: &mut Criterion) {
    let sink: &'static AsyncMetricsSink = Box::leak(Box::new(AsyncMetricsSink::new(8192)));
    let _ = hft_core::metrics::init_metrics(sink);
    c.bench_function("observability_metric_push", |b| {
        b.iter(|| {
            metrics::inc("bench.counter");
            metrics::latency("bench.latency", std::time::Duration::from_micros(10));
        })
    });
}

criterion_group!(
    benches,
    networking_benchmark,
    execution_benchmark,
    risk_benchmark,
    wallet_benchmark,
    persistence_benchmark,
    observability_benchmark
);
criterion_main!(benches);
