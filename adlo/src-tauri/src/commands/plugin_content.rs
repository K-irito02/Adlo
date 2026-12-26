//! 插件内容脚本的桌面注入适配层。
//!
//! 判定（是否启用、是否授权、origin 是否命中）全部在 ad-server 的内核里完成，
//! 这里只做两件事：把页面 URL 交给 `/plugin/content-scripts`，以及把返回的
//! `eval` 字符串塞进对应标签页的 WebView。浏览器模式没有等价的 DOM 注入能力，
//! 由前端桥接直接回 `NOT_SUPPORTED`，不经过这里。
//!
//! 注入结果只回给调用方（总线的 `browser.inject`）：票 05 要求结果仅经类型化消息
//! 总线回传，因此这里不再额外广播事件。`dispatched` 只表示 WebView2 已接收 `eval`
//! 调用，不代表脚本已完成执行（WebView2 的 `eval` 没有执行回执）。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::Manager;

use crate::state::AppState;
use adl_errors::AppError;

/// 判定请求的超时：ad-server 是本地子进程，3 秒足够且不拖住页面。
const CONTENT_SCRIPT_TIMEOUT: Duration = Duration::from_secs(3);
/// 页面 URL 的传输上限，与 ad-server 侧校验保持一致。
const MAX_URL_LEN: usize = 4096;
/// 同一标签页的同一 URL 在这个窗口内只注入一次，挡掉重复的页面加载事件。
const RECENT_URL_WINDOW: Duration = Duration::from_secs(2);

/// 一次注入的可观测结果。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InjectionReport {
    pub tab_id: String,
    pub url: String,
    /// 已把脚本派发给页面的插件标识（不代表脚本已经执行完）。
    pub dispatched: Vec<String>,
    /// 未注入的插件与原因（`NOT_ENABLED` / `NOT_GRANTED` / `ORIGIN_MISMATCH` /
    /// `SCRIPT_UNREADABLE` / `NOT_ACTIVATED` / `PLUGIN_UNAVAILABLE`）。
    pub skipped: Vec<SkippedPlugin>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedPlugin {
    pub id: String,
    pub reason: String,
}

/// 复用连接池，避免每次页面加载都重新建客户端。
fn http_client() -> Result<&'static reqwest::Client, AppError> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    Ok(CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(CONTENT_SCRIPT_TIMEOUT)
            .build()
            .expect("failed to build plugin content-script client")
    }))
}

/// 最近一次注入过的 `(tab_id, url)`；只挡重复事件，不阻止插件主动导航后再次注入。
fn recent_injections() -> &'static Mutex<HashMap<(String, String), Instant>> {
    static RECENT: OnceLock<Mutex<HashMap<(String, String), Instant>>> = OnceLock::new();
    RECENT.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 原子地占一个 `(tab, url)` 名额；最近注入过则返回 `false`。
fn claim_injection_slot(tab_id: &str, url: &str) -> bool {
    let Ok(mut recent) = recent_injections().lock() else {
        // 锁中毒时宁可放行：页面本身还有去重标记，这里只是性能/循环保护。
        return true;
    };
    let now = Instant::now();
    recent.retain(|_, at| now.duration_since(*at) < RECENT_URL_WINDOW);
    let key = (tab_id.to_string(), url.to_string());
    if recent.contains_key(&key) {
        return false;
    }
    recent.insert(key, now);
    true
}

/// 构造 `/plugin/content-scripts` 请求体：只携带页面 URL 与要判定的插件 id 列表。
fn content_scripts_body(page_url: &str, ids: &[String]) -> Value {
    json!({ "url": page_url, "ids": ids })
}

/// 自动注入的前置计划：URL 校验 → 读激活集合 → 去重占位，顺序固定。
#[derive(Debug, Clone, PartialEq, Eq)]
struct AutoInjectionPlan {
    tab_id: String,
    url: String,
    ids: Vec<String>,
}

