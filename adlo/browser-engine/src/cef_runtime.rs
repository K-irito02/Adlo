//! CEF 158 runtime initialization (feature `cef`).
//!
//! Ported/trimmed from OpenCode `apps/browser-engine/src/cef_runtime.rs` (MIT):
//! initializes CEF with offscreen rendering + external message pump, strips
//! untrusted command-line switches and forwards pump work to the host loop.
//! Browser/tab creation and OSR frame/input handlers are wired in the next
//! slice; this module establishes the real `cef::initialize` path.

#![allow(dead_code, unsafe_code)]

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use crate::engine_state::{EngineState, TabEvent};
use crate::extensions::ExtensionManifest;
use crate::server::EngineInfo;
use crate::wire::{HostMsg, PointerBtn};

use cef::rc::Rc as _;
use cef::{
    App, Browser, BrowserHost, BrowserProcessHandler, BrowserSettings, CefString, Client,
    CommandLine, ImplApp, ImplBrowser, ImplBrowserHost, ImplBrowserProcessHandler, ImplClient,
    ImplCommandLine, ImplFrame, ImplLifeSpanHandler, ImplLoadHandler, ImplRenderHandler,
    LifeSpanHandler, LoadHandler, PaintElementType, Rect, RenderHandler, Settings, WindowInfo,
    WrapApp, WrapBrowserProcessHandler, WrapClient, WrapLifeSpanHandler, WrapLoadHandler,
    WrapRenderHandler, sys, wrap_app, wrap_browser_process_handler, wrap_client,
    wrap_life_span_handler, wrap_load_handler, wrap_render_handler,
};

/// Host-loop wake-ups / CEF callback events (tab-scoped callbacks carry `tab_id`).
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Pump(i64),
    /// OSR paint callback arrived with a copied BGRA buffer.
    Frame {
        tab_id: u64,
        width: i32,
        height: i32,
        pixels: Arc<Vec<u8>>,
    },
    /// Main-frame loading state changed (`is_loading`).
    Loading {
        tab_id: u64,
        is_loading: i32,
    },
    /// The CEF browser is about to close.
    Closed {
        tab_id: u64,
    },
    /// Windows accelerated OSR paint arrived (D3D11 shared texture handle).
    SharedFrame {
        tab_id: u64,
        width: u32,
        height: u32,
        texture: u64,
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
        let mut app = AdloCefApp::new(pump);
        let settings = Settings {
            windowless_rendering_enabled: 1,
            external_message_pump: 1,
            root_cache_path: CefString::from(profile_root.to_string_lossy().as_ref()),
            cache_path: CefString::from(cache.to_string_lossy().as_ref()),
            persist_session_cookies: 1,
            log_severity: sys::cef_log_severity_t::LOGSEVERITY_WARNING.into(),
            log_file: CefString::from(profile_root.join("debug.log").to_string_lossy().as_ref()),
            ..Default::default()
        };
        let ok = cef::initialize(None, Some(&settings), Some(&mut app), std::ptr::null_mut());
        if ok == 1 { Ok(Self) } else { Err(format!("cef::initialize failed ({ok})")) }
    }
}

impl Drop for CefRuntime {
    fn drop(&mut self) {
        cef::shutdown();
    }
}

wrap_render_handler! {
    struct AdloRender {
        pump: Sender<Event>,
        tab_id: u64,
    }

    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            if let Some(rect) = rect {
                *rect = Rect { x: 0, y: 0, width: 1, height: 1 };
            }
        }

        fn on_accelerated_paint(
            &self,
            _browser: Option<&mut Browser>,
            type_: PaintElementType,
            _dirty: Option<&[Rect]>,
            info: Option<&cef::AcceleratedPaintInfo>,
        ) {
            let Some(info) = info else { return };
            if type_ != PaintElementType::VIEW {
                return;
            }
            let rect = &info.extra.content_rect;
            let _ = self.pump.send(Event::SharedFrame {
                tab_id: self.tab_id,
                width: rect.width.max(0) as u32,
                height: rect.height.max(0) as u32,
                texture: info.shared_texture_handle as usize as u64,
            });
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
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: ::std::os::raw::c_int,
            _can_go_back: ::std::os::raw::c_int,
            _can_go_forward: ::std::os::raw::c_int,
        ) {
            let _ = self.pump.send(Event::Loading { tab_id: self.tab_id, is_loading });
        }
    }
}

