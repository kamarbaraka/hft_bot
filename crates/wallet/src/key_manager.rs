use crate::error::{Result, WalletError};
use solana_sdk::signature::{Keypair, Signer};
use zeroize::Zeroize;
use hft_execution::signer::Signer as ExecutionSigner;
use hft_execution::error::Result as ExecutionResult;

pub struct KeyManager {
    keypair: Keypair,
}

impl KeyManager {
    pub fn new(key_base58: &str) -> Result<Self> {
        let mut key_bytes = bs58::decode(key_base58)
            .into_vec()
            .map_err(|_| WalletError::Config("Invalid WALLET_PRIVATE_KEY format"))?;
        
        let keypair = Keypair::from_bytes(&key_bytes)
            .map_err(|_| WalletError::Config("Invalid SOLANA private key bytes"))?;
            
        // Zeroize the intermediate buffer
        key_bytes.zeroize();
        
        Ok(Self { keypair })
    }

    pub fn pubkey(&self) -> solana_sdk::pubkey::Pubkey {
        self.keypair.pubkey()
    }

    pub fn sign_message(&self, message: &[u8]) -> Result<Vec<u8>> {
        let signature = self.keypair.sign_message(message);
        Ok(signature.as_ref().to_vec())
    }
}

// Implement ExecutionSigner for integration with execution module
impl ExecutionSigner for KeyManager {
    fn sign(&self, message: &[u8]) -> ExecutionResult<Vec<u8>> {
        self.sign_message(message).map_err(|_| {
            hft_execution::error::ExecutionError::Signer("Wallet signing failed")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solana_sdk::signature::Signer;

    #[test]
    fn test_key_loading_and_signing() {
        let kp = Keypair::new();
        let base58 = bs58::encode(kp.to_bytes()).into_string();
        
        let km = KeyManager::new(&base58).unwrap();
        assert_eq!(km.pubkey(), kp.pubkey());
        
        let msg = b"hello solana";
        let sig_bytes = km.sign_message(msg).unwrap();
        let sig = solana_sdk::signature::Signature::try_from(sig_bytes.as_slice()).unwrap();
        assert!(sig.verify(&kp.pubkey().to_bytes(), msg));
    }
}
