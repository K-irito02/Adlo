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

/// Preferred UI language with a system-following default.
///
/// The preference stores what the user picked; `resolve` turns `system` into
/// the concrete UI language using the OS locale (zh* -> ZhCn, everything else
/// -> EnUs, matching the legacy `resolveLanguage`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LanguagePreference {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en-US")]
    EnUs,
}

impl LanguagePreference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "zh-cn" | "zh_cn" | "zh" => Some(Self::ZhCn),
            "en-us" | "en_us" | "en" => Some(Self::EnUs),
            _ => None,
        }
    }

    pub fn resolve(self, system: Language) -> Language {
        match self {
            Self::System => system,
            Self::ZhCn => Language::ZhCn,
            Self::EnUs => Language::EnUs,
        }
    }
}

impl From<Language> for LanguagePreference {
    fn from(value: Language) -> Self {
        match value {
            Language::ZhCn => Self::ZhCn,
            Language::EnUs => Self::EnUs,
        }
    }
}

/// Application log verbosity preference.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "error" => Some(Self::Error),
            "warn" | "warning" => Some(Self::Warn),
            "info" => Some(Self::Info),
            "debug" => Some(Self::Debug),
            "trace" => Some(Self::Trace),
            _ => None,
        }
    }
}

/// Log file write mode preference (persisted; unsupported runtime modes are
/// recorded truthfully by the shell rather than faked).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogMode {
    #[default]
    Overwrite,
    Append,
    Multi,
}

impl LogMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Overwrite => "overwrite",
            Self::Append => "append",
            Self::Multi => "multi",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "overwrite" => Some(Self::Overwrite),
            "append" => Some(Self::Append),
            "multi" => Some(Self::Multi),
            _ => None,
        }
    }
}

/// How internal links open when followed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkOpenMethod {
    #[default]
    Middle,
    Panel,
}

impl LinkOpenMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Middle => "middle",
            Self::Panel => "panel",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "middle" => Some(Self::Middle),
            "panel" => Some(Self::Panel),
            _ => None,
        }
    }
}

/// Persisted font family placeholders. Empty means "use the built-in default".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontPreferences {
    #[serde(default)]
    pub ui_font: String,
    #[serde(default)]
    pub code_font: String,
    #[serde(default)]
    pub terminal_font: String,
}

pub const DEFAULT_MAX_CONCURRENT_WORKSPACES: u32 = 6;
pub const MIN_CONCURRENT_WORKSPACES: u32 = 1;
pub const MAX_CONCURRENT_WORKSPACES: u32 = 20;
pub const DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS: u64 = 900_000;

fn default_env_sources() -> BTreeMap<String, SourceMode> {
    ENV_DEP_KEYS
        .iter()
        .map(|key| ((*key).to_string(), SourceMode::Auto))
        .collect()
}

fn default_max_concurrent_workspaces() -> u32 {
    DEFAULT_MAX_CONCURRENT_WORKSPACES
}

fn default_browser_inactive_tab_suspend_ms() -> u64 {
    DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS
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
///
/// Every field carries a serde default so preference files written by older
/// builds load without migration. New settings fields follow the legacy
/// camelCase wire names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    #[serde(default)]
    pub theme_mode: ThemeMode,
    #[serde(default)]
    pub language: LanguagePreference,
    /// One selection per environment dependency; defaults to `auto` for all six.
    #[serde(default = "default_env_sources")]
    pub env_sources: BTreeMap<String, SourceMode>,
    #[serde(default)]
    pub log_level: LogLevel,
    #[serde(default)]
    pub terminal_log_mode: LogMode,
    #[serde(default)]
    pub debug_log_mode: LogMode,
    /// User keybind overrides keyed by command id; missing commands use their
    /// catalog default.
    #[serde(default)]
    pub keybinds: BTreeMap<String, String>,
    #[serde(default)]
    pub fonts: FontPreferences,
    #[serde(default = "default_max_concurrent_workspaces")]
    pub max_concurrent_workspaces: u32,
    #[serde(default)]
    pub workspace_priority_ids: Vec<String>,
    #[serde(default)]
    pub workspace_deferred_ids: Vec<String>,
    #[serde(default)]
    pub workspace_natural_order: Vec<String>,
    #[serde(default)]
    pub link_open_method: LinkOpenMethod,
    #[serde(default)]
    pub agent_link_intercept: bool,
    #[serde(default = "default_browser_inactive_tab_suspend_ms")]
    pub browser_inactive_tab_suspend_ms: u64,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            language: LanguagePreference::System,
            env_sources: default_env_sources(),
            log_level: LogLevel::Info,
            terminal_log_mode: LogMode::Overwrite,
            debug_log_mode: LogMode::Overwrite,
            keybinds: BTreeMap::new(),
            fonts: FontPreferences::default(),
            max_concurrent_workspaces: DEFAULT_MAX_CONCURRENT_WORKSPACES,
            workspace_priority_ids: Vec::new(),
            workspace_deferred_ids: Vec::new(),
            workspace_natural_order: Vec::new(),
            link_open_method: LinkOpenMethod::Middle,
            agent_link_intercept: false,
            browser_inactive_tab_suspend_ms: DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS,
        }
    }
}

/// Partial preference update. `reset = true` restores all factory defaults and
/// ignores the other fields; an empty body is an invalid request at the route.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencesPatch {
    #[serde(default)]
    pub theme_mode: Option<ThemeMode>,
    #[serde(default)]
    pub language: Option<LanguagePreference>,
    #[serde(default)]
    pub env_sources: Option<BTreeMap<String, SourceMode>>,
    #[serde(default)]
    pub log_level: Option<LogLevel>,
    #[serde(default)]
    pub terminal_log_mode: Option<LogMode>,
    #[serde(default)]
    pub debug_log_mode: Option<LogMode>,
    #[serde(default)]
    pub keybinds: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub fonts: Option<FontPreferences>,
    #[serde(default)]
    pub max_concurrent_workspaces: Option<u32>,
    #[serde(default)]
    pub workspace_priority_ids: Option<Vec<String>>,
    #[serde(default)]
    pub workspace_deferred_ids: Option<Vec<String>>,
    #[serde(default)]
    pub workspace_natural_order: Option<Vec<String>>,
    #[serde(default)]
    pub link_open_method: Option<LinkOpenMethod>,
    #[serde(default)]
    pub agent_link_intercept: Option<bool>,
    #[serde(default)]
    pub browser_inactive_tab_suspend_ms: Option<u64>,
    #[serde(default)]
    pub reset: Option<bool>,
}

