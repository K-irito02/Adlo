//! R5d browser data contracts: bookmarks/folders, history, search engines and
//! pure address/search-query helpers shared by the server and the Rune UI.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use url::Url;

/// History retention window (days). Matches the legacy UI handbook baseline.
pub const BROWSER_HISTORY_RETENTION_DAYS: i64 = 180;
/// History entry cap after retention filtering.
pub const BROWSER_HISTORY_MAX_ENTRIES: usize = 1000;
/// Same-document SPA navigation coalescing window (milliseconds).
pub const BROWSER_HISTORY_COALESCE_WINDOW_MS: i64 = 2000;
/// Maximum accepted Netscape bookmark import payload.
pub const BROWSER_BOOKMARK_IMPORT_LIMIT_BYTES: usize = 10 * 1024 * 1024;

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

fn default_history_retention_days() -> i64 {
    BROWSER_HISTORY_RETENTION_DAYS
}

fn default_history_max_entries() -> usize {
    BROWSER_HISTORY_MAX_ENTRIES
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

/// Transfer node used by the Netscape HTML parser/encoder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserBookmarkTransferNode {
    Bookmark {
        url: String,
        title: String,
        added_at: i64,
        last_modified_at: i64,
        icon: Option<String>,
    },
    Folder {
        name: String,
        children: Vec<BrowserBookmarkTransferNode>,
    },
}

/// Built-in engines in legacy display order (Google is the initial default).
pub fn builtin_search_engines() -> Vec<BrowserSearchEngine> {
    const SPECS: [(&str, &str, &str, &str); 7] = [
        (
            "google",
            "Google",
            "https://www.google.com/search?q=%s",
            "/search-engines/google.ico",
        ),
        (
            "bing",
            "Bing",
            "https://www.bing.com/search?q=%s",
            "/search-engines/bing.ico",
        ),
        (
            "duckduckgo",
            "DuckDuckGo",
            "https://duckduckgo.com/?q=%s",
            "/search-engines/duckduckgo.ico",
        ),
        (
            "百度",
            "百度",
            "https://www.baidu.com/s?wd=%s",
            "/search-engines/baidu.ico",
        ),
        (
            "搜狗",
            "搜狗",
            "https://www.sogou.com/web?query=%s",
            "/search-engines/sogou.ico",
        ),
        (
            "360搜索",
            "360搜索",
            "https://www.so.com/s?q=%s",
            "/search-engines/360.ico",
        ),
        (
            "必应中国",
            "必应中国",
            "https://cn.bing.com/search?q=%s",
            "/search-engines/cnbing.ico",
        ),
    ];
    SPECS
        .into_iter()
        .enumerate()
        .map(
            |(index, (id, name, template, favicon))| BrowserSearchEngine {
                id: id.to_string(),
                name: name.to_string(),
                url_template: template.to_string(),
                is_built_in: true,
                is_default: index == 0,
                favicon_url: Some(favicon.to_string()),
            },
        )
        .collect()
}

/// Default search engine id.
pub const DEFAULT_SEARCH_ENGINE_ID: &str = "google";

/// Return the default engine from a list, falling back to the first engine.
pub fn default_search_engine(engines: &[BrowserSearchEngine]) -> Option<&BrowserSearchEngine> {
    engines
        .iter()
        .find(|engine| engine.is_default)
        .or_else(|| {
            engines
                .iter()
                .find(|engine| engine.id == DEFAULT_SEARCH_ENGINE_ID)
        })
        .or_else(|| engines.first())
}

/// Validate a search engine URL template: must be a valid `http(s)` URL with
/// a literal `%s` placeholder.
pub fn validate_search_engine_template(template: &str) -> Result<(), String> {
    let trimmed = template.trim();
    if !trimmed.contains("%s") {
        return Err("search engine URL template must contain %s".into());
    }
    let probe = trimmed.replace("%s", "test");
    let parsed = Url::parse(&probe).map_err(|error| format!("invalid URL template: {error}"))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err("search engine URL template must use http or https".into());
    }
    Ok(())
}

