//! Plugin domain routes: thin HTTP adapter over `adlo-plugin`.
//!
//! Business rules (manifest validation, copy-in install, grants, lifecycle,
//! storage quota, asset traversal checks) live in the kernel crate. This module
//! only parses requests, maps errors to protocol codes and returns DTOs.

use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use adlo_adapters::logging::{LogLevel, LogSink};
use adlo_plugin::{
    BUILTIN_PLUGINS, CapabilityId, InstalledPlugin, PluginError, PluginRegistry, PluginStatus,
    is_builtin_id, read_plugin_asset,
};
use adlo_protocol::{
    ErrorCode, EventEnvelope, PluginAssetQuery, PluginBuiltin, PluginGrantsRequest,
    PluginIdRequest, PluginImportRequest, PluginStatus as WirePluginStatus, PluginStatusRequest,
    PluginStorageKeyRequest, PluginStorageSetRequest, PluginSummary,
};
use axum::Json;
use axum::Router;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};

use super::{ServerError, ServerState, parse_body};

/// Open the plugin registry under `<data_dir>/plugins.db` + `<data_dir>/plugins`.
/// Built-in catalogs are only registered when the host supplies a source folder
/// under `<data_dir>/builtin-plugins/<id>`; R7a embeds no translate runtime.
pub(super) fn init(data_dir: &Path, log: &LogSink) -> Option<Arc<PluginRegistry>> {
    let db_path = data_dir.join("plugins.db");
    let plugins_dir = data_dir.join("plugins");
    let host_version = semver::Version::parse(adlo_protocol::APP_VERSION)
        .unwrap_or_else(|_| semver::Version::new(0, 1, 0));
    let registry = match PluginRegistry::open(&db_path, &plugins_dir, host_version) {
        Ok(registry) => Arc::new(registry),
        Err(error) => {
            log.log(
                LogLevel::Warn,
                "plugins",
                &format!("plugin registry unavailable: {error}"),
            );
            return None;
        }
    };
    let builtin_root = data_dir.join("builtin-plugins");
    for builtin in BUILTIN_PLUGINS {
        let source = builtin_root.join(builtin.id);
        if !source.is_dir() {
            continue;
        }
        if let Err(error) = registry.ensure_builtin(&source, &timestamp()) {
            log.log(
                LogLevel::Warn,
                "plugins",
                &format!("ensure builtin {} failed: {error}", builtin.id),
            );
        }
    }
    Some(registry)
}

fn timestamp() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!("unix-ms:{millis}")
}

fn registry(state: &ServerState) -> Result<Arc<PluginRegistry>, ServerError> {
    state.plugins.clone().ok_or_else(|| {
        ServerError::new(
            ErrorCode::Internal,
            "plugin registry unavailable: failed to initialize at startup",
        )
    })
}

fn plugin_error(error: PluginError) -> ServerError {
    match error {
        PluginError::NotFound(message) => ServerError::new(ErrorCode::NotFound, message),
        // Re-importing the same version is an identity conflict, not a malformed request.
        PluginError::InvalidInput(message) if message.contains("已安装") => {
            ServerError::new(ErrorCode::Conflict, message)
        }
        PluginError::InvalidInput(message) | PluginError::Security(message) => {
            ServerError::new(ErrorCode::InvalidRequest, message)
        }
        PluginError::ApprovalRequired(message) => {
            ServerError::new(ErrorCode::InvalidRequest, message)
        }
        PluginError::Storage(message) | PluginError::Io(message) => {
            ServerError::new(ErrorCode::Internal, message)
        }
    }
}

fn wire_status(status: PluginStatus) -> WirePluginStatus {
    match status {
        PluginStatus::Enabled => WirePluginStatus::Enabled,
        PluginStatus::Stopped => WirePluginStatus::Stopped,
        PluginStatus::Disabled => WirePluginStatus::Disabled,
    }
}

fn kernel_status(status: WirePluginStatus) -> PluginStatus {
    match status {
        WirePluginStatus::Enabled => PluginStatus::Enabled,
        WirePluginStatus::Stopped => PluginStatus::Stopped,
        WirePluginStatus::Disabled => PluginStatus::Disabled,
    }
}

