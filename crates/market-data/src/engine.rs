use crate::config::MarketDataConfig;
use crate::error::{MarketDataError, Result};
use crate::types::{Event, Tick};
use crossbeam_queue::ArrayQueue;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, mpsc};
use tokio::time::sleep;
use tracing::{debug, error, info, warn};
use hft_core::metrics;

pub struct MarketDataEngine {
    cfg: MarketDataConfig,
    queue: Arc<ArrayQueue<Tick>>,
    tx_ticks: broadcast::Sender<Tick>,
    attach_rx: mpsc::UnboundedReceiver<mpsc::Receiver<Event>>,
    attach_tx: mpsc::UnboundedSender<mpsc::Receiver<Event>>,
}

pub struct MarketDataHandle {
    pub tick_consumer: TickQueueConsumer,
    tx_ticks: broadcast::Sender<Tick>,
    attach_tx: mpsc::UnboundedSender<mpsc::Receiver<Event>>,
}

#[derive(Clone)]
pub struct TickQueueConsumer {
    queue: Arc<ArrayQueue<Tick>>,
}

impl TickQueueConsumer {
    pub fn try_pop(&self) -> Option<Tick> {
        self.queue.pop()
    }
}

impl MarketDataEngine {
    pub fn new(cfg: MarketDataConfig) -> Self {
        let queue = Arc::new(ArrayQueue::new(cfg.queue_capacity));
        let (tx_ticks, _rx) = broadcast::channel(cfg.queue_capacity);
        let (attach_tx, attach_rx) = mpsc::unbounded_channel();
        Self {
            cfg,
            queue,
            tx_ticks,
            attach_rx,
            attach_tx,
        }
    }

    pub fn handle(&self) -> MarketDataHandle {
        MarketDataHandle {
            tick_consumer: TickQueueConsumer {
                queue: self.queue.clone(),
            },
            tx_ticks: self.tx_ticks.clone(),
            attach_tx: self.attach_tx.clone(),
        }
    }

    pub fn subscribe_ticks(&self) -> broadcast::Receiver<Tick> {
        self.tx_ticks.subscribe()
    }

    pub fn attach_source(&self, rx: mpsc::Receiver<Event>) -> Result<()> {
        self.attach_tx
            .send(rx)
            .map_err(|_| MarketDataError::ChannelClosed)
    }

    pub fn spawn(mut self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let heartbeat = Duration::from_millis(self.cfg.heartbeat_ms);
            let mut backoff = self.cfg.reconnect_min_ms;
            let mut last_event = Instant::now();
            loop {
                let mut rx = match self.attach_rx.recv().await {
                    Some(r) => r,
                    None => break,
                };
                info!("market data source attached");
                loop {
                    tokio::select! {
                        biased;
                        maybe_ev = rx.recv() => {
                            match maybe_ev {
                                Some(ev) => {
                                    last_event = Instant::now();
                                    backoff = self.cfg.reconnect_min_ms;
                                    self.on_event(ev);
                                }
                                None => {
                                    warn!("market data source closed");
                                    break;
                                }
                            }
                        }
                        _ = sleep(heartbeat) => {
                            if last_event.elapsed() >= heartbeat {
                                warn!("market data heartbeat missed");
                                metrics::inc("md.heartbeat.missed");
                            }
                        }
                    }
                }
                let delay = Duration::from_millis(backoff);
                warn!("reconnecting after {}ms", backoff);
                sleep(delay).await;
                backoff = (backoff.saturating_mul(2)).min(self.cfg.reconnect_max_ms);
            }
            info!("market data engine stopped");
        })
    }

    fn on_event(&self, ev: Event) {
        match ev {
            Event::Tick(t) => {
                if !t.valid() {
                    metrics::inc("md.tick.invalid");
                    return;
                }
                if self.queue.push(t).is_err() {
                    metrics::inc("md.tick.dropped.queue_full");
                }
                let _ = self.tx_ticks.send(t);
                metrics::inc("md.tick.ok");
            }
            Event::Trade(tr) => {
                if !tr.valid() {
                    metrics::inc("md.trade.invalid");
                    return;
                }
                metrics::inc("md.trade.ok");
            }
            Event::Top(ob) => {
                if !ob.valid() {
                    metrics::inc("md.top.invalid");
                    return;
                }
                metrics::inc("md.top.ok");
            }
            Event::Heartbeat(_) => {
                metrics::inc("md.heartbeat");
            }
        }
    }
}

impl MarketDataHandle {
    pub fn subscribe_ticks(&self) -> broadcast::Receiver<Tick> {
        self.tx_ticks.subscribe()
    }
    pub fn attach_source(&self, rx: mpsc::Receiver<Event>) -> Result<()> {
        self.attach_tx.send(rx).map_err(|_| MarketDataError::ChannelClosed)
    }
    pub fn tick_consumer(&self) -> TickQueueConsumer {
        self.tick_consumer.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Event, Tick};
    use tokio::sync::mpsc;
    use tokio::time::{timeout, Duration};

    fn test_cfg() -> MarketDataConfig {
        MarketDataConfig {
            ws_endpoints: vec!["wss://x".to_string()],
            rpc_endpoints: vec![],
            heartbeat_ms: 1000,
            reconnect_min_ms: 10,
            reconnect_max_ms: 40,
            queue_capacity: 4096,
            enable_rpc_fallback: true,
            subscribe_symbols: vec![],
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn engine_ingests_ticks() {
        let engine = MarketDataEngine::new(test_cfg());
        let handle = engine.handle();
        let join = engine.spawn();

        let (tx, rx) = mpsc::channel(1024);
        handle.attach_source(rx).unwrap();
        let mut sub = handle.subscribe_ticks();
        for i in 0..1000u64 {
            let t = Tick { ts: i + 1, symbol: 1, price: 1.0 + i as f64, size: 1.0 };
            tx.send(Event::Tick(t)).await.unwrap();
        }
        let mut got = 0;
        while got < 1000 {
            let t = timeout(Duration::from_millis(100), sub.recv()).await.unwrap().unwrap();
            if t.symbol == 1 {
                got += 1;
            }
        }
        drop(tx);
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn engine_reconnects() {
        let engine = MarketDataEngine::new(test_cfg());
        let handle = engine.handle();
        let join = engine.spawn();
        let (tx1, rx1) = mpsc::channel(16);
        handle.attach_source(rx1).unwrap();
        let mut sub = handle.subscribe_ticks();
        tx1.send(Event::Tick(Tick { ts: 1, symbol: 1, price: 1.0, size: 1.0 })).await.unwrap();
        let _ = sub.recv().await.unwrap();
        drop(tx1);
        tokio::time::sleep(Duration::from_millis(30)).await;
        let (tx2, rx2) = mpsc::channel(16);
        handle.attach_source(rx2).unwrap();
        tx2.send(Event::Tick(Tick { ts: 2, symbol: 1, price: 2.0, size: 1.0 })).await.unwrap();
        let t = sub.recv().await.unwrap();
        assert_eq!(t.ts, 2);
        join.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn engine_queue_consumer_pop() {
        let engine = MarketDataEngine::new(test_cfg());
        let handle = engine.handle();
        let consumer = handle.tick_consumer();
        let join = engine.spawn();
        let (tx, rx) = mpsc::channel(16);
        handle.attach_source(rx).unwrap();
        tx.send(Event::Tick(Tick { ts: 1, symbol: 1, price: 1.0, size: 1.0 })).await.unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
        let popped = consumer.try_pop();
        assert!(popped.is_some());
        join.abort();
    }
}
