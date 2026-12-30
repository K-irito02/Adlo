//! HTTP/WebSocket transport for adlo-server.
//!
//! This module only speaks protocol types. It never reads application state or
//! renders UI. Native builds use blocking HTTP in workers plus a reconnecting
//! WebSocket thread; wasm builds compile the same surface but degrade clearly
//! until a remote transport is configured.

use adlo_protocol::EventEnvelope;

use crate::app::update::{Action, Effect};

/// Map a failed Effect to the reducer action that displays it in the right
/// place (row error, preferences error or wizard error).
fn failure_action(effect: &Effect, message: String) -> Action {
    match effect {
        Effect::Bootstrap => Action::BootstrapFailed(message),
        Effect::FetchEnv | Effect::Recheck { dep: None } => Action::EnvFailed(message),
        Effect::PatchPreferences { .. } => Action::PreferencesFailed(message),
        Effect::SelectSource { dep, .. }
        | Effect::SetCustomPath { dep, .. }
        | Effect::Recheck { dep: Some(dep) }
        | Effect::Install(dep)
        | Effect::Uninstall(dep)
        | Effect::Cancel(dep) => Action::RequestFailed {
            dep: Some(dep.clone()),
            message,
        },
        Effect::WizardDone(_) => Action::WizardFailed(message),
    }
}

/// Turn an HTTP base URL into the events WebSocket URL.
pub fn events_url(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    if let Some(rest) = trimmed.strip_prefix("https://") {
        format!("wss://{rest}/api/v1/events")
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        format!("ws://{rest}/api/v1/events")
    } else if trimmed.starts_with("ws://") || trimmed.starts_with("wss://") {
        format!("{trimmed}/api/v1/events")
    } else {
        format!("ws://{trimmed}/api/v1/events")
    }
}