fn plan_auto_injection(
    tab_id: &str,
    url: &str,
    load_active_ids: impl FnOnce() -> Vec<String>,
    claim_slot: impl FnOnce(&str, &str) -> bool,
) -> Option<AutoInjectionPlan> {
    if url.len() > MAX_URL_LEN || !adl_plugin::is_injectable_url(url) {
        return None;
    }
    let ids = load_active_ids();
    if ids.is_empty() {
        tracing::debug!(tab = %tab_id, url = %url, "标签页没有已激活插件，跳过自动注入");
        return None;
    }
    if !claim_slot(tab_id, url) {
        tracing::debug!(tab = %tab_id, url = %url, "同一 URL 刚注入过，跳过重复事件");
        return None;
    }
    Some(AutoInjectionPlan { tab_id: tab_id.to_string(), url: url.to_string(), ids })
}

/// 响应返回后按实时激活状态过滤，关闭「抓取期间取消激活」的竞态。
fn retain_live_active(
    evals: &mut Vec<(String, Vec<String>)>,
    skipped: &mut Vec<SkippedPlugin>,
    tab_id: &str,
    is_activated: impl Fn(&str, &str) -> bool,
) {
    evals.retain(|(id, _)| {
        let active = is_activated(id, tab_id);
        if !active {
            skipped.push(SkippedPlugin { id: id.clone(), reason: "NOT_ACTIVATED".to_string() });
        }
        active
    });
}

/// 一次内容脚本判定的结果（注入条目 + 跳过说明）。
type FetchedEvals = (Vec<(String, Vec<String>)>, Vec<SkippedPlugin>);

/// 读取标签页当前 URL；WebView 已销毁或 URL 不可读时返回 `None`。
fn current_webview_url(app: &tauri::AppHandle, label: &str) -> Option<String> {
    app.get_webview(label)?.url().ok().map(|url| url.to_string())
}

/// await 之后当前页面 URL 是否仍与被请求的页面一致。
fn url_still_matches(current: Option<&str>, expected: &str) -> bool {
    current.is_some_and(|current| current == expected)
}

/// 在抓取返回后复核页面未导航，避免把旧页面的注入结果落到新文档。
async fn fetch_evals_for_current_page<F, Fut, C>(
    page_url: &str,
    fetch: F,
    current_url: C,
) -> Result<Option<FetchedEvals>, AppError>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<FetchedEvals, AppError>>,
    C: FnOnce() -> Option<String>,
{
    let fetched = fetch().await?;
    if url_still_matches(current_url().as_deref(), page_url) { Ok(Some(fetched)) } else { Ok(None) }
}

/// 向 ad-server 询问「这个 URL 该注入哪些插件脚本」。
///
/// 返回每个插件的 `(id, eval 列表)`；未注入的插件在 `skipped` 里带原因。
async fn fetch_evals(
    base_url: &str,
    plugin_ids: &[String],
    page_url: &str,
) -> Result<FetchedEvals, AppError> {
    let body = content_scripts_body(page_url, plugin_ids);
    let response = http_client()?
        .post(format!("{base_url}/plugin/content-scripts"))
        .json(&body)
        .send()
        .await
        .map_err(|error| AppError::Internal(format!("请求插件内容脚本失败：{error}")))?;
    let status = response.status();
    let payload: Value = response
        .json()
        .await
        .map_err(|error| AppError::Internal(format!("解析插件内容脚本响应失败：{error}")))?;
    if payload.get("ok").and_then(Value::as_bool) != Some(true) {
        let code = payload.pointer("/error/code").and_then(Value::as_str).unwrap_or("");
        let message = payload
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("插件内容脚本判定失败");
        return Err(match code {
            "NOT_FOUND" => AppError::NotFound(message.to_string()),
            "INVALID_INPUT" => AppError::InvalidInput(message.to_string()),
            "APPROVAL_REQUIRED" => AppError::ApprovalRequired(message.to_string()),
            "SECURITY_ERROR" => AppError::Security(message.to_string()),
            _ => AppError::Internal(format!("{status} {message}")),
        });
    }
    let plugins = payload
        .pointer("/data/plugins")
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::Internal("插件内容脚本响应缺少 plugins 数组".to_string()))?;

    let mut inject = Vec::new();
    let mut skipped = Vec::new();
    for plugin in plugins {
        let id = plugin
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| AppError::Internal("插件内容脚本响应缺少 id".to_string()))?
            .to_string();
        if plugin.get("injected").and_then(Value::as_bool) == Some(true) {
            let items = plugin
                .get("evals")
                .and_then(Value::as_array)
                .ok_or_else(|| AppError::Internal(format!("插件 {id} 的注入响应缺少 evals")))?;
            let mut evals = Vec::with_capacity(items.len());
            for item in items {
                evals.push(
                    item.as_str()
                        .ok_or_else(|| {
                            AppError::Internal(format!("插件 {id} 的 evals 含非字符串条目"))
                        })?
                        .to_string(),
                );
            }
            inject.push((id, evals));
        } else {
            let reason = plugin
                .get("reason")
                .and_then(Value::as_str)
                .ok_or_else(|| AppError::Internal(format!("插件 {id} 的跳过响应缺少 reason")))?;
            skipped.push(SkippedPlugin { id, reason: reason.to_string() });
        }
    }
    Ok((inject, skipped))
}

