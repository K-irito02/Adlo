//! Adlo protocol v1 contracts shared by the server and every client.
//!
//! This crate is deliberately pure: it defines wire DTOs, the event envelope,
//! protocol version and stable error codes only. Routing and domain rules live
//! in `adlo-server` and `adlo-domain`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The only protocol version served under `/api/v1`.
pub const PROTOCOL_VERSION: u32 = 1;
/// Application version reported by `/api/v1/health`.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Fixed environment dependency keys, in wizard/provisioning order.
pub const ENV_DEP_KEYS: [&str; 6] = ["node", "git", "bash", "cef", "dsh", "opencode"];
/// Environment variables and routes use the `/api/v1` prefix.
pub const API_PREFIX: &str = "/api/v1";

/// Theme preference with a system-following mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// Stable lowercase spelling used in preferences and logs.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// Parse a preference value; `None` means the value is invalid.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    /// Resolve this preference against the system's dark-mode flag.
    pub fn resolve(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }
}

/// UI language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    /// Simplified Chinese.
    #[default]
    #[serde(rename = "zh-CN")]
    ZhCn,
    /// US English.
    #[serde(rename = "en-US")]
    EnUs,
}

impl Language {
    /// Stable wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    /// Parse a wire value; `None` means the value is invalid.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "zh-CN" | "zh_CN" | "zh" => Some(Self::ZhCn),
            "en-US" | "en_US" | "en" => Some(Self::EnUs),
            _ => None,
        }
    }
}

/// Environment source selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceMode {
    /// Hosted copy first, then system install, then custom path. Invalid or
    /// missing candidates are skipped in this mode only.
    #[default]
    Auto,
    /// System installation only; never silently falls back.
    System,
    /// Copy managed under the new data root only.
    Host,
    /// Explicit path only; validated and never silently falls back.
    Custom,
}

impl SourceMode {
    /// Stable lowercase spelling used in preferences and DTOs.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::System => "system",
            Self::Host => "host",
            Self::Custom => "custom",
        }
    }

    /// Parse a source mode; `None` means the value is not supported.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "auto" => Some(Self::Auto),
            "system" => Some(Self::System),
            "host" => Some(Self::Host),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

/// Persisted user preferences returned by `/api/v1/preferences`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub theme_mode: ThemeMode,
    pub language: Language,
    /// One selection per environment dependency; defaults to `auto` for all six.
    pub env_sources: BTreeMap<String, SourceMode>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            language: Language::ZhCn,
            env_sources: ENV_DEP_KEYS
                .iter()
                .map(|key| ((*key).to_string(), SourceMode::Auto))
                .collect(),
        }
    }
}

/// Partial preference update. `reset = true` restores all defaults and ignores
/// the other fields; an empty body is an invalid request at the route.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencesPatch {
    #[serde(default)]
    pub theme_mode: Option<ThemeMode>,
    #[serde(default)]
    pub language: Option<Language>,
    #[serde(default)]
    pub reset: Option<bool>,
}

/// Response of `GET /api/v1/health`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub ok: bool,
    pub protocol_version: u32,
    pub version: String,
    pub port: u16,
    pub data_dir: String,
}

/// Stable error codes shared by every route.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidRequest,
    NotFound,
    Internal,
    Unavailable,
    InvalidDependency,
    UnsupportedSource,
    InvalidPath,
    TaskConflict,
}

impl ErrorCode {
    /// Stable snake_case spelling used on the wire and in UI messages.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotFound => "not_found",
            Self::Internal => "internal",
            Self::Unavailable => "unavailable",
            Self::InvalidDependency => "invalid_dependency",
            Self::UnsupportedSource => "unsupported_source",
            Self::InvalidPath => "invalid_path",
            Self::TaskConflict => "task_conflict",
        }
    }

    /// Matching HTTP status code.
    pub fn http_status(self) -> u16 {
        match self {
            Self::InvalidRequest
            | Self::InvalidDependency
            | Self::UnsupportedSource
            | Self::InvalidPath => 400,
            Self::NotFound => 404,
            Self::TaskConflict => 409,
            Self::Internal => 500,
            Self::Unavailable => 503,
        }
    }
}

/// Unified error body: `{ "code": "...", "message": "..." }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
}

impl ApiError {
    /// Construct an error body.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// Event envelope for `/api/v1/events`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventEnvelope {
    pub protocol_version: u32,
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    pub payload: Value,
}

impl EventEnvelope {
    /// Build a v1 event with no request id.
    pub fn new(event_type: impl Into<String>, payload: Value) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            event_type: event_type.into(),
            request_id: None,
            payload,
        }
    }

    /// Build a v1 reply correlated to an incoming request id.
    pub fn reply(
        event_type: impl Into<String>,
        request_id: impl Into<String>,
        payload: Value,
    ) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            event_type: event_type.into(),
            request_id: Some(request_id.into()),
            payload,
        }
    }
}

/// Lifecycle of an environment install/uninstall task.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus {
    #[default]
    Idle,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

/// Kind of environment task.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskAction {
    Install,
    Uninstall,
}

/// Snapshot of a background environment task.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvTask {
    pub id: String,
    pub dep: String,
    pub action: TaskAction,
    pub status: TaskStatus,
    pub progress: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub attempt: u32,
}