fn summarize(plugin: InstalledPlugin) -> PluginSummary {
    PluginSummary {
        id: plugin.id.as_str().to_string(),
        name: plugin.name,
        version: plugin.version.to_string(),
        description: None,
        author: None,
        status: wire_status(plugin.status),
        capabilities: plugin
            .capabilities
            .iter()
            .map(|capability| capability.as_str().to_string())
            .collect(),
        grants: plugin
            .grants
            .iter()
            .map(|grant| grant.as_str().to_string())
            .collect(),
        consented: plugin.consented,
        origins: plugin.origins,
        category: None,
        panel_entry: plugin.panel_entry,
        icon: plugin.icon,
        source_path: plugin.source_dir.to_string_lossy().into_owned(),
        installed_path: plugin.install_dir.to_string_lossy().into_owned(),
        builtin: plugin.builtin,
        tombstone: false,
        installed_at: plugin.installed_at,
        error: None,
    }
}

fn emit_changed(state: &ServerState, reason: &str, id: Option<&str>) {
    let payload = match id {
        Some(id) => json!({ "reason": reason, "id": id }),
        None => json!({ "reason": reason }),
    };
    state.emit(EventEnvelope::new("plugins.changed", payload));
}

/// `GET /api/v1/plugin/list`.
pub(super) async fn list(
    State(state): State<ServerState>,
) -> Result<Json<Vec<PluginSummary>>, ServerError> {
    let registry = registry(&state)?;
    let plugins = registry.list().map_err(plugin_error)?;
    Ok(Json(plugins.into_iter().map(summarize).collect()))
}

