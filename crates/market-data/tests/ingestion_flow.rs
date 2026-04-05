use hft_market_data::config::MarketDataConfig;
use hft_market_data::engine::MarketDataEngine;
use hft_market_data::types::{Event, Tick};
use tokio::sync::mpsc;

fn cfg_for(cap: usize) -> MarketDataConfig {
    MarketDataConfig {
        ws_endpoints: vec!["wss://x".to_string()],
        rpc_endpoints: vec![],
        heartbeat_ms: 1000,
        reconnect_min_ms: 10,
        reconnect_max_ms: 40,
        queue_capacity: cap,
        enable_rpc_fallback: true,
        subscribe_symbols: vec![],
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn rejects_malformed_tick() {
    let engine = MarketDataEngine::new(cfg_for(1024));
    let handle = engine.handle();
    let join = engine.spawn();
    let (tx, rx) = mpsc::channel(16);
    handle.attach_source(rx).unwrap();
    tx.send(Event::Tick(Tick { ts: 1, symbol: 1, price: 0.0, size: 1.0 })).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    let consumer = handle.tick_consumer();
    assert!(consumer.try_pop().is_none());
    join.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn stress_high_frequency_ticks() {
    let n: u32 = 50_000;
    let engine = MarketDataEngine::new(cfg_for(65_536));
    let handle = engine.handle();
    let join = engine.spawn();
    let (tx, rx) = mpsc::channel(8192);
    handle.attach_source(rx).unwrap();
    for i in 0..n {
        tx.send(Event::Tick(Tick { ts: i as u64 + 1, symbol: 42, price: 1.0 + i as f64 * 1e-6, size: 1.0 })).await.unwrap();
    }
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let consumer = handle.tick_consumer();
    let mut popped = 0u32;
    while let Some(_t) = consumer.try_pop() {
        popped += 1;
        if popped >= n { break; }
    }
    assert!(popped >= n - 100);
    join.abort();
}
