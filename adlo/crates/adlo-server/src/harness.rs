//! Harness version management routes (DSH + OpenCode).
//!
//! Thin HTTP adapter over `adlo-adapters::harness_version` and
//! `adlo-adapters::download_source`. DSH runtime launching/port-conflict
//! handling is intentionally out of scope for this slice: source-status keeps
//! `running = None` and `starting = false` instead of faking a runtime.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use adlo_adapters::download_source::{self, VersionSourceMode};
use adlo_adapters::dsh_runtime::{self as dsh, DshOpenOutcome, DshRunningInfo, DshRuntimeStatus};
use adlo_adapters::harness_version::{
    self as hv, HarnessError, ProgressPhase, ProgressSnapshot, ProgressTask,
    VersionCatalog as HvVersionCatalog, VersionStatus as HvVersionStatus, spec, task_kind,
};
use adlo_protocol::{
    DshOpenRequest, DshOpenResponse, DshOpenStatus, DshPortOccupant, DshPortOccupiedInfo,
    DshRestartRequest, DshRestartResponse, DshRunningResponse, ErrorCode, HarnessEffectiveSource,
    HarnessInstallVersionRequest, HarnessResolvedSources, HarnessRunningInfo,
    HarnessSettingsSnapshot, HarnessSourceMode, HarnessSourceStatus, HarnessSystemInfo,
    HarnessTaskPhase, HarnessVersionCatalog, HarnessVersionInfo, HarnessVersionRequest,
    HarnessVersionSourceInfo, HarnessVersionSourceRequest, HarnessVersionStatus,
    HarnessVersionTask, HarnessVersionTaskResponse, OpencodeIsolatedSessionDbRequest,
    OpencodeIsolatedSessionDbState, StorageToolPath,
};
use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Query, State};
use serde::Deserialize;
use serde_json::Value;

use super::source::{config_to_dto, proxy_health_to_dto};
use super::{ServerError, ServerState, parse_body};

const OPENCODE_LINES: &[&spec::HarnessSpec] = &[&spec::OPENCODE, &spec::OPENCODE_V2];

/// Shared task/cancel state for one harness. `begin` is guarded so two
/// mutations cannot start at once; `finish` only clears the task snapshot when
/// the generation still matches (stale completions cannot wipe a newer task).
pub struct HarnessTaskSlot {
    task: ProgressTask,
    generation: AtomicU64,
    begin_guard: std::sync::Mutex<()>,
}

impl Default for HarnessTaskSlot {
    fn default() -> Self {
        Self::new()
    }
}

impl HarnessTaskSlot {
    pub fn new() -> Self {
        Self {
            task: ProgressTask::new(),
            generation: AtomicU64::new(0),
            begin_guard: std::sync::Mutex::new(()),
        }
    }

    fn begin(&self, kind: &str, version: &str) -> Result<u64, ServerError> {
        let _guard = self
            .begin_guard
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if !self.task.begin(kind, version) {
            return Err(ServerError::new(
                ErrorCode::TaskConflict,
                "another version task is running",
            ));
        }
        Ok(self.generation.fetch_add(1, Ordering::SeqCst) + 1)
    }

    fn finish(&self, generation: u64) {
        if self.generation.load(Ordering::SeqCst) == generation {
            self.task.finish();
        }
    }

    fn cancel(&self) {
        self.task.cancel();
    }

    fn snapshot(&self) -> Option<HarnessVersionTask> {
        self.task.snapshot().map(task_to_dto)
    }

