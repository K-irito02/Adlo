//! Adlo protocol v1 contracts shared by the server and every client.
//!
//! This crate is deliberately pure: it defines wire DTOs, the event envelope,
//! protocol version and stable error codes only. Routing and domain rules live
//! in `adlo-server` and `adlo-domain`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub mod browser;
pub use browser::*;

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

/// Persisted location where external links open when Adlo is the default browser.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserDefaultOpenLocation {
    #[default]
    Center,
    Panel,
}

impl BrowserDefaultOpenLocation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Panel => "panel",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "center" => Some(Self::Center),
            "panel" => Some(Self::Panel),
            _ => None,
        }
    }
}

/// Normalize an allowlist entry to an `http`/`https` origin (`scheme://host[:port]`).
/// Invalid or non-http(s) inputs return `None`.
pub fn normalize_origin(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty()
        || trimmed.len() > 2048
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let (scheme, rest) = if let Some(rest) = lower.strip_prefix("https://") {
        ("https", rest)
    } else {
        let rest = lower.strip_prefix("http://")?;
        ("http", rest)
    };
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let (host, port) = if authority.starts_with('[') {
        let end = authority.find(']')?;
        if end <= 1 {
            return None;
        }
        let host = &authority[..=end];
        let after = &authority[end + 1..];
        if after.is_empty() {
            (host, None)
        } else {
            (host, Some(after.strip_prefix(':')?))
        }
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        if host.contains(':') {
            return None;
        }
        (host, Some(port))
    } else {
        (authority, None)
    };
    if host.is_empty() {
        return None;
    }
    if host
        .chars()
        .any(|c| matches!(c, '<' | '>' | '"' | '\'' | '\\' | '^' | '`' | '{' | '}'))
    {
        return None;
    }
    if let Some(port) = port {
        if port.is_empty() || port.len() > 5 || !port.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let number: u32 = port.parse().ok()?;
        if number == 0 || number > 65_535 {
            return None;
        }
        if (scheme == "http" && number == 80) || (scheme == "https" && number == 443) {
            return Some(format!("{scheme}://{host}"));
        }
        return Some(format!("{scheme}://{host}:{number}"));
    }
    Some(format!("{scheme}://{host}"))
}

/// Validate and normalize an allowlist of origins, preserving order and
/// removing duplicates. Invalid entries are dropped.
pub fn normalize_origin_list(entries: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for raw in entries {
        if let Some(origin) = normalize_origin(raw)
            && !out.contains(&origin)
        {
            out.push(origin);
        }
    }
    out
}

/// Maximum stored download directory length.
pub const MAX_DOWNLOAD_DIR_LEN: usize = 4096;

/// Validate and normalize an optional download directory preference. Empty
/// values clear the override (`None`); relative paths are rejected.
pub fn normalize_download_dir(raw: &str) -> Result<Option<String>, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > MAX_DOWNLOAD_DIR_LEN || trimmed.chars().any(char::is_control) {
        return Err("invalid download directory");
    }
    if !std::path::Path::new(trimmed).is_absolute() {
        return Err("download directory must be an absolute path");
    }
    Ok(Some(trimmed.to_string()))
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
pub const MIN_BROWSER_SUSPEND_MS: u64 = 1_000;
pub const MAX_BROWSER_SUSPEND_MS: u64 = 30 * 86_400_000;
pub const DEFAULT_BROWSER_SHARE_PROFILE: bool = true;
pub const DEFAULT_BROWSER_SUSPEND_WHITELIST_ENABLED: bool = false;
pub const MAX_BROWSER_SUSPEND_WHITELIST: usize = 100;

fn default_browser_share_profile() -> bool {
    DEFAULT_BROWSER_SHARE_PROFILE
}

fn default_browser_suspend_whitelist_enabled() -> bool {
    DEFAULT_BROWSER_SUSPEND_WHITELIST_ENABLED
}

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
    #[serde(default = "default_browser_share_profile")]
    pub browser_share_profile: bool,
    #[serde(default)]
    pub browser_default_open_location: BrowserDefaultOpenLocation,
    #[serde(default = "default_browser_suspend_whitelist_enabled")]
    pub browser_suspend_whitelist_enabled: bool,
    /// Normalized `http`/`https` origins exempt from inactive-tab suspension.
    #[serde(default)]
    pub browser_suspend_whitelist: Vec<String>,
    #[serde(default)]
    pub download_mode: BrowserDownloadMode,
    /// Optional absolute default download directory; `None` uses the system default.
    #[serde(default)]
    pub download_default_dir: Option<String>,
    #[serde(default)]
    pub migrate_tracked_on_change: bool,
    /// Version the user chose to skip in update notifications.
    #[serde(default)]
    pub skipped_update_version: Option<String>,
    /// Last successful update check time in milliseconds since the Unix epoch.
    #[serde(default)]
    pub update_last_checked_at: Option<u64>,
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
            browser_share_profile: DEFAULT_BROWSER_SHARE_PROFILE,
            browser_default_open_location: BrowserDefaultOpenLocation::Center,
            browser_suspend_whitelist_enabled: DEFAULT_BROWSER_SUSPEND_WHITELIST_ENABLED,
            browser_suspend_whitelist: Vec::new(),
            download_mode: BrowserDownloadMode::Auto,
            download_default_dir: None,
            migrate_tracked_on_change: false,
            skipped_update_version: None,
            update_last_checked_at: None,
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
    pub browser_share_profile: Option<bool>,
    #[serde(default)]
    pub browser_default_open_location: Option<BrowserDefaultOpenLocation>,
    #[serde(default)]
    pub browser_suspend_whitelist_enabled: Option<bool>,
    #[serde(default)]
    pub browser_suspend_whitelist: Option<Vec<String>>,
    #[serde(default)]
    pub download_mode: Option<BrowserDownloadMode>,
    #[serde(default)]
    pub download_default_dir: Option<String>,
    #[serde(default)]
    pub migrate_tracked_on_change: Option<bool>,
    #[serde(default)]
    pub skipped_update_version: Option<String>,
    #[serde(default)]
    pub update_last_checked_at: Option<u64>,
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
            && self.browser_share_profile.is_none()
            && self.browser_default_open_location.is_none()
            && self.browser_suspend_whitelist_enabled.is_none()
            && self.browser_suspend_whitelist.is_none()
            && self.download_mode.is_none()
            && self.download_default_dir.is_none()
            && self.migrate_tracked_on_change.is_none()
            && self.skipped_update_version.is_none()
            && self.update_last_checked_at.is_none()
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
    /// Server-backed browser new-tab landing settings (shortcuts, local
    /// ports, background and scan candidate ports).
    #[serde(default)]
    pub browser: BrowserLandingSettings,
    /// R7b plugin navigator preferences (opaque JSON snapshot `PluginUiPreferences`).
    #[serde(default)]
    pub plugins: Option<serde_json::Value>,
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

