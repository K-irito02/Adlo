//! CEF 158 runtime initialization (feature `cef`).
//!
//! Ported/trimmed from OpenCode `apps/browser-engine/src/cef_runtime.rs` (MIT):
//! initializes CEF with offscreen rendering + external message pump, strips
//! untrusted command-line switches and forwards pump work to the host loop.
//! Browser/tab creation and OSR frame/input handlers are wired in the next
//! slice; this module establishes the real `cef::initialize` path.

#![allow(dead_code)]

use std::path::Path;
use std::sync::mpsc::Sender;

use cef::rc::Rc as _;
use cef::{
    App, Browser, BrowserProcessHandler, BrowserSettings, CefString, Client, CommandLine, ImplApp,
    ImplBrowserProcessHandler, ImplClient, ImplCommandLine, Settings, WindowInfo, WrapApp,
    WrapBrowserProcessHandler, WrapClient, sys, wrap_app, wrap_browser_process_handler,
    wrap_client,
};

/// Host-loop wake-ups requested by CEF's message pump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Pump(i64),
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

wrap_client! {
    struct AdloClient {}
    impl Client {}
}

/// Create one windowless (OSR) browser synchronously. Must be called on the
/// CEF UI thread after `CefRuntime::initialize`. Returns `None` when CEF
/// refuses to create the browser (e.g. runtime not initialized).
pub fn create_offscreen_browser(url: &str) -> Option<Browser> {
    let mut window = WindowInfo::default().set_as_windowless(Default::default());
    window.shared_texture_enabled = 0;
    let settings = BrowserSettings { windowless_frame_rate: 60, ..Default::default() };
    let mut client = AdloClient::new();
    cef::browser_host_create_browser_sync(
        Some(&window),
        Some(&mut client),
        Some(&CefString::from(url)),
        Some(&settings),
        None,
        None,
    )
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
