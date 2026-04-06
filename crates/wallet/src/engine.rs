use crate::config::WalletConfig;
use crate::error::{Result, WalletError};
use crate::key_manager::KeyManager;
use crate::balance::BalanceTracker;
use crate::types::{WalletCommand, WalletEvent};
use solana_client::rpc_client::RpcClient;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};
use tokio::time::{interval, Duration};
use tracing::error;

pub struct WalletEngine {
    cfg: WalletConfig,
    key_manager: Arc<KeyManager>,
    balance_tracker: Arc<BalanceTracker>,
    tx_events: broadcast::Sender<WalletEvent>,
    cmd_rx: mpsc::UnboundedReceiver<WalletCommand>,
    cmd_tx: mpsc::UnboundedSender<WalletCommand>,
}

#[derive(Clone)]
pub struct WalletHandle {
    tx_events: broadcast::Sender<WalletEvent>,
    cmd_tx: mpsc::UnboundedSender<WalletCommand>,
    pubpubkey: solana_sdk::pubkey::Pubkey,
}

impl WalletEngine {
    pub fn new(cfg: WalletConfig) -> Result<Self> {
        let key_manager = Arc::new(KeyManager::new(&cfg.key_base58)?);
        let rpc = Arc::new(RpcClient::new(cfg.rpc_url.clone()));
        let balance_tracker = Arc::new(BalanceTracker::new(rpc, key_manager.pubkey()));
        
        let (tx_events, _) = broadcast::channel(1024);
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        
        Ok(Self {
            cfg,
            key_manager,
            balance_tracker,
            tx_events,
            cmd_rx,
            cmd_tx,
        })
    }

    pub fn handle(&self) -> WalletHandle {
        WalletHandle {
            tx_events: self.tx_events.clone(),
            cmd_tx: self.cmd_tx.clone(),
            pubpubkey: self.key_manager.pubkey(),
        }
    }

    pub fn spawn(mut self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut balance_interval = interval(Duration::from_millis(self.cfg.balance_refresh_ms));
            
            loop {
                tokio::select! {
                    _ = balance_interval.tick() => {
                        if let Err(e) = self.refresh_balance().await {
                            error!("Failed to refresh balance: {}", e);
                        }
                    }
                    Some(cmd) = self.cmd_rx.recv() => {
                        match cmd {
                            WalletCommand::RefreshBalance => {
                                if let Err(e) = self.refresh_balance().await {
                                    error!("Manual balance refresh failed: {}", e);
                                }
                            }
                            WalletCommand::SignRequest { message } => {
                                match self.key_manager.sign_message(&message) {
                                    Ok(signature) => {
                                        let _ = self.tx_events.send(WalletEvent::SignedResponse { signature });
                                    }
                                    Err(e) => {
                                        error!("Signing failed: {}", e);
                                    }
                                }
                            }
                        }
                    }
                    else => break,
                }
            }
        })
    }

    async fn refresh_balance(&self) -> Result<()> {
        let balance = self.balance_tracker.fetch_balance().await?;
        let _ = self.tx_events.send(WalletEvent::BalanceUpdated(balance));
        Ok(())
    }
}

impl WalletHandle {
    pub fn subscribe(&self) -> broadcast::Receiver<WalletEvent> {
        self.tx_events.subscribe()
    }

    pub fn pubkey(&self) -> solana_sdk::pubkey::Pubkey {
        self.pubpubkey
    }

    pub fn request_balance_refresh(&self) -> Result<()> {
        self.cmd_tx.send(WalletCommand::RefreshBalance).map_err(|_| WalletError::ChannelClosed)
    }

    pub fn request_signature(&self, message: Vec<u8>) -> Result<()> {
        self.cmd_tx.send(WalletCommand::SignRequest { message }).map_err(|_| WalletError::ChannelClosed)
    }
}