/// Request body for `POST /api/v1/update/check`. Every field is optional: the
/// server falls back to its own version, target platform and language.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckRequest {
    #[serde(default)]
    pub current_version: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
}

/// Tri-state answer of one update source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateSourceStateKind {
    Update,
    UpToDate,
    Unavailable,
}

/// Per-source outcome of an update check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSourceResult {
    pub source: String,
    pub state: UpdateSourceStateKind,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

/// Merged update decision across all configured sources.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateDecision {
    UpToDate,
    UpdateAvailable,
    Unavailable,
}

/// Result of `POST /api/v1/update/check`. Check-only: no download or install
/// capability is reported.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub decision: UpdateDecision,
    #[serde(default)]
    pub newest_version: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub sources: Vec<UpdateSourceResult>,
    #[serde(default)]
    pub error: Option<String>,
    pub checked_at: u64,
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

fn default_browser_click_count() -> u32 {
    1
}

fn default_browser_focus_true() -> bool {
    true
}

/// Keyboard modifiers forwarded to a browser page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserModifiers {
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default, rename = "super")]
    pub super_key: bool,
}

impl BrowserModifiers {
    pub fn is_empty(&self) -> bool {
        !(self.ctrl || self.shift || self.alt || self.super_key)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserPointerAction {
    #[default]
    Move,
    Down,
    Up,
    Leave,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserPointerButton {
    #[default]
    Left,
    Middle,
    Right,
}

/// `POST /api/v1/browser/pointer`. Coordinates are relative to the page
/// viewport in CSS points; `clickCount` is the 1-based multi-click run count.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserPointerInput {
    pub tab_id: String,
    #[serde(default)]
    pub action: BrowserPointerAction,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub button: BrowserPointerButton,
    #[serde(default)]
    pub modifiers: BrowserModifiers,
    #[serde(default = "default_browser_click_count")]
    pub click_count: u32,
}

impl Default for BrowserPointerInput {
    fn default() -> Self {
        Self {
            tab_id: String::new(),
            action: BrowserPointerAction::Move,
            x: 0.0,
            y: 0.0,
            button: BrowserPointerButton::Left,
            modifiers: BrowserModifiers::default(),
            click_count: default_browser_click_count(),
        }
    }
}

/// `POST /api/v1/browser/wheel`. Deltas are in points, positive moving the
/// page content right and down (the same convention as Rune's wheel event).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserWheelInput {
    pub tab_id: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub delta_x: f32,
    #[serde(default)]
    pub delta_y: f32,
    #[serde(default)]
    pub modifiers: BrowserModifiers,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserKeyAction {
    #[default]
    Press,
    Release,
    /// Text-only insertion (no named key code); `char` is accepted as an alias.
    #[serde(alias = "char")]
    Text,
}

/// `POST /api/v1/browser/key`. `key` is either a named engine key
/// (`enter`, `tab`, `space`, `escape`, `arrowleft`, ...) or a printable
/// character; `text` carries printable text when different from `key`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserKeyInput {
    pub tab_id: String,
    #[serde(default)]
    pub action: BrowserKeyAction,
    #[serde(default)]
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default)]
    pub modifiers: BrowserModifiers,
    #[serde(default)]
    pub repeat: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserImeAction {
    #[default]
    Start,
    Update,
    Commit,
    Cancel,
}

/// `POST /api/v1/browser/ime`. `start`/`update` send marked preedit text,
/// `commit` commits composed text, and `cancel` ends the composition.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserImeInput {
    pub tab_id: String,
    #[serde(default)]
    pub action: BrowserImeAction,
    #[serde(default)]
    pub text: String,
}

/// `POST /api/v1/browser/focus`. `focused` defaults to `true` so older
/// tab-activation requests keep focusing the page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserFocusInput {
    pub tab_id: String,
    #[serde(default = "default_browser_focus_true")]
    pub focused: bool,
}

impl Default for BrowserFocusInput {
    fn default() -> Self {
        Self {
            tab_id: String::new(),
            focused: true,
        }
    }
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

/// Lifecycle state of one tracked browser download.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrowserDownloadState {
    #[default]
    InProgress,
    Completed,
    Failed,
    Paused,
    Canceled,
}

/// One tracked browser download persisted under `<data_dir>/browser/downloads.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDownloadRecord {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
    #[serde(default)]
    pub url: String,
    pub filename: String,
    pub path: String,
    #[serde(default)]
    pub received_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
    #[serde(default)]
    pub state: BrowserDownloadState,
    #[serde(default)]
    pub started_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Whether the engine reported the transfer can resume after pause.
    #[serde(default)]
    pub can_resume: bool,
    #[serde(default)]
    pub paused: bool,
    /// Whether the destination is inside the configured default download dir.
    #[serde(default)]
    pub from_default_path: bool,
    /// Whether the file currently exists on disk.
    #[serde(default)]
    pub file_exists: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_modified: Option<String>,
}

/// Download behavior settings (`GET /api/v1/browser/downloads/settings`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDownloadSettings {
    #[serde(default)]
    pub mode: BrowserDownloadMode,
    /// Absolute destination directory; empty means the platform default.
    #[serde(default)]
    pub default_dir: String,
    /// Migrate tracked files when `defaultDir` changes.
    #[serde(default)]
    pub migrate_tracked_on_change: bool,
}

/// `auto` downloads directly; `ask` asks before saving each file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrowserDownloadMode {
    #[default]
    Auto,
    Ask,
}

impl BrowserDownloadMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Ask => "ask",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "ask" => Some(Self::Ask),
            _ => None,
        }
    }
}

/// `POST /api/v1/browser/downloads/update-settings` (all fields optional).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDownloadSettingsRequest {
    #[serde(default)]
    pub mode: Option<BrowserDownloadMode>,
    #[serde(default)]
    pub default_dir: Option<String>,
    #[serde(default)]
    pub migrate_tracked_on_change: Option<bool>,
}

/// Download-id scoped requests (`remove`/`open`/`show`/`reveal`/`pause`/etc.).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDownloadRequest {
    pub id: String,
}

/// `POST /api/v1/browser/downloads/redownload`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDownloadRedownloadRequest {
    pub id: String,
    #[serde(default)]
    pub tab_id: Option<String>,
}

/// Payload of `browser.download.updated`.
pub type BrowserDownloadUpdated = BrowserDownloadRecord;

/// Payload of `browser.downloads.changed`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDownloadsChanged {
    #[serde(default)]
    pub downloads: Vec<BrowserDownloadRecord>,
}

/// Default local development ports scanned by the browser landing page
/// (mirrors the legacy `DEFAULT_CONFIGURED_PORTS` list).
pub const BROWSER_DEFAULT_PORTS: [u16; 21] = [
    3000, 3001, 3080, 4173, 5000, 8080, 8000, 4200, 9000, 9229, 2718, 5173, 5174, 5175, 5176, 5177,
    5178, 5179, 5180, 5181, 5182,
];

