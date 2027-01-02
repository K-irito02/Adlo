//! CEF download handler and live transfer-control callback registry.
//!
//! CEF only exposes `DownloadItemCallback` to `OnDownloadUpdated`. Every host
//! command (`PauseDownload`, `ResumeDownload`, `CancelDownload`) is handled on
//! the CEF UI thread by `CefSession::handle_line`, and `AdloDownload` callbacks
//! also run on that thread, so the mutex only bridges the handler and
//! `CefTabManager`; callbacks are never invoked from a socket reader thread.

#![allow(unsafe_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use cef::rc::Rc as _;
use cef::{
    BeforeDownloadCallback, Browser, CefString, DownloadHandler, DownloadItem,
    DownloadItemCallback, ImplBeforeDownloadCallback, ImplDownloadHandler, ImplDownloadItem,
    ImplDownloadItemCallback, WrapDownloadHandler, wrap_download_handler,
};

use crate::cef_runtime::Event;
use crate::downloads::{DownloadLedger, DownloadProgress};
use crate::wire::DownloadState;

/// One live CEF transfer-control callback.
pub trait DownloadCallbackHandle: Send {
    fn pause(&self);
    fn resume(&self);
    fn cancel(&self);
}

impl DownloadCallbackHandle for DownloadItemCallback {
    fn pause(&self) {
        ImplDownloadItemCallback::pause(self);
    }

    fn resume(&self) {
        ImplDownloadItemCallback::resume(self);
    }

    fn cancel(&self) {
        ImplDownloadItemCallback::cancel(self);
    }
}

struct ControlEntry {
    tab_id: u64,
    callback: Box<dyn DownloadCallbackHandle>,
}

/// Retained `DownloadItemCallback` per engine download id. Entries are added
/// from real CEF `OnDownloadUpdated` callbacks and removed when the download
/// reaches a terminal state or its tab closes.
#[derive(Default)]
pub struct DownloadControls {
    entries: HashMap<String, ControlEntry>,
}

impl DownloadControls {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn remember<T>(&mut self, tab_id: u64, file_id: &str, callback: T)
    where
        T: DownloadCallbackHandle + 'static,
    {
        self.entries.insert(
            file_id.to_string(),
            ControlEntry {
                tab_id,
                callback: Box::new(callback),
            },
        );
    }

    pub fn pause(&mut self, file_id: &str) -> bool {
        match self.entries.get(file_id) {
            Some(entry) => {
                entry.callback.pause();
                true
            }
            None => false,
        }
    }

    pub fn resume(&mut self, file_id: &str) -> bool {
        match self.entries.get(file_id) {
            Some(entry) => {
                entry.callback.resume();
                true
            }
            None => false,
        }
    }

    /// Cancel the transfer and drop its callback entry in one step.
    pub fn cancel(&mut self, file_id: &str) -> bool {
        match self.entries.remove(file_id) {
            Some(entry) => {
                entry.callback.cancel();
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, file_id: &str) -> bool {
        self.entries.remove(file_id).is_some()
    }

    pub fn remove_tab(&mut self, tab_id: u64) -> usize {
        let before = self.entries.len();
        self.entries.retain(|_, entry| entry.tab_id != tab_id);
        before - self.entries.len()
    }

    #[cfg(test)]
    pub fn contains(&self, file_id: &str) -> bool {
        self.entries.contains_key(file_id)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn interrupt_reason_label(reason: &cef::DownloadInterruptReason) -> String {
    use cef::DownloadInterruptReason as R;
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
    pub struct AdloDownload {
        pump: Sender<Event>,
        tab_id: u64,
        generation: u64,
        download_dir: PathBuf,
        ledger: Arc<Mutex<DownloadLedger>>,
        controls: Arc<Mutex<DownloadControls>>,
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
                paused: item.is_paused() != 0,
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
                let terminal = matches!(
                    file.state,
                    DownloadState::Completed | DownloadState::Failed
                );
                let callback = callback.map(|callback| (*callback).clone());
                match self.controls.lock() {
                    Ok(mut controls) => {
                        if terminal {
                            controls.remove(&file.id);
                        } else if let Some(callback) = callback.as_ref() {
                            controls.remember(self.tab_id, &file.id, callback.clone());
                        }
                        if cancel && let Some(callback) = callback.as_ref() {
                            DownloadCallbackHandle::cancel(callback);
                            controls.remove(&file.id);
                        }
                    }
                    Err(_) if cancel => {
                        if let Some(callback) = callback.as_ref() {
                            DownloadCallbackHandle::cancel(callback);
                        }
                    }
                    Err(_) => {}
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

/// Convenience helper used by the tab factory.
pub fn new_download_handler(
    pump: Sender<Event>,
    tab_id: u64,
    generation: u64,
    download_dir: PathBuf,
    ledger: Arc<Mutex<DownloadLedger>>,
    controls: Arc<Mutex<DownloadControls>>,
) -> DownloadHandler {
    AdloDownload::new(pump, tab_id, generation, download_dir, ledger, controls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct FakeCallback {
        calls: Arc<Mutex<Vec<&'static str>>>,
    }

    impl DownloadCallbackHandle for FakeCallback {
        fn pause(&self) {
            self.calls.lock().unwrap().push("pause");
        }

        fn resume(&self) {
            self.calls.lock().unwrap().push("resume");
        }

        fn cancel(&self) {
            self.calls.lock().unwrap().push("cancel");
        }
    }

    #[test]
    fn control_registry_invokes_callbacks_and_cleans_entries() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let callback = FakeCallback {
            calls: Arc::clone(&calls),
        };
        let mut controls = DownloadControls::new();
        assert!(!controls.pause("file_1"));
        assert!(!controls.resume("file_1"));
        assert!(!controls.cancel("file_1"));
        controls.remember(1, "file_1", callback.clone());
        controls.remember(2, "file_2", callback);
        assert_eq!(controls.len(), 2);
        assert!(controls.pause("file_1"));
        assert!(controls.resume("file_1"));
        assert!(controls.cancel("file_2"));
        assert!(!controls.contains("file_2"));
        assert_eq!(controls.remove_tab(1), 1);
        assert!(controls.is_empty());
        assert_eq!(
            *calls.lock().unwrap(),
            vec!["pause", "resume", "cancel"],
            "calls must come from real control invocations"
        );
    }
}
