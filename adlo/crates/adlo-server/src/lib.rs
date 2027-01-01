//! Adlo thin server: configuration, wiring, routes, WebSocket and task effects.

mod harness;
mod plugins;
mod source;
mod update;

use std::collections::HashMap;
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use adlo_adapters::browser::{
    BrowserError as AdapterBrowserError, BrowserErrorKind, BrowserEvent, BrowserRuntime,
    BrowserRuntimeConfig,
};
use adlo_adapters::browser_data::{BrowserDataError, BrowserDataErrorKind, BrowserDataStore};
use adlo_adapters::clipboard::{
    ClipboardAsset, ClipboardStore, SharedClipboardStore, spawn_monitor, write_item_to_clipboard,
};
use adlo_adapters::config::{
    EnvConfigFile, ensure_dirs, load_env_config, load_preferences, load_ui_state, load_wizard,
    save_env_config, save_preferences, save_ui_state, save_wizard,
};
use adlo_adapters::environment::{
    CANCELLED, EnvContext, install_dep, probe_all, uninstall_dep, validate_custom_path,
};
use adlo_adapters::logging::{LogLevel, LogSink};
use adlo_adapters::port_scan::{
    PortDetails, get_port_details, scan_ports, validate_ports as validate_scan_ports,
};
use adlo_adapters::pty::TerminalManager;
use adlo_adapters::sysmon::SystemMonitor;
use adlo_adapters::workspace::{
    WorkspaceRegistry, list_tree_children, load_workspace_registry, open_workspace,
    register_workspace, save_workspace_registry,
};
use adlo_adapters::workspace_files::{
    create_file, create_folder, delete_entry, duplicate_entry_to, move_entry_to, outline_file,
    read_media_file, read_text_file, rename_entry, search_file_names, search_in_files,
    update_text_file,
};
use adlo_adapters::workspace_git::{
    capture_git_status, commit_git_changes, discard_git_all, discard_git_file, init_git_repository,
    read_change_preview, stage_git_all, stage_git_file, unstage_git_all, unstage_git_file,
};
use adlo_adapters::workspace_watch::{WorkspaceWatcher, watch_workspace};
use adlo_domain::config::{resolve_data_dir, resolve_log_dir};
use adlo_domain::environment::{DEPS, is_known_dep};
use adlo_domain::settings::{apply_patch, default_preferences};
use adlo_domain::task::{start_task, task_cancel, task_fail, task_progress, task_succeed};
use adlo_protocol::{
    APP_VERSION, ApiError, AppInfo, AppRuntimeInfo, BrowserAddBookmarkRequest,
    BrowserBookmarksExportResponse, BrowserBookmarksImportRequest, BrowserBookmarksImportResponse,
    BrowserBookmarksSnapshot, BrowserCreateFolderRequest, BrowserCreateTabRequest,
    BrowserDeleteFolderRequest, BrowserDownloadRecord, BrowserDownloadRedownloadRequest,
    BrowserDownloadRequest, BrowserDownloadSettings, BrowserDownloadSettingsRequest,
    BrowserFocusInput, BrowserFrameQuery, BrowserHistoryDeleteRequest, BrowserHistoryQuery,
    BrowserHistoryRecordRequest, BrowserHistoryResponse, BrowserHistoryTitleRequest,
    BrowserHistoryUrlRequest, BrowserImeInput, BrowserKeyInput, BrowserNavigateRequest,
    BrowserPointerInput, BrowserPortDetails, BrowserPortProcess, BrowserPortScanEntry,
    BrowserPortScanQuery, BrowserPortScanResponse, BrowserRemoveBookmarkRequest,
    BrowserRemoveBookmarkUrlRequest, BrowserResizeRequest, BrowserSearchEngineDeleteRequest,
    BrowserSearchEngineSaveRequest, BrowserSearchEngineSelectRequest, BrowserSearchEnginesSnapshot,
    BrowserState, BrowserTab, BrowserTabClosed, BrowserTabRequest, BrowserToggleBookmarkRequest,
    BrowserUpdateBookmarkRequest, BrowserUpdateFolderRequest, BrowserWheelInput,
    ClipboardChangeOperation, ClipboardChanged, ClipboardIdRequest, ClipboardListQuery,
    ClipboardListResponse, ClipboardUpdateRequest, DefaultBrowserStatus, DepRequest, ENV_DEP_KEYS,
    EnvStatusChanged, EnvStatusResponse, EnvTask, ErrorCode, EventEnvelope, GitSnapshot,
    HealthResponse, LogLevel as PreferenceLogLevel, PROTOCOL_VERSION, Preferences,
    PreferencesPatch, RecheckRequest, SelectSourceRequest, ServerStatusPayload,
    SetCustomPathRequest, SourceMode, StorageStatus, StorageToolPath, SystemSnapshot, TaskAction,
    TaskStatus, TerminalCreateRequest, TerminalEventsQuery, TerminalEventsResponse,
    TerminalFocusRequest, TerminalGraphicsResponse, TerminalInputRequest, TerminalKeyRequest,
    TerminalMouseRequest, TerminalPasteRequest, TerminalResizeRequest, TerminalSessionInfo,
    TerminalSessionRequest, TerminalSnapshot, TerminalSnapshotQuery, UiState, WizardDoneAction,
    WizardDoneRequest, WizardState, WorkspaceChangePreview, WorkspaceCreateFileRequest,
    WorkspaceEntryRequest, WorkspaceFileDocument, WorkspaceFileNameSearchResponse,
    WorkspaceFileSearchRequest, WorkspaceGitCommitRequest, WorkspaceGitFileRequest,
    WorkspaceGitInitRequest, WorkspaceGitRepoRequest, WorkspaceGitRequest, WorkspaceIdRequest,
    WorkspaceMediaQuery, WorkspaceMeta, WorkspaceOutlineItem, WorkspacePathPairRequest,
    WorkspacePathRequest, WorkspaceRemovedResponse, WorkspaceRenameRequest,
    WorkspaceSearchResponse, WorkspaceTreeQuery, WorkspaceTreeResponse, WorkspaceUpdateFileRequest,
    WslDetectionResult, default_browser_configured_ports, is_history_candidate, strip_token_param,
};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::sync::broadcast;

/// Process configuration after CLI and environment resolution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerConfig {
    pub port: u16,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub log_level: String,
}

/// Parse the server command line. CLI values win over `ADLO_*` values, which
/// win over defaults. `--port 0` asks the OS for a random loopback port.
pub fn parse_config<I, S>(
    args: I,
    env: impl Fn(&str) -> Option<String>,
) -> Result<ServerConfig, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = args
        .into_iter()
        .map(|arg| arg.as_ref().to_string())
        .collect();
    let mut cli_port = None;
    let mut cli_data = None;
    let mut cli_log = None;
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        let value = args
            .get(index + 1)
            .ok_or_else(|| format!("{flag} requires a value"))?;
        match flag {
            "--port" => cli_port = Some(value.clone()),
            "--data-dir" => cli_data = Some(value.clone()),
            "--log-dir" => cli_log = Some(value.clone()),
            "--help" | "-h" => {
                return Err(
                    "usage: adlo-server [--port 0|N] [--data-dir DIR] [--log-dir DIR]".into(),
                );
            }
            other => return Err(format!("unknown argument: {other}")),
        }
        index += 2;
    }
    let port_raw = cli_port
        .or_else(|| env("ADLO_SERVER_PORT"))
        .unwrap_or_else(|| "0".into());
    let port: u16 = port_raw
        .trim()
        .parse()
        .map_err(|_| format!("invalid port: {port_raw}"))?;
    let data_override = cli_data.or_else(|| env("ADLO_DATA_DIR"));
    let platform = dirs::data_dir();
    let data_dir = resolve_data_dir(data_override.as_deref(), platform.as_deref())
        .ok_or_else(|| "could not resolve the platform application-data directory".to_string())?;
    let log_override = cli_log.or_else(|| env("ADLO_LOG_DIR"));
    let log_dir = resolve_log_dir(&data_dir, log_override.as_deref());
    let log_level = env("ADLO_LOG_LEVEL").unwrap_or_else(|| "info".into());
    Ok(ServerConfig {
        port,
        data_dir,
        log_dir,
        log_level,
    })
}

/// Shared process state.
#[derive(Clone)]
pub struct ServerState {
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub port: u16,
    pub preferences: Arc<std::sync::Mutex<Preferences>>,
    pub env_config: Arc<std::sync::Mutex<EnvConfigFile>>,
    pub wizard: Arc<std::sync::Mutex<WizardState>>,
    pub ui_state: Arc<std::sync::Mutex<UiState>>,
    pub clipboard_store: SharedClipboardStore,
    pub sysmon: Arc<std::sync::Mutex<SystemMonitor>>,
    pub pty_manager: Arc<tokio::sync::Mutex<TerminalManager>>,
    pub browser: BrowserRuntime,
    pub browser_data: Arc<std::sync::Mutex<BrowserDataStore>>,
    pub workspace_registry: Arc<std::sync::Mutex<WorkspaceRegistry>>,
    pub workspace_watcher: Arc<std::sync::Mutex<Option<WorkspaceWatcher>>>,
    pub tasks: Arc<std::sync::Mutex<HashMap<String, EnvTask>>>,
    pub cancels: Arc<std::sync::Mutex<HashMap<String, Arc<AtomicBool>>>>,
    pub env_ctx: Arc<EnvContext>,
    pub plugins: Option<Arc<adlo_plugin::PluginRegistry>>,
    pub events: broadcast::Sender<EventEnvelope>,
    pub log: Arc<LogSink>,
    pub task_seq: Arc<AtomicU64>,
    pub source_lock: Arc<tokio::sync::Mutex<()>>,
    pub dsh_op_lock: Arc<tokio::sync::Mutex<()>>,
    pub opencode_op_lock: Arc<tokio::sync::Mutex<()>>,
    pub dsh_task: Arc<harness::HarnessTaskSlot>,
    pub opencode_task: Arc<harness::HarnessTaskSlot>,
    pub update_sources: Vec<String>,
    pub dsh_runtime: adlo_adapters::dsh_runtime::DshRuntime,
}

impl ServerState {
    fn health(&self) -> HealthResponse {
        HealthResponse {
            ok: true,
            protocol_version: PROTOCOL_VERSION,
            version: APP_VERSION.to_string(),
            port: self.port,
            data_dir: self.data_dir.to_string_lossy().into_owned(),
        }
    }

    fn emit(&self, event: EventEnvelope) {
        let _ = self.events.send(event);
    }

    fn progress_event(task: &EnvTask) -> EventEnvelope {
        EventEnvelope::new("env.task.progress", json!({ "task": task }))
    }

    fn snapshot(&self) -> EnvStatusResponse {
        let preferences = self
            .preferences
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        let custom = self
            .env_config
            .lock()
            .map(|guard| guard.custom_paths.clone())
            .unwrap_or_default();
        let tasks = self
            .tasks
            .lock()
            .map(|guard| guard.values().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        let wizard = self
            .wizard
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or(WizardState {
                required: true,
                completed: false,
                dismissed: false,
            });
        let mut tasks = tasks;
        tasks.sort_by(|left, right| left.dep.cmp(&right.dep));
        EnvStatusResponse {
            deps: probe_all(&preferences, &custom, &self.data_dir, &self.env_ctx),
            tasks,
            wizard,
        }
    }

    fn broadcast_status(&self) {
        let snapshot = self.snapshot();
        let payload = EnvStatusChanged {
            deps: snapshot.deps,
            tasks: snapshot.tasks,
        };
        if let Ok(value) = serde_json::to_value(payload) {
            self.emit(EventEnvelope::new("env.status.changed", value));
        }
    }

    fn broadcast_preferences(&self, prefs: &Preferences) {
        if let Ok(value) = serde_json::to_value(prefs) {
            self.emit(EventEnvelope::new("preferences.changed", value));
        }
    }
}

/// Local wrapper so the server can attach HTTP semantics to protocol errors.
#[derive(Debug)]
pub struct ServerError(pub ApiError);

impl ServerError {
    fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self(ApiError::new(code, message))
    }
}

