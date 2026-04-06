use serde::{Deserialize, Serialize};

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

#[derive(Clone)]
pub struct TokenIdentity {
    pub sub: String,
    pub jti: Option<String>,
}
