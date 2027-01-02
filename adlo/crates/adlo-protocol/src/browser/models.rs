use super::*;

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
    /// Real site favicon as a bounded `data:image/png;base64,...` data URL.
    /// Absent until the adapter fetches and validates a real image; never a
    /// placeholder data URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favicon: Option<String>,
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
            favicon: None,
        }
    }
}

/// A bookmark URL/title snapshot in the global bookmark index.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserBookmarkIndexEntry {
    pub url: String,
    pub title: String,
}

/// One bookmark entry stored inside a folder or workspace.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserBookmarkEntry {
    pub id: String,
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub added_at: i64,
    #[serde(default)]
    pub last_modified_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_tab_id: Option<String>,
}

/// A custom or workspace-scoped bookmark folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserBookmarkFolder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub is_user_created: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    /// `workspace` or `folder`; absent for top-level custom folders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_type: Option<String>,
    #[serde(default)]
    pub entries: Vec<BrowserBookmarkEntry>,
}

/// Snapshot returned by bookmark/folder routes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserBookmarksSnapshot {
    #[serde(default)]
    pub bookmarks: Vec<BrowserBookmarkIndexEntry>,
    #[serde(default)]
    pub folders: Vec<BrowserBookmarkFolder>,
    #[serde(default)]
    pub workspace_bookmarks: BTreeMap<String, Vec<BrowserBookmarkEntry>>,
}

/// `POST /api/v1/browser/bookmarks/add`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserAddBookmarkRequest {
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_folder_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_tab_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_uri: Option<String>,
}

/// `POST /api/v1/browser/bookmarks/toggle`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserToggleBookmarkRequest {
    pub url: String,
    #[serde(default)]
    pub title: String,
}

/// `POST /api/v1/browser/bookmarks/update`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserUpdateBookmarkRequest {
    pub id: String,
    pub url: String,
    pub title: String,
}

/// `POST /api/v1/browser/bookmarks/remove`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserRemoveBookmarkRequest {
    pub id: String,
    #[serde(default)]
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<String>,
}

/// `POST /api/v1/browser/bookmarks/remove-url`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserRemoveBookmarkUrlRequest {
    pub url: String,
}

/// `POST /api/v1/browser/folders/create`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserCreateFolderRequest {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_type: Option<String>,
}

/// `POST /api/v1/browser/folders/update`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserUpdateFolderRequest {
    pub id: String,
    pub name: String,
}

/// `POST /api/v1/browser/folders/delete`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDeleteFolderRequest {
    pub id: String,
}

/// `POST /api/v1/browser/tabs/reorder`: complete ordered tab id list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserReorderTabsRequest {
    pub ids: Vec<String>,
}

/// `POST /api/v1/browser/bookmarks/move`: drag reorder/move for bookmarks and
/// folders. `kind` is `bookmark` or `folder`; `zone` is `before`, `middle` or
/// `after`. Dropping on a folder with `middle` nests into it; `before`/`after`
/// on a folder moves a bookmark to the folder edge.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserMoveBookmarkRequest {
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    #[serde(default)]
    pub zone: String,
}

/// One history entry; newest first in every response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserHistoryEntry {
    pub id: String,
    pub url: String,
    pub title: String,
    pub visited_at: i64,
}

/// Response for history list and mutation routes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserHistoryResponse {
    #[serde(default)]
    pub entries: Vec<BrowserHistoryEntry>,
    #[serde(default)]
    pub total: usize,
    #[serde(default = "default_history_retention_days")]
    pub retention_days: i64,
    #[serde(default = "default_history_max_entries")]
    pub max_entries: usize,
}

/// Optional `?query=` filter for `GET /api/v1/browser/history`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserHistoryQuery {
    #[serde(default)]
    pub query: Option<String>,
}

/// `POST /api/v1/browser/history/record`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserHistoryRecordRequest {
    pub url: String,
    #[serde(default)]
    pub title: String,
}

/// `POST /api/v1/browser/history/title`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserHistoryTitleRequest {
    pub url: String,
    pub title: String,
}

/// `POST /api/v1/browser/history/url`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserHistoryUrlRequest {
    pub old_url: String,
    pub new_url: String,
}

/// `POST /api/v1/browser/history/delete`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserHistoryDeleteRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// `label` (clear all), `year` (`YYYY`), `month` (`YYYY-MM`), `day` (`YYYY-MM-DD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// A search engine definition persisted by the server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSearchEngine {
    pub id: String,
    pub name: String,
    pub url_template: String,
    #[serde(default)]
    pub is_built_in: bool,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favicon_url: Option<String>,
}

/// Snapshot returned by search-engine routes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSearchEnginesSnapshot {
    #[serde(default)]
    pub engines: Vec<BrowserSearchEngine>,
    #[serde(default)]
    pub default_engine_id: String,
}

/// `POST /api/v1/browser/search-engines/select`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSearchEngineSelectRequest {
    pub id: String,
}

/// `POST /api/v1/browser/search-engines/save`. Absent `id` creates a custom engine.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSearchEngineSaveRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub name: String,
    pub url_template: String,
}

/// `POST /api/v1/browser/search-engines/delete`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSearchEngineDeleteRequest {
    pub id: String,
}

/// `POST /api/v1/browser/bookmarks/import`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserBookmarksImportRequest {
    pub html: String,
}

/// Result of importing Netscape bookmark HTML.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserBookmarksImportResponse {
    pub snapshot: BrowserBookmarksSnapshot,
    #[serde(default)]
    pub imported: usize,
    #[serde(default)]
    pub skipped: usize,
    #[serde(default)]
    pub invalid: usize,
    #[serde(default)]
    pub folders_created: usize,
}

/// `GET /api/v1/browser/bookmarks/export` response.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserBookmarksExportResponse {
    pub html: String,
}