/// `POST /api/v1/plugin/import`.
pub(super) async fn import(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<PluginSummary>, ServerError> {
    let request: PluginImportRequest = parse_body(body)?;
    let registry = registry(&state)?;
    let plugin = registry
        .install_from_dir(Path::new(&request.source_path), &timestamp())
        .map_err(plugin_error)?;
    let id = plugin.id.as_str().to_string();
    emit_changed(&state, "imported", Some(&id));
    Ok(Json(summarize(plugin)))
}

/// `POST /api/v1/plugin/status`.
pub(super) async fn status(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<PluginSummary>, ServerError> {
    let request: PluginStatusRequest = parse_body(body)?;
    let registry = registry(&state)?;
    registry
        .set_status(&request.id, kernel_status(request.status))
        .map_err(plugin_error)?;
    let plugin = registry.get(&request.id).map_err(plugin_error)?;
    emit_changed(&state, "status", Some(&request.id));
    Ok(Json(summarize(plugin)))
}

/// `POST /api/v1/plugin/grants`.
pub(super) async fn grants(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<PluginSummary>, ServerError> {
    let request: PluginGrantsRequest = parse_body(body)?;
    let mut parsed = Vec::with_capacity(request.grants.len());
    for raw in &request.grants {
        let capability = CapabilityId::parse(raw).ok_or_else(|| {
            ServerError::new(ErrorCode::InvalidRequest, format!("未知能力 {raw}"))
        })?;
        parsed.push(capability);
    }
    let registry = registry(&state)?;
    registry
        .set_grants(&request.id, &parsed)
        .map_err(plugin_error)?;
    let plugin = registry.get(&request.id).map_err(plugin_error)?;
    emit_changed(&state, "grants", Some(&request.id));
    Ok(Json(summarize(plugin)))
}

/// `POST /api/v1/plugin/uninstall`.
pub(super) async fn uninstall(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<Value>, ServerError> {
    let request: PluginIdRequest = parse_body(body)?;
    let registry = registry(&state)?;
    registry.uninstall(&request.id).map_err(plugin_error)?;
    emit_changed(&state, "uninstalled", Some(&request.id));
    Ok(Json(Value::Null))
}

/// `GET /api/v1/plugin/builtin`.
pub(super) async fn builtin(
    State(state): State<ServerState>,
) -> Result<Json<Vec<PluginBuiltin>>, ServerError> {
    let registry = registry(&state)?;
    let mut entries = Vec::with_capacity(BUILTIN_PLUGINS.len());
    for metadata in BUILTIN_PLUGINS {
        let installed = match registry.get(metadata.id) {
            Ok(_) => true,
            Err(PluginError::NotFound(_)) => false,
            Err(error) => return Err(plugin_error(error)),
        };
        let dismissed = registry
            .builtin_dismissed(metadata.id)
            .map_err(plugin_error)?;
        entries.push(PluginBuiltin {
            id: metadata.id.to_string(),
            name: metadata.name.to_string(),
            version: metadata.version.to_string(),
            installed,
            dismissed,
        });
    }
    Ok(Json(entries))
}

/// `POST /api/v1/plugin/restore`.
pub(super) async fn restore(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<PluginSummary>, ServerError> {
    let request: PluginIdRequest = parse_body(body)?;
    if !is_builtin_id(&request.id) {
        return Err(ServerError::new(
            ErrorCode::NotFound,
            format!("内置插件 {} 不存在", request.id),
        ));
    }
    let source = state.data_dir.join("builtin-plugins").join(&request.id);
    if !source.is_dir() {
        return Err(ServerError::new(
            ErrorCode::NotFound,
            format!(
                "内置插件 {} 的资源缺失（宿主未提供内置插件源目录），无法恢复",
                request.id
            ),
        ));
    }
    let registry = registry(&state)?;
    let plugin = registry
        .restore_builtin(&request.id, &source, &timestamp())
        .map_err(plugin_error)?;
    emit_changed(&state, "restored", Some(&request.id));
    Ok(Json(summarize(plugin)))
}

/// `POST /api/v1/plugin/storage/get`.
pub(super) async fn storage_get(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<Option<String>>, ServerError> {
    let request: PluginStorageKeyRequest = parse_body(body)?;
    let registry = registry(&state)?;
    let value = registry
        .storage_get(&request.id, &request.key)
        .map_err(plugin_error)?;
    Ok(Json(value))
}

/// `POST /api/v1/plugin/storage/set`.
pub(super) async fn storage_set(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<Value>, ServerError> {
    let request: PluginStorageSetRequest = parse_body(body)?;
    let registry = registry(&state)?;
    registry
        .storage_set(&request.id, &request.key, &request.value, &timestamp())
        .map_err(plugin_error)?;
    Ok(Json(Value::Null))
}

/// `POST /api/v1/plugin/storage/delete`.
pub(super) async fn storage_delete(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: PluginStorageKeyRequest = parse_body(body)?;
    let registry = registry(&state)?;
    let deleted = registry
        .storage_delete(&request.id, &request.key)
        .map_err(plugin_error)?;
    Ok(Json(deleted))
}

/// `POST /api/v1/plugin/storage/clear`.
pub(super) async fn storage_clear(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<u64>, ServerError> {
    let request: PluginIdRequest = parse_body(body)?;
    let registry = registry(&state)?;
    let deleted = registry.storage_clear(&request.id).map_err(plugin_error)?;
    Ok(Json(deleted))
}

/// `GET /api/v1/plugin-asset?id=…&path=…` — raw bytes with sandbox headers.
pub(super) async fn asset(
    State(state): State<ServerState>,
    Query(query): Query<PluginAssetQuery>,
) -> Result<Response, ServerError> {
    let plugins_dir = state.data_dir.join("plugins");
    let asset = read_plugin_asset(&plugins_dir, &query.id, &query.path).map_err(plugin_error)?;
    Ok((
        [
            (header::CONTENT_TYPE, asset.content_type),
            (header::CACHE_CONTROL, asset.cache_control()),
            (
                header::CONTENT_SECURITY_POLICY,
                asset.content_security_policy(),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, asset.content_type_options()),
        ],
        asset.bytes,
    )
        .into_response())
}

/// Plugin routes merged into the main app router.
pub(super) fn router() -> Router<ServerState> {
    Router::new()
        .route("/api/v1/plugin/list", get(list))
        .route("/api/v1/plugin/import", post(import))
        .route("/api/v1/plugin/status", post(status))
        .route("/api/v1/plugin/grants", post(grants))
        .route("/api/v1/plugin/uninstall", post(uninstall))
        .route("/api/v1/plugin/storage/get", post(storage_get))
        .route("/api/v1/plugin/storage/set", post(storage_set))
        .route("/api/v1/plugin/storage/delete", post(storage_delete))
        .route("/api/v1/plugin/storage/clear", post(storage_clear))
        .route("/api/v1/plugin/builtin", get(builtin))
        .route("/api/v1/plugin/restore", post(restore))
        .route("/api/v1/plugin-asset", get(asset))
}