impl From<ApiError> for ServerError {
    fn from(error: ApiError) -> Self {
        Self(error)
    }
}

fn internal(error: impl std::fmt::Display) -> ServerError {
    ServerError::new(ErrorCode::Internal, error.to_string())
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn parse_body<T: serde::de::DeserializeOwned>(
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<T, ServerError> {
    let Json(value) =
        body.map_err(|error| ServerError::new(ErrorCode::InvalidRequest, error.body_text()))?;
    serde_json::from_value(value).map_err(|error| {
        ServerError::new(
            ErrorCode::InvalidRequest,
            format!("invalid request body: {error}"),
        )
    })
}

fn require_dep(dep: &str) -> Result<(), ServerError> {
    if is_known_dep(dep) {
        Ok(())
    } else {
        Err(ServerError::new(
            ErrorCode::InvalidDependency,
            format!("unknown environment dependency: {dep}"),
        ))
    }
}

fn task_running(state: &ServerState, dep: &str) -> bool {
    state
        .tasks
        .lock()
        .ok()
        .and_then(|tasks| tasks.get(dep).cloned())
        .is_some_and(|task| task.status == TaskStatus::Running)
}

async fn health(State(state): State<ServerState>) -> Json<HealthResponse> {
    Json(state.health())
}

async fn get_preferences(
    State(state): State<ServerState>,
) -> Result<Json<Preferences>, ServerError> {
    let preferences = state
        .preferences
        .lock()
        .map_err(|_| internal("preferences lock poisoned"))?
        .clone();
    Ok(Json(preferences))
}

fn runtime_log_level(level: PreferenceLogLevel) -> LogLevel {
    match level {
        PreferenceLogLevel::Error => LogLevel::Error,
        PreferenceLogLevel::Warn => LogLevel::Warn,
        PreferenceLogLevel::Info => LogLevel::Info,
        PreferenceLogLevel::Debug | PreferenceLogLevel::Trace => LogLevel::Debug,
    }
}

async fn patch_preferences(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Preferences>, ServerError> {
    let patch: PreferencesPatch = parse_body(body)?;
    if patch.is_empty() {
        return Err(ServerError::new(
            ErrorCode::InvalidRequest,
            "preference patch must change at least one field or set reset",
        ));
    }
    let mut prefs = state
        .preferences
        .lock()
        .map_err(|_| internal("preferences lock poisoned"))?;
    let next = apply_patch(&prefs, &patch)
        .map_err(|error| ServerError::new(ErrorCode::InvalidRequest, error.to_string()))?;
    let previous = prefs.clone();
    let mut env_previous = None;
    if patch.reset == Some(true) {
        env_previous = Some(
            state
                .env_config
                .lock()
                .map_err(|_| internal("environment config lock poisoned"))?
                .clone(),
        );
        save_env_config(&state.data_dir, &EnvConfigFile::default()).map_err(internal)?;
    }
    *prefs = next.clone();
    if let Err(error) = save_preferences(&state.data_dir, &prefs) {
        *prefs = previous;
        if let Some(previous) = env_previous {
            let _ = save_env_config(&state.data_dir, &previous);
        }
        return Err(internal(error));
    }
    drop(prefs);
    if let Some(level) = patch.log_level {
        state.log.set_level(runtime_log_level(level));
    }
    if patch.terminal_log_mode.is_some() || patch.debug_log_mode.is_some() {
        state.log.log(
            LogLevel::Info,
            "settings",
            "terminal/debug log mode preference persisted; runtime write mode is append in this build",
        );
    }
    state.broadcast_preferences(&next);
    Ok(Json(next))
}

async fn get_app_info(State(state): State<ServerState>) -> Result<Json<AppInfo>, ServerError> {
    let preferences = state
        .preferences
        .lock()
        .map_err(|_| internal("preferences lock poisoned"))?
        .clone();
    let current_workspace = state
        .workspace_registry
        .lock()
        .map_err(|_| internal("workspace registry lock poisoned"))?
        .current
        .clone();
    Ok(Json(AppInfo {
        app_name: "Adlo".to_string(),
        version: APP_VERSION.to_string(),
        runtime: AppRuntimeInfo {
            shell: "native-wasm".to_string(),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            log_dir: state.log_dir.to_string_lossy().into_owned(),
        },
        data_dir: state.data_dir.to_string_lossy().into_owned(),
        current_workspace,
        preferences,
    }))
}

/// `GET /api/v1/storage/status` — read-only scan of the fresh data layout.
async fn get_storage_status(
    State(state): State<ServerState>,
) -> Result<Json<StorageStatus>, ServerError> {
    let data_dir = state.data_dir.clone();
    let log_dir = state.log_dir.clone();
    let mut status =
        tokio::task::spawn_blocking(move || adlo_adapters::storage::status(&data_dir, &log_dir))
            .await
            .map_err(|error| internal(format!("storage status task failed: {error}")))?
            .map_err(internal)?;
    let snapshot = state.snapshot();
    let mut tool_paths = Vec::new();
    for key in ["node", "git", "bash", "cef"] {
        if let Some(dep) = snapshot.deps.iter().find(|dep| dep.key == key) {
            tool_paths.push(StorageToolPath {
                key: dep.key.clone(),
                path: dep.path.clone(),
                version: dep.version.clone(),
                source: Some(
                    dep.effective
                        .map(SourceMode::as_str)
                        .unwrap_or("none")
                        .to_string(),
                ),
                detected: dep.effective.is_some() || dep.path.is_some(),
            });
        }
    }
    tool_paths.extend(harness::storage_tool_paths(&state).await);
    status.tool_paths = tool_paths;
    Ok(Json(status))
}

/// `GET /api/v1/browser/default-status` — read-only Windows association
/// status; non-Windows platforms return `supported: false`.
async fn get_default_browser_status() -> Result<Json<DefaultBrowserStatus>, ServerError> {
    let status = tokio::task::spawn_blocking(adlo_adapters::default_browser::status)
        .await
        .map_err(|error| internal(format!("default browser status task failed: {error}")))?;
    Ok(Json(status))
}

/// `POST /api/v1/browser/default-register` — explicit user action that writes
/// the Windows per-user registration and opens default-apps settings.
async fn register_default_browser() -> Result<Json<DefaultBrowserStatus>, ServerError> {
    let result =
        tokio::task::spawn_blocking(adlo_adapters::default_browser::register_and_open_settings)
            .await
            .map_err(|error| internal(format!("default browser register task failed: {error}")))?;
    result
        .map(Json)
        .map_err(|error| ServerError::new(ErrorCode::Unavailable, error))
}

/// `POST /api/v1/browser/default-open-settings` — open default-apps settings
/// without writing registry values.
async fn open_default_browser_settings() -> Result<Json<DefaultBrowserStatus>, ServerError> {
    let result = tokio::task::spawn_blocking(|| {
        adlo_adapters::default_browser::open_default_apps_settings()?;
        Ok::<_, String>(adlo_adapters::default_browser::status())
    })
    .await
    .map_err(|error| internal(format!("default browser settings task failed: {error}")))?;
    result
        .map(Json)
        .map_err(|error| ServerError::new(ErrorCode::Unavailable, error))
}

async fn get_env_status(State(state): State<ServerState>) -> Json<EnvStatusResponse> {
    Json(state.snapshot())
}

async fn get_ui_state(State(state): State<ServerState>) -> Result<Json<UiState>, ServerError> {
    let mut ui_state = state
        .ui_state
        .lock()
        .map_err(|_| internal("ui state lock poisoned"))?
        .clone();
    ui_state.browser = ui_state.browser.sanitized();
    Ok(Json(ui_state))
}

async fn put_ui_state(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<UiState>, ServerError> {
    let mut next: UiState = parse_body(body)?;
    next.browser = next.browser.sanitized();
    let mut current = state
        .ui_state
        .lock()
        .map_err(|_| internal("ui state lock poisoned"))?;
    // Several worker threads may save UI state; an older revision must not
    // overwrite a newer one that already landed.
    if next.revision <= current.revision {
        let mut current_state = current.clone();
        current_state.browser = current_state.browser.sanitized();
        return Ok(Json(current_state));
    }
    save_ui_state(&state.data_dir, &next).map_err(internal)?;
    *current = next.clone();
    Ok(Json(next))
}

async fn clipboard_list(
    State(state): State<ServerState>,
    Query(query): Query<ClipboardListQuery>,
) -> Result<Json<ClipboardListResponse>, ServerError> {
    let response = state.clipboard_store.list(&query).map_err(internal)?;
    Ok(Json(response))
}

async fn clipboard_remove(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: ClipboardIdRequest = parse_body(body)?;
    let removed = state
        .clipboard_store
        .remove(&request.id)
        .map_err(internal)?;
    if removed {
        state.emit(EventEnvelope::new(
            "clipboard.changed",
            json!(ClipboardChanged {
                operation: ClipboardChangeOperation::Removed,
                item_id: Some(request.id),
            }),
        ));
    }
    Ok(Json(removed))
}

async fn clipboard_clear(State(state): State<ServerState>) -> Result<Json<usize>, ServerError> {
    let count = state.clipboard_store.clear().map_err(internal)?;
    state.emit(EventEnvelope::new(
        "clipboard.changed",
        json!(ClipboardChanged {
            operation: ClipboardChangeOperation::Cleared,
            item_id: None,
        }),
    ));
    Ok(Json(count))
}

async fn clipboard_write(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: ClipboardIdRequest = parse_body(body)?;
    if state
        .clipboard_store
        .get(&request.id)
        .map_err(internal)?
        .is_none()
    {
        return Err(ServerError::new(
            ErrorCode::NotFound,
            "clipboard item not found",
        ));
    }
    write_item_to_clipboard(&state.clipboard_store, &request.id).map_err(internal)?;
    Ok(Json(true))
}

async fn clipboard_update(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<adlo_protocol::ClipboardItem>, ServerError> {
    let request: ClipboardUpdateRequest = parse_body(body)?;
    let item = state
        .clipboard_store
        .update_text(&request.id, &request.content)
        .map_err(|error| {
            if error == "clipboard item not found" {
                ServerError::new(ErrorCode::NotFound, error)
            } else {
                ServerError::new(ErrorCode::InvalidRequest, error)
            }
        })?;
    state.emit(EventEnvelope::new(
        "clipboard.changed",
        json!(ClipboardChanged {
            operation: ClipboardChangeOperation::Updated,
            item_id: Some(item.id.clone()),
        }),
    ));
    Ok(Json(item))
}

async fn clipboard_asset(
    state: &ServerState,
    id: &str,
    asset: ClipboardAsset,
    content_type: &'static str,
) -> Result<Response, ServerError> {
    let bytes = state
        .clipboard_store
        .asset_bytes(id, asset)
        .map_err(internal)?;
    match bytes {
        Some(bytes) => Ok(([(header::CONTENT_TYPE, content_type)], bytes).into_response()),
        None => Err(ServerError::new(
            ErrorCode::NotFound,
            "clipboard asset not found",
        )),
    }
}

async fn clipboard_image(
    State(state): State<ServerState>,
    Path(id): Path<String>,
) -> Result<Response, ServerError> {
    clipboard_asset(&state, &id, ClipboardAsset::Image, "image/png").await
}

async fn clipboard_thumb(
    State(state): State<ServerState>,
    Path(id): Path<String>,
) -> Result<Response, ServerError> {
    clipboard_asset(&state, &id, ClipboardAsset::Thumb, "image/png").await
}

async fn clipboard_html(
    State(state): State<ServerState>,
    Path(id): Path<String>,
) -> Result<Response, ServerError> {
    clipboard_asset(
        &state,
        &id,
        ClipboardAsset::Html,
        "text/plain; charset=utf-8",
    )
    .await
}

async fn clipboard_rtf(
    State(state): State<ServerState>,
    Path(id): Path<String>,
) -> Result<Response, ServerError> {
    clipboard_asset(
        &state,
        &id,
        ClipboardAsset::Rtf,
        "text/plain; charset=utf-8",
    )
    .await
}

async fn sysmon_snapshot(
    State(state): State<ServerState>,
) -> Result<Json<SystemSnapshot>, ServerError> {
    let sysmon = state.sysmon.clone();
    let snapshot = tokio::task::spawn_blocking(move || {
        sysmon
            .lock()
            .map_err(|_| "sysmon lock poisoned".to_string())
            .map(|mut monitor| monitor.snapshot())
    })
    .await
    .map_err(|error| internal(format!("sysmon task: {error}")))?
    .map_err(internal)?;
    Ok(Json(snapshot))
}

fn workspace_error(error: String) -> ServerError {
    if error.contains("does not exist") {
        ServerError::new(ErrorCode::NotFound, error)
    } else if error.contains("escapes")
        || error.contains("not a directory")
        || error.contains("must stay")
        || error.contains("NUL")
    {
        ServerError::new(ErrorCode::InvalidRequest, error)
    } else {
        internal(error)
    }
}

fn sync_workspace_watcher(state: &ServerState) {
    let root = state.workspace_registry.lock().ok().and_then(|registry| {
        registry
            .current
            .as_ref()
            .map(|workspace| workspace.root_path.clone())
    });
    let mut slot = match state.workspace_watcher.lock() {
        Ok(slot) => slot,
        Err(_) => return,
    };
    if let Some(existing) = slot.as_ref() {
        let desired = root.as_deref().and_then(|path| fs::canonicalize(path).ok());
        if desired.as_deref() == Some(existing.root.as_path()) {
            return;
        }
    }
    *slot = None;
    let Some(root) = root else {
        return;
    };
    let events = state.events.clone();
    let log = state.log.clone();
    match watch_workspace(std::path::Path::new(&root), move |path, kind| {
        let _ = events.send(EventEnvelope::new(
            "workspace.file.changed",
            json!({
                "operation": "external",
                "kind": kind,
                "path": path,
                "lastModifiedAt": null,
            }),
        ));
    }) {
        Ok(watcher) => *slot = Some(watcher),
        Err(error) => log.log(
            LogLevel::Warn,
            "workspace",
            &format!("workspace watcher unavailable: {error}"),
        ),
    }
}

async fn register_workspace_request(
    state: &ServerState,
    request: WorkspacePathRequest,
    activate: bool,
) -> Result<WorkspaceMeta, ServerError> {
    let meta = open_workspace(
        std::path::Path::new(&request.workspace_path),
        request.create,
        now_ms(),
    )
    .map_err(workspace_error)?;
    let mut registry = state
        .workspace_registry
        .lock()
        .map_err(|_| internal("workspace registry lock poisoned"))?;
    let meta = register_workspace(&mut registry, meta, activate, now_ms());
    save_workspace_registry(&state.data_dir, &registry).map_err(internal)?;
    drop(registry);
    sync_workspace_watcher(state);
    if activate {
        state.emit(EventEnvelope::new("workspace.opened", json!(meta)));
    }
    Ok(meta)
}

async fn get_workspace_current(
    State(state): State<ServerState>,
) -> Result<Json<Option<WorkspaceMeta>>, ServerError> {
    let current = state
        .workspace_registry
        .lock()
        .map_err(|_| internal("workspace registry lock poisoned"))?
        .current
        .clone();
    Ok(Json(current))
}

async fn list_workspaces(
    State(state): State<ServerState>,
) -> Result<Json<Vec<WorkspaceMeta>>, ServerError> {
    let workspaces = state
        .workspace_registry
        .lock()
        .map_err(|_| internal("workspace registry lock poisoned"))?
        .workspaces
        .clone();
    Ok(Json(workspaces))
}

async fn open_workspace_path(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<WorkspaceMeta>, ServerError> {
    let request: WorkspacePathRequest = parse_body(body)?;
    Ok(Json(
        register_workspace_request(&state, request, true).await?,
    ))
}

async fn add_workspace_path(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<WorkspaceMeta>, ServerError> {
    let request: WorkspacePathRequest = parse_body(body)?;
    Ok(Json(
        register_workspace_request(&state, request, false).await?,
    ))
}

async fn clear_workspace_current(
    State(state): State<ServerState>,
) -> Result<Json<bool>, ServerError> {
    let mut registry = state
        .workspace_registry
        .lock()
        .map_err(|_| internal("workspace registry lock poisoned"))?;
    registry.current = None;
    save_workspace_registry(&state.data_dir, &registry).map_err(internal)?;
    drop(registry);
    sync_workspace_watcher(&state);
    Ok(Json(true))
}

async fn remove_workspace_request(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<WorkspaceRemovedResponse>, ServerError> {
    let request: WorkspaceIdRequest = parse_body(body)?;
    let mut registry = state
        .workspace_registry
        .lock()
        .map_err(|_| internal("workspace registry lock poisoned"))?;
    let removed = adlo_adapters::workspace::remove_workspace(&mut registry, &request.id);
    if removed {
        save_workspace_registry(&state.data_dir, &registry).map_err(internal)?;
    }
    let response = WorkspaceRemovedResponse {
        removed,
        current: registry.current.clone(),
        workspaces: registry.workspaces.clone(),
    };
    drop(registry);
    if removed {
        sync_workspace_watcher(&state);
    }
    Ok(Json(response))
}

async fn workspace_tree(
    State(state): State<ServerState>,
    Query(query): Query<WorkspaceTreeQuery>,
) -> Result<Json<WorkspaceTreeResponse>, ServerError> {
    let root = match query.workspace_path {
        Some(path) => path,
        None => state
            .workspace_registry
            .lock()
            .map_err(|_| internal("workspace registry lock poisoned"))?
            .current
            .as_ref()
            .map(|workspace| workspace.root_path.clone())
            .ok_or_else(|| ServerError::new(ErrorCode::NotFound, "no active workspace"))?,
    };
    let relative_path = query.relative_path.unwrap_or_default();
    let scan_root = root.clone();
    let scan_relative = relative_path.clone();
    let children = tokio::task::spawn_blocking(move || {
        list_tree_children(std::path::Path::new(&scan_root), &scan_relative)
    })
    .await
    .map_err(|error| internal(format!("workspace tree task: {error}")))?
    .map_err(workspace_error)?;
    Ok(Json(WorkspaceTreeResponse {
        root,
        relative_path,
        children,
    }))
}

fn workspace_file_error(error: String) -> ServerError {
    if error.starts_with("conflict:") || error.starts_with("exists:") {
        ServerError::new(ErrorCode::Conflict, error)
    } else if error.starts_with("not found:") {
        ServerError::new(ErrorCode::NotFound, error)
    } else if error.starts_with("invalid:")
        || error.contains("must stay")
        || error.contains("escapes")
    {
        ServerError::new(ErrorCode::InvalidRequest, error)
    } else {
        internal(error)
    }
}

fn workspace_root_path(
    state: &ServerState,
    explicit: Option<String>,
) -> Result<String, ServerError> {
    if let Some(path) = explicit {
        return Ok(path);
    }
    state
        .workspace_registry
        .lock()
        .map_err(|_| internal("workspace registry lock poisoned"))?
        .current
        .as_ref()
        .map(|workspace| workspace.root_path.clone())
        .ok_or_else(|| ServerError::new(ErrorCode::NotFound, "no active workspace"))
}

fn emit_workspace_file_changed(
    state: &ServerState,
    operation: &str,
    path: &str,
    last_modified_at: Option<i64>,
) {
    state.emit(EventEnvelope::new(
        "workspace.file.changed",
        json!({
            "operation": operation,
            "path": path,
            "lastModifiedAt": last_modified_at,
        }),
    ));
}

async fn workspace_read_file(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<WorkspaceFileDocument>, ServerError> {
    let request: WorkspaceEntryRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path.clone())?;
    Ok(Json(
        read_text_file(std::path::Path::new(&root), &request.relative_path)
            .map_err(workspace_file_error)?,
    ))
}

async fn workspace_media(
    State(state): State<ServerState>,
    Query(query): Query<WorkspaceMediaQuery>,
) -> Result<Response, ServerError> {
    let root = workspace_root_path(&state, query.workspace_path)?;
    let (bytes, mime) = read_media_file(std::path::Path::new(&root), &query.relative_path)
        .map_err(workspace_file_error)?;
    Ok(([(header::CONTENT_TYPE, mime)], bytes).into_response())
}

async fn workspace_update_file(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<WorkspaceFileDocument>, ServerError> {
    let request: WorkspaceUpdateFileRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path)?;
    let document = update_text_file(
        std::path::Path::new(&root),
        &request.relative_path,
        &request.content,
        request.expected_modified_at,
    )
    .map_err(workspace_file_error)?;
    emit_workspace_file_changed(
        &state,
        "updated",
        &document.path,
        Some(document.last_modified_at),
    );
    Ok(Json(document))
}

async fn workspace_create_file(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<WorkspaceFileDocument>, ServerError> {
    let request: WorkspaceCreateFileRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path)?;
    let document = create_file(
        std::path::Path::new(&root),
        &request.relative_path,
        &request.content.unwrap_or_default(),
    )
    .map_err(workspace_file_error)?;
    emit_workspace_file_changed(
        &state,
        "created",
        &document.path,
        Some(document.last_modified_at),
    );
    Ok(Json(document))
}

async fn workspace_create_folder(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: WorkspaceEntryRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path)?;
    create_folder(std::path::Path::new(&root), &request.relative_path)
        .map_err(workspace_file_error)?;
    emit_workspace_file_changed(&state, "created", &request.relative_path, None);
    Ok(Json(true))
}

async fn workspace_rename(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<String>, ServerError> {
    let request: WorkspaceRenameRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path)?;
    let path = rename_entry(
        std::path::Path::new(&root),
        &request.relative_path,
        &request.new_name,
    )
    .map_err(workspace_file_error)?;
    emit_workspace_file_changed(&state, "renamed", &path, None);
    Ok(Json(path))
}

async fn workspace_delete(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: WorkspaceEntryRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path)?;
    let removed = delete_entry(std::path::Path::new(&root), &request.relative_path)
        .map_err(workspace_file_error)?;
    if removed {
        emit_workspace_file_changed(&state, "deleted", &request.relative_path, None);
    }
    Ok(Json(removed))
}

async fn workspace_duplicate(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: WorkspacePathPairRequest = parse_body(body)?;
    let source_root = workspace_root_path(&state, request.workspace_path.clone())?;
    let target_root = match request.target_workspace_path.clone() {
        Some(path) => path,
        None => source_root.clone(),
    };
    let ok = duplicate_entry_to(
        std::path::Path::new(&source_root),
        &request.relative_path,
        std::path::Path::new(&target_root),
        &request.new_path,
    )
    .map_err(workspace_file_error)?;
    emit_workspace_file_changed(&state, "copied", &request.new_path, None);
    Ok(Json(ok))
}

async fn workspace_move(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: WorkspacePathPairRequest = parse_body(body)?;
    let source_root = workspace_root_path(&state, request.workspace_path.clone())?;
    let target_root = match request.target_workspace_path.clone() {
        Some(path) => path,
        None => source_root.clone(),
    };
    let ok = move_entry_to(
        std::path::Path::new(&source_root),
        &request.relative_path,
        std::path::Path::new(&target_root),
        &request.new_path,
    )
    .map_err(workspace_file_error)?;
    emit_workspace_file_changed(&state, "moved", &request.new_path, None);
    Ok(Json(ok))
}

fn workspace_git_error(error: String) -> ServerError {
    if error.starts_with("git unavailable:") {
        ServerError::new(ErrorCode::Unavailable, error)
    } else if error.starts_with("not found:") {
        ServerError::new(ErrorCode::NotFound, error)
    } else if error.starts_with("invalid:")
        || error.contains("not a directory")
        || error.contains("not a Git repository")
        || error.contains("unavailable")
        || error.contains("escapes")
    {
        ServerError::new(ErrorCode::InvalidRequest, error)
    } else {
        ServerError::new(ErrorCode::Internal, error)
    }
}

/// POST `/api/v1/workspace/git/status` — real Git status for the current or an
/// explicitly selected workspace. Non-repositories return `isRepo = false`.
async fn workspace_git_status(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let request: WorkspaceGitRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path)?;
    let status_root = root.clone();
    let snapshot =
        tokio::task::spawn_blocking(move || capture_git_status(std::path::Path::new(&status_root)))
            .await
            .map_err(|error| internal(format!("git status task: {error}")))?
            .map_err(workspace_git_error)?;
    Ok(Json(snapshot))
}

/// POST `/api/v1/workspace/git/init` — initialize only a local `.git` folder
/// for an explicitly supplied workspace path. No network, no commits.
async fn workspace_git_init(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let request: WorkspaceGitInitRequest = parse_body(body)?;
    let path = request.workspace_path.trim().to_string();
    if path.is_empty() {
        return Err(ServerError::new(
            ErrorCode::InvalidRequest,
            "workspacePath is required for git init",
        ));
    }
    let root = workspace_root_path(&state, Some(path))?;
    let init_root = root.clone();
    let snapshot =
        tokio::task::spawn_blocking(move || init_git_repository(std::path::Path::new(&init_root)))
            .await
            .map_err(|error| internal(format!("git init task: {error}")))?
            .map_err(workspace_git_error)?;
    Ok(Json(snapshot))
}

fn workspace_change_preview_error(error: String) -> ServerError {
    if error.starts_with("not found:") {
        ServerError::new(ErrorCode::NotFound, error)
    } else if error.starts_with("invalid:")
        || error.contains("not a Git repository")
        || error.contains("escapes")
    {
        ServerError::new(ErrorCode::InvalidRequest, error)
    } else {
        ServerError::new(ErrorCode::Internal, error)
    }
}

/// POST `/api/v1/workspace/change-preview` — HEAD base and current workspace
/// text for one changed file. The route is read-only and validates the path.
async fn workspace_change_preview(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<WorkspaceChangePreview>, ServerError> {
    let request: WorkspaceEntryRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path)?;
    let relative_path = request.relative_path;
    let preview_root = root.clone();
    let preview = tokio::task::spawn_blocking(move || {
        read_change_preview(std::path::Path::new(&preview_root), &relative_path)
    })
    .await
    .map_err(|error| internal(format!("change preview task: {error}")))?
    .map_err(workspace_change_preview_error)?;
    Ok(Json(preview))
}

async fn run_git_file_operation(
    state: &ServerState,
    request: WorkspaceGitFileRequest,
    operation: fn(&std::path::Path, &str) -> Result<GitSnapshot, String>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let root = workspace_root_path(state, request.workspace_path)?;
    let relative_path = request.relative_path;
    let snapshot =
        tokio::task::spawn_blocking(move || operation(std::path::Path::new(&root), &relative_path))
            .await
            .map_err(|error| internal(format!("git file task: {error}")))?
            .map_err(workspace_git_error)?;
    Ok(Json(snapshot))
}

async fn run_git_repo_operation(
    state: &ServerState,
    workspace_path: String,
    operation: fn(&std::path::Path) -> Result<GitSnapshot, String>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let workspace_path = workspace_path.trim().to_string();
    if workspace_path.is_empty() {
        return Err(ServerError::new(
            ErrorCode::InvalidRequest,
            "workspacePath is required for this git operation",
        ));
    }
    let root = workspace_root_path(state, Some(workspace_path))?;
    let snapshot = tokio::task::spawn_blocking(move || operation(std::path::Path::new(&root)))
        .await
        .map_err(|error| internal(format!("git repository task: {error}")))?
        .map_err(workspace_git_error)?;
    Ok(Json(snapshot))
}

async fn workspace_git_stage_file(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let request: WorkspaceGitFileRequest = parse_body(body)?;
    run_git_file_operation(&state, request, stage_git_file).await
}

async fn workspace_git_unstage_file(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let request: WorkspaceGitFileRequest = parse_body(body)?;
    run_git_file_operation(&state, request, unstage_git_file).await
}

async fn workspace_git_discard_file(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let request: WorkspaceGitFileRequest = parse_body(body)?;
    run_git_file_operation(&state, request, discard_git_file).await
}

async fn workspace_git_stage_all(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let request: WorkspaceGitRepoRequest = parse_body(body)?;
    run_git_repo_operation(&state, request.workspace_path, stage_git_all).await
}

async fn workspace_git_unstage_all(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let request: WorkspaceGitRepoRequest = parse_body(body)?;
    run_git_repo_operation(&state, request.workspace_path, unstage_git_all).await
}

async fn workspace_git_discard_all(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let request: WorkspaceGitRepoRequest = parse_body(body)?;
    run_git_repo_operation(&state, request.workspace_path, discard_git_all).await
}

async fn workspace_git_commit(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<GitSnapshot>, ServerError> {
    let request: WorkspaceGitCommitRequest = parse_body(body)?;
    let workspace_path = request.workspace_path.trim().to_string();
    if workspace_path.is_empty() {
        return Err(ServerError::new(
            ErrorCode::InvalidRequest,
            "workspacePath is required for git commit",
        ));
    }
    if request.message.trim().is_empty() {
        return Err(ServerError::new(
            ErrorCode::InvalidRequest,
            "commit message is empty",
        ));
    }
    let root = workspace_root_path(&state, Some(workspace_path))?;
    let message = request.message;
    let stage_all = request.stage_all;
    let snapshot = tokio::task::spawn_blocking(move || {
        commit_git_changes(std::path::Path::new(&root), &message, stage_all)
    })
    .await
    .map_err(|error| internal(format!("git commit task: {error}")))?
    .map_err(workspace_git_error)?;
    Ok(Json(snapshot))
}

fn pty_error(error: String) -> ServerError {
    if error.starts_with("not found:") {
        ServerError::new(ErrorCode::NotFound, error)
    } else if error.starts_with("unsupported shell")
        || error.starts_with("shell profile")
        || error.starts_with("invalid")
    {
        ServerError::new(ErrorCode::InvalidRequest, error)
    } else {
        ServerError::new(ErrorCode::Internal, error)
    }
}

async fn pty_create(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<TerminalSessionInfo>, ServerError> {
    let request: TerminalCreateRequest = parse_body(body)?;
    let info = state
        .pty_manager
        .lock()
        .await
        .create(&request)
        .await
        .map_err(pty_error)?;
    Ok(Json(info))
}

async fn pty_input(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: TerminalInputRequest = parse_body(body)?;
    let ok = state
        .pty_manager
        .lock()
        .await
        .input(&request.session_id, &request.data)
        .map_err(pty_error)?;
    Ok(Json(ok))
}

async fn pty_resize(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: TerminalResizeRequest = parse_body(body)?;
    let ok = state
        .pty_manager
        .lock()
        .await
        .resize(&request.session_id, request.cols, request.rows)
        .map_err(pty_error)?;
    Ok(Json(ok))
}

async fn pty_kill(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: TerminalSessionRequest = parse_body(body)?;
    let ok = state
        .pty_manager
        .lock()
        .await
        .kill(&request.session_id)
        .map_err(pty_error)?;
    Ok(Json(ok))
}

async fn pty_list(
    State(state): State<ServerState>,
) -> Result<Json<Vec<TerminalSessionInfo>>, ServerError> {
    let list = state.pty_manager.lock().await.list();
    Ok(Json(list))
}

async fn pty_profiles() -> Json<Vec<String>> {
    Json(
        tokio::task::spawn_blocking(adlo_adapters::pty::available_shell_profiles)
            .await
            .unwrap_or_default(),
    )
}

async fn pty_wsl_detect() -> Result<Json<WslDetectionResult>, ServerError> {
    match tokio::task::spawn_blocking(adlo_adapters::wsl::detect_wsl).await {
        Ok(Ok(result)) => Ok(Json(result)),
        Ok(Err(message)) => Err(ServerError::new(
            ErrorCode::Internal,
            format!("wsl detection failed: {message}"),
        )),
        Err(error) => Err(ServerError::new(
            ErrorCode::Internal,
            format!("wsl detection failed: {error}"),
        )),
    }
}

async fn pty_snapshot(
    State(state): State<ServerState>,
    Query(query): Query<TerminalSnapshotQuery>,
) -> Result<Json<TerminalSnapshot>, ServerError> {
    let snapshot = state
        .pty_manager
        .lock()
        .await
        .snapshot(&query.session_id)
        .map_err(pty_error)?;
    Ok(Json(snapshot))
}

async fn pty_key(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: TerminalKeyRequest = parse_body(body)?;
    let ok = state
        .pty_manager
        .lock()
        .await
        .key(&request)
        .map_err(pty_error)?;
    Ok(Json(ok))
}

async fn pty_paste(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: TerminalPasteRequest = parse_body(body)?;
    let ok = state
        .pty_manager
        .lock()
        .await
        .paste(&request)
        .map_err(pty_error)?;
    Ok(Json(ok))
}

async fn pty_mouse(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: TerminalMouseRequest = parse_body(body)?;
    let ok = state
        .pty_manager
        .lock()
        .await
        .mouse(&request)
        .map_err(pty_error)?;
    Ok(Json(ok))
}

async fn pty_focus(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: TerminalFocusRequest = parse_body(body)?;
    let ok = state
        .pty_manager
        .lock()
        .await
        .focus(&request)
        .map_err(pty_error)?;
    Ok(Json(ok))
}

async fn pty_graphics(
    State(state): State<ServerState>,
    Query(query): Query<TerminalSnapshotQuery>,
) -> Result<Json<TerminalGraphicsResponse>, ServerError> {
    let response = state
        .pty_manager
        .lock()
        .await
        .graphics(&query.session_id)
        .map_err(pty_error)?;
    Ok(Json(response))
}

async fn pty_events(
    State(state): State<ServerState>,
    Query(query): Query<TerminalEventsQuery>,
) -> Result<Json<TerminalEventsResponse>, ServerError> {
    let response = state
        .pty_manager
        .lock()
        .await
        .events(&query.session_id, query.since)
        .map_err(pty_error)?;
    Ok(Json(response))
}

async fn workspace_search_file_names(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<WorkspaceFileNameSearchResponse>, ServerError> {
    let request: WorkspaceFileSearchRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path)?;
    Ok(Json(
        search_file_names(
            std::path::Path::new(&root),
            &request.query,
            request.match_case,
            request.offset,
            request.limit,
            &request.excluded_paths,
        )
        .map_err(workspace_file_error)?,
    ))
}

async fn workspace_search_in_files(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<WorkspaceSearchResponse>, ServerError> {
    let request: WorkspaceFileSearchRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path.clone())?;
    Ok(Json(
        search_in_files(std::path::Path::new(&root), &request).map_err(workspace_file_error)?,
    ))
}

async fn workspace_outline(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Vec<WorkspaceOutlineItem>>, ServerError> {
    let request: WorkspaceEntryRequest = parse_body(body)?;
    let root = workspace_root_path(&state, request.workspace_path)?;
    Ok(Json(
        outline_file(std::path::Path::new(&root), &request.relative_path)
            .map_err(workspace_file_error)?,
    ))
}

fn browser_error(error: AdapterBrowserError) -> ServerError {
    let code = match error.kind {
        BrowserErrorKind::InvalidRequest => ErrorCode::InvalidRequest,
        BrowserErrorKind::NotFound => ErrorCode::NotFound,
        BrowserErrorKind::Unavailable => ErrorCode::Unavailable,
        BrowserErrorKind::Internal => ErrorCode::Internal,
    };
    ServerError::new(code, error.message)
}

fn ensure_browser(state: &ServerState) -> BrowserState {
    state.browser.ensure_started(|| {
        let preferences = state
            .preferences
            .lock()
            .map_err(|_| "preferences lock poisoned".to_string())?
            .clone();
        let custom_paths = state
            .env_config
            .lock()
            .map_err(|_| "environment config lock poisoned".to_string())?
            .custom_paths
            .clone();
        adlo_adapters::browser::resolve_browser_launch(
            &state.data_dir,
            &preferences,
            &custom_paths,
            &state.env_ctx,
        )
    })
}

async fn browser_state(State(state): State<ServerState>) -> Json<BrowserState> {
    Json(ensure_browser(&state))
}

async fn browser_create_tab(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserCreateTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.create_tab(&request).map_err(browser_error)?,
    ))
}

async fn browser_navigate(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserNavigateRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state
            .browser
            .navigate(&request.tab_id, &request.url)
            .map_err(browser_error)?,
    ))
}

async fn browser_back(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.back(&request.tab_id).map_err(browser_error)?,
    ))
}

async fn browser_forward(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state
            .browser
            .forward(&request.tab_id)
            .map_err(browser_error)?,
    ))
}

