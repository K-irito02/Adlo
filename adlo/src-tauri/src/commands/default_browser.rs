use crate::commands::ipc;
use crate::default_browser::{self, DefaultBrowserStatus};
use crate::single_instance;
use adl_errors::AppError;
use adl_types::IpcResult;

/// 把注册表读写、`SHChangeNotify`、`ShellExecuteW` 与浏览器进程探测移到 blocking 线程。
/// Tauri 的 `async` 命令不再阻塞 UI 线程；`open` 动词打开 URL / `ms-settings:` 目标不依赖
/// 主线程亲和，因此 `ShellExecuteW` 也随整段平台操作在 `spawn_blocking` 中执行。
async fn offload<T, F>(label: &'static str, work: F) -> IpcResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    match tokio::task::spawn_blocking(work).await {
        Ok(result) => ipc(result),
        Err(error) => ipc(Err(AppError::Internal(format!("{label} join failed: {error}")))),
    }
}

#[tauri::command]
pub async fn default_browser_get_status() -> IpcResult<DefaultBrowserStatus> {
    offload("default_browser_get_status", || Ok(default_browser::status())).await
}

#[tauri::command]
pub async fn default_browser_open_settings() -> IpcResult<DefaultBrowserStatus> {
    offload("default_browser_open_settings", default_browser::register_and_open_settings).await
}

#[tauri::command]
pub async fn external_open_take_pending() -> IpcResult<Vec<String>> {
    offload("external_open_take_pending", || Ok(single_instance::take_pending_targets())).await
}

#[tauri::command]
pub async fn window_open_external_url(url: String) -> IpcResult<bool> {
    offload("window_open_external_url", move || {
        default_browser::open_external_smart(&url).map(|()| true)
    })
    .await
}