/// Percent-encode a search query like JavaScript's `encodeURIComponent`.
pub fn encode_query_component(query: &str) -> String {
    let mut out = String::new();
    for byte in query.as_bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
            );
        if keep {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

/// Build a search URL for `query` with `engine`.
pub fn build_search_url(engine: &BrowserSearchEngine, query: &str) -> String {
    let encoded = encode_query_component(query.trim());
    if engine.url_template.contains("%s") {
        engine.url_template.replace("%s", &encoded)
    } else {
        format!("{}?q={}", engine.url_template, encoded)
    }
}

/// Whether raw address input should be treated as a search query.
pub fn is_search_query(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("about:")
        || lower.starts_with("file://")
        || lower.starts_with("adlo://")
    {
        return false;
    }
    if trimmed.chars().any(char::is_whitespace) {
        return true;
    }
    if trimmed
        .chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
    {
        return true;
    }
    if trimmed.parse::<std::net::Ipv4Addr>().is_ok() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower == "localhost"
        || lower
            .strip_prefix("localhost:")
            .is_some_and(|port| !port.is_empty() && port.chars().all(|ch| ch.is_ascii_digit()))
    {
        return false;
    }
    if !trimmed.contains('.') {
        return true;
    }
    false
}

/// Ensure raw URL input has a scheme (adding `https://` when absent).
pub fn ensure_protocol(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("about:") || lower.starts_with("file://") || lower.starts_with("adlo://") {
        return trimmed.to_string();
    }
    if let Some(index) = lower.find("://") {
        if index > 0
            && lower[..index]
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
        {
            return trimmed.to_string();
        }
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        let rest = trimmed[2..].replace('\\', "/");
        return format!("file:///{}", rest.trim_start_matches('/'));
    }
    format!("https://{trimmed}")
}

/// Resolve address-bar input to the navigation URL. Search queries use
/// `engine` (falling back to Google when absent); URLs are normalized with
/// `ensure_protocol`.
pub fn resolve_address_query(query: &str, engine: Option<&BrowserSearchEngine>) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if is_search_query(trimmed) {
        if let Some(engine) = engine {
            return build_search_url(engine, trimmed);
        }
        let fallback = builtin_search_engines().into_iter().next();
        if let Some(engine) = fallback {
            return build_search_url(&engine, trimmed);
        }
        return trimmed.to_string();
    }
    ensure_protocol(trimmed)
}

/// Extract a search query from a URL matching one of `engines`' templates.
/// Returns an empty string for non-search URLs.
pub fn extract_search_query_from_url(url: &str, engines: &[BrowserSearchEngine]) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return String::new();
    };
    for engine in engines {
        let probe = engine.url_template.replace("%s", "___PLACEHOLDER___");
        let Ok(template) = Url::parse(&probe) else {
            continue;
        };
        if parsed.host_str().map(str::to_ascii_lowercase)
            != template.host_str().map(str::to_ascii_lowercase)
        {
            continue;
        }
        let param_name = template
            .query_pairs()
            .find(|(_, value)| value == "___PLACEHOLDER___")
            .map(|(key, _)| key.into_owned());
        let Some(param_name) = param_name else {
            continue;
        };
        if let Some((_, value)) = parsed
            .query_pairs()
            .find(|(key, _)| key.as_ref() == param_name.as_str())
        {
            if !value.is_empty() {
                return value.into_owned();
            }
        }
    }
    String::new()
}

/// Remove the credential `token` query parameter from a URL for history.
pub fn strip_token_param(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return url.to_string();
    };
    if !parsed.query_pairs().any(|(key, _)| key == "token") {
        return url.to_string();
    }
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(key, _)| key != "token")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(kept)
            .finish();
        parsed.set_query(Some(&query));
    }
    parsed.to_string()
}

/// Strip fragment, `modal_id`, and trailing slashes for URL comparison.
pub fn normalize_url_for_compare(url: &str) -> String {
    if let Ok(mut parsed) = Url::parse(url) {
        if parsed.query_pairs().any(|(key, _)| key == "modal_id") {
            let kept: Vec<(String, String)> = parsed
                .query_pairs()
                .filter(|(key, _)| key != "modal_id")
                .map(|(key, value)| (key.into_owned(), value.into_owned()))
                .collect();
            if kept.is_empty() {
                parsed.set_query(None);
            } else {
                let query = url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(kept)
                    .finish();
                parsed.set_query(Some(&query));
            }
        }
        parsed.set_fragment(None);
        let path = parsed.path().to_string();
        if path.len() > 1 && path.ends_with('/') {
            parsed.set_path(path.trim_end_matches('/'));
        }
        return parsed.to_string();
    }
    let no_hash = url.split('#').next().unwrap_or(url);
    if no_hash.len() > 8 && no_hash.ends_with('/') {
        no_hash.trim_end_matches('/').to_string()
    } else {
        no_hash.to_string()
    }
}