/// 把结果写进一个具体 WebView 标签页；已卸载的标签页返回空列表。
fn apply_evals(
    app: &tauri::AppHandle,
    label: &str,
    evals: &[(String, Vec<String>)],
) -> Vec<String> {
    let Some(webview) = app.get_webview(label) else {
        return Vec::new();
    };
    let mut dispatched = Vec::new();
    for (id, scripts) in evals {
        let mut ok = true;
        for script in scripts {
            if let Err(error) = webview.eval(script) {
                tracing::warn!(plugin = %id, error = %error, "派发插件内容脚本失败");
                ok = false;
            }
        }
        if ok {
            dispatched.push(id.clone());
        }
    }
    dispatched
}

/// 页面加载完成后自动注入（宿主侧声明式路径）。
///
/// 在独立任务里跑：`on_page_load` 回调处于主线程且不在 tokio 上下文里，直接发
/// HTTP 会卡住页面；失败只记日志，不影响页面本身。
pub(crate) fn inject_for_page(app: tauri::AppHandle, label: String, tab_id: String, url: String) {
    let Some(plan) = plan_auto_injection(
        &tab_id,
        &url,
        || crate::commands::plugin_activation::active_plugins_for_tab(&tab_id),
        claim_injection_slot,
    ) else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let base_url = {
            let state = app.state::<AppState>();
            state.ad_server.base_url()
        };
        let Some(base_url) = base_url else {
            tracing::debug!("ad-server 未就绪，跳过插件内容脚本注入");
            return;
        };
        let (mut evals, mut skipped) = match fetch_evals_for_current_page(
            &plan.url,
            || fetch_evals(&base_url, &plan.ids, &plan.url),
            || current_webview_url(&app, &label),
        )
        .await
        {
            Ok(Some(result)) => result,
            Ok(None) => {
                tracing::debug!(tab = %plan.tab_id, url = %plan.url, "标签页在抓取期间已导航，丢弃自动注入结果");
                return;
            },
            Err(error) => {
                tracing::warn!(error = %error, "获取插件内容脚本失败");
                return;
            },
        };
        // 响应返回后再次按实时激活状态过滤，关闭抓取期间取消激活的竞态。
        retain_live_active(
            &mut evals,
            &mut skipped,
            &plan.tab_id,
            crate::commands::plugin_activation::is_activated,
        );
        let dispatched = apply_evals(&app, &label, &evals);
        if !dispatched.is_empty() {
            tracing::info!(tab = %plan.tab_id, plugins = ?dispatched, "已派发插件内容脚本");
        }
        if !skipped.is_empty() {
            tracing::debug!(tab = %plan.tab_id, skipped = ?skipped, "跳过未注入的插件");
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
) -> adl_types::IpcResult<InjectionReport> {
    crate::commands::ipc(inject_content(app, plugin_id, tab_id).await)
}

async fn inject_content(
    app: tauri::AppHandle,
    plugin_id: String,
    tab_id: String,
) -> Result<InjectionReport, AppError> {
    if tab_id.trim().is_empty() {
        return Err(AppError::InvalidInput("没有活动的浏览器标签页，无法注入内容脚本".to_string()));
    }
    let label = adl_browser::webview_label(&tab_id);
    let webview = app
        .get_webview(&label)
        .ok_or_else(|| AppError::NotFound(format!("浏览器标签 {tab_id} 不存在")))?;
    let url = webview
        .url()
        .map_err(|error| AppError::Internal(format!("读取标签页地址失败：{error}")))?
        .to_string();
    if url.len() > MAX_URL_LEN || !adl_plugin::is_injectable_url(&url) {
        return Err(AppError::InvalidInput("当前页面不是可注入的 http(s) 页面".to_string()));
    }
    let base_url = {
        let state = app.state::<AppState>();
        state.ad_server.base_url()
    }
    .ok_or_else(|| AppError::Internal("ad-server 未就绪，无法判定内容脚本".to_string()))?;

    let (evals, skipped) = fetch_evals_for_current_page(
        &url,
        || fetch_evals(&base_url, std::slice::from_ref(&plugin_id), &url),
        || current_webview_url(&app, &label),
    )
    .await?
    .ok_or_else(|| AppError::InvalidInput("当前页面已导航，内容脚本注入已取消".to_string()))?;
    let dispatched = apply_evals(&app, &label, &evals);
    Ok(InjectionReport { tab_id, url, dispatched, skipped })
}

/// 一次激活开关的可观测结果：回带该标签页当前的激活集合，调用方无需再查。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivationReport {
    pub tab_id: String,
    pub plugin_id: String,
    pub active: bool,
    pub plugins: Vec<String>,
}

