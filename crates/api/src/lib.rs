pub mod config;
pub mod auth;
pub mod auth_layer;
pub mod middleware;
pub mod rate_limit;
pub mod rate_limit_layer;
pub mod handlers;
pub mod ws;
pub mod auth_api;

use axum::{routing::{get, post}, Router, extract::Extension};
use crate::config::ApiConfig;
use crate::auth::JwtState;
use crate::auth_layer::AuthLayer;
use crate::middleware::RequestIdLayer;
use crate::rate_limit::RateLimiter;
use crate::rate_limit_layer::RateLimitLayer;
use crate::handlers::*;
use crate::ws::*;
use crate::auth_api::{auth_router, AuthCtx, AuthConfig, init_db};
use hft_risk::engine::RiskEngine;
use hft_risk::config::RiskConfig;
use hft_execution::engine::ExecutionEngine;
use hft_execution::config::ExecutionConfig;
use hft_execution::rpc::FakeRpc;
use hft_execution::signer::MockSigner;
use hft_execution::builder::TemplateBuilder;
use hft_wallet::engine::WalletEngine;
use hft_wallet::config::WalletConfig;
use hft_persistence::engine::PersistenceEngine;
use hft_persistence::config::PersistenceConfig;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing_subscriber::{EnvFilter, fmt, Registry};
use tracing_subscriber::prelude::*;
use tracing::info;

pub async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let cfg = ApiConfig::from_env().map_err(|e| {
        let err: Box<dyn std::error::Error + Send + Sync> = format!("CONFIG {}", e).into();
        err
    })?;
    let filter = EnvFilter::from_default_env().add_directive("info".parse().unwrap());
    let fmt_layer = fmt::layer().json().with_ansi(false);
    let _ = Registry::default().with(filter).with(fmt_layer).try_init();
    let jwt = JwtState { secret: cfg.jwt_secret.clone() };
    let rate = RateLimiter::new(cfg.rate_limit_per_sec, cfg.rate_limit_per_sec);
    let hub = Arc::new(WsHub::new(cfg.ws_max_connections));

    // Initialize module handles (usually these would be passed in)
    let risk_engine = RiskEngine::new(RiskConfig::load_from_env(&hft_risk::config::StdEnv).unwrap_or_default());
    let risk = risk_engine.handle();
    let _risk_join = risk_engine.spawn();

    let exec_engine = ExecutionEngine::new(ExecutionConfig::load_from_env(&hft_execution::config::StdEnv).unwrap_or_default(), FakeRpc::new(0), MockSigner, TemplateBuilder);
    let exec = exec_engine.handle();
    let _exec_join = exec_engine.spawn();

    let wallet_engine = WalletEngine::new(WalletConfig::load_from_env().unwrap_or_default())?;
    let wallet = wallet_engine.handle();
    let _wallet_join = wallet_engine.spawn();

    let persistence_engine = PersistenceEngine::new(PersistenceConfig::load_from_env().unwrap_or_default());
    let persistence = persistence_engine.handle();
    let _persistence_join = persistence_engine.spawn();

    let st = Arc::new(AppState {
        start: tokio::time::Instant::now(),
        rate: rate.clone(),
        risk,
        execution: exec,
        wallet,
        persistence,
    });
    let mut api = Router::new()
        .route("/v1/system/status", get(system_status))
        .route("/v1/trading/start", post(start_trading))
        .route("/v1/trading/stop", post(stop_trading))
        .route("/v1/portfolio", get(portfolio))
        .route("/v1/trades", get(trades))
        .route("/v1/wallet/withdraw", post(withdraw))
        .route("/ws", get(ws_handler))
        .layer(RequestIdLayer::new())
        .layer(AuthLayer::new(jwt.clone()))
        .layer(RateLimitLayer::new(rate.clone()))
        .layer(Extension(hub.clone()))
        .with_state(st.clone());
    if let Ok(db_url) = std::env::var("DATABASE_URL") {
        if !db_url.is_empty() {
            if let Ok(client) = init_db(&db_url).await {
                let cfg = AuthConfig{
                    jwt_exp: std::env::var("JWT_EXPIRATION_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(3600),
                    jwt_iss: std::env::var("JWT_ISSUER").unwrap_or_else(|_| "trading-system".to_string()),
                    jwt_aud: std::env::var("JWT_AUDIENCE").unwrap_or_else(|_| "trading-client".to_string()),
                    session_ttl: std::env::var("SESSION_TTL_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(3600),
                    password_cost: std::env::var("PASSWORD_HASH_COST").ok().and_then(|v| v.parse().ok()).unwrap_or(12),
                    api_key_len: std::env::var("API_KEY_LENGTH").ok().and_then(|v| v.parse().ok()).unwrap_or(32),
                    api_secret_len: std::env::var("API_SECRET_LENGTH").ok().and_then(|v| v.parse().ok()).unwrap_or(64),
                    reset_token_expiry: std::env::var("RESET_TOKEN_EXPIRY_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(900),
                    reset_token_len: std::env::var("RESET_TOKEN_LENGTH").ok().and_then(|v| v.parse().ok()).unwrap_or(64),
                };
                let ctx = Arc::new(AuthCtx{ db: Arc::new(client), jwt: jwt.clone(), cfg });
                api = api.merge(auth_router().layer(Extension(ctx)));
                if let Some(interval) = std::env::var("SESSION_CLEANUP_INTERVAL").ok().and_then(|v| v.parse().ok()) {
                    let db_url2 = db_url.clone();
                    tokio::spawn(async move {
                        let Ok(client) = init_db(&db_url2).await else { return };
                        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(interval));
                        loop {
                            ticker.tick().await;
                            let _ = client.execute("UPDATE user_sessions SET is_active=false WHERE expires_at < now()", &[]).await;
                        }
                    });
                }
            }
        }
    }
    let addr = format!("{}:{}", cfg.host, cfg.port);
    let listener = TcpListener::bind(addr).await?;
    info!("api_server_listening");
    axum::serve(listener, api).await?;
    Ok(())
}
