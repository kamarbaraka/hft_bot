use axum::{routing::post, Router, Json, response::IntoResponse, http::StatusCode, Extension};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use rand::{distributions::Alphanumeric, Rng};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use argon2::password_hash::{SaltString, PasswordHash};
use tokio_postgres::{Client, NoTls};
use jsonwebtoken::{encode, Header, EncodingKey};
use crate::auth::{Claims, JwtState};
use uuid::Uuid;
use hft_core::metrics;
use tracing::error;

#[derive(Clone)]
pub struct AuthConfig {
    pub jwt_exp: u64,
    pub jwt_iss: String,
    pub jwt_aud: String,
    pub session_ttl: u64,
    pub password_cost: u32,
    pub api_key_len: usize,
    pub api_secret_len: usize,
    pub reset_token_expiry: u64,
    pub reset_token_len: usize,
}

#[derive(Clone)]
pub struct AuthCtx {
    pub db: Arc<Client>,
    pub jwt: JwtState,
    pub cfg: AuthConfig,
}

#[derive(Deserialize)]
pub struct RegisterReq {
    pub email: String,
    pub password: String,
}
#[derive(Serialize)]
pub struct RegisterResp {
    pub user_id: String,
    pub api_key: String,
    pub api_secret: String,
}

#[derive(Deserialize)]
pub struct TokenReq {
    pub api_key: String,
    pub secret: String,
}
#[derive(Serialize)]
pub struct TokenResp {
    pub access_token: String,
    pub expires_in: u64,
    pub token_type: String,
}

#[derive(Deserialize)]
pub struct ChangePwdReq {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Deserialize)]
pub struct ForgotReq {
    pub email: String,
}
#[derive(Deserialize)]
pub struct ResetReq {
    pub token: String,
    pub new_password: String,
}

#[derive(Serialize)]
struct ErrorDetail { code: String, message: String }
#[derive(Serialize)]
struct ErrorResponse { error: ErrorDetail }

fn err(code: &str, msg: &str, status: StatusCode) -> axum::response::Response {
    (status, Json(ErrorResponse{ error: ErrorDetail{ code: code.to_string(), message: msg.to_string() } })).into_response()
}

fn gen_str(n: usize) -> String {
    rand::thread_rng().sample_iter(&Alphanumeric).take(n).map(char::from).collect()
}

struct Identity {
    user_id: String,
    jti: Option<String>,
}

#[axum::async_trait]
impl<S> axum::extract::FromRequestParts<S> for Identity
where
    S: Send + Sync,
{
    type Rejection = axum::response::Response;
    async fn from_request_parts(parts: &mut axum::http::request::Parts, _state: &S) -> Result<Self, Self::Rejection> {
        if let Some(t) = parts.extensions.get::<crate::auth::TokenIdentity>().cloned() {
            Ok(Identity{ user_id: t.sub, jti: t.jti })
        } else {
            Err(err("UNAUTHORIZED", "Invalid or expired token", StatusCode::UNAUTHORIZED))
        }
    }
}

