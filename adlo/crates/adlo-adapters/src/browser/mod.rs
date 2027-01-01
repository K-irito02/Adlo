//! Server-owned browser runtime supervising the CEF OSR engine sidecar.
//!
//! R5a scope: resolve/spawn `adlo-browser-engine`, speak its newline-JSON
//! local-socket protocol, map string browser tab ids to engine numeric ids,
//! decode `cpu_frame` BGRA payloads once into RGBA, retain only the latest
//! frame per tab, and report real unavailable errors when CEF/engine is
//! missing. Nothing here requires CEF headers or the `cef` feature at compile
//! time; tests use a fake local-socket engine.

mod downloads;
mod wire;

pub use downloads::{DownloadOpenKind, MAX_DOWNLOAD_HISTORY, system_download_dir};

use std::collections::{BTreeMap, HashMap};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use adlo_protocol::{
    BrowserCreateTabRequest, BrowserDownloadRecord, BrowserDownloadSettings,
    BrowserDownloadSettingsRequest, BrowserDownloadState, BrowserFocusInput, BrowserFrameMeta,
    BrowserImeAction, BrowserImeInput, BrowserKeyAction, BrowserKeyInput, BrowserModifiers,
    BrowserPointerAction, BrowserPointerButton, BrowserPointerInput, BrowserResizeRequest,
    BrowserState, BrowserTab, BrowserWheelInput, EnvStatusKind, Preferences,
};
use serde_json::Value;

