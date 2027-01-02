//! Server-owned browser runtime supervising the CEF OSR engine sidecar.
//!
//! R5a scope: resolve/spawn `adlo-browser-engine`, speak its newline-JSON
//! local-socket protocol, map string browser tab ids to engine numeric ids,
//! decode `cpu_frame` BGRA payloads once into RGBA, retain only the latest
//! frame per tab, and report real unavailable errors when CEF/engine is
//! missing. Nothing here requires CEF headers or the `cef` feature at compile
//! time; tests use a fake local-socket engine.

mod downloads;
mod favicon;
mod runtime_core;
mod runtime_input;
mod runtime_io;
use runtime_io::*;
mod suspend;
mod wire;

#[cfg(test)]
mod suspend_tests;
#[cfg(test)]
mod tests;

pub use downloads::{DownloadOpenKind, MAX_DOWNLOAD_HISTORY, system_download_dir};

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use adlo_protocol::{
    BrowserClipboardAction, BrowserClipboardInput, BrowserCreateTabRequest, BrowserDownloadRecord,
    BrowserDownloadSettings, BrowserDownloadSettingsRequest, BrowserDownloadState,
    BrowserFocusInput, BrowserFrameMeta, BrowserImeAction, BrowserImeInput, BrowserKeyAction,
    BrowserKeyInput, BrowserModifiers, BrowserPointerAction, BrowserPointerButton,
    BrowserPointerInput, BrowserReorderTabsRequest, BrowserResizeRequest, BrowserScriptInput,
    BrowserState, BrowserTab, BrowserWheelInput, EnvStatusKind, Preferences,
};
use serde_json::Value;

use downloads::DownloadStore;

use crate::environment::EnvContext;

const DEFAULT_WIDTH_PT: f32 = 800.0;
const DEFAULT_HEIGHT_PT: f32 = 600.0;
const DEFAULT_SCALE: f32 = 1.0;
const WINDOWS_CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(windows)]
use uds_windows::UnixStream;

/// Error kinds mapped to protocol error codes by the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserErrorKind {
    InvalidRequest,
    NotFound,
    Unavailable,
    Internal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserError {
    pub kind: BrowserErrorKind,
    pub message: String,
}

impl BrowserError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self {
            kind: BrowserErrorKind::InvalidRequest,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            kind: BrowserErrorKind::NotFound,
            message: message.into(),
        }
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self {
            kind: BrowserErrorKind::Unavailable,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            kind: BrowserErrorKind::Internal,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for BrowserError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for BrowserError {}

/// Runtime events emitted to the server's event broadcaster.
#[derive(Clone, Debug, PartialEq)]
pub enum BrowserEvent {
    StateChanged(BrowserState),
    TabUpdated(BrowserTab),
    TabClosed { tab_id: String },
    FrameUpdated(BrowserFrameMeta),
    DownloadUpdated(BrowserDownloadRecord),
    DownloadsChanged(Vec<BrowserDownloadRecord>),
    CopiedText { tab_id: String, text: String },
}

type EventSink = Arc<dyn Fn(BrowserEvent) + Send + Sync>;
type DownloadOpener = Arc<dyn Fn(DownloadOpenKind, &Path) -> Result<(), String> + Send + Sync>;

/// Platform opener used for download open/reveal actions. Tests and headless
/// checks can inject a recorder instead of launching external apps.
fn system_download_opener(kind: DownloadOpenKind, path: &Path) -> Result<(), String> {
    let path_text = path.to_string_lossy().to_string();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = match kind {
            DownloadOpenKind::OpenFile | DownloadOpenKind::OpenFolder => {
                let mut command = Command::new("explorer.exe");
                command.arg(&path_text);
                command
            }
            DownloadOpenKind::RevealFile => {
                let mut command = Command::new("explorer.exe");
                command.arg(format!("/select,{path_text}"));
                command
            }
        };
        command.creation_flags(WINDOWS_CREATE_NO_WINDOW);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("launch system opener: {error}"))
    }
    #[cfg(target_os = "macos")]
    {
        let mut command = Command::new("open");
        match kind {
            DownloadOpenKind::OpenFile | DownloadOpenKind::OpenFolder => {
                command.arg(&path_text);
            }
            DownloadOpenKind::RevealFile => {
                command.arg("-R").arg(&path_text);
            }
        }
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("launch system opener: {error}"))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let mut command = Command::new("xdg-open");
        match kind {
            DownloadOpenKind::OpenFile | DownloadOpenKind::OpenFolder => {
                command.arg(&path_text);
            }
            DownloadOpenKind::RevealFile => {
                if let Some(parent) = path.parent() {
                    command.arg(parent);
                } else {
                    command.arg(&path_text);
                }
            }
        }
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("launch system opener: {error}"))
    }
}