/// `plugin_toggle_activation`：在指定标签页上激活 / 停用插件。
///
/// 激活只对当前文档生效：登记激活表（让同一标签页的后续页面加载能通过闸门）
/// 并把该插件的脚本注入当前文档；停用则请页面自行还原并撤销登记。
#[tauri::command]
pub async fn plugin_toggle_activation(
    app: tauri::AppHandle,
    plugin_id: String,
    tab_id: String,
    active: bool,
) -> adl_types::IpcResult<ActivationReport> {
    crate::commands::ipc(toggle_activation(app, plugin_id, tab_id, active).await)
}

async fn toggle_activation(
    app: tauri::AppHandle,
    plugin_id: String,
    tab_id: String,
    active: bool,
) -> Result<ActivationReport, AppError> {
    if tab_id.trim().is_empty() {
        return Err(AppError::InvalidInput("没有活动的浏览器标签页".to_string()));
    }
    let label = adl_browser::webview_label(&tab_id);
    let webview = app
        .get_webview(&label)
        .ok_or_else(|| AppError::NotFound(format!("浏览器标签 {tab_id} 不存在")))?;

    if active {
        let url = webview
            .url()
            .map_err(|error| AppError::Internal(format!("读取标签页地址失败：{error}")))?
            .to_string();
        if !adl_plugin::is_injectable_url(&url) {
            return Err(AppError::InvalidInput("当前页面不是可注入的 http(s) 页面".to_string()));
        }
        let base_url = {
            let state = app.state::<AppState>();
            state.ad_server.base_url()
        }
        .ok_or_else(|| AppError::Internal("ad-server 未就绪".to_string()))?;
        let (evals, skipped) = fetch_evals_for_current_page(
            &url,
            || fetch_evals(&base_url, std::slice::from_ref(&plugin_id), &url),
            || current_webview_url(&app, &label),
        )
        .await?
        .ok_or_else(|| AppError::InvalidInput("当前页面已导航，无法激活插件".to_string()))?;
        // 内核拒绝时不能只点亮图标：把 skipped 的原因翻译成用户能懂的报错，
        // 否则界面显示已激活、页面却毫无变化。
        ensure_activation_allowed(&plugin_id, &evals, &skipped)?;
        // 先登记再注入：并发的页面加载此时已能看到激活状态，不会被闸门挡掉。
        crate::commands::plugin_activation::activate(&plugin_id, &tab_id);
        apply_evals(&app, &label, &evals);
    } else {
        // 先改表再还原：还原脚本 eval 失败时闸门已经落下，后续页面加载不会再注入；
        // 代价是当前文档保留已注入的 DOM 效果，直到下一次刷新。这里的取舍是宁可
        // 漏掉一次立即还原，也不能让「已停用」状态被后续注入绕过。
        crate::commands::plugin_activation::deactivate(&plugin_id, &tab_id);
        if let Err(error) = webview.eval(adl_plugin::restore_script(&plugin_id)) {
            tracing::warn!(plugin = %plugin_id, error = %error, "派发插件还原脚本失败");
        }
    }

    Ok(ActivationReport {
        plugins: crate::commands::plugin_activation::active_plugins_for_tab(&tab_id),
        tab_id,
        plugin_id,
        active,
    })
}

