//! Adlo thin server: configuration, wiring, routes, WebSocket and task effects.

use std::collections::HashMap;
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use adlo_adapters::config::{
    EnvConfigFile, ensure_dirs, load_env_config, load_preferences, load_wizard, save_env_config,
    save_preferences, save_wizard,
};
use adlo_adapters::environment::{
    CANCELLED, EnvContext, install_dep, probe_all, uninstall_dep, validate_custom_path,
};
use adlo_adapters::logging::{LogLevel, LogSink};
use adlo_domain::config::{resolve_data_dir, resolve_log_dir};
use adlo_domain::environment::{DEPS, is_known_dep};
use adlo_domain::settings::{apply_patch, default_preferences};
use adlo_domain::task::{start_task, task_cancel, task_fail, task_progress, task_succeed};
use adlo_protocol::{
    APP_VERSION, ApiError, DepRequest, ENV_DEP_KEYS, EnvStatusChanged, EnvStatusResponse, EnvTask,
    ErrorCode, EventEnvelope, HealthResponse, PROTOCOL_VERSION, Preferences, PreferencesPatch,
    RecheckRequest, SelectSourceRequest, ServerStatusPayload, SetCustomPathRequest, SourceMode,
    TaskAction, TaskStatus, WizardDoneAction, WizardDoneRequest, WizardState,
};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Request, State};
use axum::http::StatusCode;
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
    pub port: u16,
    pub preferences: Arc<std::sync::Mutex<Preferences>>,
    pub env_config: Arc<std::sync::Mutex<EnvConfigFile>>,
    pub wizard: Arc<std::sync::Mutex<WizardState>>,
    pub tasks: Arc<std::sync::Mutex<HashMap<String, EnvTask>>>,
    pub cancels: Arc<std::sync::Mutex<HashMap<String, Arc<AtomicBool>>>>,
    pub env_ctx: Arc<EnvContext>,
    pub events: broadcast::Sender<EventEnvelope>,
    pub log: Arc<LogSink>,
    pub task_seq: Arc<AtomicU64>,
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

async fn patch_preferences(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Preferences>, ServerError> {
    let patch: PreferencesPatch = parse_body(body)?;
    if patch.theme_mode.is_none() && patch.language.is_none() && patch.reset != Some(true) {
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
    state.broadcast_preferences(&next);
    Ok(Json(next))
}

async fn get_env_status(State(state): State<ServerState>) -> Json<EnvStatusResponse> {
    Json(state.snapshot())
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
        .route("/api/v1/events", get(ws_handler))
        .route(
            "/api/v1/preferences",
            get(get_preferences).patch(patch_preferences),
        )
        .route("/api/v1/env/status", get(get_env_status))
        .route("/api/v1/env/select-source", post(select_source))
        .route("/api/v1/env/set-custom-path", post(set_custom_path))
        .route("/api/v1/env/recheck", post(recheck))
        .route("/api/v1/env/install", post(install))
        .route("/api/v1/env/uninstall", post(uninstall))
        .route("/api/v1/env/cancel", post(cancel))
        .route("/api/v1/env/wizard", get(get_wizard))
        .route("/api/v1/env/wizard-done", post(wizard_done))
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
    let (events, _) = broadcast::channel(256);
    let state = ServerState {
        data_dir: config.data_dir.clone(),
        port,
        preferences: Arc::new(std::sync::Mutex::new(preferences)),
        env_config: Arc::new(std::sync::Mutex::new(env_config)),
        wizard: Arc::new(std::sync::Mutex::new(wizard)),
        tasks: Arc::new(std::sync::Mutex::new(HashMap::new())),
        cancels: Arc::new(std::sync::Mutex::new(HashMap::new())),
        env_ctx: Arc::new(EnvContext::from_process()),
        events,
        log: Arc::clone(&log),
        task_seq: Arc::new(AtomicU64::new(0)),
    };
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
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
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
