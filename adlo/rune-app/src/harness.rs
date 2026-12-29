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
pub struct HarnessBundle {
    pub status: Option<HarnessVersionStatus>,
    pub catalog: Option<HarnessCatalog>,
    pub task: Option<HarnessTask>,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HarnessOp {
    Load { id: HarnessId },
    Install { id: HarnessId, version: String, select: bool },
    Update { id: HarnessId },
    Revert { id: HarnessId, version: String },
    Uninstall { id: HarnessId, version: String },
    Reinstall { id: HarnessId },
    CancelTask { id: HarnessId },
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
        let result: Result<(), String> = match op {
            HarnessOp::Load { .. } => Ok(()),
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
        let bundle = load_bundle(&client, base_url, id);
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
    fn harness_ids_map_to_routes_and_labels() {
        assert_eq!(HarnessId::Dsh.segment(), "dsh");
        assert_eq!(HarnessId::Opencode.segment(), "opencode");
        let op =
            HarnessOp::Install { id: HarnessId::Opencode, version: "2.0.0".into(), select: true };
        assert_eq!(op.busy_label(), "安装 OpenCode 2.0.0");
        assert_eq!(op.id(), HarnessId::Opencode);
    }
}
