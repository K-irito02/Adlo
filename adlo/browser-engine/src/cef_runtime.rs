//! CEF 158 runtime initialization (feature `cef`).
//!
//! Ported/trimmed from OpenCode `apps/browser-engine/src/cef_runtime.rs` (MIT):
//! initializes CEF with offscreen rendering + external message pump, strips
//! untrusted command-line switches and forwards pump work to the host loop.
//! Browser/tab creation, OSR frame handlers, input/IME forwarding, and the
//! `--cef-smoke` runtime check all drive the same `CefRuntime`/`CefTabManager`.

#![allow(unsafe_code)]

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

static PAINT_CALLS: AtomicU64 = AtomicU64::new(0);
static VIEW_RECT_CALLS: AtomicU64 = AtomicU64::new(0);
static SCREEN_INFO_CALLS: AtomicU64 = AtomicU64::new(0);
static CEF_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SOFTWARE_COMPOSITING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
const VIEW_WIDTH: i32 = 800;
const VIEW_HEIGHT: i32 = 600;

#[derive(Clone, Copy)]
struct Viewport {
    width: i32,
    height: i32,
    scale: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            width: VIEW_WIDTH,
            height: VIEW_HEIGHT,
            scale: 1.0,
        }
    }
}

type ViewportMap = Arc<std::sync::Mutex<HashMap<u64, Viewport>>>;

fn viewport_for(map: &ViewportMap, tab_id: u64) -> Viewport {
    map.lock()
        .ok()
        .and_then(|guard| guard.get(&tab_id).copied())
        .unwrap_or_default()
}

fn set_viewport(map: &ViewportMap, tab_id: u64, width_pt: f32, height_pt: f32, scale: f32) {
    if let Ok(mut guard) = map.lock() {
        guard.insert(
            tab_id,
            Viewport {
                width: width_pt.round().max(1.0) as i32,
                height: height_pt.round().max(1.0) as i32,
                scale: if scale.is_finite() && scale > 0.0 {
                    scale
                } else {
                    1.0
                },
            },
        );
    }
}

/// Select Skia software OSR compositing (CPU `CpuFrame`s) before CEF init.
pub fn set_software_compositing(enabled: bool) {
    SOFTWARE_COMPOSITING.store(enabled, Ordering::Relaxed);
}

static VERIFIED_EXTENSION_DIRS: std::sync::OnceLock<std::sync::Mutex<Vec<String>>> =
    std::sync::OnceLock::new();

fn verified_extension_dirs_slot() -> &'static std::sync::Mutex<Vec<String>> {
    VERIFIED_EXTENSION_DIRS.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// Add one verified unpacked extension directory to the CEF command line list.
pub fn register_verified_extension_dir(dir: String) {
    if let Ok(mut slot) = verified_extension_dirs_slot().lock() {
        if !slot.iter().any(|existing| existing == &dir) {
            slot.push(dir);
        }
    }
}

/// Snapshot of the verified unpacked extension directories for CEF startup.
pub fn verified_extension_dirs() -> Vec<String> {
    verified_extension_dirs_slot()
        .lock()
        .map(|slot| slot.clone())
        .unwrap_or_default()
}

fn normalize_extension_dir(path: &Path) -> String {
    let text = path.to_string_lossy().to_string();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

use crate::browser_data::CdpCallEntry;
use crate::downloads::{DownloadLedger, DownloadProgress};
use crate::engine_state::{EngineState, TabEvent};
use crate::server::EngineInfo;
use crate::wire::{DownloadFile, HostMsg, PointerBtn};

use cef::rc::Rc as _;
use cef::{
    App, BeforeDownloadCallback, Browser, BrowserHost, BrowserProcessHandler, BrowserSettings,
    CefString, Client, CommandLine, DevToolsMessageObserver, DisplayHandler, DownloadHandler,
    DownloadInterruptReason, DownloadItem, DownloadItemCallback, ImplApp,
    ImplBeforeDownloadCallback, ImplBrowser, ImplBrowserHost, ImplBrowserProcessHandler,
    ImplClient, ImplCommandLine, ImplDevToolsMessageObserver, ImplDisplayHandler,
    ImplDownloadHandler, ImplDownloadItem, ImplDownloadItemCallback, ImplFrame,
    ImplLifeSpanHandler, ImplLoadHandler, ImplRenderHandler, LifeSpanHandler, LoadHandler,
    PaintElementType, Rect, Registration, RenderHandler, Settings, WindowInfo, WrapApp,
    WrapBrowserProcessHandler, WrapClient, WrapDevToolsMessageObserver, WrapDisplayHandler,
    WrapDownloadHandler, WrapLifeSpanHandler, WrapLoadHandler, WrapRenderHandler, sys, wrap_app,
    wrap_browser_process_handler, wrap_client, wrap_dev_tools_message_observer,
    wrap_display_handler, wrap_download_handler, wrap_life_span_handler, wrap_load_handler,
    wrap_render_handler,
};

/// Host-loop wake-ups / CEF callback events (tab-scoped callbacks carry `tab_id`).
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Pump(i64),
    /// OSR paint callback arrived with a copied BGRA buffer.
    Frame {
        tab_id: u64,
        generation: u64,
        width: i32,
        height: i32,
        pixels: Arc<Vec<u8>>,
    },
    /// Main-frame loading state changed (`is_loading`).
    Loading {
        tab_id: u64,
        generation: u64,
        is_loading: i32,
    },
    /// The CEF browser is about to close.
    Closed {
        tab_id: u64,
        generation: u64,
    },
    /// A page download started or changed state.
    Download {
        tab_id: u64,
        generation: u64,
        file: DownloadFile,
    },
    /// Main-frame URL changed.
    Address {
        tab_id: u64,
        generation: u64,
        url: String,
    },
    /// Page title changed.
    Title {
        tab_id: u64,
        generation: u64,
        title: String,
    },
    /// A CDP method call result arrived from CEF.
    CdpResult {
        tab_id: u64,
        generation: u64,
        request_id: u64,
        ok: bool,
        result: serde_json::Value,
    },
    /// A CDP event arrived from CEF.
    CdpNotification {
        tab_id: u64,
        generation: u64,
        method: String,
        params: serde_json::Value,
    },
}

/// Compute the CEF API hash pointer for the pinned CEF 158 API version.
pub fn api_hash() -> usize {
    cef::api_hash(sys::CEF_API_VERSION_LAST, 0) as usize
}

/// Construct CEF's Args wrapper for the current process.
pub fn args_constructible() -> bool {
    let _args = cef::args::Args::new();
    true
}

/// Live CEF runtime handle; `Drop` calls `cef::shutdown`.
pub struct CefRuntime;

impl CefRuntime {
    /// Initialize CEF for an offscreen sidecar profile rooted at `profile_root`.
    /// Returns `Err` when CEF rejects initialization (e.g. version mismatch).
    pub fn initialize(profile_root: &Path, pump: Sender<Event>) -> Result<Self, String> {
        let _ = cef::api_hash(sys::CEF_API_VERSION_LAST, 0);
        let cache = profile_root.join("cache");
        std::fs::create_dir_all(&cache).map_err(|e| format!("create CEF cache dir: {e}"))?;
        let main_args = cef::args::Args::new();
        let mut app = AdloCefApp::new(pump);
        let settings = Settings {
            windowless_rendering_enabled: 1,
            external_message_pump: 1,
            no_sandbox: 1,
            root_cache_path: CefString::from(profile_root.to_string_lossy().as_ref()),
            cache_path: CefString::from(cache.to_string_lossy().as_ref()),
            persist_session_cookies: 1,
            log_severity: sys::cef_log_severity_t::LOGSEVERITY_WARNING.into(),
            log_file: CefString::from(profile_root.join("debug.log").to_string_lossy().as_ref()),
            ..Default::default()
        };
        let ok = cef::initialize(
            Some(main_args.as_main_args()),
            Some(&settings),
            Some(&mut app),
            std::ptr::null_mut(),
        );
        if ok == 1 {
            CEF_ACTIVE.store(true, Ordering::SeqCst);
            Ok(Self)
        } else {
            Err(format!("cef::initialize failed ({ok})"))
        }
    }
}