/// Fresh default scan candidate list.
pub fn default_browser_configured_ports() -> Vec<u16> {
    BROWSER_DEFAULT_PORTS.to_vec()
}

/// Validate and normalize a shortcut URL: scheme-less input gets `https://`;
/// only `http` and `https` URLs with a non-empty host are accepted.
pub fn normalize_browser_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL is required".to_string());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("URL must not contain whitespace".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    let candidate = if lower.starts_with("http://") || lower.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.contains("://") {
        return Err("only http and https URLs are supported".to_string());
    } else {
        format!("https://{trimmed}")
    };
    let scheme_end = candidate
        .find("://")
        .ok_or_else(|| "invalid URL".to_string())?
        + 3;
    let authority = &candidate[scheme_end..];
    if authority.is_empty() || authority.starts_with('/') {
        return Err("URL host is required".to_string());
    }
    Ok(candidate)
}

fn is_valid_browser_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = if let Some(rest) = lower.strip_prefix("https://") {
        rest
    } else if let Some(rest) = lower.strip_prefix("http://") {
        rest
    } else {
        return false;
    };
    !rest.is_empty() && !rest.starts_with('/')
}

/// One persisted browser new-tab shortcut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserShortcut {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub created_at: i64,
}

/// One persisted local port entry on the new-tab landing page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserLocalPort {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub is_auto_discovered: bool,
    #[serde(default)]
    pub healthy: bool,
    #[serde(default)]
    pub last_alive_at: i64,
    #[serde(default)]
    pub sort_order: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserBackgroundMode {
    #[default]
    Default,
    Image,
    Video,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserBackgroundFit {
    #[default]
    Cover,
    Contain,
    Repeat,
}

fn default_background_scale() -> f32 {
    1.0
}

/// Free adjustment of the landing background: `scale` 1.0 is preset size,
/// `offset_x`/`offset_y` are container percentages.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserBackgroundAdjust {
    #[serde(default = "default_background_scale")]
    pub scale: f32,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
}

impl Default for BrowserBackgroundAdjust {
    fn default() -> Self {
        Self {
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

/// Persisted custom background configuration. Video playback is not
/// implemented in Rune in this slice; the mode stays in the schema so legacy
/// settings round-trip and are reported as an explicit residual.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserBackgroundConfig {
    #[serde(default)]
    pub mode: BrowserBackgroundMode,
    #[serde(default)]
    pub fit: BrowserBackgroundFit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adjust: Option<BrowserBackgroundAdjust>,
}

impl Default for BrowserBackgroundConfig {
    fn default() -> Self {
        Self {
            mode: BrowserBackgroundMode::Default,
            fit: BrowserBackgroundFit::Cover,
            asset_path: None,
            asset_id: None,
            file_name: None,
            volume: None,
            muted: None,
            adjust: None,
        }
    }
}

/// Persisted browser new-tab landing settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserLandingSettings {
    #[serde(default)]
    pub shortcuts: Vec<BrowserShortcut>,
    #[serde(default)]
    pub local_ports: Vec<BrowserLocalPort>,
    #[serde(default)]
    pub background: BrowserBackgroundConfig,
    #[serde(default = "default_browser_configured_ports")]
    pub configured_ports: Vec<u16>,
}

impl Default for BrowserLandingSettings {
    fn default() -> Self {
        Self {
            shortcuts: Vec::new(),
            local_ports: Vec::new(),
            background: BrowserBackgroundConfig::default(),
            configured_ports: default_browser_configured_ports(),
        }
    }
}

fn trim_optional(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

impl BrowserLandingSettings {
    /// Drop malformed entries, normalize URLs/background bounds and keep
    /// persisted state deterministic. Used by both server persistence and the
    /// Rune bootstrap path.
    pub fn sanitized(mut self) -> Self {
        let mut seen_ids = std::collections::BTreeSet::new();
        self.shortcuts.retain_mut(|shortcut| {
            shortcut.id = shortcut.id.trim().to_string();
            shortcut.name = shortcut.name.trim().to_string();
            shortcut.url = shortcut.url.trim().to_string();
            if shortcut.id.is_empty()
                || shortcut.name.is_empty()
                || !is_valid_browser_url(&shortcut.url)
                || !seen_ids.insert(shortcut.id.clone())
            {
                return false;
            }
            shortcut.icon = trim_optional(shortcut.icon.take());
            true
        });
        self.shortcuts
            .sort_by_key(|shortcut| (shortcut.sort_order, shortcut.created_at));

        let mut seen_ids = std::collections::BTreeSet::new();
        let mut seen_endpoints = std::collections::BTreeSet::new();
        self.local_ports.retain_mut(|port| {
            port.id = port.id.trim().to_string();
            port.host = port.host.trim().to_string();
            port.label = trim_optional(port.label.take());
            let endpoint = (port.host.to_ascii_lowercase(), port.port);
            if port.id.is_empty()
                || port.host.is_empty()
                || port.port == 0
                || !seen_ids.insert(port.id.clone())
                || !seen_endpoints.insert(endpoint)
            {
                return false;
            }
            true
        });
        self.local_ports
            .sort_by_key(|port| (port.sort_order, port.last_alive_at));

        let mut ports: Vec<u16> = self
            .configured_ports
            .into_iter()
            .filter(|port| *port != 0)
            .collect();
        ports.sort_unstable();
        ports.dedup();
        ports.truncate(100);
        self.configured_ports = ports;

        let background = &mut self.background;
        background.asset_path = trim_optional(background.asset_path.take());
        background.asset_id = trim_optional(background.asset_id.take());
        background.file_name = trim_optional(background.file_name.take());
        if background.mode == BrowserBackgroundMode::Video
            && background.fit == BrowserBackgroundFit::Repeat
        {
            background.fit = BrowserBackgroundFit::Cover;
        }
        background.volume = background
            .volume
            .filter(|volume| volume.is_finite())
            .map(|volume| volume.clamp(0.0, 1.0));
        if let Some(adjust) = background.adjust.as_ref() {
            let valid = adjust.scale.is_finite()
                && adjust.offset_x.is_finite()
                && adjust.offset_y.is_finite();
            if valid {
                background.adjust = Some(BrowserBackgroundAdjust {
                    scale: adjust.scale.clamp(0.25, 5.0),
                    offset_x: adjust.offset_x.clamp(-50.0, 50.0),
                    offset_y: adjust.offset_y.clamp(-50.0, 50.0),
                });
            } else {
                background.adjust = None;
            }
        }
        self
    }
}

/// `GET /api/v1/browser/ports/scan` query. Missing `ports` scans the default
/// configured candidate list; a comma-separated list scans exactly those ports.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserPortScanQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ports: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserPortProcess {
    pub pid: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub command: String,
}

/// `GET /api/v1/browser/ports/details?port=`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserPortDetails {
    pub port: u16,
    #[serde(default)]
    pub is_open: bool,
    #[serde(default)]
    pub protocol: String,
    #[serde(default)]
    pub local_address: String,
    #[serde(default)]
    pub processes: Vec<BrowserPortProcess>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserPortDetailsQuery {
    pub port: u16,
}

/// One scanned port entry with health, endpoint and listener process details.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserPortScanEntry {
    pub port: u16,
    #[serde(default)]
    pub is_open: bool,
    #[serde(default)]
    pub healthy: bool,
    #[serde(default)]
    pub response_time_ms: u64,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub protocol: String,
    #[serde(default)]
    pub local_address: String,
    #[serde(default)]
    pub processes: Vec<BrowserPortProcess>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserPortScanResponse {
    #[serde(default)]
    pub ports: Vec<BrowserPortScanEntry>,
}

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

// ---------------------------------------------------------------------------
// Download source / network DTOs (R6a)
// ---------------------------------------------------------------------------

/// Download source selection mode in the Network settings group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadSourceMode {
    #[default]
    Auto,
    Manual,
}

