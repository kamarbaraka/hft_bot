use crate::error::{ExecutionError, Result};

pub trait Signer: Send + Sync + 'static {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>>;
}

pub struct MockSigner;
impl Signer for MockSigner {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(message.len() + 4);
        out.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
        out.extend_from_slice(message);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mock_signer_deterministic() {
        let s = MockSigner;
        let a = s.sign(b"abc").unwrap();
        let b = s.sign(b"abc").unwrap();
        assert_eq!(a, b);
    }
}