impl Drop for CefRuntime {
    fn drop(&mut self) {
        cef::shutdown();
        CEF_ACTIVE.store(false, Ordering::SeqCst);
    }
}

wrap_render_handler! {
    struct AdloRender {
        pump: Sender<Event>,
        tab_id: u64,
        generation: u64,
        viewports: ViewportMap,
    }

    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            VIEW_RECT_CALLS.fetch_add(1, Ordering::Relaxed);
            if let Some(rect) = rect {
                let viewport = viewport_for(&self.viewports, self.tab_id);
                *rect = Rect {
                    x: 0,
                    y: 0,
                    width: viewport.width,
                    height: viewport.height,
                };
            }
        }

        fn screen_info(
            &self,
            _browser: Option<&mut Browser>,
            info: Option<&mut cef::ScreenInfo>,
        ) -> ::std::os::raw::c_int {
            SCREEN_INFO_CALLS.fetch_add(1, Ordering::Relaxed);
            let Some(info) = info else { return 0 };
            let viewport = viewport_for(&self.viewports, self.tab_id);
            let rect = Rect {
                x: 0,
                y: 0,
                width: viewport.width,
                height: viewport.height,
            };
            info.device_scale_factor = viewport.scale;
            info.depth = 32;
            info.depth_per_component = 8;
            info.is_monochrome = 0;
            info.rect = rect.clone();
            info.available_rect = rect;
            1
        }

        fn on_accelerated_paint(
            &self,
            _browser: Option<&mut Browser>,
            type_: PaintElementType,
            _dirty: Option<&[Rect]>,
            info: Option<&cef::AcceleratedPaintInfo>,
        ) {
            PAINT_CALLS.fetch_add(1, Ordering::Relaxed);
            let Some(info) = info else { return };
            if type_ != PaintElementType::VIEW {
                return;
            }
            let width = info.extra.coded_size.width.max(0) as u32;
            let height = info.extra.coded_size.height.max(0) as u32;
            match crate::shared_texture_readback::read_shared_texture(
                info.shared_texture_handle,
                width,
                height,
            ) {
                Ok(pixels) => {
                    let _ = self.pump.send(Event::Frame {
                        tab_id: self.tab_id,
                        generation: self.generation,
                        width: width as i32,
                        height: height as i32,
                        pixels: Arc::new(pixels),
                    });
                },
                Err(_) => {
                    // Readback failure must not leak a process-local HANDLE as a shared texture.
                    // Hosts that need CPU frames request `software_frames` in Hello so CEF uses
                    // on_paint instead of accelerated OSR.
                },
            }
        }

        fn on_paint(
            &self,
            _browser: Option<&mut Browser>,
            _type_: PaintElementType,
            _dirty: Option<&[Rect]>,
            buffer: *const u8,
            width: i32,
            height: i32,
        ) {
            PAINT_CALLS.fetch_add(1, Ordering::Relaxed);
            if buffer.is_null() || width <= 0 || height <= 0 {
                return;
            }
            let Some(len) = (width as usize)
                .checked_mul(height as usize)
                .and_then(|n| n.checked_mul(4))
            else {
                return;
            };
            // SAFETY: buffer is checked non-null and width/height are positive;
            // CEF's on_paint supplies a BGRA buffer of width*height*4 bytes.
            let pixels = unsafe { std::slice::from_raw_parts(buffer, len) }.to_vec();
            let _ = self.pump.send(Event::Frame {
                tab_id: self.tab_id,
                generation: self.generation,
                width,
                height,
                pixels: Arc::new(pixels),
            });
        }
    }
}

wrap_load_handler! {
    struct AdloLoad {
        pump: Sender<Event>,
        tab_id: u64,
        generation: u64,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: ::std::os::raw::c_int,
            _can_go_back: ::std::os::raw::c_int,
            _can_go_forward: ::std::os::raw::c_int,
        ) {
            let _ = self.pump.send(Event::Loading {
                tab_id: self.tab_id,
                generation: self.generation,
                is_loading,
            });
        }
    }
}

wrap_display_handler! {
    struct AdloDisplay {
        pump: Sender<Event>,
        tab_id: u64,
        generation: u64,
    }

    impl DisplayHandler {
        fn on_address_change(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut cef::Frame>,
            url: Option<&CefString>,
        ) {
            if let Some(url) = url {
                let _ = self.pump.send(Event::Address {
                    tab_id: self.tab_id,
                    generation: self.generation,
                    url: url.to_string(),
                });
            }
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let Some(title) = title {
                let _ = self.pump.send(Event::Title {
                    tab_id: self.tab_id,
                    generation: self.generation,
                    title: title.to_string(),
                });
            }
        }
    }
}

wrap_life_span_handler! {
    struct AdloLife {
        pump: Sender<Event>,
        tab_id: u64,
        generation: u64,
    }

    impl LifeSpanHandler {
        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            let _ = self.pump.send(Event::Closed { tab_id: self.tab_id, generation: self.generation });
        }
    }
}

fn interrupt_reason_label(reason: &DownloadInterruptReason) -> String {
    use DownloadInterruptReason as R;
    if *reason == R::USER_CANCELED {
        "canceled".to_string()
    } else if *reason == R::NETWORK_FAILED {
        "network_failed".to_string()
    } else if *reason == R::NETWORK_TIMEOUT {
        "network_timeout".to_string()
    } else if *reason == R::NETWORK_DISCONNECTED {
        "network_disconnected".to_string()
    } else if *reason == R::FILE_NO_SPACE {
        "file_no_space".to_string()
    } else if *reason == R::FILE_TOO_LARGE {
        "too_large".to_string()
    } else if *reason == R::FILE_ACCESS_DENIED {
        "file_access_denied".to_string()
    } else if *reason == R::CRASH {
        "crash".to_string()
    } else {
        format!("interrupt_{}", reason.get_raw())
    }
}

wrap_download_handler! {
    struct AdloDownload {
        pump: Sender<Event>,
        tab_id: u64,
        generation: u64,
        download_dir: std::path::PathBuf,
        ledger: Arc<std::sync::Mutex<DownloadLedger>>,
    }

    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> ::std::os::raw::c_int {
            1
        }

        fn on_before_download(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> ::std::os::raw::c_int {
            let Some(item) = download_item else { return 0 };
            let cef_id = item.id();
            let suggested = suggested_name.map(|name| name.to_string()).unwrap_or_default();
            let mime = CefString::from(&item.mime_type()).to_string();
            let url = CefString::from(&item.url()).to_string();
            let source_url = if url.is_empty() { None } else { Some(url) };
            let file = {
                let Ok(mut ledger) = self.ledger.lock() else { return 0 };
                match ledger.begin(cef_id, &suggested, &mime, source_url, &self.download_dir) {
                    Ok(file) => file,
                    Err(_) => return 0,
                }
            };
            let Some(callback) = callback else { return 0 };
            callback.cont(Some(&CefString::from(file.path.as_str())), 0);
            let _ = self.pump.send(Event::Download {
                tab_id: self.tab_id,
                generation: self.generation,
                file,
            });
            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            let Some(item) = download_item else { return };
            let cef_id = item.id();
            let interrupted = item.is_interrupted() != 0;
            let progress = DownloadProgress {
                received: u64::try_from(item.received_bytes()).unwrap_or(0),
                total: u64::try_from(item.total_bytes()).unwrap_or(0),
                complete: item.is_complete() != 0,
                canceled: item.is_canceled() != 0,
                interrupted,
                interrupt_reason: interrupted
                    .then(|| interrupt_reason_label(&item.interrupt_reason())),
                full_path: Some(CefString::from(&item.full_path()).to_string()),
                mime: Some(CefString::from(&item.mime_type()).to_string()),
            };
            let updated = {
                let Ok(mut ledger) = self.ledger.lock() else { return };
                ledger.update(cef_id, progress)
            };
            if let Some((file, cancel)) = updated {
                if cancel && let Some(callback) = callback {
                    callback.cancel();
                }
                let _ = self.pump.send(Event::Download {
                    tab_id: self.tab_id,
                    generation: self.generation,
                    file,
                });
            }
        }
    }
}

