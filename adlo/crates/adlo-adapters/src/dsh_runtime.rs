//! DSH (DeepSeek Harness) runtime supervision.
//!
//! Resolves the effective DSH source (`auto` / `system` / `host`), spawns the
//! loopback web profile, captures the authenticated entry URL from stdout,
//! tracks the managed child, detects default-port conflicts (without killing
//! anything unless the user confirmed), and supports restart/stop/cleanup.
//!
//! Pure parsing helpers are separated from process spawning and OS commands
//! so tests can inject a fake command and a port controller.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use crate::download_source::{self, VersionSourceMode};
use crate::harness_version::{self as hv, DshSource, HarnessError};
use crate::port_scan::{PortCommandRunner, SystemPortCommandRunner};

/// Default port of the DSH web profile.
pub const DSH_DEFAULT_PORT: u16 = 3080;

/// Marker printed by DSH before the authenticated entry URL.
pub const DSH_URL_MARKER: &str = "dsh web:";

/// Loopback patch written before spawning DSH (kept byte-identical to the
/// legacy host so the web profile always binds 127.0.0.1 only).
pub const DSH_LOOPBACK_PATCH: &str =
    "- id: webserver\n  config:\n    host: '127.0.0.1'\n    port: 3080\n";

/// One process listening on the DSH default port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortOccupant {
    pub pid: u32,
    pub name: String,
    pub cmdline: String,
    pub is_dsh: bool,
}

/// Occupants of the DSH default port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortOccupiedInfo {
    pub port: u16,
    pub processes: Vec<PortOccupant>,
}

/// Outcome of an open request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DshOpenOutcome {
    Opened { url: String },
    PortOccupied(PortOccupiedInfo),
}

/// Outcome of a restart request. `restarted == false` means there was no
/// usable DSH source; callers report that truthfully instead of inventing a URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DshRestartOutcome {
    pub restarted: bool,
    pub url: Option<String>,
}

/// Runtime running info (mirrors the legacy `running` payload).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DshRunningInfo {
    pub url: String,
    pub port: u16,
    pub managed: bool,
    pub version: Option<String>,
    pub source: String,
}

/// Lightweight runtime snapshot for `/dsh/running` and settings status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DshRuntimeStatus {
    pub running: Option<DshRunningInfo>,
    pub starting: bool,
}

impl DshRuntimeStatus {
    pub fn url(&self) -> Option<&str> {
        self.running.as_ref().map(|info| info.url.as_str())
    }
}

/// Full command description for spawning DSH.
#[derive(Debug, Clone)]
pub struct DshCommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub source: String,
    pub version: Option<String>,
}

/// Injectable port occupation / termination controller.
pub trait DshPortController: Send + Sync {
    fn occupants(&self, port: u16) -> Result<Vec<PortOccupant>, String>;
    fn kill(&self, pid: u32) -> Result<(), String>;
}

/// Runtime construction options. `DshRuntime::for_server` reads the optional
/// test hooks `ADLO_DSH_PORT`, `ADLO_DSH_BINARY` and `ADLO_DSH_READY_TIMEOUT_MS`.
pub struct DshRuntimeOptions {
    pub data_dir: PathBuf,
    /// Harness version root (`<data_dir>/harnesses/dsh/versions`).
    pub root: PathBuf,
    pub port: u16,
    pub timeout: Duration,
    command_override: Option<DshCommandSpec>,
    binary_override: Option<String>,
    version_source_override: Option<VersionSourceMode>,
    controller: Option<Arc<dyn DshPortController>>,
}

impl DshRuntimeOptions {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        let root = data_dir.join("harnesses").join("dsh").join("versions");
        Self {
            data_dir,
            root,
            port: DSH_DEFAULT_PORT,
            timeout: Duration::from_secs(60),
            command_override: None,
            binary_override: None,
            version_source_override: None,
            controller: None,
        }
    }

    /// Server defaults plus optional environment test hooks.
    pub fn for_server(data_dir: impl Into<PathBuf>) -> Self {
        let mut options = Self::new(data_dir);
        if let Ok(raw) = std::env::var("ADLO_DSH_PORT")
            && let Ok(port) = raw.trim().parse::<u16>()
            && port != 0
        {
            options.port = port;
        }
        if let Ok(binary) = std::env::var("ADLO_DSH_BINARY") {
            let trimmed = binary.trim();
            if !trimmed.is_empty() {
                let args_override = std::env::var("ADLO_DSH_BINARY_ARGS")
                    .ok()
                    .and_then(|raw| serde_json::from_str::<Vec<String>>(raw.trim()).ok());
                if let Some(args) = args_override {
                    options.command_override = Some(DshCommandSpec {
                        program: trimmed.to_string(),
                        args,
                        source: "test".to_string(),
                        version: None,
                    });
                } else {
                    options.binary_override = Some(trimmed.to_string());
                }
            }
        }
        if let Ok(raw) = std::env::var("ADLO_DSH_READY_TIMEOUT_MS")
            && let Ok(ms) = raw.trim().parse::<u64>()
            && ms > 0
        {
            options.timeout = Duration::from_millis(ms);
        }
        options
    }

    /// Inject a complete command (program + args); bypasses source detection.
    pub fn with_command(mut self, command: DshCommandSpec) -> Self {
        self.command_override = Some(command);
        self
    }

    /// Inject only the binary path; loopback web arguments are still appended.
    pub fn with_binary(mut self, program: impl Into<String>) -> Self {
        self.binary_override = Some(program.into());
        self
    }

    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn with_version_source(mut self, mode: VersionSourceMode) -> Self {
        self.version_source_override = Some(mode);
        self
    }

    pub fn with_controller(mut self, controller: Arc<dyn DshPortController>) -> Self {
        self.controller = Some(controller);
        self
    }
}

/// Shared, cloneable DSH runtime handle stored in `ServerState`.
#[derive(Clone)]
pub struct DshRuntime {
    inner: Arc<Inner>,
}

