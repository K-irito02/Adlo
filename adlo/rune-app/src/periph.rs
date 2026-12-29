#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
//! Peripheral domain models and transport: clipboard history, system monitor
//! snapshot and plugin registry list/control. Pure parsers stay testable on
//! every target; only the native build talks HTTP to `adl-server`.

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardItemView {
    pub id: String,
    pub kind: String,
    pub preview: String,
    pub source_app: Option<String>,
    pub created_at: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProcessView {
    pub pid: u32,
    pub name: String,
    pub cpu_usage: f32,
    pub memory: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiskView {
    pub mount: String,
    pub total: u64,
    pub available: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetView {
    pub name: String,
    pub rx_bps: u64,
    pub tx_bps: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SysmonView {
    pub cpu_total: f32,
    pub memory_used: u64,
    pub memory_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub uptime_secs: u64,
    pub processes: Vec<ProcessView>,
    pub disks: Vec<DiskView>,
    pub networks: Vec<NetView>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub status: String,
    pub consented: bool,
    pub builtin: bool,
    pub panel_entry: Option<String>,
    pub origins: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContentScriptDecisionView {
    pub plugin_id: String,
    pub injected: bool,
    pub reason: Option<String>,
    pub evals: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WslDistroView {
    pub name: String,
    pub version: u32,
    pub is_default: bool,
    pub duplicate_count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WslDetectionView {
    pub supported: bool,
    pub distros: Vec<WslDistroView>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppInfoView {
    pub app_name: String,
    pub version: String,
    pub shell: String,
    pub webview_version: Option<String>,
    pub os: String,
    pub arch: String,
    pub log_dir: String,
    pub language: Option<String>,
    pub theme_mode: Option<String>,
    pub link_open_method: Option<String>,
    pub agent_link_intercept: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeripheralOp {
    LoadAppInfo,
    SavePreferences {
        language: Option<String>,
        theme_mode: Option<String>,
        link_open_method: Option<String>,
        agent_link_intercept: Option<bool>,
    },
    LoadClipboard,
    ClipboardWrite {
        id: String,
    },
    ClipboardRemove {
        id: String,
    },
    ClipboardClear,
    LoadSysmon,
    LoadPlugins,
    LocalSpecDoc,
    PluginStatus {
        id: String,
        status: String,
    },
    PluginUninstall {
        id: String,
    },
    ContentScripts {
        url: String,
        ids: Vec<String>,
    },
    DefaultBrowserStatus,
    DefaultBrowserRegister,
    CheckUpdate {
        data_root: String,
        current_version: String,
    },
    DownloadUpdate {
        data_root: String,
        current_version: String,
    },
    InstallUpdate {
        data_root: String,
        current_version: String,
        log_dir: String,
    },
    LoadStagedUpdate {
        data_root: String,
        current_version: String,
    },
    WslDetect,
    PortScan {
        ports: Vec<u16>,
    },
    MediaSessionUpdate {
        title: String,
        status: String,
    },
    MediaSessionClear,
    MediaSessionCommands,
}

impl PeripheralOp {
    pub fn busy_label(&self) -> &'static str {
        match self {
            Self::LoadAppInfo => "读取应用信息",
            Self::SavePreferences { .. } => "保存偏好设置",
            Self::LoadClipboard => "读取剪贴板历史",
            Self::ClipboardWrite { .. } => "写回剪贴板",
            Self::ClipboardRemove { .. } => "移除剪贴板条目",
            Self::ClipboardClear => "清空剪贴板历史",
            Self::LoadSysmon => "读取系统监控",
            Self::LoadPlugins => "读取插件列表",
            Self::LocalSpecDoc => "准备插件开发文档",
            Self::PluginStatus { .. } => "更新插件状态",
            Self::PluginUninstall { .. } => "卸载插件",
            Self::ContentScripts { .. } => "判定插件内容脚本",
            Self::DefaultBrowserStatus => "读取默认浏览器状态",
            Self::DefaultBrowserRegister => "注册默认浏览器并打开设置",
            Self::CheckUpdate { .. } => "检查应用更新",
            Self::DownloadUpdate { .. } => "下载并校验应用更新",
            Self::InstallUpdate { .. } => "启动应用更新安装器",
            Self::LoadStagedUpdate { .. } => "恢复暂存更新信息",
            Self::WslDetect => "检测 WSL 发行版",
            Self::PortScan { .. } => "扫描本地端口",
            Self::MediaSessionUpdate { .. } => "更新系统媒体会话",
            Self::MediaSessionClear => "清除系统媒体会话",
            Self::MediaSessionCommands => "读取系统媒体按钮回调",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PeripheralUpdate {
    AppInfo(Result<AppInfoView, String>),
    ContentScripts(Result<Vec<ContentScriptDecisionView>, String>),
    DefaultBrowser(Result<crate::default_browser::DefaultBrowserStatus, String>),
    Update(Result<crate::update::UpdateCheckView, String>),
    Wsl(Result<WslDetectionView, String>),
    PortScan(Result<Vec<crate::port_scan::PortScanEntry>, String>),
    MediaSession(Result<String, String>),
    Clipboard(Result<Vec<ClipboardItemView>, String>),
    Sysmon(Result<SysmonView, String>),
    Plugins(Result<Vec<PluginView>, String>),
    LocalSpec(Result<String, String>),
}

fn ipc_data(body: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(body).map_err(|e| format!("解析响应失败：{e}"))?;
    if value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        let message =
            value.pointer("/error/message").and_then(|v| v.as_str()).unwrap_or("请求失败");
        return Err(message.to_string());
    }
    Ok(value.get("data").cloned().unwrap_or(Value::Null))
}

fn truncate_preview(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in text.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        if ch == '\n' || ch == '\r' || ch == '\t' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn parse_wsl_detect(body: &str) -> Result<WslDetectionView, String> {
    let data = ipc_data(body)?;
    let distros = data
        .get("distros")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|item| WslDistroView {
                    name: item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    version: item.get("version").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                    is_default: item.get("isDefault").and_then(|v| v.as_bool()).unwrap_or(false),
                    duplicate_count: item
                        .get("duplicateCount")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1) as u32,
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(WslDetectionView {
        supported: data.get("supported").and_then(|v| v.as_bool()).unwrap_or(false),
        distros,
    })
}

pub fn parse_content_scripts(body: &str) -> Result<Vec<ContentScriptDecisionView>, String> {
    let data = ipc_data(body)?;
    Ok(data
        .get("plugins")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|plugin| ContentScriptDecisionView {
                    plugin_id: plugin.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    injected: plugin.get("injected").and_then(|v| v.as_bool()).unwrap_or(false),
                    reason: plugin.get("reason").and_then(|v| v.as_str()).map(str::to_string),
                    evals: plugin
                        .get("evals")
                        .and_then(|v| v.as_array())
                        .map(|items| {
                            items.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default())
}

pub fn parse_app_info(body: &str) -> Result<AppInfoView, String> {
    let data = ipc_data(body)?;
    let runtime = data.get("runtime").cloned().unwrap_or(Value::Null);
    let config = data.get("config").cloned().unwrap_or(Value::Null);
    Ok(AppInfoView {
        app_name: data.get("appName").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        version: data.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        shell: runtime.get("shell").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        webview_version: runtime.get("webviewVersion").and_then(|v| v.as_str()).map(str::to_string),
        os: runtime.get("os").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        arch: runtime.get("arch").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        log_dir: runtime.get("logDir").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        language: config.get("language").and_then(|v| v.as_str()).map(str::to_string),
        theme_mode: config.get("themeMode").and_then(|v| v.as_str()).map(str::to_string),
        link_open_method: config.get("linkOpenMethod").and_then(|v| v.as_str()).map(str::to_string),
        agent_link_intercept: config.get("agentLinkIntercept").and_then(|v| v.as_bool()),
    })
}

pub fn parse_clipboard_list(body: &str) -> Result<Vec<ClipboardItemView>, String> {
    let data = ipc_data(body)?;
    let items = data.as_array().ok_or_else(|| "剪贴板列表格式错误".to_string())?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let kind = item.get("kind").and_then(|v| v.as_str()).unwrap_or("text").to_string();
        let content = item.get("content").and_then(|v| v.as_str()).unwrap_or("");
        let preview = match kind.as_str() {
            "image" => {
                let width = item.get("imageWidth").and_then(|v| v.as_u64()).unwrap_or(0);
                let height = item.get("imageHeight").and_then(|v| v.as_u64()).unwrap_or(0);
                let bytes = item.get("imageBytes").and_then(|v| v.as_u64()).unwrap_or(0);
                format!("图片 {width}×{height} · {bytes} B")
            },
            _ => {
                if content.trim().is_empty() {
                    format!("({kind})")
                } else {
                    truncate_preview(content, 80)
                }
            },
        };
        out.push(ClipboardItemView {
            id,
            kind,
            preview,
            source_app: item.get("sourceApp").and_then(|v| v.as_str()).map(str::to_string),
            created_at: item.get("createdAt").and_then(|v| v.as_i64()).unwrap_or(0),
        });
    }
    Ok(out)
}

pub fn parse_sysmon(body: &str) -> Result<SysmonView, String> {
    let data = ipc_data(body)?;
    let num = |value: &Value, key: &str| value.get(key).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let processes = data
        .get("processes")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|proc_item| ProcessView {
                    pid: proc_item.get("pid").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                    name: proc_item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    cpu_usage: num(proc_item, "cpuUsage") as f32,
                    memory: proc_item.get("memory").and_then(|v| v.as_u64()).unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default();
    let disks = data
        .get("disks")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|disk| DiskView {
                    mount: disk.get("mount").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    total: disk.get("total").and_then(|v| v.as_u64()).unwrap_or(0),
                    available: disk.get("available").and_then(|v| v.as_u64()).unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default();
    let networks = data
        .get("networks")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|net| NetView {
                    name: net.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    rx_bps: net.get("rxBps").and_then(|v| v.as_u64()).unwrap_or(0),
                    tx_bps: net.get("txBps").and_then(|v| v.as_u64()).unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(SysmonView {
        cpu_total: num(&data, "cpuTotal") as f32,
        memory_used: data.get("memoryUsed").and_then(|v| v.as_u64()).unwrap_or(0),
        memory_total: data.get("memoryTotal").and_then(|v| v.as_u64()).unwrap_or(0),
        swap_used: data.get("swapUsed").and_then(|v| v.as_u64()).unwrap_or(0),
        swap_total: data.get("swapTotal").and_then(|v| v.as_u64()).unwrap_or(0),
        uptime_secs: data.get("uptimeSecs").and_then(|v| v.as_u64()).unwrap_or(0),
        processes,
        disks,
        networks,
    })
}

pub fn parse_plugins(body: &str) -> Result<Vec<PluginView>, String> {
    let data = ipc_data(body)?;
    let items = data.as_array().ok_or_else(|| "插件列表格式错误".to_string())?;
    Ok(items
        .iter()
        .map(|plugin| PluginView {
            id: plugin.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            name: plugin.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            version: plugin.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            status: plugin.get("status").and_then(|v| v.as_str()).unwrap_or("disabled").to_string(),
            consented: plugin.get("consented").and_then(|v| v.as_bool()).unwrap_or(false),
            builtin: plugin.get("builtin").and_then(|v| v.as_bool()).unwrap_or(false),
            panel_entry: plugin.get("panelEntry").and_then(|v| v.as_str()).map(str::to_string),
            origins: plugin
                .get("origins")
                .and_then(|v| v.as_array())
                .map(|list| {
                    list.iter().filter_map(|v| v.as_str().map(str::to_string)).collect::<Vec<_>>()
                })
                .unwrap_or_default(),
        })
        .filter(|plugin| !plugin.id.is_empty())
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::time::Duration;

    use super::*;

    fn client() -> Result<reqwest::blocking::Client, String> {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| format!("http client: {e}"))
    }

    fn get_body(client: &reqwest::blocking::Client, url: &str) -> Result<String, String> {
        let response = client.get(url).send().map_err(|e| format!("请求 {url}: {e}"))?;
        let status = response.status();
        let body = response.text().map_err(|e| format!("读取 {url}: {e}"))?;
        if !status.is_success() {
            return Err(format!("{url} -> HTTP {}", status.as_u16()));
        }
        Ok(body)
    }

    fn post_body(
        client: &reqwest::blocking::Client,
        url: &str,
        body: &Value,
    ) -> Result<String, String> {
        let response = client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .map_err(|e| format!("请求 {url}: {e}"))?;
        let status = response.status();
        let text = response.text().map_err(|e| format!("读取 {url}: {e}"))?;
        if !status.is_success() {
            return Err(format!("{url} -> HTTP {}", status.as_u16()));
        }
        Ok(text)
    }

    fn load_clipboard(
        client: &reqwest::blocking::Client,
        base: &str,
    ) -> Result<Vec<ClipboardItemView>, String> {
        let body = get_body(client, &format!("{base}/clipboard/list?limit=100"))?;
        parse_clipboard_list(&body)
    }

    fn load_plugins(
        client: &reqwest::blocking::Client,
        base: &str,
    ) -> Result<Vec<PluginView>, String> {
        let body = get_body(client, &format!("{base}/plugin/list"))?;
        parse_plugins(&body)
    }

    pub fn run(base_url: &str, op: &PeripheralOp) -> PeripheralUpdate {
        let client = match client() {
            Ok(client) => client,
            Err(error) => {
                return match op {
                    PeripheralOp::LoadAppInfo => PeripheralUpdate::AppInfo(Err(error)),
                    PeripheralOp::LoadSysmon => PeripheralUpdate::Sysmon(Err(error)),
                    PeripheralOp::ContentScripts { .. } => {
                        PeripheralUpdate::ContentScripts(Err(error))
                    },
                    PeripheralOp::WslDetect => PeripheralUpdate::Wsl(Err(error)),
                    PeripheralOp::PortScan { .. } => PeripheralUpdate::PortScan(Err(error)),
                    PeripheralOp::MediaSessionUpdate { .. }
                    | PeripheralOp::MediaSessionClear
                    | PeripheralOp::MediaSessionCommands => {
                        PeripheralUpdate::MediaSession(Err(error))
                    },
                    PeripheralOp::DefaultBrowserStatus | PeripheralOp::DefaultBrowserRegister => {
                        PeripheralUpdate::DefaultBrowser(Err(error))
                    },
                    PeripheralOp::CheckUpdate { .. }
                    | PeripheralOp::DownloadUpdate { .. }
                    | PeripheralOp::InstallUpdate { .. }
                    | PeripheralOp::LoadStagedUpdate { .. } => PeripheralUpdate::Update(Err(error)),
                    PeripheralOp::LocalSpecDoc => PeripheralUpdate::LocalSpec(Err(error)),
                    PeripheralOp::LoadPlugins
                    | PeripheralOp::PluginStatus { .. }
                    | PeripheralOp::PluginUninstall { .. } => PeripheralUpdate::Plugins(Err(error)),
                    _ => PeripheralUpdate::Clipboard(Err(error)),
                };
            },
        };
        match op {
            PeripheralOp::LoadAppInfo => {
                let result = get_body(&client, &format!("{base_url}/app/info"))
                    .and_then(|body| parse_app_info(&body));
                PeripheralUpdate::AppInfo(result)
            },
            PeripheralOp::SavePreferences {
                language,
                theme_mode,
                link_open_method,
                agent_link_intercept,
            } => {
                let mut patch = serde_json::Map::new();
                if let Some(language) = language {
                    patch.insert("language".to_string(), Value::String(language.clone()));
                }
                if let Some(theme_mode) = theme_mode {
                    patch.insert("themeMode".to_string(), Value::String(theme_mode.clone()));
                }
                if let Some(link_open_method) = link_open_method {
                    patch.insert(
                        "linkOpenMethod".to_string(),
                        Value::String(link_open_method.clone()),
                    );
                }
                if let Some(intercept) = agent_link_intercept {
                    patch.insert("agentLinkIntercept".to_string(), Value::Bool(*intercept));
                }
                let saved = post_body(
                    &client,
                    &format!("{base_url}/app/preferences"),
                    &Value::Object(patch),
                );
                let result = saved.and_then(|_| {
                    get_body(&client, &format!("{base_url}/app/info"))
                        .and_then(|body| parse_app_info(&body))
                });
                PeripheralUpdate::AppInfo(result)
            },
            PeripheralOp::LoadClipboard => {
                PeripheralUpdate::Clipboard(load_clipboard(&client, base_url))
            },
            PeripheralOp::ClipboardWrite { id } => {
                let result = post_body(
                    &client,
                    &format!("{base_url}/clipboard/write"),
                    &serde_json::json!({ "id": id }),
                );
                match result {
                    Ok(_) => PeripheralUpdate::Clipboard(load_clipboard(&client, base_url)),
                    Err(error) => PeripheralUpdate::Clipboard(Err(error)),
                }
            },
            PeripheralOp::ClipboardRemove { id } => {
                let result = post_body(
                    &client,
                    &format!("{base_url}/clipboard/remove"),
                    &serde_json::json!({ "id": id }),
                );
                match result {
                    Ok(_) => PeripheralUpdate::Clipboard(load_clipboard(&client, base_url)),
                    Err(error) => PeripheralUpdate::Clipboard(Err(error)),
                }
            },
            PeripheralOp::ClipboardClear => {
                let result = post_body(
                    &client,
                    &format!("{base_url}/clipboard/clear"),
                    &serde_json::json!({}),
                );
                match result {
                    Ok(_) => PeripheralUpdate::Clipboard(load_clipboard(&client, base_url)),
                    Err(error) => PeripheralUpdate::Clipboard(Err(error)),
                }
            },
            PeripheralOp::LoadSysmon => {
                let result = get_body(&client, &format!("{base_url}/sysmon/snapshot"))
                    .and_then(|body| parse_sysmon(&body));
                PeripheralUpdate::Sysmon(result)
            },
            PeripheralOp::LoadPlugins => PeripheralUpdate::Plugins(load_plugins(&client, base_url)),
            PeripheralOp::LocalSpecDoc => {
                let result = get_body(&client, &format!("{base_url}/plugin/local-spec"))
                    .and_then(|body| ipc_data(&body))
                    .and_then(|data| {
                        data.get("path")
                            .and_then(|value| value.as_str())
                            .map(str::to_string)
                            .ok_or_else(|| "响应缺少 path".to_string())
                    });
                PeripheralUpdate::LocalSpec(result)
            },
            PeripheralOp::PluginStatus { id, status } => {
                let result = post_body(
                    &client,
                    &format!("{base_url}/plugin/status"),
                    &serde_json::json!({ "id": id, "status": status }),
                );
                match result {
                    Ok(_) => PeripheralUpdate::Plugins(load_plugins(&client, base_url)),
                    Err(error) => PeripheralUpdate::Plugins(Err(error)),
                }
            },
            PeripheralOp::CheckUpdate { data_root, current_version } => PeripheralUpdate::Update(
                Ok(crate::update::check_with_root(data_root, current_version)),
            ),
            PeripheralOp::DownloadUpdate { data_root, current_version } => {
                PeripheralUpdate::Update(crate::update::download_update(data_root, current_version))
            },
            PeripheralOp::InstallUpdate { data_root, current_version, log_dir } => {
                PeripheralUpdate::Update(crate::update::install_update(
                    data_root,
                    current_version,
                    log_dir,
                ))
            },
            PeripheralOp::MediaSessionUpdate { title, status } => {
                let status = match status.as_str() {
                    "playing" => crate::media_session::PlaybackStatus::Playing,
                    "paused" => crate::media_session::PlaybackStatus::Paused,
                    _ => crate::media_session::PlaybackStatus::Stopped,
                };
                let ok = crate::media_session::update(crate::media_session::NowPlaying {
                    title: title.clone(),
                    status,
                    position_ms: Some(0.0),
                    duration_ms: None,
                });
                PeripheralUpdate::MediaSession(if ok {
                    Ok(format!("已更新系统媒体卡片：{}（{}）", title, status.id()))
                } else {
                    Err("系统媒体会话辅助进程不可用（仅 Windows 桌面且随包分发）".to_string())
                })
            },
            PeripheralOp::MediaSessionClear => {
                PeripheralUpdate::MediaSession(if crate::media_session::clear() {
                    Ok("已清除系统媒体卡片".to_string())
                } else {
                    Err("系统媒体会话辅助进程不可用（仅 Windows 桌面且随包分发）".to_string())
                })
            },
            PeripheralOp::MediaSessionCommands => {
                let commands = crate::media_session::take_commands();
                PeripheralUpdate::MediaSession(Ok(if commands.is_empty() {
                    "无媒体按钮回调".to_string()
                } else {
                    format!("媒体按钮回调：{}", commands.join(", "))
                }))
            },
            PeripheralOp::WslDetect => {
                let result = post_body(
                    &client,
                    &format!("{base_url}/env/wsl-detect"),
                    &serde_json::json!({}),
                )
                .and_then(|body| parse_wsl_detect(&body));
                PeripheralUpdate::Wsl(result)
            },
            PeripheralOp::PortScan { ports } => {
                PeripheralUpdate::PortScan(Ok(crate::port_scan::scan_ports(ports)))
            },
            PeripheralOp::LoadStagedUpdate { data_root, current_version } => {
                PeripheralUpdate::Update(Ok(crate::update::staged_check(
                    data_root,
                    current_version,
                )))
            },
            PeripheralOp::DefaultBrowserStatus => {
                PeripheralUpdate::DefaultBrowser(Ok(crate::default_browser::status()))
            },
            PeripheralOp::DefaultBrowserRegister => PeripheralUpdate::DefaultBrowser(
                crate::default_browser::register_and_open_settings(),
            ),
            PeripheralOp::ContentScripts { url, ids } => {
                let result = post_body(
                    &client,
                    &format!("{base_url}/plugin/content-scripts"),
                    &serde_json::json!({ "url": url, "ids": ids }),
                )
                .and_then(|body| parse_content_scripts(&body));
                PeripheralUpdate::ContentScripts(result)
            },
            PeripheralOp::PluginUninstall { id } => {
                let result = post_body(
                    &client,
                    &format!("{base_url}/plugin/uninstall"),
                    &serde_json::json!({ "id": id }),
                );
                match result {
                    Ok(_) => PeripheralUpdate::Plugins(load_plugins(&client, base_url)),
                    Err(error) => PeripheralUpdate::Plugins(Err(error)),
                }
            },
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::run;

#[cfg(target_arch = "wasm32")]
pub fn run(_base_url: &str, op: &PeripheralOp) -> PeripheralUpdate {
    let error = "浏览器模式暂不支持该周边能力，请在桌面端执行".to_string();
    match op {
        PeripheralOp::LoadAppInfo | PeripheralOp::SavePreferences { .. } => {
            PeripheralUpdate::AppInfo(Err(error))
        },
        PeripheralOp::LoadSysmon => PeripheralUpdate::Sysmon(Err(error)),
        PeripheralOp::ContentScripts { .. } => PeripheralUpdate::ContentScripts(Err(error)),
        PeripheralOp::LocalSpecDoc => PeripheralUpdate::LocalSpec(Err(error)),
        PeripheralOp::WslDetect => PeripheralUpdate::Wsl(Err(error)),
        PeripheralOp::PortScan { .. } => PeripheralUpdate::PortScan(Err(error)),
        PeripheralOp::MediaSessionUpdate { .. }
        | PeripheralOp::MediaSessionClear
        | PeripheralOp::MediaSessionCommands => PeripheralUpdate::MediaSession(Err(error)),
        PeripheralOp::DefaultBrowserStatus | PeripheralOp::DefaultBrowserRegister => {
            PeripheralUpdate::DefaultBrowser(Err(error))
        },
        PeripheralOp::CheckUpdate { current_version, .. }
        | PeripheralOp::DownloadUpdate { current_version, .. }
        | PeripheralOp::InstallUpdate { current_version, .. }
        | PeripheralOp::LoadStagedUpdate { current_version, .. } => {
            PeripheralUpdate::Update(Ok(crate::update::UpdateCheckView {
                current_version: current_version.clone(),
                error: Some("浏览器模式暂不支持更新检查，请在桌面端执行".to_string()),
                ..Default::default()
            }))
        },
        PeripheralOp::LoadPlugins
        | PeripheralOp::PluginStatus { .. }
        | PeripheralOp::PluginUninstall { .. } => PeripheralUpdate::Plugins(Err(error)),
        _ => PeripheralUpdate::Clipboard(Err(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wsl_detect_parses_supported_and_distros() {
        let body = r#"{"ok":true,"data":{"supported":true,"distros":[
            {"name":"Ubuntu 24.04","version":2,"isDefault":true,"duplicateCount":1}
        ]}}"#;
        let view = parse_wsl_detect(body).unwrap();
        assert!(view.supported);
        assert_eq!(view.distros.len(), 1);
        assert_eq!(view.distros[0].name, "Ubuntu 24.04");
        assert!(view.distros[0].is_default);
        let unsupported =
            parse_wsl_detect(r#"{"ok":true,"data":{"supported":false,"distros":[]}}"#).unwrap();
        assert!(!unsupported.supported && unsupported.distros.is_empty());
    }

    #[test]
    fn content_scripts_decision_parses() {
        let body = r#"{"ok":true,"data":{"url":"https://a.test/","plugins":[
            {"id":"translate","injected":true,"reason":null,"evals":["(function(){})()"]},
            {"id":"other","injected":false,"reason":"origin_mismatch","evals":[]}
        ]}}"#;
        let parsed = parse_content_scripts(body).expect("parse");
        assert_eq!(parsed.len(), 2);
        assert!(parsed[0].injected);
        assert_eq!(parsed[0].evals.len(), 1);
        assert!(!parsed[1].injected);
        assert_eq!(parsed[1].reason.as_deref(), Some("origin_mismatch"));
    }

    #[test]
    fn app_info_parses_version_and_runtime() {
        let body = r#"{"ok":true,"data":{
            "appName":"Adlo","version":"1.2.3",
            "runtime":{"shell":"browser","webviewVersion":"141.0.0","os":"windows","arch":"x86_64","logDir":"C:/logs"},
            "config":{"language":"en-US","themeMode":"dark","linkOpenMethod":"panel","agentLinkIntercept":false}
        }}"#;
        let info = parse_app_info(body).expect("parse");
        assert_eq!(info.app_name, "Adlo");
        assert_eq!(info.version, "1.2.3");
        assert_eq!(info.shell, "browser");
        assert_eq!(info.webview_version.as_deref(), Some("141.0.0"));
        assert_eq!(info.log_dir, "C:/logs");
        assert_eq!(info.language.as_deref(), Some("en-US"));
        assert_eq!(info.theme_mode.as_deref(), Some("dark"));
        assert_eq!(info.link_open_method.as_deref(), Some("panel"));
        assert_eq!(info.agent_link_intercept, Some(false));
    }

    #[test]
    fn clipboard_list_parses_text_and_image_previews() {
        let body = r#"{"ok":true,"data":[
            {"id":"a","kind":"text","content":"hello\nworld","sourceApp":"notepad","createdAt":10},
            {"id":"b","kind":"image","imageWidth":640,"imageHeight":480,"imageBytes":2048,"createdAt":5},
            {"id":"c","kind":"html","content":null,"createdAt":1}
        ]}"#;
        let items = parse_clipboard_list(body).expect("parse");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].preview, "hello world");
        assert_eq!(items[0].source_app.as_deref(), Some("notepad"));
        assert_eq!(items[1].preview, "图片 640×480 · 2048 B");
        assert_eq!(items[2].preview, "(html)");
        let err = parse_clipboard_list(r#"{"ok":false,"error":{"message":"boom"}}"#).unwrap_err();
        assert_eq!(err, "boom");
    }

    #[test]
    fn sysmon_parses_cpu_memory_processes_and_disks() {
        let body = r#"{"ok":true,"data":{
            "cpuTotal":12.5,"cpuPerCore":[10.0,15.0],
            "memoryUsed":100,"memoryTotal":400,
            "swapUsed":1,"swapTotal":2,"uptimeSecs":3600,
            "disks":[{"mount":"C:\\","total":1000,"available":250}],
            "networks":[{"name":"eth0","rxBps":10,"txBps":20}],
            "processes":[{"pid":42,"name":"adl-server","cpuUsage":3.5,"memory":64}]
        }}"#;
        let view = parse_sysmon(body).expect("parse");
        assert!((view.cpu_total - 12.5).abs() < 0.01);
        assert_eq!(view.memory_total, 400);
        assert_eq!(view.uptime_secs, 3600);
        assert_eq!(view.processes[0].name, "adl-server");
        assert_eq!(view.disks[0].available, 250);
        assert_eq!(view.networks[0].tx_bps, 20);
    }

    #[test]
    fn plugin_list_parses_status_and_builtin_flags() {
        let body = r#"{"ok":true,"data":[
            {"id":"translate","name":"Translate","version":"1.0.0","status":"enabled",
             "consented":true,"builtin":true,"panelEntry":"panel/index.html",
             "origins":["https://example.com"]},
            {"id":"","name":"skip","version":"0","status":"disabled"}
        ]}"#;
        let plugins = parse_plugins(body).expect("parse");
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].id, "translate");
        assert!(plugins[0].builtin && plugins[0].consented);
        assert_eq!(plugins[0].panel_entry.as_deref(), Some("panel/index.html"));
        assert_eq!(plugins[0].origins, vec!["https://example.com".to_string()]);
    }
}
