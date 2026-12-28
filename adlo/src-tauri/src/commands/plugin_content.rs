//! 插件内容脚本的桌面注入适配层。
//!
//! 判定（是否启用、是否授权、origin 是否命中）由 ad-server 内核负责。
//! 桌面 WebView2 浏览器路径已移除（ADR-0071），在 CEF 浏览器切片提供注入对等前，
//! 注入/激活/配置推送命令明确返回不可用；`plugin_active_for_tab` 仍可查询激活表。

use adl_errors::AppError;

/// 一次注入的可观测结果（CEF 浏览器切片恢复注入后使用）。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InjectionReport {
    pub tab_id: String,
    pub url: String,
    pub dispatched: Vec<String>,
    pub skipped: Vec<SkippedPlugin>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedPlugin {
    pub id: String,
    pub reason: String,
}

/// 一次激活开关的可观测结果。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivationReport {
    pub tab_id: String,
    pub plugin_id: String,
    pub active: bool,
    pub plugins: Vec<String>,
}

fn desktop_browser_unavailable<T>(reason: &str) -> adl_types::IpcResult<T> {
    crate::commands::ipc(Err(AppError::NotFound(reason.to_string())))
}

/// `plugin_inject_content`: desktop content-script injection entry (currently unavailable).
#[tauri::command]
pub async fn plugin_inject_content(
    _app: tauri::AppHandle,
    _plugin_id: String,
    _tab_id: String,
) -> adl_types::IpcResult<InjectionReport> {
    desktop_browser_unavailable(
        "桌面浏览器 WebView2 路径已移除，内容脚本注入在 CEF 浏览器切片落地前不可用",
    )
}

/// `plugin_toggle_activation`: desktop per-tab activation entry (currently unavailable).
#[tauri::command]
pub async fn plugin_toggle_activation(
    _app: tauri::AppHandle,
    _plugin_id: String,
    _tab_id: String,
    _active: bool,
) -> adl_types::IpcResult<ActivationReport> {
    desktop_browser_unavailable(
        "桌面浏览器 WebView2 路径已移除，插件激活在 CEF 浏览器切片落地前不可用",
    )
}

/// `plugin_push_config`: desktop per-tab plugin config push entry (currently unavailable).
#[tauri::command]
pub async fn plugin_push_config(
    _app: tauri::AppHandle,
    _plugin_id: String,
    _tab_id: String,
) -> adl_types::IpcResult<()> {
    desktop_browser_unavailable(
        "桌面浏览器 WebView2 路径已移除，插件配置推送在 CEF 浏览器切片落地前不可用",
    )
}

/// `plugin_active_for_tab`：查询该标签页上已激活的插件 id（稳定排序）。
#[tauri::command]
pub fn plugin_active_for_tab(tab_id: String) -> adl_types::IpcResult<Vec<String>> {
    crate::commands::ipc(Ok(crate::commands::plugin_activation::active_plugins_for_tab(&tab_id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_browser_unavailable_maps_to_not_found() {
        let result: adl_types::IpcResult<()> = desktop_browser_unavailable("unavailable");
        match result {
            adl_types::IpcResult::Err { ok: false, error } => {
                assert_eq!(error.code, "NOT_FOUND");
                assert!(error.message.contains("unavailable"));
            },
            other => panic!("expected NOT_FOUND error, got {other:?}"),
        }
    }
}