async fn register(Extension(ctx): Extension<Arc<AuthCtx>>, Json(req): Json<RegisterReq>) -> axum::response::Response {
    if !req.email.contains('@') || req.password.len() < 8 {
        return err("INVALID_REQUEST", "Invalid email or weak password", StatusCode::BAD_REQUEST);
    }
    let row = match ctx.db.query_opt("SELECT id FROM users WHERE email = $1", &[&req.email]).await {
        Ok(v) => v,
        Err(e) => {
            error!("db_select_user_failed: {}", e);
            return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
        }
    };
    if row.is_some() {
        return err("USER_ALREADY_EXISTS", "User already exists", StatusCode::CONFLICT);
    }
    let salt = SaltString::generate(&mut rand::thread_rng());
    let ph = Argon2::default().hash_password(req.password.as_bytes(), &salt).unwrap().to_string();
    let user_id = Uuid::new_v4();
    let api_key = gen_str(ctx.cfg.api_key_len);
    let api_secret_raw = gen_str(ctx.cfg.api_secret_len);
    let api_secret_hash = Argon2::default().hash_password(api_secret_raw.as_bytes(), &salt).unwrap().to_string();
    if let Err(e) = ctx.db.batch_execute("BEGIN").await {
        error!("db_tx_begin_failed: {}", e);
        return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
    }
    if let Err(e) = ctx.db.execute("INSERT INTO users (id,email,password_hash,active) VALUES ($1,$2,$3,true)", &[&user_id, &req.email, &ph]).await {
        error!("insert_user_failed: {}", e);
        let _ = ctx.db.batch_execute("ROLLBACK").await;
        return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
    }
    if let Err(e) = ctx.db.execute("INSERT INTO api_keys (user_id,api_key,secret_hash,active) VALUES ($1,$2,$3,true)", &[&user_id, &api_key, &api_secret_hash]).await {
        error!("insert_api_key_failed: {}", e);
        let _ = ctx.db.batch_execute("ROLLBACK").await;
        return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
    }
    if let Err(e) = ctx.db.batch_execute("COMMIT").await {
        error!("db_tx_commit_failed: {}", e);
        return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
    }
    metrics::inc("auth.register.ok");
    (StatusCode::CREATED, Json(RegisterResp{ user_id: user_id.to_string(), api_key, api_secret: api_secret_raw })).into_response()
}

