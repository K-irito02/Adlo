//! Pure environment model/parsers for the Rune shell (shared desktop/web).

use crate::workspace::WorkspaceView;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DepSummary {
    pub effective: String,
    pub baseline_version: String,
    pub installed_version: Option<String>,
    pub meets_baseline: bool,
    pub mode: String,
    pub path: Option<String>,
}

impl DepSummary {
    pub fn display_line(&self) -> String {
        let installed = self.installed_version.as_deref().unwrap_or("—");
        format!(
            "{} · {} · 安装 {} / 基线 {} · 达标 {}",
            self.effective, self.mode, installed, self.baseline_version, self.meets_baseline
        )
    }

    pub fn is_host_ready(&self) -> bool {
        self.effective == "host" && self.meets_baseline
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskSummary {
    pub kind: String,
    pub phase: String,
    pub percent: Option<u32>,
    pub error: Option<String>,
}

impl TaskSummary {
    pub fn is_running(&self) -> bool {
        self.error.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    pub health_port: Option<u64>,
    pub node: DepSummary,
    pub git: DepSummary,
    pub bash: DepSummary,
    pub cef: DepSummary,
    pub webview2: DepSummary,
    pub adlserver: DepSummary,
    pub task: Option<TaskSummary>,
    pub dsh_ready: bool,
    pub dsh_note: String,
    pub opencode_ready: bool,
    pub opencode_note: String,
    pub workspace: WorkspaceView,
    pub data_dir: String,
}

impl Snapshot {
    pub fn dep(&self, dep: &str) -> &DepSummary {
        match dep {
            "node" => &self.node,
            "git" => &self.git,
            "bash" => &self.bash,
            "cef" => &self.cef,
            "webview2" => &self.webview2,
            "adlserver" => &self.adlserver,
            _ => &self.adlserver,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizardItemId {
    Node,
    Git,
    Bash,
    Cef,
    Dsh,
    Opencode,
}

impl WizardItemId {
    pub fn key(self) -> &'static str {
        match self {
            WizardItemId::Node => "node",
            WizardItemId::Git => "git",
            WizardItemId::Bash => "bash",
            WizardItemId::Cef => "cef",
            WizardItemId::Dsh => "dsh",
            WizardItemId::Opencode => "opencode",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WizardItemId::Node => "Node.js",
            WizardItemId::Git => "Git",
            WizardItemId::Bash => "Bash",
            WizardItemId::Cef => "CEF 浏览器引擎",
            WizardItemId::Dsh => "dsh",
            WizardItemId::Opencode => "OpenCode",
        }
    }
}

pub const WIZARD_ORDER: [WizardItemId; 6] = [
    WizardItemId::Node,
    WizardItemId::Git,
    WizardItemId::Bash,
    WizardItemId::Cef,
    WizardItemId::Dsh,
    WizardItemId::Opencode,
];

/// Whether a first-run item is ready from the current environment snapshot.
/// Current first-run rules: Node/Git/Bash/CEF require host-managed installs;
/// dsh/OpenCode accept system or hosted installs detected via source-status.
pub fn wizard_item_ready(snapshot: &Snapshot, id: WizardItemId) -> bool {
    match id {
        WizardItemId::Node => snapshot.node.is_host_ready(),
        WizardItemId::Git => snapshot.git.is_host_ready(),
        WizardItemId::Bash => snapshot.bash.effective == "host",
        WizardItemId::Cef => snapshot.cef.is_host_ready(),
        WizardItemId::Dsh => snapshot.dsh_ready,
        WizardItemId::Opencode => snapshot.opencode_ready,
    }
}

/// Items that need a host-managed install action in the wizard.
pub fn wizard_actionable(id: WizardItemId) -> bool {
    matches!(id, WizardItemId::Node | WizardItemId::Git | WizardItemId::Cef)
}

pub fn wizard_item_note(snapshot: &Snapshot, id: WizardItemId) -> String {
    if wizard_item_ready(snapshot, id) {
        return match id {
            WizardItemId::Bash => "随宿主 Git 提供".to_string(),
            WizardItemId::Dsh if !snapshot.dsh_note.is_empty() => {
                format!("已就绪（{}）", snapshot.dsh_note)
            },
            WizardItemId::Opencode if !snapshot.opencode_note.is_empty() => {
                format!("已就绪（{}）", snapshot.opencode_note)
            },
            _ => "宿主托管".to_string(),
        };
    }
    match id {
        WizardItemId::Node => "需要安装宿主托管 Node".to_string(),
        WizardItemId::Git => "需要安装宿主托管 Git".to_string(),
        WizardItemId::Bash => "等待宿主 Git 就绪后验证".to_string(),
        WizardItemId::Cef => "需要安装宿主托管 CEF 引擎".to_string(),
        WizardItemId::Dsh => "未检测到 dsh（完整安装流程待后续切片）".to_string(),
        WizardItemId::Opencode => "未检测到 OpenCode（完整安装流程待后续切片）".to_string(),
    }
}

pub fn dep_summary(value: &serde_json::Value) -> DepSummary {
    DepSummary {
        effective: value.get("effective").and_then(|v| v.as_str()).unwrap_or("none").to_string(),
        baseline_version: value
            .get("baselineVersion")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        installed_version: value
            .get("installedVersion")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        meets_baseline: value.get("meetsBaseline").and_then(|v| v.as_bool()).unwrap_or(false),
        mode: value.get("mode").and_then(|v| v.as_str()).unwrap_or("auto").to_string(),
        path: value.get("path").and_then(|v| v.as_str()).map(str::to_string),
    }
}

fn task_summary(value: Option<&serde_json::Value>) -> Option<TaskSummary> {
    let value = value?.as_object()?;
    Some(TaskSummary {
        kind: value.get("kind").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        phase: value.get("phase").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        percent: value.get("percent").and_then(|v| v.as_u64()).map(|p| p as u32),
        error: value
            .get("error")
            .and_then(|v| v.as_str())
            .filter(|e| !e.is_empty())
            .map(str::to_string),
    })
}

pub fn parse_health(body: &str) -> Result<Option<u64>, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("health JSON: {e}"))?;
    if value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        return Err("health responded not-ok".to_string());
    }
    Ok(value.get("port").and_then(|v| v.as_u64()))
}

pub fn parse_env_status(body: &str) -> Result<Snapshot, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("env status JSON: {e}"))?;
    if value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        let code = value.pointer("/error/code").and_then(|v| v.as_str()).unwrap_or("ERROR");
        let message =
            value.pointer("/error/message").and_then(|v| v.as_str()).unwrap_or("env status failed");
        return Err(format!("{code}: {message}"));
    }
    let data = value.get("data").ok_or_else(|| "env status missing data".to_string())?;
    Ok(Snapshot {
        health_port: None,
        node: dep_summary(data.get("node").unwrap_or(&serde_json::Value::Null)),
        git: dep_summary(data.get("git").unwrap_or(&serde_json::Value::Null)),
        bash: dep_summary(data.get("bash").unwrap_or(&serde_json::Value::Null)),
        cef: dep_summary(data.get("cef").unwrap_or(&serde_json::Value::Null)),
        webview2: dep_summary(data.get("webview2").unwrap_or(&serde_json::Value::Null)),
        adlserver: dep_summary(data.get("adlserver").unwrap_or(&serde_json::Value::Null)),
        task: task_summary(data.get("task")),
        dsh_ready: false,
        dsh_note: String::new(),
        opencode_ready: false,
        opencode_note: String::new(),
        workspace: WorkspaceView::default(),
        data_dir: data.get("dataDir").and_then(|v| v.as_str()).unwrap_or("").to_string(),
    })
}

