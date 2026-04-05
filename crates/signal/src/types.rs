#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Buy,
    Sell,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Signal {
    pub ts: u64,
    pub symbol: u32,
    pub decision: Decision,
    pub score: f64,
    pub zscore: f64,
    pub ema_price: f64,
}

impl Signal {
    pub fn valid(&self) -> bool {
        self.ts > 0 && self.ema_price.is_finite() && self.zscore.is_finite() && self.score.is_finite()
    }
}
