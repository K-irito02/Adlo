//! Download source (Network settings) routes backed by `adlo-adapters::download_source`.

use std::time::Duration;

use adlo_adapters::download_source::{
    self, DownloadSourceConfig as AdapterConfig, DownloadSourceError, ProxyConfig as AdapterProxy,
    ProxyHealth, ProxyMode as AdapterProxyMode, SourceErrorKind, SourceMode as AdapterSourceMode,
    SourceStatus, VersionSourceMode,
};
use adlo_protocol::{
    DownloadSourceConfig, DownloadSourceMode, DownloadSourceProxyHealth, DownloadSourceStatus,
    ErrorCode, ProxyConfig, ProxyMode, SourceProbeErrorKind, SourceTestRequest, SourceTestResult,
};
use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use serde_json::Value;

use super::{ServerError, ServerState, parse_body};

pub(super) fn config_to_dto(config: &AdapterConfig) -> DownloadSourceConfig {
    DownloadSourceConfig {
        version: config.version,
        npm_registry: config.npm_registry.clone(),
        dsh_mirror: config.dsh_mirror.clone(),
        proxy: proxy_to_dto(&config.proxy),
        prefer_offline: config.prefer_offline,
        source_mode: match config.source_mode {
            AdapterSourceMode::Auto => DownloadSourceMode::Auto,
            AdapterSourceMode::Manual => DownloadSourceMode::Manual,
        },
        version_source: version_source_to_dto(config.version_source),
        opencode_version_source: version_source_to_dto(config.opencode_version_source),
        opencode_isolated_session_db: config.opencode_isolated_session_db,
    }
}

fn proxy_to_dto(proxy: &AdapterProxy) -> ProxyConfig {
    ProxyConfig {
        mode: match proxy.mode {
            AdapterProxyMode::Auto => ProxyMode::Auto,
            AdapterProxyMode::Manual => ProxyMode::Manual,
            AdapterProxyMode::None => ProxyMode::None,
        },
        http_proxy: proxy.http_proxy.clone(),
        https_proxy: proxy.https_proxy.clone(),
        no_proxy: proxy.no_proxy.clone(),
    }
}

fn version_source_to_dto(mode: VersionSourceMode) -> adlo_protocol::HarnessSourceMode {
    match mode {
        VersionSourceMode::Auto => adlo_protocol::HarnessSourceMode::Auto,
        VersionSourceMode::System => adlo_protocol::HarnessSourceMode::System,
        VersionSourceMode::Host => adlo_protocol::HarnessSourceMode::Host,
    }
}

pub(super) fn proxy_health_to_dto(health: ProxyHealth) -> DownloadSourceProxyHealth {
    DownloadSourceProxyHealth {
        endpoint: health.endpoint,
        auto_fallback: health.auto_fallback,
    }
}

fn download_error(error: DownloadSourceError) -> ServerError {
    match error {
        DownloadSourceError::Config(message) => {
            ServerError::new(ErrorCode::InvalidRequest, message)
        }
        DownloadSourceError::Io(message) | DownloadSourceError::Internal(message) => {
            ServerError::new(ErrorCode::Internal, message)
        }
    }
}

fn invalid(message: impl Into<String>) -> ServerError {
    ServerError::new(ErrorCode::InvalidRequest, message)
}

fn field<'a>(
    object: &'a serde_json::Map<String, Value>,
    camel: &str,
    snake: &str,
) -> Option<&'a Value> {
    object.get(camel).or_else(|| object.get(snake))
}

fn apply_proxy_patch(proxy: &mut AdapterProxy, value: &Value) -> Result<(), ServerError> {
    if value.is_null() {
        return Ok(());
    }
    let Some(object) = value.as_object() else {
        return Err(invalid("proxy must be object"));
    };
    if let Some(mode) = field(object, "mode", "mode") {
        match mode {
            Value::String(raw) => {
                proxy.mode = match raw.as_str() {
                    "auto" => AdapterProxyMode::Auto,
                    "manual" => AdapterProxyMode::Manual,
                    "none" => AdapterProxyMode::None,
                    other => return Err(invalid(format!("invalid proxy mode: {other}"))),
                };
            }
            Value::Null => {}
            _ => return Err(invalid("proxy mode must be string or null")),
        }
    }
    for (camel, snake, slot) in [
        ("httpProxy", "http_proxy", &mut proxy.http_proxy),
        ("httpsProxy", "https_proxy", &mut proxy.https_proxy),
        ("noProxy", "no_proxy", &mut proxy.no_proxy),
    ] {
        match field(object, camel, snake) {
            Some(Value::String(text)) => *slot = Some(text.clone()),
            Some(Value::Null) => *slot = None,
            Some(_) => return Err(invalid(format!("{camel} must be string or null"))),
            None => {}
        }
    }
    Ok(())
}