fn open_kind_label(kind: DownloadOpenKind) -> &'static str {
    match kind {
        DownloadOpenKind::OpenFile => "open",
        DownloadOpenKind::RevealFile => "reveal",
        DownloadOpenKind::OpenFolder => "open-folder",
    }
}

/// How the runtime should obtain an engine connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserLaunch {
    Spawn { binary: PathBuf },
    Connect { socket_path: PathBuf },
}

/// Runtime configuration. Tests can override socket/profile/timeouts.
#[derive(Clone, Debug)]
pub struct BrowserRuntimeConfig {
    pub data_dir: PathBuf,
    pub socket_path: PathBuf,
    pub profile_dir: PathBuf,
    pub connect_timeout: Duration,
    pub connect_retry_interval: Duration,
}

impl BrowserRuntimeConfig {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        let root = data_dir.join("browser");
        Self {
            socket_path: root.join("engine.sock"),
            profile_dir: root.join("profile"),
            data_dir,
            connect_timeout: Duration::from_secs(5),
            connect_retry_interval: Duration::from_millis(50),
        }
    }

    pub fn with_socket_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.socket_path = path.into();
        self
    }

    pub fn with_profile_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.profile_dir = path.into();
        self
    }

    pub fn with_timeouts(mut self, timeout: Duration, retry: Duration) -> Self {
        self.connect_timeout = timeout;
        self.connect_retry_interval = retry;
        self
    }
}

/// A decoded RGBA frame retained as the latest frame for one tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserFrame {
    pub tab_id: String,
    pub frame_id: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum LifecyclePhase {
    Stopped,
    Ready,
    Failed,
}

struct Lifecycle {
    phase: LifecyclePhase,
    child: Option<Child>,
    owns_socket: bool,
}

#[derive(Default)]
struct Core {
    connected: bool,
    engine_version: Option<String>,
    error: Option<String>,
    tabs: Vec<BrowserTab>,
    active_tab_id: Option<String>,
    frames: HashMap<String, Arc<BrowserFrame>>,
    next_logical_id: u64,
    next_engine_id: u64,
    engine_to_logical: HashMap<u64, String>,
    /// Logical tab ids whose CEF browser is closed but metadata is kept.
    suspended: BTreeSet<String>,
    /// Last time each logical tab was active (or protected).
    last_active: BTreeMap<String, Instant>,
}

impl Core {
    fn snapshot(&self) -> BrowserState {
        BrowserState {
            connected: self.connected,
            engine_version: self.engine_version.clone(),
            error: self.error.clone(),
            tabs: self.tabs.clone(),
            active_tab_id: self.active_tab_id.clone(),
        }
    }

    fn find(&self, id: &str) -> Option<&BrowserTab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    fn find_mut(&mut self, id: &str) -> Option<&mut BrowserTab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    fn reset_session(&mut self) {
        self.tabs.clear();
        self.active_tab_id = None;
        self.frames.clear();
        self.engine_to_logical.clear();
        self.suspended.clear();
        self.last_active.clear();
        self.next_engine_id = 0;
        self.connected = false;
        self.engine_version = None;
    }

    fn remove_engine_tab(&mut self, engine_id: u64) -> Option<BrowserTab> {
        let logical = self.engine_to_logical.remove(&engine_id)?;
        let position = self.tabs.iter().position(|tab| tab.id == logical)?;
        let removed = self.tabs.remove(position);
        self.frames.remove(&removed.id);
        self.suspended.remove(&removed.id);
        self.last_active.remove(&removed.id);
        if self.active_tab_id.as_deref() == Some(removed.id.as_str()) {
            self.active_tab_id = self.tabs.last().map(|tab| tab.id.clone());
        }
        Some(removed)
    }
}

struct Shared {
    config: BrowserRuntimeConfig,
    core: Mutex<Core>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    sink: Mutex<Option<EventSink>>,
    lifecycle: Mutex<Lifecycle>,
    downloads: Mutex<DownloadStore>,
    opener: Mutex<Option<DownloadOpener>>,
    favicons: Mutex<favicon::FaviconStore>,
    suspend_policy: Mutex<suspend::SuspendPolicy>,
}