async fn browser_reload(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state
            .browser
            .reload(&request.tab_id)
            .map_err(browser_error)?,
    ))
}

async fn browser_stop(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.stop(&request.tab_id).map_err(browser_error)?,
    ))
}

async fn browser_focus(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserFocusInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.focus_input(&request).map_err(browser_error)?,
    ))
}

async fn browser_pointer(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserPointerInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.pointer(&request).map_err(browser_error)?,
    ))
}

async fn browser_wheel(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserWheelInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(state.browser.wheel(&request).map_err(browser_error)?))
}

async fn browser_key(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserKeyInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(state.browser.key(&request).map_err(browser_error)?))
}

async fn browser_ime(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserImeInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(state.browser.ime(&request).map_err(browser_error)?))
}

async fn browser_close(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state
            .browser
            .close(&request.tab_id)
            .map_err(browser_error)?,
    ))
}

async fn browser_resize(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserResizeRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(state.browser.resize(&request).map_err(browser_error)?))
}

async fn browser_frame(
    State(state): State<ServerState>,
    Query(query): Query<BrowserFrameQuery>,
) -> Response {
    ensure_browser(&state);
    match state.browser.frame(&query.tab_id, query.frame_id) {
        Some(frame) => (
            [
                (header::CONTENT_TYPE, "application/octet-stream"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            frame.rgba.as_ref().clone(),
        )
            .into_response(),
        None => StatusCode::NO_CONTENT.into_response(),
    }
}

async fn browser_downloads(State(state): State<ServerState>) -> Json<Vec<BrowserDownloadRecord>> {
    Json(state.browser.downloads())
}

async fn browser_download_settings(
    State(state): State<ServerState>,
) -> Json<BrowserDownloadSettings> {
    Json(state.browser.download_settings())
}

async fn browser_download_update_settings(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserDownloadSettings>, ServerError> {
    let request: BrowserDownloadSettingsRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .update_download_settings(&request)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_clear_history(
    State(state): State<ServerState>,
) -> Result<Json<usize>, ServerError> {
    Ok(Json(
        state
            .browser
            .clear_download_history()
            .map_err(browser_error)?,
    ))
}

async fn browser_download_remove(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .remove_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_delete_file(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .delete_download_file(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_open(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .open_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_show(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .reveal_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_open_folder(
    State(state): State<ServerState>,
) -> Result<Json<bool>, ServerError> {
    Ok(Json(
        state
            .browser
            .open_download_folder()
            .map_err(browser_error)?,
    ))
}

async fn browser_download_pause(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserDownloadRecord>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .pause_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_resume(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserDownloadRecord>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .resume_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_cancel(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserDownloadRecord>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .cancel_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_redownload(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserDownloadRecord>, ServerError> {
    let request: BrowserDownloadRedownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .redownload_download(&request.id, request.tab_id.as_deref())
            .map_err(browser_error)?,
    ))
}

fn browser_data_error(error: BrowserDataError) -> ServerError {
    let code = match error.kind {
        BrowserDataErrorKind::InvalidRequest => ErrorCode::InvalidRequest,
        BrowserDataErrorKind::NotFound => ErrorCode::NotFound,
        BrowserDataErrorKind::Conflict => ErrorCode::Conflict,
        BrowserDataErrorKind::Internal => ErrorCode::Internal,
    };
    ServerError::new(code, error.message)
}

fn with_browser_data<T>(
    state: &ServerState,
    action: impl FnOnce(&mut BrowserDataStore) -> Result<T, BrowserDataError>,
) -> Result<Json<T>, ServerError> {
    let mut guard = state
        .browser_data
        .lock()
        .map_err(|_| internal("browser data lock poisoned"))?;
    let value = action(&mut guard).map_err(browser_data_error)?;
    Ok(Json(value))
}

async fn browser_bookmarks_get(
    State(state): State<ServerState>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    with_browser_data(&state, |data| Ok(data.bookmarks_snapshot()))
}

async fn browser_bookmarks_add(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserAddBookmarkRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.add_bookmark(request, now_ms()))
}

async fn browser_bookmarks_toggle(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserToggleBookmarkRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.toggle_bookmark(request, now_ms()))
}

async fn browser_bookmarks_update(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserUpdateBookmarkRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.update_bookmark(request, now_ms()))
}

async fn browser_bookmarks_remove(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserRemoveBookmarkRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.remove_bookmark(request))
}

async fn browser_bookmarks_remove_url(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserRemoveBookmarkUrlRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.remove_bookmarks_for_url(request))
}

async fn browser_bookmarks_delete_all(
    State(state): State<ServerState>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    with_browser_data(&state, |data| data.delete_all_bookmarks())
}

async fn browser_bookmarks_import(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksImportResponse>, ServerError> {
    let request: BrowserBookmarksImportRequest = parse_body(body)?;
    with_browser_data(&state, |data| {
        data.import_bookmarks(&request.html, now_ms())
    })
}

async fn browser_bookmarks_export(
    State(state): State<ServerState>,
) -> Result<Json<BrowserBookmarksExportResponse>, ServerError> {
    with_browser_data(&state, |data| Ok(data.export_bookmarks()))
}

async fn browser_folder_create(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserCreateFolderRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.create_folder(request, now_ms()))
}

async fn browser_folder_update(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserUpdateFolderRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.update_folder(request))
}

async fn browser_folder_delete(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserDeleteFolderRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.delete_folder(request))
}

async fn browser_history_get(
    State(state): State<ServerState>,
    Query(query): Query<BrowserHistoryQuery>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    with_browser_data(&state, |data| {
        Ok(data.history_response(query.query.as_deref()))
    })
}

async fn browser_history_record(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    let request: BrowserHistoryRecordRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.record_history(request, now_ms()))
}

async fn browser_history_title(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    let request: BrowserHistoryTitleRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.update_history_title(request))
}

async fn browser_history_url(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    let request: BrowserHistoryUrlRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.update_history_url(request))
}

async fn browser_history_delete(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    let request: BrowserHistoryDeleteRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.delete_history(request))
}