/// Proxy mode shared by download-source probes and installs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    #[default]
    Auto,
    Manual,
    None,
}

/// Harness version source preference (`auto` / `system` / `host`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessSourceMode {
    #[default]
    Auto,
    System,
    Host,
}

impl HarnessSourceMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::System => "system",
            Self::Host => "host",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "auto" => Some(Self::Auto),
            "system" => Some(Self::System),
            "host" => Some(Self::Host),
            _ => None,
        }
    }
}

/// Effective source resolved from the preference and what is actually installed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HarnessEffectiveSource {
    Running,
    Host,
    System,
    #[default]
    None,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxyConfig {
    pub mode: ProxyMode,
    pub http_proxy: Option<String>,
    pub https_proxy: Option<String>,
    pub no_proxy: Option<String>,
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            mode: ProxyMode::Auto,
            http_proxy: None,
            https_proxy: None,
            no_proxy: None,
        }
    }
}

fn default_npm_registry() -> String {
    "https://registry.npmjs.org".to_string()
}

/// Download source configuration with proxy and harness source preferences.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DownloadSourceConfig {
    pub version: u32,
    pub npm_registry: String,
    pub dsh_mirror: Option<String>,
    pub proxy: ProxyConfig,
    pub prefer_offline: bool,
    pub source_mode: DownloadSourceMode,
    pub version_source: HarnessSourceMode,
    pub opencode_version_source: HarnessSourceMode,
    pub opencode_isolated_session_db: bool,
}

impl Default for DownloadSourceConfig {
    fn default() -> Self {
        Self {
            version: 1,
            npm_registry: default_npm_registry(),
            dsh_mirror: None,
            proxy: ProxyConfig::default(),
            prefer_offline: true,
            source_mode: DownloadSourceMode::Auto,
            version_source: HarnessSourceMode::Auto,
            opencode_version_source: HarnessSourceMode::Auto,
            opencode_isolated_session_db: false,
        }
    }
}

/// Effective (redacted) proxy resolved by the server.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DownloadSourceProxyHealth {
    pub endpoint: Option<String>,
    pub auto_fallback: bool,
}

/// Response of `GET /api/v1/source/status`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DownloadSourceStatus {
    pub config: DownloadSourceConfig,
    pub proxy_effective: DownloadSourceProxyHealth,
}

/// Probe failure classification; UI maps this to localized copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceProbeErrorKind {
    ProxyUnreachable,
    Network,
    Http,
    Unknown,
}

/// Result of `POST /api/v1/source/test`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SourceTestResult {
    pub reachable: bool,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
    pub error_kind: Option<SourceProbeErrorKind>,
    pub proxy: Option<String>,
    pub http_status: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceTestRequest {
    pub url: String,
}

// ---------------------------------------------------------------------------
// Harness version management DTOs (R6b)
// ---------------------------------------------------------------------------

/// Response of harness `version-status` routes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessVersionStatus {
    pub current_selected: Option<String>,
    pub installed: Vec<String>,
    pub latest_available: Option<String>,
    pub has_update: bool,
    pub prerelease_available: Option<String>,
    pub has_prerelease_update: bool,
    pub prerelease_unknown: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessVersionInfo {
    pub version: String,
    pub published_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessVersionCatalog {
    pub stable: Vec<HarnessVersionInfo>,
    pub prerelease: Vec<HarnessVersionInfo>,
    pub latest_stable: Option<String>,
    pub latest_prerelease: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HarnessTaskPhase {
    #[default]
    Preparing,
    Installing,
    Removing,
    Finalizing,
}

/// Snapshot of the active harness version task.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessVersionTask {
    pub kind: String,
    pub version: String,
    pub phase: HarnessTaskPhase,
    pub percent: Option<u8>,
    pub done: u64,
    pub total: u64,
    pub cancellable: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessVersionTaskResponse {
    pub task: Option<HarnessVersionTask>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessSystemInfo {
    pub path: String,
    pub version: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessRunningInfo {
    pub url: String,
    pub port: u16,
    pub managed: bool,
    pub version: Option<String>,
    pub source: String,
}

/// Resolution of each mode ignoring runtime state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessResolvedSources {
    pub auto: HarnessEffectiveSource,
    pub system: HarnessEffectiveSource,
    pub host: HarnessEffectiveSource,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessVersionSourceInfo {
    pub mode: HarnessSourceMode,
    pub effective: HarnessEffectiveSource,
    pub resolved_by_mode: HarnessResolvedSources,
    pub host_version: Option<String>,
}

/// Shared source status returned for both DSH and OpenCode.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessSourceStatus {
    pub system: Option<HarnessSystemInfo>,
    pub running: Option<HarnessRunningInfo>,
    pub starting: bool,
    pub version_source: HarnessVersionSourceInfo,
    pub config: DownloadSourceConfig,
    pub proxy_effective: Option<DownloadSourceProxyHealth>,
    pub isolated_session_db: Option<bool>,
}

/// Atomic settings snapshot (`source-status` + `version-status` + catalog legs).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessSettingsSnapshot {
    pub source_status: Option<HarnessSourceStatus>,
    pub version_status: Option<HarnessVersionStatus>,
    pub catalog: Option<HarnessVersionCatalog>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessInstallVersionRequest {
    pub version: String,
    pub select: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessVersionRequest {
    pub version: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HarnessVersionSourceRequest {
    pub mode: HarnessSourceMode,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OpencodeIsolatedSessionDbRequest {
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OpencodeIsolatedSessionDbState {
    pub enabled: bool,
}

// ---------------------------------------------------------------------------
// Storage status and default-browser DTOs (R8b)
// ---------------------------------------------------------------------------

/// Storage layout mode reported by `/api/v1/storage/status`. The new data
/// layout is always one unified root in this build; per-category relocation is
/// reported only as an unsupported/omitted capability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageMode {
    #[default]
    Unified,
    PerCategory,
}

impl StorageMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unified => "unified",
            Self::PerCategory => "per_category",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "unified" => Some(Self::Unified),
            "per_category" => Some(Self::PerCategory),
            _ => None,
        }
    }
}

/// One real data category scanned under the data/log roots.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageCategoryStatus {
    pub key: String,
    pub path: String,
    pub exists: bool,
    pub bytes: u64,
    pub file_count: u64,
    #[serde(default)]
    pub foreign_files: Vec<String>,
    #[serde(default)]
    pub immutable: bool,
}

/// Legacy storage category that does not exist in the new data layout.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageOmittedCategory {
    pub key: String,
    pub reason: String,
}

/// Read-only resolved path for one external tool/harness dependency.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageToolPath {
    pub key: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub detected: bool,
}

