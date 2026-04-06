use std::net::SocketAddr;
use tokio::task::JoinHandle;
use jsonwebtoken::{encode, Header, EncodingKey};
use serde::Serialize;
use solana_sdk::signature::{Keypair, Signer};

#[derive(Serialize)]
struct Claims {
    sub: String,
    exp: usize,
    permissions: Vec<String>,
}

fn set_test_env(port: &str) {
    let kp = Keypair::new();
    let base58 = bs58::encode(kp.to_bytes()).into_string();
    unsafe {
        std::env::set_var("API_HOST", "127.0.0.1");
        std::env::set_var("API_PORT", port);
        std::env::set_var("JWT_SECRET", "testsecret");
        std::env::set_var("WS_MAX_CONNECTIONS", "8");
        std::env::set_var("REQUEST_TIMEOUT_MS", "2000");
        std::env::set_var("RATE_LIMIT", "100");
        std::env::set_var("WALLET_PRIVATE_KEY", base58);
        std::env::set_var("DATABASE_URL", "postgres://localhost/test");
        std::env::set_var("EXE_RPC_ENDPOINTS", "http://localhost:8899");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn system_status_ok() {
    set_test_env("18080");
    let server = tokio::spawn(async {
        match hft_api::run().await {
            Ok(_) => Ok(()),
            Err(e) => {
                eprintln!("SERVER ERROR: {}", e);
                Err(e)
            }
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let token = encode(&Header::default(), &Claims { sub: "u1".to_string(), exp: 9999999999, permissions: vec!["read".to_string()] }, &EncodingKey::from_secret("testsecret".as_bytes())).unwrap();
    let client = reqwest::Client::new();
    let res = client.get("http://127.0.0.1:18080/v1/system/status").header("Authorization", format!("Bearer {}", token)).send().await.unwrap();
    assert!(res.status().is_success());
    let _ = server.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn trading_start_stop_ok() {
    set_test_env("18081");
    let server = tokio::spawn(async {
        match hft_api::run().await {
            Ok(_) => Ok(()),
            Err(e) => {
                eprintln!("SERVER ERROR: {}", e);
                Err(e)
            }
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let token = encode(&Header::default(), &Claims { sub: "u1".to_string(), exp: 9999999999, permissions: vec!["read".to_string()] }, &EncodingKey::from_secret("testsecret".as_bytes())).unwrap();
    let client = reqwest::Client::new();
    
    let res = client.post("http://127.0.0.1:18081/v1/trading/start")
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "capital": 100.0, "strategy": "default" }))
        .send().await.unwrap();
    if !res.status().is_success() {
        let body = res.text().await.unwrap();
        panic!("Start trading failed: {}", body);
    }
    
    let res = client.post("http://127.0.0.1:18081/v1/trading/stop")
        .header("Authorization", format!("Bearer {}", token))
        .send().await.unwrap();
    assert!(res.status().is_success());
    
    let _ = server.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn portfolio_ok() {
    set_test_env("18082");
    let server = tokio::spawn(async {
        match hft_api::run().await {
            Ok(_) => Ok(()),
            Err(e) => {
                eprintln!("SERVER ERROR: {}", e);
                Err(e)
            }
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let token = encode(&Header::default(), &Claims { sub: "u1".to_string(), exp: 9999999999, permissions: vec!["read".to_string()] }, &EncodingKey::from_secret("testsecret".as_bytes())).unwrap();
    let client = reqwest::Client::new();
    
    let res = client.get("http://127.0.0.1:18082/v1/portfolio")
        .header("Authorization", format!("Bearer {}", token))
        .send().await.unwrap();
    assert!(res.status().is_success());
    
    let _ = server.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn trades_ok() {
    set_test_env("18083");
    let server = tokio::spawn(async {
        match hft_api::run().await {
            Ok(_) => Ok(()),
            Err(e) => {
                eprintln!("SERVER ERROR: {}", e);
                Err(e)
            }
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let token = encode(&Header::default(), &Claims { sub: "u1".to_string(), exp: 9999999999, permissions: vec!["read".to_string()] }, &EncodingKey::from_secret("testsecret".as_bytes())).unwrap();
    let client = reqwest::Client::new();
    
    let res = client.get("http://127.0.0.1:18083/v1/trades")
        .header("Authorization", format!("Bearer {}", token))
        .send().await.unwrap();
    assert!(res.status().is_success());
    
    let _ = server.abort();
}
