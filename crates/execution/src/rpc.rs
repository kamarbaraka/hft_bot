use crate::error::{ExecutionError, Result};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::time::{sleep, Duration};

pub trait RpcClient: Send + Sync + 'static {
    fn send_tx<'a>(&'a self, tx: &'a [u8]) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String>> + Send + 'a>>;
    fn confirm<'a>(&'a self, sig: &'a str, timeout_ms: u64) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<bool>> + Send + 'a>>;
}

pub struct FakeRpc {
    counter: AtomicU64,
    fail_first_n: u32,
}

impl FakeRpc {
    pub fn new(fail_first_n: u32) -> Self {
        Self { counter: AtomicU64::new(0), fail_first_n }
    }
}

impl RpcClient for FakeRpc {
    fn send_tx<'a>(&'a self, _tx: &'a [u8]) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String>> + Send + 'a>> {
        Box::pin(async move {
            let n = self.counter.fetch_add(1, Ordering::Relaxed) as u32 + 1;
            if n <= self.fail_first_n {
                return Err(ExecutionError::Rpc("send_fail"));
            }
            let sig = format!("SIG{:016X}", n);
            Ok(sig)
        })
    }
    fn confirm<'a>(&'a self, _sig: &'a str, timeout_ms: u64) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<bool>> + Send + 'a>> {
        Box::pin(async move {
            sleep(Duration::from_millis((timeout_ms / 3).min(50))).await;
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fake_rpc_retries() {
        let rpc = FakeRpc::new(1);
        let e1 = rpc.send_tx(&[1,2,3]).await.err().unwrap();
        let s = rpc.send_tx(&[1,2,3]).await.unwrap();
        assert!(s.starts_with("SIG"));
        match e1 {
            ExecutionError::Rpc(_) => {}
            _ => panic!(),
        }
    }
}