fn is_tracking_param(key: &str, value: &str) -> bool {
    let key = key.to_ascii_lowercase();
    matches!(
        key.as_str(),
        "vd_source"
            | "spm_id_from"
            | "trackid"
            | "sfrom"
            | "ref"
            | "referrer"
            | "utm_source"
            | "utm_medium"
            | "utm_campaign"
            | "utm_term"
            | "utm_content"
            | "utm_id"
            | "utm_campaign_type"
            | "gclid"
            | "fbclid"
            | "yclid"
            | "igshid"
            | "igsh"
            | "token"
            | "start_radio"
    ) || (key == "list" && value.to_ascii_uppercase().starts_with("RD"))
}

fn normalized_query_for_dedup(url: &Url) -> String {
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    let is_radio = pairs
        .iter()
        .any(|(key, value)| key == "list" && value.to_ascii_uppercase().starts_with("RD"));
    let mut kept: Vec<(String, String)> = pairs
        .into_iter()
        .filter(|(key, value)| {
            if is_tracking_param(key, value) {
                return false;
            }
            if is_radio && matches!(key.to_ascii_lowercase().as_str(), "pp" | "index") {
                return false;
            }
            true
        })
        .collect();
    if kept.is_empty() {
        return String::new();
    }
    kept.sort_by(|left, right| left.0.cmp(&right.0));
    let query = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(kept)
        .finish();
    format!("?{query}")
}

/// History dedup key: hostname (minus `www.`), trailing-slash-trimmed path and
/// normalized query string (tracking/token params stripped, sorted).
pub fn history_dedup_key(url: &str) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return url.to_string();
    };
    let host = parsed
        .host_str()
        .unwrap_or("")
        .to_ascii_lowercase()
        .trim_start_matches("www.")
        .to_string();
    let path = parsed.path();
    let path = if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    };
    format!("{host}{path}{}", normalized_query_for_dedup(&parsed))
}

/// Strict bookmark URL identity key: scheme + host:port + path + normalized query.
pub fn bookmark_url_key(url: &str) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return url.to_string();
    };
    let host = parsed
        .host_str()
        .unwrap_or("")
        .to_ascii_lowercase()
        .trim_start_matches("www.")
        .to_string();
    let host = match parsed.port() {
        Some(port) => format!("{host}:{port}"),
        None => host,
    };
    let path = parsed.path();
    let path = if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    };
    format!(
        "{}://{host}{path}{}",
        parsed.scheme(),
        normalized_query_for_dedup(&parsed)
    )
}

/// Same-document identity used by history coalescing: host + path +
/// value of content-identity params (`v`, `q`, `modal_id`, ...).
pub fn history_document_key(url: &str) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return url.to_string();
    };
    let host = parsed
        .host_str()
        .unwrap_or("")
        .to_ascii_lowercase()
        .trim_start_matches("www.")
        .to_string();
    let path = parsed.path();
    let path = if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    };
    let mut identity: Vec<String> = parsed
        .query_pairs()
        .filter(|(key, _)| {
            matches!(
                key.to_ascii_lowercase().as_str(),
                "modal_id"
                    | "v"
                    | "bvid"
                    | "q"
                    | "id"
                    | "skuid"
                    | "itemid"
                    | "aid"
                    | "search_query"
                    | "wd"
                    | "keyword"
            )
        })
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    identity.sort();
    if identity.is_empty() {
        format!("{host}{path}")
    } else {
        format!("{host}{path}?{}", identity.join("&"))
    }
}

/// Hostname without leading `www.`; empty on parse failure.
pub fn hostname_from_url(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .map(|host| host.trim_start_matches("www.").to_string())
        .unwrap_or_default()
}

/// Whether a page title is an empty/URL/host placeholder.
pub fn is_placeholder_title(title: &str, url: &str) -> bool {
    let trimmed = title.trim();
    if trimmed.is_empty() || trimmed == url || trimmed == title && title != title.trim() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return true;
    }
    let host = hostname_from_url(url).to_ascii_lowercase();
    if !host.is_empty() {
        let title_lower = lower.trim_end_matches('/').to_string();
        if title_lower == host || title_lower == format!("www.{host}") {
            return true;
        }
    }
    // Scheme-less "host/path" labels such as `douyin.com/jingxuan`.
    if !trimmed.chars().any(char::is_whitespace) {
        let head = trimmed.split('/').next().unwrap_or(trimmed);
        if head.contains('.')
            && !head.starts_with('.')
            && !head.ends_with('.')
            && head
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
        {
            return true;
        }
    }
    false
}

