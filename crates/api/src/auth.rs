use axum::http::StatusCode;
use axum::response::Response;
use jsonwebtoken::{DecodingKey, Validation, decode, Algorithm};
use serde::{Deserialize, Serialize};
use headers::Authorization;
use headers::authorization::Bearer;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub iss: Option<String>,
    #[serde(default)]
    pub aud: Option<String>,
    #[serde(default)]
    pub jti: Option<String>,
}

#[derive(Clone)]
pub struct JwtState {
    pub secret: String,
}

pub struct AuthSession {
    pub user_session_id: String,
    pub permissions: Vec<String>,
}

#[derive(Clone)]
pub struct TokenIdentity {
    pub sub: String,
    pub jti: Option<String>,
}

// Extractor removed in favor of middleware layer