impl PreferencesPatch {
    /// True when the patch carries no update field and is not a reset.
    pub fn is_empty(&self) -> bool {
        self.reset != Some(true)
            && self.theme_mode.is_none()
            && self.language.is_none()
            && self.env_sources.is_none()
            && self.log_level.is_none()
            && self.terminal_log_mode.is_none()
            && self.debug_log_mode.is_none()
            && self.keybinds.is_none()
            && self.fonts.is_none()
            && self.max_concurrent_workspaces.is_none()
            && self.workspace_priority_ids.is_none()
            && self.workspace_deferred_ids.is_none()
            && self.workspace_natural_order.is_none()
            && self.link_open_method.is_none()
            && self.agent_link_intercept.is_none()
            && self.browser_inactive_tab_suspend_ms.is_none()
    }
}

/// Server-owned shell UI state. `shell` is an opaque JSON snapshot produced by
/// the Rune shell (`ShellSnapshot`); `revision` lets concurrent saves from
/// worker threads be ordered without an older write winning.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiState {
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub shell: Option<serde_json::Value>,
}

/// Clipboard payload type. The wire values match the legacy history schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipboardKind {
    Text,
    Image,
    Html,
    Rtf,
}

impl ClipboardKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Image => "image",
            Self::Html => "html",
            Self::Rtf => "rtf",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "text" => Some(Self::Text),
            "image" => Some(Self::Image),
            "html" => Some(Self::Html),
            "rtf" => Some(Self::Rtf),
            _ => None,
        }
    }
}

/// Public clipboard history entry. Stored asset paths stay server-side; clients
/// address images/rich sidecars through the id-based asset routes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardItem {
    pub id: String,
    pub kind: ClipboardKind,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub digest: Option<String>,
    #[serde(default)]
    pub image_width: Option<u32>,
    #[serde(default)]
    pub image_height: Option<u32>,
    #[serde(default)]
    pub image_bytes: Option<u64>,
    #[serde(default)]
    pub source_app: Option<String>,
    pub created_at: i64,
}

