//! WebView2 postMessage support for Windows.
//!
//! This module is the entry point for real-time communication from
//! JavaScript to Rust via WebView2's `chrome.webview.postMessage` API and
//! native WebView2 events (DocumentTitleChanged, FaviconChanged,
//! HistoryChanged).
//!
//! On Windows, the four `setup_*` functions register handlers on the
//! WebView2 instance. On non-Windows platforms, they are no-ops.
//!
//! ## Module structure
//!
//! - [`shared`]: cross-handler counters and the
//!   [`register_webview2_handler`] generic helper that wraps
//!   `webview.with_webview(...)` boilerplate.
//! - Event dedup state and the favicon cache live in
//!   `crate::browser_event_state` (cross-platform, per-tab, single lock).
//! - [`webview2_postmessage`]: Method 1 — `chrome.webview.postMessage` handler.
//! - [`webview2_title`]: Method 3 — `DocumentTitleChanged` handler.
//! - [`webview2_favicon`]: Method 4 — `FaviconChanged` handler (favicon cache only).
//! - [`webview2_history`]: Method 5 — `HistoryChanged` handler with SPA fallback.

#[cfg(windows)]
pub(crate) mod shared {
    use std::sync::atomic::AtomicU64;

    pub(crate) static POSTMESSAGE_RECEIVED_COUNT: AtomicU64 = AtomicU64::new(0);
    pub(crate) static DOCUMENT_TITLE_CHANGED_COUNT: AtomicU64 = AtomicU64::new(0);
    pub(crate) static FAVICON_CHANGED_COUNT: AtomicU64 = AtomicU64::new(0);
    pub(crate) static HISTORY_CHANGED_COUNT: AtomicU64 = AtomicU64::new(0);
}

// Re-export the four setup functions from their dedicated sub-modules so
// callers can continue to use `crate::webview2_message::setup_*`.
pub use crate::webview2_favicon::setup_favicon_changed_handler;
pub use crate::webview2_history::setup_history_changed_handler;
pub use crate::webview2_postmessage::setup_webview2_messaging;
pub use crate::webview2_title::setup_document_title_handler;