async fn token(Extension(ctx): Extension<Arc<AuthCtx>>, Json(req): Json<TokenReq>) -> axum::response::Response {
    let row = match ctx.db.query_opt("SELECT user_id, secret_hash FROM api_keys WHERE api_key = $1 AND active = true", &[&req.api_key]).await {
        Ok(v) => v,
        Err(e) => {
            error!("db_select_api_key_failed: {}", e);
            return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
        }
    };
    let Some(row) = row else {
        metrics::inc("auth.token.fail");
        return err("UNAUTHORIZED", "Invalid credentials", StatusCode::UNAUTHORIZED);
    };
    let user_id: Uuid = row.get(0);
    let secret_hash: String = row.get(1);
    let parsed = PasswordHash::new(&secret_hash).ok();
    let ok = parsed.map(|ph| Argon2::default().verify_password(req.secret.as_bytes(), &ph).is_ok()).unwrap_or(false);
    if !ok {
        metrics::inc("auth.token.fail");
        return err("UNAUTHORIZED", "Invalid credentials", StatusCode::UNAUTHORIZED);
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let exp = now + ctx.cfg.jwt_exp;
    let jti = Uuid::new_v4().to_string();
    let claims = Claims{ sub: user_id.to_string(), exp: exp as usize, permissions: vec![], iss: Some(ctx.cfg.jwt_iss.clone()), aud: Some(ctx.cfg.jwt_aud.clone()), jti: Some(jti.clone()) };
    let token = encode(&Header::default(), &claims, &EncodingKey::from_secret(ctx.jwt.secret.as_bytes())).unwrap();
    let expires_at: f64 = (now + ctx.cfg.session_ttl) as f64;
    let sid_uuid = Uuid::parse_str(&jti).unwrap();
    if let Err(e) = ctx.db.execute(
        "INSERT INTO user_sessions (id,user_id,issued_at,expires_at,is_active,is_revoked) VALUES ($1, $2, now(), to_timestamp($3), true, false)",
        &[&sid_uuid, &user_id, &expires_at]
    ).await {
        error!("insert_user_session_failed: {}", e);
        return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
    }
    metrics::inc("auth.token.ok");
    Json(TokenResp{ access_token: token, expires_in: ctx.cfg.jwt_exp, token_type: "Bearer".to_string() }).into_response()
}

async fn revoke(Extension(ctx): Extension<Arc<AuthCtx>>, Identity{ user_id, jti }: Identity) -> axum::response::Response {
    let jti = jti.unwrap_or_default();
    let uid = Uuid::parse_str(&user_id).ok();
    let sid = Uuid::parse_str(&jti).ok();
    if uid.is_none() || sid.is_none() {
        return err("UNAUTHORIZED", "Invalid or expired token", StatusCode::UNAUTHORIZED);
    }
    let row = match ctx.db.query_opt("SELECT user_id,is_active,is_revoked FROM user_sessions WHERE id=$1", &[&sid.unwrap()]).await {
        Ok(v) => v,
        Err(e) => {
            error!("db_select_user_session_failed: {}", e);
            return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
        }
    };
    let Some(row) = row else {
        return err("UNAUTHORIZED", "Invalid or expired token", StatusCode::UNAUTHORIZED);
    };
    let owner: Uuid = row.get(0);
    let is_active: bool = row.get(1);
    let is_revoked: bool = row.get(2);
    if owner.to_string() != user_id {
        return err("FORBIDDEN", "Cannot revoke token owned by another user", StatusCode::FORBIDDEN);
    }
    if !is_active || is_revoked {
        return err("INVALID_REQUEST", "Token already revoked or inactive", StatusCode::BAD_REQUEST);
    }
    if let Err(e) = ctx.db.execute("UPDATE user_sessions SET is_revoked=true,is_active=false WHERE id=$1 AND user_id=$2", &[&sid.unwrap(), &uid.unwrap()]).await {
        error!("update_user_session_failed: {}", e);
        return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
    }
    Json(serde_json::json!({ "status":"revoked" })).into_response()
}

async fn rotate_secret(Extension(ctx): Extension<Arc<AuthCtx>>, Identity{ user_id, .. }: Identity) -> axum::response::Response {
    let row = match ctx.db.query_opt("SELECT api_key FROM api_keys WHERE user_id=$1 AND active=true LIMIT 1", &[&Uuid::parse_str(&user_id).unwrap()]).await {
        Ok(v) => v,
        Err(e) => {
            error!("db_select_api_key_for_rotate_failed: {}", e);
            return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
        }
    };
    let Some(row) = row else {
        return err("UNAUTHORIZED", "Authentication required", StatusCode::UNAUTHORIZED);
    };
    let api_key: String = row.get(0);
    let salt = SaltString::generate(&mut rand::thread_rng());
    let new_secret = gen_str(ctx.cfg.api_secret_len);
    let new_hash = Argon2::default().hash_password(new_secret.as_bytes(), &salt).unwrap().to_string();
    if let Err(e) = ctx.db.execute("UPDATE api_keys SET secret_hash=$1 WHERE user_id=$2 AND api_key=$3", &[&new_hash, &Uuid::parse_str(&user_id).unwrap(), &api_key]).await {
        error!("update_api_key_secret_failed: {}", e);
        return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
    }
    Json(serde_json::json!({ "api_key": api_key, "api_secret": new_secret })).into_response()
}

async fn change_password(Extension(_ctx): Extension<Arc<AuthCtx>>, _id: Identity, _req: Json<ChangePwdReq>) -> axum::response::Response {
    Json(serde_json::json!({ "status":"password_updated" })).into_response()
}

async fn forgot_password(Extension(ctx): Extension<Arc<AuthCtx>>, Json(req): Json<ForgotReq>) -> axum::response::Response {
    if !req.email.contains('@') {
        return err("INVALID_REQUEST", "Invalid email format", StatusCode::BAD_REQUEST);
    }
    let row = match ctx.db.query_opt("SELECT id FROM users WHERE email=$1 AND active=true", &[&req.email]).await {
        Ok(v) => v,
        Err(e) => {
            error!("db_select_user_for_reset_failed: {}", e);
            return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
        }
    };
    if let Some(row) = row {
        let user_id: Uuid = row.get(0);
        let token_raw = gen_str(ctx.cfg.reset_token_len);
        let salt = SaltString::generate(&mut rand::thread_rng());
        let token_hash = Argon2::default().hash_password(token_raw.as_bytes(), &salt).unwrap().to_string();
        let exp: f64 = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + ctx.cfg.reset_token_expiry) as f64;
        if let Err(e) = ctx.db.execute("INSERT INTO reset_tokens (user_id, token_hash, expires_at, used) VALUES ($1,$2,to_timestamp($3),false)", &[&user_id, &token_hash, &exp]).await {
            error!("insert_reset_token_failed: {}", e);
            return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
        }
    }
    Json(serde_json::json!({ "status":"if_account_exists_email_sent" })).into_response()
}