struct Inner {
    options: DshRuntimeOptions,
    controller: Arc<dyn DshPortController>,
    state: tokio::sync::Mutex<ManagedState>,
    start_lock: tokio::sync::Mutex<()>,
    starting: AtomicBool,
}

struct ManagedState {
    managed: Option<ManagedProcess>,
    last_url: Option<String>,
    last_error: Option<String>,
}

struct ManagedProcess {
    child: tokio::process::Child,
    url: String,
    port: u16,
    version: Option<String>,
    source: String,
    pid: Option<u32>,
}

struct StartingGuard {
    inner: Arc<Inner>,
}

impl Drop for StartingGuard {
    fn drop(&mut self) {
        self.inner.starting.store(false, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PortPolicy {
    Reject,
    KillDshOnly,
    KillOccupants,
}

impl DshRuntime {
    pub fn new(options: DshRuntimeOptions) -> Self {
        let controller = options
            .controller
            .clone()
            .unwrap_or_else(|| Arc::new(SystemPortController));
        Self {
            inner: Arc::new(Inner {
                options,
                controller,
                state: tokio::sync::Mutex::new(ManagedState {
                    managed: None,
                    last_url: None,
                    last_error: None,
                }),
                start_lock: tokio::sync::Mutex::new(()),
                starting: AtomicBool::new(false),
            }),
        }
    }

    pub fn for_server(data_dir: impl Into<PathBuf>) -> Self {
        Self::new(DshRuntimeOptions::for_server(data_dir))
    }

    pub fn port(&self) -> u16 {
        self.inner.options.port
    }

    fn arm_starting(&self) -> StartingGuard {
        self.inner.starting.store(true, Ordering::Relaxed);
        StartingGuard {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Open (or reuse) the managed DSH instance.
    ///
    /// With `force == false` an occupied port is never touched: the occupants
    /// are returned for the user to confirm. With `force == true` the port
    /// occupants are terminated before spawning.
    pub async fn open(&self, force: bool) -> Result<DshOpenOutcome, HarnessError> {
        if let Some(info) = self.managed_live().await {
            return Ok(DshOpenOutcome::Opened { url: info.url });
        }
        let _start_guard = self.inner.start_lock.lock().await;
        let _starting = self.arm_starting();
        let policy = if force {
            PortPolicy::KillOccupants
        } else {
            PortPolicy::Reject
        };
        self.open_locked(policy).await
    }

    async fn open_locked(&self, policy: PortPolicy) -> Result<DshOpenOutcome, HarnessError> {
        if let Some(info) = self.managed_live().await {
            return Ok(DshOpenOutcome::Opened { url: info.url });
        }
        let port = self.inner.options.port;
        if is_port_occupied(port).await {
            let occupants = self.occupants(port).await?;
            tracing::warn!(
                port,
                policy = ?policy,
                occupants = ?occupants.iter().map(|o| (o.pid, o.is_dsh)).collect::<Vec<_>>(),
                "dsh runtime: default port occupied"
            );
            match policy {
                PortPolicy::Reject => {
                    return Ok(DshOpenOutcome::PortOccupied(PortOccupiedInfo {
                        port,
                        processes: occupants,
                    }));
                }
                PortPolicy::KillDshOnly => {
                    let stale: Vec<PortOccupant> = occupants
                        .iter()
                        .filter(|occupant| occupant.is_dsh)
                        .cloned()
                        .collect();
                    if !stale.is_empty() {
                        self.kill_occupants(port, &stale, true).await?;
                    }
                }
                PortPolicy::KillOccupants => {
                    self.kill_occupants(port, &occupants, false).await?;
                }
            }
            if is_port_occupied(port).await {
                return Err(HarnessError::Io(format!(
                    "dsh default port {port} is still in use after cleanup"
                )));
            }
        }
        let spec = self.resolve_command().await?;
        let managed = self.spawn_process(&spec).await?;
        let url = managed.url.clone();
        let mut guard = self.inner.state.lock().await;
        guard.last_url = Some(url.clone());
        guard.last_error = None;
        guard.managed = Some(managed);
        Ok(DshOpenOutcome::Opened { url })
    }

    /// Stop and restart managed DSH (killing stale DSH residues on the port).
    /// Returns `restarted = false` when no DSH source is available.
    pub async fn restart(&self, force: bool) -> Result<DshRestartOutcome, HarnessError> {
        let _start_guard = self.inner.start_lock.lock().await;
        let _starting = self.arm_starting();
        self.stop_managed_locked().await;
        let policy = if force {
            PortPolicy::KillOccupants
        } else {
            PortPolicy::KillDshOnly
        };
        match self.open_locked(policy).await {
            Ok(DshOpenOutcome::Opened { url }) => Ok(DshRestartOutcome {
                restarted: true,
                url: Some(url),
            }),
            Ok(DshOpenOutcome::PortOccupied(info)) => Err(HarnessError::Io(format!(
                "dsh default port {} is in use by {} process(es)",
                info.port,
                info.processes.len()
            ))),
            Err(HarnessError::NotFound(_)) => Ok(DshRestartOutcome {
                restarted: false,
                url: None,
            }),
            Err(error) => Err(error),
        }
    }

    /// Stop the managed DSH child, if any.
    pub async fn stop(&self) {
        let _start_guard = self.inner.start_lock.lock().await;
        self.stop_managed_locked().await;
    }

    async fn stop_managed_locked(&self) {
        let managed = {
            let mut guard = self.inner.state.lock().await;
            guard.managed.take()
        };
        if let Some(mut managed) = managed {
            if let Err(error) = managed.child.kill().await {
                tracing::warn!(error = %error, "dsh runtime: kill managed process failed");
            }
            let _ = managed.child.wait().await;
        }
    }

    /// Lightweight running state (managed child first, then external DSH).
    pub async fn status(&self) -> DshRuntimeStatus {
        let starting = self.inner.starting.load(Ordering::Relaxed);
        let managed_info = {
            let mut guard = self.inner.state.lock().await;
            match guard.managed.as_mut() {
                Some(managed) => match managed.child.try_wait() {
                    Ok(Some(_)) => {
                        tracing::debug!("dsh runtime: managed child exited; clearing state");
                        guard.managed = None;
                        None
                    }
                    Ok(None) => Some(DshRunningInfo {
                        url: managed.url.clone(),
                        port: managed.port,
                        managed: true,
                        version: managed.version.clone(),
                        source: managed.source.clone(),
                    }),
                    Err(error) => {
                        tracing::warn!(error = %error, "dsh runtime: try_wait failed; keeping managed state");
                        Some(DshRunningInfo {
                            url: managed.url.clone(),
                            port: managed.port,
                            managed: true,
                            version: managed.version.clone(),
                            source: managed.source.clone(),
                        })
                    }
                },
                None => None,
            }
        };
        if let Some(info) = managed_info {
            return DshRuntimeStatus {
                running: Some(info),
                starting,
            };
        }
        let port = self.inner.options.port;
        let running = hv::detect_running_dsh(port)
            .await
            .map(|info| DshRunningInfo {
                url: info.url,
                port: info.port,
                managed: false,
                version: None,
                source: "external".to_string(),
            });
        DshRuntimeStatus { running, starting }
    }

    pub async fn managed_pid(&self) -> Option<u32> {
        let guard = self.inner.state.lock().await;
        guard.managed.as_ref().and_then(|managed| managed.pid)
    }

    async fn managed_live(&self) -> Option<DshRunningInfo> {
        let mut guard = self.inner.state.lock().await;
        let managed = guard.managed.as_mut()?;
        match managed.child.try_wait() {
            Ok(Some(_)) => {
                tracing::debug!("dsh runtime: managed child already exited; clearing hosted state");
                guard.managed = None;
                None
            }
            Ok(None) => Some(DshRunningInfo {
                url: managed.url.clone(),
                port: managed.port,
                managed: true,
                version: managed.version.clone(),
                source: managed.source.clone(),
            }),
            Err(error) => {
                tracing::warn!(error = %error, "dsh runtime: try_wait failed; keeping managed state");
                Some(DshRunningInfo {
                    url: managed.url.clone(),
                    port: managed.port,
                    managed: true,
                    version: managed.version.clone(),
                    source: managed.source.clone(),
                })
            }
        }
    }

    async fn occupants(&self, port: u16) -> Result<Vec<PortOccupant>, HarnessError> {
        let controller = Arc::clone(&self.inner.controller);
        tokio::task::spawn_blocking(move || controller.occupants(port))
            .await
            .map_err(|error| {
                HarnessError::Internal(format!("occupant lookup task failed: {error}"))
            })?
            .map_err(|error| HarnessError::Io(format!("occupant lookup failed: {error}")))
    }

    async fn kill_occupants(
        &self,
        port: u16,
        occupants: &[PortOccupant],
        only_dsh: bool,
    ) -> Result<Vec<u32>, HarnessError> {
        let mut killed = Vec::new();
        for occupant in occupants {
            if only_dsh && !occupant.is_dsh {
                continue;
            }
            tracing::warn!(
                pid = occupant.pid,
                is_dsh = occupant.is_dsh,
                "dsh runtime: killing process occupying the default port"
            );
            let controller = Arc::clone(&self.inner.controller);
            let pid = occupant.pid;
            let result = tokio::task::spawn_blocking(move || controller.kill(pid))
                .await
                .map_err(|error| HarnessError::Internal(format!("kill task failed: {error}")))?;
            match result {
                Ok(()) => killed.push(occupant.pid),
                Err(error) => tracing::warn!(
                    pid = occupant.pid,
                    error = %error,
                    "dsh runtime: killing port occupant failed; continuing"
                ),
            }
        }
        if !killed.is_empty() {
            for _ in 0..10 {
                if !is_port_occupied(port).await {
                    return Ok(killed);
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            return Err(HarnessError::Io(format!(
                "killed processes on port {port} but the port is still in use"
            )));
        }
        if !is_port_occupied(port).await {
            return Ok(Vec::new());
        }
        let names = occupants
            .iter()
            .map(|occupant| format!("{} (pid {})", occupant.name, occupant.pid))
            .collect::<Vec<_>>()
            .join(", ");
        if names.is_empty() {
            return Err(HarnessError::Io(format!(
                "dsh default port {port} is in use, but the occupying process could not be identified"
            )));
        }
        Err(HarnessError::Io(format!(
            "dsh default port {port} is in use by: {names}"
        )))
    }

    async fn resolve_command(&self) -> Result<DshCommandSpec, HarnessError> {
        if let Some(command) = self.inner.options.command_override.clone() {
            return Ok(command);
        }
        let patch = ensure_loopback_patch(&self.inner.options.root).await?;
        let web_args = dsh_web_args(&patch);
        if let Some(program) = self.inner.options.binary_override.clone() {
            return Ok(DshCommandSpec {
                program,
                args: web_args,
                source: "host".to_string(),
                version: None,
            });
        }
        let mode = match self.inner.options.version_source_override {
            Some(mode) => mode,
            None => {
                download_source::load(&self.inner.options.data_dir)
                    .map_err(HarnessError::from)?
                    .version_source
            }
        };
        let system = hv::detect_system_dsh().await;
        let source = hv::select_dsh_source(&self.inner.options.root, mode, None, system);
        match source {
            DshSource::HostInstalled { version, bin } => {
                let mut args = vec![bin.to_string_lossy().into_owned()];
                args.extend(web_args);
                Ok(DshCommandSpec {
                    program: "node".to_string(),
                    args,
                    source: "host".to_string(),
                    version: Some(version),
                })
            }
            DshSource::System { info } => Ok(DshCommandSpec {
                program: info.path.to_string_lossy().into_owned(),
                args: web_args,
                source: "system".to_string(),
                version: info.version,
            }),
            DshSource::ReuseRunning { .. } | DshSource::None => Err(HarnessError::NotFound(
                "no dsh source available; install a version in settings".to_string(),
            )),
        }
    }

    async fn spawn_process(&self, spec: &DshCommandSpec) -> Result<ManagedProcess, HarnessError> {
        let (mut child, url_slot, stderr_buf) = spawn_capturing(spec, self.inner.options.port)?;
        let pid = child.id();
        let port = self.inner.options.port;
        let timeout = self.inner.options.timeout;
        tracing::info!(
            program = %spec.program,
            source = %spec.source,
            pid = ?pid,
            "dsh runtime: spawned"
        );
        let deadline = Instant::now() + timeout;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let stderr = take_stderr(&stderr_buf);
                    let suffix = if stderr.is_empty() {
                        String::new()
                    } else {
                        format!(": {stderr}")
                    };
                    return Err(HarnessError::Io(format!(
                        "dsh exited before ready ({status}){suffix}"
                    )));
                }
                Ok(None) => {}
                Err(error) => {
                    return Err(HarnessError::Io(format!("dsh try_wait failed: {error}")));
                }
            }
            if Instant::now() >= deadline {
                let _ = child.kill().await;
                let _ = child.wait().await;
                let stderr = take_stderr(&stderr_buf);
                let suffix = if stderr.is_empty() {
                    String::new()
                } else {
                    format!(": {stderr}")
                };
                return Err(HarnessError::Timeout(format!(
                    "dsh not ready within {timeout:?}{suffix}"
                )));
            }
            if port_ready(port).await {
                let fallback = format!("http://127.0.0.1:{port}/");
                let remaining = deadline.saturating_duration_since(Instant::now());
                let wait = remaining.min(Duration::from_secs(5));
                let url = wait_for_authenticated_url(&url_slot, &fallback, wait).await;
                tracing::info!(
                    redacted_url = %redact_url_for_log(&url),
                    port,
                    "dsh runtime: ready"
                );
                return Ok(ManagedProcess {
                    child,
                    url,
                    port,
                    version: spec.version.clone(),
                    source: spec.source.clone(),
                    pid,
                });
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

impl Inner {
    #[allow(dead_code)]
    fn port(&self) -> u16 {
        self.options.port
    }
}

/// Whether `port` on loopback is currently occupied (a bind fails).
pub async fn is_port_occupied(port: u16) -> bool {
    match TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => {
            drop(listener);
            false
        }
        Err(_) => true,
    }
}

async fn port_ready(port: u16) -> bool {
    tokio::time::timeout(
        Duration::from_millis(100),
        TcpStream::connect(("127.0.0.1", port)),
    )
    .await
    .is_ok_and(|result| result.is_ok())
}

/// Loopback patch path and contents. Writes the identical legacy patch when
/// missing or changed.
pub async fn ensure_loopback_patch(root: &Path) -> Result<PathBuf, HarnessError> {
    tokio::fs::create_dir_all(root)
        .await
        .map_err(|error| HarnessError::Io(format!("create {}: {error}", root.display())))?;
    let path = root.join("loopback.patch.yml");
    let existing = tokio::fs::read_to_string(&path).await.ok();
    if existing.as_deref() != Some(DSH_LOOPBACK_PATCH) {
        tokio::fs::write(&path, DSH_LOOPBACK_PATCH)
            .await
            .map_err(|error| HarnessError::Io(format!("write {}: {error}", path.display())))?;
    }
    Ok(path)
}

/// Arguments for the loopback web profile (same shape as the legacy host).
pub fn dsh_web_args(patch: &Path) -> Vec<String> {
    vec![
        "--profile".to_string(),
        "web".to_string(),
        "--patch".to_string(),
        patch.to_string_lossy().into_owned(),
        "--no-open".to_string(),
    ]
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            let mut it = chars.clone();
            if it.next() == Some('[') {
                let mut consumed = it.clone();
                for next in consumed.by_ref() {
                    if ('\x40'..='\x7e').contains(&next) {
                        chars = consumed;
                        break;
                    }
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

/// Strip query/fragment (credentials such as `?token=`) before logging a URL.
pub fn redact_url_for_log(url: &str) -> String {
    let stripped = strip_ansi(url);
    let mut out = String::with_capacity(stripped.len());
    for ch in stripped.chars() {
        if ch == '?' || ch == '#' {
            break;
        }
        out.push(ch);
    }
    out.trim_end_matches([
        '.', ',', ';', '!', '?', ':', '。', '，', '；', '"', '\'', ')', ']', '}',
    ])
    .to_string()
}

const TOKEN_TERMINATORS: &[char] = &[
    '"', '\'', ')', ']', '}', '>', '\u{201c}', '\u{201d}', '\u{2018}', '\u{2019}', '\u{00ab}',
    '\u{00bb}',
];

const SENSITIVE_PARAM_KEYS: &[&str] = &["token=", "key=", "secret=", "password=", "authorization="];

fn redact_secret_params(text: &str) -> String {
    let cleaned = strip_ansi(text);
    let lower = cleaned.to_ascii_lowercase();
    let mut out = String::with_capacity(cleaned.len());
    let mut index = 0;
    while index < cleaned.len() {
        let hit = SENSITIVE_PARAM_KEYS
            .iter()
            .find(|key| lower[index..].starts_with(*key));
        if let Some(key) = hit {
            out.push_str(&cleaned[index..index + key.len()]);
            out.push_str("<redacted>");
            index += key.len();
            let rest = &cleaned[index..];
            index += rest
                .find(|ch: char| ch.is_whitespace() || ch == '&' || TOKEN_TERMINATORS.contains(&ch))
                .unwrap_or(rest.len());
        } else {
            let ch = cleaned[index..].chars().next().expect("in-bounds char");
            out.push(ch);
            index += ch.len_utf8();
        }
    }
    out
}

/// Extract a launch URL from a marker line (legacy behavior: marker required,
/// loopback URL preferred, falls back to the first URL when no loopback).
pub fn extract_launch_url(line: &str, marker: &str) -> Option<String> {
    let index = line.find(marker)?;
    let mut rest = &line[index + marker.len()..];
    let mut first: Option<String> = None;
    loop {
        let http = rest.find("http://");
        let https = rest.find("https://");
        let Some(start) = (match (http, https) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        }) else {
            return first;
        };
        let url_part = &rest[start..];
        let end = url_part
            .find(|ch: char| ch.is_whitespace() || TOKEN_TERMINATORS.contains(&ch))
            .unwrap_or(url_part.len());
        let url = url_part[..end]
            .trim_end_matches(['.', ',', ';', '!', '?', ':'])
            .trim_end_matches(['。', '，', '；', '\u{201c}', '\u{201d}'])
            .to_string();
        rest = &url_part[end..];
        if url.is_empty() {
            continue;
        }
        if first.is_none() {
            first = Some(url.clone());
        }
        if is_loopback_url(&url) {
            return Some(url);
        }
    }
}

/// Extract a loopback URL for `port` from any stdout line (covers plain
/// `http://127.0.0.1:3080/?token=...` output without the legacy marker).
pub fn extract_loopback_url_for_port(line: &str, port: u16) -> Option<String> {
    let mut rest = line;
    let port_token = format!(":{port}");
    loop {
        let http = rest.find("http://");
        let https = rest.find("https://");
        let start = (match (http, https) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        })?;
        let url_part = &rest[start..];
        let end = url_part
            .find(|ch: char| ch.is_whitespace() || TOKEN_TERMINATORS.contains(&ch))
            .unwrap_or(url_part.len());
        let url = url_part[..end]
            .trim_end_matches(['.', ',', ';', '!', '?', ':'])
            .trim_end_matches(['。', '，', '；', '\u{201c}', '\u{201d}'])
            .to_string();
        rest = &url_part[end..];
        if is_loopback_url(&url) {
            let authority = url
                .split_once("://")
                .map(|(_, rest)| rest)
                .unwrap_or(&url)
                .split(['/', '?', '#'])
                .next()
                .unwrap_or_default();
            if authority.ends_with(&port_token) {
                return Some(url);
            }
        }
    }
}

/// Parse the URL printed by DSH: prefer the legacy `dsh web:` marker parse,
/// then fall back to a plain loopback URL carrying the configured port.
pub fn parse_launch_url(line: &str, port: u16) -> Option<String> {
    extract_launch_url(line, DSH_URL_MARKER).or_else(|| extract_loopback_url_for_port(line, port))
}

/// Rough loopback check supporting `127/8`, `localhost` and `[::1]` forms.
pub fn is_loopback_url(url: &str) -> bool {
    let after_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(after_scheme);
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(authority);
    let host_no_port = if let Some(rest) = host_port.strip_prefix('[') {
        rest.split(']').next().unwrap_or(rest)
    } else if host_port.chars().filter(|&ch| ch == ':').count() == 1 {
        host_port
            .split_once(':')
            .map(|(host, _)| host)
            .unwrap_or(host_port)
    } else {
        host_port
    };
    host_no_port.eq_ignore_ascii_case("localhost") || host_no_port == "::1" || {
        let parts: Vec<&str> = host_no_port.split('.').collect();
        parts.len() == 4 && parts[0] == "127" && parts.iter().all(|p| p.parse::<u8>().is_ok())
    }
}

async fn wait_for_authenticated_url(
    slot: &StdMutex<Option<String>>,
    fallback: &str,
    wait: Duration,
) -> String {
    let start = Instant::now();
    loop {
        if let Some(url) = slot.lock().ok().and_then(|guard| guard.clone()) {
            return url;
        }
        if start.elapsed() >= wait {
            tracing::warn!(
                fallback,
                "dsh runtime: port ready but no launch URL captured; falling back to bare URL"
            );
            return fallback.to_string();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

type UrlSlot = Arc<StdMutex<Option<String>>>;
type StderrBuf = Arc<StdMutex<Vec<String>>>;

fn take_stderr(buffer: &StderrBuf) -> String {
    buffer
        .lock()
        .ok()
        .map(|lines| lines.join(" | "))
        .unwrap_or_default()
}

fn push_stderr(buffer: &StderrBuf, line: String) {
    if let Ok(mut lines) = buffer.lock() {
        if lines.len() >= 20 {
            lines.remove(0);
        }
        lines.push(redact_secret_params(&line));
    }
}

fn spawn_capturing(
    spec: &DshCommandSpec,
    port: u16,
) -> Result<(tokio::process::Child, UrlSlot, StderrBuf), HarnessError> {
    use tokio::process::Command as TokioCommand;
    let slot: UrlSlot = Arc::new(StdMutex::new(None));
    let stderr_buf: StderrBuf = Arc::new(StdMutex::new(Vec::new()));
    let build = |program: &str| {
        let mut command = TokioCommand::new(program);
        command
            .args(&spec.args)
            .kill_on_drop(true)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command
    };
    let child = match build(&spec.program).spawn() {
        Ok(child) => child,
        Err(error) => {
            if cfg!(target_os = "windows") && !spec.program.ends_with(".cmd") {
                let fallback = format!("{}.cmd", spec.program);
                tracing::warn!(
                    program = %spec.program,
                    fallback = %fallback,
                    error = %error,
                    "dsh runtime: spawn failed, trying .cmd fallback on Windows"
                );
                match build(&fallback).spawn() {
                    Ok(child) => child,
                    Err(second) => {
                        return Err(HarnessError::Io(format!(
                            "spawn {} failed ({error}); fallback {fallback} also failed: {second}",
                            spec.program
                        )));
                    }
                }
            } else {
                return Err(HarnessError::Io(format!(
                    "spawn {} failed: {error}",
                    spec.program
                )));
            }
        }
    };
    drain_and_watch(child, slot, stderr_buf, port)
}

fn drain_and_watch(
    mut child: tokio::process::Child,
    slot: UrlSlot,
    stderr_buf: StderrBuf,
    port: u16,
) -> Result<(tokio::process::Child, UrlSlot, StderrBuf), HarnessError> {
    if let Some(stdout) = child.stdout.take() {
        let slot_clone = Arc::clone(&slot);
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if let Some(url) = parse_launch_url(&line, port) {
                    tracing::info!(
                        redacted_url = %redact_url_for_log(&url),
                        "dsh runtime: captured launch URL"
                    );
                    if let Ok(mut guard) = slot_clone.lock()
                        && guard.is_none()
                    {
                        *guard = Some(url);
                    }
                }
                tracing::debug!(target: "dsh-stdout", "{}", redact_secret_params(&line));
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let buf = Arc::clone(&stderr_buf);
        tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                tracing::debug!(target: "dsh-stderr", "{}", redact_secret_params(&line));
                push_stderr(&buf, line);
            }
        });
    }
    Ok((child, slot, stderr_buf))
}

/// Extract listening PIDs for exactly `port` from `netstat -ano` output.
pub fn parse_netstat_listening_pids(text: &str, port: u16) -> Vec<u32> {
    let port_token = port.to_string();
    let mut pids = Vec::new();
    for line in text.lines() {
        let mut tokens = line.split_whitespace();
        let local = tokens.nth(1).unwrap_or_default();
        if local.rsplit(':').next() != Some(&port_token) || !line.contains("LISTENING") {
            continue;
        }
        if let Some(pid) = line
            .split_whitespace()
            .next_back()
            .and_then(|token| token.parse::<u32>().ok())
            && !pids.contains(&pid)
        {
            pids.push(pid);
        }
    }
    pids
}

/// Whether a process command line identifies a DSH residue.
pub fn is_dsh_cmdline(cmdline: &str) -> bool {
    let lower = cmdline.to_lowercase();
    lower.contains("@deepseek-ai/dsh")
        || lower.contains("@deepseek-ai\\dsh")
        || lower.contains("\\dsh\\lib\\bin.js")
        || lower.contains("/dsh/lib/bin.js")
}

/// Process image name from the first command line token.
pub fn process_name_from_cmdline(cmdline: &str) -> String {
    let trimmed = cmdline.trim();
    let first = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or(rest)
    } else {
        trimmed.split_whitespace().next().unwrap_or("")
    };
    let base = first.rsplit(['\\', '/']).next().unwrap_or(first);
    if base.is_empty() {
        "unknown".to_string()
    } else {
        base.to_string()
    }
}

/// Default OS-backed controller (netstat/taskkill/PowerShell + lsof//proc).
pub struct SystemPortController;

impl DshPortController for SystemPortController {
    fn occupants(&self, port: u16) -> Result<Vec<PortOccupant>, String> {
        let runner = SystemPortCommandRunner;
        #[cfg(target_os = "windows")]
        {
            let netstat = runner
                .run("netstat", &["-ano".to_string()])
                .map_err(|error| format!("netstat failed: {error}"))?;
            let pids = parse_netstat_listening_pids(&netstat, port);
            let mut seen = std::collections::HashSet::new();
            let mut out = Vec::new();
            for pid in pids {
                if !seen.insert(pid) {
                    continue;
                }
                let script = format!(
                    "(Get-CimInstance Win32_Process -Filter \"ProcessId = {pid}\").CommandLine"
                );
                let Ok(stdout) = runner.run(
                    "powershell",
                    &[
                        "-NoProfile".to_string(),
                        "-NonInteractive".to_string(),
                        "-Command".to_string(),
                        script,
                    ],
                ) else {
                    continue;
                };
                let cmdline = stdout.trim().to_string();
                if cmdline.is_empty() {
                    continue;
                }
                out.push(PortOccupant {
                    pid,
                    name: process_name_from_cmdline(&cmdline),
                    is_dsh: is_dsh_cmdline(&cmdline),
                    cmdline,
                });
            }
            Ok(out)
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = &runner;
            let output = std::process::Command::new("lsof")
                .args(["-ti", &format!("tcp:{port}")])
                .output();
            let Ok(output) = output else {
                return Ok(Vec::new());
            };
            let mut seen = std::collections::HashSet::new();
            let mut out = Vec::new();
            for pid in String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| line.trim().parse::<u32>().ok())
            {
                if !seen.insert(pid) {
                    continue;
                }
                let Ok(raw) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
                    continue;
                };
                let cmdline = raw
                    .split(|byte| *byte == 0)
                    .filter(|part| !part.is_empty())
                    .map(|part| String::from_utf8_lossy(part).into_owned())
                    .collect::<Vec<_>>()
                    .join(" ");
                if cmdline.is_empty() {
                    continue;
                }
                out.push(PortOccupant {
                    pid,
                    name: process_name_from_cmdline(&cmdline),
                    is_dsh: is_dsh_cmdline(&cmdline),
                    cmdline,
                });
            }
            Ok(out)
        }
    }

    fn kill(&self, pid: u32) -> Result<(), String> {
        #[cfg(target_os = "windows")]
        {
            let runner = SystemPortCommandRunner;
            runner
                .run(
                    "taskkill",
                    &["/PID".to_string(), pid.to_string(), "/F".to_string()],
                )
                .map(|_| ())
        }
        #[cfg(not(target_os = "windows"))]
        {
            let status = std::process::Command::new("kill")
                .args(["-9", &pid.to_string()])
                .status()
                .map_err(|error| format!("kill failed: {error}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("kill pid {pid} failed: {status}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type KillFn = Box<dyn Fn(u32) -> Result<(), String> + Send + Sync>;

    struct TestController {
        occupants: Vec<PortOccupant>,
        on_kill: Option<KillFn>,
    }

    impl DshPortController for TestController {
        fn occupants(&self, _port: u16) -> Result<Vec<PortOccupant>, String> {
            Ok(self.occupants.clone())
        }

        fn kill(&self, pid: u32) -> Result<(), String> {
            match &self.on_kill {
                Some(kill) => kill(pid),
                None => Ok(()),
            }
        }
    }

    fn fresh_root(tag: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("adlo_dsh_runtime-{}-{tag}", std::process::id()));
        if root.exists() {
            let _ = std::fs::remove_dir_all(&root);
        }
        root
    }

    fn free_port() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
        let port = listener.local_addr().expect("addr").port();
        drop(listener);
        port
    }

    fn occupant(pid: u32, cmdline: &str) -> PortOccupant {
        PortOccupant {
            pid,
            name: process_name_from_cmdline(cmdline),
            is_dsh: is_dsh_cmdline(cmdline),
            cmdline: cmdline.to_string(),
        }
    }

    #[test]
    fn launch_url_parser_prefers_loopback_and_handles_plain_urls() {
        let line =
            "dsh web: http://192.168.1.2:3080/?token=x (loopback http://127.0.0.1:3080/?token=x)";
        assert_eq!(
            parse_launch_url(line, 3080).as_deref(),
            Some("http://127.0.0.1:3080/?token=x")
        );
        assert_eq!(
            parse_launch_url("dsh web: <http://127.0.0.1:3080/?token=abc123>,", 3080).as_deref(),
            Some("http://127.0.0.1:3080/?token=abc123")
        );
        assert_eq!(
            parse_launch_url("listening at http://127.0.0.1:41234/?token=plain", 41234).as_deref(),
            Some("http://127.0.0.1:41234/?token=plain")
        );
        assert_eq!(
            parse_launch_url("local http://localhost:3080/?token=host", 3080).as_deref(),
            Some("http://localhost:3080/?token=host")
        );
        assert!(parse_launch_url("dsh web: startup failed", 3080).is_none());
        assert!(parse_launch_url("", 3080).is_none());
        assert!(parse_launch_url("no marker http://192.168.0.2:3080/", 3080).is_none());
        // extract_launch_url still requires the legacy marker.
        assert!(extract_launch_url("http://127.0.0.1:3080/?token=abc", "dsh web:").is_none());
        assert_eq!(
            extract_launch_url("agent web: https://127.0.0.1:4099/?auth=xyz", "agent web:")
                .as_deref(),
            Some("https://127.0.0.1:4099/?auth=xyz")
        );
    }

    #[test]
    fn loopback_url_detection_covers_bracket_ports_and_credentials() {
        for url in [
            "http://127.0.0.1:3080/",
            "http://localhost:3080/?token=x",
            "http://LOCALHOST:3080/",
            "http://[::1]:3080/",
            "http://user:pw@127.0.0.1:3080/",
        ] {
            assert!(is_loopback_url(url), "{url}");
        }
        for url in [
            "http://192.168.1.10:3080/",
            "http://example.com:3080/",
            "not a url",
        ] {
            assert!(!is_loopback_url(url), "{url}");
        }
    }

    #[test]
    fn loopback_patch_and_web_args_match_legacy_shape() {
        let args = dsh_web_args(Path::new("C:/data/loopback.patch.yml"));
        assert_eq!(
            args,
            vec![
                "--profile",
                "web",
                "--patch",
                "C:/data/loopback.patch.yml",
                "--no-open"
            ]
        );
        assert!(DSH_LOOPBACK_PATCH.contains("host: '127.0.0.1'"));
        assert!(DSH_LOOPBACK_PATCH.contains("port: 3080"));
        assert_eq!(
            redact_url_for_log("http://127.0.0.1:3080/?token=secret"),
            "http://127.0.0.1:3080/"
        );
        assert_eq!(
            redact_secret_params("dsh web: http://127.0.0.1:3080/?token=abc&x=1"),
            "dsh web: http://127.0.0.1:3080/?token=<redacted>&x=1"
        );
    }

    #[test]
    fn netstat_parse_and_occupant_classification_are_strict() {
        let text = "\
  TCP    0.0.0.0:3080           0.0.0.0:0              LISTENING       4242
  TCP    127.0.0.1:30800        0.0.0.0:0              LISTENING       9999
  TCP    [::]:3080              [::]:0                 LISTENING       4242
  TCP    127.0.0.1:3080         0.0.0.0:0              ESTABLISHED     1234
  TCP    127.0.0.1:3100         127.0.0.1:3080         ESTABLISHED     5555
";
        assert_eq!(parse_netstat_listening_pids(text, 3080), vec![4242]);

        assert_eq!(
            process_name_from_cmdline(r#""C:\Program Files\nodejs\node.exe" bin.js"#),
            "node.exe"
        );
        assert_eq!(process_name_from_cmdline("   "), "unknown");
        assert!(is_dsh_cmdline(
            "node C:/data/node_modules/@deepseek-ai/dsh/lib/bin.js --profile web"
        ));
        assert!(is_dsh_cmdline(
            r"node C:\data\node_modules\@deepseek-ai\dsh\lib\bin.js"
        ));
        assert!(!is_dsh_cmdline("node server.js"));
    }

    #[tokio::test]
    async fn ensure_loopback_patch_writes_exact_content_and_rewrites_on_change() {
        let root = fresh_root("patch");
        let path = ensure_loopback_patch(&root).await.expect("patch");
        assert_eq!(path, root.join("loopback.patch.yml"));
        assert_eq!(
            std::fs::read_to_string(&path).expect("read patch"),
            DSH_LOOPBACK_PATCH
        );
        std::fs::write(&path, "stale").unwrap();
        let same = ensure_loopback_patch(&root).await.expect("rewrite");
        assert_eq!(same, path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DSH_LOOPBACK_PATCH);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn open_rejects_occupied_port_without_killing() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().unwrap().port();
        let killed = Arc::new(AtomicBool::new(false));
        let killed_flag = Arc::clone(&killed);
        let controller = TestController {
            occupants: vec![occupant(42, "node server.js")],
            on_kill: Some(Box::new(move |_| {
                killed_flag.store(true, Ordering::SeqCst);
                Ok(())
            })),
        };
        let runtime = DshRuntime::new(
            DshRuntimeOptions::new(fresh_root("conflict"))
                .with_port(port)
                .with_version_source(VersionSourceMode::Host)
                .with_controller(Arc::new(controller)),
        );
        let outcome = runtime.open(false).await.expect("open result");
        match outcome {
            DshOpenOutcome::PortOccupied(info) => {
                assert_eq!(info.port, port);
                assert_eq!(info.processes.len(), 1);
                assert_eq!(info.processes[0].pid, 42);
                assert_eq!(info.processes[0].name, "node");
                assert!(!info.processes[0].is_dsh);
            }
            other => panic!("expected port_occupied, got {other:?}"),
        }
        assert!(!killed.load(Ordering::SeqCst), "reject must never kill");
        drop(listener);
        assert!(runtime.status().await.running.is_none());
    }

    #[tokio::test]
    async fn missing_source_is_a_truthful_not_found_error() {
        let root = fresh_root("missing");
        let port = free_port();
        let runtime = DshRuntime::new(
            DshRuntimeOptions::new(&root)
                .with_port(port)
                .with_version_source(VersionSourceMode::Host)
                .with_controller(Arc::new(TestController {
                    occupants: Vec::new(),
                    on_kill: None,
                })),
        );
        let error = runtime.open(false).await.expect_err("no source");
        assert!(matches!(error, HarnessError::NotFound(_)), "{error:?}");
        let status = runtime.status().await;
        assert!(status.running.is_none());
        assert!(!status.starting);
        let restart = runtime.restart(false).await.expect("restart no source");
        assert!(!restart.restarted);
        assert!(restart.url.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn spawn_failure_is_reported_truthfully() {
        let root = fresh_root("spawnfail");
        let port = free_port();
        let runtime = DshRuntime::new(
            DshRuntimeOptions::new(&root)
                .with_port(port)
                .with_timeout(Duration::from_millis(500))
                .with_command(DshCommandSpec {
                    program: "adlo-definitely-missing-dsh-binary".to_string(),
                    args: Vec::new(),
                    source: "test".to_string(),
                    version: None,
                }),
        );
        let error = runtime.open(false).await.expect_err("spawn fails");
        assert!(matches!(error, HarnessError::Io(_)), "{error:?}");
        let status = runtime.status().await;
        assert!(!status.starting);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    fn fake_dsh_command(script: &Path, port: u16, token: &str) -> DshCommandSpec {
        DshCommandSpec {
            program: "powershell".to_string(),
            args: vec![
                "-NoProfile".to_string(),
                "-ExecutionPolicy".to_string(),
                "Bypass".to_string(),
                "-File".to_string(),
                script.to_string_lossy().into_owned(),
                "-Port".to_string(),
                port.to_string(),
                "-Token".to_string(),
                token.to_string(),
            ],
            source: "test".to_string(),
            version: Some("0.2.0-test".to_string()),
        }
    }

    #[cfg(windows)]
    fn write_fake_script(root: &Path) -> PathBuf {
        std::fs::create_dir_all(root).unwrap();
        let script = root.join("fake_dsh.ps1");
        std::fs::write(
            &script,
            r#"param([int]$Port = 3080, [string]$Token = "test-token")
$listener = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, $Port)
$listener.Start()
Write-Output ("dsh web: http://127.0.0.1:{0}/?token={1}" -f $Port, $Token)
Start-Sleep -Seconds 120
"#,
        )
        .unwrap();
        script
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn fake_process_open_status_restart_and_stop_lifecycle() {
        let root = fresh_root("lifecycle");
        let port = free_port();
        let script = write_fake_script(&root);
        let runtime = DshRuntime::new(
            DshRuntimeOptions::new(&root)
                .with_port(port)
                .with_timeout(Duration::from_secs(20))
                .with_command(fake_dsh_command(&script, port, "token-a")),
        );
        let opened = runtime.open(false).await.expect("open fake dsh");
        let url = match opened {
            DshOpenOutcome::Opened { url } => url,
            other => panic!("expected opened, got {other:?}"),
        };
        assert_eq!(url, format!("http://127.0.0.1:{port}/?token=token-a"));

        let status = runtime.status().await;
        let running = status.running.expect("running after open");
        assert!(running.managed);
        assert_eq!(running.port, port);
        assert_eq!(running.source, "test");
        assert_eq!(running.version.as_deref(), Some("0.2.0-test"));
        assert_eq!(running.url, url);
        assert!(!status.starting);

        // Fast path reuses the managed process and URL.
        let again = runtime.open(false).await.expect("reuse");
        assert_eq!(again, DshOpenOutcome::Opened { url: url.clone() });
        let first_pid = runtime.managed_pid().await.expect("pid");

        let restarted = runtime.restart(false).await.expect("restart");
        assert!(restarted.restarted);
        assert_eq!(restarted.url.as_deref(), Some(url.as_str()));
        let second_pid = runtime.managed_pid().await.expect("pid after restart");
        assert_ne!(first_pid, second_pid, "restart must kill and respawn");
        assert!(runtime.status().await.running.is_some());

        runtime.stop().await;
        assert!(runtime.managed_pid().await.is_none());
        assert!(
            runtime.status().await.running.is_none(),
            "port should be released after stop"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn force_open_kills_confirmed_occupant_then_spawns() {
        let root = fresh_root("force");
        let port = free_port();
        let script = write_fake_script(&root);
        let external = Arc::new(StdMutex::new(Some(
            std::net::TcpListener::bind(("127.0.0.1", port)).expect("bind external"),
        )));
        let external_for_kill = Arc::clone(&external);
        let controller = TestController {
            occupants: vec![occupant(77, "node unrelated-server.js")],
            on_kill: Some(Box::new(move |pid| {
                assert_eq!(pid, 77);
                external_for_kill.lock().unwrap().take();
                Ok(())
            })),
        };
        let runtime = DshRuntime::new(
            DshRuntimeOptions::new(&root)
                .with_port(port)
                .with_timeout(Duration::from_secs(20))
                .with_command(fake_dsh_command(&script, port, "force-token"))
                .with_controller(Arc::new(controller)),
        );
        let opened = runtime.open(true).await.expect("force open");
        match opened {
            DshOpenOutcome::Opened { url } => {
                assert_eq!(url, format!("http://127.0.0.1:{port}/?token=force-token"));
            }
            other => panic!("expected opened after force, got {other:?}"),
        }
        assert!(runtime.status().await.running.is_some());
        runtime.stop().await;
        let _ = std::fs::remove_dir_all(&root);
    }
}