impl Shared {
    fn emit(&self, event: BrowserEvent) {
        let sink = match self.sink.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => None,
        };
        if let Some(sink) = sink {
            sink(event);
        }
    }

    fn state(&self) -> BrowserState {
        match self.core.lock() {
            Ok(core) => core.snapshot(),
            Err(_) => BrowserState {
                connected: false,
                error: Some("browser runtime lock poisoned".into()),
                ..BrowserState::default()
            },
        }
    }

    fn unavailable_error(&self) -> BrowserError {
        match self.core.lock() {
            Ok(core) => {
                let message = core
                    .error
                    .clone()
                    .unwrap_or_else(|| "browser engine is not connected".into());
                BrowserError::unavailable(message)
            }
            Err(_) => BrowserError::unavailable("browser runtime lock poisoned"),
        }
    }

    fn set_unavailable(&self, message: String) {
        let snapshot = match self.core.lock() {
            Ok(mut core) => {
                core.connected = false;
                core.error = Some(message);
                core.snapshot()
            }
            Err(_) => return,
        };
        self.emit(BrowserEvent::StateChanged(snapshot));
    }

    fn mark_disconnected(&self, message: String) {
        let snapshot = match self.core.lock() {
            Ok(mut core) => {
                if !core.connected && core.error.is_some() {
                    return;
                }
                core.connected = false;
                core.error = Some(message);
                core.snapshot()
            }
            Err(_) => return,
        };
        if let Ok(mut writer) = self.writer.lock() {
            *writer = None;
        }
        self.emit(BrowserEvent::StateChanged(snapshot));
    }

    fn write_raw(&self, message: &Value) -> Result<(), String> {
        let line = wire::encode_line(message)?;
        let mut guard = self
            .writer
            .lock()
            .map_err(|_| "browser writer lock poisoned".to_string())?;
        let writer = guard
            .as_mut()
            .ok_or_else(|| "browser engine is not connected".to_string())?;
        writer
            .write_all(line.as_bytes())
            .and_then(|_| writer.flush())
            .map_err(|error| error.to_string())
    }

    fn send_host(&self, message: &Value) -> Result<(), BrowserError> {
        let connected = match self.core.lock() {
            Ok(core) => core.connected,
            Err(_) => return Err(BrowserError::internal("browser runtime lock poisoned")),
        };
        if !connected {
            return Err(self.unavailable_error());
        }
        match self.write_raw(message) {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = format!("browser engine write failed: {error}");
                self.mark_disconnected(message.clone());
                Err(BrowserError::unavailable(message))
            }
        }
    }

    fn shutdown(&self) {
        let Ok(mut lifecycle) = self.lifecycle.lock() else {
            return;
        };
        if let Ok(mut writer) = self.writer.lock() {
            if let Some(writer) = writer.as_mut() {
                if let Ok(line) = wire::encode_line(&wire::shutdown_message()) {
                    let _ = writer.write_all(line.as_bytes());
                    let _ = writer.flush();
                }
            }
            *writer = None;
        }
        if let Some(mut child) = lifecycle.child.take() {
            kill_process_tree(&mut child);
        }
        if lifecycle.owns_socket {
            let _ = fs::remove_file(&self.config.socket_path);
            lifecycle.owns_socket = false;
        }
        lifecycle.phase = LifecyclePhase::Stopped;
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // Drop runs when the last runtime clone is gone; free the child tree.
        let Ok(mut lifecycle) = self.lifecycle.lock() else {
            return;
        };
        if let Ok(writer) = self.writer.get_mut() {
            *writer = None;
        }
        if let Some(mut child) = lifecycle.child.take() {
            kill_process_tree(&mut child);
        }
        if lifecycle.owns_socket {
            let _ = fs::remove_file(&self.config.socket_path);
        }
    }
}

/// Handle to the shared browser runtime. Clone is cheap.
#[derive(Clone)]
pub struct BrowserRuntime {
    shared: Arc<Shared>,
}

fn validate_size(width_pt: f32, height_pt: f32) -> Result<(), BrowserError> {
    if !width_pt.is_finite() || !height_pt.is_finite() || width_pt <= 0.0 || height_pt <= 0.0 {
        return Err(BrowserError::invalid(
            "widthPt and heightPt must be positive finite numbers",
        ));
    }
    Ok(())
}

fn validate_scale(scale: f32) -> Result<(), BrowserError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(BrowserError::invalid(
            "scale must be a positive finite number",
        ));
    }
    Ok(())
}

fn validate_point(x: f32, y: f32) -> Result<(), BrowserError> {
    if !x.is_finite() || !y.is_finite() || x < 0.0 || y < 0.0 {
        return Err(BrowserError::invalid(
            "x and y must be finite non-negative viewport coordinates",
        ));
    }
    Ok(())
}

fn mods_bits(modifiers: BrowserModifiers) -> u8 {
    let mut bits = 0u8;
    if modifiers.shift {
        bits |= 1;
    }
    if modifiers.ctrl {
        bits |= 2;
    }
    if modifiers.alt {
        bits |= 4;
    }
    if modifiers.super_key {
        bits |= 8;
    }
    bits
}

