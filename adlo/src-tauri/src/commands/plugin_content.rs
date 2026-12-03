//! 插件内容脚本的桌面注入适配层。
//!
//! 判定（是否启用、是否授权、origin 是否命中）全部在 ad-server 的内核里完成，
//! 这里只做两件事：把页面 URL 交给 `/plugin/content-scripts`，以及把返回的
//! `eval` 字符串塞进对应标签页的 WebView。浏览器模式没有等价的 DOM 注入能力，
//! 由前端桥接直接回 `NOT_SUPPORTED`，不经过这里。
//!
//! 注入结果只回给调用方（总线的 `browser.inject`）：票 05 要求结果仅经类型化消息
//! 总线回传，因此这里不再额外广播事件。

use std::time::Duration;

use serde_json::{Value, json};
use tauri::Manager;

use crate::state::AppState;
use adl_errors::AppError;

/// 判定请求的超时：ad-server 是本地子进程，3 秒足够且不拖住页面。
const CONTENT_SCRIPT_TIMEOUT: Duration = Duration::from_secs(3);
/// 页面 URL 的传输上限，与 ad-server 侧校验保持一致。
const MAX_URL_LEN: usize = 4096;

/// 一次注入的可观测结果。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InjectionReport {
    pub tab_id: String,
    pub url: String,
    /// 实际执行了脚本的插件标识。
    pub injected: Vec<String>,
    /// 未注入的插件与原因（`NOT_ENABLED` / `NOT_GRANTED` / `ORIGIN_MISMATCH` / `SCRIPT_UNREADABLE`）。
    pub skipped: Vec<SkippedPlugin>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedPlugin {
    pub id: String,
    pub reason: String,
}

fn http_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .timeout(CONTENT_SCRIPT_TIMEOUT)
        .build()
        .map_err(|error| AppError::Internal(format!("构建插件注入客户端失败：{error}")))
}

/// 向 ad-server 询问「这个 URL 该注入哪些插件脚本」。
///
/// 返回每个插件的 `(id, eval 列表)`；未注入的插件在 `skipped` 里带原因。
async fn fetch_evals(
    base_url: &str,
    plugin_id: Option<&str>,
    page_url: &str,
) -> Result<(Vec<(String, Vec<String>)>, Vec<SkippedPlugin>), AppError> {
    let client = http_client()?;
    let mut body = json!({ "url": page_url });
    if let Some(id) = plugin_id {
        body["id"] = json!(id);
    }
    let response = client
        .post(format!("{base_url}/plugin/content-scripts"))
        .json(&body)
        .send()
        .await
        .map_err(|error| AppError::Internal(format!("请求插件内容脚本失败：{error}")))?;
    let payload: Value = response
        .json()
        .await
        .map_err(|error| AppError::Internal(format!("解析插件内容脚本响应失败：{error}")))?;
    if payload.get("ok").and_then(Value::as_bool) != Some(true) {
        let message = payload
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("插件内容脚本判定失败");
        return Err(AppError::Internal(message.to_string()));
    }

    let mut inject = Vec::new();
    let mut skipped = Vec::new();
    let plugins =
        payload.pointer("/data/plugins").and_then(Value::as_array).cloned().unwrap_or_default();
    for plugin in plugins {
        let id = plugin.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
        if plugin.get("injected").and_then(Value::as_bool) == Some(true) {
            let evals = plugin
                .get("evals")
                .and_then(Value::as_array)
                .map(|items| {
                    items.iter().filter_map(Value::as_str).map(ToString::to_string).collect()
                })
                .unwrap_or_default();
            inject.push((id, evals));
        } else {
            skipped.push(SkippedPlugin {
                id,
                reason: plugin
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("ORIGIN_MISMATCH")
                    .to_string(),
            });
        }
    }
    Ok((inject, skipped))
}

/// 把结果写进一个具体 WebView 标签页；已卸载的标签页直接跳过。
fn apply_evals(
    app: &tauri::AppHandle,
    label: &str,
    evals: &[(String, Vec<String>)],
) -> Vec<String> {
    let Some(webview) = app.get_webview(label) else {
        return Vec::new();
    };
    let mut injected = Vec::new();
    for (id, scripts) in evals {
        let mut ok = true;
        for script in scripts {
            if let Err(error) = webview.eval(script) {
                tracing::warn!(plugin = %id, error = %error, "注入插件内容脚本失败");
                ok = false;
            }
        }
        if ok {
            injected.push(id.clone());
        }
    }
    injected
}

/// 页面加载完成后自动注入（宿主侧声明式路径）。
///
/// 在独立任务里跑：`on_page_load` 回调处于主线程且不在 tokio 上下文里，直接发
/// HTTP 会卡住页面；失败只记日志，不影响页面本身。
pub(crate) fn inject_for_page(app: tauri::AppHandle, label: String, tab_id: String, url: String) {
    if url.len() > MAX_URL_LEN {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let base_url = {
            let state = app.state::<AppState>();
            state.ad_server.base_url()
        };
        let Some(base_url) = base_url else {
            tracing::debug!("ad-server 未就绪，跳过插件内容脚本注入");
            return;
        };
        let (evals, skipped) = match fetch_evals(&base_url, None, &url).await {
            Ok(result) => result,
            Err(error) => {
                tracing::warn!(error = %error, "获取插件内容脚本失败");
                return;
            },
        };
        let injected = apply_evals(&app, &label, &evals);
        if !injected.is_empty() {
            tracing::info!(tab = %tab_id, plugins = ?injected, "已注入插件内容脚本");
        }
        if !skipped.is_empty() {
            tracing::debug!(tab = %tab_id, skipped = ?skipped, "跳过未注入的插件");
        }
    });
}

/// `plugin_inject_content`：插件经消息总线请求注入自己的脚本，返回可观测结果。
///
/// 与自动注入共用同一套判定：origin 不匹配、未授权、未启用都只会得到 `skipped`
/// 原因，不会执行任何代码。
#[tauri::command]
pub async fn plugin_inject_content(
    app: tauri::AppHandle,
    plugin_id: String,
    tab_id: String,
) -> Result<InjectionReport, AppError> {
    if tab_id.trim().is_empty() {
        return Err(AppError::InvalidInput("缺少浏览器标签标识".to_string()));
    }
    let label = adl_browser::webview_label(&tab_id);
    let webview = app
        .get_webview(&label)
        .ok_or_else(|| AppError::NotFound(format!("浏览器标签 {tab_id} 不存在")))?;
    let url = webview
        .url()
        .map_err(|error| AppError::Internal(format!("读取标签页地址失败：{error}")))?
        .to_string();
    if url.len() > MAX_URL_LEN {
        return Err(AppError::InvalidInput("页面 URL 过长".to_string()));
    }
    let base_url = {
        let state = app.state::<AppState>();
        state.ad_server.base_url()
    }
    .ok_or_else(|| AppError::Internal("ad-server 未就绪，无法判定内容脚本".to_string()))?;

    let (evals, skipped) = fetch_evals(&base_url, Some(&plugin_id), &url).await?;
    let injected = apply_evals(&app, &label, &evals);
    Ok(InjectionReport { tab_id, url, injected, skipped })
}