    fn progress(&self) -> &ProgressTask {
        &self.task
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HarnessKind {
    Dsh,
    Opencode,
}

impl HarnessKind {
    fn key(self) -> &'static str {
        match self {
            Self::Dsh => "dsh",
            Self::Opencode => "opencode",
        }
    }

    fn root(self, state: &ServerState) -> PathBuf {
        state
            .data_dir
            .join("harnesses")
            .join(self.key())
            .join("versions")
    }

    fn slot(self, state: &ServerState) -> &HarnessTaskSlot {
        match self {
            Self::Dsh => &state.dsh_task,
            Self::Opencode => &state.opencode_task,
        }
    }

    fn op_lock(self, state: &ServerState) -> &tokio::sync::Mutex<()> {
        match self {
            Self::Dsh => &state.dsh_op_lock,
            Self::Opencode => &state.opencode_op_lock,
        }
    }
}

fn task_to_dto(snapshot: ProgressSnapshot) -> HarnessVersionTask {
    HarnessVersionTask {
        kind: snapshot.kind,
        version: snapshot.version,
        phase: match snapshot.phase {
            ProgressPhase::Preparing => HarnessTaskPhase::Preparing,
            ProgressPhase::Installing => HarnessTaskPhase::Installing,
            ProgressPhase::Removing => HarnessTaskPhase::Removing,
            ProgressPhase::Finalizing => HarnessTaskPhase::Finalizing,
        },
        percent: snapshot.percent,
        done: snapshot.done,
        total: snapshot.total,
        cancellable: snapshot.cancellable,
        error: snapshot.error,
    }
}

fn version_status_to_dto(status: HvVersionStatus) -> HarnessVersionStatus {
    HarnessVersionStatus {
        current_selected: status.current_selected,
        installed: status.installed,
        latest_available: status.latest_available,
        has_update: status.has_update,
        prerelease_available: status.prerelease_available,
        has_prerelease_update: status.has_prerelease_update,
        prerelease_unknown: status.prerelease_unknown,
    }
}

fn catalog_to_dto(catalog: HvVersionCatalog) -> HarnessVersionCatalog {
    let convert = |items: Vec<hv::VersionInfo>| {
        items
            .into_iter()
            .map(|info| HarnessVersionInfo {
                version: info.version,
                published_at: info.published_at,
            })
            .collect()
    };
    HarnessVersionCatalog {
        stable: convert(catalog.stable),
        prerelease: convert(catalog.prerelease),
        latest_stable: catalog.latest_stable,
        latest_prerelease: catalog.latest_prerelease,
    }
}

pub(super) fn harness_error(error: HarnessError) -> ServerError {
    let code = match &error {
        HarnessError::NotFound(_) => ErrorCode::NotFound,
        HarnessError::InvalidInput(_) | HarnessError::Config(_) => ErrorCode::InvalidRequest,
        HarnessError::Io(_) | HarnessError::Internal(_) => ErrorCode::Internal,
        HarnessError::Network(_) | HarnessError::Timeout(_) => ErrorCode::Unavailable,
        HarnessError::Cancelled(_) => ErrorCode::Conflict,
    };
    ServerError::new(code, error.to_string())
}

fn effective_to_dto(source: hv::EffectiveSource) -> HarnessEffectiveSource {
    match source {
        hv::EffectiveSource::Running => HarnessEffectiveSource::Running,
        hv::EffectiveSource::Host => HarnessEffectiveSource::Host,
        hv::EffectiveSource::System => HarnessEffectiveSource::System,
        hv::EffectiveSource::None => HarnessEffectiveSource::None,
    }
}

fn version_mode_to_dto(mode: VersionSourceMode) -> HarnessSourceMode {
    match mode {
        VersionSourceMode::Auto => HarnessSourceMode::Auto,
        VersionSourceMode::System => HarnessSourceMode::System,
        VersionSourceMode::Host => HarnessSourceMode::Host,
    }
}

fn version_mode_from_dto(mode: HarnessSourceMode) -> VersionSourceMode {
    match mode {
        HarnessSourceMode::Auto => VersionSourceMode::Auto,
        HarnessSourceMode::System => VersionSourceMode::System,
        HarnessSourceMode::Host => VersionSourceMode::Host,
    }
}

fn validate_version(raw: &str) -> Result<String, ServerError> {
    let version = raw.trim().to_string();
    semver::Version::parse(&version).map_err(|_| {
        ServerError::new(
            ErrorCode::InvalidRequest,
            format!("invalid version {version}"),
        )
    })?;
    Ok(version)
}

fn is_installed_for_mode(kind: HarnessKind, root: &Path, version: &str) -> bool {
    match kind {
        HarnessKind::Dsh => hv::is_host_version_installed(root, version),
        HarnessKind::Opencode => hv::is_version_installed_for(&spec::OPENCODE, root, version),
    }
}

fn host_selected_for_mode(kind: HarnessKind, root: &Path) -> Result<Option<String>, HarnessError> {
    match kind {
        HarnessKind::Dsh => hv::read_selected(root),
        HarnessKind::Opencode => hv::read_selected_for(&spec::OPENCODE, root),
    }
}

/// Old marker-based line routing for OpenCode 1.x (`opencode-ai`) vs 2.x
/// (`@opencode/cli`). Pre-releases use the `.adlo-package` marker first.
fn opencode_spec_for_version(root: &Path, version: &str) -> &'static spec::HarnessSpec {
    if let Some(spec) =
        hv::read_line_for(root, version).filter(|spec| spec.id == spec::HarnessId::OpenCode)
    {
        return spec;
    }
    match semver::Version::parse(version.trim()) {
        Ok(parsed) if parsed.major >= 2 => &spec::OPENCODE_V2,
        Ok(parsed) if !parsed.pre.is_empty() => &spec::OPENCODE,
        _ => &spec::OPENCODE,
    }
}