/// Response of `GET /api/v1/storage/status`. Purely read-only in this slice;
/// no migration or path mutation endpoints exist yet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStatus {
    pub mode: StorageMode,
    pub root: String,
    pub default_root: String,
    pub data_dir: String,
    pub log_dir: String,
    pub read_only: bool,
    #[serde(default)]
    pub categories: Vec<StorageCategoryStatus>,
    #[serde(default)]
    pub omitted_categories: Vec<StorageOmittedCategory>,
    #[serde(default)]
    pub tool_paths: Vec<StorageToolPath>,
}

/// Windows default-browser association snapshot. Non-Windows platforms
/// report `supported: false` instead of faking association state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultBrowserStatus {
    pub supported: bool,
    pub is_default: bool,
    pub http_default: bool,
    pub https_default: bool,
    pub html_default: bool,
}

impl DefaultBrowserStatus {
    /// Explicit unsupported status for platforms without default-browser takeover.
    pub fn unsupported() -> Self {
        Self {
            supported: false,
            is_default: false,
            http_default: false,
            https_default: false,
            html_default: false,
        }
    }
}

// ---------------------------------------------------------------------------
// DSH runtime DTOs (R6c)
// ---------------------------------------------------------------------------

/// One process holding the DSH default port.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DshPortOccupant {
    pub pid: u32,
    pub name: String,
    pub cmdline: String,
    pub is_dsh: bool,
}

/// Occupant payload returned by `POST /api/v1/dsh/open` on port conflict.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DshPortOccupiedInfo {
    pub port: u16,
    pub processes: Vec<DshPortOccupant>,
}

/// `POST /api/v1/dsh/open` request (empty body means `force = false`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DshOpenRequest {
    pub force: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DshOpenStatus {
    #[default]
    Opened,
    PortOccupied,
}

/// `POST /api/v1/dsh/open` response.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DshOpenResponse {
    pub status: DshOpenStatus,
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub occupant: Option<DshPortOccupiedInfo>,
}

/// `POST /api/v1/dsh/restart` request.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DshRestartRequest {
    pub force: bool,
}

/// `POST /api/v1/dsh/restart` response.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DshRestartResponse {
    pub restarted: bool,
    pub url: Option<String>,
}