async fn browser_history_clear(
    State(state): State<ServerState>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    with_browser_data(&state, |data| data.clear_history())
}

async fn browser_search_engines_get(
    State(state): State<ServerState>,
) -> Result<Json<BrowserSearchEnginesSnapshot>, ServerError> {
    with_browser_data(&state, |data| Ok(data.search_engines_snapshot()))
}

async fn browser_search_engines_select(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserSearchEnginesSnapshot>, ServerError> {
    let request: BrowserSearchEngineSelectRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.select_search_engine(&request.id))
}

async fn browser_search_engines_save(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserSearchEnginesSnapshot>, ServerError> {
    let request: BrowserSearchEngineSaveRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.save_search_engine(request))
}

async fn browser_search_engines_delete(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserSearchEnginesSnapshot>, ServerError> {
    let request: BrowserSearchEngineDeleteRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.delete_search_engine(request))
}

#[derive(Debug, serde::Deserialize)]
struct RawPortQuery {
    port: Option<String>,
}

fn invalid_request(message: impl Into<String>) -> ServerError {
    ServerError::new(ErrorCode::InvalidRequest, message)
}

fn map_port_details(details: PortDetails) -> BrowserPortDetails {
    BrowserPortDetails {
        port: details.port,
        is_open: details.is_open,
        protocol: details.protocol,
        local_address: details.local_address,
        processes: details
            .processes
            .into_iter()
            .map(|process| BrowserPortProcess {
                pid: process.pid,
                name: process.name,
                command: process.command,
            })
            .collect(),
        process_error: details.process_error,
    }
}

