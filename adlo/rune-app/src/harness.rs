#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
//! Harness (DSH / OpenCode) version management domain (Slice 5): models,
//! parsers and native transport for `/dsh/*` and `/opencode/*` version routes.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HarnessId {
    Dsh,
    Opencode,
}

impl HarnessId {
    pub fn segment(self) -> &'static str {
        match self {
            Self::Dsh => "dsh",
            Self::Opencode => "opencode",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dsh => "DSH",
            Self::Opencode => "OpenCode",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HarnessVersionStatus {
    pub current_selected: Option<String>,
    pub installed: Vec<String>,
    pub latest_available: Option<String>,
    pub has_update: bool,
    pub prerelease_available: Option<String>,
    pub has_prerelease_update: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HarnessCatalog {
    pub stable: Vec<String>,
    pub prerelease: Vec<String>,
    pub latest_stable: Option<String>,
    pub latest_prerelease: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HarnessTask {
    pub kind: String,
    pub version: String,
    pub phase: String,
    pub percent: Option<u32>,
    pub done: u64,
    pub total: u64,
    pub cancellable: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DshRunningView {
    pub url: String,
    pub port: u16,
    pub managed: bool,
    pub version: Option<String>,
    pub source: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DshSourceStatusView {
    pub system_path: Option<String>,
    pub system_version: Option<String>,
    pub running: Option<DshRunningView>,
    pub starting: bool,
    pub version_source_mode: Option<String>,
    pub effective: Option<String>,
    pub host_version: Option<String>,
    pub npm_registry: Option<String>,
    pub dsh_mirror: Option<String>,
    pub source_mode: Option<String>,
    pub proxy_mode: Option<String>,
    pub proxy_endpoint: Option<String>,
    pub proxy_auto_fallback: bool,
    pub isolated_session_db: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DshTestView {
    pub reachable: bool,
    pub latency_ms: Option<u64>,
    pub error_kind: Option<String>,
    pub http_status: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HarnessBundle {
    pub status: Option<HarnessVersionStatus>,
    pub catalog: Option<HarnessCatalog>,
    pub task: Option<HarnessTask>,
    pub source: Option<DshSourceStatusView>,
    pub source_errors: Vec<String>,
    pub test_result: Option<DshTestView>,
    pub test_error: Option<String>,
    pub action_note: Option<String>,
    /// Authenticated launch URL returned by `/dsh/open` or `/dsh/restart`
    /// (for example `http://127.0.0.1:3080/?token=...`).
    pub opened_url: Option<String>,
    /// Port occupants returned by `/dsh/open` when the port is busy.
    pub port_conflict: Option<DshPortConflict>,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DshPortProcess {
    pub pid: u32,
    pub name: String,
    pub is_dsh: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DshPortConflict {
    pub port: u32,
    pub processes: Vec<DshPortProcess>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HarnessOp {
    Load {
        id: HarnessId,
    },
    Install {
        id: HarnessId,
        version: String,
        select: bool,
    },
    Update {
        id: HarnessId,
    },
    Revert {
        id: HarnessId,
        version: String,
    },
    Uninstall {
        id: HarnessId,
        version: String,
    },
    Reinstall {
        id: HarnessId,
    },
    CancelTask {
        id: HarnessId,
    },
    SaveDshSource {
        version_source: Option<String>,
        source_mode: Option<String>,
        dsh_mirror: Option<String>,
    },
    TestDshSource {
        url: String,
    },
    SaveOpencodeSource {
        mode: String,
    },
    SetIsolatedSessionDb {
        enabled: bool,
    },
    OpenDsh {
        force: bool,
    },
    RestartDsh,
}

impl HarnessOp {
    pub fn id(&self) -> HarnessId {
        match self {
            Self::Load { id }
            | Self::Install { id, .. }
            | Self::Update { id }
            | Self::Revert { id, .. }
            | Self::Uninstall { id, .. }
            | Self::Reinstall { id }
            | Self::CancelTask { id } => *id,
            Self::SaveDshSource { .. }
            | Self::TestDshSource { .. }
            | Self::OpenDsh { .. }
            | Self::RestartDsh => HarnessId::Dsh,
            Self::SaveOpencodeSource { .. } | Self::SetIsolatedSessionDb { .. } => {
                HarnessId::Opencode
            },
        }
    }

    pub fn busy_label(&self) -> String {
        let label = self.id().label();
        match self {
            Self::Load { .. } => format!("读取 {label} 版本"),
            Self::Install { version, .. } => format!("安装 {label} {version}"),
            Self::Update { .. } => format!("更新 {label}"),
            Self::Revert { version, .. } => format!("回退 {label} {version}"),
            Self::Uninstall { version, .. } => format!("卸载 {label} {version}"),
            Self::Reinstall { .. } => format!("重装 {label}"),
            Self::CancelTask { .. } => format!("取消 {label} 版本任务"),
            Self::SaveDshSource { .. } => "保存 DSH 下载源配置".to_string(),
            Self::TestDshSource { .. } => "测试 DSH 下载源".to_string(),
            Self::SaveOpencodeSource { .. } => "保存 OpenCode 版本来源".to_string(),
            Self::SetIsolatedSessionDb { .. } => "设置 OpenCode 会话库隔离".to_string(),
            Self::OpenDsh { .. } => "启动 DSH".to_string(),
            Self::RestartDsh => "重启 DSH".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HarnessUpdate {
    pub id: HarnessId,
    pub bundle: HarnessBundle,
    pub error: Option<String>,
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

fn opt_str(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(|v| v.as_str()).map(str::to_string)
}

pub fn parse_version_status(body: &str) -> Result<HarnessVersionStatus, String> {
    let data = ipc_data(body)?;
    Ok(HarnessVersionStatus {
        current_selected: opt_str(&data, "currentSelected"),
        installed: data
            .get("installed")
            .and_then(|v| v.as_array())
            .map(|list| list.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default(),
        latest_available: opt_str(&data, "latestAvailable"),
        has_update: data.get("hasUpdate").and_then(|v| v.as_bool()).unwrap_or(false),
        prerelease_available: opt_str(&data, "prereleaseAvailable"),
        has_prerelease_update: data
            .get("hasPrereleaseUpdate")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    })
}

fn version_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|item| item.get("version").and_then(|v| v.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_catalog(body: &str) -> Result<HarnessCatalog, String> {
    let data = ipc_data(body)?;
    Ok(HarnessCatalog {
        stable: version_list(data.get("stable")),
        prerelease: version_list(data.get("prerelease")),
        latest_stable: opt_str(&data, "latestStable"),
        latest_prerelease: opt_str(&data, "latestPrerelease"),
    })
}

pub fn parse_task(body: &str) -> Result<Option<HarnessTask>, String> {
    let data = ipc_data(body)?;
    let Some(task) = data.get("task").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    Ok(Some(HarnessTask {
        kind: opt_str(task, "kind").unwrap_or_default(),
        version: opt_str(task, "version").unwrap_or_default(),
        phase: opt_str(task, "phase").unwrap_or_default(),
        percent: task.get("percent").and_then(|v| v.as_u64()).map(|v| v as u32),
        done: task.get("done").and_then(|v| v.as_u64()).unwrap_or(0),
        total: task.get("total").and_then(|v| v.as_u64()).unwrap_or(0),
        cancellable: task.get("cancellable").and_then(|v| v.as_bool()).unwrap_or(false),
    }))
}

pub fn parse_running(value: &Value) -> Option<DshRunningView> {
    let running = value.get("running").filter(|v| !v.is_null())?;
    Some(DshRunningView {
        url: opt_str(running, "url").unwrap_or_default(),
        port: running.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u16,
        managed: running.get("managed").and_then(|v| v.as_bool()).unwrap_or(false),
        version: opt_str(running, "version"),
        source: opt_str(running, "source"),
    })
}

fn parse_source_common(data: &Value) -> DshSourceStatusView {
    let system = data.get("system").filter(|v| !v.is_null());
    let version_source = data.get("versionSource").cloned().unwrap_or(Value::Null);
    let config = data.get("config").cloned().unwrap_or(Value::Null);
    let proxy = config.get("proxy").cloned().unwrap_or(Value::Null);
    let proxy_effective = data.get("proxyEffective").cloned().unwrap_or(Value::Null);
    DshSourceStatusView {
        system_path: system.and_then(|s| opt_str(s, "path")),
        system_version: system.and_then(|s| opt_str(s, "version")),
        running: parse_running(data),
        starting: data.get("starting").and_then(|v| v.as_bool()).unwrap_or(false),
        version_source_mode: opt_str(&version_source, "mode")
            .or_else(|| opt_str(&config, "version_source")),
        effective: opt_str(&version_source, "effective"),
        host_version: opt_str(&version_source, "hostVersion"),
        npm_registry: opt_str(&config, "npm_registry"),
        dsh_mirror: opt_str(&config, "dsh_mirror"),
        source_mode: opt_str(&config, "source_mode"),
        proxy_mode: opt_str(&proxy, "mode"),
        proxy_endpoint: opt_str(&proxy_effective, "endpoint"),
        proxy_auto_fallback: proxy_effective
            .get("autoFallback")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        isolated_session_db: config.get("opencode_isolated_session_db").and_then(|v| v.as_bool()),
    }
}

pub fn parse_dsh_source_status(body: &str) -> Result<DshSourceStatusView, String> {
    let data = ipc_data(body)?;
    Ok(parse_source_common(&data))
}

pub fn parse_opencode_source_status(body: &str) -> Result<DshSourceStatusView, String> {
    let data = ipc_data(body)?;
    let mut view = parse_source_common(&data);
    view.isolated_session_db = data.get("isolatedSessionDb").and_then(|v| v.as_bool());
    Ok(view)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DshOpenResult {
    pub note: String,
    pub url: Option<String>,
    pub conflict: Option<DshPortConflict>,
}

pub fn parse_dsh_open_result(body: &str) -> Result<DshOpenResult, String> {
    let data = ipc_data(body)?;
    let status = data.get("status").and_then(|v| v.as_str()).unwrap_or("");
    if status == "opened" {
        let url = opt_str(&data, "url").filter(|value| !value.is_empty());
        let note = match &url {
            Some(url) => format!("DSH 已启动：{url}"),
            None => "DSH 已启动".to_string(),
        };
        return Ok(DshOpenResult { note, url, conflict: None });
    }
    let mut processes = Vec::new();
    if let Some(list) = data.pointer("/occupant/processes").and_then(|v| v.as_array()) {
        for process in list {
            let pid = process.get("pid").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let name = process.get("name").and_then(|v| v.as_str()).unwrap_or("?").to_string();
            let is_dsh = process.get("isDsh").and_then(|v| v.as_bool()).unwrap_or(false);
            processes.push(DshPortProcess { pid, name, is_dsh });
        }
    }
    let port = data.pointer("/occupant/port").and_then(|v| v.as_u64()).unwrap_or(3080) as u32;
    let note = if processes.is_empty() {
        format!("DSH 端口 {port} 被占用")
    } else {
        let names: Vec<String> =
            processes.iter().map(|p| format!("{}(pid {})", p.name, p.pid)).collect();
        format!("DSH 端口 {port} 被占用：{}", names.join(", "))
    };
    let conflict =
        if processes.is_empty() { None } else { Some(DshPortConflict { port, processes }) };
    Ok(DshOpenResult { note, url: None, conflict })
}

#[cfg(test)]
pub fn parse_dsh_open(body: &str) -> Result<String, String> {
    parse_dsh_open_result(body).map(|result| result.note)
}

pub fn parse_dsh_restart_result(body: &str) -> Result<DshOpenResult, String> {
    let data = ipc_data(body)?;
    let restarted = data.get("restarted").and_then(|v| v.as_bool()).unwrap_or(false);
    if restarted {
        let url = opt_str(&data, "url").filter(|value| !value.is_empty());
        let note = match &url {
            Some(url) => format!("DSH 已重启：{url}"),
            None => "DSH 已重启".to_string(),
        };
        return Ok(DshOpenResult { note, url, conflict: None });
    }
    Ok(DshOpenResult {
        note: "DSH 未运行或无可用来源".to_string(), url: None, conflict: None
    })
}

#[cfg(test)]
pub fn parse_dsh_restart(body: &str) -> Result<String, String> {
    parse_dsh_restart_result(body).map(|result| result.note)
}

pub fn parse_dsh_test(body: &str) -> Result<DshTestView, String> {
    let data = ipc_data(body)?;
    Ok(DshTestView {
        reachable: data.get("reachable").and_then(|v| v.as_bool()).unwrap_or(false),
        latency_ms: data.get("latency_ms").and_then(|v| v.as_u64()),
        error_kind: opt_str(&data, "error_kind"),
        http_status: data.get("http_status").and_then(|v| v.as_u64()),
    })
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::time::Duration;

    use super::*;

    fn client() -> Result<reqwest::blocking::Client, String> {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("http client: {e}"))
    }

    fn post(
        client: &reqwest::blocking::Client,
        base_url: &str,
        path: &str,
        body: &Value,
    ) -> Result<String, String> {
        let url = format!("{base_url}{path}");
        let response = client
            .post(&url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .map_err(|e| format!("请求 {path}: {e}"))?;
        let status = response.status();
        let text = response.text().map_err(|e| format!("读取 {path}: {e}"))?;
        if !status.is_success() {
            return Err(format!("{path} -> HTTP {}", status.as_u16()));
        }
        Ok(text)
    }

    fn load_bundle(
        client: &reqwest::blocking::Client,
        base_url: &str,
        id: HarnessId,
    ) -> HarnessBundle {
        let seg = id.segment();
        let mut bundle = HarnessBundle::default();
        let status_body =
            post(client, base_url, &format!("/{seg}/get-version-status"), &serde_json::json!({}));
        match status_body.and_then(|body| parse_version_status(&body)) {
            Ok(status) => bundle.status = Some(status),
            Err(error) => bundle.errors.push(format!("版本状态：{error}")),
        }
        match post(client, base_url, &format!("/{seg}/version-catalog"), &serde_json::json!({}))
            .and_then(|body| parse_catalog(&body))
        {
            Ok(catalog) => bundle.catalog = Some(catalog),
            Err(error) => bundle.errors.push(format!("版本目录：{error}")),
        }
        match post(client, base_url, &format!("/{seg}/version-task"), &serde_json::json!({}))
            .and_then(|body| parse_task(&body))
        {
            Ok(task) => bundle.task = task,
            Err(error) => bundle.errors.push(format!("版本任务：{error}")),
        }
        let source_result =
            post(client, base_url, &format!("/{seg}/source-status"), &serde_json::json!({}))
                .and_then(|body| match id {
                    HarnessId::Dsh => parse_dsh_source_status(&body),
                    HarnessId::Opencode => parse_opencode_source_status(&body),
                });
        match source_result {
            Ok(source) => bundle.source = Some(source),
            Err(error) => bundle.source_errors.push(format!("来源状态：{error}")),
        }
        bundle
    }

    pub fn run(base_url: &str, op: &HarnessOp) -> HarnessUpdate {
        let id = op.id();
        let client = match client() {
            Ok(client) => client,
            Err(error) => {
                return HarnessUpdate { id, bundle: HarnessBundle::default(), error: Some(error) };
            },
        };
        let seg = id.segment();
        let mut test_result: Option<DshTestView> = None;
        let mut test_error: Option<String> = None;
        let mut action_note: Option<String> = None;
        let mut opened_url: Option<String> = None;
        let mut port_conflict: Option<DshPortConflict> = None;
        let result: Result<(), String> = match op {
            HarnessOp::Load { .. } => Ok(()),
            HarnessOp::OpenDsh { force } => {
                post(&client, base_url, "/dsh/open", &serde_json::json!({ "force": force }))
                    .and_then(|body| parse_dsh_open_result(&body))
                    .map(|open| {
                        action_note = Some(open.note);
                        opened_url = open.url;
                        port_conflict = open.conflict;
                    })
            },
            HarnessOp::RestartDsh => {
                post(&client, base_url, "/dsh/restart", &serde_json::json!({}))
                    .and_then(|body| parse_dsh_restart_result(&body))
                    .map(|open| {
                        action_note = Some(open.note);
                        opened_url = open.url;
                    })
            },
            HarnessOp::SaveDshSource { version_source, source_mode, dsh_mirror } => {
                let mut patch = serde_json::Map::new();
                if let Some(value) = version_source {
                    patch.insert("version_source".to_string(), Value::String(value.clone()));
                }
                if let Some(value) = source_mode {
                    patch.insert("source_mode".to_string(), Value::String(value.clone()));
                }
                if let Some(value) = dsh_mirror {
                    if value.trim().is_empty() {
                        patch.insert("dsh_mirror".to_string(), Value::Null);
                    } else {
                        patch.insert("dsh_mirror".to_string(), Value::String(value.clone()));
                    }
                }
                post(&client, base_url, "/dsh/source-config", &Value::Object(patch)).map(|_| ())
            },
            HarnessOp::TestDshSource { url } => {
                match post(
                    &client,
                    base_url,
                    "/dsh/test-source",
                    &serde_json::json!({ "url": url }),
                )
                .and_then(|body| parse_dsh_test(&body))
                {
                    Ok(view) => {
                        test_result = Some(view);
                        Ok(())
                    },
                    Err(error) => {
                        test_error = Some(error.clone());
                        Err(error)
                    },
                }
            },
            HarnessOp::SaveOpencodeSource { mode } => post(
                &client,
                base_url,
                "/opencode/version-source",
                &serde_json::json!({ "mode": mode }),
            )
            .map(|_| ()),
            HarnessOp::SetIsolatedSessionDb { enabled } => post(
                &client,
                base_url,
                "/opencode/isolated-session-db",
                &serde_json::json!({ "enabled": enabled }),
            )
            .map(|_| ()),
            HarnessOp::Install { version, select, .. } => post(
                &client,
                base_url,
                &format!("/{seg}/install-version"),
                &serde_json::json!({ "version": version, "select": select }),
            )
            .map(|_| ()),
            HarnessOp::Update { .. } => {
                post(&client, base_url, &format!("/{seg}/update"), &serde_json::json!({}))
                    .map(|_| ())
            },
            HarnessOp::Revert { version, .. } => post(
                &client,
                base_url,
                &format!("/{seg}/revert"),
                &serde_json::json!({ "version": version }),
            )
            .map(|_| ()),
            HarnessOp::Uninstall { version, .. } => post(
                &client,
                base_url,
                &format!("/{seg}/uninstall"),
                &serde_json::json!({ "version": version }),
            )
            .map(|_| ()),
            HarnessOp::Reinstall { .. } => {
                post(&client, base_url, &format!("/{seg}/reinstall"), &serde_json::json!({}))
                    .map(|_| ())
            },
            HarnessOp::CancelTask { .. } => post(
                &client,
                base_url,
                &format!("/{seg}/cancel-version-task"),
                &serde_json::json!({}),
            )
            .map(|_| ()),
        };
        let error = result.err();
        let mut bundle = load_bundle(&client, base_url, id);
        bundle.test_result = test_result;
        bundle.test_error = test_error;
        bundle.action_note = action_note;
        bundle.opened_url = opened_url;
        bundle.port_conflict = port_conflict;
        HarnessUpdate { id, bundle, error }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::run;

#[cfg(target_arch = "wasm32")]
pub fn run(_base_url: &str, op: &HarnessOp) -> HarnessUpdate {
    HarnessUpdate {
        id: op.id(),
        bundle: HarnessBundle::default(),
        error: Some("浏览器模式暂不支持 Harness 版本管理，请在桌面端执行".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_status_and_catalog_parse() {
        let status = r#"{"ok":true,"data":{
            "currentSelected":"1.0.0","installed":["1.0.0"],
            "latestAvailable":"1.1.0","hasUpdate":true,
            "prereleaseAvailable":"1.2.0-beta.1","hasPrereleaseUpdate":true,"prereleaseUnknown":false
        }}"#;
        let parsed = parse_version_status(status).unwrap();
        assert_eq!(parsed.current_selected.as_deref(), Some("1.0.0"));
        assert_eq!(parsed.installed, vec!["1.0.0".to_string()]);
        assert_eq!(parsed.latest_available.as_deref(), Some("1.1.0"));
        assert!(parsed.has_update && parsed.has_prerelease_update);
        assert_eq!(parsed.prerelease_available.as_deref(), Some("1.2.0-beta.1"));
        let catalog = r#"{"ok":true,"data":{
            "stable":[{"version":"1.1.0","publishedAt":"2026-12-01"},{"version":"1.0.0","publishedAt":null}],
            "prerelease":[{"version":"1.2.0-beta.1","publishedAt":null}],
            "latestStable":"1.1.0","latestPrerelease":"1.2.0-beta.1"
        }}"#;
        let parsed = parse_catalog(catalog).unwrap();
        assert_eq!(parsed.stable, vec!["1.1.0".to_string(), "1.0.0".to_string()]);
        assert_eq!(parsed.latest_prerelease.as_deref(), Some("1.2.0-beta.1"));
    }

    #[test]
    fn version_task_parses_active_and_idle() {
        let task = r#"{"ok":true,"data":{"task":{
            "kind":"dsh-install","version":"1.1.0","phase":"installing",
            "percent":40,"done":4,"total":10,"cancellable":true
        }}}"#;
        let parsed = parse_task(task).unwrap().expect("task");
        assert_eq!(parsed.kind, "dsh-install");
        assert_eq!(parsed.percent, Some(40));
        assert!(parsed.cancellable);
        assert_eq!(parse_task(r#"{"ok":true,"data":{"task":null}}"#).unwrap(), None);
        assert!(parse_task(r#"{"ok":false,"error":{"message":"boom"}}"#).is_err());
    }

    #[test]
    fn dsh_open_and_restart_responses_parse() {
        let opened =
            r#"{"ok":true,"data":{"status":"opened","url":"http://127.0.0.1:3080/?token=abc"}}"#;
        assert!(parse_dsh_open(opened).unwrap().contains("http://127.0.0.1:3080/?token=abc"));
        let open_result = parse_dsh_open_result(opened).unwrap();
        assert_eq!(open_result.url.as_deref(), Some("http://127.0.0.1:3080/?token=abc"));
        let occupied = r#"{"ok":true,"data":{"status":"port_occupied","url":null,"occupant":{"port":3080,"processes":[{"pid":42,"name":"node.exe","cmdline":"node dsh","isDsh":true}]}}}"#;
        let note = parse_dsh_open(occupied).unwrap();
        assert!(note.contains("3080") && note.contains("node.exe") && note.contains("42"));
        let occupied_result = parse_dsh_open_result(occupied).unwrap();
        assert_eq!(occupied_result.url, None);
        let conflict = occupied_result.conflict.expect("port conflict");
        assert_eq!(conflict.port, 3080);
        assert_eq!(conflict.processes.len(), 1);
        assert_eq!(conflict.processes[0].pid, 42);
        assert_eq!(conflict.processes[0].name, "node.exe");
        assert!(conflict.processes[0].is_dsh);
        let unidentified = r#"{"ok":true,"data":{"status":"port_occupied","url":null,"occupant":{"port":3080,"processes":[]}}}"#;
        assert_eq!(parse_dsh_open_result(unidentified).unwrap().conflict, None);
        let restarted = r#"{"ok":true,"data":{"restarted":true,"url":"http://127.0.0.1:3080/"}}"#;
        assert!(parse_dsh_restart(restarted).unwrap().contains("已重启"));
        assert_eq!(
            parse_dsh_restart_result(restarted).unwrap().url.as_deref(),
            Some("http://127.0.0.1:3080/")
        );
        let not_running = r#"{"ok":true,"data":{"restarted":false,"url":null}}"#;
        assert!(parse_dsh_restart(not_running).unwrap().contains("无可用来源"));
    }

    #[test]
    fn source_status_running_and_test_parse() {
        let dsh = r#"{"ok":true,"data":{
            "system":{"path":"/bin/dsh","version":"0.2.1"},
            "running":{"url":"http://127.0.0.1:3080","port":3080,"managed":true,"version":"1.0.0","source":"host"},
            "starting":false,
            "versionSource":{"mode":"auto","effective":"host","hostVersion":"1.0.0"},
            "config":{"npm_registry":"https://registry.npmjs.org","dsh_mirror":"https://mirror.test",
                      "source_mode":"auto","version_source":"auto","proxy":{"mode":"auto","http_proxy":null}},
            "proxyEffective":{"endpoint":null,"autoFallback":true}
        }}"#;
        let view = parse_dsh_source_status(dsh).unwrap();
        assert_eq!(view.system_path.as_deref(), Some("/bin/dsh"));
        assert_eq!(view.running.as_ref().map(|r| r.port), Some(3080));
        assert!(view.running.as_ref().is_some_and(|r| r.managed));
        assert_eq!(view.dsh_mirror.as_deref(), Some("https://mirror.test"));
        assert!(view.proxy_auto_fallback);
        let opencode = r#"{"ok":true,"data":{
            "system":null,
            "versionSource":{"mode":"system","effective":"system","hostVersion":null},
            "config":{"version_source":"system","source_mode":"auto","npm_registry":"https://r"},
            "isolatedSessionDb":true
        }}"#;
        let view = parse_opencode_source_status(opencode).unwrap();
        assert_eq!(view.version_source_mode.as_deref(), Some("system"));
        assert_eq!(view.isolated_session_db, Some(true));
        assert!(view.running.is_none());
        let test = r#"{"ok":true,"data":{"reachable":false,"latency_ms":null,"error":"x","error_kind":"network","http_status":null}}"#;
        let parsed = parse_dsh_test(test).unwrap();
        assert!(!parsed.reachable);
        assert_eq!(parsed.error_kind.as_deref(), Some("network"));
    }

    #[test]
    fn harness_ids_map_to_routes_and_labels() {
        assert_eq!(HarnessId::Dsh.segment(), "dsh");
        assert_eq!(HarnessId::Opencode.segment(), "opencode");
        let op =
            HarnessOp::Install { id: HarnessId::Opencode, version: "2.0.0".into(), select: true };
        assert_eq!(op.busy_label(), "安装 OpenCode 2.0.0");
        assert_eq!(op.id(), HarnessId::Opencode);
    }
}
