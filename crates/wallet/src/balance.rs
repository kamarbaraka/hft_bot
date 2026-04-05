use crate::error::{Result, WalletError};
use crate::types::Balance;
use solana_client::rpc_client::RpcClient;
use solana_sdk::pubkey::Pubkey;
use std::sync::Arc;

pub struct BalanceTracker {
    rpc: Arc<RpcClient>,
    pubkey: Pubkey,
}

impl BalanceTracker {
    pub fn new(rpc: Arc<RpcClient>, pubkey: Pubkey) -> Self {
        Self { rpc, pubkey }
    }

    pub async fn fetch_balance(&self) -> Result<Balance> {
        let sol_lamports = self.rpc.get_balance(&self.pubkey)
            .map_err(|e| WalletError::Rpc(e.to_string()))?;
        
        let sol = sol_lamports as f64 / 1_000_000_000.0;
        
        // In a real implementation, we would also fetch token balances
        // For now, we return an empty list of token balances
        let tokens = Vec::new();
        
        Ok(Balance {
            sol,
            tokens,
            ts: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
        })
    }
}