fn apply_patch(config: &mut AdapterConfig, value: &Value) -> Result<(), ServerError> {
    let Some(object) = value.as_object() else {
        return Err(invalid("config body must be a JSON object"));
    };
    if let Some(registry) = field(object, "npmRegistry", "npm_registry") {
        match registry {
            Value::String(text) => config.npm_registry = text.clone(),
            Value::Null => {}
            _ => return Err(invalid("npmRegistry must be string or null")),
        }
    }
    if let Some(mirror) = field(object, "dshMirror", "dsh_mirror") {
        config.dsh_mirror = match mirror {
            Value::String(text) => Some(text.clone()),
            Value::Null => None,
            _ => return Err(invalid("dshMirror must be string or null")),
        };
    }
    if let Some(mode) = field(object, "sourceMode", "source_mode") {
        match mode {
            Value::String(raw) => {
                config.source_mode = match raw.as_str() {
                    "auto" => AdapterSourceMode::Auto,
                    "manual" => AdapterSourceMode::Manual,
                    other => return Err(invalid(format!("invalid source mode: {other}"))),
                };
            }
            Value::Null => {}
            _ => return Err(invalid("sourceMode must be string or null")),
        }
    }
    if let Some(mode) = field(object, "versionSource", "version_source") {
        match mode {
            Value::String(raw) => {
                config.version_source = match raw.as_str() {
                    "auto" => VersionSourceMode::Auto,
                    "system" => VersionSourceMode::System,
                    "host" => VersionSourceMode::Host,
                    other => return Err(invalid(format!("invalid version source: {other}"))),
                };
            }
            Value::Null => {}
            _ => return Err(invalid("versionSource must be string or null")),
        }
    }
    if let Some(mode) = field(object, "opencodeVersionSource", "opencode_version_source") {
        match mode {
            Value::String(raw) => {
                config.opencode_version_source = match raw.as_str() {
                    "auto" => VersionSourceMode::Auto,
                    "system" => VersionSourceMode::System,
                    "host" => VersionSourceMode::Host,
                    other => {
                        return Err(invalid(format!("invalid opencode version source: {other}")));
                    }
                };
            }
            Value::Null => {}
            _ => return Err(invalid("opencodeVersionSource must be string or null")),
        }
    }
    if let Some(enabled) = field(
        object,
        "opencodeIsolatedSessionDb",
        "opencode_isolated_session_db",
    ) {
        match enabled {
            Value::Bool(flag) => config.opencode_isolated_session_db = *flag,
            Value::Null => {}
            _ => return Err(invalid("opencodeIsolatedSessionDb must be boolean")),
        }
    }
    if let Some(prefer) = field(object, "preferOffline", "prefer_offline") {
        match prefer {
            Value::Bool(flag) => config.prefer_offline = *flag,
            Value::Null => {}
            _ => return Err(invalid("preferOffline must be boolean or null")),
        }
    }
    if let Some(proxy) = field(object, "proxy", "proxy") {
        apply_proxy_patch(&mut config.proxy, proxy)?;
    }
    Ok(())
}

fn source_result_to_dto(status: SourceStatus) -> SourceTestResult {
    SourceTestResult {
        reachable: status.reachable,
        latency_ms: status.latency_ms,
        error: status.error,
        error_kind: status.error_kind.map(|kind| match kind {
            SourceErrorKind::ProxyUnreachable => SourceProbeErrorKind::ProxyUnreachable,
            SourceErrorKind::Network => SourceProbeErrorKind::Network,
            SourceErrorKind::Http => SourceProbeErrorKind::Http,
            SourceErrorKind::Unknown => SourceProbeErrorKind::Unknown,
        }),
        proxy: status.proxy,
        http_status: status.http_status,
    }
}

/// `GET /api/v1/source/config`.
pub(super) async fn get_config(
    State(state): State<ServerState>,
) -> Result<Json<DownloadSourceConfig>, ServerError> {
    let config = download_source::load(&state.data_dir).map_err(download_error)?;
    Ok(Json(config_to_dto(&config)))
}

/// `POST /api/v1/source/config` — atomic PATCH save; returns the full config.
pub(super) async fn save_config(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<DownloadSourceConfig>, ServerError> {
    let Json(value) = body.map_err(|error| invalid(error.body_text()))?;
    let _guard = state.source_lock.lock().await;
    let mut config = download_source::load(&state.data_dir).map_err(download_error)?;
    apply_patch(&mut config, &value)?;
    download_source::save(&state.data_dir, &config).map_err(download_error)?;
    download_source::invalidate_proxy_health_cache();
    Ok(Json(config_to_dto(&config)))
}

/// `GET /api/v1/source/status` — config plus effective proxy health.
pub(super) async fn status(
    State(state): State<ServerState>,
) -> Result<Json<DownloadSourceStatus>, ServerError> {
    let config = download_source::load(&state.data_dir).map_err(download_error)?;
    let health = download_source::proxy_health(&config).await;
    Ok(Json(DownloadSourceStatus {
        config: config_to_dto(&config),
        proxy_effective: proxy_health_to_dto(health),
    }))
}

/// `POST /api/v1/source/test`.
pub(super) async fn test_source(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<SourceTestResult>, ServerError> {
    let request: SourceTestRequest = parse_body(body)?;
    let url = request.url.trim().to_string();
    if url.is_empty() {
        return Err(invalid("url must not be empty"));
    }
    let config = download_source::load(&state.data_dir).map_err(download_error)?;
    let status = download_source::test_source(&url, &config, Duration::from_secs(10)).await;
    Ok(Json(source_result_to_dto(status)))
}
