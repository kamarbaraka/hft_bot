use crate::error::{Result, WalletError};
use std::env;

#[derive(Debug, Clone)]
pub struct WalletConfig {
    pub key_base58: String,
    pub rpc_url: String,
    pub balance_refresh_ms: u64,
    pub timeout_ms: u64,
}

impl Default for WalletConfig {
    fn default() -> Self {
        Self {
            key_base58: "5M9qvFidD9S3v5V6z8S7z8S7z8S7z8S7z8S7z8S7z8S7z8S7z8S7z8S7z8S7z8S7z8S7".to_string(), // dummy but closer to 64 bytes
            rpc_url: "http://localhost:8899".to_string(),
            balance_refresh_ms: 5000,
            timeout_ms: 2000,
        }
    }
}

impl WalletConfig {
    pub fn load_from_env() -> Result<Self> {
        let key_base58 = env::var("WALLET_PRIVATE_KEY")
            .map_err(|_| WalletError::Config("WALLET_PRIVATE_KEY missing"))?;
        
        let rpc_url = env::var("WALLET_RPC_URL")
            .unwrap_or_else(|_| "https://api.mainnet-beta.solana.com".to_string());
        
        let balance_refresh_ms = env::var("WALLET_BALANCE_REFRESH_MS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5000);
            
        let timeout_ms = env::var("WALLET_TIMEOUT_MS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(2000);

        let cfg = Self {
            key_base58,
            rpc_url,
            balance_refresh_ms,
            timeout_ms,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if self.key_base58.is_empty() {
            return Err(WalletError::Config("WALLET_PRIVATE_KEY empty"));
        }
        if self.rpc_url.is_empty() {
            return Err(WalletError::Config("WALLET_RPC_URL empty"));
        }
        Ok(())
    }
}
