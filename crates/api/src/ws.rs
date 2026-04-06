use axum::extract::ws::{WebSocketUpgrade, Message, WebSocket};
use axum::response::Response;
use axum::extract::Extension;
use std::sync::Arc;
use tokio::sync::mpsc;
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;

#[derive(Clone)]
pub struct WsHub {
    pub max_conn: usize,
    pub clients: Arc<tokio::sync::Mutex<Vec<mpsc::Sender<ServerEvent>>>>,
}

#[derive(Serialize, Clone)]
#[serde(tag = "type")]
pub enum ServerEvent {
    #[serde(rename = "price")]
    Price { token: String, price: f64 },
    #[serde(rename = "trade")]
    Trade { status: String },
}

impl WsHub {
    pub fn new(max_conn: usize) -> Self {
        Self { max_conn, clients: Arc::new(tokio::sync::Mutex::new(Vec::new())) }
    }
    pub async fn broadcast(&self, ev: ServerEvent) {
        let clients = self.clients.lock().await;
        for tx in clients.iter() {
            let _ = tx.send(ev.clone()).await;
        }
    }
}

pub async fn ws_handler(Extension(hub): Extension<Arc<WsHub>>, ws: WebSocketUpgrade) -> Response {
    ws.on_upgrade(move |socket| async move {
        let (mut sender, mut receiver) = WebSocket::split(socket);
        let (tx, mut rx) = mpsc::channel::<ServerEvent>(1024);
        {
            let mut clients = hub.clients.lock().await;
            if clients.len() >= hub.max_conn {
                return;
            }
            clients.push(tx);
        }
        let mut send_task = tokio::spawn(async move {
            while let Some(ev) = rx.recv().await {
                let _ = sender.send(Message::Text(serde_json::to_string(&ev).unwrap())).await;
            }
        });
        let mut recv_task = tokio::spawn(async move {
            while let Some(_msg) = receiver.next().await {}
        });
        let _ = tokio::join!(&mut send_task, &mut recv_task);
    })
}
