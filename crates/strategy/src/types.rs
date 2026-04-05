#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Buy,
    Sell,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Decision {
    pub ts: u64,
    pub symbol: u32,
    pub action: Action,
    pub score: f64,
    pub size_frac: f64,
}

impl Decision {
    pub fn valid(&self) -> bool {
        self.ts > 0 && self.score.is_finite() && self.size_frac.is_finite() && self.size_frac >= 0.0
    }
}
