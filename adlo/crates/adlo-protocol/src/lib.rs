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
        }
    }
}

/// A terminal color carried by SGR: an index into the 256-color Ghostty
/// palette, an explicit sRGB triple, or omitted for the default color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TerminalColor {
    Indexed { index: u8 },
    Rgb { r: u8, g: u8, b: u8 },
}

/// One styled run in a terminal row. `start` and `length` are character
/// columns (not UTF-8 bytes); the UI maps them onto the row text.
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
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub inverse: bool,
}

/// SGR runs for one terminal row; an empty run list is a default-styled row.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalStyledLine {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<TerminalStyleRun>,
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