wrap_dev_tools_message_observer! {
    struct AdloDevTools {
        pump: Sender<Event>,
        tab_id: u64,
        generation: u64,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_message(
            &self,
            _browser: Option<&mut Browser>,
            _message: Option<&[u8]>,
        ) -> ::std::os::raw::c_int {
            0
        }

        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            let value = result
                .filter(|bytes| !bytes.is_empty())
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok())
                .unwrap_or(serde_json::Value::Null);
            let _ = self.pump.send(Event::CdpResult {
                tab_id: self.tab_id,
                generation: self.generation,
                request_id: message_id.max(0) as u64,
                ok: success != 0,
                result: value,
            });
        }

        fn on_dev_tools_event(
            &self,
            _browser: Option<&mut Browser>,
            method: Option<&CefString>,
            params: Option<&[u8]>,
        ) {
            let Some(method) = method else { return };
            let method = method.to_string();
            let params = params
                .filter(|bytes| !bytes.is_empty())
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok())
                .unwrap_or(serde_json::Value::Null);
            let _ = self.pump.send(Event::CdpNotification {
                tab_id: self.tab_id,
                generation: self.generation,
                method,
                params,
            });
        }
    }
}

wrap_client! {
    struct AdloClient {
        render: RenderHandler,
        load: LoadHandler,
        life: LifeSpanHandler,
        display: DisplayHandler,
        download: DownloadHandler,
    }

    impl Client {
        fn render_handler(&self) -> Option<RenderHandler> {
            Some(self.render.clone())
        }
        fn load_handler(&self) -> Option<LoadHandler> {
            Some(self.load.clone())
        }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(self.life.clone())
        }
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(self.display.clone())
        }
        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(self.download.clone())
        }
    }
}

fn create_offscreen_browser_with_downloads(
    url: &str,
    pump: Option<Sender<Event>>,
    tab_id: u64,
    generation: u64,
    software_frames: bool,
    download_dir: &Path,
    downloads: Arc<std::sync::Mutex<DownloadLedger>>,
    viewports: ViewportMap,
) -> Option<Browser> {
    if !CEF_ACTIVE.load(Ordering::SeqCst) {
        return None;
    }
    let initial = viewport_for(&viewports, tab_id);
    let mut window = WindowInfo::default().set_as_windowless(Default::default());
    window.bounds = Rect {
        x: 0,
        y: 0,
        width: initial.width,
        height: initial.height,
    };
    window.shared_texture_enabled =
        if software_frames || SOFTWARE_COMPOSITING.load(Ordering::Relaxed) {
            0
        } else {
            1
        };
    let settings = BrowserSettings {
        windowless_frame_rate: 60,
        background_color: 0xFF20_2020,
        ..Default::default()
    };
    let pump = pump.unwrap_or_else(discard_pump);
    let mut client = AdloClient::new(
        AdloRender::new(pump.clone(), tab_id, generation, viewports),
        AdloLoad::new(pump.clone(), tab_id, generation),
        AdloLife::new(pump.clone(), tab_id, generation),
        AdloDisplay::new(pump.clone(), tab_id, generation),
        AdloDownload::new(
            pump,
            tab_id,
            generation,
            download_dir.to_path_buf(),
            downloads,
        ),
    );
    cef::browser_host_create_browser_sync(
        Some(&window),
        Some(&mut client),
        Some(&CefString::from(url)),
        Some(&settings),
        None,
        None,
    )
}

fn discard_pump() -> Sender<Event> {
    let (tx, _rx) = std::sync::mpsc::channel();
    tx
}

/// Handle a Chromium subprocess launch (`--type=...`) via `cef::execute_process`.
/// Returns `Some(exit_code)` when this process is a CEF subprocess.
pub fn maybe_handle_subprocess() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if !args.iter().skip(1).any(|arg| arg.starts_with("--type=")) {
        return None;
    }
    let _ = cef::api_hash(sys::CEF_API_VERSION_LAST, 0);
    let main_args = cef::args::Args::new();
    let (pump_tx, _pump_rx) = mpsc::channel();
    let mut app = AdloCefApp::new(pump_tx);
    let code = cef::execute_process(
        Some(main_args.as_main_args()),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    Some(code)
}