fn named_key_name(key: &str) -> Option<String> {
    if key.is_empty() {
        return None;
    }
    let lower = key.to_ascii_lowercase();
    const NAMED: &[&str] = &[
        "backspace",
        "tab",
        "enter",
        "return",
        "escape",
        "esc",
        "space",
        "pageup",
        "pagedown",
        "end",
        "home",
        "arrowleft",
        "left",
        "arrowup",
        "up",
        "arrowright",
        "right",
        "arrowdown",
        "down",
        "delete",
        "insert",
    ];
    if NAMED.contains(&lower.as_str()) {
        return Some(lower);
    }
    if lower.len() > 1
        && lower
            .strip_prefix('f')
            .is_some_and(|rest| rest.parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)))
    {
        return Some(lower);
    }
    None
}

/// Resolve how to launch/connect the browser engine from process environment
/// overrides or the current CEF environment configuration.
///
/// Precedence:
/// 1. `ADLO_BROWSER_SOCKET` — connect to an already listening engine socket.
/// 2. `ADLO_BROWSER_ENGINE` — spawn an explicit engine binary (file or CEF
///    distribution directory).
/// 3. Effective CEF distribution from preferences/custom paths/`EnvContext`;
///    the binary is `Adlo Browser Engine/adlo-browser-engine[.exe]`.
pub fn resolve_browser_launch(
    data_dir: &Path,
    preferences: &Preferences,
    custom_paths: &BTreeMap<String, String>,
    ctx: &EnvContext,
) -> Result<BrowserLaunch, String> {
    resolve_browser_launch_with_env(data_dir, preferences, custom_paths, ctx, |key| {
        std::env::var_os(key)
    })
}

fn resolve_browser_launch_with_env<F>(
    data_dir: &Path,
    preferences: &Preferences,
    custom_paths: &BTreeMap<String, String>,
    ctx: &EnvContext,
    env: F,
) -> Result<BrowserLaunch, String>
where
    F: Fn(&str) -> Option<OsString>,
{
    if let Some(socket) = env("ADLO_BROWSER_SOCKET").filter(|value| !value.is_empty()) {
        return Ok(BrowserLaunch::Connect {
            socket_path: PathBuf::from(socket),
        });
    }
    if let Some(engine) = env("ADLO_BROWSER_ENGINE").filter(|value| !value.is_empty()) {
        let path = PathBuf::from(engine);
        let binary = resolve_engine_binary_in(&path).ok_or_else(|| {
            format!(
                "ADLO_BROWSER_ENGINE does not point to an adlo-browser-engine binary: {}",
                path.display()
            )
        })?;
        return Ok(BrowserLaunch::Spawn { binary });
    }

    let Some(cef_spec) = adlo_domain::environment::spec("cef") else {
        return Err("CEF dependency descriptor is missing".into());
    };
    let mode = preferences
        .env_sources
        .get("cef")
        .copied()
        .unwrap_or_default();
    let custom = custom_paths.get("cef").map(String::as_str);
    let status = crate::environment::probe_dep(cef_spec, mode, custom, data_dir, ctx);
    if status.status != EnvStatusKind::Ready {
        let detail = status
            .error
            .unwrap_or_else(|| format!("CEF status is {:?}", status.status));
        return Err(format!("CEF unavailable: {detail}"));
    }
    let root = status
        .path
        .ok_or_else(|| "CEF unavailable: effective distribution path is missing".to_string())?;
    let path = PathBuf::from(root);
    let binary = resolve_engine_binary_in(&path).ok_or_else(|| {
        format!(
            "CEF distribution is missing Adlo Browser Engine engine binary: {}",
            path.display()
        )
    })?;
    Ok(BrowserLaunch::Spawn { binary })
}

fn engine_binary_name() -> &'static OsStr {
    if cfg!(windows) {
        OsStr::new("adlo-browser-engine.exe")
    } else {
        OsStr::new("adlo-browser-engine")
    }
}

fn resolve_engine_binary_in(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    if path.is_dir() {
        let nested = path.join("Adlo Browser Engine").join(engine_binary_name());
        if nested.is_file() {
            return Some(nested);
        }
        let direct = path.join(engine_binary_name());
        if direct.is_file() {
            return Some(direct);
        }
    }
    None
}

#[cfg(windows)]
fn kill_process_tree(child: &mut Child) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("taskkill")
        .arg("/PID")
        .arg(child.id().to_string())
        .arg("/T")
        .arg("/F")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(WINDOWS_CREATE_NO_WINDOW)
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(not(windows))]
fn kill_process_tree(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}