/// 激活前置校验：内核拒绝（返回空 `evals`）时把 `skipped` 的原因翻译成错误。
///
/// 自动注入路径不走这里——它只记录跳过原因，不向页面报错。
fn ensure_activation_allowed(
    plugin_id: &str,
    evals: &[(String, Vec<String>)],
    skipped: &[SkippedPlugin],
) -> Result<(), AppError> {
    if !evals.is_empty() {
        return Ok(());
    }
    let reason =
        skipped.iter().find(|entry| entry.id == plugin_id).map(|entry| entry.reason.as_str());
    Err(activation_error(reason))
}

/// 把内核给出的跳过原因翻译成激活失败时返回给界面的错误。
fn activation_error(reason: Option<&str>) -> AppError {
    match reason {
        Some("NOT_ENABLED") => AppError::InvalidInput("插件未启用，请先在插件面板启用".to_string()),
        Some("NOT_GRANTED") => AppError::ApprovalRequired("插件未授权网页注入能力".to_string()),
        Some("ORIGIN_MISMATCH") => {
            AppError::InvalidInput("当前页面不在该插件的注入范围内".to_string())
        },
        Some("SCRIPT_UNREADABLE") => {
            AppError::Internal("插件脚本不可读，请重新导入插件".to_string())
        },
        _ => AppError::Internal("插件内容脚本判定失败".to_string()),
    }
}

/// `plugin_push_config`：把插件的持久化配置推送到指定标签页的当前文档。
///
/// 配置存在插件命名空间的保留键 `__adl.config` 里；未授权 / 未设置都按「无配置」处理。
#[tauri::command]
pub async fn plugin_push_config(
    app: tauri::AppHandle,
    plugin_id: String,
    tab_id: String,
) -> adl_types::IpcResult<()> {
    crate::commands::ipc(push_config(app, plugin_id, tab_id).await)
}

async fn push_config(
    app: tauri::AppHandle,
    plugin_id: String,
    tab_id: String,
) -> Result<(), AppError> {
    if tab_id.trim().is_empty() {
        return Err(AppError::InvalidInput("没有活动的浏览器标签页，无法推送插件配置".to_string()));
    }
    let label = adl_browser::webview_label(&tab_id);
    let webview = app
        .get_webview(&label)
        .ok_or_else(|| AppError::NotFound(format!("浏览器标签 {tab_id} 不存在")))?;
    let base_url = {
        let state = app.state::<AppState>();
        state.ad_server.base_url()
    }
    .ok_or_else(|| AppError::Internal("ad-server 未就绪".to_string()))?;
    let config = fetch_config(&base_url, &plugin_id).await?;
    // 语言 / 主题属于宿主事实：从 ad-server 的 `/app/info` 读；读不到时显式回落到
    // 「跟随系统」两个标记值（与脚本侧 `resolveLocale` / `resolveTheme` 的判据一致）。
    let (language, theme) = fetch_host_env(&base_url)
        .await
        .unwrap_or_else(|| ("system".to_string(), "system".to_string()));
    let host_env = adl_plugin::HostEnv { language: language.as_str(), theme: theme.as_str() };
    webview
        .eval(adl_plugin::config_eval(&plugin_id, config.as_deref().unwrap_or("null"), host_env))
        .map_err(|error| AppError::Internal(format!("推送插件配置失败：{error}")))?;
    Ok(())
}

/// 从 ad-server 读宿主的语言 / 主题设置，用于给页面内 UI（角标）注入环境。
///
/// 读取失败不阻断注入：调用方回落到默认值（`system` / `system`），脚本自行解析，
/// 界面也不会卡在某个硬编码语言上。`config.language` / `config.themeMode` 的取值
/// 直接来自 `AppConfig`（如 `zh-CN` / `system` / `dark`）。
async fn fetch_host_env(base_url: &str) -> Option<(String, String)> {
    let client = http_client().ok()?;
    let payload: Value =
        client.get(format!("{base_url}/app/info")).send().await.ok()?.json().await.ok()?;
    host_env_from_payload(&payload)
}