/// Real CEF OSR smoke: initialize CEF, open an offscreen browser at `url`, pump
/// the message loop until a frame paints or `timeout_ms` elapses, then report
/// what callbacks arrived as JSON.
pub fn osr_smoke(profile_root: &Path, url: &str, timeout_ms: u64) -> Result<String, String> {
    SOFTWARE_COMPOSITING.store(
        std::env::var_os("ADLO_CEF_SOFTWARE").is_some(),
        Ordering::Relaxed,
    );
    let (pump_tx, pump_rx) = mpsc::channel();
    let runtime = CefRuntime::initialize(profile_root, pump_tx.clone())?;
    let mut tabs = CefTabManager::new();
    tabs.set_download_dir(profile_root.join("adlo-page-downloads"));
    let started = std::time::Instant::now();
    if tabs.open_tab(1, url, Some(pump_tx.clone())).is_none() {
        return Err("browser_host_create_browser_sync returned None".to_string());
    }
    let mut frames = 0u64;
    let mut first_frame: Option<(u32, u32, usize)> = None;
    let mut loading_events: Vec<bool> = Vec::new();
    let mut pump_events = 0u64;
    let mut downloads = 0u64;
    let mut last_download: Option<DownloadFile> = None;
    let mut loaded = false;
    let mut closed = false;
    PAINT_CALLS.store(0, Ordering::Relaxed);
    VIEW_RECT_CALLS.store(0, Ordering::Relaxed);
    SCREEN_INFO_CALLS.store(0, Ordering::Relaxed);
    let deadline = started + std::time::Duration::from_millis(timeout_ms);
    while std::time::Instant::now() < deadline {
        if let Some(host) = tabs.host(1) {
            host.was_hidden(0);
            host.set_focus(1);
            host.notify_screen_info_changed();
            host.was_resized();
            host.invalidate(PaintElementType::VIEW);
        }
        cef::do_message_loop_work();
        while let Ok(event) = pump_rx.try_recv() {
            match event {
                Event::Pump(_) => pump_events += 1,
                Event::Frame {
                    width,
                    height,
                    pixels,
                    ..
                } => {
                    frames += 1;
                    if first_frame.is_none() {
                        first_frame =
                            Some((width.max(0) as u32, height.max(0) as u32, pixels.len()));
                    }
                }
                Event::Loading { is_loading, .. } => {
                    let now_loading = is_loading != 0;
                    if loading_events.last() != Some(&now_loading) {
                        loading_events.push(now_loading);
                    }
                    if !now_loading && loading_events.iter().any(|&v| v) {
                        loaded = true;
                    }
                }
                Event::Closed { .. } => closed = true,
                Event::Download { file, .. } => {
                    downloads += 1;
                    last_download = Some(file);
                }
                Event::Address { .. } | Event::Title { .. } => {}
                Event::CdpResult { .. } | Event::CdpNotification { .. } => {}
            }
        }
        if frames > 0 && (loaded || loading_events.len() >= 2) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    tabs.close_tab(1);
    for _ in 0..20 {
        cef::do_message_loop_work();
        while let Ok(event) = pump_rx.try_recv() {
            if matches!(event, Event::Closed { .. }) {
                closed = true;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    drop(tabs);
    drop(runtime);
    let elapsed_ms = started.elapsed().as_millis() as u64;
    Ok(serde_json::json!({
        "ok": frames > 0,
        "url": url,
        "elapsed_ms": elapsed_ms,
        "frames": frames,
        "first_frame": first_frame.map(|(width, height, bytes)| serde_json::json!({
            "width": width,
            "height": height,
            "bytes": bytes,
        })),
        "loading_events": loading_events,
        "loaded": loaded,
        "closed": closed,
        "pump_events": pump_events,
        "paint_calls": PAINT_CALLS.load(Ordering::Relaxed),
        "view_rect_calls": VIEW_RECT_CALLS.load(Ordering::Relaxed),
        "screen_info_calls": SCREEN_INFO_CALLS.load(Ordering::Relaxed),
        "downloads": downloads,
        "last_download": last_download,
    })
    .to_string())
}

/// Owns the live `tab_id → CEF Browser` mapping and drives real browser hosts.
/// Must be used on the CEF UI thread.
pub struct CefTabManager {
    tabs: HashMap<u64, Browser>,
    devtools_observers: HashMap<u64, DevToolsMessageObserver>,
    devtools_registrations: HashMap<u64, Registration>,
    download_dir: std::path::PathBuf,
    downloads: Arc<std::sync::Mutex<DownloadLedger>>,
    viewports: ViewportMap,
    next_generation: u64,
    tab_generations: HashMap<u64, u64>,
    software_frames: bool,
    close_tab_calls: u64,
}

impl Default for CefTabManager {
    fn default() -> Self {
        Self {
            tabs: HashMap::new(),
            devtools_observers: HashMap::new(),
            devtools_registrations: HashMap::new(),
            download_dir: std::env::temp_dir().join("adlo-browser-engine-downloads"),
            downloads: Arc::new(std::sync::Mutex::new(DownloadLedger::new())),
            viewports: Arc::new(std::sync::Mutex::new(HashMap::new())),
            next_generation: 0,
            tab_generations: HashMap::new(),
            software_frames: false,
            close_tab_calls: 0,
        }
    }
}

impl CefTabManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_download_dir(&mut self, dir: std::path::PathBuf) {
        self.download_dir = dir;
    }

    pub fn set_software_frames(&mut self, enabled: bool) {
        self.software_frames = enabled;
    }

    /// Create a windowless browser for `tab_id` and remember it.
    pub fn open_tab(
        &mut self,
        tab_id: u64,
        url: &str,
        pump: Option<Sender<Event>>,
    ) -> Option<&Browser> {
        if self.tabs.contains_key(&tab_id) {
            self.close_tab(tab_id);
        }
        self.next_generation = self.next_generation.saturating_add(1);
        let generation = self.next_generation;
        let observer_pump = pump.clone().unwrap_or_else(discard_pump);
        let browser = create_offscreen_browser_with_downloads(
            url,
            pump,
            tab_id,
            generation,
            self.software_frames,
            &self.download_dir,
            Arc::clone(&self.downloads),
            Arc::clone(&self.viewports),
        )?;
        self.tab_generations.insert(tab_id, generation);
        if let Some(host) = browser.host() {
            let mut observer = AdloDevTools::new(observer_pump, tab_id, generation);
            if let Some(registration) = host.add_dev_tools_message_observer(Some(&mut observer)) {
                self.devtools_observers.insert(tab_id, observer);
                self.devtools_registrations.insert(tab_id, registration);
            }
            host.was_hidden(0);
            host.was_resized();
            host.invalidate(PaintElementType::VIEW);
        }
        self.tabs.insert(tab_id, browser);
        self.tabs.get(&tab_id)
    }

    /// Send one raw CDP JSON message to the tab's CEF browser host.
    pub fn send_dev_tools_message(
        &self,
        tab_id: u64,
        request_id: i32,
        method: &str,
        params: serde_json::Value,
        session_id: Option<&str>,
    ) -> bool {
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        let params = if params.is_null() {
            serde_json::json!({})
        } else {
            params
        };
        let mut message = serde_json::json!({"id": request_id, "method": method, "params": params});
        if let Some(session_id) = session_id.filter(|value| !value.trim().is_empty())
            && let Some(object) = message.as_object_mut()
        {
            object.insert(
                "sessionId".to_string(),
                serde_json::Value::String(session_id.to_string()),
            );
        }
        let Ok(bytes) = serde_json::to_vec(&message) else {
            return false;
        };
        host.send_dev_tools_message(Some(&bytes)) != 0
    }

    pub fn host(&self, tab_id: u64) -> Option<BrowserHost> {
        self.tabs.get(&tab_id).and_then(|browser| browser.host())
    }

    pub fn navigate(&self, tab_id: u64, url: &str) -> bool {
        let Some(browser) = self.tabs.get(&tab_id) else {
            return false;
        };
        let Some(frame) = browser.main_frame() else {
            return false;
        };
        frame.load_url(Some(&CefString::from(url)));
        true
    }

    pub fn go_back(&self, tab_id: u64) -> bool {
        let Some(browser) = self.tabs.get(&tab_id) else {
            return false;
        };
        browser.go_back();
        true
    }

    pub fn go_forward(&self, tab_id: u64) -> bool {
        let Some(browser) = self.tabs.get(&tab_id) else {
            return false;
        };
        browser.go_forward();
        true
    }

    pub fn reload(&self, tab_id: u64, ignore_cache: bool) -> bool {
        let Some(browser) = self.tabs.get(&tab_id) else {
            return false;
        };
        if ignore_cache {
            browser.reload_ignore_cache();
        } else {
            browser.reload();
        }
        true
    }

    pub fn stop(&self, tab_id: u64) -> bool {
        let Some(browser) = self.tabs.get(&tab_id) else {
            return false;
        };
        browser.stop_load();
        true
    }

    pub fn resize(&self, tab_id: u64, width_pt: f32, height_pt: f32, scale: f32) -> bool {
        set_viewport(&self.viewports, tab_id, width_pt, height_pt, scale);
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        host.notify_screen_info_changed();
        host.was_resized();
        host.invalidate(PaintElementType::VIEW);
        true
    }

    pub fn tab_ids(&self) -> Vec<u64> {
        self.tabs.keys().copied().collect()
    }

    pub fn history(&self, tab_id: u64) -> Option<(bool, bool)> {
        let browser = self.tabs.get(&tab_id)?;
        Some((browser.can_go_back() != 0, browser.can_go_forward() != 0))
    }

    pub fn set_focus(&self, tab_id: u64, focused: bool) -> bool {
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        host.set_focus(i32::from(focused));
        true
    }

    #[cfg(test)]
    pub fn close_tab_calls(&self) -> u64 {
        self.close_tab_calls
    }

    pub fn generation(&self, tab_id: u64) -> Option<u64> {
        self.tab_generations.get(&tab_id).copied()
    }

    pub fn set_viewport(&self, tab_id: u64, width_pt: f32, height_pt: f32, scale: f32) {
        set_viewport(&self.viewports, tab_id, width_pt, height_pt, scale);
    }

    #[cfg(test)]
    pub fn viewport_bounds(&self, tab_id: u64) -> Option<(i32, i32, f32)> {
        self.viewports
            .lock()
            .ok()
            .and_then(|guard| guard.get(&tab_id).map(|v| (v.width, v.height, v.scale)))
    }

    pub fn close_tab(&mut self, tab_id: u64) -> bool {
        self.close_tab_calls = self.close_tab_calls.saturating_add(1);
        self.tab_generations.remove(&tab_id);
        if let Ok(mut guard) = self.viewports.lock() {
            guard.remove(&tab_id);
        }
        self.devtools_observers.remove(&tab_id);
        self.devtools_registrations.remove(&tab_id);
        let Some(browser) = self.tabs.remove(&tab_id) else {
            return false;
        };
        if let Some(host) = browser.host() {
            host.close_browser(1);
        }
        true
    }

    pub fn send_mouse_move(&self, tab_id: u64, x: f32, y: f32, mods: u8, leave: bool) -> bool {
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        let event = cef::MouseEvent {
            x: x.round() as i32,
            y: y.round() as i32,
            modifiers: cef_mods(mods),
        };
        host.send_mouse_move_event(Some(&event), i32::from(leave));
        true
    }

    pub fn send_mouse_click(
        &self,
        tab_id: u64,
        x: f32,
        y: f32,
        button: PointerBtn,
        up: bool,
        clicks: u32,
        mods: u8,
    ) -> bool {
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        let event = cef::MouseEvent {
            x: x.round() as i32,
            y: y.round() as i32,
            modifiers: cef_mods(mods),
        };
        let button = match button {
            PointerBtn::Primary => sys::cef_mouse_button_type_t::MBT_LEFT.into(),
            PointerBtn::Secondary => sys::cef_mouse_button_type_t::MBT_RIGHT.into(),
            PointerBtn::Middle => sys::cef_mouse_button_type_t::MBT_MIDDLE.into(),
        };
        host.send_mouse_click_event(Some(&event), button, i32::from(up), clicks as i32);
        true
    }

    pub fn send_wheel(&self, tab_id: u64, x: f32, y: f32, dx: f32, dy: f32, mods: u8) -> bool {
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        let event = cef::MouseEvent {
            x: x.round() as i32,
            y: y.round() as i32,
            modifiers: cef_mods(mods),
        };
        host.send_mouse_wheel_event(Some(&event), dx.round() as i32, dy.round() as i32);
        true
    }

    pub fn send_key(
        &self,
        tab_id: u64,
        down: bool,
        text: Option<&str>,
        named: Option<&str>,
        mods: u8,
    ) -> bool {
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        for event in key_sequence(down, text, named, mods) {
            host.send_key_event(Some(&event));
        }
        true
    }

    pub fn send_ime(&self, tab_id: u64, commit: Option<&str>, preedit: Option<&str>) -> bool {
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        let range = cef::Range { from: 0, to: 0 };
        if let Some(commit) = commit {
            host.ime_commit_text(Some(&CefString::from(commit)), Some(&range), 0);
        } else if let Some(preedit) = preedit {
            if preedit.is_empty() {
                host.ime_cancel_composition();
            } else {
                let end = u32::try_from(preedit.encode_utf16().count()).unwrap_or(u32::MAX);
                let selection = cef::Range { from: end, to: end };
                host.ime_set_composition(
                    Some(&CefString::from(preedit)),
                    None,
                    Some(&range),
                    Some(&selection),
                );
            }
        }
        true
    }
}

fn key_event_fields(text: Option<&str>, named: Option<&str>) -> (i32, u16) {
    let code = named.map(named_key_code).unwrap_or(0);
    let character = text
        .and_then(|value| value.encode_utf16().next())
        .or_else(|| (code == 32).then_some(b' ' as u16))
        .unwrap_or(0);
    (code, character)
}

fn key_events(
    down: bool,
    text: Option<&str>,
    named: Option<&str>,
    mods: u8,
) -> (cef::KeyEvent, Option<cef::KeyEvent>) {
    let (windows_code, character) = key_event_fields(text, named);
    let modifiers = cef_mods(mods);
    let key_type = if down {
        sys::cef_key_event_type_t::KEYEVENT_RAWKEYDOWN
    } else {
        sys::cef_key_event_type_t::KEYEVENT_KEYUP
    };
    let event = cef::KeyEvent {
        type_: key_type.into(),
        modifiers,
        windows_key_code: windows_code,
        native_key_code: windows_code,
        character,
        unmodified_character: character,
        ..Default::default()
    };
    let char_event = (down && text.is_some() && character != 0).then(|| cef::KeyEvent {
        type_: sys::cef_key_event_type_t::KEYEVENT_CHAR.into(),
        modifiers,
        windows_key_code: windows_code,
        native_key_code: windows_code,
        character,
        unmodified_character: character,
        ..Default::default()
    });
    (event, char_event)
}

fn closed_matches_generation(current: Option<&u64>, event: u64) -> bool {
    current.is_some_and(|generation| *generation == event)
}

fn key_sequence(
    down: bool,
    text: Option<&str>,
    named: Option<&str>,
    mods: u8,
) -> Vec<cef::KeyEvent> {
    let (main, char_event) = key_events(down, text, named, mods);
    let mut events = vec![main];
    if let Some(char_event) = char_event {
        events.push(char_event);
    }
    events
}

fn prepare_open_tab_meta(
    tabs: &mut CefTabManager,
    generations: &mut HashMap<u64, u64>,
    tab_id: u64,
    width_pt: f32,
    height_pt: f32,
    scale: f32,
) {
    generations.remove(&tab_id);
    let _ = tabs.close_tab(tab_id);
    tabs.set_viewport(tab_id, width_pt, height_pt, scale);
}

fn named_key_code(named: &str) -> i32 {
    match named.to_ascii_lowercase().as_str() {
        "backspace" => 8,
        "tab" => 9,
        "enter" | "return" => 13,
        "escape" | "esc" => 27,
        "space" => 32,
        "pageup" => 33,
        "pagedown" => 34,
        "end" => 35,
        "home" => 36,
        "arrowleft" | "left" => 37,
        "arrowup" | "up" => 38,
        "arrowright" | "right" => 39,
        "arrowdown" | "down" => 40,
        "delete" => 46,
        _ => 0,
    }
}

fn cef_mods(bits: u8) -> u32 {
    let mut flags = 0u32;
    for (bit, flag) in [
        (1u8, sys::cef_event_flags_t::EVENTFLAG_SHIFT_DOWN),
        (2u8, sys::cef_event_flags_t::EVENTFLAG_CONTROL_DOWN),
        (4u8, sys::cef_event_flags_t::EVENTFLAG_ALT_DOWN),
        (8u8, sys::cef_event_flags_t::EVENTFLAG_COMMAND_DOWN),
    ] {
        if bits & bit != 0 {
            flags |= flag.0 as u32;
        }
    }
    flags
}

/// Socket session binding `EngineState` (wire replies) to `CefTabManager`
/// (real CEF browsers) and the CEF callback event pump.
pub struct CefSession {
    state: EngineState,
    tabs: CefTabManager,
    pump_tx: Sender<Event>,
    pump_rx: Receiver<Event>,
    next_frame_id: u64,
    profile_root: Option<std::path::PathBuf>,
    tab_generations: HashMap<u64, u64>,
}

impl CefSession {
    pub fn new() -> Self {
        let (pump_tx, pump_rx) = mpsc::channel();
        Self {
            state: EngineState::new(),
            tabs: CefTabManager::new(),
            pump_tx,
            pump_rx,
            next_frame_id: 0,
            profile_root: None,
            tab_generations: HashMap::new(),
        }
    }

    pub fn set_profile_root(&mut self, profile_root: std::path::PathBuf) {
        self.state.set_profile_root(&profile_root);
        self.profile_root = Some(profile_root);
    }

    fn reload_extension_from_disk(
        &mut self,
        ext_id: &str,
        profile_root: &Path,
    ) -> Result<(), String> {
        let root = profile_root.join("extensions");
        let crx_path = root.join("installed").join(format!("{ext_id}.crx"));
        let bytes = std::fs::read(&crx_path)
            .map_err(|e| format!("read persisted extension {ext_id}.crx: {e}"))?;
        self.state.reload_extension_crx(ext_id, &bytes, &root)?;
        let dir = normalize_extension_dir(&root.join(ext_id));
        register_verified_extension_dir(dir);
        Ok(())
    }

    fn cdp_response_line(
        &self,
        tab_id: u64,
        request_id: u64,
        ok: bool,
        result: serde_json::Value,
    ) -> Vec<String> {
        crate::protocol::encode_line(&crate::wire::EngineMsg::CdpResponse {
            tab_id,
            request_id,
            ok,
            result,
        })
        .map(|line| vec![line])
        .unwrap_or_default()
    }

    fn dispatch_cdp_call(&mut self, entry: CdpCallEntry, params: serde_json::Value) -> Vec<String> {
        let (tab_id, request_id) = (entry.tab_id, entry.request_id);
        if !self.state.cdp.begin(entry.clone()) {
            return self.cdp_response_line(
                tab_id,
                request_id,
                false,
                serde_json::json!({"error": "duplicate or invalid CDP request"}),
            );
        }
        let Ok(message_id) = i32::try_from(request_id) else {
            self.state.cdp.complete(tab_id, request_id);
            return self.cdp_response_line(
                tab_id,
                request_id,
                false,
                serde_json::json!({"error": "CDP request id out of range"}),
            );
        };
        if entry
            .frame_id
            .as_deref()
            .is_some_and(|frame| !frame.trim().is_empty())
        {
            self.state.cdp.complete(tab_id, request_id);
            return self.cdp_response_line(
                tab_id,
                request_id,
                false,
                serde_json::json!({"error": "frame_id ownership is not supported"}),
            );
        }
        if !self.tabs.send_dev_tools_message(
            tab_id,
            message_id,
            &entry.method,
            params,
            entry.session_id.as_deref(),
        ) {
            self.state.cdp.complete(tab_id, request_id);
            return self.cdp_response_line(
                tab_id,
                request_id,
                false,
                serde_json::json!({"error": "send_dev_tools_message failed"}),
            );
        }
        Vec::new()
    }

    /// Parse one wire line, drive real CEF commands, and return outbound lines
    /// (wire replies + any drained CEF callback updates).
    pub fn handle_line(&mut self, line: &str, info: EngineInfo) -> Result<Vec<String>, String> {
        let msg = HostMsg::from_json_str(line).map_err(|e| e.to_string())?;
        if let HostMsg::Hello {
            software_frames, ..
        } = &msg
        {
            self.tabs.set_software_frames(*software_frames);
        }
        if let HostMsg::CdpCall {
            tab_id,
            request_id,
            method,
            params,
            session_id,
        } = &msg
        {
            let entry = CdpCallEntry {
                tab_id: *tab_id,
                request_id: *request_id,
                method: method.clone(),
                session_id: session_id.clone(),
                typed: false,
                frame_id: None,
            };
            let mut out = self.dispatch_cdp_call(entry, params.clone());
            out.extend(self.poll_events());
            return Ok(out);
        }
        if let HostMsg::TypedCdpCall {
            tab_id,
            request_id,
            method,
            params,
            session_id,
            frame_id,
            ..
        } = &msg
        {
            let entry = CdpCallEntry {
                tab_id: *tab_id,
                request_id: *request_id,
                method: method.clone(),
                session_id: session_id.clone(),
                typed: true,
                frame_id: frame_id.clone(),
            };
            let mut out = self.dispatch_cdp_call(entry, params.clone());
            out.extend(self.poll_events());
            return Ok(out);
        }
        if let HostMsg::ReloadExtension { ext_id } = &msg
            && let Some(profile_root) = self.profile_root.clone()
        {
            let (ok, error) = match self.reload_extension_from_disk(ext_id, &profile_root) {
                Ok(()) => (true, None),
                Err(error) => (false, Some(error)),
            };
            let reply = crate::protocol::encode_line(&crate::wire::EngineMsg::ExtensionReloaded {
                ext_id: ext_id.clone(),
                ok,
                error,
            })
            .map_err(|e| e.to_string())?;
            let mut out = vec![reply];
            out.extend(self.poll_events());
            return Ok(out);
        }
        match &msg {
            HostMsg::OpenTab {
                tab_id,
                url,
                width_pt,
                height_pt,
                scale,
                ..
            } => {
                prepare_open_tab_meta(
                    &mut self.tabs,
                    &mut self.tab_generations,
                    *tab_id,
                    *width_pt,
                    *height_pt,
                    *scale,
                );
                let _ = self.tabs.open_tab(*tab_id, url, Some(self.pump_tx.clone()));
                if let Some(generation) = self.tabs.generation(*tab_id) {
                    self.tab_generations.insert(*tab_id, generation);
                }
            }
            HostMsg::Navigate { tab_id, url } => {
                self.tabs.navigate(*tab_id, url);
            }
            HostMsg::Back { tab_id } => {
                self.tabs.go_back(*tab_id);
            }
            HostMsg::Forward { tab_id } => {
                self.tabs.go_forward(*tab_id);
            }
            HostMsg::Reload {
                tab_id,
                ignore_cache,
            } => {
                self.tabs.reload(*tab_id, *ignore_cache);
            }
            HostMsg::Stop { tab_id } => {
                self.tabs.stop(*tab_id);
            }
            HostMsg::FocusTab { tab_id, focused } => {
                self.tabs.set_focus(*tab_id, *focused);
            }
            HostMsg::Resize {
                tab_id,
                width_pt,
                height_pt,
                scale,
            } => {
                self.tabs.resize(*tab_id, *width_pt, *height_pt, *scale);
            }
            HostMsg::CloseTab { tab_id } => {
                self.tabs.close_tab(*tab_id);
            }
            HostMsg::MouseMove {
                tab_id,
                x,
                y,
                mods,
                leave,
            } => {
                self.tabs.send_mouse_move(*tab_id, *x, *y, *mods, *leave);
            }
            HostMsg::MouseButton {
                tab_id,
                x,
                y,
                button,
                up,
                clicks,
                mods,
            } => {
                self.tabs
                    .send_mouse_click(*tab_id, *x, *y, *button, *up, *clicks, *mods);
            }
            HostMsg::Wheel {
                tab_id,
                x,
                y,
                dx,
                dy,
                mods,
            } => {
                self.tabs.send_wheel(*tab_id, *x, *y, *dx, *dy, *mods);
            }
            HostMsg::Key {
                tab_id,
                down,
                text,
                named,
                mods,
            } => {
                self.tabs
                    .send_key(*tab_id, *down, text.as_deref(), named.as_deref(), *mods);
            }
            HostMsg::Ime {
                tab_id,
                commit,
                preedit,
            } => {
                self.tabs
                    .send_ime(*tab_id, commit.as_deref(), preedit.as_deref());
            }
            _ => {}
        }
        let mut out = self.state.handle(msg, info);
        out.extend(self.poll_events());
        Ok(out)
    }

    /// Initialize the CEF runtime wired to this session's event pump.
    pub fn initialize_cef(&self, profile_root: &Path) -> Result<CefRuntime, String> {
        CefRuntime::initialize(profile_root, self.pump_tx.clone())
    }

    /// Drive one CEF message-loop turn and drain resulting wire lines.
    pub fn pump(&mut self) -> Vec<String> {
        cef::do_message_loop_work();
        let mut out = self.poll_events();
        out.extend(self.sync_history());
        out
    }

    fn apply_closed_event(&mut self, tab_id: u64, generation: u64) -> Vec<String> {
        if !closed_matches_generation(self.tab_generations.get(&tab_id), generation) {
            return Vec::new();
        }
        self.tab_generations.remove(&tab_id);
        self.state.apply_tab_event(tab_id, TabEvent::Closed)
    }

    fn event_matches_generation(&self, tab_id: u64, generation: u64) -> bool {
        closed_matches_generation(self.tab_generations.get(&tab_id), generation)
    }

    fn sync_history(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        for tab_id in self.tabs.tab_ids() {
            let Some((can_go_back, can_go_forward)) = self.tabs.history(tab_id) else {
                continue;
            };
            out.extend(self.state.apply_tab_event(
                tab_id,
                TabEvent::History {
                    can_go_back,
                    can_go_forward,
                },
            ));
        }
        out
    }

    /// Verify a CRX3 archive, unpack it under `profile_root/extensions/<id>` and
    /// register the unpacked directory for the next CEF `--load-extension` list.
    pub fn load_verified_crx(
        &mut self,
        crx_bytes: &[u8],
        profile_root: &Path,
    ) -> Result<String, String> {
        let root = profile_root.join("extensions");
        let id = self.state.install_extension_crx(crx_bytes, &root)?;
        let installed = root.join("installed");
        std::fs::create_dir_all(&installed)
            .map_err(|e| format!("create installed extension dir: {e}"))?;
        std::fs::write(installed.join(format!("{id}.crx")), crx_bytes)
            .map_err(|e| format!("persist extension {id}.crx: {e}"))?;
        let dir = normalize_extension_dir(&root.join(&id));
        register_verified_extension_dir(dir);
        Ok(id)
    }

    /// Drain CEF callback events into wire `TabUpdate`/`TabClosed` lines.
    pub fn poll_events(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        while let Ok(event) = self.pump_rx.try_recv() {
            match event {
                Event::Loading {
                    tab_id,
                    generation,
                    is_loading,
                } => {
                    if !self.event_matches_generation(tab_id, generation) {
                        continue;
                    }
                    out.extend(
                        self.state
                            .apply_tab_event(tab_id, TabEvent::Loading(is_loading != 0)),
                    );
                }
                Event::Closed { tab_id, generation } => {
                    out.extend(self.apply_closed_event(tab_id, generation));
                }
                Event::Frame {
                    tab_id,
                    generation,
                    width,
                    height,
                    pixels,
                } => {
                    if !self.event_matches_generation(tab_id, generation) {
                        continue;
                    }
                    self.next_frame_id = self.next_frame_id.saturating_add(1);
                    if let Some(line) = crate::engine_state::cpu_frame_line(
                        tab_id,
                        self.next_frame_id,
                        width.max(0) as u32,
                        height.max(0) as u32,
                        &pixels,
                    ) {
                        out.push(line);
                    }
                }
                Event::Download {
                    tab_id,
                    generation,
                    file,
                } => {
                    if !self.event_matches_generation(tab_id, generation) {
                        continue;
                    }
                    if let Ok(line) =
                        crate::protocol::encode_line(&crate::wire::EngineMsg::Download {
                            tab_id,
                            file,
                        })
                    {
                        out.push(line);
                    }
                }
                Event::Address {
                    tab_id,
                    generation,
                    url,
                } => {
                    if !self.event_matches_generation(tab_id, generation) {
                        continue;
                    }
                    out.extend(self.state.apply_tab_event(tab_id, TabEvent::Address(url)));
                }
                Event::Title {
                    tab_id,
                    generation,
                    title,
                } => {
                    if !self.event_matches_generation(tab_id, generation) {
                        continue;
                    }
                    out.extend(self.state.apply_tab_event(tab_id, TabEvent::Title(title)));
                }
                Event::CdpResult {
                    tab_id,
                    generation,
                    request_id,
                    ok,
                    result,
                } => {
                    if !self.event_matches_generation(tab_id, generation) {
                        continue;
                    }
                    out.extend(self.state.apply_cdp_result(tab_id, request_id, ok, result));
                }
                Event::CdpNotification {
                    tab_id,
                    generation,
                    method,
                    params,
                } => {
                    if !self.event_matches_generation(tab_id, generation) {
                        continue;
                    }
                    out.extend(self.state.apply_cdp_event(tab_id, method, params, None));
                }
                Event::Pump(_) => {}
            }
        }
        out
    }
}

impl Default for CefSession {
    fn default() -> Self {
        Self::new()
    }
}

/// Serve the newline-JSON host protocol on a local socket while driving CEF on
/// the current (main) thread. Each connection gets a reader thread and the main
/// loop pumps `do_message_loop_work` every 10ms so OSR frames reach the host.
pub fn serve_socket_with_cef(
    socket_path: &Path,
    profile_root: &Path,
    extension_paths: &[std::path::PathBuf],
) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Write};
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::time::Duration;

    let mut session = CefSession::new();
    session.set_profile_root(profile_root.to_path_buf());
    session
        .tabs
        .set_download_dir(profile_root.join("adlo-page-downloads"));
    for path in extension_paths {
        let bytes =
            std::fs::read(path).map_err(|e| format!("read extension {}: {e}", path.display()))?;
        let id = session.load_verified_crx(&bytes, profile_root)?;
        eprintln!(
            "browser-engine: verified extension {id} from {}",
            path.display()
        );
    }
    let mut persisted: Vec<std::path::PathBuf> =
        std::fs::read_dir(profile_root.join("extensions").join("installed"))
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| path.extension().is_some_and(|ext| ext == "crx"))
                    .collect()
            })
            .unwrap_or_default();
    persisted.sort();
    for path in persisted {
        let bytes =
            std::fs::read(&path).map_err(|e| format!("read extension {}: {e}", path.display()))?;
        match session.load_verified_crx(&bytes, profile_root) {
            Ok(id) => {
                eprintln!(
                    "browser-engine: verified extension {id} from {}",
                    path.display()
                );
            }
            Err(error) if error.contains("already registered") => {}
            Err(error) => {
                return Err(format!(
                    "load persisted extension {}: {error}",
                    path.display()
                ));
            }
        }
    }
    let _runtime = session.initialize_cef(profile_root)?;
    let listener =
        crate::server::bind_listener(socket_path).map_err(|e| format!("bind socket: {e}"))?;
    let info = crate::server::EngineInfo::default();
    loop {
        let (stream, _) = listener
            .accept()
            .map_err(|e| format!("accept socket: {e}"))?;
        let reader_stream = stream
            .try_clone()
            .map_err(|e| format!("clone socket: {e}"))?;
        let mut writer = stream;
        let (line_tx, line_rx) = mpsc::channel::<Option<String>>();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(reader_stream);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => {
                        let _ = line_tx.send(None);
                        break;
                    }
                    Ok(_) => {
                        if line_tx.send(Some(line.clone())).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        loop {
            match line_rx.recv_timeout(Duration::from_millis(10)) {
                Ok(Some(line)) => {
                    let trimmed = line.trim_end_matches(['\r', '\n']);
                    if trimmed.trim().is_empty() {
                        continue;
                    }
                    let replies = match session.handle_line(trimmed, info) {
                        Ok(replies) => replies,
                        Err(error) => vec![format!(
                            "{}\n",
                            serde_json::json!({ "type": "error", "message": error })
                        )],
                    };
                    for reply in replies {
                        if writer.write_all(reply.as_bytes()).is_err() {
                            break;
                        }
                    }
                    let _ = writer.flush();
                }
                Ok(None) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    for line in session.pump() {
                        if writer.write_all(line.as_bytes()).is_err() {
                            break;
                        }
                    }
                    let _ = writer.flush();
                }
            }
        }
    }
}