/// Strip newtab/blank URLs from history recording.
pub fn is_history_candidate(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    !(lower == "about:blank"
        || lower == "about:newtab"
        || lower == "adlo://newtab"
        || lower.starts_with("javascript:"))
}

/// UTC date parts `(year, month, day)` for a millisecond timestamp.
pub fn utc_date_parts(ms: i64) -> (i32, u32, u32) {
    let days = ms.div_euclid(86_400_000);
    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year as i32, month as u32, day as u32)
}

/// UTC `YYYY-MM-DD`.
pub fn history_day_key(ms: i64) -> String {
    let (year, month, day) = utc_date_parts(ms);
    format!("{year:04}-{month:02}-{day:02}")
}

/// UTC `YYYY-MM`.
pub fn history_month_key(ms: i64) -> String {
    let (year, month, _) = utc_date_parts(ms);
    format!("{year:04}-{month:02}")
}

/// UTC `YYYY`.
pub fn history_year_key(ms: i64) -> String {
    let (year, _, _) = utc_date_parts(ms);
    format!("{year:04}")
}

/// Pure Netscape bookmark HTML parser. Only `http`/`https` links are accepted;
/// tag and attribute names are matched case-insensitively. Returns the root
/// title, parsed nodes, and count of invalid links.
pub fn parse_bookmark_html(
    html: &str,
    now_ms: i64,
) -> (String, Vec<BrowserBookmarkTransferNode>, usize) {
    let lower = html.to_ascii_lowercase();
    let root_name = find_first_between(html, &lower, "<h1", "</h1>")
        .or_else(|| find_first_between(html, &lower, "<title", "</title>"))
        .map(|raw| strip_tags(&raw).trim().to_string())
        .unwrap_or_default();
    let Some(dl_start) = lower.find("<dl") else {
        return (root_name, Vec::new(), 0);
    };
    let Some(open_end) = lower[dl_start..]
        .find('>')
        .map(|offset| dl_start + offset + 1)
    else {
        return (root_name, Vec::new(), 0);
    };
    let tokens = tokenize_html(html, &lower, open_end);
    let mut index = 0;
    let mut invalid = 0;
    let nodes = parse_bookmark_list(&tokens, &mut index, now_ms, &mut invalid);
    (root_name, nodes, invalid)
}

#[derive(Debug)]
enum BookmarkToken {
    DlOpen,
    DlClose,
    DtOpen,
    Anchor {
        href: String,
        attrs: Vec<(String, String)>,
        text: String,
    },
    Heading {
        text: String,
    },
}

fn attr_val(attrs_raw: &str, name: &str) -> Option<String> {
    let lower = attrs_raw.to_ascii_lowercase();
    let lowered = lower.as_bytes();
    let mut search_from = 0;
    while let Some(offset) = lower[search_from..].find(name) {
        let start = search_from + offset;
        let before_ok = start == 0 || matches!(lowered[start - 1], b' ' | b'\t' | b'\n' | b'\r');
        let after = start + name.len();
        let after_ok = after < lowered.len() && matches!(lowered[after], b'=' | b' ' | b'\t');
        if before_ok && after_ok {
            if let Some(eq_rel) = lower[after..].find('=') {
                let value_start = after + eq_rel + 1;
                let rest = attrs_raw[value_start..].trim_start();
                let quote = rest.chars().next()?;
                if quote == '"' || quote == '\'' {
                    let rest = &rest[1..];
                    let end = rest.find(quote).unwrap_or(rest.len());
                    return Some(rest[..end].to_string());
                }
                let end = rest
                    .find(|ch: char| ch.is_whitespace() || ch == '>')
                    .unwrap_or(rest.len());
                return Some(rest[..end].to_string());
            }
        }
        search_from = start + name.len();
        if search_from >= lowered.len() {
            break;
        }
    }
    None
}