/// `GET /api/v1/dsh/running` response.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DshRunningResponse {
    pub running: Option<HarnessRunningInfo>,
    pub starting: bool,
    pub url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_source_dtos_use_camel_case_and_defaults() {
        let config = DownloadSourceConfig::default();
        assert_eq!(config.npm_registry, "https://registry.npmjs.org");
        assert_eq!(config.source_mode, DownloadSourceMode::Auto);
        assert_eq!(config.version_source, HarnessSourceMode::Auto);
        assert!(!config.opencode_isolated_session_db);
        let value = serde_json::to_value(&config).unwrap();
        assert_eq!(value["npmRegistry"], "https://registry.npmjs.org");
        assert_eq!(value["sourceMode"], "auto");
        assert_eq!(value["proxy"]["mode"], "auto");
        assert_eq!(value["opencodeIsolatedSessionDb"], false);
        let parsed: DownloadSourceConfig =
            serde_json::from_value(serde_json::json!({"npmRegistry": "http://127.0.0.1:1"}))
                .unwrap();
        assert_eq!(parsed.npm_registry, "http://127.0.0.1:1");
        assert_eq!(parsed.proxy.mode, ProxyMode::Auto);
    }

    #[test]
    fn source_test_result_uses_camel_case_fields() {
        let result = SourceTestResult {
            reachable: false,
            latency_ms: None,
            error: Some("boom".into()),
            error_kind: Some(SourceProbeErrorKind::ProxyUnreachable),
            proxy: Some("http://127.0.0.1:1".into()),
            http_status: Some(503),
        };
        let value = serde_json::to_value(&result).unwrap();
        assert_eq!(value["errorKind"], "proxy_unreachable");
        assert_eq!(value["httpStatus"], 503);
        assert!(value.get("latencyMs").is_some());
    }

    #[test]
    fn harness_dtos_roundtrip_with_defaults() {
        let status: HarnessVersionStatus =
            serde_json::from_value(serde_json::json!({"hasUpdate": true})).unwrap();
        assert!(status.has_update);
        assert!(status.installed.is_empty());
        let task: HarnessVersionTask =
            serde_json::from_value(serde_json::json!({"kind": "dsh-install"})).unwrap();
        assert_eq!(task.phase, HarnessTaskPhase::Preparing);
        let snapshot = HarnessSettingsSnapshot::default();
        assert!(snapshot.source_status.is_none());
        assert_eq!(
            serde_json::to_value(HarnessSourceMode::Host).unwrap(),
            "host"
        );
    }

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
    fn ui_state_plugins_section_is_defaults_compatible_and_round_trips() {
        let legacy: UiState = serde_json::from_value(serde_json::json!({
            "revision": 3,
            "shell": {"leftCollapsed": true}
        }))
        .unwrap();
        assert_eq!(legacy.revision, 3);
        assert!(legacy.plugins.is_none());
        assert_eq!(UiState::default(), UiState::default());

        let state = UiState {
            revision: 4,
            shell: None,
            browser: Default::default(),
            plugins: Some(serde_json::json!({
                "navigatorMode": "search",
                "categories": [{"id": "cat-1", "name": "Work", "parent": null}]
            })),
        };
        let value = serde_json::to_value(&state).unwrap();
        assert_eq!(value["plugins"]["navigatorMode"], "search");
        let back: UiState = serde_json::from_value(value).unwrap();
        assert_eq!(back, state);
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
    fn r8b_preferences_storage_and_default_browser_dtos_round_trip() {
        let mut prefs = Preferences::default();
        assert!(prefs.browser_share_profile);
        assert_eq!(
            prefs.browser_default_open_location,
            BrowserDefaultOpenLocation::Center
        );
        assert!(!prefs.browser_suspend_whitelist_enabled);
        assert!(prefs.browser_suspend_whitelist.is_empty());
        assert_eq!(prefs.download_mode, BrowserDownloadMode::Auto);
        assert_eq!(prefs.download_default_dir, None);
        assert!(!prefs.migrate_tracked_on_change);
        prefs
            .browser_suspend_whitelist
            .push("https://example.com".into());
        prefs.download_default_dir = Some("C:/downloads".into());
        prefs.migrate_tracked_on_change = true;
        let value = serde_json::to_value(&prefs).unwrap();
        assert_eq!(value["browserShareProfile"], true);
        assert_eq!(value["browserDefaultOpenLocation"], "center");
        assert_eq!(value["browserSuspendWhitelist"][0], "https://example.com");
        assert_eq!(value["downloadMode"], "auto");
        assert_eq!(value["downloadDefaultDir"], "C:/downloads");
        assert_eq!(value["migrateTrackedOnChange"], true);
        let back: Preferences = serde_json::from_value(value).unwrap();
        assert_eq!(back, prefs);
        let legacy: Preferences =
            serde_json::from_value(serde_json::json!({"themeMode": "dark"})).unwrap();
        assert!(legacy.browser_share_profile);
        assert_eq!(legacy.browser_inactive_tab_suspend_ms, 900_000);

        assert_eq!(
            normalize_origin("https://Docs.Example.com:443/a?b=1"),
            Some("https://docs.example.com".into())
        );
        assert_eq!(
            normalize_origin("http://127.0.0.1:3080"),
            Some("http://127.0.0.1:3080".into())
        );
        assert_eq!(normalize_origin("ftp://example.com"), None);
        assert_eq!(normalize_origin("https://"), None);
        assert_eq!(normalize_origin("https://user@example.com"), None);
        assert_eq!(
            normalize_origin_list(&[
                "https://a.example.com/x".into(),
                "https://a.example.com".into(),
                "bad".into()
            ]),
            vec!["https://a.example.com"]
        );
        let dir = std::env::temp_dir().join("adlo-protocol-downloads");
        assert_eq!(
            normalize_download_dir(&dir.to_string_lossy()).unwrap(),
            Some(dir.to_string_lossy().into_owned())
        );
        assert_eq!(normalize_download_dir("   ").unwrap(), None);
        assert!(normalize_download_dir("relative/dir").is_err());

        let status = StorageStatus {
            mode: StorageMode::Unified,
            root: "E:/adlo".into(),
            default_root: "E:/adlo".into(),
            data_dir: "E:/adlo".into(),
            log_dir: "E:/adlo/logs".into(),
            read_only: true,
            categories: vec![StorageCategoryStatus {
                key: "clipboard".into(),
                path: "E:/adlo/clipboard".into(),
                exists: true,
                bytes: 12,
                file_count: 1,
                foreign_files: vec!["note.txt".into()],
                immutable: false,
            }],
            omitted_categories: vec![StorageOmittedCategory {
                key: "database".into(),
                reason: "not present".into(),
            }],
            tool_paths: vec![StorageToolPath {
                key: "node".into(),
                path: Some("C:/node/node.exe".into()),
                version: Some("24.22.1".into()),
                source: Some("host".into()),
                detected: true,
            }],
        };
        let wire = serde_json::to_value(&status).unwrap();
        assert_eq!(wire["mode"], "unified");
        assert_eq!(wire["readOnly"], true);
        assert_eq!(wire["categories"][0]["fileCount"], 1);
        assert_eq!(wire["categories"][0]["foreignFiles"][0], "note.txt");
        assert_eq!(wire["omittedCategories"][0]["key"], "database");
        assert_eq!(wire["toolPaths"][0]["detected"], true);
        let back: StorageStatus = serde_json::from_value(wire).unwrap();
        assert_eq!(back, status);

        let browser = DefaultBrowserStatus {
            supported: true,
            is_default: false,
            http_default: true,
            https_default: false,
            html_default: false,
        };
        let wire = serde_json::to_value(&browser).unwrap();
        assert_eq!(wire["httpDefault"], true);
        assert_eq!(wire["isDefault"], false);
        assert_eq!(
            DefaultBrowserStatus::unsupported(),
            DefaultBrowserStatus {
                supported: false,
                is_default: false,
                http_default: false,
                https_default: false,
                html_default: false,
            }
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

        let pointer: BrowserPointerInput = serde_json::from_value(serde_json::json!({
            "tabId": "browser-1",
            "action": "down",
            "x": 12.5,
            "y": 20.0,
            "button": "right",
            "modifiers": { "ctrl": true, "shift": false, "alt": true, "super": true },
            "clickCount": 2
        }))
        .unwrap();
        assert_eq!(pointer.action, BrowserPointerAction::Down);
        assert_eq!(pointer.button, BrowserPointerButton::Right);
        assert_eq!(pointer.click_count, 2);
        assert!(pointer.modifiers.ctrl && pointer.modifiers.alt && pointer.modifiers.super_key);
        assert!(!pointer.modifiers.shift);
        let pointer_default: BrowserPointerInput =
            serde_json::from_value(serde_json::json!({ "tabId": "browser-1" })).unwrap();
        assert_eq!(pointer_default.action, BrowserPointerAction::Move);
        assert_eq!(pointer_default.button, BrowserPointerButton::Left);
        assert_eq!(pointer_default.click_count, 1);
        let pointer_value = serde_json::to_value(BrowserPointerInput {
            tab_id: "browser-1".into(),
            action: BrowserPointerAction::Up,
            x: 1.0,
            y: 2.0,
            button: BrowserPointerButton::Middle,
            modifiers: BrowserModifiers {
                super_key: true,
                ..BrowserModifiers::default()
            },
            click_count: 3,
        })
        .unwrap();
        assert_eq!(pointer_value["tabId"], "browser-1");
        assert_eq!(pointer_value["action"], "up");
        assert_eq!(pointer_value["button"], "middle");
        assert_eq!(pointer_value["modifiers"]["super"], true);
        assert_eq!(pointer_value["clickCount"], 3);

        let wheel: BrowserWheelInput = serde_json::from_value(serde_json::json!({
            "tabId": "browser-1",
            "x": 10.0,
            "y": 12.0,
            "deltaX": -4.0,
            "deltaY": 24.0,
            "modifiers": { "alt": true }
        }))
        .unwrap();
        assert_eq!(wheel.delta_x, -4.0);
        assert_eq!(wheel.delta_y, 24.0);
        assert!(wheel.modifiers.alt);

        let key: BrowserKeyInput = serde_json::from_value(serde_json::json!({
            "tabId": "browser-1",
            "action": "press",
            "key": "a",
            "text": "A",
            "modifiers": { "shift": true },
            "repeat": true
        }))
        .unwrap();
        assert_eq!(key.action, BrowserKeyAction::Press);
        assert_eq!(key.text.as_deref(), Some("A"));
        assert!(key.repeat);
        let char_key: BrowserKeyInput = serde_json::from_value(serde_json::json!({
            "tabId": "browser-1",
            "action": "char",
            "text": "x"
        }))
        .unwrap();
        assert_eq!(char_key.action, BrowserKeyAction::Text);
        let key_value = serde_json::to_value(BrowserKeyInput {
            tab_id: "browser-1".into(),
            action: BrowserKeyAction::Release,
            key: "enter".into(),
            text: None,
            modifiers: BrowserModifiers::default(),
            repeat: false,
        })
        .unwrap();
        assert_eq!(key_value["action"], "release");
        assert!(key_value.get("text").is_none());

        let ime: BrowserImeInput = serde_json::from_value(serde_json::json!({
            "tabId": "browser-1",
            "action": "update",
            "text": "ni"
        }))
        .unwrap();
        assert_eq!(ime.action, BrowserImeAction::Update);
        assert_eq!(ime.text, "ni");
        assert_eq!(
            serde_json::to_value(BrowserImeInput {
                tab_id: "browser-1".into(),
                action: BrowserImeAction::Cancel,
                text: String::new(),
            })
            .unwrap()["action"],
            "cancel"
        );

        let focus: BrowserFocusInput =
            serde_json::from_value(serde_json::json!({ "tabId": "browser-1" })).unwrap();
        assert!(focus.focused, "older focus requests default to focused");
        let blur: BrowserFocusInput = serde_json::from_value(serde_json::json!({
            "tabId": "browser-1",
            "focused": false
        }))
        .unwrap();
        assert!(!blur.focused);
        assert_eq!(
            serde_json::to_value(BrowserFocusInput {
                tab_id: "browser-1".into(),
                focused: false,
            })
            .unwrap()["focused"],
            false
        );
    }

    #[test]
    fn browser_download_dtos_round_trip_camel_case_with_defaults() {
        let record = BrowserDownloadRecord {
            id: "file_1".into(),
            tab_id: Some("browser-1".into()),
            url: "https://example.test/a.bin".into(),
            filename: "a.bin".into(),
            path: "C:/Downloads/a.bin".into(),
            received_bytes: 4,
            total_bytes: Some(8),
            state: BrowserDownloadState::InProgress,
            started_at: 100,
            completed_at: None,
            error: None,
            can_resume: true,
            paused: false,
            from_default_path: true,
            file_exists: true,
            mime_type: Some("application/octet-stream".into()),
            etag: Some("etag-1".into()),
            last_modified: None,
        };
        let value = serde_json::to_value(&record).unwrap();
        assert_eq!(value["id"], "file_1");
        assert_eq!(value["tabId"], "browser-1");
        assert_eq!(value["receivedBytes"], 4);
        assert_eq!(value["totalBytes"], 8);
        assert_eq!(value["state"], "inProgress");
        assert_eq!(value["startedAt"], 100);
        assert_eq!(value["canResume"], true);
        assert_eq!(value["paused"], false);
        assert_eq!(value["fromDefaultPath"], true);
        assert_eq!(value["fileExists"], true);
        assert_eq!(value["mimeType"], "application/octet-stream");
        assert_eq!(value["etag"], "etag-1");
        assert!(value.get("completedAt").is_none());
        assert!(value.get("error").is_none());
        assert!(value.get("lastModified").is_none());
        assert_eq!(
            serde_json::from_value::<BrowserDownloadRecord>(value).unwrap(),
            record
        );

        for (wire, state) in [
            ("inProgress", BrowserDownloadState::InProgress),
            ("completed", BrowserDownloadState::Completed),
            ("failed", BrowserDownloadState::Failed),
            ("paused", BrowserDownloadState::Paused),
            ("canceled", BrowserDownloadState::Canceled),
        ] {
            let parsed: BrowserDownloadState =
                serde_json::from_value(serde_json::json!(wire)).unwrap();
            assert_eq!(parsed, state, "{wire}");
            assert_eq!(serde_json::to_value(state).unwrap(), wire);
        }

        let settings: BrowserDownloadSettings = serde_json::from_value(serde_json::json!({
            "defaultDir": "C:/Downloads"
        }))
        .unwrap();
        assert_eq!(settings.mode, BrowserDownloadMode::Auto);
        assert_eq!(settings.default_dir, "C:/Downloads");
        assert!(!settings.migrate_tracked_on_change);
        let value = serde_json::to_value(BrowserDownloadSettings {
            mode: BrowserDownloadMode::Ask,
            default_dir: "C:/Downloads".into(),
            migrate_tracked_on_change: true,
        })
        .unwrap();
        assert_eq!(value["mode"], "ask");
        assert_eq!(value["defaultDir"], "C:/Downloads");
        assert_eq!(value["migrateTrackedOnChange"], true);

        let request: BrowserDownloadSettingsRequest = serde_json::from_value(
            serde_json::json!({"mode": "ask", "defaultDir": "D:/dl", "migrateTrackedOnChange": true}),
        )
        .unwrap();
        assert_eq!(request.mode, Some(BrowserDownloadMode::Ask));
        assert_eq!(request.default_dir.as_deref(), Some("D:/dl"));
        assert_eq!(request.migrate_tracked_on_change, Some(true));

        let id_request: BrowserDownloadRequest =
            serde_json::from_value(serde_json::json!({"id": "file_1"})).unwrap();
        assert_eq!(id_request.id, "file_1");

        let redownload: BrowserDownloadRedownloadRequest =
            serde_json::from_value(serde_json::json!({"id": "file_1", "tabId": "browser-1"}))
                .unwrap();
        assert_eq!(redownload.id, "file_1");
        assert_eq!(redownload.tab_id.as_deref(), Some("browser-1"));

        let changed = serde_json::to_value(BrowserDownloadsChanged {
            downloads: vec![record],
        })
        .unwrap();
        assert_eq!(changed["downloads"][0]["id"], "file_1");
    }

    #[test]
    fn browser_landing_dtos_round_trip_and_sanitize_invalid_entries() {
        let shortcut = BrowserShortcut {
            id: "shortcut-1".into(),
            name: "Docs".into(),
            url: "https://example.test/docs".into(),
            icon: None,
            sort_order: 1,
            created_at: 10,
        };
        let value = serde_json::to_value(&shortcut).unwrap();
        assert_eq!(value["sortOrder"], 1);
        assert_eq!(value["createdAt"], 10);
        assert!(value.get("icon").is_none());
        assert_eq!(
            serde_json::from_value::<BrowserShortcut>(value).unwrap(),
            shortcut
        );

        let background = BrowserBackgroundConfig {
            mode: BrowserBackgroundMode::Image,
            fit: BrowserBackgroundFit::Repeat,
            asset_path: Some("C:/bg.png".into()),
            file_name: Some("bg.png".into()),
            adjust: Some(BrowserBackgroundAdjust::default()),
            ..BrowserBackgroundConfig::default()
        };
        let value = serde_json::to_value(&background).unwrap();
        assert_eq!(value["mode"], "image");
        assert_eq!(value["fit"], "repeat");
        assert_eq!(value["assetPath"], "C:/bg.png");
        assert_eq!(value["adjust"]["scale"], 1.0);
        assert!(value.get("volume").is_none());
        assert_eq!(
            serde_json::from_value::<BrowserBackgroundConfig>(value).unwrap(),
            background
        );

        let defaults = BrowserLandingSettings::default();
        assert_eq!(defaults.configured_ports, BROWSER_DEFAULT_PORTS);
        assert_eq!(
            serde_json::from_value::<BrowserLandingSettings>(serde_json::json!({})).unwrap(),
            defaults
        );
        let ui: UiState = serde_json::from_value(serde_json::json!({
            "revision": 2,
            "shell": null
        }))
        .unwrap();
        assert_eq!(ui.browser, BrowserLandingSettings::default());

        let dirty = BrowserLandingSettings {
            shortcuts: vec![
                BrowserShortcut {
                    id: " ok ".into(),
                    name: " Docs ".into(),
                    url: " https://example.test ".into(),
                    icon: Some("  ".into()),
                    sort_order: 2,
                    created_at: 1,
                },
                BrowserShortcut {
                    id: "ok".into(),
                    name: "Duplicate".into(),
                    url: "https://dup.test".into(),
                    icon: None,
                    sort_order: 3,
                    created_at: 2,
                },
                BrowserShortcut {
                    id: "bad-url".into(),
                    name: "Bad".into(),
                    url: "javascript:alert(1)".into(),
                    icon: None,
                    sort_order: 1,
                    created_at: 3,
                },
                BrowserShortcut {
                    id: "empty-name".into(),
                    name: "   ".into(),
                    url: "https://empty.test".into(),
                    icon: None,
                    sort_order: 0,
                    created_at: 4,
                },
            ],
            local_ports: vec![
                BrowserLocalPort {
                    id: "p1".into(),
                    host: " localhost ".into(),
                    port: 3000,
                    label: Some(" API ".into()),
                    is_auto_discovered: false,
                    healthy: true,
                    last_alive_at: 5,
                    sort_order: 1,
                },
                BrowserLocalPort {
                    id: "p2".into(),
                    host: "".into(),
                    port: 3001,
                    label: None,
                    is_auto_discovered: false,
                    healthy: true,
                    last_alive_at: 1,
                    sort_order: 2,
                },
                BrowserLocalPort {
                    id: "p3".into(),
                    host: "localhost".into(),
                    port: 0,
                    label: None,
                    is_auto_discovered: true,
                    healthy: true,
                    last_alive_at: 2,
                    sort_order: 3,
                },
                BrowserLocalPort {
                    id: "p1".into(),
                    host: "127.0.0.1".into(),
                    port: 4000,
                    label: None,
                    is_auto_discovered: false,
                    healthy: false,
                    last_alive_at: 3,
                    sort_order: 4,
                },
                BrowserLocalPort {
                    id: "p4".into(),
                    host: "localhost".into(),
                    port: 3000,
                    label: None,
                    is_auto_discovered: true,
                    healthy: true,
                    last_alive_at: 4,
                    sort_order: 0,
                },
            ],
            background: BrowserBackgroundConfig {
                mode: BrowserBackgroundMode::Video,
                fit: BrowserBackgroundFit::Repeat,
                asset_path: Some("  ".into()),
                asset_id: Some(" id ".into()),
                file_name: Some(" clip.mp4 ".into()),
                volume: Some(4.0),
                muted: Some(true),
                adjust: Some(BrowserBackgroundAdjust {
                    scale: 99.0,
                    offset_x: -100.0,
                    offset_y: 100.0,
                }),
            },
            configured_ports: vec![8080, 0, 3000, 8080, 3001],
        }
        .sanitized();
        assert_eq!(dirty.shortcuts.len(), 1);
        assert_eq!(dirty.shortcuts[0].id, "ok");
        assert_eq!(dirty.shortcuts[0].name, "Docs");
        assert_eq!(dirty.shortcuts[0].url, "https://example.test");
        assert_eq!(dirty.shortcuts[0].icon, None);
        assert_eq!(dirty.local_ports.len(), 1);
        assert_eq!(dirty.local_ports[0].host, "localhost");
        assert_eq!(dirty.local_ports[0].label.as_deref(), Some("API"));
        assert_eq!(dirty.configured_ports, vec![3000, 3001, 8080]);
        assert_eq!(dirty.background.mode, BrowserBackgroundMode::Video);
        assert_eq!(dirty.background.fit, BrowserBackgroundFit::Cover);
        assert_eq!(dirty.background.asset_path, None);
        assert_eq!(dirty.background.asset_id.as_deref(), Some("id"));
        assert_eq!(dirty.background.file_name.as_deref(), Some("clip.mp4"));
        assert_eq!(dirty.background.volume, Some(1.0));
        let adjust = dirty.background.adjust.unwrap();
        assert_eq!(adjust.scale, 5.0);
        assert_eq!(adjust.offset_x, -50.0);
        assert_eq!(adjust.offset_y, 50.0);
    }

    #[test]
    fn browser_url_normalization_and_port_dtos_round_trip() {
        assert_eq!(
            normalize_browser_url(" example.com ").unwrap(),
            "https://example.com"
        );
        assert_eq!(
            normalize_browser_url("http://localhost:3000/app").unwrap(),
            "http://localhost:3000/app"
        );
        assert!(normalize_browser_url("").is_err());
        assert!(normalize_browser_url("has space.test").is_err());
        assert!(normalize_browser_url("ftp://example.com").is_err());
        assert!(normalize_browser_url("https://").is_err());
        assert!(normalize_browser_url("https:///path").is_err());

        let details = BrowserPortDetails {
            port: 3000,
            is_open: true,
            protocol: "TCP".into(),
            local_address: "127.0.0.1:3000".into(),
            processes: vec![BrowserPortProcess {
                pid: 42,
                name: "node.exe".into(),
                command: String::new(),
            }],
            process_error: None,
        };
        let value = serde_json::to_value(&details).unwrap();
        assert_eq!(value["isOpen"], true);
        assert_eq!(value["localAddress"], "127.0.0.1:3000");
        assert_eq!(value["processes"][0]["pid"], 42);
        assert!(value.get("processError").is_none());
        assert_eq!(
            serde_json::from_value::<BrowserPortDetails>(value.clone()).unwrap(),
            details
        );

        let scan = BrowserPortScanResponse {
            ports: vec![BrowserPortScanEntry {
                port: 3000,
                is_open: true,
                healthy: true,
                response_time_ms: 3,
                host: "localhost".into(),
                protocol: "TCP".into(),
                local_address: "127.0.0.1:3000".into(),
                processes: details.processes.clone(),
                process_error: None,
            }],
        };
        let value = serde_json::to_value(&scan).unwrap();
        assert_eq!(value["ports"][0]["responseTimeMs"], 3);
        assert_eq!(value["ports"][0]["healthy"], true);
        assert_eq!(value["ports"][0]["isOpen"], true);
        assert_eq!(
            serde_json::from_value::<BrowserPortScanResponse>(value).unwrap(),
            scan
        );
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
