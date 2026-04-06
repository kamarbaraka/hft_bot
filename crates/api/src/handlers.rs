use axum::{extract::State, response::IntoResponse, Json};
use crate::rate_limit::RateLimiter;
use hft_risk::engine::RiskHandle;
use hft_risk::types::RiskControl;
use hft_execution::engine::ExecutionHandle;
use hft_wallet::engine::WalletHandle;
use hft_persistence::engine::PersistenceHandle;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::time::Instant;

#[derive(Serialize)]
pub struct ErrorDetail {
    pub code: String,
    pub message: String,
}
#[derive(Serialize)]
pub struct ErrorResponse {
    pub error: ErrorDetail,
}

#[derive(Clone)]
pub struct AppState {
    pub start: Instant,
    pub rate: RateLimiter,
    pub risk: RiskHandle,
    pub execution: ExecutionHandle,
    pub wallet: WalletHandle,
    pub persistence: PersistenceHandle,
}

#[derive(Serialize)]
pub struct SystemStatus {
    pub status: String,
    pub uptime: u64,
    pub latency_ms: u64,
}

#[derive(Deserialize)]
pub struct StartTradingReq {
    pub capital: f64,
    pub strategy: String,
}
#[derive(Serialize)]
pub struct StartTradingResp {
    pub status: String,
}
#[derive(Serialize)]
pub struct StopTradingResp {
    pub status: String,
}

#[derive(Serialize)]
pub struct Position {
    pub token: String,
    pub amount: f64,
    pub value: f64,
}
#[derive(Serialize)]
pub struct PortfolioResp {
    pub balance: f64,
    pub positions: Vec<Position>,
}

#[derive(Serialize)]
pub struct Trade {
    pub id: String,
    pub token: String,
    pub profit: f64,
}

#[derive(Deserialize)]
pub struct WithdrawReq {
    pub amount: f64,
    pub address: String,
}
#[derive(Serialize)]
pub struct WithdrawResp {
    pub status: String,
}

pub async fn system_status(State(st): State<Arc<AppState>>) -> axum::response::Response {
    let uptime = st.start.elapsed().as_secs();
    let resp = SystemStatus { status: "running".to_string(), uptime, latency_ms: 0 };
    (axum::http::StatusCode::OK, Json(resp)).into_response()
}

pub async fn start_trading(State(st): State<Arc<AppState>>) -> axum::response::Response {
    match st.risk.send_control(RiskControl::Resume) {
        Ok(_) => {
            let resp = StartTradingResp { status: "started".to_string() };
            (axum::http::StatusCode::OK, Json(resp)).into_response()
        }
        Err(e) => {
            let resp = ErrorResponse { error: ErrorDetail { code: "RISK_ERROR".into(), message: e.to_string() } };
            (axum::http::StatusCode::INTERNAL_SERVER_ERROR, Json(resp)).into_response()
        }
    }
}

pub async fn stop_trading(State(st): State<Arc<AppState>>) -> axum::response::Response {
    match st.risk.send_control(RiskControl::Halt) {
        Ok(_) => {
            let resp = StopTradingResp { status: "stopped".to_string() };
            (axum::http::StatusCode::OK, Json(resp)).into_response()
        }
        Err(e) => {
            let resp = ErrorResponse { error: ErrorDetail { code: "RISK_ERROR".into(), message: e.to_string() } };
            (axum::http::StatusCode::INTERNAL_SERVER_ERROR, Json(resp)).into_response()
        }
    }
}

pub async fn portfolio(State(st): State<Arc<AppState>>) -> axum::response::Response {
    // In a real app, we'd query a shared state or DB. For now, we return a mock.
    let _ = st.wallet;
    let resp = PortfolioResp { balance: 1000.0, positions: vec![Position { token: "SOL".into(), amount: 10.0, value: 1000.0 }] };
    (axum::http::StatusCode::OK, Json(resp)).into_response()
}

pub async fn trades(State(st): State<Arc<AppState>>) -> axum::response::Response {
    // In a real app, we'd query persistence. For now, we return a mock.
    let _ = st.persistence;
    let list = vec![Trade { id: "1".into(), token: "SOL".into(), profit: 0.5 }];
    (axum::http::StatusCode::OK, Json(list)).into_response()
}

pub async fn withdraw(State(st): State<Arc<AppState>>, Json(req): Json<WithdrawReq>) -> axum::response::Response {
    // In a real app, we'd invoke wallet/execution.
    let _ = st;
    let _ = req;
    let resp = WithdrawResp { status: "submitted".to_string() };
    (axum::http::StatusCode::OK, Json(resp)).into_response()
}
