use crate::types::{ExecutionRequest, SignedTx, TxId};
use crate::error::{ExecutionError, Result};
use hft_strategy::types::Decision;

pub trait TxBuilder: Send + Sync + 'static {
    fn build(&self, d: &Decision) -> Result<ExecutionRequest>;
}

pub struct TemplateBuilder;

impl TxBuilder for TemplateBuilder {
    fn build(&self, d: &Decision) -> Result<ExecutionRequest> {
        if !d.valid() {
            return Err(ExecutionError::InvalidInput("decision"));
        }
        let mut payload = Vec::with_capacity(4 + 1 + 8 + 8);
        payload.extend_from_slice(&d.symbol.to_le_bytes());
        payload.push(d.action as u8);
        payload.extend_from_slice(&d.score.to_le_bytes());
        payload.extend_from_slice(&d.size_frac.to_le_bytes());
        Ok(ExecutionRequest { id: TxId::from_decision(d), decision: *d, payload })
    }
}

pub fn sign_request(sign_bytes: &[u8], signer: &dyn crate::signer::Signer, id: TxId) -> Result<SignedTx> {
    let bytes = signer.sign(sign_bytes)?;
    Ok(SignedTx { id, bytes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signer::{MockSigner, Signer};
    use hft_strategy::types::{Action, Decision};

    #[test]
    fn deterministic_payload() {
        let d = Decision { ts: 1, symbol: 7, action: Action::Buy, score: 0.5, size_frac: 0.1 };
        let b = TemplateBuilder;
        let r = b.build(&d).unwrap();
        assert_eq!(r.payload.len(), 4+1+8+8);
        let s = Signer::sign(&MockSigner, &r.payload).unwrap();
        assert_eq!(&s[0..4], &[0xAA,0xBB,0xCC,0xDD]);
    }
}