async fn opencode_spec_for_new_install(
    data_dir: &Path,
    root: &Path,
    version: &str,
) -> Result<&'static spec::HarnessSpec, HarnessError> {
    if let Some(spec) =
        hv::read_line_for(root, version).filter(|spec| spec.id == spec::HarnessId::OpenCode)
    {
        return Ok(spec);
    }
    match semver::Version::parse(version) {
        Ok(parsed) if parsed.major >= 2 => Ok(&spec::OPENCODE_V2),
        Ok(parsed) if parsed.major == 0 => {
            match hv::version_exists(&spec::OPENCODE_V2, data_dir, version).await {
                Ok(true) => Ok(&spec::OPENCODE_V2),
                Ok(false) => Ok(&spec::OPENCODE),
                Err(error) => Err(error),
            }
        }
        _ => Ok(&spec::OPENCODE),
    }
}

async fn source_status_for(
    state: &ServerState,
    kind: HarnessKind,
) -> Result<HarnessSourceStatus, ServerError> {
    let config = download_source::load(&state.data_dir)
        .map_err(|error| harness_error(HarnessError::from(error)))?;
    let root = kind.root(state);
    let (system, host_version, mode) = match kind {
        HarnessKind::Dsh => {
            let system = hv::detect_system_dsh().await.map(|info| HarnessSystemInfo {
                path: info.path.to_string_lossy().into_owned(),
                version: info.version,
            });
            let host = host_selected_for_mode(kind, &root)
                .ok()
                .flatten()
                .filter(|version| is_installed_for_mode(kind, &root, version));
            (system, host, config.version_source)
        }
        HarnessKind::Opencode => {
            let system = tokio::task::spawn_blocking(|| hv::detect_system_bin(&spec::OPENCODE))
                .await
                .ok()
                .flatten()
                .map(|info| HarnessSystemInfo {
                    path: info.path.to_string_lossy().into_owned(),
                    version: info.version,
                });
            let host = host_selected_for_mode(kind, &root)
                .ok()
                .flatten()
                .filter(|version| is_installed_for_mode(kind, &root, version));
            (system, host, config.opencode_version_source)
        }
    };
    let (running, starting) = match kind {
        HarnessKind::Dsh => {
            let status = state.dsh_runtime.status().await;
            (status.running.map(dsh_running_to_dto), status.starting)
        }
        HarnessKind::Opencode => (None, false),
    };
    let has_host = host_version.is_some();
    let has_system = system.is_some();
    let running_effective = running.is_some();
    let resolve = |mode: VersionSourceMode| {
        effective_to_dto(hv::resolve_effective_source(
            mode,
            running_effective,
            has_host,
            has_system,
        ))
    };
    let effective = effective_to_dto(hv::resolve_effective_source(
        mode,
        running_effective,
        has_host,
        has_system,
    ));
    let resolved_by_mode = HarnessResolvedSources {
        auto: resolve(VersionSourceMode::Auto),
        system: resolve(VersionSourceMode::System),
        host: resolve(VersionSourceMode::Host),
    };
    let proxy_effective = match kind {
        HarnessKind::Dsh => Some(proxy_health_to_dto(
            download_source::proxy_health(&config).await,
        )),
        HarnessKind::Opencode => None,
    };
    let isolated_session_db = match kind {
        HarnessKind::Opencode => Some(config.opencode_isolated_session_db),
        HarnessKind::Dsh => None,
    };
    Ok(HarnessSourceStatus {
        system,
        running,
        starting,
        version_source: HarnessVersionSourceInfo {
            mode: version_mode_to_dto(mode),
            effective,
            resolved_by_mode,
            host_version,
        },
        config: config_to_dto(&config),
        proxy_effective,
        isolated_session_db,
    })
}