wrap_life_span_handler! {
    struct AdloLife {
        pump: Sender<Event>,
        tab_id: u64,
    }

    impl LifeSpanHandler {
        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            let _ = self.pump.send(Event::Closed { tab_id: self.tab_id });
        }
    }
}

wrap_client! {
    struct AdloClient {
        render: RenderHandler,
        load: LoadHandler,
        life: LifeSpanHandler,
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
    }
}

/// Create one windowless (OSR) browser synchronously. Must be called on the
/// CEF UI thread after `CefRuntime::initialize`. Returns `None` when CEF
/// refuses to create the browser (e.g. runtime not initialized).
pub fn create_offscreen_browser(url: &str) -> Option<Browser> {
    create_offscreen_browser_with_pump(url, None, 0)
}

/// Create one windowless (OSR) browser whose Render/Load/LifeSpan callbacks are
/// forwarded to `pump` as tab-scoped `Event::{Frame, Loading, Closed}`.
pub fn create_offscreen_browser_with_pump(
    url: &str,
    pump: Option<Sender<Event>>,
    tab_id: u64,
) -> Option<Browser> {
    let mut window = WindowInfo::default().set_as_windowless(Default::default());
    window.shared_texture_enabled = 0;
    let settings = BrowserSettings { windowless_frame_rate: 60, ..Default::default() };
    let mut client = AdloClient::new(
        AdloRender::new(pump.clone().unwrap_or_else(discard_pump), tab_id),
        AdloLoad::new(pump.clone().unwrap_or_else(discard_pump), tab_id),
        AdloLife::new(pump.unwrap_or_else(discard_pump), tab_id),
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

/// Owns the live `tab_id → CEF Browser` mapping and drives real browser hosts.
/// Must be used on the CEF UI thread.
#[derive(Default)]
pub struct CefTabManager {
    tabs: HashMap<u64, Browser>,
}

impl CefTabManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Create a windowless browser for `tab_id` and remember it.
    pub fn open_tab(
        &mut self,
        tab_id: u64,
        url: &str,
        pump: Option<Sender<Event>>,
    ) -> Option<&Browser> {
        let browser = create_offscreen_browser_with_pump(url, pump, tab_id)?;
        if let Some(host) = browser.host() {
            host.was_hidden(1);
        }
        self.tabs.insert(tab_id, browser);
        self.tabs.get(&tab_id)
    }

    /// Register an externally created browser (e.g. synchronous creation path).
    pub fn insert(&mut self, tab_id: u64, browser: Browser) {
        self.tabs.insert(tab_id, browser);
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

    pub fn resize(&self, tab_id: u64) -> bool {
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        host.was_resized();
        true
    }

    pub fn set_focus(&self, tab_id: u64, focused: bool) -> bool {
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        host.set_focus(i32::from(focused));
        true
    }

    pub fn close_tab(&mut self, tab_id: u64) -> bool {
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
        let event =
            cef::MouseEvent { x: x.round() as i32, y: y.round() as i32, modifiers: cef_mods(mods) };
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
        let event =
            cef::MouseEvent { x: x.round() as i32, y: y.round() as i32, modifiers: cef_mods(mods) };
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
        let event =
            cef::MouseEvent { x: x.round() as i32, y: y.round() as i32, modifiers: cef_mods(mods) };
        host.send_mouse_wheel_event(Some(&event), dx.round() as i32, dy.round() as i32);
        true
    }

    pub fn send_key(&self, tab_id: u64, down: bool, mods: u8) -> bool {
        let Some(host) = self.host(tab_id) else {
            return false;
        };
        let type_ = if down {
            sys::cef_key_event_type_t::KEYEVENT_RAWKEYDOWN.into()
        } else {
            sys::cef_key_event_type_t::KEYEVENT_KEYUP.into()
        };
        let event = cef::KeyEvent { type_, modifiers: cef_mods(mods), ..Default::default() };
        host.send_key_event(Some(&event));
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
        }
    }

    /// Parse one wire line, drive real CEF commands, and return outbound lines
    /// (wire replies + any drained CEF callback updates).
    pub fn handle_line(&mut self, line: &str, info: EngineInfo) -> Result<Vec<String>, String> {
        let msg = HostMsg::from_json_str(line).map_err(|e| e.to_string())?;
        match &msg {
            HostMsg::OpenTab { tab_id, url, .. } => {
                let _ = self.tabs.open_tab(*tab_id, url, Some(self.pump_tx.clone()));
            },
            HostMsg::Navigate { tab_id, url } => {
                self.tabs.navigate(*tab_id, url);
            },
            HostMsg::Resize { tab_id, .. } => {
                self.tabs.resize(*tab_id);
            },
            HostMsg::CloseTab { tab_id } => {
                self.tabs.close_tab(*tab_id);
            },
            HostMsg::MouseMove { tab_id, x, y, mods, leave } => {
                self.tabs.send_mouse_move(*tab_id, *x, *y, *mods, *leave);
            },
            HostMsg::MouseButton { tab_id, x, y, button, up, clicks, mods } => {
                self.tabs.send_mouse_click(*tab_id, *x, *y, *button, *up, *clicks, *mods);
            },
            HostMsg::Wheel { tab_id, x, y, dx, dy, mods } => {
                self.tabs.send_wheel(*tab_id, *x, *y, *dx, *dy, *mods);
            },
            HostMsg::Key { tab_id, down, mods, .. } => {
                self.tabs.send_key(*tab_id, *down, *mods);
            },
            HostMsg::Ime { tab_id, commit, preedit } => {
                self.tabs.send_ime(*tab_id, commit.as_deref(), preedit.as_deref());
            },
            _ => {},
        }
        let mut out = self.state.handle(msg, info);
        out.extend(self.poll_events());
        Ok(out)
    }

    /// Verify a CRX3 archive with the production RSA/ECDSA verifier and register
    /// its manifest in this session's extension registry (CEF extension load path).
    pub fn load_verified_extension(
        &mut self,
        crx_bytes: &[u8],
        manifest: ExtensionManifest,
    ) -> Result<String, String> {
        self.state.load_verified_extension(crx_bytes, manifest)
    }

    /// Drain CEF callback events into wire `TabUpdate`/`TabClosed` lines.
    pub fn poll_events(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        while let Ok(event) = self.pump_rx.try_recv() {
            match event {
                Event::Loading { tab_id, is_loading } => {
                    out.extend(
                        self.state.apply_tab_event(tab_id, TabEvent::Loading(is_loading != 0)),
                    );
                },
                Event::Closed { tab_id } => {
                    out.extend(self.state.apply_tab_event(tab_id, TabEvent::Closed));
                },
                Event::Frame { tab_id, width, height, pixels } => {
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
                },
                Event::SharedFrame { tab_id, width, height, texture } => {
                    self.next_frame_id = self.next_frame_id.saturating_add(1);
                    if let Some(line) = crate::engine_state::shared_frame_line(
                        tab_id,
                        self.next_frame_id,
                        width,
                        height,
                        &texture.to_string(),
                        "",
                    ) {
                        out.push(line);
                    }
                },
                Event::Pump(_) => {},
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
            }
            cmd.append_switch(Some(&"disable-component-extensions-with-background-pages".into()));
            cmd.append_switch(Some(&"disable-extensions".into()));
            cmd.append_switch(Some(&"disable-component-update".into()));
            cmd.append_switch(Some(&"disable-background-networking".into()));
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
    fn cef_api_hash_and_args_are_available() {
        assert_ne!(api_hash(), 0);
        assert!(args_constructible());
    }
}
