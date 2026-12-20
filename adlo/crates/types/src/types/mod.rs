pub mod ci;
pub mod clipboard;
pub mod commands;
pub mod config;
pub mod git_visualization;
pub mod part;
pub mod patch_types;
pub mod reference;
pub mod reserved;
pub mod session;
pub mod system_monitor;
pub mod workspace;

pub use ci::*;
pub use clipboard::*;
pub use commands::{CommandConfig, CommandHint};
pub use config::*;
pub use git_visualization::*;
pub use part::*;
pub use patch_types::*;
pub use reference::{ReferenceConfig, ReferenceSource};
pub use reserved::{AcpConfig, CodeModeConfig, HttpApiConfig};
pub use system_monitor::*;
pub use workspace::*;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

pub const APP_NAME: &str = "Adlo";
pub const DEFAULT_APPROVAL_MODE: &str = "manual";
pub const GLOBAL_WORKSPACE_ID: &str = "__global__";

pub type TimestampMs = i64;

pub fn now_ms() -> TimestampMs {
    chrono::Utc::now().timestamp_millis()
}

pub fn create_id(prefix: &str) -> String {
    format!("{prefix}_{}", Uuid::new_v4())
}

pub fn estimate_tokens(text: &str) -> usize {
    let total = text.chars().count();
    let cjk_count = text
        .chars()
        .filter(|c| {
            matches!(
                c,
                // CJK Unified Ideographs (Basic)
                '\u{4E00}'..='\u{9FFF}' |
                // CJK Unified Ideographs Extension A
                '\u{3400}'..='\u{4DBF}' |
                // CJK Unified Ideographs Extension B
                '\u{20000}'..='\u{2A6DF}' |
                // CJK Unified Ideographs Extension C
                '\u{2A700}'..='\u{2B73F}' |
                // CJK Unified Ideographs Extension D
                '\u{2B740}'..='\u{2B81F}' |
                // CJK Unified Ideographs Extension E
                '\u{2B820}'..='\u{2CEAF}' |
                // CJK Unified Ideographs Extension F
                '\u{2CEB0}'..='\u{2EBEF}' |
                // CJK Unified Ideographs Extension G
                '\u{30000}'..='\u{3134F}' |
                // CJK Unified Ideographs Extension H
                '\u{31350}'..='\u{323AF}' |
                // CJK Compatibility Ideographs
                '\u{F900}'..='\u{FAFF}' |
                // CJK Compatibility Ideographs Supplement
                '\u{2F800}'..='\u{2FA1F}'
            )
        })
        .count();
    let weighted = cjk_count * 8 + (total - cjk_count);
    std::cmp::max(1, weighted.div_ceil(4))
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum IpcResult<T> {
    Ok { ok: bool, data: T },
    Err { ok: bool, error: IpcError },
}

impl<T> IpcResult<T> {
    pub fn ok(data: T) -> Self {
        Self::Ok { ok: true, data }
    }

    pub fn err(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Err { ok: false, error: IpcError { code: code.into(), message: message.into() } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_serializes() {
        let info = AppInfo {
            app_name: APP_NAME.into(),
            version: "0.1.0".into(),
            config: ConfigSnapshot {
                language: "zh-CN".into(),
                theme_mode: ThemeMode::System,
                resolved_theme: Theme::Dark,
                log_level: LogLevel::Info,
                terminal_log_mode: LogMode::default(),
                debug_log_mode: LogMode::default(),
                max_recent_workspaces: 10,
                keybinds: std::collections::BTreeMap::new(),
                fonts: FontPreferences::default(),
                max_concurrent_workspaces: 6,
                workspace_priority_ids: vec![],
                workspace_deferred_ids: vec![],
                workspace_natural_order: vec![],
                // 任意非默认值（序列化透传冒烟，非产品默认断言）。
                browser_inactive_tab_suspend_ms: 3_600_000,
                link_open_method: Default::default(),
                agent_link_intercept: false,
                agent_site_whitelist: vec![],
                agent_site_rules: vec![],
                agent_site_overrides: vec![],
                browser_suspend_whitelist_enabled: false,
                browser_suspend_whitelist: vec![],
            },
            current_workspace: None,
            recent_logs: vec![],
            runtime: RuntimeInfo {
                shell: RuntimeShell::Tauri,
                tauri_version: Some("2.11.5".into()),
                webview_version: Some("141.0.0.0".into()),
                os: "windows".into(),
                arch: "x86_64".into(),
                log_dir: "/repo/.adl-logs".into(),
                perf_telemetry_enabled: false,
            },
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("\"themeMode\":\"system\""));
        assert!(json.contains("\"appName\":\"Adlo\""));
        // 运行时字段是「关于」页的事实来源：形状一旦漂移，页面会静默显示错误信息。
        assert!(json.contains("\"shell\":\"tauri\""));
        assert!(json.contains("\"tauriVersion\":\"2.11.5\""));
        assert!(json.contains("\"webviewVersion\":\"141.0.0.0\""));
        assert!(json.contains("\"os\":\"windows\""));
        assert!(json.contains("\"arch\":\"x86_64\""));
        assert!(json.contains("\"logDir\":\"/repo/.adl-logs\""));
        assert!(json.contains("\"perfTelemetryEnabled\":false"));

        // RuntimeInfo.perf_telemetry_enabled 的 serde default：缺字段按未请求处理；
        // 本用例断言显式 true 反序列化后仍为 true（前端据此判断本次是否 opt-in）。
        let info: AppInfo = serde_json::from_str(&json).unwrap();
        let mut value = serde_json::to_value(&info).unwrap();
        value["runtime"].as_object_mut().unwrap().remove("perfTelemetryEnabled");
        let without: AppInfo = serde_json::from_value(value.clone()).unwrap();
        assert!(!without.runtime.perf_telemetry_enabled);
        value["runtime"]["perfTelemetryEnabled"] = serde_json::json!(true);
        let enabled: AppInfo = serde_json::from_value(value).unwrap();
        assert!(enabled.runtime.perf_telemetry_enabled);
    }
}
