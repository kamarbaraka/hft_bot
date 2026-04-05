use crate::types::{Action, Decision};
use hft_signal::types::Signal;

#[derive(Debug, Clone)]
pub struct ScoreParams {
    pub w_vel: f64,
    pub w_acc: f64,
    pub w_z: f64,
    pub w_vol: f64,
    pub w_slip: f64,
    pub buy_threshold: f64,
    pub sell_threshold: f64,
    pub min_ticks_between_actions: u64,
    pub size_per_score: f64,
}

#[derive(Debug, Clone)]
pub struct PerSymbolState {
    pub last_ema_price: f64,
    pub vel_ema: f64,
    pub vol_ema: f64,
    pub last_action_tick: u64,
    pub initialized: bool,
}

impl PerSymbolState {
    pub fn new() -> Self {
        Self { last_ema_price: 0.0, vel_ema: 0.0, vol_ema: 0.0, last_action_tick: 0, initialized: false }
    }
}

#[inline]
pub fn score_signal(seq_idx: u64, sig: &Signal, st: &mut PerSymbolState, p: &ScoreParams) -> Decision {
    if !sig.valid() {
        return Decision { ts: sig.ts, symbol: sig.symbol, action: Action::Hold, score: 0.0, size_frac: 0.0 };
    }
    if !st.initialized {
        st.initialized = true;
        st.last_ema_price = sig.ema_price;
        st.vel_ema = 0.0;
        st.vol_ema = 0.0;
        return Decision { ts: sig.ts, symbol: sig.symbol, action: Action::Hold, score: 0.0, size_frac: 0.0 };
    }
    let vel = sig.ema_price - st.last_ema_price;
    st.last_ema_price = sig.ema_price;
    st.vol_ema = ema(st.vol_ema, vel.abs(), 0.2);
    let acc = ema(st.vel_ema, vel, 0.2) - st.vel_ema;
    st.vel_ema = ema(st.vel_ema, vel, 0.2);
    let raw = p.w_vel * vel + p.w_acc * acc + p.w_z * sig.zscore - p.w_vol * st.vol_ema - p.w_slip;
    let action = if seq_idx >= st.last_action_tick + p.min_ticks_between_actions {
        if raw >= p.buy_threshold {
            st.last_action_tick = seq_idx;
            Action::Buy
        } else if raw <= p.sell_threshold {
            st.last_action_tick = seq_idx;
            Action::Sell
        } else {
            Action::Hold
        }
    } else {
        Action::Hold
    };
    let size = if raw.abs().is_finite() { (raw.abs() * p.size_per_score).min(1.0) } else { 0.0 };
    Decision { ts: sig.ts, symbol: sig.symbol, action, score: raw, size_frac: size }
}

#[inline]
fn ema(prev: f64, x: f64, alpha: f64) -> f64 {
    alpha * x + (1.0 - alpha) * prev
}

#[cfg(test)]
mod tests {
    use super::*;
    use hft_signal::types::{Decision as SDecision, Signal};

    fn base_params() -> ScoreParams {
        ScoreParams {
            w_vel: 1.0, w_acc: 0.5, w_z: 1.0, w_vol: 0.5, w_slip: 0.0,
            buy_threshold: 0.2, sell_threshold: -0.2, min_ticks_between_actions: 2, size_per_score: 0.1,
        }
    }

    #[test]
    fn deterministic_identical_outputs() {
        let mut s1 = PerSymbolState::new();
        let mut s2 = PerSymbolState::new();
        let p = base_params();
        let seq = [1u64,2,3,4,5,6];
        let zs = [0.0,0.1,0.2,0.3,0.1,-0.1];
        let emap = [10.0,10.05,10.1,10.2,10.18,10.15];
        let mut a = Vec::new();
        let mut b = Vec::new();
        for i in 0..seq.len() {
            let sig = Signal { ts: seq[i], symbol: 1, decision: SDecision::Hold, score: 0.0, zscore: zs[i], ema_price: emap[i] };
            a.push(score_signal(i as u64, &sig, &mut s1, &p));
            b.push(score_signal(i as u64, &sig, &mut s2, &p));
        }
        for (x,y) in a.iter().zip(b.iter()) {
            assert_eq!(x.ts, y.ts);
            assert_eq!(x.symbol, y.symbol);
            assert_eq!(x.action as u8, y.action as u8);
            assert!((x.score - y.score).abs() < 1e-15);
        }
    }
}