wrap_app! {
    struct AdloCefApp {
        pump: Sender<Event>,
    }

    impl App {
        fn on_before_command_line_processing(
            &self,
            process_type: Option<&cef::CefStringUtf16>,
            command_line: Option<&mut CommandLine>,
        ) {
            let Some(cmd) = command_line else { return };
            let is_browser_process = process_type.is_none_or(|p| p.to_string().is_empty());
            if is_browser_process {
                for sw in [
                    "remote-debugging-port",
                    "load-extension",
                    "load-component-extension",
                    "disable-web-security",
                    "no-sandbox",
                    "disable-gpu-sandbox",
                    "single-process",
                    "in-process-gpu",
                    "no-zygote",
                    "allow-file-access-from-files",
                    "user-data-dir",
                    "proxy-server",
                    "ignore-certificate-errors",
                    "enable-features",
                ] {
                    cmd.remove_switch(Some(&sw.into()));
                }
                // The untrusted-switch strip above removed `--no-sandbox`; the
                // skeleton initializes CEF without a Windows sandbox bootstrap,
                // so subprocesses need the switch re-applied after the strip.
                cmd.append_switch(Some(&"no-sandbox".into()));
            }
            cmd.append_switch(Some(&"disable-component-extensions-with-background-pages".into()));
            let extension_dirs = verified_extension_dirs();
            if extension_dirs.is_empty() {
                cmd.append_switch(Some(&"disable-extensions".into()));
            } else {
                let joined = extension_dirs.join(",");
                cmd.append_switch_with_value(
                    Some(&"load-extension".into()),
                    Some(&joined.as_str().into()),
                );
            }
            cmd.append_switch(Some(&"disable-component-update".into()));
            cmd.append_switch(Some(&"disable-background-networking".into()));
            if SOFTWARE_COMPOSITING.load(Ordering::Relaxed) {
                cmd.append_switch(Some(&"disable-gpu".into()));
                cmd.append_switch(Some(&"disable-gpu-compositing".into()));
            }
            cmd.append_switch(Some(&"no-startup-window".into()));
            cmd.append_switch(Some(&"noerrdialogs".into()));
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(AdloProcessHandler::new(self.pump.clone()))
        }
    }
}