/// Normalize a configured server URL. Empty values mean "not configured".
pub fn normalize_base(raw: &str) -> Option<String> {
    let value = raw.trim().trim_end_matches('/');
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::time::Duration;

    use adlo_protocol::{
        ApiError, DepRequest, EnvStatusResponse, EnvTask, HealthResponse, Preferences,
        RecheckRequest, SelectSourceRequest, SetCustomPathRequest, WizardDoneAction,
        WizardDoneRequest, WizardState,
    };
    use futures::{SinkExt, StreamExt};
    use reqwest::Method;
    use reqwest::blocking::{Client, RequestBuilder};

    use super::*;

    fn client() -> Result<Client, String> {
        Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| format!("http client: {error}"))
    }

    fn parse<T: serde::de::DeserializeOwned>(
        response: reqwest::blocking::Response,
    ) -> Result<T, String> {
        let status = response.status();
        let bytes = response
            .bytes()
            .map_err(|error| format!("read response: {error}"))?;
        if status.is_success() {
            return serde_json::from_slice(&bytes)
                .map_err(|error| format!("invalid response JSON: {error}"));
        }
        match serde_json::from_slice::<ApiError>(&bytes) {
            Ok(error) => Err(format!("{}: {}", error.code.as_str(), error.message)),
            Err(_) => Err(format!(
                "HTTP {}: {}",
                status.as_u16(),
                String::from_utf8_lossy(&bytes)
            )),
        }
    }

    fn execute<T: serde::de::DeserializeOwned>(request: RequestBuilder) -> Result<T, String> {
        let response = request
            .send()
            .map_err(|error| format!("request failed: {error}"))?;
        parse(response)
    }

    fn url(base: &str, path: &str) -> String {
        format!("{}/api/v1{path}", base.trim_end_matches('/'))
    }

    fn get<T: serde::de::DeserializeOwned>(base: &str, path: &str) -> Result<T, String> {
        execute(client()?.get(url(base, path)))
    }

    fn send<T: serde::de::DeserializeOwned>(
        base: &str,
        method: Method,
        path: &str,
        body: &impl serde::Serialize,
    ) -> Result<T, String> {
        let request = client()?.request(method, url(base, path)).json(body);
        execute(request)
    }

    fn perform_native(base: &str, effect: &Effect) -> Result<Vec<Action>, String> {
        match effect {
            Effect::Bootstrap => {
                let health: HealthResponse = get(base, "/health")?;
                let preferences: Preferences = get(base, "/preferences")?;
                let env: EnvStatusResponse = get(base, "/env/status")?;
                Ok(vec![Action::BootstrapLoaded(
                    crate::app::state::BootstrapData {
                        health,
                        preferences,
                        env,
                    },
                )])
            }
            Effect::FetchEnv => {
                let env: EnvStatusResponse = get(base, "/env/status")?;
                Ok(vec![Action::EnvLoaded(env)])
            }
            Effect::PatchPreferences { patch, refresh_env } => {
                let preferences: Preferences = send(base, Method::PATCH, "/preferences", patch)?;
                Ok(vec![Action::PreferencesPatched {
                    preferences,
                    refresh_env: *refresh_env,
                }])
            }
            Effect::SelectSource { dep, mode } => {
                let body = SelectSourceRequest {
                    dep: dep.clone(),
                    mode: mode.as_str().to_string(),
                };
                let env: EnvStatusResponse = send(base, Method::POST, "/env/select-source", &body)?;
                Ok(vec![Action::EnvLoaded(env)])
            }
            Effect::SetCustomPath { dep, path } => {
                let body = SetCustomPathRequest {
                    dep: dep.clone(),
                    path: path.clone(),
                };
                let env: EnvStatusResponse =
                    send(base, Method::POST, "/env/set-custom-path", &body)?;
                Ok(vec![Action::EnvLoaded(env)])
            }
            Effect::Recheck { dep } => {
                let body = RecheckRequest { dep: dep.clone() };
                let env: EnvStatusResponse = send(base, Method::POST, "/env/recheck", &body)?;
                Ok(vec![Action::EnvLoaded(env)])
            }
            Effect::Install(dep) => {
                let task: EnvTask = send(
                    base,
                    Method::POST,
                    "/env/install",
                    &DepRequest { dep: dep.clone() },
                )?;
                Ok(vec![Action::EnvTaskUpdated(task)])
            }
            Effect::Uninstall(dep) => {
                let task: EnvTask = send(
                    base,
                    Method::POST,
                    "/env/uninstall",
                    &DepRequest { dep: dep.clone() },
                )?;
                Ok(vec![Action::EnvTaskUpdated(task)])
            }
            Effect::Cancel(dep) => {
                let task: EnvTask = send(
                    base,
                    Method::POST,
                    "/env/cancel",
                    &DepRequest { dep: dep.clone() },
                )?;
                Ok(vec![Action::EnvTaskUpdated(task)])
            }
            Effect::WizardDone(action) => {
                let action = match action {
                    WizardDoneAction::Completed => WizardDoneAction::Completed,
                    WizardDoneAction::Dismissed => WizardDoneAction::Dismissed,
                    WizardDoneAction::Reopen => WizardDoneAction::Reopen,
                };
                let wizard: WizardState = send(
                    base,
                    Method::POST,
                    "/env/wizard-done",
                    &WizardDoneRequest { action },
                )?;
                Ok(vec![Action::WizardDoneResult(wizard)])
            }
        }
    }

    /// Execute one Effect across the real HTTP contract.
    pub fn perform(base: Option<&str>, effect: &Effect) -> Vec<Action> {
        let Some(base) = base else {
            return vec![failure_action(effect, "server is not configured".into())];
        };
        match perform_native(base, effect) {
            Ok(actions) => actions,
            Err(message) => vec![failure_action(effect, message)],
        }
    }

    /// Start the reconnect loop for `/api/v1/events`. It reconnects after one
    /// second and answers protocol-level pings; the server pings every 20s.
    pub fn start_event_stream<F, S>(base: String, on_event: F, on_status: S)
    where
        F: Fn(EventEnvelope) + Send + Sync + 'static,
        S: Fn(bool) + Send + Sync + 'static,
    {
        use std::sync::Arc;

        let on_event = Arc::new(on_event);
        let on_status = Arc::new(on_status);
        let endpoint = events_url(&base);
        let _ = std::thread::Builder::new()
            .name("adlo-events".into())
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                runtime.block_on(async move {
                    loop {
                        if let Ok((mut socket, _)) =
                            tokio_tungstenite::connect_async(&endpoint).await
                        {
                            on_status(true);
                            while let Some(message) = socket.next().await {
                                match message {
                                    Ok(tokio_tungstenite::tungstenite::Message::Text(text)) => {
                                        if let Ok(event) =
                                            serde_json::from_str::<EventEnvelope>(text.as_str())
                                        {
                                            on_event(event);
                                        }
                                    }
                                    Ok(tokio_tungstenite::tungstenite::Message::Ping(payload)) => {
                                        let _ = socket
                                            .send(tokio_tungstenite::tungstenite::Message::Pong(
                                                payload,
                                            ))
                                            .await;
                                    }
                                    Ok(tokio_tungstenite::tungstenite::Message::Close(_))
                                    | Err(_) => break,
                                    _ => {}
                                }
                            }
                        }
                        on_status(false);
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                });
            });
    }

    /// Establish one short-lived WebSocket session and require the initial
    /// `server.status` envelope. Used by startup so headless frame 0 reports
    /// the real event-stream connection state rather than "connecting".
    pub fn probe_events(base: &str) -> bool {
        let endpoint = events_url(base);
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return false;
        };
        runtime.block_on(async move {
            let Ok(Ok((mut socket, _))) = tokio::time::timeout(
                Duration::from_secs(2),
                tokio_tungstenite::connect_async(&endpoint),
            )
            .await
            else {
                return false;
            };
            loop {
                match tokio::time::timeout(Duration::from_secs(2), socket.next()).await {
                    Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Text(text)))) => {
                        if let Ok(event) = serde_json::from_str::<EventEnvelope>(text.as_str())
                            && event.event_type == "server.status"
                        {
                            return true;
                        }
                    }
                    Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Ping(payload)))) => {
                        let _ = socket
                            .send(tokio_tungstenite::tungstenite::Message::Pong(payload))
                            .await;
                    }
                    Ok(Some(Ok(_))) => {}
                    _ => return false,
                }
            }
        })
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;

    pub fn perform(_base: Option<&str>, effect: &Effect) -> Vec<Action> {
        vec![failure_action(
            effect,
            "wasm build: remote server transport is not configured in this slice".into(),
        )]
    }

    pub fn start_event_stream<F, S>(_base: String, _on_event: F, _on_status: S)
    where
        F: Fn(EventEnvelope) + Send + Sync + 'static,
        S: Fn(bool) + Send + Sync + 'static,
    {
    }

    pub fn probe_events(_base: &str) -> bool {
        false
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::{perform, probe_events, start_event_stream};
#[cfg(target_arch = "wasm32")]
pub use web::{perform, probe_events, start_event_stream};

#[cfg(test)]
mod tests {
    use super::*;
    use adlo_protocol::PreferencesPatch;
    use adlo_protocol::WizardDoneAction;

    #[test]
    fn server_url_normalization_and_event_url_are_stable() {
        assert_eq!(
            normalize_base("  http://127.0.0.1:4000/  "),
            Some("http://127.0.0.1:4000".into())
        );
        assert_eq!(normalize_base("   "), None);
        assert_eq!(
            events_url("http://127.0.0.1:4000/"),
            "ws://127.0.0.1:4000/api/v1/events"
        );
        assert_eq!(
            events_url("https://adlo.example"),
            "wss://adlo.example/api/v1/events"
        );
    }

    #[test]
    fn failures_map_to_the_right_state_bucket() {
        assert!(matches!(
            failure_action(&Effect::Install("node".into()), "x".into()),
            Action::RequestFailed { dep: Some(_), .. }
        ));
        assert!(matches!(
            failure_action(
                &Effect::PatchPreferences {
                    patch: PreferencesPatch::default(),
                    refresh_env: false
                },
                "x".into()
            ),
            Action::PreferencesFailed(_)
        ));
        assert!(matches!(
            failure_action(&Effect::Recheck { dep: None }, "x".into()),
            Action::EnvFailed(_)
        ));
        assert!(matches!(
            failure_action(&Effect::WizardDone(WizardDoneAction::Completed), "x".into()),
            Action::WizardFailed(_)
        ));
        assert!(matches!(
            failure_action(&Effect::Bootstrap, "x".into()),
            Action::BootstrapFailed(_)
        ));
    }
}