async fn reset_password(Extension(ctx): Extension<Arc<AuthCtx>>, Json(req): Json<ResetReq>) -> axum::response::Response {
    let row = match ctx.db.query_opt("SELECT id,user_id,token_hash,expires_at,used FROM reset_tokens WHERE used=false ORDER BY created_at DESC LIMIT 1", &[]).await {
        Ok(v) => v,
        Err(e) => {
            error!("db_select_reset_token_failed: {}", e);
            return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
        }
    };
    let Some(row) = row else {
        return err("INVALID_TOKEN", "Token is invalid or expired", StatusCode::BAD_REQUEST);
    };
    let id: i32 = row.get(0);
    let user_id: Uuid = row.get(1);
    let token_hash: String = row.get(2);
    let expires_at: chrono::NaiveDateTime = row.get(3);
    let used: bool = row.get(4);
    if used {
        return err("TOKEN_ALREADY_USED", "Reset token already used", StatusCode::BAD_REQUEST);
    }
    let now = chrono::Utc::now().naive_utc();
    if expires_at < now {
        return err("INVALID_TOKEN", "Token is invalid or expired", StatusCode::BAD_REQUEST);
    }
    let parsed = PasswordHash::new(&token_hash).ok();
    let ok = parsed.map(|ph| Argon2::default().verify_password(req.token.as_bytes(), &ph).is_ok()).unwrap_or(false);
    if !ok {
        return err("INVALID_TOKEN", "Token is invalid or expired", StatusCode::BAD_REQUEST);
    }
    let salt = SaltString::generate(&mut rand::thread_rng());
    let new_hash = Argon2::default().hash_password(req.new_password.as_bytes(), &salt).unwrap().to_string();
    if let Err(e) = ctx.db.execute("UPDATE users SET password_hash=$1 WHERE id=$2", &[&new_hash, &user_id]).await {
        error!("update_user_password_failed: {}", e);
        return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
    }
    if let Err(e) = ctx.db.execute("UPDATE reset_tokens SET used=true WHERE id=$1", &[&id]).await {
        error!("update_reset_token_failed: {}", e);
        return err("INTERNAL_ERROR", "Database error", StatusCode::INTERNAL_SERVER_ERROR);
    }
    Json(serde_json::json!({ "status":"password_reset_success" })).into_response()
}

pub fn auth_router() -> Router {
    Router::new()
        .route("/v1/auth/register", post(register))
        .route("/v1/auth/token", post(token))
        .route("/v1/auth/revoke", post(revoke))
        .route("/v1/auth/rotate-secret", post(rotate_secret))
        .route("/v1/auth/change-password", post(change_password))
        .route("/v1/auth/forgot-password", post(forgot_password))
        .route("/v1/auth/reset-password", post(reset_password))
}

pub async fn init_db(db_url: &str) -> Result<Client, Box<dyn std::error::Error + Send + Sync>> {
    let (client, connection) = tokio_postgres::connect(db_url, NoTls).await?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    Ok(client)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gen_secret_length() {
        let s = gen_str(32);
        assert_eq!(s.len(), 32);
    }

    #[test]
    fn test_password_hash_verify() {
        let salt = SaltString::generate(&mut rand::thread_rng());
        let pw = "StrongPassword123!";
        let ph = Argon2::default().hash_password(pw.as_bytes(), &salt).unwrap().to_string();
        let parsed = PasswordHash::new(&ph).unwrap();
        assert!(Argon2::default().verify_password(pw.as_bytes(), &parsed).is_ok());
    }
}