use downloads::{DownloadStore, unsupported_control_error};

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
        self.next_engine_id = 0;
        self.connected = false;
        self.engine_version = None;
    }

    fn remove_engine_tab(&mut self, engine_id: u64) -> Option<BrowserTab> {
        let logical = self.engine_to_logical.remove(&engine_id)?;
        let position = self.tabs.iter().position(|tab| tab.id == logical)?;
        let removed = self.tabs.remove(position);
        self.frames.remove(&removed.id);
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

impl BrowserRuntime {
    pub fn new(config: BrowserRuntimeConfig) -> Self {
        let downloads_path = config.data_dir.join("browser").join("downloads.json");
        let downloads = DownloadStore::load(downloads_path);
        let opener = std::env::var_os("ADLO_BROWSER_DOWNLOAD_OPENER_LOG")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .map(|log_path| {
                let opener: DownloadOpener = Arc::new(move |kind, path| {
                    let line = format!("{}\t{}\n", open_kind_label(kind), path.to_string_lossy());
                    if let Some(parent) = log_path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    use std::io::Write as _;
                    let mut file = fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&log_path)
                        .map_err(|error| format!("open download opener log: {error}"))?;
                    file.write_all(line.as_bytes())
                        .map_err(|error| format!("write download opener log: {error}"))
                });
                opener
            });
        Self {
            shared: Arc::new(Shared {
                config,
                core: Mutex::new(Core::default()),
                writer: Mutex::new(None),
                sink: Mutex::new(None),
                lifecycle: Mutex::new(Lifecycle {
                    phase: LifecyclePhase::Stopped,
                    child: None,
                    owns_socket: false,
                }),
                downloads: Mutex::new(downloads),
                opener: Mutex::new(opener),
            }),
        }
    }

    /// Install the event callback. Called from route threads and the reader
    /// thread; the server broadcasts these events on `/api/v1/events`.
    pub fn set_event_sink<F>(&self, sink: F)
    where
        F: Fn(BrowserEvent) + Send + Sync + 'static,
    {
        if let Ok(mut guard) = self.shared.sink.lock() {
            *guard = Some(Arc::new(sink));
        }
    }

    /// Replace the external opener used by download open/reveal actions.
    pub fn set_download_opener<F>(&self, opener: F)
    where
        F: Fn(DownloadOpenKind, &Path) -> Result<(), String> + Send + Sync + 'static,
    {
        if let Ok(mut guard) = self.shared.opener.lock() {
            *guard = Some(Arc::new(opener));
        }
    }

    pub fn state(&self) -> BrowserState {
        self.shared.state()
    }

    /// Lazily resolve and connect/start the engine. `resolve` is only invoked
    /// when the runtime is not connected and has not failed permanently.
    pub fn ensure_started<F>(&self, resolve: F) -> BrowserState
    where
        F: FnOnce() -> Result<BrowserLaunch, String>,
    {
        let mut lifecycle = match self.shared.lifecycle.lock() {
            Ok(guard) => guard,
            Err(_) => return self.shared.state(),
        };
        {
            let connected = self
                .shared
                .core
                .lock()
                .map(|core| core.connected)
                .unwrap_or(false);
            if connected {
                drop(lifecycle);
                return self.shared.state();
            }
        }
        if lifecycle.phase == LifecyclePhase::Failed {
            drop(lifecycle);
            return self.shared.state();
        }

        // Tear down any previous engine before reconnecting/restarting.
        self.teardown(&mut lifecycle);
        if let Ok(mut core) = self.shared.core.lock() {
            core.reset_session();
        }
        if let Ok(mut downloads) = self.shared.downloads.lock() {
            downloads.clear_live_mappings();
        }
        lifecycle.phase = LifecyclePhase::Stopped;

        let launch = match resolve() {
            Ok(launch) => launch,
            Err(message) => {
                lifecycle.phase = LifecyclePhase::Failed;
                self.shared.set_unavailable(message);
                drop(lifecycle);
                return self.shared.state();
            }
        };

        if let Err(message) = self.start_locked(&mut lifecycle, launch) {
            self.teardown(&mut lifecycle);
            if let Ok(mut core) = self.shared.core.lock() {
                core.reset_session();
            }
            lifecycle.phase = LifecyclePhase::Failed;
            self.shared.set_unavailable(message);
            drop(lifecycle);
            return self.shared.state();
        }
        lifecycle.phase = LifecyclePhase::Ready;
        drop(lifecycle);
        self.shared.state()
    }

    fn teardown(&self, lifecycle: &mut Lifecycle) {
        if let Ok(mut writer) = self.shared.writer.lock() {
            *writer = None;
        }
        if let Some(mut child) = lifecycle.child.take() {
            kill_process_tree(&mut child);
        }
        if lifecycle.owns_socket {
            let _ = fs::remove_file(&self.shared.config.socket_path);
            lifecycle.owns_socket = false;
        }
    }

    fn start_locked(&self, lifecycle: &mut Lifecycle, launch: BrowserLaunch) -> Result<(), String> {
        let (stream, owns_socket) = match launch {
            BrowserLaunch::Connect { socket_path } => {
                let stream = self.connect_socket(&socket_path, None)?;
                (stream, false)
            }
            BrowserLaunch::Spawn { binary } => {
                if let Some(parent) = self.shared.config.socket_path.parent() {
                    fs::create_dir_all(parent).map_err(|error| {
                        format!(
                            "create browser socket directory {}: {error}",
                            parent.display()
                        )
                    })?;
                }
                fs::create_dir_all(&self.shared.config.profile_dir).map_err(|error| {
                    format!(
                        "create browser profile directory {}: {error}",
                        self.shared.config.profile_dir.display()
                    )
                })?;
                let _ = fs::remove_file(&self.shared.config.socket_path);
                let mut command = Command::new(&binary);
                command
                    .arg("--listen")
                    .arg(&self.shared.config.socket_path)
                    .arg("--profile")
                    .arg(&self.shared.config.profile_dir)
                    .env("ADLO_CEF_SOFTWARE", "1")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    command.creation_flags(WINDOWS_CREATE_NO_WINDOW);
                }
                let child = command.spawn().map_err(|error| {
                    format!("spawn browser engine {}: {error}", binary.display())
                })?;
                lifecycle.child = Some(child);
                lifecycle.owns_socket = true;
                let stream =
                    self.connect_socket(&self.shared.config.socket_path, Some(lifecycle))?;
                (stream, true)
            }
        };
        lifecycle.owns_socket = owns_socket;

        let reader_stream = stream
            .try_clone()
            .map_err(|error| format!("clone browser engine socket: {error}"))?;
        let writer: Box<dyn Write + Send> = Box::new(stream);
        {
            let mut guard = self
                .shared
                .writer
                .lock()
                .map_err(|_| "browser writer lock poisoned".to_string())?;
            *guard = Some(writer);
        }

        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let shared = Arc::clone(&self.shared);
        thread::Builder::new()
            .name("adlo-browser-engine-reader".into())
            .spawn(move || reader_loop(shared, reader_stream, ready_tx))
            .map_err(|error| format!("spawn browser reader thread: {error}"))?;

        self.shared
            .write_raw(&wire::hello_message(std::process::id()))
            .map_err(|error| format!("write browser hello: {error}"))?;

        match ready_rx.recv_timeout(self.shared.config.connect_timeout) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(message)) => Err(message),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                Err("timed out waiting for browser engine ready".into())
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                Err("browser engine closed the socket during handshake".into())
            }
        }
    }

    fn connect_socket(
        &self,
        socket_path: &Path,
        lifecycle: Option<&mut Lifecycle>,
    ) -> Result<UnixStream, String> {
        let deadline = Instant::now() + self.shared.config.connect_timeout;
        let mut lifecycle = lifecycle;
        loop {
            let last_error = match UnixStream::connect(socket_path) {
                Ok(stream) => return Ok(stream),
                Err(error) => error.to_string(),
            };
            if let Some(lifecycle) = lifecycle.as_deref_mut() {
                if let Some(child) = lifecycle.child.as_mut() {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            return Err(format!(
                                "browser engine exited before its socket was ready: {status}"
                            ));
                        }
                        Ok(None) => {}
                        Err(error) => {
                            return Err(format!("inspect browser engine process: {error}"));
                        }
                    }
                }
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "timed out connecting to browser engine socket {}: {last_error}",
                    socket_path.display()
                ));
            }
            thread::sleep(self.shared.config.connect_retry_interval);
        }
    }

    pub fn shutdown(&self) {
        self.shared.shutdown();
    }

    pub fn create_tab(
        &self,
        request: &BrowserCreateTabRequest,
    ) -> Result<BrowserTab, BrowserError> {
        let width_pt = request.width_pt.unwrap_or(DEFAULT_WIDTH_PT);
        let height_pt = request.height_pt.unwrap_or(DEFAULT_HEIGHT_PT);
        let scale = request.scale.unwrap_or(DEFAULT_SCALE);
        validate_size(width_pt, height_pt)?;
        validate_scale(scale)?;
        let url = request
            .url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("about:blank")
            .to_string();

        let (tab, engine_id, previous_active) = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            if !core.connected {
                let message = core
                    .error
                    .clone()
                    .unwrap_or_else(|| "browser engine is not connected".into());
                return Err(BrowserError::unavailable(message));
            }
            let previous_active = core.active_tab_id.clone();
            core.next_logical_id += 1;
            core.next_engine_id += 1;
            let logical = format!("browser-{}", core.next_logical_id);
            let engine_id = core.next_engine_id;
            let tab = BrowserTab {
                id: logical.clone(),
                engine_id: Some(engine_id),
                url,
                title: String::new(),
                loading: false,
                can_go_back: false,
                can_go_forward: false,
                width_pt,
                height_pt,
                scale,
            };
            core.tabs.push(tab.clone());
            core.engine_to_logical.insert(engine_id, logical.clone());
            core.active_tab_id = Some(logical);
            (tab, engine_id, previous_active)
        };

        let message = wire::open_tab_message(engine_id, &tab.url, width_pt, height_pt, scale, true);
        if let Err(error) = self.shared.send_host(&message) {
            if let Ok(mut core) = self.shared.core.lock() {
                if let Some(logical) = core.engine_to_logical.remove(&engine_id) {
                    core.tabs.retain(|entry| entry.id != logical);
                }
                core.frames.remove(&tab.id);
                core.active_tab_id = previous_active;
            }
            return Err(error);
        }
        self.shared.emit(BrowserEvent::TabUpdated(tab.clone()));
        self.shared
            .emit(BrowserEvent::StateChanged(self.shared.state()));
        Ok(tab)
    }

    pub fn navigate(&self, tab_id: &str, url: &str) -> Result<BrowserTab, BrowserError> {
        let url = url.trim();
        if url.is_empty() {
            return Err(BrowserError::invalid("navigate url must not be empty"));
        }
        let engine_id = self.engine_id_for(tab_id)?;
        self.shared
            .send_host(&wire::navigate_message(engine_id, url))?;
        let tab = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let Some(tab) = core.find_mut(tab_id) else {
                return Err(BrowserError::not_found(format!(
                    "browser tab not found: {tab_id}"
                )));
            };
            tab.url = url.to_string();
            tab.clone()
        };
        self.shared.emit(BrowserEvent::TabUpdated(tab.clone()));
        Ok(tab)
    }

    pub fn back(&self, tab_id: &str) -> Result<BrowserTab, BrowserError> {
        self.tab_action(tab_id, wire::back_message)
    }

    pub fn forward(&self, tab_id: &str) -> Result<BrowserTab, BrowserError> {
        self.tab_action(tab_id, wire::forward_message)
    }

    pub fn reload(&self, tab_id: &str) -> Result<BrowserTab, BrowserError> {
        self.tab_action(tab_id, wire::reload_message)
    }

    pub fn stop(&self, tab_id: &str) -> Result<BrowserTab, BrowserError> {
        self.tab_action(tab_id, wire::stop_message)
    }

    fn tab_action(
        &self,
        tab_id: &str,
        build: fn(u64) -> Value,
    ) -> Result<BrowserTab, BrowserError> {
        let engine_id = self.engine_id_for(tab_id)?;
        self.shared.send_host(&build(engine_id))?;
        let core = self
            .shared
            .core
            .lock()
            .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
        core.find(tab_id)
            .cloned()
            .ok_or_else(|| BrowserError::not_found(format!("browser tab not found: {tab_id}")))
    }

    pub fn focus(&self, tab_id: &str) -> Result<BrowserTab, BrowserError> {
        self.focus_with(tab_id, true)
    }

    /// Send page focus (`focused = true`) or blur (`focused = false`) to the engine.
    pub fn focus_input(&self, input: &BrowserFocusInput) -> Result<BrowserTab, BrowserError> {
        self.focus_with(&input.tab_id, input.focused)
    }

    fn focus_with(&self, tab_id: &str, focused: bool) -> Result<BrowserTab, BrowserError> {
        let engine_id = self.engine_id_for(tab_id)?;
        self.shared
            .send_host(&wire::focus_message(engine_id, focused))?;
        let (tab, snapshot) = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let Some(tab) = core.find(tab_id).cloned() else {
                return Err(BrowserError::not_found(format!(
                    "browser tab not found: {tab_id}"
                )));
            };
            let snapshot = if focused {
                core.active_tab_id = Some(tab_id.to_string());
                Some(core.snapshot())
            } else {
                None
            };
            (tab, snapshot)
        };
        if let Some(snapshot) = snapshot {
            self.shared.emit(BrowserEvent::StateChanged(snapshot));
        }
        Ok(tab)
    }

    /// Forward one page pointer event (move/down/up/leave) to the engine.
    pub fn pointer(&self, input: &BrowserPointerInput) -> Result<bool, BrowserError> {
        validate_point(input.x, input.y)?;
        let engine_id = self.engine_id_for(&input.tab_id)?;
        let mods = mods_bits(input.modifiers);
        let message = match input.action {
            BrowserPointerAction::Move => {
                wire::mouse_move_message(engine_id, input.x, input.y, mods, false)
            }
            BrowserPointerAction::Leave => {
                wire::mouse_move_message(engine_id, input.x, input.y, mods, true)
            }
            BrowserPointerAction::Down | BrowserPointerAction::Up => {
                let button = match input.button {
                    BrowserPointerButton::Left => "primary",
                    BrowserPointerButton::Middle => "middle",
                    BrowserPointerButton::Right => "secondary",
                };
                let clicks = input.click_count.max(1);
                let up = matches!(input.action, BrowserPointerAction::Up);
                wire::mouse_button_message(engine_id, input.x, input.y, button, up, clicks, mods)
            }
        };
        self.shared.send_host(&message)?;
        Ok(true)
    }

    /// Forward one page wheel event to the engine.
    pub fn wheel(&self, input: &BrowserWheelInput) -> Result<bool, BrowserError> {
        validate_point(input.x, input.y)?;
        if !input.delta_x.is_finite() || !input.delta_y.is_finite() {
            return Err(BrowserError::invalid(
                "deltaX and deltaY must be finite numbers",
            ));
        }
        let engine_id = self.engine_id_for(&input.tab_id)?;
        let mods = mods_bits(input.modifiers);
        self.shared.send_host(&wire::wheel_message(
            engine_id,
            input.x,
            input.y,
            input.delta_x,
            input.delta_y,
            mods,
        ))?;
        Ok(true)
    }

    /// Forward one page key press/release/text event to the engine.
    pub fn key(&self, input: &BrowserKeyInput) -> Result<bool, BrowserError> {
        let engine_id = self.engine_id_for(&input.tab_id)?;
        let mods = mods_bits(input.modifiers);
        let named = named_key_name(&input.key);
        let explicit_text = input
            .text
            .as_deref()
            .filter(|text| !text.is_empty() && !text.chars().any(char::is_control));
        let message = match input.action {
            BrowserKeyAction::Press => {
                if input.key.is_empty() && explicit_text.is_none() {
                    return Err(BrowserError::invalid(
                        "key press requires a key or non-empty text",
                    ));
                }
                let chord =
                    input.modifiers.ctrl || input.modifiers.alt || input.modifiers.super_key;
                let text = match (named.as_deref(), explicit_text) {
                    (Some(_), text) => text,
                    (None, Some(text)) => Some(text),
                    (None, None) if input.key.chars().count() == 1 && !chord => {
                        Some(input.key.as_str())
                    }
                    (None, None) if input.key.chars().count() == 1 => None,
                    (None, None) => {
                        return Err(BrowserError::invalid(
                            "printable key press requires a single-character text or key",
                        ));
                    }
                };
                wire::key_message(engine_id, true, text, named.as_deref(), mods)
            }
            BrowserKeyAction::Release => {
                if input.key.is_empty() {
                    return Err(BrowserError::invalid("key release requires key"));
                }
                wire::key_message(engine_id, false, None, named.as_deref(), mods)
            }
            BrowserKeyAction::Text => {
                let text = explicit_text
                    .or_else(|| (!input.key.is_empty()).then_some(input.key.as_str()))
                    .ok_or_else(|| BrowserError::invalid("text key requires non-empty text"))?;
                wire::key_message(engine_id, true, Some(text), None, mods)
            }
        };
        self.shared.send_host(&message)?;
        Ok(true)
    }

    /// Forward one IME composition/commit/cancel event to the engine.
    pub fn ime(&self, input: &BrowserImeInput) -> Result<bool, BrowserError> {
        let engine_id = self.engine_id_for(&input.tab_id)?;
        let message = match input.action {
            BrowserImeAction::Start | BrowserImeAction::Update => {
                wire::ime_message(engine_id, None, Some(&input.text))
            }
            BrowserImeAction::Commit => wire::ime_message(engine_id, Some(&input.text), None),
            BrowserImeAction::Cancel => wire::ime_message(engine_id, None, Some("")),
        };
        self.shared.send_host(&message)?;
        Ok(true)
    }

    pub fn close(&self, tab_id: &str) -> Result<bool, BrowserError> {
        let engine_id = self.engine_id_for(tab_id)?;
        self.shared.send_host(&wire::close_tab_message(engine_id))?;
        let snapshot = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let Some(position) = core.tabs.iter().position(|tab| tab.id == tab_id) else {
                return Ok(false);
            };
            let removed = core.tabs.remove(position);
            if let Some(engine_id) = removed.engine_id {
                core.engine_to_logical.remove(&engine_id);
            }
            core.frames.remove(&removed.id);
            if core.active_tab_id.as_deref() == Some(removed.id.as_str()) {
                core.active_tab_id = core.tabs.last().map(|tab| tab.id.clone());
            }
            core.snapshot()
        };
        self.shared.emit(BrowserEvent::TabClosed {
            tab_id: tab_id.to_string(),
        });
        self.shared.emit(BrowserEvent::StateChanged(snapshot));
        Ok(true)
    }

    pub fn resize(&self, request: &BrowserResizeRequest) -> Result<BrowserTab, BrowserError> {
        let width_pt = request
            .width_pt
            .ok_or_else(|| BrowserError::invalid("widthPt is required"))?;
        let height_pt = request
            .height_pt
            .ok_or_else(|| BrowserError::invalid("heightPt is required"))?;
        validate_size(width_pt, height_pt)?;
        let current_scale = {
            let core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let tab = core.find(&request.tab_id).ok_or_else(|| {
                BrowserError::not_found(format!("browser tab not found: {}", request.tab_id))
            })?;
            tab.scale
        };
        let scale = request.scale.unwrap_or(if current_scale > 0.0 {
            current_scale
        } else {
            DEFAULT_SCALE
        });
        validate_scale(scale)?;
        let engine_id = self.engine_id_for(&request.tab_id)?;
        self.shared
            .send_host(&wire::resize_message(engine_id, width_pt, height_pt, scale))?;
        let tab = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let Some(tab) = core.find_mut(&request.tab_id) else {
                return Err(BrowserError::not_found(format!(
                    "browser tab not found: {}",
                    request.tab_id
                )));
            };
            tab.width_pt = width_pt;
            tab.height_pt = height_pt;
            tab.scale = scale;
            tab.clone()
        };
        self.shared.emit(BrowserEvent::TabUpdated(tab.clone()));
        Ok(tab)
    }

    pub fn frame(&self, tab_id: &str, frame_id: Option<u64>) -> Option<BrowserFrame> {
        let core = self.shared.core.lock().ok()?;
        let frame = core.frames.get(tab_id)?;
        if let Some(expected) = frame_id {
            if frame.frame_id != expected {
                return None;
            }
        }
        Some((**frame).clone())
    }

    /// Authoritative download records sorted newest first, with live file
    /// existence and default-directory flags refreshed from disk.
    pub fn downloads(&self) -> Vec<BrowserDownloadRecord> {
        match self.shared.downloads.lock() {
            Ok(mut store) => store.list(),
            Err(_) => Vec::new(),
        }
    }

    pub fn download_settings(&self) -> BrowserDownloadSettings {
        match self.shared.downloads.lock() {
            Ok(store) => store.settings(),
            Err(_) => BrowserDownloadSettings::default(),
        }
    }

    fn emit_downloads_changed(&self) {
        let records = self.downloads();
        self.shared.emit(BrowserEvent::DownloadsChanged(records));
    }

    pub fn update_download_settings(
        &self,
        request: &BrowserDownloadSettingsRequest,
    ) -> Result<BrowserDownloadSettings, BrowserError> {
        let settings = {
            let mut store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.update_settings(request)?
        };
        self.emit_downloads_changed();
        Ok(settings)
    }

    pub fn clear_download_history(&self) -> Result<usize, BrowserError> {
        let removed = {
            let mut store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.clear_history()?
        };
        self.emit_downloads_changed();
        Ok(removed)
    }

    pub fn remove_download(&self, id: &str) -> Result<bool, BrowserError> {
        let removed = {
            let mut store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.remove_record(id)?
        };
        self.emit_downloads_changed();
        Ok(removed)
    }

    pub fn delete_download_file(&self, id: &str) -> Result<bool, BrowserError> {
        let deleted = {
            let mut store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.delete_file(id)?
        };
        self.emit_downloads_changed();
        Ok(deleted)
    }

    fn run_download_opener(&self, kind: DownloadOpenKind, path: &Path) -> Result<(), BrowserError> {
        let opener = match self.shared.opener.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => None,
        };
        let result = match opener {
            Some(opener) => opener(kind, path),
            None => system_download_opener(kind, path),
        };
        result.map_err(BrowserError::internal)
    }

    pub fn open_download(&self, id: &str) -> Result<bool, BrowserError> {
        let path = {
            let store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.openable_path(id, false)?
        };
        self.run_download_opener(DownloadOpenKind::OpenFile, &path)?;
        Ok(true)
    }

    pub fn reveal_download(&self, id: &str) -> Result<bool, BrowserError> {
        let path = {
            let store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.openable_path(id, false)?
        };
        self.run_download_opener(DownloadOpenKind::RevealFile, &path)?;
        Ok(true)
    }

    pub fn open_download_folder(&self) -> Result<bool, BrowserError> {
        let dir = {
            let store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.default_folder_for_open()?
        };
        self.run_download_opener(DownloadOpenKind::OpenFolder, &dir)?;
        Ok(true)
    }

    fn require_download_record(&self, id: &str) -> Result<BrowserDownloadRecord, BrowserError> {
        let store = self
            .shared
            .downloads
            .lock()
            .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
        store
            .record(id)
            .ok_or_else(|| BrowserError::not_found(format!("download not found: {id}")))
    }

    pub fn pause_download(&self, id: &str) -> Result<BrowserDownloadRecord, BrowserError> {
        let record = self.require_download_record(id)?;
        if record.state != BrowserDownloadState::InProgress {
            return Err(BrowserError::invalid(format!(
                "download is not active: {id}"
            )));
        }
        Err(unsupported_control_error("pause"))
    }

    pub fn resume_download(&self, id: &str) -> Result<BrowserDownloadRecord, BrowserError> {
        let record = self.require_download_record(id)?;
        if record.state != BrowserDownloadState::Paused {
            return Err(BrowserError::invalid(format!(
                "download is not paused: {id}"
            )));
        }
        Err(unsupported_control_error("resume"))
    }

    pub fn cancel_download(&self, id: &str) -> Result<BrowserDownloadRecord, BrowserError> {
        let record = self.require_download_record(id)?;
        if record.state != BrowserDownloadState::InProgress {
            return Err(BrowserError::invalid(format!(
                "download is not active: {id}"
            )));
        }
        Err(unsupported_control_error("cancel"))
    }

    pub fn redownload_download(
        &self,
        id: &str,
        _tab_id: Option<&str>,
    ) -> Result<BrowserDownloadRecord, BrowserError> {
        let record = self.require_download_record(id)?;
        if record.state == BrowserDownloadState::InProgress {
            return Err(BrowserError::invalid(
                "download is already in progress and cannot be re-downloaded",
            ));
        }
        let url = record.url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(BrowserError::invalid(format!(
                "cannot re-download a non-http(s) URL: {}",
                record.url
            )));
        }
        Err(unsupported_control_error("redownload"))
    }

    fn engine_id_for(&self, tab_id: &str) -> Result<u64, BrowserError> {
        let core = self
            .shared
            .core
            .lock()
            .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
        if !core.connected {
            let message = core
                .error
                .clone()
                .unwrap_or_else(|| "browser engine is not connected".into());
            return Err(BrowserError::unavailable(message));
        }
        let tab = core
            .find(tab_id)
            .ok_or_else(|| BrowserError::not_found(format!("browser tab not found: {tab_id}")))?;
        tab.engine_id
            .ok_or_else(|| BrowserError::not_found(format!("browser tab is detached: {tab_id}")))
    }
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