fn parse_scan_ports(raw: Option<&str>) -> Result<Vec<u16>, ServerError> {
    let Some(raw) = raw else {
        return Ok(default_browser_configured_ports());
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(invalid_request("port list is empty"));
    }
    let mut ports = Vec::new();
    for token in trimmed.split(',') {
        let token = token.trim();
        let port: u16 = token
            .parse()
            .map_err(|_| invalid_request(format!("invalid port number: {token}")))?;
        ports.push(port);
    }
    validate_scan_ports(&ports).map_err(invalid_request)?;
    Ok(ports)
}

fn parse_port_param(raw: Option<&str>) -> Result<u16, ServerError> {
    let raw = raw
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| invalid_request("port is required"))?;
    let port: u32 = raw
        .parse()
        .map_err(|_| invalid_request(format!("invalid port number: {raw}")))?;
    if !(1..=65535).contains(&port) {
        return Err(invalid_request(format!("invalid port number: {raw}")));
    }
    Ok(port as u16)
}

/// `GET /api/v1/browser/ports/scan?ports=3000,8080` — probes real localhost
/// TCP ports and reports health, endpoint and listener process details.
async fn browser_ports_scan(
    Query(query): Query<BrowserPortScanQuery>,
) -> Result<Json<BrowserPortScanResponse>, ServerError> {
    let ports = parse_scan_ports(query.ports.as_deref())?;
    let scanned = scan_ports(&ports).await.map_err(invalid_request)?;
    let mut entries = Vec::with_capacity(scanned.len());
    for item in scanned {
        let details = if item.is_open {
            Some(get_port_details(item.port).await)
        } else {
            None
        };
        let entry = match details {
            Some(details) => {
                let details = map_port_details(details);
                BrowserPortScanEntry {
                    port: item.port,
                    is_open: details.is_open,
                    healthy: details.is_open,
                    response_time_ms: item.response_time_ms,
                    host: "localhost".to_string(),
                    protocol: details.protocol,
                    local_address: details.local_address,
                    processes: details.processes,
                    process_error: details.process_error,
                }
            }
            None => BrowserPortScanEntry {
                port: item.port,
                is_open: false,
                healthy: false,
                response_time_ms: item.response_time_ms,
                host: "localhost".to_string(),
                protocol: "TCP".to_string(),
                local_address: format!("127.0.0.1:{}", item.port),
                processes: Vec::new(),
                process_error: None,
            },
        };
        entries.push(entry);
    }
    Ok(Json(BrowserPortScanResponse { ports: entries }))
}

/// `GET /api/v1/browser/ports/details?port=3000` — probe one port and collect
/// listening process details through the platform command runner.
async fn browser_port_details(
    Query(query): Query<RawPortQuery>,
) -> Result<Json<BrowserPortDetails>, ServerError> {
    let port = parse_port_param(query.port.as_deref())?;
    let details = get_port_details(port).await;
    Ok(Json(map_port_details(details)))
}

