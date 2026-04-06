use axum::http::StatusCode;
use axum::response::Response;
use jsonwebtoken::{DecodingKey, Validation, decode, Algorithm};
use serde::Deserialize;
use headers::Authorization;
use headers::authorization::Bearer;

#[derive(Debug, Clone, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub permissions: Vec<String>,
}

#[derive(Clone)]
pub struct JwtState {
    pub secret: String,
}

pub struct AuthSession {
    pub user_session_id: String,
    pub permissions: Vec<String>,
}

// Extractor removed in favor of middleware layer
