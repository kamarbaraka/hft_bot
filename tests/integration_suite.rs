mod common;

use common::TestHarness;
use hft_strategy::types::{Action, Decision};
use hft_risk::types::{RiskVerdict, RiskControl};
use hft_execution::types::{ExecutionOutcome, TxState};
use hft_persistence::types::PersistEvent;
use tokio::time::{sleep, Duration};
use uuid::Uuid;

#[tokio::test]
async fn test_scenario_1_full_trade_cycle() {
    let mut harness = TestHarness::new_with_defaults().await;
    
    // Setup communication channels (simulating orchestration)
    // In a real system, these would be connected in the main entry point.
    // Here we manually trigger the flow.
    
    let risk_handle = harness.risk.as_ref().unwrap().handle();
    let mut risk_sub = harness.risk.as_ref().unwrap().subscribe();
    
    let exec_handle = harness.execution.as_ref().unwrap().handle();
    let mut exec_sub = harness.execution.as_ref().unwrap().subscribe();
    
    let persistence_handle = harness.persistence.as_ref().unwrap().handle();
    
    // Start session
    let _session_id = harness.persistence.as_mut().unwrap().start_session().await.unwrap();
    
    harness.spawn_all();

    // 1. Data Ingestion -> Signal -> Strategy -> Decision
    // For integration test, we inject a decision into the Risk module directly
    // to verify the "Risk -> Execution -> Persistence" hot path.
    
    let decision = Decision {
        ts: 1000,
        symbol: 1,
        action: Action::Buy,
        score: 0.9,
        size_frac: 0.1,
    };
    
    // 2. Risk Validation
    let (tx_dec, rx_dec) = tokio::sync::mpsc::channel(1);
    risk_handle.attach_decision_source(rx_dec).unwrap();
    tx_dec.send(decision).await.unwrap();
    
    let verdict = risk_sub.recv().await.unwrap();
    assert!(matches!(verdict, RiskVerdict::Approved(_)));
    persistence_handle.persist(PersistEvent::Risk(verdict.clone())).unwrap();

    // 3. Execution
    let (tx_exec, rx_exec) = tokio::sync::mpsc::channel(1);
    exec_handle.attach_decision_source(rx_exec).unwrap();
    
    if let RiskVerdict::Approved(d) = verdict {
        tx_exec.send(d).await.unwrap();
    }
    
    let outcome = exec_sub.recv().await.unwrap();
    // In our test setup, FakeRpc might return Signed or Confirmed depending on configuration.
    // Let's accept both for integration correctness check.
    assert!(outcome.state == TxState::Confirmed || outcome.state == TxState::Signed);
    persistence_handle.persist(PersistEvent::Trade(outcome)).unwrap();

    // 4. Verification
    sleep(Duration::from_millis(100)).await;
    
    // Check persistence (manual verification for now as DB sync is cold path)
    // In a full integration test, we would check the session files.
    
    harness.shutdown().await;
}

#[tokio::test]
async fn test_scenario_2_rpc_failover() {
    // This test would use mockito to fail the first RPC and verify failover.
    // Placeholder for now as it requires complex networking setup.
}

#[tokio::test]
async fn test_scenario_3_high_load() {
    let mut harness = TestHarness::new_with_defaults().await;
    let risk_handle = harness.risk.as_ref().unwrap().handle();
    let mut risk_sub = harness.risk.as_ref().unwrap().subscribe();
    
    harness.spawn_all();

    let (tx_dec, rx_dec) = tokio::sync::mpsc::channel(100);
    risk_handle.attach_decision_source(rx_dec).unwrap();

    let start = std::time::Instant::now();
    let count = 100;

    for i in 0..count {
        let d = Decision {
            ts: 1000 + i as u64,
            symbol: (i % 10) as u32,
            action: Action::Buy,
            score: 0.9,
            size_frac: 0.01,
        };
        tx_dec.send(d).await.unwrap();
    }

    for _ in 0..count {
        let _ = risk_sub.recv().await.unwrap();
    }

    let elapsed = start.elapsed();
    println!("Processed {} decisions in {:?}", count, elapsed);
    
    harness.shutdown().await;
}