fn tokenize_html(html: &str, lower: &str, mut cursor: usize) -> Vec<BookmarkToken> {
    let mut tokens = Vec::new();
    while cursor < html.len() {
        let Some(lt) = html[cursor..].find('<') else {
            break;
        };
        let start = cursor + lt;
        let Some(gt_rel) = html[start..].find('>') else {
            break;
        };
        let tag_end = start + gt_rel + 1;
        let tag_inner = &html[start + 1..tag_end - 1];
        let tag_lower = &lower[start + 1..tag_end - 1];
        let trimmed_lower = tag_lower.trim_start();
        let closing = trimmed_lower.starts_with('/');
        let name_part = trimmed_lower
            .trim_start_matches('/')
            .split(|ch: char| ch.is_whitespace() || ch == '/' || ch == '>')
            .next()
            .unwrap_or("");
        match (closing, name_part) {
            (false, "dt") => {
                tokens.push(BookmarkToken::DtOpen);
                cursor = tag_end;
            }
            (false, "dl") => {
                tokens.push(BookmarkToken::DlOpen);
                cursor = tag_end;
            }
            (true, "dl") => {
                tokens.push(BookmarkToken::DlClose);
                cursor = tag_end;
            }
            (false, "a") => {
                let raw_trimmed = tag_inner.trim_start();
                let after_name = raw_trimmed.get(1..).unwrap_or("");
                let href = attr_val(after_name, "href").unwrap_or_default();
                let mut attrs = Vec::new();
                for key in ["add_date", "last_modified", "icon"] {
                    if let Some(value) = attr_val(after_name, key) {
                        attrs.push((key.to_string(), value));
                    }
                }
                let close_rel = lower[tag_end..].find("</a>");
                let (text, next) = match close_rel {
                    Some(offset) => (
                        strip_tags(&html[tag_end..tag_end + offset]),
                        tag_end + offset + 4,
                    ),
                    None => (String::new(), tag_end),
                };
                tokens.push(BookmarkToken::Anchor {
                    href,
                    attrs,
                    text: text.trim().to_string(),
                });
                cursor = next;
            }
            (false, "h3") => {
                let close_rel = lower[tag_end..].find("</h3>");
                let (text, next) = match close_rel {
                    Some(offset) => (
                        strip_tags(&html[tag_end..tag_end + offset]),
                        tag_end + offset + 5,
                    ),
                    None => (String::new(), tag_end),
                };
                tokens.push(BookmarkToken::Heading {
                    text: text.trim().to_string(),
                });
                cursor = next;
            }
            _ => cursor = tag_end,
        }
    }
    tokens
}

fn parse_bookmark_list(
    tokens: &[BookmarkToken],
    index: &mut usize,
    now: i64,
    invalid: &mut usize,
) -> Vec<BrowserBookmarkTransferNode> {
    let mut out = Vec::new();
    while *index < tokens.len() {
        match &tokens[*index] {
            BookmarkToken::DlClose => {
                *index += 1;
                break;
            }
            BookmarkToken::DtOpen => {
                *index += 1;
            }
            BookmarkToken::DlOpen => {
                *index += 1;
                let nested = parse_bookmark_list(tokens, index, now, invalid);
                out.extend(nested);
            }
            BookmarkToken::Anchor { href, attrs, text } => {
                let url = href.trim().to_string();
                if url.is_empty() || !is_http_url(&url) {
                    *invalid += 1;
                } else {
                    let added_at = parse_timestamp(attrs, "add_date", now);
                    let last_modified_at = parse_timestamp(attrs, "last_modified", added_at);
                    let icon = attrs
                        .iter()
                        .find(|(key, _)| key == "icon")
                        .map(|(_, value)| value.trim().to_string())
                        .filter(|value| value.to_ascii_lowercase().starts_with("data:image/"));
                    let title = if text.is_empty() {
                        hostname_from_url(&url)
                    } else {
                        text.clone()
                    };
                    out.push(BrowserBookmarkTransferNode::Bookmark {
                        url: url.clone(),
                        title: if title.is_empty() { url } else { title },
                        added_at,
                        last_modified_at,
                        icon,
                    });
                }
                *index += 1;
            }
            BookmarkToken::Heading { text } => {
                let name = if text.is_empty() {
                    "Folder".to_string()
                } else {
                    text.clone()
                };
                *index += 1;
                let mut probe = *index;
                while probe < tokens.len() && matches!(tokens[probe], BookmarkToken::DtOpen) {
                    probe += 1;
                }
                let children =
                    if probe < tokens.len() && matches!(tokens[probe], BookmarkToken::DlOpen) {
                        *index = probe + 1;
                        parse_bookmark_list(tokens, index, now, invalid)
                    } else {
                        Vec::new()
                    };
                out.push(BrowserBookmarkTransferNode::Folder { name, children });
            }
        }
    }
    out
}

