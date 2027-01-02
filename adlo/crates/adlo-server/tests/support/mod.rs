//! Shared deterministic helpers for `adlo-server` integration tests.

#![allow(dead_code)]

use std::net::TcpListener;
use std::time::{Duration, Instant};

use futures::{SinkExt, StreamExt};
use serde_json::Value;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

pub type Ws = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// Keep an ephemeral loopback port reserved while another process binds its
/// own ephemeral port, preventing accidental self-collisions in tests.
pub fn reserve_port() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
    let port = listener.local_addr().expect("addr").port();
    (listener, port)
}

/// Poll a synchronous condition until it holds or the timeout expires.
pub fn wait_until(mut predicate: impl FnMut() -> bool, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if predicate() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("condition was not satisfied before timeout");
}

/// Connect to the server event socket and wait for the initial `server.status`
/// message, proving the server-side subscription is active before tests emit
/// or mutate external state.
pub async fn connect_ws_ready(port: u16) -> (Ws, Value) {
    let mut ws = connect_ws(port).await;
    let initial = next_event(&mut ws, 3000).await;
    assert_eq!(initial["type"], "server.status");
    (ws, initial)
}

async fn connect_ws(port: u16) -> Ws {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match connect_async(format!("ws://127.0.0.1:{port}/api/v1/events")).await {
            Ok((ws, _)) => return ws,
            Err(error) if Instant::now() < deadline => {
                let _ = error;
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            Err(error) => panic!("websocket connect failed: {error}"),
        }
    }
}

pub async fn next_event(ws: &mut Ws, timeout_ms: u64) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let message = tokio::time::timeout(left, ws.next())
            .await
            .expect("timed out waiting for websocket event")
            .expect("websocket closed")
            .expect("websocket error");
        match message {
            Message::Text(text) => return serde_json::from_str(text.as_str()).expect("json event"),
            Message::Ping(payload) => {
                ws.send(Message::Pong(payload)).await.unwrap();
            }
            _ => {}
        }
    }
}

pub async fn wait_for_type(ws: &mut Ws, event_type: &str, timeout_ms: u64) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let event = next_event(ws, left.as_millis().max(1) as u64).await;
        if event.get("type").and_then(Value::as_str) == Some(event_type) {
            return event;
        }
    }
}
