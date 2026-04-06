use serde::Deserialize;
use std::env;

#[derive(Debug, Clone, Deserialize)]
pub struct ApiConfig {
    pub host: String,
    pub port: u16,
    pub jwt_secret: String,
    pub ws_max_connections: usize,
    pub request_timeout_ms: u64,
    pub rate_limit_per_sec: u32,
}

impl ApiConfig {
    pub fn from_env() -> Result<Self, String> {
        dotenvy::dotenv().ok();
        let host = env::var("API_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port = env::var("API_PORT").unwrap_or_else(|_| "8080".to_string()).parse().map_err(|_| "API_PORT")?;
        let jwt_secret = env::var("JWT_SECRET").map_err(|_| "JWT_SECRET")?;
        let ws_max_connections = env::var("WS_MAX_CONNECTIONS").unwrap_or_else(|_| "1024".to_string()).parse().map_err(|_| "WS_MAX_CONNECTIONS")?;
        let request_timeout_ms = env::var("REQUEST_TIMEOUT_MS").unwrap_or_else(|_| "2000".to_string()).parse().map_err(|_| "REQUEST_TIMEOUT_MS")?;
        let rate_limit_per_sec = env::var("RATE_LIMIT").unwrap_or_else(|_| "100".to_string()).parse().map_err(|_| "RATE_LIMIT")?;
        if jwt_secret.is_empty() {
            return Err("JWT_SECRET".to_string());
        }
        Ok(Self { host, port, jwt_secret, ws_max_connections, request_timeout_ms, rate_limit_per_sec })
    }
}
