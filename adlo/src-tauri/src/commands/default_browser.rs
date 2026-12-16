use crate::commands::ipc;
use crate::default_browser::{self, DefaultBrowserStatus};
use crate::single_instance;
use adl_types::IpcResult;

#[tauri::command]
pub fn default_browser_get_status() -> IpcResult<DefaultBrowserStatus> {
    ipc(Ok(default_browser::status()))
}

#[tauri::command]
pub fn default_browser_open_settings() -> IpcResult<DefaultBrowserStatus> {
    ipc(default_browser::register_and_open_settings())
}

#[tauri::command]
pub fn external_open_take_pending() -> IpcResult<Vec<String>> {
    ipc(Ok(single_instance::take_pending_targets()))
}

#[tauri::command]
pub fn window_open_external_url(url: String) -> IpcResult<bool> {
    ipc(default_browser::open_external_smart(&url).map(|()| true))
}
