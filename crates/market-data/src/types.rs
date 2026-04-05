#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Tick {
    pub ts: u64,
    pub symbol: u32,
    pub price: f64,
    pub size: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Trade {
    pub ts: u64,
    pub symbol: u32,
    pub price: f64,
    pub size: f64,
    pub side: Side,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct OrderBookTop {
    pub ts: u64,
    pub symbol: u32,
    pub best_bid_px: f64,
    pub best_bid_sz: f64,
    pub best_ask_px: f64,
    pub best_ask_sz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Tick(Tick),
    Trade(Trade),
    Top(OrderBookTop),
    Heartbeat(u64),
}

impl Tick {
    pub fn valid(&self) -> bool {
        self.ts > 0 && self.price.is_finite() && self.price > 0.0 && self.size.is_finite() && self.size >= 0.0
    }
}

impl Trade {
    pub fn valid(&self) -> bool {
        self.ts > 0 && self.price.is_finite() && self.price > 0.0 && self.size.is_finite() && self.size > 0.0
    }
}

impl OrderBookTop {
    pub fn valid(&self) -> bool {
        self.ts > 0
            && self.best_bid_px.is_finite()
            && self.best_ask_px.is_finite()
            && self.best_bid_sz.is_finite()
            && self.best_ask_sz.is_finite()
            && self.best_bid_px > 0.0
            && self.best_ask_px > 0.0
            && self.best_bid_sz >= 0.0
            && self.best_ask_sz >= 0.0
            && self.best_bid_px <= self.best_ask_px
    }
}