impl EnvTask {
    /// Fresh running task snapshot.
    pub fn running(
        id: impl Into<String>,
        dep: impl Into<String>,
        action: TaskAction,
        attempt: u32,
    ) -> Self {
        Self {
            id: id.into(),
            dep: dep.into(),
            action,
            status: TaskStatus::Running,
            progress: 0.0,
            error: None,
            attempt,
        }
    }

    /// Idle snapshot for a dependency with no active work.
    pub fn idle(dep: impl Into<String>) -> Self {
        Self {
            id: String::new(),
            dep: dep.into(),
            action: TaskAction::Install,
            status: TaskStatus::Idle,
            progress: 0.0,
            error: None,
            attempt: 0,
        }
    }

    pub fn is_running(&self) -> bool {
        self.status == TaskStatus::Running
    }
}

/// Health/lifecycle status of one environment dependency.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnvStatusKind {
    Ready,
    Outdated,
    Missing,
    Invalid,
}

/// State of one of the six fixed environment dependencies.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvDepStatus {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub baseline: String,
    pub status: EnvStatusKind,
    /// Source that actually supplied this status; `None` when missing/invalid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective: Option<SourceMode>,
    /// Selected source mode.
    pub mode: SourceMode,
    pub supported_modes: Vec<SourceMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Saved custom path, if any, so the UI can edit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_path: Option<String>,
}

/// Response of `GET /api/v1/env/status`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvStatusResponse {
    pub deps: Vec<EnvDepStatus>,
    pub tasks: Vec<EnvTask>,
    pub wizard: WizardState,
}

/// Request bodies for environment actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepRequest {
    pub dep: String,
}

/// `POST /env/select-source`; `mode` is a string so invalid modes produce the
/// structured `unsupported_source` error instead of a framework rejection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectSourceRequest {
    pub dep: String,
    pub mode: String,
}

/// `POST /env/set-custom-path`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetCustomPathRequest {
    pub dep: String,
    pub path: String,
}

/// `POST /env/recheck`; `dep = None` refreshes every dependency.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecheckRequest {
    #[serde(default)]
    pub dep: Option<String>,
}

/// First-run provisioning state. `required` is true exactly while neither a
/// completed nor a dismissed record exists.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WizardState {
    pub required: bool,
    pub completed: bool,
    pub dismissed: bool,
}

/// Action for `POST /env/wizard-done`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WizardDoneAction {
    Completed,
    Dismissed,
    Reopen,
}

/// `POST /env/wizard-done`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WizardDoneRequest {
    pub action: WizardDoneAction,
}

/// `preferences.changed` payload is the full updated preferences.
pub type PreferencesChanged = Preferences;

/// `env.status.changed` payload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnvStatusChanged {
    pub deps: Vec<EnvDepStatus>,
    pub tasks: Vec<EnvTask>,
}

/// `server.status` payload (sent on connect).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatusPayload {
    pub ok: bool,
    pub protocol_version: u32,
    pub port: u16,
    pub data_dir: String,
}

impl From<&HealthResponse> for ServerStatusPayload {
    fn from(health: &HealthResponse) -> Self {
        Self {
            ok: health.ok,
            protocol_version: health.protocol_version,
            port: health.port,
            data_dir: health.data_dir.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_envelope_has_protocol_version_and_type_name() {
        let event = EventEnvelope::new("server.status", serde_json::json!({"ok": true}));
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(value["protocolVersion"], 1);
        assert_eq!(value["type"], "server.status");
        assert!(value.get("requestId").is_none());
        let back: EventEnvelope = serde_json::from_value(value).unwrap();
        assert_eq!(back.protocol_version, PROTOCOL_VERSION);
    }

    #[test]
    fn error_codes_map_to_expected_http_statuses() {
        assert_eq!(ErrorCode::InvalidRequest.http_status(), 400);
        assert_eq!(ErrorCode::NotFound.http_status(), 404);
        assert_eq!(ErrorCode::Internal.http_status(), 500);
        assert_eq!(ErrorCode::Unavailable.http_status(), 503);
        assert_eq!(ErrorCode::TaskConflict.http_status(), 409);
        assert_eq!(
            serde_json::to_string(&ErrorCode::InvalidDependency).unwrap(),
            "\"invalid_dependency\""
        );
    }

    #[test]
    fn preferences_defaults_cover_exactly_the_six_dependencies() {
        let prefs = Preferences::default();
        assert_eq!(prefs.theme_mode, ThemeMode::System);
        assert_eq!(prefs.language, Language::ZhCn);
        assert_eq!(prefs.env_sources.len(), 6);
        for key in ENV_DEP_KEYS {
            assert_eq!(prefs.env_sources[key], SourceMode::Auto);
        }
        let removed = ["web", "view2"].concat();
        assert!(!prefs.env_sources.contains_key(&removed));
    }

    #[test]
    fn language_and_source_mode_round_trip_on_the_wire() {
        let prefs = Preferences {
            theme_mode: ThemeMode::Dark,
            language: Language::EnUs,
            ..Preferences::default()
        };
        let value = serde_json::to_value(&prefs).unwrap();
        assert_eq!(value["language"], "en-US");
        assert_eq!(value["themeMode"], "dark");
        assert_eq!(value["envSources"]["cef"], "auto");
        assert_eq!(SourceMode::parse("custom"), Some(SourceMode::Custom));
        assert_eq!(SourceMode::parse("chocolate"), None);
        assert_eq!(Language::parse("en-US"), Some(Language::EnUs));
        assert_eq!(Language::parse("fr-FR"), None);
    }
}
