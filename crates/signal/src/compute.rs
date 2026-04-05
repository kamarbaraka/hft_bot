use crate::types::{Decision, Signal};
use hft_market_data::types::Tick;

#[derive(Debug, Clone)]
pub struct IndicatorState {
    initialized: bool,
    last_ts: u64,
    last_price: f64,
    ema_price: f64,
    ema_return: f64,
    var_return: f64,
    last_signal_tick: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct IndicatorParams {
    pub price_ema_alpha: f64,
    pub return_ema_alpha: f64,
    pub var_beta: f64,
    pub z_upper: f64,
    pub z_lower: f64,
    pub min_ticks_between_signals: u64,
    pub max_stale_ms: u64,
}

impl IndicatorState {
    pub fn new() -> Self {
        Self {
            initialized: false,
            last_ts: 0,
            last_price: 0.0,
            ema_price: 0.0,
            ema_return: 0.0,
            var_return: 0.0,
            last_signal_tick: 0,
        }
    }

    pub fn update(&mut self, tick_idx: u64, t: &Tick, p: IndicatorParams) -> Option<Signal> {
        if t.ts == 0 || !t.price.is_finite() || t.price <= 0.0 {
            return None;
        }
        if self.initialized && t.ts < self.last_ts {
            return None;
        }
        if self.initialized {
            let dt = t.ts - self.last_ts;
            if dt as u64 > p.max_stale_ms {
                return None;
            }
        }
        if !self.initialized {
            self.initialized = true;
            self.last_ts = t.ts;
            self.last_price = t.price;
            self.ema_price = t.price;
            self.ema_return = 0.0;
            self.var_return = 0.0;
            return Some(Signal {
                ts: t.ts,
                symbol: t.symbol,
                decision: Decision::Hold,
                score: 0.0,
                zscore: 0.0,
                ema_price: t.price,
            });
        }
        let r = (t.price / self.last_price).ln();
        self.ema_price = ema_update(self.ema_price, t.price, p.price_ema_alpha);
        self.ema_return = ema_update(self.ema_return, r, p.return_ema_alpha);
        let diff = r - self.ema_return;
        self.var_return = ema_update(self.var_return, diff * diff, p.var_beta);
        self.last_ts = t.ts;
        self.last_price = t.price;
        let z = if self.var_return > 0.0 {
            self.ema_return / (self.var_return.sqrt() + 1e-12)
        } else {
            0.0
        };
        let decision = if tick_idx >= self.last_signal_tick + p.min_ticks_between_signals {
            if z >= p.z_upper {
                self.last_signal_tick = tick_idx;
                Decision::Buy
            } else if z <= p.z_lower {
                self.last_signal_tick = tick_idx;
                Decision::Sell
            } else {
                Decision::Hold
            }
        } else {
            Decision::Hold
        };
        let score = z;
        Some(Signal {
            ts: t.ts,
            symbol: t.symbol,
            decision,
            score,
            zscore: z,
            ema_price: self.ema_price,
        })
    }
}

#[inline]
pub fn ema_update(prev: f64, x: f64, alpha: f64) -> f64 {
    alpha * x + (1.0 - alpha) * prev
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_return_and_ema() {
        let mut s = IndicatorState::new();
        let p = IndicatorParams {
            price_ema_alpha: 0.5,
            return_ema_alpha: 0.5,
            var_beta: 0.5,
            z_upper: 1.0,
            z_lower: -1.0,
            min_ticks_between_signals: 2,
            max_stale_ms: 10_000,
        };
        let t1 = Tick { ts: 1, symbol: 1, price: 100.0, size: 1.0 };
        let t2 = Tick { ts: 2, symbol: 1, price: 110.0, size: 1.0 };
        let _ = s.update(0, &t1, p).unwrap();
        let sig2 = s.update(1, &t2, p).unwrap();
        let lr = (110.0f64/100.0f64).ln();
        assert!((s.ema_return - (0.5*lr + 0.5*0.0)).abs() < 1e-12);
        assert!((sig2.ema_price - (0.5*110.0 + 0.5*100.0)).abs() < 1e-12);
    }

    #[test]
    fn determinism_same_inputs_same_outputs() {
        let ts = [100u64, 101, 102, 103, 104];
        let ps = [10.0, 10.1, 10.2, 10.05, 10.2];
        let p = IndicatorParams {
            price_ema_alpha: 0.2,
            return_ema_alpha: 0.2,
            var_beta: 0.2,
            z_upper: 2.0,
            z_lower: -2.0,
            min_ticks_between_signals: 2,
            max_stale_ms: 10_000,
        };
        let mut s1 = IndicatorState::new();
        let mut s2 = IndicatorState::new();
        let mut out1 = Vec::new();
        let mut out2 = Vec::new();
        for (i, (&t, &p0)) in ts.iter().zip(ps.iter()).enumerate() {
            let tick = Tick { ts: t, symbol: 7, price: p0, size: 1.0 };
            out1.push(s1.update(i as u64, &tick, p).unwrap());
            out2.push(s2.update(i as u64, &tick, p).unwrap());
        }
        assert_eq!(out1.len(), out2.len());
        for (a, b) in out1.iter().zip(out2.iter()) {
            assert_eq!(a.ts, b.ts);
            assert_eq!(a.symbol, b.symbol);
            assert!((a.zscore - b.zscore).abs() < 1e-15);
            assert_eq!(a.decision as u8, b.decision as u8);
        }
    }
}