async fn select_source(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<EnvStatusResponse>, ServerError> {
    let request: SelectSourceRequest = parse_body(body)?;
    require_dep(&request.dep)?;
    let Some(mode) = SourceMode::parse(request.mode.trim()) else {
        return Err(ServerError::new(
            ErrorCode::UnsupportedSource,
            format!("unsupported source mode: {}", request.mode),
        ));
    };
    if task_running(&state, &request.dep) {
        return Err(ServerError::new(
            ErrorCode::TaskConflict,
            format!("a task is running for {}", request.dep),
        ));
    }
    if mode == SourceMode::Custom {
        let custom = state
            .env_config
            .lock()
            .map_err(|_| internal("environment config lock poisoned"))?
            .custom_paths
            .get(&request.dep)
            .cloned();
        match custom {
            Some(path) if validate_custom_path(&request.dep, &path).is_ok() => {}
            Some(path) => {
                return Err(ServerError::new(
                    ErrorCode::InvalidPath,
                    format!("saved custom path for {} is invalid: {path}", request.dep),
                ));
            }
            None => {
                return Err(ServerError::new(
                    ErrorCode::InvalidPath,
                    format!(
                        "{} has no validated custom path; save one first",
                        request.dep
                    ),
                ));
            }
        }
    }
    let next = {
        let mut prefs = state
            .preferences
            .lock()
            .map_err(|_| internal("preferences lock poisoned"))?;
        let previous = prefs.clone();
        prefs.env_sources.insert(request.dep.clone(), mode);
        if let Err(error) = save_preferences(&state.data_dir, &prefs) {
            *prefs = previous;
            return Err(internal(error));
        }
        prefs.clone()
    };
    state.broadcast_preferences(&next);
    state.broadcast_status();
    Ok(Json(state.snapshot()))
}

async fn set_custom_path(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<EnvStatusResponse>, ServerError> {
    let request: SetCustomPathRequest = parse_body(body)?;
    require_dep(&request.dep)?;
    if task_running(&state, &request.dep) {
        return Err(ServerError::new(
            ErrorCode::TaskConflict,
            format!("a task is running for {}", request.dep),
        ));
    }
    let path = request.path.trim().to_string();
    validate_custom_path(&request.dep, &path)
        .map_err(|error| ServerError::new(ErrorCode::InvalidPath, error))?;
    let mut config = state
        .env_config
        .lock()
        .map_err(|_| internal("environment config lock poisoned"))?;
    let previous_config = config.clone();
    config.custom_paths.insert(request.dep.clone(), path);
    if let Err(error) = save_env_config(&state.data_dir, &config) {
        *config = previous_config;
        return Err(internal(error));
    }
    drop(config);
    let next = {
        let mut prefs = state
            .preferences
            .lock()
            .map_err(|_| internal("preferences lock poisoned"))?;
        let previous = prefs.clone();
        prefs
            .env_sources
            .insert(request.dep.clone(), SourceMode::Custom);
        if let Err(error) = save_preferences(&state.data_dir, &prefs) {
            *prefs = previous;
            let _ = save_env_config(&state.data_dir, &previous_config);
            return Err(internal(error));
        }
        prefs.clone()
    };
    state.broadcast_preferences(&next);
    state.broadcast_status();
    Ok(Json(state.snapshot()))
}

async fn recheck(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<EnvStatusResponse>, ServerError> {
    let request: RecheckRequest = parse_body(body)?;
    if let Some(dep) = request.dep {
        require_dep(&dep)?;
    }
    state.broadcast_status();
    Ok(Json(state.snapshot()))
}

fn spawn_env_task(
    state: &ServerState,
    dep: String,
    action: TaskAction,
) -> Result<EnvTask, ServerError> {
    require_dep(&dep)?;
    let mut tasks = state
        .tasks
        .lock()
        .map_err(|_| internal("tasks lock poisoned"))?;
    let existing = tasks.get(&dep).cloned();
    if existing
        .as_ref()
        .is_some_and(|task| task.status == TaskStatus::Running)
    {
        return Err(ServerError::new(
            ErrorCode::TaskConflict,
            format!("a task is already running for {dep}"),
        ));
    }
    let attempt = existing
        .map(|task| task.attempt.wrapping_add(1))
        .unwrap_or(1);
    let seq = state.task_seq.fetch_add(1, Ordering::SeqCst) + 1;
    let id = format!("task-{seq}");
    let task = start_task(tasks.get(&dep), &dep, action, id.clone(), attempt)
        .map_err(|error| ServerError::new(ErrorCode::TaskConflict, error.to_string()))?;
    tasks.insert(dep.clone(), task.clone());
    drop(tasks);
    let cancel = Arc::new(AtomicBool::new(false));
    state
        .cancels
        .lock()
        .map_err(|_| internal("cancel lock poisoned"))?
        .insert(dep.clone(), Arc::clone(&cancel));
    state.emit(ServerState::progress_event(&task));

    let worker_state = state.clone();
    let worker_dep = dep.clone();
    let blocking_dep = worker_dep.clone();
    let worker_id = id;
    let ctx = state.env_ctx.clone();
    let data_dir = state.data_dir.clone();
    tokio::spawn(async move {
        let progress_state = worker_state.clone();
        let progress_dep = worker_dep.clone();
        let progress_id = worker_id.clone();
        let progress_ctx = ctx.clone();
        let progress_cancel = Arc::clone(&cancel);
        let joined = tokio::task::spawn_blocking(move || {
            let mut progress = |value: f32| {
                if progress_cancel.load(Ordering::SeqCst) && value >= 1.0 {
                    return;
                }
                update_task_progress(&progress_state, &progress_dep, &progress_id, value);
            };
            match action {
                TaskAction::Install => install_dep(
                    &blocking_dep,
                    &data_dir,
                    &progress_ctx,
                    &mut progress,
                    &cancel,
                ),
                TaskAction::Uninstall => uninstall_dep(
                    &blocking_dep,
                    &data_dir,
                    &progress_ctx,
                    &mut progress,
                    &cancel,
                ),
            }
        })
        .await;
        let result = match joined {
            Ok(result) => result,
            Err(error) => Err(format!("environment task worker failed: {error}")),
        };
        finish_task(&worker_state, &worker_dep, &worker_id, result);
    });
    Ok(task)
}

fn update_task_progress(state: &ServerState, dep: &str, id: &str, value: f32) {
    let snapshot = {
        let Ok(mut tasks) = state.tasks.lock() else {
            return;
        };
        let Some(task) = tasks.get_mut(dep) else {
            return;
        };
        if task.id != id || task.status != TaskStatus::Running {
            return;
        }
        if task_progress(task, value).is_err() {
            return;
        }
        task.clone()
    };
    state.emit(ServerState::progress_event(&snapshot));
}

fn finish_task(state: &ServerState, dep: &str, id: &str, result: Result<(), String>) {
    let snapshot = {
        let Ok(mut tasks) = state.tasks.lock() else {
            return;
        };
        let Some(task) = tasks.get_mut(dep) else {
            return;
        };
        if task.id != id || task.status != TaskStatus::Running {
            return;
        }
        match result {
            Ok(()) => {
                if task_succeed(task).is_err() {
                    return;
                }
            }
            Err(error) if error == CANCELLED => {
                if task_cancel(task).is_err() {
                    return;
                }
            }
            Err(error) => {
                if task_fail(task, error).is_err() {
                    return;
                }
            }
        }
        task.clone()
    };
    if let Ok(mut cancels) = state.cancels.lock() {
        cancels.remove(dep);
    }
    state.emit(ServerState::progress_event(&snapshot));
    state.broadcast_status();
}

async fn install(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<EnvTask>), ServerError> {
    let request: DepRequest = parse_body(body)?;
    let task = spawn_env_task(&state, request.dep, TaskAction::Install)?;
    Ok((StatusCode::ACCEPTED, Json(task)))
}

async fn uninstall(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<EnvTask>), ServerError> {
    let request: DepRequest = parse_body(body)?;
    let task = spawn_env_task(&state, request.dep, TaskAction::Uninstall)?;
    Ok((StatusCode::ACCEPTED, Json(task)))
}

async fn cancel(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<EnvTask>), ServerError> {
    let request: DepRequest = parse_body(body)?;
    require_dep(&request.dep)?;
    let flag = state
        .cancels
        .lock()
        .map_err(|_| internal("cancel lock poisoned"))?
        .get(&request.dep)
        .cloned();
    let Some(flag) = flag else {
        return Err(ServerError::new(
            ErrorCode::NotFound,
            format!("no running task for {}", request.dep),
        ));
    };
    let task = state
        .tasks
        .lock()
        .map_err(|_| internal("tasks lock poisoned"))?
        .get(&request.dep)
        .cloned();
    if !task
        .as_ref()
        .is_some_and(|task| task.status == TaskStatus::Running)
    {
        return Err(ServerError::new(
            ErrorCode::NotFound,
            format!("no running task for {}", request.dep),
        ));
    }
    flag.store(true, Ordering::SeqCst);
    Ok((StatusCode::ACCEPTED, Json(task.unwrap())))
}

async fn get_wizard(State(state): State<ServerState>) -> Result<Json<WizardState>, ServerError> {
    let wizard = state
        .wizard
        .lock()
        .map_err(|_| internal("wizard lock poisoned"))?
        .clone();
    Ok(Json(wizard))
}

async fn wizard_done(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<WizardState>, ServerError> {
    let request: WizardDoneRequest = parse_body(body)?;
    let next = match request.action {
        WizardDoneAction::Completed => WizardState {
            required: false,
            completed: true,
            dismissed: false,
        },
        WizardDoneAction::Dismissed => WizardState {
            required: false,
            completed: false,
            dismissed: true,
        },
        WizardDoneAction::Reopen => WizardState {
            required: true,
            completed: false,
            dismissed: false,
        },
    };
    let mut wizard = state
        .wizard
        .lock()
        .map_err(|_| internal("wizard lock poisoned"))?;
    let previous = wizard.clone();
    *wizard = next.clone();
    if let Err(error) = save_wizard(&state.data_dir, &next) {
        *wizard = previous;
        return Err(internal(error));
    }
    Ok(Json(next))
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<ServerState>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: ServerState) {
    let mut events = state.events.subscribe();
    let initial = EventEnvelope::new(
        "server.status",
        serde_json::to_value(ServerStatusPayload::from(&state.health())).unwrap_or(Value::Null),
    );
    if let Ok(text) = serde_json::to_string(&initial) {
        if socket.send(Message::Text(text)).await.is_err() {
            return;
        }
    }
    let mut heartbeat = tokio::time::interval(Duration::from_secs(20));
    heartbeat.tick().await;
    loop {
        tokio::select! {
            event = events.recv() => {
                match event {
                    Ok(event) => {
                        if let Ok(text) = serde_json::to_string(&event) {
                            if socket.send(Message::Text(text)).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        // Re-send the authoritative status; clients can also refetch over HTTP.
                        let status = EventEnvelope::new(
                            "server.status",
                            serde_json::to_value(ServerStatusPayload::from(&state.health())).unwrap_or(Value::Null),
                        );
                        if let Ok(text) = serde_json::to_string(&status) {
                            let _ = socket.send(Message::Text(text)).await;
                        }
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            _ = heartbeat.tick() => {
                let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                let ping = EventEnvelope::new("server.ping", json!({ "timestamp": timestamp }));
                if let Ok(text) = serde_json::to_string(&ping) {
                    if socket.send(Message::Text(text)).await.is_err() {
                        break;
                    }
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(value) = serde_json::from_str::<Value>(&text) {
                            if value.get("type").and_then(Value::as_str) == Some("ping") {
                                let request_id = value.get("requestId").and_then(Value::as_str).unwrap_or_default();
                                let reply = EventEnvelope::reply("server.pong", request_id.to_string(), json!({}));
                                if let Ok(text) = serde_json::to_string(&reply) {
                                    if socket.send(Message::Text(text)).await.is_err() {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if socket.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

async fn not_found() -> ServerError {
    ServerError::new(ErrorCode::NotFound, "route not found")
}

async fn request_log(State(state): State<ServerState>, request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let started = Instant::now();
    let response = next.run(request).await;
    let status = response.status();
    let level = if status.is_server_error() {
        LogLevel::Error
    } else {
        LogLevel::Info
    };
    state.log.log(
        level,
        "http",
        &format!(
            "{method} {path} -> {} ({} ms)",
            status.as_u16(),
            started.elapsed().as_millis()
        ),
    );
    response
}

impl IntoResponse for ServerError {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.0.code.http_status())
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (status, Json(self.0)).into_response()
    }
}

/// Build the complete router around shared state.
pub fn build_router(state: ServerState) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/app/info", get(get_app_info))
        .route("/api/v1/storage/status", get(get_storage_status))
        .route(
            "/api/v1/browser/default-status",
            get(get_default_browser_status),
        )
        .route(
            "/api/v1/browser/default-register",
            post(register_default_browser),
        )
        .route(
            "/api/v1/browser/default-open-settings",
            post(open_default_browser_settings),
        )
        .route("/api/v1/update/check", post(update::check))
        .route("/api/v1/events", get(ws_handler))
        .route(
            "/api/v1/preferences",
            get(get_preferences).patch(patch_preferences),
        )
        .route("/api/v1/ui-state", get(get_ui_state).put(put_ui_state))
        .route("/api/v1/clipboard/list", get(clipboard_list))
        .route("/api/v1/clipboard/remove", post(clipboard_remove))
        .route("/api/v1/clipboard/clear", post(clipboard_clear))
        .route("/api/v1/clipboard/write", post(clipboard_write))
        .route("/api/v1/clipboard/update", post(clipboard_update))
        .route("/api/v1/clipboard/items/:id/image", get(clipboard_image))
        .route("/api/v1/clipboard/items/:id/thumb", get(clipboard_thumb))
        .route("/api/v1/clipboard/items/:id/html", get(clipboard_html))
        .route("/api/v1/clipboard/items/:id/rtf", get(clipboard_rtf))
        .route("/api/v1/sysmon/snapshot", get(sysmon_snapshot))
        .route("/api/v1/workspace/current", get(get_workspace_current))
        .route("/api/v1/workspace/list", get(list_workspaces))
        .route("/api/v1/workspace/open", post(open_workspace_path))
        .route("/api/v1/workspace/add", post(add_workspace_path))
        .route("/api/v1/workspace/remove", post(remove_workspace_request))
        .route(
            "/api/v1/workspace/clear-current",
            post(clear_workspace_current),
        )
        .route("/api/v1/workspace/tree", get(workspace_tree))
        .route("/api/v1/workspace/media", get(workspace_media))
        .route("/api/v1/workspace/read", post(workspace_read_file))
        .route("/api/v1/workspace/update-file", post(workspace_update_file))
        .route("/api/v1/workspace/file", post(workspace_create_file))
        .route("/api/v1/workspace/folder", post(workspace_create_folder))
        .route("/api/v1/workspace/rename", post(workspace_rename))
        .route("/api/v1/workspace/delete", post(workspace_delete))
        .route("/api/v1/workspace/duplicate", post(workspace_duplicate))
        .route("/api/v1/workspace/move", post(workspace_move))
        .route("/api/v1/workspace/git/status", post(workspace_git_status))
        .route("/api/v1/workspace/git/init", post(workspace_git_init))
        .route(
            "/api/v1/workspace/change-preview",
            post(workspace_change_preview),
        )
        .route(
            "/api/v1/workspace/git/stage",
            post(workspace_git_stage_file),
        )
        .route(
            "/api/v1/workspace/git/unstage",
            post(workspace_git_unstage_file),
        )
        .route(
            "/api/v1/workspace/git/discard",
            post(workspace_git_discard_file),
        )
        .route(
            "/api/v1/workspace/git/stage-all",
            post(workspace_git_stage_all),
        )
        .route(
            "/api/v1/workspace/git/unstage-all",
            post(workspace_git_unstage_all),
        )
        .route(
            "/api/v1/workspace/git/discard-all",
            post(workspace_git_discard_all),
        )
        .route("/api/v1/workspace/git/commit", post(workspace_git_commit))
        .route("/api/v1/browser/state", get(browser_state))
        .route("/api/v1/browser/tabs", post(browser_create_tab))
        .route("/api/v1/browser/navigate", post(browser_navigate))
        .route("/api/v1/browser/back", post(browser_back))
        .route("/api/v1/browser/forward", post(browser_forward))
        .route("/api/v1/browser/reload", post(browser_reload))
        .route("/api/v1/browser/stop", post(browser_stop))
        .route("/api/v1/browser/focus", post(browser_focus))
        .route("/api/v1/browser/pointer", post(browser_pointer))
        .route("/api/v1/browser/wheel", post(browser_wheel))
        .route("/api/v1/browser/key", post(browser_key))
        .route("/api/v1/browser/ime", post(browser_ime))
        .route("/api/v1/browser/close", post(browser_close))
        .route("/api/v1/browser/resize", post(browser_resize))
        .route("/api/v1/browser/frame", get(browser_frame))
        .route("/api/v1/browser/downloads", get(browser_downloads))
        .route(
            "/api/v1/browser/downloads/settings",
            get(browser_download_settings),
        )
        .route(
            "/api/v1/browser/downloads/update-settings",
            post(browser_download_update_settings),
        )
        .route(
            "/api/v1/browser/downloads/clear-history",
            post(browser_download_clear_history),
        )
        .route(
            "/api/v1/browser/downloads/remove",
            post(browser_download_remove),
        )
        .route(
            "/api/v1/browser/downloads/delete-file",
            post(browser_download_delete_file),
        )
        .route(
            "/api/v1/browser/downloads/open",
            post(browser_download_open),
        )
        .route(
            "/api/v1/browser/downloads/show",
            post(browser_download_show),
        )
        .route(
            "/api/v1/browser/downloads/reveal",
            post(browser_download_show),
        )
        .route(
            "/api/v1/browser/downloads/open-folder",
            post(browser_download_open_folder),
        )
        .route(
            "/api/v1/browser/downloads/pause",
            post(browser_download_pause),
        )
        .route(
            "/api/v1/browser/downloads/resume",
            post(browser_download_resume),
        )
        .route(
            "/api/v1/browser/downloads/cancel",
            post(browser_download_cancel),
        )
        .route(
            "/api/v1/browser/downloads/redownload",
            post(browser_download_redownload),
        )
        .route("/api/v1/browser/bookmarks", get(browser_bookmarks_get))
        .route("/api/v1/browser/bookmarks/add", post(browser_bookmarks_add))
        .route(
            "/api/v1/browser/bookmarks/toggle",
            post(browser_bookmarks_toggle),
        )
        .route(
            "/api/v1/browser/bookmarks/update",
            post(browser_bookmarks_update),
        )
        .route(
            "/api/v1/browser/bookmarks/remove",
            post(browser_bookmarks_remove),
        )
        .route(
            "/api/v1/browser/bookmarks/remove-url",
            post(browser_bookmarks_remove_url),
        )
        .route(
            "/api/v1/browser/bookmarks/delete-all",
            post(browser_bookmarks_delete_all),
        )
        .route(
            "/api/v1/browser/bookmarks/import",
            post(browser_bookmarks_import),
        )
        .route(
            "/api/v1/browser/bookmarks/export",
            get(browser_bookmarks_export),
        )
        .route(
            "/api/v1/browser/folders/create",
            post(browser_folder_create),
        )
        .route(
            "/api/v1/browser/folders/update",
            post(browser_folder_update),
        )
        .route(
            "/api/v1/browser/folders/delete",
            post(browser_folder_delete),
        )
        .route("/api/v1/browser/history", get(browser_history_get))
        .route(
            "/api/v1/browser/history/record",
            post(browser_history_record),
        )
        .route("/api/v1/browser/history/title", post(browser_history_title))
        .route("/api/v1/browser/history/url", post(browser_history_url))
        .route(
            "/api/v1/browser/history/delete",
            post(browser_history_delete),
        )
        .route("/api/v1/browser/history/clear", post(browser_history_clear))
        .route(
            "/api/v1/browser/search-engines",
            get(browser_search_engines_get),
        )
        .route(
            "/api/v1/browser/search-engines/select",
            post(browser_search_engines_select),
        )
        .route(
            "/api/v1/browser/search-engines/save",
            post(browser_search_engines_save),
        )
        .route(
            "/api/v1/browser/search-engines/delete",
            post(browser_search_engines_delete),
        )
        .route("/api/v1/browser/ports/scan", get(browser_ports_scan))
        .route("/api/v1/browser/ports/details", get(browser_port_details))
        .route("/api/v1/pty/create", post(pty_create))
        .route("/api/v1/pty/input", post(pty_input))
        .route("/api/v1/pty/key", post(pty_key))
        .route("/api/v1/pty/paste", post(pty_paste))
        .route("/api/v1/pty/mouse", post(pty_mouse))
        .route("/api/v1/pty/focus", post(pty_focus))
        .route("/api/v1/pty/graphics", get(pty_graphics))
        .route("/api/v1/pty/resize", post(pty_resize))
        .route("/api/v1/pty/kill", post(pty_kill))
        .route("/api/v1/pty/list", get(pty_list))
        .route("/api/v1/pty/profiles", get(pty_profiles))
        .route("/api/v1/pty/wsl-detect", post(pty_wsl_detect))
        .route("/api/v1/pty/snapshot", get(pty_snapshot))
        .route("/api/v1/pty/events", get(pty_events))
        .route(
            "/api/v1/workspace/search-file-names",
            post(workspace_search_file_names),
        )
        .route(
            "/api/v1/workspace/search-in-files",
            post(workspace_search_in_files),
        )
        .route("/api/v1/workspace/outline", post(workspace_outline))
        .route("/api/v1/env/status", get(get_env_status))
        .route("/api/v1/env/select-source", post(select_source))
        .route("/api/v1/env/set-custom-path", post(set_custom_path))
        .route("/api/v1/env/recheck", post(recheck))
        .route("/api/v1/env/install", post(install))
        .route("/api/v1/env/uninstall", post(uninstall))
        .route("/api/v1/env/cancel", post(cancel))
        .route("/api/v1/env/wizard", get(get_wizard))
        .route("/api/v1/env/wizard-done", post(wizard_done))
        .route(
            "/api/v1/source/config",
            get(source::get_config).post(source::save_config),
        )
        .route("/api/v1/source/status", get(source::status))
        .route("/api/v1/source/test", post(source::test_source))
        .route(
            "/api/v1/dsh/version-status",
            get(harness::dsh_version_status),
        )
        .route(
            "/api/v1/dsh/version-catalog",
            get(harness::dsh_version_catalog),
        )
        .route(
            "/api/v1/dsh/install-version",
            post(harness::dsh_install_version),
        )
        .route("/api/v1/dsh/update", post(harness::dsh_update))
        .route("/api/v1/dsh/revert", post(harness::dsh_revert))
        .route("/api/v1/dsh/uninstall", post(harness::dsh_uninstall))
        .route("/api/v1/dsh/reinstall", post(harness::dsh_reinstall))
        .route("/api/v1/dsh/version-task", get(harness::dsh_version_task))
        .route(
            "/api/v1/dsh/cancel-version-task",
            post(harness::dsh_cancel_version_task),
        )
        .route("/api/v1/dsh/source-status", get(harness::dsh_source_status))
        .route(
            "/api/v1/dsh/version-source",
            post(harness::dsh_save_version_source),
        )
        .route(
            "/api/v1/dsh/settings-snapshot",
            get(harness::dsh_settings_snapshot),
        )
        .route(
            "/api/v1/dsh/open",
            get(harness::dsh_open_get).post(harness::dsh_open),
        )
        .route(
            "/api/v1/dsh/restart",
            get(harness::dsh_restart_get).post(harness::dsh_restart),
        )
        .route("/api/v1/dsh/running", get(harness::dsh_running))
        .route(
            "/api/v1/opencode/version-status",
            get(harness::opencode_version_status),
        )
        .route(
            "/api/v1/opencode/version-catalog",
            get(harness::opencode_version_catalog),
        )
        .route(
            "/api/v1/opencode/install-version",
            post(harness::opencode_install_version),
        )
        .route("/api/v1/opencode/update", post(harness::opencode_update))
        .route("/api/v1/opencode/revert", post(harness::opencode_revert))
        .route(
            "/api/v1/opencode/uninstall",
            post(harness::opencode_uninstall),
        )
        .route(
            "/api/v1/opencode/reinstall",
            post(harness::opencode_reinstall),
        )
        .route(
            "/api/v1/opencode/version-task",
            get(harness::opencode_version_task),
        )
        .route(
            "/api/v1/opencode/cancel-version-task",
            post(harness::opencode_cancel_version_task),
        )
        .route(
            "/api/v1/opencode/source-status",
            get(harness::opencode_source_status),
        )
        .route(
            "/api/v1/opencode/version-source",
            post(harness::opencode_save_version_source),
        )
        .route(
            "/api/v1/opencode/settings-snapshot",
            get(harness::opencode_settings_snapshot),
        )
        .route(
            "/api/v1/opencode/isolated-session-db",
            get(harness::opencode_get_isolated_session_db)
                .post(harness::opencode_set_isolated_session_db),
        )
        .route("/api/v1/plugin/list", get(plugins::list))
        .route("/api/v1/plugin/import", post(plugins::import))
        .route("/api/v1/plugin/status", post(plugins::status))
        .route("/api/v1/plugin/grants", post(plugins::grants))
        .route("/api/v1/plugin/uninstall", post(plugins::uninstall))
        .route("/api/v1/plugin/storage/get", post(plugins::storage_get))
        .route("/api/v1/plugin/storage/set", post(plugins::storage_set))
        .route(
            "/api/v1/plugin/storage/delete",
            post(plugins::storage_delete),
        )
        .route("/api/v1/plugin/storage/clear", post(plugins::storage_clear))
        .route("/api/v1/plugin/builtin", get(plugins::builtin))
        .route("/api/v1/plugin/restore", post(plugins::restore))
        .route("/api/v1/plugin-asset", get(plugins::asset))
        .fallback(not_found)
        .layer(middleware::from_fn_with_state(state.clone(), request_log))
        .with_state(state)
}

fn normalize_preferences(mut prefs: Preferences) -> Preferences {
    for key in ENV_DEP_KEYS {
        prefs
            .env_sources
            .entry(key.to_string())
            .or_insert(SourceMode::Auto);
    }
    prefs
        .env_sources
        .retain(|key, _| DEPS.iter().any(|spec| spec.key == key));
    prefs
}

/// Run the server until Ctrl+C. Tests spawn the binary and terminate it.
pub async fn run(config: ServerConfig) -> Result<(), String> {
    ensure_dirs(&config.data_dir, &config.log_dir)?;
    let level = LogLevel::parse(&config.log_level);
    let log = Arc::new(LogSink::new(&config.log_dir, level)?);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", config.port))
        .await
        .map_err(|error| format!("bind 127.0.0.1:{}: {error}", config.port))?;
    let addr: SocketAddr = listener.local_addr().map_err(|error| error.to_string())?;
    let port = addr.port();
    let preferences =
        normalize_preferences(load_preferences(&config.data_dir).unwrap_or_else(|error| {
            log.log(
                LogLevel::Warn,
                "config",
                &format!("preferences fallback: {error}"),
            );
            default_preferences()
        }));
    let env_config = load_env_config(&config.data_dir).unwrap_or_else(|error| {
        log.log(
            LogLevel::Warn,
            "config",
            &format!("environment config fallback: {error}"),
        );
        EnvConfigFile::default()
    });
    let mut env_config = env_config;
    env_config.custom_paths.retain(|key, _| is_known_dep(key));
    let wizard = load_wizard(&config.data_dir).unwrap_or_else(|error| {
        log.log(
            LogLevel::Warn,
            "config",
            &format!("wizard state fallback: {error}"),
        );
        WizardState {
            required: true,
            completed: false,
            dismissed: false,
        }
    });
    let mut ui_state = load_ui_state(&config.data_dir).unwrap_or_else(|error| {
        log.log(
            LogLevel::Warn,
            "config",
            &format!("ui state fallback: {error}"),
        );
        UiState::default()
    });
    ui_state.browser = ui_state.browser.sanitized();
    let workspace_registry = load_workspace_registry(&config.data_dir).unwrap_or_else(|error| {
        log.log(
            LogLevel::Warn,
            "config",
            &format!("workspace registry fallback: {error}"),
        );
        WorkspaceRegistry::default()
    });
    let clipboard_root = config.data_dir.join("clipboard");
    let clipboard_store: SharedClipboardStore = match ClipboardStore::open(&clipboard_root) {
        Ok(store) => Arc::new(store),
        Err(error) => {
            log.log(
                LogLevel::Warn,
                "config",
                &format!(
                    "clipboard history fallback: {error}; original file kept until next write"
                ),
            );
            Arc::new(
                ClipboardStore::empty(&clipboard_root)
                    .map_err(|error| format!("clipboard store fallback: {error}"))?,
            )
        }
    };
    let (events, _) = broadcast::channel(256);
    let _clipboard_monitor = spawn_monitor(clipboard_store.clone(), {
        let events = events.clone();
        move |change| {
            let _ = events.send(EventEnvelope::new("clipboard.changed", json!(change)));
        }
    });
    let browser_data = Arc::new(std::sync::Mutex::new(
        BrowserDataStore::open(&config.data_dir).unwrap_or_else(|error| {
            log.log(
                LogLevel::Warn,
                "config",
                &format!("browser data fallback: {error}"),
            );
            BrowserDataStore::fallback(&config.data_dir)
        }),
    ));
    let browser = BrowserRuntime::new(BrowserRuntimeConfig::new(config.data_dir.clone()));
    {
        let events = events.clone();
        let history_store = Arc::clone(&browser_data);
        let history_seen: Arc<
            std::sync::Mutex<std::collections::HashMap<String, (String, String)>>,
        > = Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
        browser.set_event_sink(move |event| {
            if let BrowserEvent::TabUpdated(tab) = &event
                && is_history_candidate(&tab.url)
            {
                let url = strip_token_param(&tab.url);
                let title = tab.title.clone();
                let should_record = match history_seen.lock() {
                    Ok(mut seen) => {
                        let changed = match seen.get(&tab.id) {
                            Some((last_url, last_title)) => {
                                *last_url != url
                                    || (last_title != &title
                                        && !adlo_protocol::is_placeholder_title(&title, &url))
                            }
                            None => true,
                        };
                        if changed {
                            seen.insert(tab.id.clone(), (url.clone(), title.clone()));
                        }
                        changed
                    }
                    Err(_) => true,
                };
                if should_record && let Ok(mut data) = history_store.lock() {
                    let _ = data.record_history(
                        BrowserHistoryRecordRequest {
                            url: url.clone(),
                            title,
                        },
                        now_ms(),
                    );
                }
            }
            let envelope = match event {
                BrowserEvent::StateChanged(state) => EventEnvelope::new(
                    "browser.state.changed",
                    serde_json::to_value(state).unwrap_or(Value::Null),
                ),
                BrowserEvent::TabUpdated(tab) => EventEnvelope::new(
                    "browser.tab.updated",
                    serde_json::to_value(tab).unwrap_or(Value::Null),
                ),
                BrowserEvent::TabClosed { tab_id } => EventEnvelope::new(
                    "browser.tab.closed",
                    serde_json::to_value(BrowserTabClosed { tab_id }).unwrap_or(Value::Null),
                ),
                BrowserEvent::FrameUpdated(meta) => EventEnvelope::new(
                    "browser.frame.updated",
                    serde_json::to_value(meta).unwrap_or(Value::Null),
                ),
                BrowserEvent::DownloadUpdated(record) => EventEnvelope::new(
                    "browser.download.updated",
                    serde_json::to_value(record).unwrap_or(Value::Null),
                ),
                BrowserEvent::DownloadsChanged(downloads) => EventEnvelope::new(
                    "browser.downloads.changed",
                    serde_json::to_value(adlo_protocol::BrowserDownloadsChanged { downloads })
                        .unwrap_or(Value::Null),
                ),
            };
            let _ = events.send(envelope);
        });
    }
    let plugins = plugins::init(&config.data_dir, &log);
    let state = ServerState {
        data_dir: config.data_dir.clone(),
        log_dir: config.log_dir.clone(),
        port,
        preferences: Arc::new(std::sync::Mutex::new(preferences)),
        env_config: Arc::new(std::sync::Mutex::new(env_config)),
        wizard: Arc::new(std::sync::Mutex::new(wizard)),
        ui_state: Arc::new(std::sync::Mutex::new(ui_state)),
        clipboard_store,
        sysmon: Arc::new(std::sync::Mutex::new(SystemMonitor::new())),
        pty_manager: Arc::new(tokio::sync::Mutex::new(TerminalManager::new())),
        browser,
        browser_data,
        workspace_registry: Arc::new(std::sync::Mutex::new(workspace_registry)),
        workspace_watcher: Arc::new(std::sync::Mutex::new(None)),
        tasks: Arc::new(std::sync::Mutex::new(HashMap::new())),
        cancels: Arc::new(std::sync::Mutex::new(HashMap::new())),
        env_ctx: Arc::new(EnvContext::from_process()),
        plugins,
        events,
        log: Arc::clone(&log),
        task_seq: Arc::new(AtomicU64::new(0)),
        source_lock: Arc::new(tokio::sync::Mutex::new(())),
        dsh_op_lock: Arc::new(tokio::sync::Mutex::new(())),
        opencode_op_lock: Arc::new(tokio::sync::Mutex::new(())),
        dsh_task: Arc::new(harness::HarnessTaskSlot::new()),
        opencode_task: Arc::new(harness::HarnessTaskSlot::new()),
        update_sources: update::sources_from_env(),
        dsh_runtime: adlo_adapters::dsh_runtime::DshRuntime::for_server(&config.data_dir),
    };
    sync_workspace_watcher(&state);
    let router = build_router(state.clone());
    let url = format!("http://127.0.0.1:{port}");
    let marker = json!({ "port": port, "dataDir": config.data_dir.to_string_lossy(), "pid": std::process::id(), "url": url });
    if let Err(error) = fs::write(config.data_dir.join("server.json"), marker.to_string()) {
        log.log(
            LogLevel::Warn,
            "startup",
            &format!("write server.json failed: {error}"),
        );
    }
    log.log(
        LogLevel::Info,
        "startup",
        &format!(
            "adlo-server listening on {url} data_dir={} log_dir={}",
            config.data_dir.display(),
            config.log_dir.display()
        ),
    );
    println!("adlo-server listening on {url}");
    use std::io::Write as _;
    let _ = std::io::stdout().flush();
    let dsh_runtime_shutdown = state.dsh_runtime.clone();
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            dsh_runtime_shutdown.stop().await;
        })
        .await
        .map_err(|error| format!("server failed: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_prefers_cli_over_environment_and_supports_random_port() {
        let env = |key: &str| match key {
            "ADLO_SERVER_PORT" => Some("4010".into()),
            "ADLO_DATA_DIR" => Some("D:/env-data".into()),
            "ADLO_LOG_DIR" => Some("D:/env-logs".into()),
            "ADLO_LOG_LEVEL" => Some("debug".into()),
            _ => None,
        };
        let config = parse_config(["--port", "0", "--data-dir", "D:/cli-data"], env).unwrap();
        assert_eq!(config.port, 0);
        assert_eq!(config.data_dir, PathBuf::from("D:/cli-data"));
        assert_eq!(config.log_dir, PathBuf::from("D:/env-logs"));
        assert_eq!(config.log_level, "debug");

        let config = parse_config(Vec::<String>::new(), |_| None).unwrap();
        assert_eq!(config.port, 0);
        assert!(config.data_dir.ends_with("Adlo"));
    }

    #[test]
    fn config_rejects_bad_ports_and_unknown_flags() {
        assert!(parse_config(["--port", "70000"], |_| None).is_err());
        assert!(parse_config(["--port"], |_| None).is_err());
        assert!(parse_config(["--nope", "x"], |_| None).is_err());
    }

    #[test]
    fn unknown_environment_sources_are_dropped_and_missing_ones_default_to_auto() {
        let mut prefs = Preferences::default();
        prefs.env_sources.remove("cef");
        let removed = ["web", "view2"].concat();
        prefs
            .env_sources
            .insert(removed.clone(), SourceMode::System);
        let prefs = normalize_preferences(prefs);
        assert_eq!(prefs.env_sources.get("cef"), Some(&SourceMode::Auto));
        assert!(!prefs.env_sources.contains_key(&removed));
    }
}