/// Query for `GET /api/v1/clipboard/list`. Search flags mirror the legacy
/// search panel: case-insensitive by default, escaped literal unless
/// `useRegex`, optional whole-word boundaries; invalid regex yields no matches.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardListQuery {
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub offset: Option<usize>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub match_case: Option<bool>,
    #[serde(default)]
    pub whole_word: Option<bool>,
    #[serde(default)]
    pub use_regex: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardListResponse {
    pub items: Vec<ClipboardItem>,
    pub total: usize,
    pub limit: usize,
    pub offset: usize,
    pub has_more: bool,
    pub kind_counts: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardIdRequest {
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardUpdateRequest {
    pub id: String,
    pub content: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipboardChangeOperation {
    Added,
    Updated,
    Removed,
    Cleared,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardChanged {
    pub operation: ClipboardChangeOperation,
    #[serde(default)]
    pub item_id: Option<String>,
}

/// Disk/network stat row for the system monitor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskStat {
    pub mount: String,
    pub total: u64,
    pub available: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetStat {
    pub name: String,
    pub rx_bps: u64,
    pub tx_bps: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessStat {
    pub pid: u32,
    pub name: String,
    pub cpu_usage: f32,
    pub memory: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub cpu_total: f32,
    pub cpu_per_core: Vec<f32>,
    pub memory_used: u64,
    pub memory_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub disks: Vec<DiskStat>,
    pub networks: Vec<NetStat>,
    pub processes: Vec<ProcessStat>,
    pub uptime_secs: u64,
}

/// Persisted workspace identity returned by the workspace endpoints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceMeta {
    pub id: String,
    pub path: String,
    pub root_path: String,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_opened_at: i64,
}

/// Runtime facts reported by `GET /api/v1/app/info`. Only fields this
/// native-wasm build can answer truthfully are present; there are no Tauri or
/// WebView version placeholders.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRuntimeInfo {
    pub shell: String,
    pub os: String,
    pub arch: String,
    pub log_dir: String,
}

/// Application identity and runtime paths returned by `GET /api/v1/app/info`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub app_name: String,
    pub version: String,
    pub runtime: AppRuntimeInfo,
    pub data_dir: String,
    pub current_workspace: Option<WorkspaceMeta>,
    #[serde(default)]
    pub preferences: Preferences,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspacePathRequest {
    pub workspace_path: String,
    #[serde(default)]
    pub create: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceIdRequest {
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRemovedResponse {
    pub removed: bool,
    pub current: Option<WorkspaceMeta>,
    pub workspaces: Vec<WorkspaceMeta>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceTreeNode {
    pub path: String,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub children: Vec<WorkspaceTreeNode>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceTreeQuery {
    #[serde(default)]
    pub workspace_path: Option<String>,
    #[serde(default)]
    pub relative_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceMediaQuery {
    pub relative_path: String,
    #[serde(default)]
    pub workspace_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceTreeResponse {
    pub root: String,
    pub relative_path: String,
    pub children: Vec<WorkspaceTreeNode>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileDocument {
    pub path: String,
    pub content: String,
    pub last_modified_at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceEntryRequest {
    pub relative_path: String,
    #[serde(default)]
    pub workspace_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceCreateFileRequest {
    pub relative_path: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub workspace_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceUpdateFileRequest {
    pub relative_path: String,
    pub content: String,
    #[serde(default)]
    pub expected_modified_at: Option<i64>,
    #[serde(default)]
    pub workspace_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRenameRequest {
    pub relative_path: String,
    pub new_name: String,
    #[serde(default)]
    pub workspace_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspacePathPairRequest {
    pub relative_path: String,
    pub new_path: String,
    #[serde(default)]
    pub workspace_path: Option<String>,
    /// Optional destination workspace for cross-workspace copy/move. When
    /// absent, source and destination share `workspace_path`.
    #[serde(default)]
    pub target_workspace_path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileSearchRequest {
    pub query: String,
    #[serde(default)]
    pub excluded_paths: Vec<String>,
    #[serde(default)]
    pub match_case: bool,
    #[serde(default)]
    pub whole_word: bool,
    #[serde(default)]
    pub use_regex: bool,
    #[serde(default)]
    pub offset: Option<usize>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub workspace_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileNameHit {
    pub path: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileNameSearchResponse {
    pub hits: Vec<WorkspaceFileNameHit>,
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSearchHit {
    pub path: String,
    pub line: usize,
    pub preview: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSearchResponse {
    pub hits: Vec<WorkspaceSearchHit>,
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceOutlineItem {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub line: usize,
}

/// Git status snapshot for one workspace (camelCase over HTTP). Non-repository
/// workspaces are a valid snapshot with `is_repo = false`; command failures
/// are returned as errors instead of an empty "clean" snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitSnapshot {
    pub is_repo: bool,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub ahead: Option<i32>,
    pub behind: Option<i32>,
    pub staged: Vec<String>,
    pub unstaged: Vec<String>,
    pub untracked: Vec<String>,
    pub conflicts: Vec<String>,
    pub captured_at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceGitRequest {
    #[serde(default)]
    pub workspace_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceGitInitRequest {
    pub workspace_path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceGitFileRequest {
    pub relative_path: String,
    #[serde(default)]
    pub workspace_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceGitRepoRequest {
    pub workspace_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceGitCommitRequest {
    pub workspace_path: String,
    pub message: String,
    #[serde(default)]
    pub stage_all: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceChangeKind {
    Added,
    Modified,
    Deleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceChangeStatus {
    Staged,
    Modified,
    Untracked,
    Conflicted,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceChangePreview {
    pub path: String,
    pub change_kind: WorkspaceChangeKind,
    pub status: WorkspaceChangeStatus,
    pub base_exists: bool,
    pub current_exists: bool,
    pub base_content: String,
    pub current_content: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalCreateRequest {
    #[serde(default)]
    pub shell: Option<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub cols: Option<u16>,
    #[serde(default)]
    pub rows: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSessionInfo {
    pub session_id: String,
    pub shell: String,
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
    pub running: bool,
    pub exit_code: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInputRequest {
    pub session_id: String,
    pub data: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalResizeRequest {
    pub session_id: String,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSessionRequest {
    pub session_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSnapshotQuery {
    pub session_id: String,
}

/// Request for `POST /api/v1/pty/focus` (DEC mode 1004 focus reporting).
/// Focus events write `ESC[I` / `ESC[O` to the PTY only while mode 1004 is
/// enabled; otherwise the route is a successful no-op.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalFocusRequest {
    pub session_id: String,
    #[serde(default)]
    pub focused: bool,
}

/// Key press lifecycle matching the legacy terminal key model. `down`/`up`
/// are accepted as wire aliases for older clients.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalKeyAction {
    #[default]
    #[serde(alias = "down")]
    Press,
    #[serde(alias = "repeat")]
    Repeat,
    #[serde(alias = "up")]
    Release,
}

/// Windows virtual-key metadata used when DEC mode 9001 (win32 input) is
/// active. Values mirror the legacy `win32` key payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalWin32Key {
    #[serde(default)]
    pub virtual_key: u16,
    #[serde(default)]
    pub scan_code: u16,
    #[serde(default)]
    pub extended: bool,
    #[serde(default)]
    pub has_unicode_char: bool,
    #[serde(default)]
    pub unicode_char: u16,
}

/// Request for `POST /api/v1/pty/key`. The adapter encodes the key according
/// to the session's terminal modes (DECCKM, win32 input, modifiers).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalKeyRequest {
    pub session_id: String,
    pub key: String,
    #[serde(default)]
    pub action: TerminalKeyAction,
    /// Printable text for the event (e.g. shifted/IME-resolved character).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Active modifiers: `ctrl`, `shift`, `alt`, `super` (aliases accepted).
    /// `mods` is accepted for compatibility with the legacy frame shape.
    #[serde(default, alias = "mods")]
    pub modifiers: Vec<String>,
    #[serde(default)]
    pub repeat: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unshifted_codepoint: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win32: Option<TerminalWin32Key>,
}

/// Request for `POST /api/v1/pty/paste`. `bracketed = None` follows the
/// session's mode 2004 state; `Some(true)` forces bracketed framing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalPasteRequest {
    pub session_id: String,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bracketed: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalMouseAction {
    #[default]
    Press,
    Release,
    #[serde(alias = "move")]
    Motion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalMouseButton {
    Left,
    Middle,
    Right,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Eleven,
}

/// Optional CSS-pixel geometry for translating raw pointer positions into
/// terminal cells (mirrors the legacy mouse geometry payload).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalMouseGeometry {
    #[serde(default)]
    pub screen_width: f64,
    #[serde(default)]
    pub screen_height: f64,
    #[serde(default)]
    pub cell_width: f64,
    #[serde(default)]
    pub cell_height: f64,
    #[serde(default)]
    pub padding_left: f64,
    #[serde(default)]
    pub padding_top: f64,
}

/// Request for `POST /api/v1/pty/mouse`. Cell coordinates (`col`/`row`,
/// 0-based) take precedence when supplied; otherwise the adapter derives
/// cells from `x`/`y` plus geometry (defaults 8x16 px cells when omitted).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalMouseRequest {
    pub session_id: String,
    #[serde(default)]
    pub action: TerminalMouseAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<TerminalMouseButton>,
    #[serde(default, alias = "mods")]
    pub modifiers: Vec<String>,
    /// 0-based cell column/row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<u32>,
    /// 0-based pointer position relative to the terminal content area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f32>,
    /// 0-based pixel position used by mode 1016; defaults to `x`/`y`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel_x: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel_y: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry: Option<TerminalMouseGeometry>,
}

/// One transient terminal event from `GET /api/v1/pty/events`. `seq` is
/// monotonic per session; callers pass the last seen `seq` as `since`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TerminalEvent {
    Bell,
    Title {
        title: String,
    },
    Cwd {
        cwd: String,
    },
    /// OSC 52 clipboard sequence emitted as data only; the server never
    /// writes the host clipboard from terminal output.
    Clipboard {
        selection: String,
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalEventRecord {
    pub seq: u64,
    #[serde(flatten)]
    pub event: TerminalEvent,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalEventsQuery {
    pub session_id: String,
    #[serde(default)]
    pub since: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalEventsResponse {
    #[serde(default)]
    pub events: Vec<TerminalEventRecord>,
    /// Latest event sequence allocated by the session.
    pub next_seq: u64,
    /// Number of events that fell out of the retained window before the
    /// requested `since` cursor (0 when nothing was missed).
    #[serde(default)]
    pub dropped: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WslDistroInfo {
    pub name: String,
    pub version: u32,
    pub is_default: bool,
    pub duplicate_count: u32,
}

/// Result of an explicit WSL discovery pass. WSL profiles are never injected
/// into terminal menus automatically; the UI reconciles saved profiles with
/// this snapshot and lets the user choose which entries stay in menus.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WslDetectionResult {
    pub supported: bool,
    pub distros: Vec<WslDistroInfo>,
}

/// Terminal cursor shape, matching the legacy Ghostty frame styles. The
/// renderer uses `BlockHollow` for an unfocused terminal regardless of the
/// shape requested by the application.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TerminalCursorStyle {
    #[default]
    Block,
    Bar,
    Underline,
    BlockHollow,
}

fn default_cursor_visible() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSnapshot {
    pub session_id: String,
    pub revision: u64,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub cols: u16,
    pub rows: u16,
    pub lines: Vec<String>,
    /// Rows that have scrolled off the top of the visible screen, oldest first.
    /// Older peers omit this field; it defaults to an empty history.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scrollback: Vec<String>,
    /// Optional SGR styles for the visible rows, parallel to `lines`. Older
    /// peers omit this field, in which case rows render with the default
    /// terminal foreground/background.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styled_lines: Vec<TerminalStyledLine>,
    /// Optional SGR styles for rows that scrolled off the top, parallel to
    /// `scrollback`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styled_scrollback: Vec<TerminalStyledLine>,
    pub cursor_row: u16,
    pub cursor_col: u16,
    /// DECTCEM cursor visibility. Older peers default to visible.
    #[serde(default = "default_cursor_visible")]
    pub cursor_visible: bool,
    /// DECSCUSR shape. Older peers default to a block cursor.
    #[serde(default)]
    pub cursor_style: TerminalCursorStyle,
    /// Whether the focused cursor blinks at the legacy 600ms interval.
    #[serde(default)]
    pub cursor_blinking: bool,
    // Stable terminal metadata and mode state live in the snapshot; transient
    // events (bell/clipboard/title/cwd notifications) are polled from
    // `GET /api/v1/pty/events?sessionId=&since=` and ordered by `eventSeq`.
    /// OSC 0/2 terminal title. Older peers omit this field.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// OSC 7/9;9 reported working directory. Older peers omit this field.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cwd: String,
    /// DEC mode 2004 bracketed paste state.
    #[serde(default)]
    pub bracketed_paste: bool,
    /// DEC mode 1004 focus reporting state.
    #[serde(default)]
    pub focus_reporting: bool,
    /// Whether any DEC mouse reporting mode (9/1000/1002/1003) is active.
    #[serde(default)]
    pub mouse_tracking: bool,
    /// OSC 22 requested mouse shape (CSS cursor keyword); absent until set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse_shape: Option<String>,
    /// DEC mode 1 (DECCKM): application cursor key sequences.
    #[serde(default)]
    pub application_cursor: bool,
    /// Alternate screen buffer active (47/1047/1049).
    #[serde(default)]
    pub alternate_screen: bool,
    /// DEC mode 2026 synchronized output state.
    #[serde(default)]
    pub synchronized_output: bool,
    /// DEC mode 9001 win32 input mode state.
    #[serde(default)]
    pub win32_input: bool,
    /// OSC 8 hyperlink runs parallel to `lines`; omitted when no links.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hyperlinks: Vec<TerminalHyperlinkLine>,
    /// OSC 8 hyperlink runs parallel to `scrollback`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scrollback_hyperlinks: Vec<TerminalHyperlinkLine>,
    /// OSC 10 foreground override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground_color: Option<TerminalColor>,
    /// OSC 11 background override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<TerminalColor>,
    /// OSC 12 cursor color override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor_color: Option<TerminalColor>,
    /// OSC 4 palette overrides keyed by color index.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub palette: BTreeMap<u8, TerminalColor>,
    /// Latest transient event sequence allocated by this session.
    #[serde(default)]
    pub event_seq: u64,
    /// Kitty/Sixel image placements anchored to the visible grid. Payload
    /// bytes are served by `GET /api/v1/pty/graphics?sessionId=`; this list
    /// carries placement metadata only and is omitted when no images exist.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphics: Vec<TerminalGraphicPlacement>,
}

impl Default for TerminalSnapshot {
    fn default() -> Self {
        Self {
            session_id: String::new(),
            revision: 0,
            running: false,
            exit_code: None,
            cols: 0,
            rows: 0,
            lines: Vec::new(),
            scrollback: Vec::new(),
            styled_lines: Vec::new(),
            styled_scrollback: Vec::new(),
            cursor_row: 0,
            cursor_col: 0,
            cursor_visible: true,
            cursor_style: TerminalCursorStyle::Block,
            cursor_blinking: false,
            title: String::new(),
            cwd: String::new(),
            bracketed_paste: false,
            focus_reporting: false,
            mouse_tracking: false,
            mouse_shape: None,
            application_cursor: false,
            alternate_screen: false,
            synchronized_output: false,
            win32_input: false,
            hyperlinks: Vec::new(),
            scrollback_hyperlinks: Vec::new(),
            foreground_color: None,
            background_color: None,
            cursor_color: None,
            palette: BTreeMap::new(),
            event_seq: 0,
            graphics: Vec::new(),
        }
    }
}

/// One OSC 8 hyperlink span in a terminal row. `start` and `length` are
/// character columns (not UTF-8 bytes), parallel to `TerminalStyleRun`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalHyperlinkRun {
    pub start: u16,
    pub length: u16,
    pub uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// OSC 8 hyperlink runs for one terminal row; empty runs mean no links.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalHyperlinkLine {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<TerminalHyperlinkRun>,
}

/// A terminal color carried by SGR: an index into the 256-color Ghostty
/// palette, an explicit sRGB triple, or omitted for the default color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TerminalColor {
    Indexed { index: u8 },
    Rgb { r: u8, g: u8, b: u8 },
}

/// SGR 4 underline style (0..=5), matching the Kitty/Ghostty colon subparams.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TerminalUnderlineStyle {
    #[default]
    None,
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

impl TerminalUnderlineStyle {
    pub fn from_sgr(value: u8) -> Self {
        match value {
            1 => Self::Single,
            2 => Self::Double,
            3 => Self::Curly,
            4 => Self::Dotted,
            5 => Self::Dashed,
            _ => Self::None,
        }
    }

    pub fn as_sgr(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Single => 1,
            Self::Double => 2,
            Self::Curly => 3,
            Self::Dotted => 4,
            Self::Dashed => 5,
        }
    }
}

/// One styled run in a terminal row. `start` and `length` are character
/// columns (not UTF-8 bytes); the UI maps them onto the row text. Wide
/// graphemes occupy two columns; their column run spans both columns while
/// `lines[row]` keeps the grapheme as a single UTF-8 scalar sequence.
/// Runs cover trailing blank cells that carry a non-default style (for
/// example SGR background fills) up to `TerminalStyledLine::width`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalStyleRun {
    pub start: u16,
    pub length: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground: Option<TerminalColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<TerminalColor>,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub dim: bool,
    /// SGR 2 faint; mirrors `dim` for peers that only understand one field.
    #[serde(default)]
    pub faint: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    /// SGR 4:0..4:5 underline style; `Single` mirrors the legacy `underline`.
    #[serde(default)]
    pub underline_style: TerminalUnderlineStyle,
    /// SGR 58 underline color (independent of `foreground`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline_color: Option<TerminalColor>,
    /// SGR 5/6 slow or rapid blink; SGR 25 clears both.
    #[serde(default)]
    pub blink: bool,
    /// SGR 9 crossed-out text.
    #[serde(default)]
    pub strikethrough: bool,
    /// SGR 53 overline.
    #[serde(default)]
    pub overline: bool,
    /// SGR 8 conceal/invisible text.
    #[serde(default)]
    pub invisible: bool,
    #[serde(default)]
    pub inverse: bool,
}

/// SGR runs for one terminal row; an empty run list is a default-styled row.
/// `width` is the full grid column width of the row (0 for older peers) and
/// lets renderers map column-addressed runs, including trailing background
/// blanks, onto the row text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalStyledLine {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<TerminalStyleRun>,
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub width: u16,
}

fn is_zero_u16(value: &u16) -> bool {
    *value == 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TerminalGraphicProtocol {
    #[default]
    Kitty,
    Sixel,
}

/// Placement metadata for one kitty/Sixel image anchored at the visible grid.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalGraphicPlacement {
    /// Kitty image id (or generated stable id for anonymous/Sixel images).
    pub id: u32,
    #[serde(default)]
    pub placement_id: u32,
    #[serde(default)]
    pub protocol: TerminalGraphicProtocol,
    /// 0-based cell anchor row/column on the visible screen.
    #[serde(default)]
    pub row: u16,
    #[serde(default)]
    pub col: u16,
    /// Placement size in cells (0 when unspecified).
    #[serde(default)]
    pub cols: u16,
    #[serde(default)]
    pub rows: u16,
    /// Pixel offset inside the anchor cell.
    #[serde(default)]
    pub x: u32,
    #[serde(default)]
    pub y: u32,
    /// Source image dimensions in pixels when known.
    #[serde(default)]
    pub pixel_width: u32,
    #[serde(default)]
    pub pixel_height: u32,
    /// Kitty pixel format (`png`/`rgb`/`rgba`/`gray`) or `sixel`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub format: String,
}

/// Full image payload for `GET /api/v1/pty/graphics`. `payloadBase64` is the
/// original base64 payload for kitty direct transmissions (PNG/RGB/RGBA...)
/// or the base64-encoded raw Sixel byte stream. Payloads are bounded to
/// `GRAPHICS_BUFFER_LIMIT` bytes per/overall image.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalGraphic {
    #[serde(flatten)]
    pub placement: TerminalGraphicPlacement,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub payload_base64: String,
    /// Decoded payload byte length (0 when unknown/truncated).
    #[serde(default)]
    pub byte_len: u64,
}

/// Response for `GET /api/v1/pty/graphics?sessionId=`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalGraphicsResponse {
    #[serde(default)]
    pub graphics: Vec<TerminalGraphic>,
    /// Monotonic graphics revision for change detection.
    #[serde(default)]
    pub next_seq: u64,
}

fn default_browser_scale() -> f32 {
    1.0
}

/// One browser tab owned by the server-side CEF OSR runtime.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserTab {
    /// Server-assigned stable id (`browser-1`, `browser-2`, ...).
    pub id: String,
    /// Numeric tab id used on the engine wire protocol while attached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_id: Option<u64>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub loading: bool,
    #[serde(default)]
    pub can_go_back: bool,
    #[serde(default)]
    pub can_go_forward: bool,
    #[serde(default)]
    pub width_pt: f32,
    #[serde(default)]
    pub height_pt: f32,
    #[serde(default = "default_browser_scale")]
    pub scale: f32,
}

impl Default for BrowserTab {
    fn default() -> Self {
        Self {
            id: String::new(),
            engine_id: None,
            url: String::new(),
            title: String::new(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
            width_pt: 0.0,
            height_pt: 0.0,
            scale: default_browser_scale(),
        }
    }
}

/// Authoritative browser runtime snapshot returned by `GET /api/v1/browser/state`.
/// `connected = false` with `error` set represents a real unavailable state; no
/// placeholder page or tab is fabricated.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserState {
    #[serde(default)]
    pub connected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub tabs: Vec<BrowserTab>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_tab_id: Option<String>,
}

/// `POST /api/v1/browser/tabs`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserCreateTabRequest {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub width_pt: Option<f32>,
    #[serde(default)]
    pub height_pt: Option<f32>,
    #[serde(default)]
    pub scale: Option<f32>,
}

/// Request for tab-scoped browser actions (`back`/`forward`/`reload`/`stop`/`focus`/`close`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserTabRequest {
    pub tab_id: String,
}

/// `POST /api/v1/browser/navigate`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserNavigateRequest {
    pub tab_id: String,
    pub url: String,
}

/// `POST /api/v1/browser/resize`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserResizeRequest {
    pub tab_id: String,
    #[serde(default)]
    pub width_pt: Option<f32>,
    #[serde(default)]
    pub height_pt: Option<f32>,
    #[serde(default)]
    pub scale: Option<f32>,
}

/// Query for `GET /api/v1/browser/frame?tabId=&frameId=`. A missing `frameId`
/// returns the latest retained frame; a stale id returns `204 No Content`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserFrameQuery {
    pub tab_id: String,
    #[serde(default)]
    pub frame_id: Option<u64>,
}

/// Metadata-only frame notification; pixel bytes are fetched from
/// `GET /api/v1/browser/frame` and never broadcast over the event stream.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserFrameMeta {
    pub tab_id: String,
    pub frame_id: u64,
    pub width: u32,
    pub height: u32,
}

/// Payload of `browser.state.changed`.
pub type BrowserStateChanged = BrowserState;

/// Payload of `browser.tab.updated`.
pub type BrowserTabUpdated = BrowserTab;

/// Payload of `browser.tab.closed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserTabClosed {
    pub tab_id: String,
}

/// Payload of `browser.frame.updated`.
pub type BrowserFrameUpdated = BrowserFrameMeta;

/// Persisted plugin lifecycle status. Runtime states are deliberately absent:
/// the server stores only the user's enabled/stopped/disabled choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginStatus {
    Enabled,
    Stopped,
    Disabled,
}

impl PluginStatus {
    /// Stable lowercase wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::Stopped => "stopped",
            Self::Disabled => "disabled",
        }
    }

    /// Parse a wire status; `None` means the value is invalid.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "enabled" => Some(Self::Enabled),
            "stopped" => Some(Self::Stopped),
            "disabled" => Some(Self::Disabled),
            _ => None,
        }
    }
}

/// Plugin summary returned by list/import/status/grants/restore routes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSummary {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    pub status: PluginStatus,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub grants: Vec<String>,
    #[serde(default)]
    pub consented: bool,
    #[serde(default)]
    pub origins: Vec<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub panel_entry: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub source_path: String,
    #[serde(default)]
    pub installed_path: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub tombstone: bool,
    #[serde(default)]
    pub installed_at: String,
    #[serde(default)]
    pub error: Option<String>,
}

/// Built-in plugin catalog entry plus current registry/tombstone state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginBuiltin {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub installed: bool,
    #[serde(default)]
    pub dismissed: bool,
}

/// `POST /api/v1/plugin/import`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginImportRequest {
    pub source_path: String,
}

/// Shared body for routes addressing one plugin by id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginIdRequest {
    pub id: String,
}

/// `POST /api/v1/plugin/status`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginStatusRequest {
    pub id: String,
    pub status: PluginStatus,
}

/// `POST /api/v1/plugin/grants`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginGrantsRequest {
    pub id: String,
    #[serde(default)]
    pub grants: Vec<String>,
}

/// `POST /api/v1/plugin/storage/get` and `storage/delete`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginStorageKeyRequest {
    pub id: String,
    pub key: String,
}

/// `POST /api/v1/plugin/storage/set`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginStorageSetRequest {
    pub id: String,
    pub key: String,
    pub value: String,
}

/// Query for `GET /api/v1/plugin-asset?id=…&path=…`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginAssetQuery {
    pub id: String,
    pub path: String,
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
    Conflict,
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
            Self::Conflict => "conflict",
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
            Self::TaskConflict | Self::Conflict => 409,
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
    fn plugin_dtos_round_trip_camel_case_and_keep_status_strings() {
        let summary = PluginSummary {
            id: "dev.example.demo".into(),
            name: "Demo".into(),
            version: "1.0.0".into(),
            description: None,
            author: Some("Adlo".into()),
            status: PluginStatus::Stopped,
            capabilities: vec!["panel.ui".into(), "plugin.storage".into()],
            grants: vec!["plugin.storage".into()],
            consented: true,
            origins: vec!["https://example.com/*".into()],
            category: None,
            panel_entry: Some("panel/index.html".into()),
            icon: Some("assets/icon.png".into()),
            source_path: "E:/src/demo".into(),
            installed_path: "E:/data/plugins/dev.example.demo".into(),
            builtin: false,
            tombstone: false,
            installed_at: "1".into(),
            error: None,
        };
        let value = serde_json::to_value(&summary).unwrap();
        assert_eq!(value["status"], "stopped");
        assert_eq!(value["sourcePath"], "E:/src/demo");
        assert_eq!(value["installedPath"], "E:/data/plugins/dev.example.demo");
        assert_eq!(value["panelEntry"], "panel/index.html");
        assert_eq!(value["consented"], true);
        assert!(value.get("description").is_some());
        let back: PluginSummary = serde_json::from_value(value).unwrap();
        assert_eq!(back, summary);
        assert_eq!(PluginStatus::parse("enabled"), Some(PluginStatus::Enabled));
        assert_eq!(PluginStatus::parse("bogus"), None);
        assert_eq!(PluginStatus::Disabled.as_str(), "disabled");

        // Older/minimal peer payloads may omit optional fields.
        let minimal: PluginSummary = serde_json::from_value(serde_json::json!({
            "id": "dev.example.min",
            "name": "Min",
            "version": "1.0.0",
            "status": "disabled"
        }))
        .unwrap();
        assert!(!minimal.consented);
        assert!(minimal.capabilities.is_empty());
        assert!(!minimal.tombstone);

        let import: PluginImportRequest =
            serde_json::from_value(serde_json::json!({"sourcePath": "E:/src"})).unwrap();
        assert_eq!(import.source_path, "E:/src");
        let status_req: PluginStatusRequest =
            serde_json::from_value(serde_json::json!({"id": "a.b.c", "status": "enabled"}))
                .unwrap();
        assert_eq!(status_req.status, PluginStatus::Enabled);
        let grants: PluginGrantsRequest =
            serde_json::from_value(serde_json::json!({"id": "a.b.c", "grants": ["panel.ui"]}))
                .unwrap();
        assert_eq!(grants.grants, ["panel.ui"]);
        let asset: PluginAssetQuery = serde_json::from_value(serde_json::json!({
            "id": "dev.example.min",
            "path": "panel/index.html"
        }))
        .unwrap();
        assert_eq!(asset.path, "panel/index.html");
    }

    #[test]
    fn preferences_defaults_cover_exactly_the_six_dependencies() {
        let prefs = Preferences::default();
        assert_eq!(prefs.theme_mode, ThemeMode::System);
        assert_eq!(prefs.language, LanguagePreference::System);
        assert_eq!(prefs.env_sources.len(), 6);
        for key in ENV_DEP_KEYS {
            assert_eq!(prefs.env_sources[key], SourceMode::Auto);
        }
        let removed = ["web", "view2"].concat();
        assert!(!prefs.env_sources.contains_key(&removed));
        assert_eq!(prefs.log_level, LogLevel::Info);
        assert_eq!(prefs.terminal_log_mode, LogMode::Overwrite);
        assert_eq!(prefs.debug_log_mode, LogMode::Overwrite);
        assert_eq!(prefs.max_concurrent_workspaces, 6);
        assert_eq!(prefs.link_open_method, LinkOpenMethod::Middle);
        assert!(!prefs.agent_link_intercept);
        assert_eq!(prefs.browser_inactive_tab_suspend_ms, 900_000);
        assert!(prefs.keybinds.is_empty());
        assert_eq!(prefs.fonts, FontPreferences::default());
        assert_eq!(
            LanguagePreference::System.resolve(Language::EnUs),
            Language::EnUs
        );
        assert_eq!(
            LanguagePreference::ZhCn.resolve(Language::EnUs),
            Language::ZhCn
        );
    }

    #[test]
    fn language_and_source_mode_round_trip_on_the_wire() {
        let prefs = Preferences {
            theme_mode: ThemeMode::Dark,
            language: LanguagePreference::EnUs,
            ..Preferences::default()
        };
        let value = serde_json::to_value(&prefs).unwrap();
        assert_eq!(value["language"], "en-US");
        assert_eq!(value["themeMode"], "dark");
        assert_eq!(value["envSources"]["cef"], "auto");
        assert_eq!(value["logLevel"], "info");
        assert_eq!(value["terminalLogMode"], "overwrite");
        assert_eq!(value["maxConcurrentWorkspaces"], 6);
        assert_eq!(value["linkOpenMethod"], "middle");
        assert_eq!(value["fonts"]["uiFont"], "");
        assert_eq!(SourceMode::parse("custom"), Some(SourceMode::Custom));
        assert_eq!(SourceMode::parse("chocolate"), None);
        assert_eq!(Language::parse("en-US"), Some(Language::EnUs));
        assert_eq!(Language::parse("fr-FR"), None);
        assert_eq!(
            LanguagePreference::parse("system"),
            Some(LanguagePreference::System)
        );
        assert_eq!(
            LanguagePreference::parse("zh-CN"),
            Some(LanguagePreference::ZhCn)
        );
    }

    #[test]
    fn legacy_preferences_without_new_fields_load_with_defaults() {
        let legacy = serde_json::json!({
            "themeMode": "light",
            "language": "zh-CN",
            "envSources": {"node": "system"}
        });
        let prefs: Preferences = serde_json::from_value(legacy).unwrap();
        assert_eq!(prefs.theme_mode, ThemeMode::Light);
        assert_eq!(prefs.language, LanguagePreference::ZhCn);
        assert_eq!(prefs.env_sources["node"], SourceMode::System);
        assert_eq!(prefs.log_level, LogLevel::Info);
        assert_eq!(prefs.keybinds.len(), 0);
        assert_eq!(prefs.max_concurrent_workspaces, 6);
        assert_eq!(prefs.workspace_priority_ids.len(), 0);
        assert!(PreferencesPatch::default().is_empty());
        assert!(
            !PreferencesPatch {
                max_concurrent_workspaces: Some(8),
                ..PreferencesPatch::default()
            }
            .is_empty()
        );
    }

    #[test]
    fn app_info_wire_shape_has_no_fake_shell_fields() {
        let info = AppInfo {
            app_name: "Adlo".into(),
            version: "0.1.0".into(),
            runtime: AppRuntimeInfo {
                shell: "native-wasm".into(),
                os: "windows".into(),
                arch: "x86_64".into(),
                log_dir: "logs".into(),
            },
            data_dir: "data".into(),
            current_workspace: None,
            preferences: Preferences::default(),
        };
        let value = serde_json::to_value(&info).unwrap();
        assert_eq!(value["appName"], "Adlo");
        assert_eq!(value["runtime"]["shell"], "native-wasm");
        assert!(value["runtime"].get("tauriVersion").is_none());
        assert!(value["runtime"].get("webviewVersion").is_none());
        assert_eq!(value["dataDir"], "data");
        assert!(value["preferences"]["logLevel"].is_string());
    }

    #[test]
    fn old_terminal_snapshot_json_defaults_new_mode_and_event_fields() {
        let legacy = serde_json::json!({
            "sessionId": "s1",
            "revision": 3,
            "running": true,
            "exitCode": null,
            "cols": 80,
            "rows": 24,
            "lines": ["hello"],
            "cursorRow": 0,
            "cursorCol": 5
        });
        let snapshot: TerminalSnapshot = serde_json::from_value(legacy).unwrap();
        assert_eq!(snapshot.session_id, "s1");
        assert!(snapshot.cursor_visible);
        assert_eq!(snapshot.cursor_style, TerminalCursorStyle::Block);
        assert!(snapshot.title.is_empty());
        assert!(snapshot.cwd.is_empty());
        assert!(!snapshot.bracketed_paste);
        assert!(!snapshot.focus_reporting);
        assert!(!snapshot.mouse_tracking);
        assert_eq!(snapshot.mouse_shape, None);
        assert!(!snapshot.application_cursor);
        assert!(!snapshot.alternate_screen);
        assert!(!snapshot.synchronized_output);
        assert!(!snapshot.win32_input);
        assert!(snapshot.hyperlinks.is_empty());
        assert!(snapshot.scrollback_hyperlinks.is_empty());
        assert_eq!(snapshot.foreground_color, None);
        assert_eq!(snapshot.event_seq, 0);
    }

    #[test]
    fn terminal_key_paste_mouse_and_event_dtos_round_trip_camel_case() {
        let key: TerminalKeyRequest = serde_json::from_value(serde_json::json!({
            "sessionId": "s1",
            "key": "a",
            "mods": ["ctrl", "alt"],
            "text": "a"
        }))
        .unwrap();
        assert_eq!(key.session_id, "s1");
        assert_eq!(key.action, TerminalKeyAction::Press);
        assert_eq!(key.modifiers, vec!["ctrl", "alt"]);
        let encoded = serde_json::to_value(&key).unwrap();
        assert_eq!(encoded["sessionId"], "s1");
        assert_eq!(encoded["modifiers"][0], "ctrl");

        let paste: TerminalPasteRequest = serde_json::from_value(serde_json::json!({
            "sessionId": "s1",
            "text": "hello"
        }))
        .unwrap();
        assert_eq!(paste.bracketed, None);

        let mouse: TerminalMouseRequest = serde_json::from_value(serde_json::json!({
            "sessionId": "s1",
            "action": "motion",
            "button": "left",
            "mods": ["ctrl"],
            "col": 4,
            "row": 2,
            "geometry": {"cellWidth": 8.0, "cellHeight": 16.0}
        }))
        .unwrap();
        assert_eq!(mouse.action, TerminalMouseAction::Motion);
        assert_eq!(mouse.button, Some(TerminalMouseButton::Left));
        assert_eq!(mouse.geometry.unwrap().cell_width, 8.0);

        let record = TerminalEventRecord {
            seq: 7,
            event: TerminalEvent::Clipboard {
                selection: "c".into(),
                text: "aGVsbG8=".into(),
            },
        };
        let value = serde_json::to_value(&record).unwrap();
        assert_eq!(value["seq"], 7);
        assert_eq!(value["kind"], "clipboard");
        assert_eq!(value["selection"], "c");
        let back: TerminalEventRecord = serde_json::from_value(value).unwrap();
        assert_eq!(back, record);

        let bell = serde_json::to_value(TerminalEventRecord {
            seq: 1,
            event: TerminalEvent::Bell,
        })
        .unwrap();
        assert_eq!(bell["kind"], "bell");
        assert_eq!(bell["seq"], 1);
    }

    #[test]
    fn browser_dtos_round_trip_camel_case_with_defaults() {
        let tab: BrowserTab = serde_json::from_value(serde_json::json!({
            "id": "browser-1",
            "url": "https://example.test"
        }))
        .unwrap();
        assert_eq!(tab.id, "browser-1");
        assert_eq!(tab.engine_id, None);
        assert_eq!(tab.scale, 1.0);
        assert!(!tab.loading);
        assert!(!tab.can_go_back);

        let value = serde_json::to_value(BrowserTab {
            id: "browser-1".into(),
            engine_id: Some(7),
            url: "https://example.test".into(),
            title: "Example".into(),
            loading: true,
            can_go_back: true,
            can_go_forward: false,
            width_pt: 800.0,
            height_pt: 600.0,
            scale: 1.25,
        })
        .unwrap();
        assert_eq!(value["id"], "browser-1");
        assert_eq!(value["engineId"], 7);
        assert_eq!(value["canGoBack"], true);
        assert_eq!(value["canGoForward"], false);
        assert_eq!(value["widthPt"], 800.0);
        assert_eq!(value["heightPt"], 600.0);
        assert_eq!(value["scale"], 1.25);

        let state: BrowserState = serde_json::from_value(serde_json::json!({
            "connected": false,
            "error": "CEF unavailable",
            "tabs": []
        }))
        .unwrap();
        assert!(!state.connected);
        assert_eq!(state.error.as_deref(), Some("CEF unavailable"));
        assert_eq!(state.engine_version, None);
        assert_eq!(state.active_tab_id, None);

        let create: BrowserCreateTabRequest = serde_json::from_value(serde_json::json!({
            "url": "https://example.test",
            "widthPt": 1024.0,
            "heightPt": 768.0,
            "scale": 2.0
        }))
        .unwrap();
        assert_eq!(create.width_pt, Some(1024.0));
        assert_eq!(create.scale, Some(2.0));

        let resize: BrowserResizeRequest = serde_json::from_value(serde_json::json!({
            "tabId": "browser-1",
            "widthPt": 640.0,
            "heightPt": 480.0,
            "scale": 1.0
        }))
        .unwrap();
        assert_eq!(resize.tab_id, "browser-1");
        assert_eq!(resize.scale, Some(1.0));

        let frame_query: BrowserFrameQuery = serde_json::from_value(serde_json::json!({
            "tabId": "browser-1",
            "frameId": 3
        }))
        .unwrap();
        assert_eq!(frame_query.frame_id, Some(3));

        let meta = BrowserFrameMeta {
            tab_id: "browser-1".into(),
            frame_id: 3,
            width: 800,
            height: 600,
        };
        let meta_value = serde_json::to_value(&meta).unwrap();
        assert_eq!(meta_value["tabId"], "browser-1");
        assert_eq!(meta_value["frameId"], 3);
        assert!(meta_value.get("rgba").is_none());

        let closed = serde_json::to_value(BrowserTabClosed {
            tab_id: "browser-1".into(),
        })
        .unwrap();
        assert_eq!(closed["tabId"], "browser-1");
    }

    #[test]
    fn terminal_snapshot_round_trips_new_fields_and_omits_empty_optional_data() {
        let mut snapshot = TerminalSnapshot {
            session_id: "s1".into(),
            title: "bash".into(),
            cwd: "/tmp".into(),
            bracketed_paste: true,
            focus_reporting: true,
            mouse_tracking: true,
            mouse_shape: Some("pointer".into()),
            application_cursor: true,
            alternate_screen: true,
            synchronized_output: true,
            win32_input: true,
            hyperlinks: vec![TerminalHyperlinkLine {
                runs: vec![TerminalHyperlinkRun {
                    start: 0,
                    length: 3,
                    uri: "https://example.com".into(),
                    id: Some("doc".into()),
                }],
            }],
            scrollback_hyperlinks: vec![TerminalHyperlinkLine::default()],
            foreground_color: Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 }),
            event_seq: 9,
            ..Default::default()
        };
        snapshot
            .palette
            .insert(1, TerminalColor::Indexed { index: 1 });
        let value = serde_json::to_value(&snapshot).unwrap();
        assert_eq!(value["title"], "bash");
        assert_eq!(value["bracketedPaste"], true);
        assert_eq!(value["mouseTracking"], true);
        assert_eq!(value["mouseShape"], "pointer");
        assert_eq!(
            value["hyperlinks"][0]["runs"][0]["uri"],
            "https://example.com"
        );
        assert_eq!(value["eventSeq"], 9);
        let back: TerminalSnapshot = serde_json::from_value(value).unwrap();
        assert_eq!(back, snapshot);

        let empty = serde_json::to_value(TerminalSnapshot::default()).unwrap();
        assert!(empty.get("title").is_none());
        assert!(empty.get("hyperlinks").is_none());
        assert!(empty.get("mouseShape").is_none());
        assert_eq!(empty["bracketedPaste"], false);
    }
    #[test]
    fn terminal_focus_request_and_extended_style_and_graphics_round_trip() {
        let focus: TerminalFocusRequest = serde_json::from_value(serde_json::json!({
            "sessionId": "s1",
            "focused": true
        }))
        .unwrap();
        assert_eq!(focus.session_id, "s1");
        assert!(focus.focused);
        let focus_value = serde_json::to_value(&focus).unwrap();
        assert_eq!(focus_value["sessionId"], "s1");
        assert_eq!(focus_value["focused"], true);

        // Older peers omit extended style fields; they default to off.
        let legacy_style: TerminalStyleRun = serde_json::from_value(serde_json::json!({
            "start": 0,
            "length": 3,
            "foreground": {"kind": "indexed", "index": 1},
            "bold": true
        }))
        .unwrap();
        assert!(!legacy_style.strikethrough);
        assert!(!legacy_style.overline);
        assert!(!legacy_style.invisible);
        assert!(!legacy_style.faint);
        assert!(!legacy_style.blink);
        assert_eq!(legacy_style.underline_style, TerminalUnderlineStyle::None);
        assert_eq!(legacy_style.underline_color, None);

        let legacy_line: TerminalStyledLine =
            serde_json::from_value(serde_json::json!({"runs": []})).unwrap();
        assert_eq!(legacy_line.width, 0);

        let style = TerminalStyleRun {
            start: 2,
            length: 4,
            foreground: Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 }),
            background: Some(TerminalColor::Indexed { index: 4 }),
            bold: true,
            dim: true,
            faint: true,
            italic: true,
            underline: true,
            underline_style: TerminalUnderlineStyle::Curly,
            underline_color: Some(TerminalColor::Rgb { r: 9, g: 8, b: 7 }),
            blink: true,
            strikethrough: true,
            overline: true,
            invisible: true,
            inverse: true,
        };
        let line = TerminalStyledLine {
            runs: vec![style.clone()],
            width: 12,
        };
        let value = serde_json::to_value(&line).unwrap();
        assert_eq!(value["width"], 12);
        assert_eq!(value["runs"][0]["underlineStyle"], "curly");
        assert_eq!(value["runs"][0]["strikethrough"], true);
        let back: TerminalStyledLine = serde_json::from_value(value).unwrap();
        assert_eq!(back, line);
        assert_eq!(
            TerminalUnderlineStyle::from_sgr(3),
            TerminalUnderlineStyle::Curly
        );
        assert_eq!(
            TerminalUnderlineStyle::from_sgr(9),
            TerminalUnderlineStyle::None
        );
        assert_eq!(TerminalUnderlineStyle::Dashed.as_sgr(), 5);

        let placement = TerminalGraphicPlacement {
            id: 7,
            placement_id: 2,
            protocol: TerminalGraphicProtocol::Kitty,
            row: 1,
            col: 3,
            cols: 4,
            rows: 2,
            x: 5,
            y: 6,
            pixel_width: 16,
            pixel_height: 32,
            format: "png".into(),
        };
        let graphic = TerminalGraphic {
            placement: placement.clone(),
            payload_base64: "QUJD".into(),
            byte_len: 3,
        };
        let response = TerminalGraphicsResponse {
            graphics: vec![graphic.clone()],
            next_seq: 4,
        };
        let response_value = serde_json::to_value(&response).unwrap();
        assert_eq!(response_value["graphics"][0]["id"], 7);
        assert_eq!(response_value["graphics"][0]["payloadBase64"], "QUJD");
        assert_eq!(response_value["graphics"][0]["byteLen"], 3);
        assert_eq!(response_value["nextSeq"], 4);
        let response_back: TerminalGraphicsResponse =
            serde_json::from_value(response_value).unwrap();
        assert_eq!(response_back, response);

        let mut snapshot = TerminalSnapshot::default();
        snapshot.graphics.push(placement);
        let snapshot_value = serde_json::to_value(&snapshot).unwrap();
        assert_eq!(snapshot_value["graphics"][0]["protocol"], "kitty");
        assert!(snapshot_value["graphics"][0].get("payloadBase64").is_none());
        let snapshot_back: TerminalSnapshot = serde_json::from_value(snapshot_value).unwrap();
        assert_eq!(snapshot_back, snapshot);

        let empty_snapshot = serde_json::to_value(TerminalSnapshot::default()).unwrap();
        assert!(empty_snapshot.get("graphics").is_none());
    }
}