/// Parse `/dsh/source-status` or `/opencode/source-status`: installed when
/// either the system binary exists or a hosted version is selected.
pub fn parse_source_status(body: &str) -> Result<(bool, String), String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("source status JSON: {e}"))?;
    if value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        let message = value
            .pointer("/error/message")
            .and_then(|v| v.as_str())
            .unwrap_or("source status failed");
        return Err(message.to_string());
    }
    let data = value.get("data").ok_or_else(|| "source status missing data".to_string())?;
    if data.get("system").is_some_and(|v| v.is_object()) {
        let version =
            data.pointer("/system/version").and_then(|v| v.as_str()).unwrap_or("").to_string();
        return Ok((
            true,
            format!(
                "系统{}",
                if version.is_empty() { String::new() } else { format!(" {version}") }
            ),
        ));
    }
    let host = data.pointer("/versionSource/hostVersion").and_then(|v| v.as_str());
    if let Some(version) = host.filter(|v| !v.is_empty()) {
        return Ok((true, format!("宿主 {version}")));
    }
    Ok((false, String::new()))
}

pub fn combine_probe(
    health_body: &str,
    env_body: &str,
    dsh_body: &str,
    opencode_body: &str,
) -> Result<Snapshot, String> {
    let port = parse_health(health_body)?;
    let mut snapshot = parse_env_status(env_body)?;
    snapshot.health_port = port;
    if let Ok((ready, note)) = parse_source_status(dsh_body) {
        snapshot.dsh_ready = ready;
        snapshot.dsh_note = note;
    }
    if let Ok((ready, note)) = parse_source_status(opencode_body) {
        snapshot.opencode_ready = ready;
        snapshot.opencode_note = note;
    }
    Ok(snapshot)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn combine_recheck(
    health_body: &str,
    env_body: &str,
    previous: &Snapshot,
) -> Result<Snapshot, String> {
    let port = parse_health(health_body)?;
    let mut snapshot = parse_env_status(env_body)?;
    snapshot.health_port = port;
    snapshot.dsh_ready = previous.dsh_ready;
    snapshot.dsh_note = previous.dsh_note.clone();
    snapshot.opencode_ready = previous.opencode_ready;
    snapshot.opencode_note = previous.opencode_note.clone();
    snapshot.workspace = previous.workspace.clone();
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_body() -> &'static str {
        r#"{
            "ok": true,
            "data": {
                "cef": {
                    "mode": "host",
                    "effective": "host",
                    "baselineVersion": "158.0.7.77",
                    "installedVersion": "158.0.7.77",
                    "meetsBaseline": true,
                    "path": "/root/env-hosted/cef/158.0.7.77/Adlo Browser Engine/adlo-browser-engine.exe"
                },
                "node": {
                    "mode": "auto",
                    "effective": "system",
                    "baselineVersion": "24.22.1",
                    "installedVersion": "24.15.0",
                    "meetsBaseline": false
                },
                "git": {
                    "mode": "auto",
                    "effective": "system",
                    "baselineVersion": "2.56.0",
                    "meetsBaseline": false
                },
                "bash": {
                    "mode": "auto",
                    "effective": "system",
                    "baselineVersion": "",
                    "meetsBaseline": true
                },
                "webview2": {
                    "mode": "auto",
                    "effective": "system",
                    "baselineVersion": "140.0.0.0",
                    "installedVersion": "159.0.4402.78",
                    "meetsBaseline": true
                },
                "adlserver": {
                    "mode": "auto",
                    "effective": "system",
                    "baselineVersion": "",
                    "meetsBaseline": true
                },
                "task": {
                    "kind": "env-git-install",
                    "version": "2.56.0",
                    "phase": "installing",
                    "percent": 42,
                    "done": 42,
                    "total": 100,
                    "cancellable": false
                },
                "dataDir": "/data",
                "dshReady": false
            }
        }"#
    }

    #[test]
    fn parse_env_status_reads_all_six_deps_and_task() {
        let snapshot = parse_env_status(env_body()).unwrap();
        assert_eq!(snapshot.cef.effective, "host");
        assert!(snapshot.cef.meets_baseline);
        assert_eq!(
            snapshot.cef.path.as_deref(),
            Some("/root/env-hosted/cef/158.0.7.77/Adlo Browser Engine/adlo-browser-engine.exe")
        );
        assert_eq!(snapshot.node.effective, "system");
        assert!(!snapshot.node.meets_baseline);
        assert!(snapshot.webview2.meets_baseline);
        assert!(snapshot.adlserver.meets_baseline);
        let task = snapshot.task.unwrap();
        assert_eq!(task.kind, "env-git-install");
        assert_eq!(task.percent, Some(42));
        assert!(task.is_running());
        assert_eq!(snapshot.data_dir, "/data");
    }

    #[test]
    fn parse_env_status_rejects_error_envelope() {
        let body = r#"{"ok":false,"error":{"code":"INVALID_INPUT","message":"bad"}}"#;
        let error = parse_env_status(body).unwrap_err();
        assert!(error.contains("INVALID_INPUT"));
    }

    #[test]
    fn parse_health_requires_ok_and_reads_port() {
        assert_eq!(parse_health(r#"{"ok":true,"port":41234}"#).unwrap(), Some(41234));
        assert!(parse_health(r#"{"ok":false}"#).is_err());
        assert!(parse_health("not json").is_err());
    }

    #[test]
    fn parse_source_status_detects_system_and_hosted_installs() {
        let system = r#"{"ok":true,"data":{"system":{"path":"/bin/dsh","version":"0.2.1"},"versionSource":{"hostVersion":null}}}"#;
        assert_eq!(parse_source_status(system), Ok((true, "系统 0.2.1".to_string())));
        let hosted =
            r#"{"ok":true,"data":{"system":null,"versionSource":{"hostVersion":"1.2.3"}}}"#;
        assert_eq!(parse_source_status(hosted), Ok((true, "宿主 1.2.3".to_string())));
        let missing = r#"{"ok":true,"data":{"system":null,"versionSource":{"hostVersion":null}}}"#;
        assert_eq!(parse_source_status(missing), Ok((false, String::new())));
        assert!(parse_source_status(r#"{"ok":false,"error":{"message":"boom"}}"#).is_err());
    }

    #[test]
    fn combine_probe_merges_health_port_harness_statuses() {
        let health = r#"{"ok":true,"port":3080}"#;
        let dsh = r#"{"ok":true,"data":{"system":null,"versionSource":{"hostVersion":"0.2.1"}}}"#;
        let oc = r#"{"ok":true,"data":{"system":null,"versionSource":{"hostVersion":null}}}"#;
        let snapshot = combine_probe(health, env_body(), dsh, oc).unwrap();
        assert_eq!(snapshot.health_port, Some(3080));
        assert!(snapshot.dsh_ready);
        assert_eq!(snapshot.dsh_note, "宿主 0.2.1");
        assert!(!snapshot.opencode_ready);
    }

    #[test]
    fn wizard_order_and_readiness_rules() {
        let snapshot = parse_env_status(env_body()).unwrap();
        assert_eq!(
            WIZARD_ORDER.map(|id| id.key()),
            ["node", "git", "bash", "cef", "dsh", "opencode"]
        );
        assert!(wizard_item_ready(&snapshot, WizardItemId::Cef));
        assert!(!wizard_item_ready(&snapshot, WizardItemId::Node));
        assert!(!wizard_item_ready(&snapshot, WizardItemId::Git));
        assert!(!wizard_item_ready(&snapshot, WizardItemId::Bash));
        assert!(wizard_actionable(WizardItemId::Cef));
        assert!(!wizard_actionable(WizardItemId::Bash));
        assert!(!wizard_actionable(WizardItemId::Dsh));
    }
}