wrap_browser_process_handler! {
    struct AdloProcessHandler {
        pump: Sender<Event>,
    }

    impl BrowserProcessHandler {
        fn on_schedule_message_pump_work(&self, delay_ms: i64) {
            let _ = self.pump.send(Event::Pump(delay_ms));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_key_codes_map_to_windows_virtual_keys() {
        assert_eq!(named_key_code("Enter"), 13);
        assert_eq!(named_key_code("backspace"), 8);
        assert_eq!(named_key_code("ArrowLeft"), 37);
        assert_eq!(named_key_code("Space"), 32);
        assert_eq!(named_key_code("unknown"), 0);
        assert_eq!(key_event_fields(Some("a"), None), (0, b'a' as u16));
        assert_eq!(key_event_fields(None, Some("Space")), (32, b' ' as u16));
        assert_eq!(key_event_fields(None, Some("Enter")), (13, 0));
        assert!(closed_matches_generation(Some(&2), 2));
        assert!(!closed_matches_generation(Some(&3), 2));
        assert!(!closed_matches_generation(None, 2));
        let (down, char_event) = key_events(true, Some("a"), None, 0);
        let char_event = char_event.expect("text key must emit char event");
        assert_eq!(
            char_event.type_,
            sys::cef_key_event_type_t::KEYEVENT_CHAR.into()
        );
        assert_eq!(char_event.character, b'a' as u16);
        assert_eq!(char_event.unmodified_character, b'a' as u16);
        assert_eq!(down.character, b'a' as u16);
        let (up, no_char) = key_events(false, Some("a"), None, 0);
        assert!(no_char.is_none());
        assert_eq!(up.character, b'a' as u16);

        let mut tabs = CefTabManager::new();
        let mut generations = HashMap::new();
        tabs.set_viewport(1, 800.0, 600.0, 1.0);
        generations.insert(1, 9);
        prepare_open_tab_meta(&mut tabs, &mut generations, 1, 1024.0, 768.0, 1.5);
        assert_eq!(tabs.viewport_bounds(1), Some((1024, 768, 1.5)));
        assert_eq!(tabs.close_tab_calls(), 1);
        assert!(!generations.contains_key(&1));
        let sequence = key_sequence(true, Some("a"), None, 0);
        assert_eq!(sequence.len(), 2);
        assert_eq!(
            sequence[0].type_,
            sys::cef_key_event_type_t::KEYEVENT_RAWKEYDOWN.into()
        );
        assert_eq!(
            sequence[1].type_,
            sys::cef_key_event_type_t::KEYEVENT_CHAR.into()
        );
        let up_sequence = key_sequence(false, Some("a"), None, 0);
        assert_eq!(up_sequence.len(), 1);
        assert_eq!(
            up_sequence[0].type_,
            sys::cef_key_event_type_t::KEYEVENT_KEYUP.into()
        );

        let mut session = CefSession::new();
        let info = EngineInfo {
            chromium_major: 158,
            pid: 1,
        };
        let _ = session
            .state
            .handle_line(
                r#"{"type":"open_tab","tab_id":1,"url":"https://a.test/","width_pt":800,"height_pt":600,"scale":1.0,"focused":true}"#,
                info,
            )
            .unwrap();
        session.tab_generations.insert(1, 2);
        assert!(session.apply_closed_event(1, 1).is_empty());
        assert!(session.state.tabs.contains_key(&1));
        let _ = session.pump_tx.send(Event::Address {
            tab_id: 1,
            generation: 1,
            url: "https://old.test/".into(),
        });
        assert!(session.poll_events().is_empty());
        let _ = session.pump_tx.send(Event::Address {
            tab_id: 1,
            generation: 2,
            url: "https://new.test/".into(),
        });
        assert!(!session.poll_events().is_empty());
        let closed = session.apply_closed_event(1, 2);
        assert!(!closed.is_empty());
        assert!(!session.state.tabs.contains_key(&1));

        let mut meta = CefSession::new();
        meta.tab_generations.insert(1, 4);
        let _ = meta.handle_line(
            r#"{"type":"open_tab","tab_id":1,"url":"https://b.test/","width_pt":1024,"height_pt":768,"scale":1.5,"focused":true}"#,
            info,
        );
        assert_eq!(meta.tabs.viewport_bounds(1), Some((1024, 768, 1.5)));
        assert_eq!(meta.tabs.close_tab_calls(), 1);
        assert!(!meta.tab_generations.contains_key(&1));
    }

    #[test]
    fn poll_events_drops_stale_generation_for_non_address_events() {
        use crate::wire::DownloadState;

        let mut session = CefSession::new();
        let info = EngineInfo {
            chromium_major: 158,
            pid: 1,
        };
        let _ = session
            .state
            .handle_line(
                r#"{"type":"open_tab","tab_id":1,"url":"https://a.test/","width_pt":800,"height_pt":600,"scale":1.0,"focused":true}"#,
                info,
            )
            .unwrap();
        session.tab_generations.insert(1, 7);

        let stale_download = DownloadFile {
            id: "file_1".into(),
            name: "stale.bin".into(),
            mime: "application/octet-stream".into(),
            bytes: 1,
            state: DownloadState::Completed,
            path: "/tmp/stale.bin".into(),
            error: None,
            source_url: None,
        };
        for event in [
            Event::Loading {
                tab_id: 1,
                generation: 6,
                is_loading: 1,
            },
            Event::Title {
                tab_id: 1,
                generation: 6,
                title: "stale".into(),
            },
            Event::Frame {
                tab_id: 1,
                generation: 6,
                width: 1,
                height: 1,
                pixels: Arc::new(vec![0; 4]),
            },
            Event::Download {
                tab_id: 1,
                generation: 6,
                file: stale_download,
            },
            Event::CdpResult {
                tab_id: 1,
                generation: 6,
                request_id: 1,
                ok: true,
                result: serde_json::json!({}),
            },
            Event::CdpNotification {
                tab_id: 1,
                generation: 6,
                method: "Page.loadEventFired".into(),
                params: serde_json::json!({}),
            },
        ] {
            session.pump_tx.send(event).unwrap();
        }
        assert!(session.poll_events().is_empty());
        let tab = session.state.tabs.get(&1).expect("tab should remain");
        assert_eq!(tab.title, "", "stale Title must not update tab state");
        assert!(!tab.loading, "stale Loading must not update tab state");

        session
            .pump_tx
            .send(Event::Title {
                tab_id: 1,
                generation: 7,
                title: "fresh".into(),
            })
            .unwrap();
        assert!(!session.poll_events().is_empty());
        assert_eq!(
            session.state.tabs.get(&1).expect("tab should remain").title,
            "fresh"
        );
    }

    #[test]
    fn cef_api_hash_and_args_are_available() {
        assert_ne!(api_hash(), 0);
        assert!(args_constructible());
    }
}