/// 从 `/app/info` 的响应体里取语言 / 主题。
///
/// 响应形状是 `{ ok, data }`，`data` 本身就是 `AppInfo`（字段平铺，`config` 是它的
/// 直接子字段）。抽成纯函数是为了能用真实响应形状写单测——指针写错时
/// 只会静默回落到 `system`，没有人会注意到。
fn host_env_from_payload(payload: &Value) -> Option<(String, String)> {
    if payload.get("ok").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let config = payload.pointer("/data/config")?;
    let language = config.get("language").and_then(Value::as_str)?;
    let theme = config.get("themeMode").and_then(Value::as_str)?;
    Some((language.to_string(), theme.to_string()))
}

/// `plugin_active_for_tab`：查询该标签页上已激活的插件 id（稳定排序）。
#[tauri::command]
pub fn plugin_active_for_tab(tab_id: String) -> adl_types::IpcResult<Vec<String>> {
    crate::commands::ipc(Ok(crate::commands::plugin_activation::active_plugins_for_tab(&tab_id)))
}

/// 读插件的持久化配置（保留键 `__adl.config`）。
///
/// 复用 `POST /plugin/storage/get`：内核在插件缺少 `plugin.storage` 授权时返回
/// `Ok(None)`，HTTP 层映射成成功的 `null`，因此非 ok 回包在本实现里按「无配置」处理。
async fn fetch_config(base_url: &str, plugin_id: &str) -> Result<Option<String>, AppError> {
    let response = http_client()?
        .post(format!("{base_url}/plugin/storage/get"))
        .json(&json!({ "id": plugin_id, "key": "__adl.config" }))
        .send()
        .await
        .map_err(|error| AppError::Internal(format!("请求插件配置失败：{error}")))?;
    let payload: Value = response
        .json()
        .await
        .map_err(|error| AppError::Internal(format!("解析插件配置响应失败：{error}")))?;
    Ok(config_from_payload(&payload))
}

