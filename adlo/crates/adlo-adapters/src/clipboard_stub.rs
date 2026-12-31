//! Non-Windows clipboard fallback: history storage is still available, but
//! native capture/write is explicitly unavailable rather than faked.

use std::sync::Arc;

use adlo_protocol::ClipboardChanged;

use super::ClipboardStore;

pub struct ClipboardMonitorHandle;

pub fn spawn_monitor(
    _store: Arc<ClipboardStore>,
    _on_change: impl Fn(ClipboardChanged) + Send + 'static,
) -> ClipboardMonitorHandle {
    ClipboardMonitorHandle
}

pub fn write_item_to_clipboard(_store: &ClipboardStore, _id: &str) -> Result<(), String> {
    Err("system clipboard write is not available on this platform".into())
}