async fn version_status_for(
    state: &ServerState,
    kind: HarnessKind,
    local_only: bool,
) -> Result<HarnessVersionStatus, ServerError> {
    let root = kind.root(state);
    let status = match kind {
        HarnessKind::Dsh => hv::get_version_status(&root, &state.data_dir).await,
        HarnessKind::Opencode => {
            if local_only {
                hv::local_version_status_for(&spec::OPENCODE, &root)
            } else {
                hv::get_version_status_for_lines(OPENCODE_LINES, &root, &state.data_dir).await
            }
        }
    }
    .map_err(harness_error)?;
    Ok(version_status_to_dto(status))
}

async fn catalog_for(
    state: &ServerState,
    kind: HarnessKind,
) -> Result<HarnessVersionCatalog, ServerError> {
    let catalog = match kind {
        HarnessKind::Dsh => hv::fetch_catalog(&state.data_dir).await,
        HarnessKind::Opencode => hv::fetch_catalog_for_lines(OPENCODE_LINES, &state.data_dir).await,
    }
    .map_err(harness_error)?;
    Ok(catalog_to_dto(catalog))
}

/// Resolve read-only tool paths for DSH and OpenCode from the real version
/// source state without probing proxies or running installs. Used by
/// `GET /api/v1/storage/status`.
pub(super) async fn storage_tool_paths(state: &ServerState) -> Vec<StorageToolPath> {
    let config = download_source::load(&state.data_dir).unwrap_or_default();
    let mut out = Vec::new();
    for kind in [HarnessKind::Dsh, HarnessKind::Opencode] {
        let root = kind.root(state);
        let mode = match kind {
            HarnessKind::Dsh => config.version_source,
            HarnessKind::Opencode => config.opencode_version_source,
        };
        let (system_path, system_version) = match kind {
            HarnessKind::Dsh => hv::detect_system_dsh()
                .await
                .map(|info| (Some(info.path.to_string_lossy().into_owned()), info.version))
                .unwrap_or((None, None)),
            HarnessKind::Opencode => {
                tokio::task::spawn_blocking(|| hv::detect_system_bin(&spec::OPENCODE))
                    .await
                    .ok()
                    .flatten()
                    .map(|info| (Some(info.path.to_string_lossy().into_owned()), info.version))
                    .unwrap_or((None, None))
            }
        };
        let host_version = host_selected_for_mode(kind, &root)
            .ok()
            .flatten()
            .filter(|version| is_installed_for_mode(kind, &root, version));
        let effective = hv::resolve_effective_source(
            mode,
            false,
            host_version.is_some(),
            system_path.is_some(),
        );
        let (path, version, source) = match effective {
            hv::EffectiveSource::System => (system_path, system_version, "system"),
            hv::EffectiveSource::Host => match host_version {
                Some(version) => {
                    let dir = root.join("installed").join(&version);
                    (
                        Some(dir.to_string_lossy().into_owned()),
                        Some(version),
                        "host",
                    )
                }
                None => (None, None, "none"),
            },
            hv::EffectiveSource::Running | hv::EffectiveSource::None => (None, None, "none"),
        };
        out.push(StorageToolPath {
            key: kind.key().to_string(),
            detected: effective != hv::EffectiveSource::None,
            path,
            version,
            source: Some(source.to_string()),
        });
    }
    out
}

