//! `/ws/workspace` listener for watcher-driven workspace refresh (Slice 2).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
//!
//! The server broadcasts `files-changed` batches when workspace roots change.
//! The Rune shell only needs a generation bump on every frame (and on connect
//! / reconnect, which signals an overflow window) so `poll` can request a
//! fresh workspace bundle.

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceEventsState {
    pub connected: bool,
    pub generation: u64,
    pub last_error: Option<String>,
}

/// Convert an `adl-server` base URL to the `/ws/workspace` WebSocket URL.
pub fn workspace_ws_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    let ws = if let Some(rest) = base.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = base.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        base.to_string()
    };
    format!("{ws}/ws/workspace")
}

/// Whether a server text frame should trigger a workspace refresh.
pub fn is_refresh_frame(text: &str) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return false;
    };
    value.get("kind").and_then(|v| v.as_str()) == Some("files-changed")
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use futures::{SinkExt, StreamExt};
    use rune::Waker;
    use tokio_tungstenite::tungstenite::Message;

    use super::*;

    pub struct WorkspaceEventsClient {
        state: Arc<Mutex<WorkspaceEventsState>>,
    }

    impl WorkspaceEventsClient {
        pub fn start(base_url: &str, waker: Waker) -> Self {
            let state = Arc::new(Mutex::new(WorkspaceEventsState::default()));
            let shared = Arc::clone(&state);
            let url = workspace_ws_url(base_url);
            std::thread::spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                    Ok(rt) => rt,
                    Err(error) => {
                        if let Ok(mut guard) = shared.lock() {
                            guard.last_error = Some(format!("tokio runtime: {error}"));
                            guard.generation = guard.generation.saturating_add(1);
                        }
                        waker();
                        return;
                    },
                };
                rt.block_on(async move {
                    loop {
                        match tokio_tungstenite::connect_async(&url).await {
                            Ok((mut socket, _)) => {
                                if let Ok(mut guard) = shared.lock() {
                                    guard.connected = true;
                                    guard.last_error = None;
                                    guard.generation = guard.generation.saturating_add(1);
                                }
                                waker();
                                let mut ping = tokio::time::interval(Duration::from_secs(20));
                                loop {
                                    tokio::select! {
                                        message = socket.next() => {
                                            match message {
                                                Some(Ok(Message::Text(text))) => {
                                                    if is_refresh_frame(&text) {
                                                        if let Ok(mut guard) = shared.lock() {
                                                            guard.generation = guard.generation.saturating_add(1);
                                                        }
                                                        waker();
                                                    }
                                                },
                                                Some(Ok(Message::Close(_))) | None => break,
                                                Some(Ok(_)) => {},
                                                Some(Err(error)) => {
                                                    if let Ok(mut guard) = shared.lock() {
                                                        guard.last_error = Some(error.to_string());
                                                    }
                                                    break;
                                                },
                                            }
                                        },
                                        _ = ping.tick() => {
                                            let _ = socket
                                                .send(Message::Text("{\"kind\":\"ping\"}".to_string()))
                                                .await;
                                        },
                                    }
                                }
                                if let Ok(mut guard) = shared.lock() {
                                    guard.connected = false;
                                    guard.generation = guard.generation.saturating_add(1);
                                }
                                waker();
                            },
                            Err(error) => {
                                if let Ok(mut guard) = shared.lock() {
                                    guard.connected = false;
                                    guard.last_error = Some(error.to_string());
                                }
                                waker();
                            },
                        }
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                });
            });
            Self { state }
        }

        pub fn state(&self) -> Arc<Mutex<WorkspaceEventsState>> {
            Arc::clone(&self.state)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::WorkspaceEventsClient;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ws_url_and_refresh_frame_detection() {
        assert_eq!(workspace_ws_url("http://127.0.0.1:3080/"), "ws://127.0.0.1:3080/ws/workspace");
        assert_eq!(workspace_ws_url("https://localhost:4443"), "wss://localhost:4443/ws/workspace");
        assert!(is_refresh_frame(
            r#"{"kind":"files-changed","rootPath":"/repo","changed":["a.rs"],"removed":[]}"#
        ));
        assert!(!is_refresh_frame(r#"{"kind":"clipboard-changed"}"#));
        assert!(!is_refresh_frame(r#"{"kind":"pong"}"#));
        assert!(!is_refresh_frame("not json"));
    }
}