fn reader_loop(
    shared: Arc<Shared>,
    stream: UnixStream,
    ready_tx: std::sync::mpsc::Sender<Result<(), String>>,
) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let mut ready_sent = false;
    let mut ready_sender = Some(ready_tx);
    loop {
        line.clear();
        let count = match reader.read_line(&mut line) {
            Ok(count) => count,
            Err(error) => {
                if let Some(sender) = ready_sender.take() {
                    let _ = sender.send(Err(format!("read browser engine socket: {error}")));
                }
                if ready_sent {
                    shared.mark_disconnected(format!("browser engine connection error: {error}"));
                }
                return;
            }
        };
        if count == 0 {
            if let Some(sender) = ready_sender.take() {
                let _ = sender.send(Err(
                    "browser engine closed the socket before sending ready".into()
                ));
            }
            if ready_sent {
                shared.mark_disconnected("browser engine disconnected".into());
            }
            return;
        }
        if line.trim().is_empty() {
            continue;
        }
        let inbound = match wire::parse_engine_line(&line) {
            Ok(inbound) => inbound,
            Err(error) => {
                let message = format!("invalid browser engine message: {error}");
                if let Ok(mut core) = shared.core.lock() {
                    core.error = Some(message.clone());
                }
                if let Some(sender) = ready_sender.take() {
                    let _ = sender.send(Err(message));
                    return;
                }
                shared.emit(BrowserEvent::StateChanged(shared.state()));
                continue;
            }
        };
        match inbound {
            wire::EngineInbound::Ready {
                chromium_major,
                non_cef,
                ..
            } => {
                if ready_sent {
                    continue;
                }
                if non_cef {
                    let message = "browser engine was built without CEF support (no software frames); install the CEF browser engine distribution".to_string();
                    if let Some(sender) = ready_sender.take() {
                        let _ = sender.send(Err(message));
                    }
                    return;
                }
                ready_sent = true;
                let snapshot = match shared.core.lock() {
                    Ok(mut core) => {
                        core.connected = true;
                        core.error = None;
                        core.engine_version = Some(format!("Chromium {chromium_major}"));
                        core.snapshot()
                    }
                    Err(_) => return,
                };
                if let Some(sender) = ready_sender.take() {
                    let _ = sender.send(Ok(()));
                }
                shared.emit(BrowserEvent::StateChanged(snapshot));
            }
            wire::EngineInbound::TabUpdate { tab } => {
                let updated = match shared.core.lock() {
                    Ok(mut core) => {
                        let Some(logical) = core.engine_to_logical.get(&tab.tab_id).cloned() else {
                            continue;
                        };
                        let Some(entry) = core.find_mut(&logical) else {
                            continue;
                        };
                        entry.url = tab.url;
                        entry.title = tab.title;
                        entry.loading = tab.loading;
                        entry.can_go_back = tab.can_go_back;
                        entry.can_go_forward = tab.can_go_forward;
                        entry.clone()
                    }
                    Err(_) => continue,
                };
                shared.emit(BrowserEvent::TabUpdated(updated));
            }
            wire::EngineInbound::TabClosed { tab_id } => {
                let (removed, snapshot) = match shared.core.lock() {
                    Ok(mut core) => {
                        let removed = core.remove_engine_tab(tab_id);
                        (removed, core.snapshot())
                    }
                    Err(_) => continue,
                };
                if let Some(tab) = removed {
                    shared.emit(BrowserEvent::TabClosed { tab_id: tab.id });
                    shared.emit(BrowserEvent::StateChanged(snapshot));
                }
            }
            wire::EngineInbound::CpuFrame {
                tab_id,
                frame_id,
                width,
                height,
                bgra,
            } => {
                let Ok(rgba) = wire::bgra_to_rgba(&bgra, width, height) else {
                    continue;
                };
                let meta = match shared.core.lock() {
                    Ok(mut core) => {
                        let Some(logical) = core.engine_to_logical.get(&tab_id).cloned() else {
                            continue;
                        };
                        core.frames.insert(
                            logical.clone(),
                            Arc::new(BrowserFrame {
                                tab_id: logical.clone(),
                                frame_id,
                                width,
                                height,
                                rgba: Arc::new(rgba),
                            }),
                        );
                        BrowserFrameMeta {
                            tab_id: logical,
                            frame_id,
                            width,
                            height,
                        }
                    }
                    Err(_) => continue,
                };
                shared.emit(BrowserEvent::FrameUpdated(meta));
            }
            wire::EngineInbound::Download { tab_id, file } => {
                let logical_tab = match shared.core.lock() {
                    Ok(core) => core.engine_to_logical.get(&tab_id).cloned(),
                    Err(_) => None,
                };
                let applied = match shared.downloads.lock() {
                    Ok(mut store) => {
                        let result = store.apply_engine_download(logical_tab, file);
                        if result.is_ok() {
                            let _ = store.persist();
                        }
                        result
                    }
                    Err(_) => continue,
                };
                if let Ok(record) = applied {
                    shared.emit(BrowserEvent::DownloadUpdated(record));
                }
            }
            wire::EngineInbound::Error { message } => {
                let snapshot = match shared.core.lock() {
                    Ok(mut core) => {
                        core.error = Some(message);
                        core.snapshot()
                    }
                    Err(_) => continue,
                };
                shared.emit(BrowserEvent::StateChanged(snapshot));
            }
            wire::EngineInbound::Other { .. } => {}
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use adlo_protocol::{BrowserFrameQuery, SourceMode};
    use serde_json::json;

    #[cfg(unix)]
    use std::os::unix::net::UnixListener;
    #[cfg(windows)]
    use uds_windows::UnixListener;

    fn unique_socket_path(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        std::env::temp_dir().join(format!(
            "adlo-brs-{label}-{}-{nanos}.sock",
            std::process::id()
        ))
    }

    fn send_line(writer: &mut impl Write, value: &Value) {
        let line = wire::encode_line(value).unwrap();
        writer.write_all(line.as_bytes()).unwrap();
        writer.flush().unwrap();
    }

    struct FakeEngine {
        received: Arc<Mutex<Vec<Value>>>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl FakeEngine {
        fn spawn(socket: PathBuf, send_frame: bool) -> Self {
            let _ = fs::remove_file(&socket);
            let listener = UnixListener::bind(&socket).expect("bind fake engine socket");
            let received = Arc::new(Mutex::new(Vec::new()));
            let shared = Arc::clone(&received);
            let handle = thread::spawn(move || {
                let Ok((stream, _)) = listener.accept() else {
                    return;
                };
                let mut writer = stream.try_clone().expect("clone fake socket");
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                    if line.trim().is_empty() {
                        continue;
                    }
                    let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
                        continue;
                    };
                    shared.lock().unwrap().push(value.clone());
                    match value.get("type").and_then(Value::as_str) {
                        Some("hello") => send_line(
                            &mut writer,
                            &json!({
                                "type": "ready",
                                "chromium_major": 158,
                                "pid": 77,
                                "downloads": true,
                                "extensions": true,
                                "software_frames": true,
                                "cpu_shm_version": 0
                            }),
                        ),
                        Some("open_tab") => {
                            let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                            let url = value["url"].as_str().unwrap_or("");
                            send_line(
                                &mut writer,
                                &json!({
                                    "type": "tab_update",
                                    "tab": {
                                        "tab_id": tab_id,
                                        "url": url,
                                        "title": "Start",
                                        "loading": false,
                                        "can_go_back": false,
                                        "can_go_forward": false,
                                        "zoom": 1.0,
                                        "cursor": "default"
                                    }
                                }),
                            );
                            if send_frame {
                                send_line(
                                    &mut writer,
                                    &json!({
                                        "type": "cpu_frame",
                                        "tab_id": tab_id,
                                        "frame_id": 7,
                                        "width": 1,
                                        "height": 1,
                                        "bgra_b64": "ECAw/w=="
                                    }),
                                );
                            }
                        }
                        Some("navigate") => {
                            let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                            let url = value["url"].as_str().unwrap_or("");
                            send_line(
                                &mut writer,
                                &json!({
                                    "type": "tab_update",
                                    "tab": {
                                        "tab_id": tab_id,
                                        "url": url,
                                        "title": "Navigated",
                                        "loading": false,
                                        "can_go_back": true,
                                        "can_go_forward": false,
                                        "zoom": 1.0,
                                        "cursor": "default"
                                    }
                                }),
                            );
                        }
                        Some("close_tab") => {
                            let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                            send_line(
                                &mut writer,
                                &json!({ "type": "tab_closed", "tab_id": tab_id }),
                            );
                        }
                        Some("shutdown") => break,
                        _ => {}
                    }
                }
            });
            Self {
                received,
                handle: Some(handle),
            }
        }

        fn received_types(&self) -> Vec<String> {
            self.received
                .lock()
                .unwrap()
                .iter()
                .filter_map(|value| {
                    value
                        .get("type")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .collect()
        }

        fn join(mut self) {
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn wait_until(mut predicate: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if predicate() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("condition was not satisfied before timeout");
    }

    fn runtime_config(temp: &tempfile::TempDir, socket: &Path) -> BrowserRuntimeConfig {
        BrowserRuntimeConfig::new(temp.path().join("data"))
            .with_socket_path(socket)
            .with_timeouts(Duration::from_secs(2), Duration::from_millis(10))
    }

    #[test]
    fn runtime_connects_to_fake_engine_maps_tabs_frames_and_actions() {
        let temp = tempfile::tempdir().unwrap();
        let socket = unique_socket_path("fake");
        let engine = FakeEngine::spawn(socket.clone(), true);
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink_events = Arc::clone(&events);
        let runtime = BrowserRuntime::new(runtime_config(&temp, &socket));
        runtime.set_event_sink(move |event| {
            sink_events.lock().unwrap().push(event);
        });

        let state = runtime.ensure_started(|| {
            Ok(BrowserLaunch::Connect {
                socket_path: socket.clone(),
            })
        });
        assert!(state.connected, "state: {state:?}");
        assert_eq!(state.error, None);
        assert!(
            state
                .engine_version
                .as_deref()
                .is_some_and(|version| version.contains("158"))
        );
        assert!(engine.received_types().iter().any(|kind| kind == "hello"));
        let hello = engine
            .received
            .lock()
            .unwrap()
            .iter()
            .find(|value| value["type"] == "hello")
            .cloned()
            .unwrap();
        assert_eq!(hello["software_frames"], true);

        let tab = runtime
            .create_tab(&BrowserCreateTabRequest {
                url: Some("https://start.test".into()),
                width_pt: Some(800.0),
                height_pt: Some(600.0),
                scale: Some(1.0),
            })
            .unwrap();
        assert_eq!(tab.id, "browser-1");
        assert_eq!(tab.engine_id, Some(1));
        assert_eq!(tab.url, "https://start.test");
        assert_eq!(runtime.state().active_tab_id.as_deref(), Some("browser-1"));

        wait_until(|| {
            runtime
                .state()
                .tabs
                .first()
                .is_some_and(|tab| tab.title == "Start")
        });
        wait_until(|| runtime.frame("browser-1", Some(7)).is_some());
        let frame = runtime.frame("browser-1", Some(7)).unwrap();
        assert_eq!(frame.width, 1);
        assert_eq!(frame.height, 1);
        assert_eq!(frame.rgba.as_slice(), &[0x30, 0x20, 0x10, 0xff]);
        assert!(runtime.frame("browser-1", Some(6)).is_none());
        assert!(runtime.frame("browser-1", None).is_some());
        assert!(runtime.frame("missing", None).is_none());

        let events_guard = events.lock().unwrap();
        assert!(events_guard.iter().any(|event| matches!(
            event,
            BrowserEvent::StateChanged(state) if state.connected
        )));
        assert!(events_guard.iter().any(|event| matches!(
            event,
            BrowserEvent::TabUpdated(tab) if tab.id == "browser-1" && tab.title == "Start"
        )));
        assert!(events_guard.iter().any(|event| matches!(
            event,
            BrowserEvent::FrameUpdated(meta)
                if meta.tab_id == "browser-1"
                    && meta.frame_id == 7
                    && meta.width == 1
                    && meta.height == 1
        )));
        drop(events_guard);

        let navigated = runtime.navigate("browser-1", "https://next.test").unwrap();
        assert_eq!(navigated.url, "https://next.test");
        wait_until(|| {
            runtime
                .state()
                .tabs
                .first()
                .is_some_and(|tab| tab.title == "Navigated" && tab.can_go_back)
        });
        let navigate_msg = engine
            .received
            .lock()
            .unwrap()
            .iter()
            .find(|value| value["type"] == "navigate")
            .cloned()
            .unwrap();
        assert_eq!(navigate_msg["tab_id"], 1);
        assert_eq!(navigate_msg["url"], "https://next.test");

        assert_eq!(runtime.back("browser-1").unwrap().id, "browser-1");
        assert_eq!(runtime.forward("browser-1").unwrap().id, "browser-1");
        assert_eq!(runtime.reload("browser-1").unwrap().id, "browser-1");
        assert_eq!(runtime.stop("browser-1").unwrap().id, "browser-1");
        assert_eq!(runtime.focus("browser-1").unwrap().id, "browser-1");
        let resized = runtime
            .resize(&BrowserResizeRequest {
                tab_id: "browser-1".into(),
                width_pt: Some(640.0),
                height_pt: Some(480.0),
                scale: Some(1.5),
            })
            .unwrap();
        assert_eq!(resized.width_pt, 640.0);
        assert_eq!(resized.height_pt, 480.0);
        assert_eq!(resized.scale, 1.5);
        wait_until(|| {
            engine
                .received
                .lock()
                .unwrap()
                .iter()
                .any(|value| value["type"] == "resize")
        });
        let resize_msg = engine
            .received
            .lock()
            .unwrap()
            .iter()
            .find(|value| value["type"] == "resize")
            .cloned()
            .unwrap();
        assert_eq!(resize_msg["tab_id"], 1);
        assert_eq!(resize_msg["width_pt"], 640.0);
        assert_eq!(resize_msg["scale"], 1.5);

        // Second tab maps to engine id 2; closing selects the remaining tab.
        let second = runtime
            .create_tab(&BrowserCreateTabRequest::default())
            .unwrap();
        assert_eq!(second.id, "browser-2");
        assert_eq!(second.engine_id, Some(2));
        assert_eq!(second.url, "about:blank");
        assert_eq!(runtime.state().active_tab_id.as_deref(), Some("browser-2"));
        assert!(runtime.close("browser-1").unwrap());
        wait_until(|| runtime.state().tabs.len() == 1);
        let closed_state = runtime.state();
        assert_eq!(closed_state.tabs[0].id, "browser-2");
        assert_eq!(closed_state.active_tab_id.as_deref(), Some("browser-2"));
        assert!(runtime.frame("browser-1", None).is_none());
        assert!(matches!(
            events
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find(|event| matches!(event, BrowserEvent::TabClosed { .. })),
            Some(BrowserEvent::TabClosed { tab_id }) if tab_id == "browser-1"
        ));

        assert!(matches!(
            runtime.navigate("missing", "https://x.test"),
            Err(BrowserError {
                kind: BrowserErrorKind::NotFound,
                ..
            })
        ));
        assert!(matches!(
            runtime.create_tab(&BrowserCreateTabRequest {
                width_pt: Some(0.0),
                ..BrowserCreateTabRequest::default()
            }),
            Err(BrowserError {
                kind: BrowserErrorKind::InvalidRequest,
                ..
            })
        ));
        assert!(matches!(
            runtime.resize(&BrowserResizeRequest {
                tab_id: "browser-2".into(),
                width_pt: Some(100.0),
                height_pt: None,
                scale: None,
            }),
            Err(BrowserError {
                kind: BrowserErrorKind::InvalidRequest,
                ..
            })
        ));

        // Frames are never embedded in events; the frame route uses the bytes.
        let query: BrowserFrameQuery =
            serde_json::from_value(json!({"tabId": "browser-2"})).unwrap();
        assert_eq!(query.tab_id, "browser-2");

        runtime.shutdown();
        drop(runtime);
        engine.join();
        let _ = fs::remove_file(&socket);
    }

    #[test]
    fn non_cef_ready_and_missing_engine_report_unavailable() {
        let temp = tempfile::tempdir().unwrap();
        let socket = unique_socket_path("noncef");
        let _ = fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).expect("bind non-cef fake socket");
        let handle = thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let mut writer = stream.try_clone().unwrap();
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                let _ = reader.read_line(&mut line);
                send_line(
                    &mut writer,
                    &json!({
                        "type": "ready",
                        "chromium_major": 158,
                        "pid": 5,
                        "downloads": false,
                        "extensions": false,
                        "software_frames": false
                    }),
                );
                thread::sleep(Duration::from_millis(50));
            }
        });
        let runtime = BrowserRuntime::new(runtime_config(&temp, &socket));
        let state = runtime.ensure_started(|| {
            Ok(BrowserLaunch::Connect {
                socket_path: socket.clone(),
            })
        });
        assert!(!state.connected);
        let error = state.error.clone().unwrap_or_default();
        assert!(error.contains("CEF"), "unexpected error: {error}");
        assert!(matches!(
            runtime.create_tab(&BrowserCreateTabRequest::default()),
            Err(BrowserError {
                kind: BrowserErrorKind::Unavailable,
                ..
            })
        ));
        handle.join().unwrap();
        let _ = fs::remove_file(&socket);

        let missing = BrowserRuntime::new(runtime_config(&temp, &unique_socket_path("missing")));
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink_events = Arc::clone(&events);
        missing.set_event_sink(move |event| sink_events.lock().unwrap().push(event));
        let state = missing.ensure_started(|| Err("CEF unavailable: missing libcef.dll".into()));
        assert!(!state.connected);
        assert_eq!(
            state.error.as_deref(),
            Some("CEF unavailable: missing libcef.dll")
        );
        assert!(matches!(
            missing.navigate("browser-1", "https://x.test"),
            Err(BrowserError {
                kind: BrowserErrorKind::Unavailable,
                ..
            })
        ));
        assert!(events.lock().unwrap().iter().any(|event| matches!(
            event,
            BrowserEvent::StateChanged(state) if !state.connected
        )));
    }

    #[test]
    fn runtime_tracks_engine_downloads_persists_migrates_and_opens_files() {
        use adlo_protocol::{
            BrowserDownloadMode, BrowserDownloadSettingsRequest, BrowserDownloadState,
        };

        let temp = tempfile::tempdir().unwrap();
        let socket = unique_socket_path("downloads");
        let old_dir = temp.path().join("old-dl");
        let new_dir = temp.path().join("new-dl");
        fs::create_dir_all(&old_dir).unwrap();
        fs::create_dir_all(&new_dir).unwrap();
        let file_a = old_dir.join("a.bin");
        let file_b = old_dir.join("b.bin");
        let file_c = old_dir.join("c.bin");
        let file_d = old_dir.join("d.bin");
        let file_e = old_dir.join("e.bin");
        fs::write(&file_a, b"hello").unwrap();
        fs::write(&file_e, b"world").unwrap();
        let path_a = file_a.to_string_lossy().to_string();
        let path_b = file_b.to_string_lossy().to_string();
        let path_c = file_c.to_string_lossy().to_string();
        let path_d = file_d.to_string_lossy().to_string();
        let path_e = file_e.to_string_lossy().to_string();

        let _ = fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).expect("bind download fake socket");
        let script_a = path_a.clone();
        let script_b = path_b.clone();
        let script_c = path_c.clone();
        let script_d = path_d.clone();
        let script_e = path_e.clone();
        let engine = thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let mut writer = stream.try_clone().unwrap();
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                if line.trim().is_empty() {
                    continue;
                }
                let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
                    continue;
                };
                match value.get("type").and_then(Value::as_str) {
                    Some("hello") => send_line(
                        &mut writer,
                        &json!({
                            "type": "ready",
                            "chromium_major": 158,
                            "pid": 7,
                            "downloads": true,
                            "extensions": false,
                            "software_frames": true
                        }),
                    ),
                    Some("open_tab") => {
                        let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                        let files = [
                            json!({"id":"file_1","name":"a.bin","mime":"application/octet-stream","bytes":0,"total_bytes":100,"state":"pending","path":script_a,"source_url":"https://example.test/a.bin"}),
                            json!({"id":"file_1","name":"a.bin","mime":"application/octet-stream","bytes":40,"total_bytes":100,"state":"pending","path":script_a,"source_url":"https://example.test/a.bin"}),
                            json!({"id":"file_1","name":"a.bin","mime":"application/octet-stream","bytes":100,"total_bytes":100,"state":"completed","path":script_a,"source_url":"https://example.test/a.bin"}),
                            json!({"id":"file_2","name":"b.bin","mime":"text/plain","bytes":5,"total_bytes":10,"state":"failed","path":script_b,"error":"network_failed","source_url":"https://example.test/b.bin"}),
                            json!({"id":"file_3","name":"c.bin","mime":"text/plain","bytes":2,"state":"failed","path":script_c,"error":"canceled","source_url":"https://example.test/c.bin"}),
                            json!({"id":"file_4","name":"d.bin","mime":"text/plain","bytes":1,"state":"pending","path":script_d,"source_url":"https://example.test/d.bin"}),
                            json!({"id":"file_5","name":"e.bin","mime":"text/plain","bytes":8,"total_bytes":8,"state":"completed","path":script_e,"source_url":"https://example.test/e.bin"}),
                        ];
                        for file in files {
                            send_line(
                                &mut writer,
                                &json!({"type": "download", "tab_id": tab_id, "file": file}),
                            );
                        }
                    }
                    Some("shutdown") => break,
                    _ => {}
                }
            }
        });

        let events = Arc::new(Mutex::new(Vec::new()));
        let sink_events = Arc::clone(&events);
        let data_dir = temp.path().join("data");
        let runtime = BrowserRuntime::new(
            BrowserRuntimeConfig::new(&data_dir)
                .with_socket_path(&socket)
                .with_timeouts(Duration::from_secs(2), Duration::from_millis(10)),
        );
        runtime.set_event_sink(move |event| {
            sink_events.lock().unwrap().push(event);
        });
        let state = runtime.ensure_started(|| {
            Ok(BrowserLaunch::Connect {
                socket_path: socket.clone(),
            })
        });
        assert!(state.connected, "state: {state:?}");
        let tab = runtime
            .create_tab(&BrowserCreateTabRequest::default())
            .unwrap();
        assert_eq!(tab.id, "browser-1");
        wait_until(|| runtime.downloads().len() >= 5);
        wait_until(|| {
            runtime.downloads().iter().any(|record| {
                record.id == "file_5" && record.state == BrowserDownloadState::Completed
            })
        });
        let downloads = runtime.downloads();
        let a = downloads
            .iter()
            .find(|record| record.filename == "a.bin")
            .unwrap();
        assert_eq!(a.id, "file_1");
        assert_eq!(a.tab_id.as_deref(), Some("browser-1"));
        assert_eq!(a.url, "https://example.test/a.bin");
        assert_eq!(a.received_bytes, 100);
        assert_eq!(a.total_bytes, Some(100));
        assert_eq!(a.state, BrowserDownloadState::Completed);
        assert!(a.file_exists);
        assert!(a.completed_at.is_some());
        assert!(!a.from_default_path);
        let b = downloads
            .iter()
            .find(|record| record.filename == "b.bin")
            .unwrap();
        assert_eq!(b.state, BrowserDownloadState::Failed);
        assert_eq!(b.error.as_deref(), Some("network_failed"));
        let c = downloads
            .iter()
            .find(|record| record.filename == "c.bin")
            .unwrap();
        assert_eq!(c.state, BrowserDownloadState::Canceled);
        assert_eq!(c.error.as_deref(), Some("canceled"));
        let d = downloads
            .iter()
            .find(|record| record.filename == "d.bin")
            .unwrap();
        assert_eq!(d.state, BrowserDownloadState::InProgress);
        assert!(!d.file_exists);

        {
            let guard = events.lock().unwrap();
            assert!(guard.iter().any(|event| matches!(
                event,
                BrowserEvent::DownloadUpdated(record) if record.id == "file_1"
            )));
            assert!(guard.iter().any(|event| matches!(
                event,
                BrowserEvent::DownloadUpdated(record)
                    if record.id == "file_2" && record.state == BrowserDownloadState::Failed
            )));
        }

        // Unsupported transfer controls fail truthfully instead of faking state.
        assert!(matches!(
            runtime.pause_download("file_4"),
            Err(BrowserError {
                kind: BrowserErrorKind::Unavailable,
                ..
            })
        ));
        assert!(matches!(
            runtime.cancel_download("file_4"),
            Err(BrowserError {
                kind: BrowserErrorKind::Unavailable,
                ..
            })
        ));
        assert!(matches!(
            runtime.resume_download("file_4"),
            Err(BrowserError {
                kind: BrowserErrorKind::InvalidRequest,
                ..
            })
        ));
        assert!(matches!(
            runtime.redownload_download("file_1", Some("browser-1")),
            Err(BrowserError {
                kind: BrowserErrorKind::Unavailable,
                ..
            })
        ));
        assert!(matches!(
            runtime.pause_download("missing"),
            Err(BrowserError {
                kind: BrowserErrorKind::NotFound,
                ..
            })
        ));

        let old_dir_text = old_dir.to_string_lossy().to_string();
        let settings = runtime
            .update_download_settings(&BrowserDownloadSettingsRequest {
                mode: Some(BrowserDownloadMode::Ask),
                default_dir: Some(old_dir_text.clone()),
                migrate_tracked_on_change: Some(false),
            })
            .unwrap();
        assert_eq!(settings.mode, BrowserDownloadMode::Ask);
        assert_eq!(settings.default_dir, old_dir_text);
        assert!(
            runtime
                .downloads()
                .iter()
                .find(|record| record.filename == "a.bin")
                .unwrap()
                .from_default_path
        );

        // Migration refuses while a transfer is active.
        let new_dir_text = new_dir.to_string_lossy().to_string();
        assert!(matches!(
            runtime.update_download_settings(&BrowserDownloadSettingsRequest {
                default_dir: Some(new_dir_text.clone()),
                migrate_tracked_on_change: Some(true),
                ..BrowserDownloadSettingsRequest::default()
            }),
            Err(BrowserError {
                kind: BrowserErrorKind::InvalidRequest,
                ..
            })
        ));
        assert!(runtime.remove_download("file_4").unwrap());
        assert!(
            runtime
                .downloads()
                .iter()
                .all(|record| record.id != "file_4")
        );
        let before_changed = events.lock().unwrap().len();
        let migrated = runtime
            .update_download_settings(&BrowserDownloadSettingsRequest {
                default_dir: Some(new_dir_text.clone()),
                migrate_tracked_on_change: Some(true),
                ..BrowserDownloadSettingsRequest::default()
            })
            .unwrap();
        assert_eq!(migrated.mode, BrowserDownloadMode::Ask);
        assert_eq!(migrated.default_dir, new_dir_text);
        assert!(migrated.migrate_tracked_on_change);
        let moved_a = new_dir.join("a.bin");
        let moved_e = new_dir.join("e.bin");
        assert!(moved_a.is_file());
        assert!(moved_e.is_file());
        assert!(!file_a.exists());
        let moved_record = runtime
            .downloads()
            .into_iter()
            .find(|record| record.filename == "a.bin")
            .unwrap();
        assert_eq!(PathBuf::from(&moved_record.path), moved_a);
        assert!(moved_record.from_default_path);
        assert!(
            events.lock().unwrap()[before_changed..]
                .iter()
                .any(|event| matches!(
                    event,
                    BrowserEvent::DownloadsChanged(records)
                        if records.iter().any(|record| record.filename == "a.bin")
                ))
        );

        // Opener is injectable and validates real paths before opening.
        let opened = Arc::new(Mutex::new(Vec::new()));
        let recorder = Arc::clone(&opened);
        runtime.set_download_opener(move |kind, path| {
            recorder
                .lock()
                .unwrap()
                .push((kind, path.to_string_lossy().to_string()));
            Ok(())
        });
        assert!(runtime.open_download("file_1").unwrap());
        assert!(runtime.reveal_download("file_1").unwrap());
        assert!(runtime.open_download_folder().unwrap());
        let calls = opened.lock().unwrap().clone();
        assert_eq!(
            calls,
            vec![
                (
                    DownloadOpenKind::OpenFile,
                    moved_a.to_string_lossy().to_string()
                ),
                (
                    DownloadOpenKind::RevealFile,
                    moved_a.to_string_lossy().to_string()
                ),
                (DownloadOpenKind::OpenFolder, new_dir_text.clone()),
            ]
        );
        assert!(matches!(
            runtime.open_download("file_4"),
            Err(BrowserError {
                kind: BrowserErrorKind::NotFound,
                ..
            })
        ));

        // Delete removes the real tracked file and its record.
        assert!(runtime.delete_download_file("file_5").unwrap());
        assert!(!moved_e.exists());
        assert!(
            runtime
                .downloads()
                .iter()
                .all(|record| record.id != "file_5")
        );

        // Remove the moved a.bin behind the ledger's back: list refreshes
        // `file_exists` and open fails truthfully.
        fs::remove_file(&moved_a).unwrap();
        let missing = runtime
            .downloads()
            .into_iter()
            .find(|record| record.id == "file_1")
            .unwrap();
        assert!(!missing.file_exists);
        assert!(matches!(
            runtime.open_download("file_1"),
            Err(BrowserError {
                kind: BrowserErrorKind::NotFound,
                ..
            })
        ));

        // Persisted settings and records survive a fresh runtime instance.
        runtime.shutdown();
        drop(runtime);
        engine.join().unwrap();
        let _ = fs::remove_file(&socket);

        let reopened = BrowserRuntime::new(BrowserRuntimeConfig::new(&data_dir));
        assert_eq!(reopened.download_settings().mode, BrowserDownloadMode::Ask);
        assert_eq!(reopened.download_settings().default_dir, new_dir_text);
        let persisted = reopened.downloads();
        let a = persisted
            .iter()
            .find(|record| record.id == "file_1")
            .unwrap();
        assert_eq!(a.filename, "a.bin");
        assert_eq!(a.path, moved_a.to_string_lossy().to_string());
        assert_eq!(a.state, BrowserDownloadState::Completed);
        assert!(!a.file_exists);
        assert!(persisted.iter().all(|record| record.id != "file_4"));
        let ledger = fs::read_to_string(data_dir.join("browser").join("downloads.json")).unwrap();
        assert!(ledger.contains("\"defaultDir\""));
        assert!(ledger.contains("\"records\""));

        // Clear history removes every record.
        assert_eq!(reopened.clear_download_history().unwrap(), 3);
        assert!(reopened.downloads().is_empty());
        assert_eq!(reopened.clear_download_history().unwrap(), 0);
    }

    #[test]
    fn runtime_forwards_page_pointer_wheel_key_ime_and_focus_wire_messages() {
        let temp = tempfile::tempdir().unwrap();
        let socket = unique_socket_path("input");
        let engine = FakeEngine::spawn(socket.clone(), false);
        let runtime = BrowserRuntime::new(runtime_config(&temp, &socket));
        let state = runtime.ensure_started(|| {
            Ok(BrowserLaunch::Connect {
                socket_path: socket.clone(),
            })
        });
        assert!(state.connected, "state: {state:?}");
        let tab = runtime
            .create_tab(&BrowserCreateTabRequest::default())
            .unwrap();
        assert_eq!(tab.id, "browser-1");

        let ctrl_alt = BrowserModifiers {
            ctrl: true,
            alt: true,
            ..BrowserModifiers::default()
        };
        for input in [
            BrowserPointerInput {
                tab_id: "browser-1".into(),
                action: BrowserPointerAction::Move,
                x: 12.5,
                y: 20.0,
                button: BrowserPointerButton::Left,
                modifiers: BrowserModifiers::default(),
                click_count: 1,
            },
            BrowserPointerInput {
                tab_id: "browser-1".into(),
                action: BrowserPointerAction::Down,
                x: 30.0,
                y: 40.0,
                button: BrowserPointerButton::Right,
                modifiers: ctrl_alt,
                click_count: 2,
            },
            BrowserPointerInput {
                tab_id: "browser-1".into(),
                action: BrowserPointerAction::Up,
                x: 30.0,
                y: 40.0,
                button: BrowserPointerButton::Right,
                modifiers: ctrl_alt,
                click_count: 2,
            },
            BrowserPointerInput {
                tab_id: "browser-1".into(),
                action: BrowserPointerAction::Leave,
                x: 0.0,
                y: 0.0,
                button: BrowserPointerButton::Left,
                modifiers: BrowserModifiers::default(),
                click_count: 1,
            },
        ] {
            assert!(runtime.pointer(&input).unwrap());
        }
        assert!(
            runtime
                .wheel(&BrowserWheelInput {
                    tab_id: "browser-1".into(),
                    x: 5.0,
                    y: 6.5,
                    delta_x: -4.0,
                    delta_y: 24.0,
                    modifiers: BrowserModifiers {
                        shift: true,
                        ..BrowserModifiers::default()
                    },
                })
                .unwrap()
        );
        for input in [
            BrowserKeyInput {
                tab_id: "browser-1".into(),
                action: BrowserKeyAction::Press,
                key: "a".into(),
                text: Some("A".into()),
                modifiers: BrowserModifiers {
                    shift: true,
                    ..BrowserModifiers::default()
                },
                repeat: false,
            },
            BrowserKeyInput {
                tab_id: "browser-1".into(),
                action: BrowserKeyAction::Press,
                key: "space".into(),
                text: Some(" ".into()),
                modifiers: BrowserModifiers::default(),
                repeat: true,
            },
            BrowserKeyInput {
                tab_id: "browser-1".into(),
                action: BrowserKeyAction::Release,
                key: "enter".into(),
                text: None,
                modifiers: BrowserModifiers::default(),
                repeat: false,
            },
            BrowserKeyInput {
                tab_id: "browser-1".into(),
                action: BrowserKeyAction::Press,
                key: "c".into(),
                text: None,
                modifiers: BrowserModifiers {
                    ctrl: true,
                    ..BrowserModifiers::default()
                },
                repeat: false,
            },
            BrowserKeyInput {
                tab_id: "browser-1".into(),
                action: BrowserKeyAction::Text,
                key: String::new(),
                text: Some("你".into()),
                modifiers: BrowserModifiers::default(),
                repeat: false,
            },
        ] {
            assert!(runtime.key(&input).unwrap());
        }
        for input in [
            BrowserImeInput {
                tab_id: "browser-1".into(),
                action: BrowserImeAction::Start,
                text: "ni".into(),
            },
            BrowserImeInput {
                tab_id: "browser-1".into(),
                action: BrowserImeAction::Update,
                text: "nih".into(),
            },
            BrowserImeInput {
                tab_id: "browser-1".into(),
                action: BrowserImeAction::Commit,
                text: "你好".into(),
            },
            BrowserImeInput {
                tab_id: "browser-1".into(),
                action: BrowserImeAction::Cancel,
                text: String::new(),
            },
        ] {
            assert!(runtime.ime(&input).unwrap());
        }
        assert!(
            runtime
                .focus_input(&BrowserFocusInput {
                    tab_id: "browser-1".into(),
                    focused: false,
                })
                .unwrap()
                .id
                == "browser-1"
        );
        assert!(
            runtime
                .focus_input(&BrowserFocusInput {
                    tab_id: "browser-1".into(),
                    focused: true,
                })
                .unwrap()
                .id
                == "browser-1"
        );

        wait_until(|| engine.received.lock().unwrap().len() >= 18);
        let received = engine.received.lock().unwrap().clone();
        let input_messages: Vec<&Value> = received
            .iter()
            .filter(|value| {
                matches!(
                    value["type"].as_str(),
                    Some("mouse_move" | "mouse_button" | "wheel" | "key" | "ime" | "focus_tab")
                )
            })
            .collect();
        assert_eq!(input_messages.len(), 16, "messages: {input_messages:#?}");
        let moves: Vec<&&Value> = input_messages
            .iter()
            .filter(|value| value["type"] == "mouse_move")
            .collect();
        assert_eq!(moves.len(), 2);
        assert_eq!(moves[0]["tab_id"], 1);
        assert_eq!(moves[0]["x"], 12.5);
        assert_eq!(moves[0]["y"], 20.0);
        assert_eq!(moves[0]["leave"], false);
        assert_eq!(moves[0]["mods"], 0);
        assert_eq!(moves[1]["leave"], true);

        let buttons: Vec<&&Value> = input_messages
            .iter()
            .filter(|value| value["type"] == "mouse_button")
            .collect();
        assert_eq!(buttons.len(), 2);
        assert_eq!(buttons[0]["tab_id"], 1);
        assert_eq!(buttons[0]["x"], 30.0);
        assert_eq!(buttons[0]["y"], 40.0);
        assert_eq!(buttons[0]["button"], "secondary");
        assert_eq!(buttons[0]["up"], false);
        assert_eq!(buttons[0]["clicks"], 2);
        assert_eq!(buttons[0]["mods"], 6);
        assert_eq!(buttons[1]["up"], true);
        assert_eq!(buttons[1]["clicks"], 2);

        let wheel = input_messages
            .iter()
            .find(|value| value["type"] == "wheel")
            .unwrap();
        assert_eq!(wheel["tab_id"], 1);
        assert_eq!(wheel["x"], 5.0);
        assert_eq!(wheel["y"], 6.5);
        assert_eq!(wheel["dx"], -4.0);
        assert_eq!(wheel["dy"], 24.0);
        assert_eq!(wheel["mods"], 1);

        let keys: Vec<&&Value> = input_messages
            .iter()
            .filter(|value| value["type"] == "key")
            .collect();
        assert_eq!(keys.len(), 5);
        assert_eq!(keys[0]["down"], true);
        assert_eq!(keys[0]["text"], "A");
        assert_eq!(keys[0]["named"], Value::Null);
        assert_eq!(keys[0]["mods"], 1);
        assert_eq!(keys[1]["down"], true);
        assert_eq!(keys[1]["named"], "space");
        assert_eq!(keys[1]["text"], " ");
        assert_eq!(keys[1]["mods"], 0);
        assert_eq!(keys[2]["down"], false);
        assert_eq!(keys[2]["named"], "enter");
        assert_eq!(keys[2]["text"], Value::Null);
        assert_eq!(keys[3]["down"], true);
        assert_eq!(keys[3]["text"], Value::Null);
        assert_eq!(keys[3]["mods"], 2);
        assert_eq!(keys[4]["down"], true);
        assert_eq!(keys[4]["text"], "你");
        assert_eq!(keys[4]["named"], Value::Null);

        let imes: Vec<&&Value> = input_messages
            .iter()
            .filter(|value| value["type"] == "ime")
            .collect();
        assert_eq!(imes.len(), 4);
        assert_eq!(imes[0]["preedit"], "ni");
        assert_eq!(imes[0]["commit"], Value::Null);
        assert_eq!(imes[1]["preedit"], "nih");
        assert_eq!(imes[2]["commit"], "你好");
        assert_eq!(imes[2]["preedit"], Value::Null);
        assert_eq!(imes[3]["preedit"], "");
        assert_eq!(imes[3]["commit"], Value::Null);

        let focuses: Vec<&&Value> = input_messages
            .iter()
            .filter(|value| value["type"] == "focus_tab")
            .collect();
        assert_eq!(focuses.len(), 2);
        assert_eq!(focuses[0]["tab_id"], 1);
        assert_eq!(focuses[0]["focused"], false);
        assert_eq!(focuses[1]["focused"], true);

        // Invalid coordinates, deltas, and key payloads map to InvalidRequest.
        for pointer in [
            BrowserPointerInput {
                tab_id: "browser-1".into(),
                x: -1.0,
                ..BrowserPointerInput::default()
            },
            BrowserPointerInput {
                tab_id: "browser-1".into(),
                x: f32::NAN,
                ..BrowserPointerInput::default()
            },
        ] {
            assert!(matches!(
                runtime.pointer(&pointer),
                Err(BrowserError {
                    kind: BrowserErrorKind::InvalidRequest,
                    ..
                })
            ));
        }
        assert!(matches!(
            runtime.wheel(&BrowserWheelInput {
                tab_id: "browser-1".into(),
                x: 1.0,
                y: 1.0,
                delta_x: 0.0,
                delta_y: f32::INFINITY,
                modifiers: BrowserModifiers::default(),
            }),
            Err(BrowserError {
                kind: BrowserErrorKind::InvalidRequest,
                ..
            })
        ));
        assert!(matches!(
            runtime.key(&BrowserKeyInput {
                tab_id: "browser-1".into(),
                action: BrowserKeyAction::Press,
                key: String::new(),
                text: None,
                modifiers: BrowserModifiers::default(),
                repeat: false,
            }),
            Err(BrowserError {
                kind: BrowserErrorKind::InvalidRequest,
                ..
            })
        ));
        assert!(matches!(
            runtime.pointer(&BrowserPointerInput {
                tab_id: "missing".into(),
                ..BrowserPointerInput::default()
            }),
            Err(BrowserError {
                kind: BrowserErrorKind::NotFound,
                ..
            })
        ));

        // Disconnected/unstarted runtime returns a real Unavailable error (no panic).
        let offline = BrowserRuntime::new(runtime_config(&temp, &unique_socket_path("offline")));
        assert!(matches!(
            offline.pointer(&BrowserPointerInput {
                tab_id: "browser-1".into(),
                ..BrowserPointerInput::default()
            }),
            Err(BrowserError {
                kind: BrowserErrorKind::Unavailable,
                ..
            })
        ));
        assert!(matches!(
            offline.key(&BrowserKeyInput {
                tab_id: "browser-1".into(),
                action: BrowserKeyAction::Press,
                key: "a".into(),
                text: Some("a".into()),
                modifiers: BrowserModifiers::default(),
                repeat: false,
            }),
            Err(BrowserError {
                kind: BrowserErrorKind::Unavailable,
                ..
            })
        ));
        assert!(matches!(
            offline.ime(&BrowserImeInput {
                tab_id: "browser-1".into(),
                action: BrowserImeAction::Commit,
                text: "x".into(),
            }),
            Err(BrowserError {
                kind: BrowserErrorKind::Unavailable,
                ..
            })
        ));
        assert!(matches!(
            offline.focus_input(&BrowserFocusInput {
                tab_id: "browser-1".into(),
                focused: false,
            }),
            Err(BrowserError {
                kind: BrowserErrorKind::Unavailable,
                ..
            })
        ));

        runtime.shutdown();
        drop(runtime);
        engine.join();
        let _ = fs::remove_file(&socket);
    }

    #[test]
    fn resolve_launch_uses_env_overrides_and_cef_distribution() {
        let temp = tempfile::tempdir().unwrap();
        let data_dir = temp.path().join("data");
        fs::create_dir_all(&data_dir).unwrap();
        let preferences = Preferences::default();
        let custom = BTreeMap::new();
        let empty_ctx = EnvContext::default();

        let error =
            resolve_browser_launch_with_env(&data_dir, &preferences, &custom, &empty_ctx, |_| None)
                .unwrap_err();
        assert!(error.contains("CEF"), "unexpected error: {error}");

        let socket = PathBuf::from("C:/tmp/fake-browser.sock");
        let launch =
            resolve_browser_launch_with_env(&data_dir, &preferences, &custom, &empty_ctx, |key| {
                match key {
                    "ADLO_BROWSER_SOCKET" => Some(OsString::from(socket.as_os_str())),
                    _ => None,
                }
            })
            .unwrap();
        assert_eq!(
            launch,
            BrowserLaunch::Connect {
                socket_path: socket.clone()
            }
        );

        let engine_file = temp.path().join(engine_binary_name());
        fs::write(&engine_file, b"fake").unwrap();
        let launch =
            resolve_browser_launch_with_env(&data_dir, &preferences, &custom, &empty_ctx, |key| {
                match key {
                    "ADLO_BROWSER_ENGINE" => Some(engine_file.clone().into_os_string()),
                    _ => None,
                }
            })
            .unwrap();
        assert_eq!(
            launch,
            BrowserLaunch::Spawn {
                binary: engine_file.clone()
            }
        );

        // CEF distribution fixture with all required files + VERSION.
        let dist = temp.path().join("cef-dist");
        for relative in adlo_domain::environment::CEF_REQUIRED_FILES {
            let path = dist.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"fixture").unwrap();
        }
        fs::write(dist.join("VERSION"), "158.1.0").unwrap();
        let ctx = EnvContext {
            cef_roots: vec![dist.clone()],
            ..EnvContext::default()
        };
        let mut prefs = Preferences::default();
        prefs.env_sources.insert("cef".into(), SourceMode::System);
        let launch =
            resolve_browser_launch_with_env(&data_dir, &prefs, &custom, &ctx, |_| None).unwrap();
        let expected = dist.join("Adlo Browser Engine").join(engine_binary_name());
        assert_eq!(launch, BrowserLaunch::Spawn { binary: expected });
    }
}