async fn snapshot_for(state: &ServerState, kind: HarnessKind) -> HarnessSettingsSnapshot {
    let (source, version, catalog) = tokio::join!(
        source_status_for(state, kind),
        version_status_for(state, kind, false),
        catalog_for(state, kind)
    );
    HarnessSettingsSnapshot {
        source_status: source.ok(),
        version_status: version.ok(),
        catalog: catalog.ok(),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ForceQuery {
    #[serde(default)]
    force: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LocalOnlyQuery {
    #[serde(default)]
    local_only: bool,
}

async fn save_version_source_for(
    state: &ServerState,
    kind: HarnessKind,
    mode: HarnessSourceMode,
) -> Result<Json<bool>, ServerError> {
    let _guard = state.source_lock.lock().await;
    let mut config = download_source::load(&state.data_dir)
        .map_err(|error| harness_error(HarnessError::from(error)))?;
    let adapter_mode = version_mode_from_dto(mode);
    match kind {
        HarnessKind::Dsh => config.version_source = adapter_mode,
        HarnessKind::Opencode => config.opencode_version_source = adapter_mode,
    }
    download_source::save(&state.data_dir, &config)
        .map_err(|error| harness_error(HarnessError::from(error)))?;
    download_source::invalidate_proxy_health_cache();
    Ok(Json(true))
}

// --- DSH runtime handlers (R6c) ------------------------------------------

fn dsh_running_to_dto(info: DshRunningInfo) -> HarnessRunningInfo {
    HarnessRunningInfo {
        url: info.url,
        port: info.port,
        managed: info.managed,
        version: info.version,
        source: info.source,
    }
}

fn dsh_port_occupied_to_dto(info: dsh::PortOccupiedInfo) -> DshPortOccupiedInfo {
    DshPortOccupiedInfo {
        port: info.port,
        processes: info
            .processes
            .into_iter()
            .map(|process| DshPortOccupant {
                pid: process.pid,
                name: process.name,
                cmdline: process.cmdline,
                is_dsh: process.is_dsh,
            })
            .collect(),
    }
}

fn parse_dsh_force(body: &[u8]) -> bool {
    if body.is_empty() {
        return false;
    }
    serde_json::from_slice::<DshOpenRequest>(body)
        .map(|request| request.force)
        .unwrap_or(false)
}

fn parse_dsh_restart_force(body: &[u8]) -> bool {
    if body.is_empty() {
        return false;
    }
    serde_json::from_slice::<DshRestartRequest>(body)
        .map(|request| request.force)
        .unwrap_or(false)
}

async fn open_dsh_runtime(
    state: &ServerState,
    force: bool,
) -> Result<Json<DshOpenResponse>, ServerError> {
    let outcome = state.dsh_runtime.open(force).await.map_err(harness_error)?;
    Ok(Json(match outcome {
        DshOpenOutcome::Opened { url } => DshOpenResponse {
            status: DshOpenStatus::Opened,
            url: Some(url),
            occupant: None,
        },
        DshOpenOutcome::PortOccupied(info) => DshOpenResponse {
            status: DshOpenStatus::PortOccupied,
            url: None,
            occupant: Some(dsh_port_occupied_to_dto(info)),
        },
    }))
}

/// `GET /api/v1/dsh/open?force=true|false`.
pub(super) async fn dsh_open_get(
    State(state): State<ServerState>,
    Query(query): Query<ForceQuery>,
) -> Result<Json<DshOpenResponse>, ServerError> {
    open_dsh_runtime(&state, query.force).await
}

/// `POST /api/v1/dsh/open` with an optional `{ "force": bool }` body.
pub(super) async fn dsh_open(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> Result<Json<DshOpenResponse>, ServerError> {
    open_dsh_runtime(&state, parse_dsh_force(&body)).await
}

async fn restart_dsh_runtime(
    state: &ServerState,
    force: bool,
) -> Result<Json<DshRestartResponse>, ServerError> {
    let outcome = state
        .dsh_runtime
        .restart(force)
        .await
        .map_err(harness_error)?;
    Ok(Json(DshRestartResponse {
        restarted: outcome.restarted,
        url: outcome.url,
    }))
}

/// `GET /api/v1/dsh/restart?force=true|false`.
pub(super) async fn dsh_restart_get(
    State(state): State<ServerState>,
    Query(query): Query<ForceQuery>,
) -> Result<Json<DshRestartResponse>, ServerError> {
    restart_dsh_runtime(&state, query.force).await
}

/// `POST /api/v1/dsh/restart` with an optional `{ "force": bool }` body.
pub(super) async fn dsh_restart(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> Result<Json<DshRestartResponse>, ServerError> {
    restart_dsh_runtime(&state, parse_dsh_restart_force(&body)).await
}

/// `GET /api/v1/dsh/running` — lightweight runtime snapshot.
pub(super) async fn dsh_running(State(state): State<ServerState>) -> Json<DshRunningResponse> {
    let status: DshRuntimeStatus = state.dsh_runtime.status().await;
    let running = status.running.map(dsh_running_to_dto);
    let url = running.as_ref().map(|info| info.url.clone());
    Json(DshRunningResponse {
        running,
        starting: status.starting,
        url,
    })
}

// --- DSH handlers ---------------------------------------------------------

/// `GET /api/v1/dsh/version-status`.
pub(super) async fn dsh_version_status(
    State(state): State<ServerState>,
) -> Result<Json<HarnessVersionStatus>, ServerError> {
    Ok(Json(
        version_status_for(&state, HarnessKind::Dsh, false).await?,
    ))
}

/// `GET /api/v1/dsh/version-catalog`.
pub(super) async fn dsh_version_catalog(
    State(state): State<ServerState>,
) -> Result<Json<HarnessVersionCatalog>, ServerError> {
    Ok(Json(catalog_for(&state, HarnessKind::Dsh).await?))
}

/// `POST /api/v1/dsh/install-version`.
pub(super) async fn dsh_install_version(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<String>, ServerError> {
    let request: HarnessInstallVersionRequest = parse_body(body)?;
    let version = validate_version(&request.version)?;
    let select = request.select.unwrap_or(true);
    let root = HarnessKind::Dsh.root(&state);
    let kind = if is_installed_for_mode(HarnessKind::Dsh, &root, &version) {
        task_kind::REINSTALL
    } else {
        task_kind::INSTALL
    };
    let generation = HarnessKind::Dsh.slot(&state).begin(kind, &version)?;
    let _guard = HarnessKind::Dsh.op_lock(&state).lock().await;
    state.dsh_runtime.stop().await;
    let slot = HarnessKind::Dsh.slot(&state);
    let result =
        hv::install_version_with_task(&root, &state.data_dir, &version, slot.progress(), select)
            .await;
    slot.finish(generation);
    Ok(Json(result.map_err(harness_error)?))
}

/// `POST /api/v1/dsh/update`.
pub(super) async fn dsh_update(
    State(state): State<ServerState>,
) -> Result<Json<String>, ServerError> {
    let root = HarnessKind::Dsh.root(&state);
    let generation = HarnessKind::Dsh
        .slot(&state)
        .begin(task_kind::UPDATE, "latest")?;
    let _guard = HarnessKind::Dsh.op_lock(&state).lock().await;
    state.dsh_runtime.stop().await;
    let slot = HarnessKind::Dsh.slot(&state);
    let result = hv::update_with_task(&root, &state.data_dir, slot.progress()).await;
    slot.finish(generation);
    Ok(Json(result.map_err(harness_error)?))
}

/// `POST /api/v1/dsh/revert`.
pub(super) async fn dsh_revert(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<String>, ServerError> {
    let request: HarnessVersionRequest = parse_body(body)?;
    let version = request.version.trim().to_string();
    let root = HarnessKind::Dsh.root(&state);
    let _guard = HarnessKind::Dsh.op_lock(&state).lock().await;
    let result = hv::revert(&root, &version).await;
    Ok(Json(result.map_err(harness_error)?))
}

/// `POST /api/v1/dsh/uninstall`.
pub(super) async fn dsh_uninstall(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: HarnessVersionRequest = parse_body(body)?;
    let version = request.version.trim().to_string();
    let root = HarnessKind::Dsh.root(&state);
    let generation = HarnessKind::Dsh
        .slot(&state)
        .begin(task_kind::UNINSTALL, &version)?;
    let _guard = HarnessKind::Dsh.op_lock(&state).lock().await;
    state.dsh_runtime.stop().await;
    let slot = HarnessKind::Dsh.slot(&state);
    let result = hv::uninstall_with_task(&root, &version, slot.progress()).await;
    slot.finish(generation);
    result.map_err(harness_error)?;
    Ok(Json(true))
}

/// `POST /api/v1/dsh/reinstall`.
pub(super) async fn dsh_reinstall(
    State(state): State<ServerState>,
) -> Result<Json<String>, ServerError> {
    let root = HarnessKind::Dsh.root(&state);
    let selected = hv::read_selected(&root)
        .map_err(harness_error)?
        .ok_or_else(|| ServerError::new(ErrorCode::NotFound, "no selected version"))?;
    let generation = HarnessKind::Dsh
        .slot(&state)
        .begin(task_kind::REINSTALL, &selected)?;
    let _guard = HarnessKind::Dsh.op_lock(&state).lock().await;
    state.dsh_runtime.stop().await;
    let slot = HarnessKind::Dsh.slot(&state);
    let result = hv::reinstall_with_task(&root, &state.data_dir, slot.progress()).await;
    slot.finish(generation);
    Ok(Json(result.map_err(harness_error)?))
}

/// `GET /api/v1/dsh/version-task`.
pub(super) async fn dsh_version_task(
    State(state): State<ServerState>,
) -> Json<HarnessVersionTaskResponse> {
    Json(HarnessVersionTaskResponse {
        task: HarnessKind::Dsh.slot(&state).snapshot(),
    })
}

/// `POST /api/v1/dsh/cancel-version-task`.
pub(super) async fn dsh_cancel_version_task(State(state): State<ServerState>) -> Json<bool> {
    HarnessKind::Dsh.slot(&state).cancel();
    Json(true)
}

/// `GET /api/v1/dsh/source-status`.
pub(super) async fn dsh_source_status(
    State(state): State<ServerState>,
    Query(query): Query<ForceQuery>,
) -> Result<Json<HarnessSourceStatus>, ServerError> {
    if query.force {
        download_source::invalidate_proxy_health_cache();
    }
    Ok(Json(source_status_for(&state, HarnessKind::Dsh).await?))
}

/// `POST /api/v1/dsh/version-source`.
pub(super) async fn dsh_save_version_source(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: HarnessVersionSourceRequest = parse_body(body)?;
    save_version_source_for(&state, HarnessKind::Dsh, request.mode).await
}

/// `GET /api/v1/dsh/settings-snapshot`.
pub(super) async fn dsh_settings_snapshot(
    State(state): State<ServerState>,
) -> Json<HarnessSettingsSnapshot> {
    Json(snapshot_for(&state, HarnessKind::Dsh).await)
}

// --- OpenCode handlers ----------------------------------------------------

/// `GET /api/v1/opencode/version-status?localOnly=true`.
pub(super) async fn opencode_version_status(
    State(state): State<ServerState>,
    Query(query): Query<LocalOnlyQuery>,
) -> Result<Json<HarnessVersionStatus>, ServerError> {
    Ok(Json(
        version_status_for(&state, HarnessKind::Opencode, query.local_only).await?,
    ))
}

/// `GET /api/v1/opencode/version-catalog`.
pub(super) async fn opencode_version_catalog(
    State(state): State<ServerState>,
) -> Result<Json<HarnessVersionCatalog>, ServerError> {
    Ok(Json(catalog_for(&state, HarnessKind::Opencode).await?))
}

/// `POST /api/v1/opencode/install-version`.
pub(super) async fn opencode_install_version(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<String>, ServerError> {
    let request: HarnessInstallVersionRequest = parse_body(body)?;
    let version = validate_version(&request.version)?;
    let select = request.select.unwrap_or(true);
    let root = HarnessKind::Opencode.root(&state);
    let install_spec = opencode_spec_for_new_install(&state.data_dir, &root, &version)
        .await
        .map_err(harness_error)?;
    let kind = if hv::is_version_installed_for(install_spec, &root, &version) {
        "opencode-reinstall"
    } else {
        task_kind::OPENCODE_INSTALL
    };
    let generation = HarnessKind::Opencode.slot(&state).begin(kind, &version)?;
    let _guard = HarnessKind::Opencode.op_lock(&state).lock().await;
    let slot = HarnessKind::Opencode.slot(&state);
    let result = hv::install_version_with_task_for(
        install_spec,
        &root,
        &state.data_dir,
        &version,
        slot.progress(),
        select,
    )
    .await;
    slot.finish(generation);
    Ok(Json(result.map_err(harness_error)?))
}

/// `POST /api/v1/opencode/update`.
pub(super) async fn opencode_update(
    State(state): State<ServerState>,
) -> Result<Json<String>, ServerError> {
    let root = HarnessKind::Opencode.root(&state);
    let target = {
        let status = hv::get_version_status_for_lines(OPENCODE_LINES, &root, &state.data_dir)
            .await
            .map_err(harness_error)?;
        status
            .latest_available
            .ok_or_else(|| ServerError::new(ErrorCode::NotFound, "no release published upstream"))?
    };
    let update_spec = opencode_spec_for_version(&root, &target);
    let generation = HarnessKind::Opencode
        .slot(&state)
        .begin("opencode-update", &target)?;
    let _guard = HarnessKind::Opencode.op_lock(&state).lock().await;
    let slot = HarnessKind::Opencode.slot(&state);
    let result = hv::install_version_with_task_for(
        update_spec,
        &root,
        &state.data_dir,
        &target,
        slot.progress(),
        true,
    )
    .await;
    slot.finish(generation);
    Ok(Json(result.map_err(harness_error)?))
}

/// `POST /api/v1/opencode/revert`.
pub(super) async fn opencode_revert(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<String>, ServerError> {
    let request: HarnessVersionRequest = parse_body(body)?;
    let version = request.version.trim().to_string();
    let root = HarnessKind::Opencode.root(&state);
    let spec = opencode_spec_for_version(&root, &version);
    let _guard = HarnessKind::Opencode.op_lock(&state).lock().await;
    let result = hv::revert_for(spec, &root, &version).await;
    Ok(Json(result.map_err(harness_error)?))
}

/// `POST /api/v1/opencode/uninstall`.
pub(super) async fn opencode_uninstall(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: HarnessVersionRequest = parse_body(body)?;
    let version = request.version.trim().to_string();
    let root = HarnessKind::Opencode.root(&state);
    let spec = opencode_spec_for_version(&root, &version);
    let generation = HarnessKind::Opencode
        .slot(&state)
        .begin("opencode-uninstall", &version)?;
    let _guard = HarnessKind::Opencode.op_lock(&state).lock().await;
    let slot = HarnessKind::Opencode.slot(&state);
    let result = hv::uninstall_for(spec, &root, &version, slot.progress()).await;
    slot.finish(generation);
    result.map_err(harness_error)?;
    Ok(Json(true))
}

/// `POST /api/v1/opencode/reinstall`.
pub(super) async fn opencode_reinstall(
    State(state): State<ServerState>,
) -> Result<Json<String>, ServerError> {
    let root = HarnessKind::Opencode.root(&state);
    let selected = hv::read_selected_for(&spec::OPENCODE, &root)
        .map_err(harness_error)?
        .ok_or_else(|| ServerError::new(ErrorCode::NotFound, "no selected version"))?;
    let reinstall_spec = opencode_spec_for_version(&root, &selected);
    let generation = HarnessKind::Opencode
        .slot(&state)
        .begin("opencode-reinstall", &selected)?;
    let _guard = HarnessKind::Opencode.op_lock(&state).lock().await;
    let slot = HarnessKind::Opencode.slot(&state);
    let result = hv::reinstall_for(reinstall_spec, &root, &state.data_dir, slot.progress()).await;
    slot.finish(generation);
    Ok(Json(result.map_err(harness_error)?))
}

/// `GET /api/v1/opencode/version-task`.
pub(super) async fn opencode_version_task(
    State(state): State<ServerState>,
) -> Json<HarnessVersionTaskResponse> {
    Json(HarnessVersionTaskResponse {
        task: HarnessKind::Opencode.slot(&state).snapshot(),
    })
}

/// `POST /api/v1/opencode/cancel-version-task`.
pub(super) async fn opencode_cancel_version_task(State(state): State<ServerState>) -> Json<bool> {
    HarnessKind::Opencode.slot(&state).cancel();
    Json(true)
}

/// `GET /api/v1/opencode/source-status`.
pub(super) async fn opencode_source_status(
    State(state): State<ServerState>,
    Query(query): Query<ForceQuery>,
) -> Result<Json<HarnessSourceStatus>, ServerError> {
    if query.force {
        download_source::invalidate_proxy_health_cache();
    }
    Ok(Json(
        source_status_for(&state, HarnessKind::Opencode).await?,
    ))
}

/// `POST /api/v1/opencode/version-source`.
pub(super) async fn opencode_save_version_source(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: HarnessVersionSourceRequest = parse_body(body)?;
    save_version_source_for(&state, HarnessKind::Opencode, request.mode).await
}

/// `GET /api/v1/opencode/settings-snapshot`.
pub(super) async fn opencode_settings_snapshot(
    State(state): State<ServerState>,
) -> Json<HarnessSettingsSnapshot> {
    Json(snapshot_for(&state, HarnessKind::Opencode).await)
}

/// `GET /api/v1/opencode/isolated-session-db`.
pub(super) async fn opencode_get_isolated_session_db(
    State(state): State<ServerState>,
) -> Result<Json<OpencodeIsolatedSessionDbState>, ServerError> {
    let config = download_source::load(&state.data_dir)
        .map_err(|error| harness_error(HarnessError::from(error)))?;
    Ok(Json(OpencodeIsolatedSessionDbState {
        enabled: config.opencode_isolated_session_db,
    }))
}

/// `POST /api/v1/opencode/isolated-session-db`.
pub(super) async fn opencode_set_isolated_session_db(
    State(state): State<ServerState>,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Json<OpencodeIsolatedSessionDbState>, ServerError> {
    let request: OpencodeIsolatedSessionDbRequest = parse_body(body)?;
    let _guard = state.source_lock.lock().await;
    let mut config = download_source::load(&state.data_dir)
        .map_err(|error| harness_error(HarnessError::from(error)))?;
    config.opencode_isolated_session_db = request.enabled;
    download_source::save(&state.data_dir, &config)
        .map_err(|error| harness_error(HarnessError::from(error)))?;
    Ok(Json(OpencodeIsolatedSessionDbState {
        enabled: config.opencode_isolated_session_db,
    }))
}