fn is_http_url(raw: &str) -> bool {
    Url::parse(raw)
        .map(|parsed| parsed.scheme() == "http" || parsed.scheme() == "https")
        .unwrap_or(false)
}

fn parse_timestamp(attrs: &[(String, String)], key: &str, fallback: i64) -> i64 {
    attrs
        .iter()
        .find(|(name, _)| name == key)
        .and_then(|(_, raw)| raw.trim().parse::<f64>().ok())
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
        .map(|seconds| (seconds * 1000.0).round() as i64)
        .unwrap_or(fallback)
}

fn find_first_between(html: &str, lower: &str, open: &str, close: &str) -> Option<String> {
    let start = lower.find(open)?;
    let open_end = html[start..].find('>').map(|offset| start + offset + 1)?;
    let end_rel = lower[open_end..].find(close)?;
    Some(html[open_end..open_end + end_rel].to_string())
}

fn strip_tags(raw: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_entities(&out)
}

fn decode_entities(raw: &str) -> String {
    raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

/// Convert a persisted bookmark folder tree (top-level folders) into transfer
/// nodes, dropping empty folders and non-http(s) entries.
pub fn bookmarks_to_transfer_nodes(
    folders: &[BrowserBookmarkFolder],
    workspace_bookmarks: &BTreeMap<String, Vec<BrowserBookmarkEntry>>,
) -> Vec<BrowserBookmarkTransferNode> {
    fn entry_node(entry: &BrowserBookmarkEntry) -> BrowserBookmarkTransferNode {
        BrowserBookmarkTransferNode::Bookmark {
            url: entry.url.clone(),
            title: entry.title.clone(),
            added_at: entry.added_at,
            last_modified_at: entry.last_modified_at,
            icon: entry.icon_uri.clone(),
        }
    }
    fn build(
        folder: &BrowserBookmarkFolder,
        folders: &[BrowserBookmarkFolder],
    ) -> BrowserBookmarkTransferNode {
        let mut children: Vec<BrowserBookmarkTransferNode> = folder
            .entries
            .iter()
            .filter(|entry| is_http_url(&entry.url))
            .map(entry_node)
            .collect();
        for child in folders.iter().filter(|candidate| {
            candidate.parent_id.as_deref() == Some(folder.id.as_str())
                && candidate.parent_type.as_deref() != Some("workspace")
        }) {
            children.push(build(child, folders));
        }
        BrowserBookmarkTransferNode::Folder {
            name: folder.name.clone(),
            children,
        }
    }
    let mut nodes: Vec<BrowserBookmarkTransferNode> = Vec::new();
    for folder in folders.iter().filter(|folder| {
        folder.parent_id.is_none() && folder.parent_type.as_deref() != Some("workspace")
    }) {
        nodes.push(build(folder, folders));
    }
    for entries in workspace_bookmarks.values() {
        let mut children: Vec<BrowserBookmarkTransferNode> = entries
            .iter()
            .filter(|entry| is_http_url(&entry.url))
            .map(entry_node)
            .collect();
        if !children.is_empty() {
            // Workspace buckets are exported as folders named by their key.
            children.shrink_to_fit();
            nodes.push(BrowserBookmarkTransferNode::Folder {
                name: "Workspace".to_string(),
                children,
            });
        }
    }
    nodes
}

/// Serialize transfer nodes to Netscape bookmarks HTML.
pub fn serialize_bookmark_html(root_name: &str, nodes: &[BrowserBookmarkTransferNode]) -> String {
    let title = if root_name.trim().is_empty() {
        "Bookmarks"
    } else {
        root_name.trim()
    };
    let mut lines = vec![
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>".to_string(),
        "<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">".to_string(),
        format!("<TITLE>{}</TITLE>", escape_text(title)),
        format!("<H1>{}</H1>", escape_text(title)),
        String::new(),
        "<DL><p>".to_string(),
    ];
    serialize_bookmark_nodes(nodes, "    ", &mut lines);
    lines.push("</DL><p>".to_string());
    lines.join("\n")
}

fn serialize_bookmark_nodes(
    nodes: &[BrowserBookmarkTransferNode],
    indent: &str,
    lines: &mut Vec<String>,
) {
    for node in nodes {
        match node {
            BrowserBookmarkTransferNode::Folder { name, children } => {
                if children.is_empty() {
                    continue;
                }
                lines.push(format!("{indent}<DT><H3>{}</H3>", escape_text(name)));
                lines.push(format!("{indent}<DL><p>"));
                serialize_bookmark_nodes(children, indent, lines);
                lines.push(format!("{indent}</DL><p>"));
            }
            BrowserBookmarkTransferNode::Bookmark {
                url,
                title,
                added_at,
                last_modified_at,
                icon,
            } => {
                let mut attrs = vec![
                    format!("HREF=\"{}\"", escape_attr(url)),
                    format!("ADD_DATE=\"{}\"", (added_at / 1000).max(0)),
                    format!("LAST_MODIFIED=\"{}\"", (last_modified_at / 1000).max(0)),
                ];
                if let Some(icon) = icon {
                    attrs.push(format!("ICON=\"{}\"", escape_attr(icon)));
                }
                lines.push(format!(
                    "{indent}<DT><A {}>{}</A>",
                    attrs.join(" "),
                    escape_text(title)
                ));
            }
        }
    }
}

fn escape_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_attr(value: &str) -> String {
    escape_text(value).replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_query_routing_distinguishes_urls_from_searches() {
        let engines = builtin_search_engines();
        let google = engines.iter().find(|engine| engine.id == "google").unwrap();
        let bing = engines.iter().find(|engine| engine.id == "bing").unwrap();
        assert!(is_search_query("rust async"));
        assert!(is_search_query("学习"));
        assert!(is_search_query("opencode"));
        assert!(is_search_query(""));
        assert!(!is_search_query("https://example.test/path"));
        assert!(!is_search_query("http://localhost:3000/"));
        assert!(!is_search_query("localhost:3000"));
        assert!(!is_search_query("127.0.0.1"));
        assert!(!is_search_query("about:blank"));
        assert!(!is_search_query("example.com/path"));

        assert_eq!(
            resolve_address_query("rust lang", Some(bing)),
            "https://www.bing.com/search?q=rust%20lang"
        );
        assert_eq!(
            resolve_address_query("rust lang", Some(google)),
            "https://www.google.com/search?q=rust%20lang"
        );
        assert_eq!(
            resolve_address_query("example.com/a?b=1", Some(google)),
            "https://example.com/a?b=1"
        );
        assert_eq!(
            resolve_address_query("https://example.test/path", Some(google)),
            "https://example.test/path"
        );
        assert_eq!(
            resolve_address_query("about:blank", Some(google)),
            "about:blank"
        );
        assert_eq!(
            resolve_address_query("rust", None),
            "https://www.google.com/search?q=rust"
        );
        assert_eq!(
            extract_search_query_from_url("https://www.google.com/search?q=rust%20lang", &engines),
            "rust lang"
        );
        assert_eq!(
            extract_search_query_from_url("https://www.bing.com/search?q=abc&form=QBLH", &engines),
            "abc"
        );
        assert_eq!(
            extract_search_query_from_url("https://example.test/page?q=abc", &engines),
            ""
        );
    }

    #[test]
    fn url_identity_helpers_strip_token_and_normalize_tracking() {
        assert_eq!(
            strip_token_param("https://dsh.test/app?token=abc&tab=1"),
            "https://dsh.test/app?tab=1"
        );
        assert_eq!(
            strip_token_param("https://dsh.test/app?token=abc"),
            "https://dsh.test/app"
        );
        assert_eq!(
            strip_token_param("https://dsh.test/app?tab=1"),
            "https://dsh.test/app?tab=1"
        );
        assert_eq!(
            normalize_url_for_compare("https://www.a.test/video?id=1&modal_id=9#frag"),
            "https://www.a.test/video?id=1"
        );
        assert_eq!(history_dedup_key("https://www.a.test/path/"), "a.test/path");
        assert_eq!(
            history_dedup_key("https://a.test/path?utm_source=x&b=2&a=1"),
            history_dedup_key("https://a.test/path?a=1&b=2&token=secret")
        );
        assert_eq!(
            history_document_key("https://a.test/watch?v=AAA&from_nav=1"),
            history_document_key("https://a.test/watch?v=AAA&showTab=1")
        );
        assert_ne!(
            history_document_key("https://a.test/watch?v=AAA"),
            history_document_key("https://a.test/watch?v=BBB")
        );
        assert!(is_placeholder_title("a.test", "https://a.test/x"));
        assert!(is_placeholder_title("https://a.test/x", "https://a.test/x"));
        assert!(!is_placeholder_title("Real Title", "https://a.test/x"));
        assert_eq!(history_day_key(0), "1970-01-01");
        assert_eq!(history_month_key(0), "1970-01");
        assert_eq!(history_year_key(0), "1970");
        assert_eq!(
            hostname_from_url("https://www.example.com/a"),
            "example.com"
        );
    }

    #[test]
    fn netscape_html_parser_handles_nested_folders_and_invalid_links() {
        let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<TITLE>Root</TITLE>
<H1>Root</H1>
<DL><p>
<DT><H3 FOLDED>Work</H3>
<DL><p>
    <DT><A HREF="https://one.test/" ADD_DATE="1700000000" LAST_MODIFIED="1700000010">One</A>
    <DT><H3>Deep</H3>
    <DL><p>
        <DT><A HREF="https://two.test/x" ADD_DATE="1700000020">Two &amp; More</A>
    </DL><p>
</DL><p>
<DT><A HREF="ftp://bad.test/">Bad</A>
<DT><A HREF="https://top.test/">Top</A>
</DL><p>"#;
        let (root, nodes, invalid) = parse_bookmark_html(html, 1_700_000_000_000);
        assert_eq!(root, "Root");
        assert_eq!(invalid, 1);
        assert_eq!(nodes.len(), 2);
        match &nodes[0] {
            BrowserBookmarkTransferNode::Folder { name, children } => {
                assert_eq!(name, "Work");
                assert_eq!(children.len(), 2);
                match &children[0] {
                    BrowserBookmarkTransferNode::Bookmark {
                        url,
                        title,
                        added_at,
                        last_modified_at,
                        ..
                    } => {
                        assert_eq!(url, "https://one.test/");
                        assert_eq!(title, "One");
                        assert_eq!(*added_at, 1_700_000_000_000);
                        assert_eq!(*last_modified_at, 1_700_000_010_000);
                    }
                    other => panic!("unexpected node: {other:?}"),
                }
                match &children[1] {
                    BrowserBookmarkTransferNode::Folder { name, children } => {
                        assert_eq!(name, "Deep");
                        assert!(matches!(
                            &children[0],
                            BrowserBookmarkTransferNode::Bookmark { title, .. }
                                if title == "Two & More"
                        ));
                    }
                    other => panic!("unexpected node: {other:?}"),
                }
            }
            other => panic!("unexpected node: {other:?}"),
        }
        match &nodes[1] {
            BrowserBookmarkTransferNode::Bookmark { url, .. } => {
                assert_eq!(url, "https://top.test/")
            }
            other => panic!("unexpected node: {other:?}"),
        }

        let encoded = serialize_bookmark_html("Root", &nodes);
        assert!(encoded.contains("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
        assert!(encoded.contains("HREF=\"https://one.test/\""));
        assert!(encoded.contains("<H3>Work</H3>"));
        let (root2, nodes2, invalid2) = parse_bookmark_html(&encoded, 0);
        assert_eq!(root2, "Root");
        assert_eq!(invalid2, 0);
        assert_eq!(nodes2.len(), 2);
        // Empty folders are skipped by the encoder.
        let empty = vec![BrowserBookmarkTransferNode::Folder {
            name: "Empty".into(),
            children: Vec::new(),
        }];
        let encoded_empty = serialize_bookmark_html("", &empty);
        assert!(!encoded_empty.contains("Empty"));
    }

    #[test]
    fn search_engine_template_validation_and_default_lookup() {
        assert!(validate_search_engine_template("https://s.test/?q=%s").is_ok());
        assert!(validate_search_engine_template("https://s.test/?q=x").is_err());
        assert!(validate_search_engine_template("javascript:%s").is_err());
        let engines = builtin_search_engines();
        assert_eq!(engines.len(), 7);
        let default = default_search_engine(&engines).unwrap();
        assert_eq!(default.id, "google");
        assert_eq!(DEFAULT_SEARCH_ENGINE_ID, "google");
        assert_eq!(
            encode_query_component("a b&c=学习"),
            "a%20b%26c%3D%E5%AD%A6%E4%B9%A0"
        );
    }
}