/// 从 `/plugin/storage/get` 的回包里取出配置字符串。
///
/// 只有 `ok: true` 且 `data` 是字符串才算有配置；非 ok 回包与 `data: null`
/// 都按「无配置」处理，避免配置缺失阻断激活流程。
fn config_from_payload(payload: &Value) -> Option<String> {
    if payload.get("ok").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    payload.pointer("/data").and_then(Value::as_str).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_payload_ok_with_string() {
        let payload = json!({ "ok": true, "data": "{\"targetLang\":\"ja\"}" });
        assert_eq!(config_from_payload(&payload).as_deref(), Some("{\"targetLang\":\"ja\"}"));
    }

    #[test]
    fn config_payload_ok_with_null_data() {
        let payload = json!({ "ok": true, "data": null });
        assert_eq!(config_from_payload(&payload), None);
    }

    #[test]
    fn config_payload_error_envelope() {
        let payload =
            json!({ "ok": false, "error": { "code": "NOT_GRANTED", "message": "no grant" } });
        assert_eq!(config_from_payload(&payload), None);
    }

    #[test]
    fn host_env_reads_the_real_app_info_shape() {
        // 回归（R1 rev2）：`/app/info` 的真实形状是 `{ ok, data }`，`data` 就是 `AppInfo`
        // 本身（`config` 是直接子字段）。此前读 `/data/info/config` 取不到值，
        // 于是静默回落到 system/system。
        let payload = json!({
            "ok": true,
            "data": {
                "appName": "Adlo",
                "version": "0.1.0",
                "config": { "language": "en-US", "themeMode": "light" }
            }
        });
        assert_eq!(
            host_env_from_payload(&payload),
            Some(("en-US".to_string(), "light".to_string()))
        );
    }

    #[test]
    fn host_env_is_none_for_error_envelope_or_missing_config() {
        let error = json!({ "ok": false, "error": { "code": "INTERNAL", "message": "boom" } });
        assert_eq!(host_env_from_payload(&error), None);

        let no_config = json!({ "ok": true, "data": { "appName": "Adlo" } });
        assert_eq!(host_env_from_payload(&no_config), None);
    }

    #[test]
    fn activation_guard_rejects_empty_evals() {
        let skipped =
            vec![SkippedPlugin { id: "demo".to_string(), reason: "NOT_GRANTED".to_string() }];
        assert!(matches!(
            ensure_activation_allowed("demo", &[], &skipped),
            Err(AppError::ApprovalRequired(message)) if message == "插件未授权网页注入能力"
        ));
    }

    #[test]
    fn activation_guard_rejects_unknown_plugin_with_empty_evals() {
        let skipped =
            vec![SkippedPlugin { id: "other".to_string(), reason: "NOT_ENABLED".to_string() }];
        assert!(matches!(
            ensure_activation_allowed("demo", &[], &skipped),
            Err(AppError::Internal(message)) if message == "插件内容脚本判定失败"
        ));
        assert!(matches!(
            ensure_activation_allowed("demo", &[], &[]),
            Err(AppError::Internal(message)) if message == "插件内容脚本判定失败"
        ));
    }

    #[test]
    fn activation_guard_allows_non_empty_evals() {
        let evals = vec![("demo".to_string(), vec!["void 0;".to_string()])];
        assert!(ensure_activation_allowed("demo", &evals, &[]).is_ok());
    }

    #[test]
    fn activation_reason_not_enabled() {
        assert!(matches!(
            activation_error(Some("NOT_ENABLED")),
            AppError::InvalidInput(message) if message == "插件未启用，请先在插件面板启用"
        ));
    }

    #[test]
    fn activation_reason_not_granted() {
        assert!(matches!(
            activation_error(Some("NOT_GRANTED")),
            AppError::ApprovalRequired(message) if message == "插件未授权网页注入能力"
        ));
    }

    #[test]
    fn activation_reason_origin_mismatch() {
        assert!(matches!(
            activation_error(Some("ORIGIN_MISMATCH")),
            AppError::InvalidInput(message) if message == "当前页面不在该插件的注入范围内"
        ));
    }

    #[test]
    fn activation_reason_script_unreadable() {
        assert!(matches!(
            activation_error(Some("SCRIPT_UNREADABLE")),
            AppError::Internal(message) if message == "插件脚本不可读，请重新导入插件"
        ));
    }

    #[test]
    fn content_scripts_body_carries_url_and_requested_ids() {
        let ids = vec!["dev.example.a".to_string(), "dev.example.b".to_string()];
        let body = content_scripts_body("https://example.com/page", &ids);
        assert_eq!(
            body,
            json!({ "url": "https://example.com/page", "ids": ["dev.example.a", "dev.example.b"] })
        );
    }

    #[test]
    fn auto_injection_skips_claim_and_fetch_when_no_plugin_is_active() {
        let mut active_lookups = 0usize;
        let mut claim_calls = 0usize;
        let mut fetch_calls = 0usize;
        let plan = plan_auto_injection(
            "tab-inactive",
            "https://example.com/",
            || {
                active_lookups += 1;
                Vec::new()
            },
            |_, _| {
                claim_calls += 1;
                true
            },
        );
        if plan.is_some() {
            fetch_calls += 1;
        }
        assert!(plan.is_none());
        assert_eq!(active_lookups, 1);
        assert_eq!(claim_calls, 0, "无激活插件时不得占注入名额");
        assert_eq!(fetch_calls, 0, "无激活插件时不得发 HTTP/读盘");
    }

    #[test]
    fn auto_injection_requests_only_active_ids() {
        let mut claim_calls = 0usize;
        let mut fetch_calls = 0usize;
        let plan = plan_auto_injection(
            "tab-active",
            "https://example.com/page",
            || vec!["dev.example.b".to_string(), "dev.example.a".to_string()],
            |tab, url| {
                claim_calls += 1;
                assert_eq!(tab, "tab-active");
                assert_eq!(url, "https://example.com/page");
                true
            },
        )
        .expect("有激活插件且占位成功应生成计划");
        fetch_calls += 1;
        let body = content_scripts_body(&plan.url, &plan.ids);
        assert_eq!(
            body,
            json!({ "url": "https://example.com/page", "ids": ["dev.example.b", "dev.example.a"] })
        );
        assert_eq!(claim_calls, 1);
        assert_eq!(fetch_calls, 1);
        assert_eq!(plan.ids, vec!["dev.example.b".to_string(), "dev.example.a".to_string()]);
    }

    #[test]
    fn auto_injection_rejects_non_injectable_url_before_lookup_and_claim() {
        let mut active_lookups = 0usize;
        let mut claim_calls = 0usize;
        let plan = plan_auto_injection(
            "tab-file",
            "file:///C:/tmp/a.html",
            || {
                active_lookups += 1;
                vec!["dev.example.a".to_string()]
            },
            |_, _| {
                claim_calls += 1;
                true
            },
        );
        assert!(plan.is_none());
        assert_eq!(active_lookups, 0);
        assert_eq!(claim_calls, 0);
    }

    #[test]
    fn auto_injection_skips_fetch_when_recent_slot_is_taken() {
        let mut claim_calls = 0usize;
        let mut fetch_calls = 0usize;
        let plan = plan_auto_injection(
            "tab-dup",
            "https://example.com/page",
            || vec!["dev.example.a".to_string()],
            |_, _| {
                claim_calls += 1;
                false
            },
        );
        if plan.is_some() {
            fetch_calls += 1;
        }
        assert!(plan.is_none());
        assert_eq!(claim_calls, 1);
        assert_eq!(fetch_calls, 0);
    }

    #[test]
    fn auto_injection_retains_only_still_active_plugins_after_fetch() {
        let mut evals = vec![
            ("dev.example.a".to_string(), vec!["void 0;".to_string()]),
            ("dev.example.b".to_string(), vec!["void 0;".to_string()]),
        ];
        let mut skipped = vec![SkippedPlugin {
            id: "dev.example.c".to_string(),
            reason: "NOT_GRANTED".to_string(),
        }];
        let checks = std::cell::RefCell::new(Vec::new());
        retain_live_active(&mut evals, &mut skipped, "tab-race", |id, tab| {
            checks.borrow_mut().push((id.to_string(), tab.to_string()));
            id == "dev.example.a"
        });
        assert_eq!(evals.len(), 1);
        assert_eq!(evals[0].0, "dev.example.a");
        assert_eq!(skipped.len(), 2);
        assert_eq!(skipped[1].id, "dev.example.b");
        assert_eq!(skipped[1].reason, "NOT_ACTIVATED");
        assert!(checks.borrow().iter().all(|(_, tab)| tab == "tab-race"));
    }

    #[tokio::test]
    async fn fetch_for_current_page_discards_result_after_navigation() {
        let fetched: FetchedEvals =
            (vec![("dev.example.a".to_string(), vec!["void 0;".to_string()])], Vec::new());
        let calls = std::cell::Cell::new(0usize);
        let navigated = fetch_evals_for_current_page(
            "https://a.test/page",
            || async {
                calls.set(calls.get() + 1);
                Ok::<FetchedEvals, AppError>(fetched.clone())
            },
            || Some("https://b.test/other".to_string()),
        )
        .await
        .unwrap();
        assert!(navigated.is_none(), "navigation during fetch must discard fetched evals");
        assert_eq!(calls.get(), 1);
        let kept = fetch_evals_for_current_page(
            "https://a.test/page",
            || async { Ok::<FetchedEvals, AppError>(fetched.clone()) },
            || Some("https://a.test/page".to_string()),
        )
        .await
        .unwrap();
        assert_eq!(kept.map(|(evals, _)| evals.len()), Some(1));
        let gone = fetch_evals_for_current_page(
            "https://a.test/page",
            || async { Ok::<FetchedEvals, AppError>(fetched.clone()) },
            || None,
        )
        .await
        .unwrap();
        assert!(gone.is_none(), "unreadable/missing webview must discard fetched evals");
    }

    #[test]
    fn activation_reason_unknown_or_missing() {
        assert!(matches!(
            activation_error(Some("SOMETHING_ELSE")),
            AppError::Internal(message) if message == "插件内容脚本判定失败"
        ));
        assert!(matches!(
            activation_error(None),
            AppError::Internal(message) if message == "插件内容脚本判定失败"
        ));
    }
}
