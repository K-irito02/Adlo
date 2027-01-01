//! Persistent browser library data: bookmarks/folders, history and search
//! engines. Stored under `<data_dir>/browser/browser-data.json` with atomic
//! replace writes; every mutation validates input and persists before
//! returning a fresh snapshot.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use adlo_protocol::{
    BROWSER_BOOKMARK_IMPORT_LIMIT_BYTES, BROWSER_HISTORY_COALESCE_WINDOW_MS,
    BROWSER_HISTORY_MAX_ENTRIES, BROWSER_HISTORY_RETENTION_DAYS, BrowserAddBookmarkRequest,
    BrowserBookmarkEntry, BrowserBookmarkFolder, BrowserBookmarkIndexEntry,
    BrowserBookmarkTransferNode, BrowserBookmarksExportResponse, BrowserBookmarksImportResponse,
    BrowserBookmarksSnapshot, BrowserCreateFolderRequest, BrowserDeleteFolderRequest,
    BrowserHistoryDeleteRequest, BrowserHistoryEntry, BrowserHistoryRecordRequest,
    BrowserHistoryResponse, BrowserHistoryTitleRequest, BrowserHistoryUrlRequest,
    BrowserRemoveBookmarkRequest, BrowserRemoveBookmarkUrlRequest, BrowserSearchEngine,
    BrowserSearchEngineDeleteRequest, BrowserSearchEngineSaveRequest, BrowserSearchEnginesSnapshot,
    BrowserToggleBookmarkRequest, BrowserUpdateBookmarkRequest, BrowserUpdateFolderRequest,
    DEFAULT_SEARCH_ENGINE_ID, bookmarks_to_transfer_nodes, builtin_search_engines,
    default_search_engine, history_day_key, history_dedup_key, history_document_key,
    history_month_key, history_year_key, hostname_from_url, is_history_candidate,
    is_placeholder_title, parse_bookmark_html, serialize_bookmark_html, strip_token_param,
    validate_search_engine_template,
};

const DATA_FILE_RELATIVE: [&str; 2] = ["browser", "browser-data.json"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserDataErrorKind {
    InvalidRequest,
    NotFound,
    Conflict,
    Internal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserDataError {
    pub kind: BrowserDataErrorKind,
    pub message: String,
}

impl BrowserDataError {
    fn invalid(message: impl Into<String>) -> Self {
        Self {
            kind: BrowserDataErrorKind::InvalidRequest,
            message: message.into(),
        }
    }
    fn not_found(message: impl Into<String>) -> Self {
        Self {
            kind: BrowserDataErrorKind::NotFound,
            message: message.into(),
        }
    }
    fn conflict(message: impl Into<String>) -> Self {
        Self {
            kind: BrowserDataErrorKind::Conflict,
            message: message.into(),
        }
    }
    fn internal(message: impl Into<String>) -> Self {
        Self {
            kind: BrowserDataErrorKind::Internal,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrowserDataFile {
    #[serde(default)]
    bookmarks: Vec<BrowserBookmarkIndexEntry>,
    #[serde(default)]
    folders: Vec<BrowserBookmarkFolder>,
    #[serde(default)]
    workspace_bookmarks: BTreeMap<String, Vec<BrowserBookmarkEntry>>,
    #[serde(default)]
    history: Vec<BrowserHistoryEntry>,
    #[serde(default)]
    custom_search_engines: Vec<BrowserSearchEngine>,
    #[serde(default)]
    default_search_engine_id: String,
    #[serde(default)]
    next_id: u64,
}

/// Server-owned browser library store.
pub struct BrowserDataStore {
    path: PathBuf,
    data: BrowserDataFile,
}

impl BrowserDataStore {
    pub fn data_path(data_dir: &Path) -> PathBuf {
        data_dir
            .join(DATA_FILE_RELATIVE[0])
            .join(DATA_FILE_RELATIVE[1])
    }

    /// Open or create the store at `<data_dir>/browser/browser-data.json`.
    pub fn open(data_dir: &Path) -> Result<Self, String> {
        let path = Self::data_path(data_dir);
        let data: BrowserDataFile = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|error| format!("parse {}: {error}", path.display()))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                BrowserDataFile::default()
            }
            Err(error) => return Err(format!("read {}: {error}", path.display())),
        };
        let mut store = Self { path, data };
        store.normalize_loaded();
        Ok(store)
    }

    /// Best-effort fallback used when the on-disk JSON is corrupt. The file is
    /// only replaced on the next successful mutation.
    pub fn fallback(data_dir: &Path) -> Self {
        let path = Self::data_path(data_dir);
        let mut store = Self {
            path,
            data: BrowserDataFile::default(),
        };
        store.normalize_loaded();
        store
    }

    fn normalize_loaded(&mut self) {
        let merged = self.search_engines_merged();
        if !merged
            .iter()
            .any(|engine| engine.id == self.data.default_search_engine_id)
        {
            self.data.default_search_engine_id = DEFAULT_SEARCH_ENGINE_ID.to_string();
        }
        self.data.history.sort_by(|left, right| {
            right
                .visited_at
                .cmp(&left.visited_at)
                .then_with(|| right.id.cmp(&left.id))
        });
        // Derive a safe next-id floor from loaded data.
        let mut max_seen = self.data.next_id;
        for folder in &self.data.folders {
            max_seen = max_seen.max(parse_numeric_suffix(&folder.id));
            for entry in &folder.entries {
                max_seen = max_seen.max(parse_numeric_suffix(&entry.id));
            }
        }
        for entries in self.data.workspace_bookmarks.values() {
            for entry in entries {
                max_seen = max_seen.max(parse_numeric_suffix(&entry.id));
            }
        }
        for entry in &self.data.history {
            max_seen = max_seen.max(parse_numeric_suffix(&entry.id));
        }
        for engine in &self.data.custom_search_engines {
            max_seen = max_seen.max(parse_numeric_suffix(&engine.id));
        }
        self.data.next_id = max_seen.max(1);
    }

    fn persist(&self) -> Result<(), BrowserDataError> {
        crate::config::write_json(&self.path, &self.data).map_err(BrowserDataError::internal)
    }

    fn next_id(&mut self, prefix: &str) -> String {
        self.data.next_id = self.data.next_id.wrapping_add(1);
        format!("{prefix}-{}", self.data.next_id)
    }

    // ---- bookmarks ----

    pub fn bookmarks_snapshot(&self) -> BrowserBookmarksSnapshot {
        BrowserBookmarksSnapshot {
            bookmarks: self.data.bookmarks.clone(),
            folders: self.data.folders.clone(),
            workspace_bookmarks: self.data.workspace_bookmarks.clone(),
        }
    }

    fn tuple_referenced(&self, url: &str, title: &str) -> bool {
        self.data.folders.iter().any(|folder| {
            folder
                .entries
                .iter()
                .any(|entry| entry.url == url && entry.title == title)
        }) || self.data.workspace_bookmarks.values().any(|entries| {
            entries
                .iter()
                .any(|entry| entry.url == url && entry.title == title)
        })
    }

    fn ensure_index(&mut self, url: &str, title: &str) {
        if !self
            .data
            .bookmarks
            .iter()
            .any(|entry| entry.url == url && entry.title == title)
        {
            self.data.bookmarks.push(BrowserBookmarkIndexEntry {
                url: url.to_string(),
                title: title.to_string(),
            });
        }
    }

    fn prune_index_tuple(&mut self, url: &str, title: &str) {
        if !self.tuple_referenced(url, title) {
            self.data
                .bookmarks
                .retain(|entry| !(entry.url == url && entry.title == title));
        }
    }

    fn normalized_bookmark_input(
        url: &str,
        title: &str,
    ) -> Result<(String, String), BrowserDataError> {
        let url = url.trim().to_string();
        if url.is_empty() {
            return Err(BrowserDataError::invalid("bookmark url must not be empty"));
        }
        if url.len() > 8192 {
            return Err(BrowserDataError::invalid("bookmark url is too long"));
        }
        let trimmed_title = title.trim();
        let title = if trimmed_title.is_empty() {
            let host = hostname_from_url(&url);
            if host.is_empty() { url.clone() } else { host }
        } else {
            trimmed_title.to_string()
        };
        if title.len() > 1024 {
            return Err(BrowserDataError::invalid("bookmark title is too long"));
        }
        Ok((url, title))
    }

    pub fn add_bookmark(
        &mut self,
        request: BrowserAddBookmarkRequest,
        now: i64,
    ) -> Result<BrowserBookmarksSnapshot, BrowserDataError> {
        let (url, title) = Self::normalized_bookmark_input(&request.url, &request.title)?;
        let source_tab_id = request
            .source_tab_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);

        if let Some(folder_id) = request.folder_id.as_deref() {
            if !self
                .data
                .folders
                .iter()
                .any(|folder| folder.id == folder_id)
            {
                return Err(BrowserDataError::not_found(format!(
                    "bookmark folder not found: {folder_id}"
                )));
            }
        }

        // Creating a folder on the fly ("save to new folder" dialog).
        let mut target_folder_id = request.folder_id.clone();
        if target_folder_id.is_none()
            && let Some(name) = request
                .new_folder_name
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
        {
            let folder_id = self.next_id("bookmark-folder");
            let folder_name = if name.is_empty() {
                format!("New Folder {}", self.data.folders.len() + 1)
            } else {
                name.to_string()
            };
            self.data.folders.push(BrowserBookmarkFolder {
                id: folder_id.clone(),
                name: folder_name,
                created_at: now,
                is_user_created: true,
                parent_id: None,
                parent_type: None,
                entries: Vec::new(),
            });
            target_folder_id = Some(folder_id);
        }

        let new_entry_id = self.next_id("bookmark");
        if let Some(folder_id) = target_folder_id.as_deref() {
            let folder = self
                .data
                .folders
                .iter_mut()
                .find(|folder| folder.id == folder_id)
                .ok_or_else(|| {
                    BrowserDataError::not_found(format!("bookmark folder not found: {folder_id}"))
                })?;
            // Same source tab updates its existing entry instead of duplicating.
            if let Some(existing) = source_tab_id.as_deref().and_then(|tab_id| {
                folder
                    .entries
                    .iter()
                    .position(|entry| entry.source_tab_id.as_deref() == Some(tab_id))
            }) {
                let existing_id = folder.entries[existing].id.clone();
                if folder.entries.iter().enumerate().any(|(index, entry)| {
                    index != existing && entry.url == url && entry.title == title
                }) {
                    return Err(BrowserDataError::conflict(
                        "a bookmark with the same URL and title already exists in this folder",
                    ));
                }
                let old = folder.entries[existing].clone();
                folder.entries[existing].url = url.clone();
                folder.entries[existing].title = title.clone();
                folder.entries[existing].last_modified_at = now;
                let _ = existing_id;
                self.ensure_index(&url, &title);
                self.prune_index_tuple(&old.url, &old.title);
                self.persist()?;
                return Ok(self.bookmarks_snapshot());
            }
            if folder
                .entries
                .iter()
                .any(|entry| entry.url == url && entry.title == title)
            {
                return Err(BrowserDataError::conflict(
                    "a bookmark with the same URL and title already exists in this folder",
                ));
            }
            folder.entries.push(BrowserBookmarkEntry {
                id: new_entry_id,
                url: url.clone(),
                title: title.clone(),
                added_at: now,
                last_modified_at: now,
                icon_uri: request.icon_uri.clone(),
                source_tab_id: source_tab_id.clone(),
            });
            self.ensure_index(&url, &title);
        } else if let Some(workspace_id) = request
            .workspace_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let entries = self
                .data
                .workspace_bookmarks
                .entry(workspace_id.to_string())
                .or_default();
            if let Some(existing) = source_tab_id.as_deref().and_then(|tab_id| {
                entries
                    .iter()
                    .position(|entry| entry.source_tab_id.as_deref() == Some(tab_id))
            }) {
                if entries.iter().enumerate().any(|(index, entry)| {
                    index != existing && entry.url == url && entry.title == title
                }) {
                    return Err(BrowserDataError::conflict(
                        "a bookmark with the same URL and title already exists in this workspace",
                    ));
                }
                let old = entries[existing].clone();
                entries[existing].url = url.clone();
                entries[existing].title = title.clone();
                entries[existing].last_modified_at = now;
                self.ensure_index(&url, &title);
                self.prune_index_tuple(&old.url, &old.title);
                self.persist()?;
                return Ok(self.bookmarks_snapshot());
            }
            if entries
                .iter()
                .any(|entry| entry.url == url && entry.title == title)
            {
                return Err(BrowserDataError::conflict(
                    "a bookmark with the same URL and title already exists in this workspace",
                ));
            }
            entries.push(BrowserBookmarkEntry {
                id: new_entry_id,
                url: url.clone(),
                title: title.clone(),
                added_at: now,
                last_modified_at: now,
                icon_uri: request.icon_uri.clone(),
                source_tab_id,
            });
            self.ensure_index(&url, &title);
        } else {
            if self
                .data
                .bookmarks
                .iter()
                .any(|entry| entry.url == url && entry.title == title)
            {
                return Err(BrowserDataError::conflict(
                    "a bookmark with the same URL and title already exists",
                ));
            }
            self.data.bookmarks.push(BrowserBookmarkIndexEntry {
                url: url.clone(),
                title: title.clone(),
            });
        }
        self.persist()?;
        Ok(self.bookmarks_snapshot())
    }

    pub fn toggle_bookmark(
        &mut self,
        request: BrowserToggleBookmarkRequest,
        _now: i64,
    ) -> Result<BrowserBookmarksSnapshot, BrowserDataError> {
        let (url, title) = Self::normalized_bookmark_input(&request.url, &request.title)?;
        if let Some(index) = self
            .data
            .bookmarks
            .iter()
            .position(|entry| entry.url == url && entry.title == title)
        {
            self.data.bookmarks.remove(index);
            let removed_from_folder = self.remove_source_entries_for_tuple(&url, &title);
            if removed_from_folder {
                // Still referenced manually? Ensure index reflects manual copies.
                if self.tuple_referenced(&url, &title) {
                    self.ensure_index(&url, &title);
                }
            }
        } else {
            self.data
                .bookmarks
                .push(BrowserBookmarkIndexEntry { url, title });
        }
        self.persist()?;
        Ok(self.bookmarks_snapshot())
    }

    fn remove_source_entries_for_tuple(&mut self, url: &str, title: &str) -> bool {
        let mut removed = false;
        for folder in &mut self.data.folders {
            let before = folder.entries.len();
            folder.entries.retain(|entry| {
                !(entry.url == url && entry.title == title && entry.source_tab_id.is_some())
            });
            if folder.entries.len() != before {
                removed = true;
            }
        }
        for entries in self.data.workspace_bookmarks.values_mut() {
            let before = entries.len();
            entries.retain(|entry| {
                !(entry.url == url && entry.title == title && entry.source_tab_id.is_some())
            });
            if entries.len() != before {
                removed = true;
            }
        }
        self.data
            .workspace_bookmarks
            .retain(|_, entries| !entries.is_empty());
        removed
    }

    pub fn update_bookmark(
        &mut self,
        request: BrowserUpdateBookmarkRequest,
        now: i64,
    ) -> Result<BrowserBookmarksSnapshot, BrowserDataError> {
        let id = request.id.trim();
        if id.is_empty() {
            return Err(BrowserDataError::invalid("bookmark id must not be empty"));
        }
        let (url, title) = Self::normalized_bookmark_input(&request.url, &request.title)?;
        let mut found = false;
        let mut stale: Vec<(String, String)> = Vec::new();
        for folder in &mut self.data.folders {
            if let Some(index) = folder.entries.iter().position(|entry| entry.id == id) {
                if folder
                    .entries
                    .iter()
                    .enumerate()
                    .any(|(other_index, other)| {
                        other_index != index && other.url == url && other.title == title
                    })
                {
                    return Err(BrowserDataError::conflict(
                        "a bookmark with the same URL and title already exists in this folder",
                    ));
                }
                let entry = &mut folder.entries[index];
                stale.push((entry.url.clone(), entry.title.clone()));
                entry.url = url.clone();
                entry.title = title.clone();
                entry.last_modified_at = now;
                found = true;
                break;
            }
        }
        if !found {
            for entries in self.data.workspace_bookmarks.values_mut() {
                if let Some(index) = entries.iter().position(|entry| entry.id == id) {
                    if entries.iter().enumerate().any(|(other_index, other)| {
                        other_index != index && other.url == url && other.title == title
                    }) {
                        return Err(BrowserDataError::conflict(
                            "a bookmark with the same URL and title already exists in this workspace",
                        ));
                    }
                    let entry = &mut entries[index];
                    stale.push((entry.url.clone(), entry.title.clone()));
                    entry.url = url.clone();
                    entry.title = title.clone();
                    entry.last_modified_at = now;
                    found = true;
                    break;
                }
            }
        }
        if !found {
            return Err(BrowserDataError::not_found(format!(
                "bookmark not found: {id}"
            )));
        }
        self.ensure_index(&url, &title);
        for (old_url, old_title) in stale {
            if old_url != url || old_title != title {
                self.prune_index_tuple(&old_url, &old_title);
            }
        }
        self.persist()?;
        Ok(self.bookmarks_snapshot())
    }

    pub fn remove_bookmark(
        &mut self,
        request: BrowserRemoveBookmarkRequest,
    ) -> Result<BrowserBookmarksSnapshot, BrowserDataError> {
        let id = request.id.trim();
        if id.is_empty() {
            return Err(BrowserDataError::invalid("bookmark id must not be empty"));
        }
        let mut removed: Vec<(String, String)> = Vec::new();
        let mut any = false;
        for folder in &mut self.data.folders {
            if let Some(scope) = request.folder_id.as_deref()
                && folder.id != scope
            {
                continue;
            }
            folder.entries.retain(|entry| {
                let matches =
                    entry.id == id && (request.url.is_empty() || entry.url == request.url);
                if matches {
                    removed.push((entry.url.clone(), entry.title.clone()));
                }
                !matches
            });
            any |= !removed.is_empty();
        }
        if !any {
            for entries in self.data.workspace_bookmarks.values_mut() {
                let before = entries.len();
                let mut removed_here = Vec::new();
                entries.retain(|entry| {
                    let matches =
                        entry.id == id && (request.url.is_empty() || entry.url == request.url);
                    if matches {
                        removed_here.push((entry.url.clone(), entry.title.clone()));
                    }
                    !matches
                });
                if entries.len() != before {
                    removed.extend(removed_here);
                    any = true;
                }
            }
            self.data
                .workspace_bookmarks
                .retain(|_, entries| !entries.is_empty());
        }
        if !any {
            return Err(BrowserDataError::not_found(format!(
                "bookmark not found: {id}"
            )));
        }
        for (url, title) in removed {
            self.prune_index_tuple(&url, &title);
        }
        self.persist()?;
        Ok(self.bookmarks_snapshot())
    }

    pub fn remove_bookmarks_for_url(
        &mut self,
        request: BrowserRemoveBookmarkUrlRequest,
    ) -> Result<BrowserBookmarksSnapshot, BrowserDataError> {
        let target = request.url.trim();
        if target.is_empty() {
            return Err(BrowserDataError::invalid("url must not be empty"));
        }
        let key = adlo_protocol::bookmark_url_key(target);
        let mut removed: Vec<(String, String)> = Vec::new();
        for folder in &mut self.data.folders {
            folder.entries.retain(|entry| {
                let matches =
                    !entry.url.is_empty() && adlo_protocol::bookmark_url_key(&entry.url) == key;
                if matches {
                    removed.push((entry.url.clone(), entry.title.clone()));
                }
                !matches
            });
        }
        for entries in self.data.workspace_bookmarks.values_mut() {
            entries.retain(|entry| {
                let matches =
                    !entry.url.is_empty() && adlo_protocol::bookmark_url_key(&entry.url) == key;
                if matches {
                    removed.push((entry.url.clone(), entry.title.clone()));
                }
                !matches
            });
        }
        self.data
            .workspace_bookmarks
            .retain(|_, entries| !entries.is_empty());
        self.data
            .bookmarks
            .retain(|entry| adlo_protocol::bookmark_url_key(&entry.url) != key);
        for (url, title) in removed {
            self.prune_index_tuple(&url, &title);
        }
        self.persist()?;
        Ok(self.bookmarks_snapshot())
    }

    pub fn delete_all_bookmarks(&mut self) -> Result<BrowserBookmarksSnapshot, BrowserDataError> {
        for folder in &mut self.data.folders {
            folder.entries.clear();
        }
        self.data.workspace_bookmarks.clear();
        self.data.bookmarks.clear();
        self.persist()?;
        Ok(self.bookmarks_snapshot())
    }

    pub fn create_folder(
        &mut self,
        request: BrowserCreateFolderRequest,
        now: i64,
    ) -> Result<BrowserBookmarksSnapshot, BrowserDataError> {
        let name = request.name.trim();
        let name = if name.is_empty() {
            return Err(BrowserDataError::invalid("folder name must not be empty"));
        } else {
            name.to_string()
        };
        if name.len() > 256 {
            return Err(BrowserDataError::invalid("folder name is too long"));
        }
        let parent_type = request
            .parent_type
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        if let Some(kind) = parent_type.as_deref()
            && kind != "folder"
            && kind != "workspace"
        {
            return Err(BrowserDataError::invalid(format!(
                "unsupported folder parent type: {kind}"
            )));
        }
        let parent_id = request
            .parent_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        if let Some(parent_id) = parent_id.as_deref()
            && parent_type.as_deref() != Some("workspace")
            && !self
                .data
                .folders
                .iter()
                .any(|folder| folder.id == parent_id)
        {
            return Err(BrowserDataError::not_found(format!(
                "parent folder not found: {parent_id}"
            )));
        }
        let parent_type = if parent_id.is_none() {
            None
        } else if parent_type.as_deref() == Some("workspace") {
            Some("workspace".to_string())
        } else {
            Some("folder".to_string())
        };
        let id = self.next_id("bookmark-folder");
        self.data.folders.push(BrowserBookmarkFolder {
            id,
            name,
            created_at: now,
            is_user_created: true,
            parent_id,
            parent_type,
            entries: Vec::new(),
        });
        self.persist()?;
        Ok(self.bookmarks_snapshot())
    }

    pub fn update_folder(
        &mut self,
        request: BrowserUpdateFolderRequest,
    ) -> Result<BrowserBookmarksSnapshot, BrowserDataError> {
        let id = request.id.trim();
        let name = request.name.trim();
        if name.is_empty() {
            return Err(BrowserDataError::invalid("folder name must not be empty"));
        }
        if name.len() > 256 {
            return Err(BrowserDataError::invalid("folder name is too long"));
        }
        let folder = self
            .data
            .folders
            .iter_mut()
            .find(|folder| folder.id == id)
            .ok_or_else(|| BrowserDataError::not_found(format!("folder not found: {id}")))?;
        folder.name = name.to_string();
        self.persist()?;
        Ok(self.bookmarks_snapshot())
    }

    pub fn delete_folder(
        &mut self,
        request: BrowserDeleteFolderRequest,
    ) -> Result<BrowserBookmarksSnapshot, BrowserDataError> {
        let id = request.id.trim();
        if !self.data.folders.iter().any(|folder| folder.id == id) {
            return Err(BrowserDataError::not_found(format!(
                "folder not found: {id}"
            )));
        }
        let mut ids = BTreeSet::new();
        ids.insert(id.to_string());
        loop {
            let before = ids.len();
            for folder in &self.data.folders {
                if folder
                    .parent_id
                    .as_deref()
                    .is_some_and(|parent| ids.contains(parent))
                {
                    ids.insert(folder.id.clone());
                }
            }
            if ids.len() == before {
                break;
            }
        }
        let mut removed: Vec<(String, String)> = Vec::new();
        let mut kept = Vec::with_capacity(self.data.folders.len());
        for folder in self.data.folders.drain(..) {
            if ids.contains(&folder.id) {
                removed.extend(
                    folder
                        .entries
                        .into_iter()
                        .map(|entry| (entry.url, entry.title)),
                );
            } else {
                kept.push(folder);
            }
        }
        self.data.folders = kept;
        for (url, title) in removed {
            self.prune_index_tuple(&url, &title);
        }
        self.persist()?;
        Ok(self.bookmarks_snapshot())
    }

    pub fn import_bookmarks(
        &mut self,
        html: &str,
        now: i64,
    ) -> Result<BrowserBookmarksImportResponse, BrowserDataError> {
        if html.len() > BROWSER_BOOKMARK_IMPORT_LIMIT_BYTES {
            return Err(BrowserDataError::invalid(format!(
                "bookmark import exceeds the {} byte limit",
                BROWSER_BOOKMARK_IMPORT_LIMIT_BYTES
            )));
        }
        let (root_name, nodes, invalid) = parse_bookmark_html(html, now);
        let mut existing: BTreeSet<(String, String)> = self
            .data
            .bookmarks
            .iter()
            .map(|entry| (entry.url.clone(), entry.title.clone()))
            .collect();
        for folder in &self.data.folders {
            for entry in &folder.entries {
                existing.insert((entry.url.clone(), entry.title.clone()));
            }
        }
        for entries in self.data.workspace_bookmarks.values() {
            for entry in entries {
                existing.insert((entry.url.clone(), entry.title.clone()));
            }
        }
        let mut counter = self.data.next_id;
        let mut pending_folders: Vec<BrowserBookmarkFolder> = Vec::new();
        let mut pending_index: Vec<BrowserBookmarkIndexEntry> = Vec::new();
        let mut imported = 0usize;
        let mut skipped = 0usize;
        let mut folders_created = 0usize;
        if !nodes.is_empty() {
            let root_folder_name = if root_name.trim().is_empty() {
                "Imported Bookmarks".to_string()
            } else {
                root_name.trim().to_string()
            };
            let root_id = alloc_id(&mut counter, "bookmark-folder");
            pending_folders.push(BrowserBookmarkFolder {
                id: root_id.clone(),
                name: root_folder_name,
                created_at: now,
                is_user_created: true,
                parent_id: None,
                parent_type: None,
                entries: Vec::new(),
            });
            folders_created += 1;
            import_bookmark_nodes(
                &nodes,
                &root_id,
                now,
                &mut existing,
                &mut counter,
                &mut imported,
                &mut skipped,
                &mut folders_created,
                &mut pending_folders,
                &mut pending_index,
            );
            let root_empty = pending_folders
                .first()
                .is_some_and(|folder| folder.entries.is_empty())
                && !pending_folders
                    .iter()
                    .skip(1)
                    .any(|folder| folder.parent_id.as_deref() == Some(root_id.as_str()));
            if root_empty {
                pending_folders.clear();
                folders_created = 0;
            }
        }
        self.data.next_id = self.data.next_id.max(counter);
        self.data.folders.extend(pending_folders);
        for entry in pending_index {
            if !self
                .data
                .bookmarks
                .iter()
                .any(|existing| existing.url == entry.url && existing.title == entry.title)
            {
                self.data.bookmarks.push(entry);
            }
        }
        self.persist()?;
        Ok(BrowserBookmarksImportResponse {
            snapshot: self.bookmarks_snapshot(),
            imported,
            skipped,
            invalid,
            folders_created,
        })
    }

    pub fn export_bookmarks(&self) -> BrowserBookmarksExportResponse {
        let nodes = bookmarks_to_transfer_nodes(&self.data.folders, &self.data.workspace_bookmarks);
        BrowserBookmarksExportResponse {
            html: serialize_bookmark_html("Bookmarks", &nodes),
        }
    }

    // ---- history ----

    pub fn history_response(&self, query: Option<&str>) -> BrowserHistoryResponse {
        let needle = query.map(str::trim).filter(|value| !value.is_empty());
        let entries = match needle {
            None => self.data.history.clone(),
            Some(needle) => {
                let needle = needle.to_lowercase();
                self.data
                    .history
                    .iter()
                    .filter(|entry| {
                        entry.title.to_lowercase().contains(&needle)
                            || entry.url.to_lowercase().contains(&needle)
                    })
                    .cloned()
                    .collect()
            }
        };
        BrowserHistoryResponse {
            total: self.data.history.len(),
            entries,
            retention_days: BROWSER_HISTORY_RETENTION_DAYS,
            max_entries: BROWSER_HISTORY_MAX_ENTRIES,
        }
    }

    fn prune_history(history: Vec<BrowserHistoryEntry>, now: i64) -> Vec<BrowserHistoryEntry> {
        let cutoff = now - BROWSER_HISTORY_RETENTION_DAYS * 24 * 60 * 60 * 1000;
        history
            .into_iter()
            .filter(|entry| entry.visited_at >= cutoff)
            .take(BROWSER_HISTORY_MAX_ENTRIES)
            .collect()
    }

    pub fn record_history(
        &mut self,
        request: BrowserHistoryRecordRequest,
        now: i64,
    ) -> Result<BrowserHistoryResponse, BrowserDataError> {
        let raw = request.url.trim();
        if raw.is_empty() {
            return Err(BrowserDataError::invalid("history url must not be empty"));
        }
        if !is_history_candidate(raw) {
            return Ok(self.history_response(None));
        }
        let url = strip_token_param(raw);
        let title = request.title.trim().to_string();
        let doc_key = history_document_key(&url);

        if let Some(newest) = self.data.history.first() {
            if now.saturating_sub(newest.visited_at) <= BROWSER_HISTORY_COALESCE_WINDOW_MS
                && now >= newest.visited_at
                && history_document_key(&newest.url) == doc_key
            {
                let new_title_ok = !is_placeholder_title(&title, &url);
                let old_title_ok = !is_placeholder_title(&newest.title, &newest.url);
                let merged_title = if new_title_ok {
                    title.clone()
                } else if old_title_ok {
                    newest.title.clone()
                } else if title.is_empty() {
                    url.clone()
                } else {
                    title.clone()
                };
                let merged = BrowserHistoryEntry {
                    id: newest.id.clone(),
                    url,
                    title: merged_title,
                    visited_at: now,
                };
                let mut history = self.data.history.clone();
                history[0] = merged;
                self.data.history = Self::prune_history(history, now);
                self.persist()?;
                return Ok(self.history_response(None));
            }
        }
        let dedup = history_dedup_key(&url);
        let today = history_day_key(now);
        let mut history: Vec<BrowserHistoryEntry> = self
            .data
            .history
            .clone()
            .into_iter()
            .filter(|entry| {
                !(history_dedup_key(&entry.url) == dedup
                    && history_day_key(entry.visited_at) == today)
            })
            .collect();
        let id = self.next_id("history");
        history.insert(
            0,
            BrowserHistoryEntry {
                id,
                url: url.clone(),
                title: if title.is_empty() { url } else { title },
                visited_at: now,
            },
        );
        self.data.history = Self::prune_history(history, now);
        self.persist()?;
        Ok(self.history_response(None))
    }

    pub fn update_history_title(
        &mut self,
        request: BrowserHistoryTitleRequest,
    ) -> Result<BrowserHistoryResponse, BrowserDataError> {
        let url = strip_token_param(request.url.trim());
        if url.is_empty() {
            return Err(BrowserDataError::invalid("history url must not be empty"));
        }
        let title = request.title.trim().to_string();
        if is_placeholder_title(&title, &url) {
            return Ok(self.history_response(None));
        }
        let dedup = history_dedup_key(&url);
        let mut changed = false;
        for entry in &mut self.data.history {
            if history_dedup_key(&entry.url) == dedup && entry.title != title {
                entry.title = title.clone();
                changed = true;
            }
        }
        if changed {
            self.persist()?;
        }
        Ok(self.history_response(None))
    }

    pub fn update_history_url(
        &mut self,
        request: BrowserHistoryUrlRequest,
    ) -> Result<BrowserHistoryResponse, BrowserDataError> {
        let old_url = strip_token_param(request.old_url.trim());
        let new_url = strip_token_param(request.new_url.trim());
        if old_url.is_empty() || new_url.is_empty() {
            return Err(BrowserDataError::invalid(
                "oldUrl and newUrl must not be empty",
            ));
        }
        if old_url == new_url {
            return Ok(self.history_response(None));
        }
        let old_key = history_dedup_key(&old_url);
        let new_key = history_dedup_key(&new_url);
        if old_key == new_key {
            return Ok(self.history_response(None));
        }
        let Some(target_index) = self
            .data
            .history
            .iter()
            .position(|entry| history_dedup_key(&entry.url) == old_key)
        else {
            return Ok(self.history_response(None));
        };
        let target = self.data.history[target_index].clone();
        if let Some(existing_index) = self
            .data
            .history
            .iter()
            .position(|entry| history_dedup_key(&entry.url) == new_key)
        {
            let existing_placeholder = is_placeholder_title(
                &self.data.history[existing_index].title,
                &self.data.history[existing_index].url,
            );
            let target_better = !is_placeholder_title(&target.title, &target.url);
            if existing_placeholder && target_better {
                self.data.history[existing_index].title = target.title.clone();
            }
            self.data.history.remove(target_index);
        } else {
            self.data.history[target_index].url = new_url;
        }
        self.persist()?;
        Ok(self.history_response(None))
    }

    pub fn delete_history(
        &mut self,
        request: BrowserHistoryDeleteRequest,
    ) -> Result<BrowserHistoryResponse, BrowserDataError> {
        if let Some(id) = request
            .id
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            let before = self.data.history.len();
            self.data.history.retain(|entry| entry.id != id);
            if self.data.history.len() == before {
                return Err(BrowserDataError::not_found(format!(
                    "history entry not found: {id}"
                )));
            }
            self.persist()?;
            return Ok(self.history_response(None));
        }
        let level = request.level.as_deref().unwrap_or_default().trim();
        let key = request.key.as_deref().unwrap_or_default().trim();
        match level {
            "label" | "all" | "" => {
                self.data.history.clear();
            }
            "year" => {
                if key.len() != 4 || !key.chars().all(|ch| ch.is_ascii_digit()) {
                    return Err(BrowserDataError::invalid("year key must be YYYY"));
                }
                self.data
                    .history
                    .retain(|entry| history_year_key(entry.visited_at) != key);
            }
            "month" => {
                if !valid_date_key(key, 7) {
                    return Err(BrowserDataError::invalid("month key must be YYYY-MM"));
                }
                self.data
                    .history
                    .retain(|entry| history_month_key(entry.visited_at) != key);
            }
            "day" => {
                if !valid_date_key(key, 10) {
                    return Err(BrowserDataError::invalid("day key must be YYYY-MM-DD"));
                }
                self.data
                    .history
                    .retain(|entry| history_day_key(entry.visited_at) != key);
            }
            other => {
                return Err(BrowserDataError::invalid(format!(
                    "unsupported history delete level: {other}"
                )));
            }
        }
        self.persist()?;
        Ok(self.history_response(None))
    }

    pub fn clear_history(&mut self) -> Result<BrowserHistoryResponse, BrowserDataError> {
        self.data.history.clear();
        self.persist()?;
        Ok(self.history_response(None))
    }

    // ---- search engines ----

    fn search_engines_merged(&self) -> Vec<BrowserSearchEngine> {
        let mut builtins = builtin_search_engines();
        let default_id = if self.data.default_search_engine_id.is_empty() {
            DEFAULT_SEARCH_ENGINE_ID.to_string()
        } else {
            self.data.default_search_engine_id.clone()
        };
        for engine in &mut builtins {
            engine.is_default = engine.id == default_id;
        }
        let custom: Vec<BrowserSearchEngine> = self
            .data
            .custom_search_engines
            .iter()
            .filter(|engine| !engine.is_built_in)
            .map(|engine| BrowserSearchEngine {
                id: engine.id.clone(),
                name: engine.name.clone(),
                url_template: engine.url_template.clone(),
                is_built_in: false,
                is_default: engine.id == default_id,
                favicon_url: engine.favicon_url.clone(),
            })
            .collect();
        let mut merged = builtins;
        merged.extend(custom);
        if !merged.iter().any(|engine| engine.is_default)
            && let Some(first) = merged.first_mut()
        {
            first.is_default = true;
        }
        merged
    }

    pub fn search_engines_snapshot(&self) -> BrowserSearchEnginesSnapshot {
        let engines = self.search_engines_merged();
        let default_engine_id = engines
            .iter()
            .find(|engine| engine.is_default)
            .map(|engine| engine.id.clone())
            .or_else(|| default_search_engine(&engines).map(|engine| engine.id.clone()))
            .unwrap_or_else(|| DEFAULT_SEARCH_ENGINE_ID.to_string());
        BrowserSearchEnginesSnapshot {
            engines,
            default_engine_id,
        }
    }

    pub fn select_search_engine(
        &mut self,
        id: &str,
    ) -> Result<BrowserSearchEnginesSnapshot, BrowserDataError> {
        let id = id.trim();
        if !self
            .search_engines_merged()
            .iter()
            .any(|engine| engine.id == id)
        {
            return Err(BrowserDataError::not_found(format!(
                "search engine not found: {id}"
            )));
        }
        self.data.default_search_engine_id = id.to_string();
        self.persist()?;
        Ok(self.search_engines_snapshot())
    }

    pub fn save_search_engine(
        &mut self,
        request: BrowserSearchEngineSaveRequest,
    ) -> Result<BrowserSearchEnginesSnapshot, BrowserDataError> {
        let template = request.url_template.trim().to_string();
        validate_search_engine_template(&template).map_err(BrowserDataError::invalid)?;
        let mut name = request.name.trim().to_string();
        if name.len() > 128 {
            return Err(BrowserDataError::invalid("search engine name is too long"));
        }
        if name.is_empty() {
            let domain = template
                .split("://")
                .nth(1)
                .and_then(|rest| rest.split('/').next())
                .unwrap_or("")
                .trim_start_matches("www.")
                .to_string();
            if domain.is_empty() {
                return Err(BrowserDataError::invalid("search engine name is required"));
            }
            name = domain;
        }
        let Some(id) = request
            .id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
        else {
            let id = self.next_id("search-engine");
            let engine = BrowserSearchEngine {
                id,
                name,
                url_template: template,
                is_built_in: false,
                is_default: false,
                favicon_url: None,
            };
            self.data.custom_search_engines.push(engine);
            self.persist()?;
            return Ok(self.search_engines_snapshot());
        };
        if builtin_search_engines()
            .iter()
            .any(|engine| engine.id == id)
        {
            return Err(BrowserDataError::invalid(
                "built-in search engines cannot be edited",
            ));
        }
        let engine = self
            .data
            .custom_search_engines
            .iter_mut()
            .find(|engine| engine.id == id)
            .ok_or_else(|| BrowserDataError::not_found(format!("search engine not found: {id}")))?;
        engine.name = name;
        engine.url_template = template;
        self.persist()?;
        Ok(self.search_engines_snapshot())
    }

    pub fn delete_search_engine(
        &mut self,
        request: BrowserSearchEngineDeleteRequest,
    ) -> Result<BrowserSearchEnginesSnapshot, BrowserDataError> {
        let id = request.id.trim();
        if builtin_search_engines()
            .iter()
            .any(|engine| engine.id == id)
        {
            return Err(BrowserDataError::invalid(
                "built-in search engines cannot be deleted",
            ));
        }
        let before = self.data.custom_search_engines.len();
        self.data
            .custom_search_engines
            .retain(|engine| engine.id != id);
        if self.data.custom_search_engines.len() == before {
            return Err(BrowserDataError::not_found(format!(
                "search engine not found: {id}"
            )));
        }
        if self.data.default_search_engine_id == id {
            self.data.default_search_engine_id = DEFAULT_SEARCH_ENGINE_ID.to_string();
        }
        self.persist()?;
        Ok(self.search_engines_snapshot())
    }

    /// Current default engine record, used by server route handlers.
    pub fn default_engine(&self) -> BrowserSearchEngine {
        let engines = self.search_engines_merged();
        default_search_engine(&engines)
            .cloned()
            .unwrap_or_else(|| builtin_search_engines().remove(0))
    }
}

fn alloc_id(counter: &mut u64, prefix: &str) -> String {
    *counter = counter.wrapping_add(1);
    format!("{prefix}-{counter}")
}

#[allow(clippy::too_many_arguments)]
fn import_bookmark_nodes(
    nodes: &[BrowserBookmarkTransferNode],
    parent_id: &str,
    now: i64,
    existing: &mut BTreeSet<(String, String)>,
    counter: &mut u64,
    imported: &mut usize,
    skipped: &mut usize,
    folders_created: &mut usize,
    pending_folders: &mut Vec<BrowserBookmarkFolder>,
    pending_index: &mut Vec<BrowserBookmarkIndexEntry>,
) -> bool {
    let mut any = false;
    for node in nodes {
        match node {
            BrowserBookmarkTransferNode::Bookmark {
                url,
                title,
                added_at,
                last_modified_at,
                icon,
            } => {
                let url = url.trim().to_string();
                if url.is_empty() {
                    *skipped += 1;
                    continue;
                }
                let title = if title.trim().is_empty() {
                    let host = hostname_from_url(&url);
                    if host.is_empty() { url.clone() } else { host }
                } else {
                    title.trim().to_string()
                };
                if !existing.insert((url.clone(), title.clone())) {
                    *skipped += 1;
                    continue;
                }
                let Some(folder) = pending_folders
                    .iter_mut()
                    .find(|folder| folder.id == parent_id)
                else {
                    *skipped += 1;
                    continue;
                };
                folder.entries.push(BrowserBookmarkEntry {
                    id: alloc_id(counter, "bookmark"),
                    url: url.clone(),
                    title: title.clone(),
                    added_at: *added_at,
                    last_modified_at: (*last_modified_at).max(*added_at),
                    icon_uri: icon.clone(),
                    source_tab_id: None,
                });
                pending_index.push(BrowserBookmarkIndexEntry { url, title });
                *imported += 1;
                any = true;
            }
            BrowserBookmarkTransferNode::Folder { name, children } => {
                let folder_name = if name.trim().is_empty() {
                    "Folder".to_string()
                } else {
                    name.trim().to_string()
                };
                let placeholder = pending_folders.len();
                let folder_id = alloc_id(counter, "bookmark-folder");
                pending_folders.push(BrowserBookmarkFolder {
                    id: folder_id.clone(),
                    name: folder_name,
                    created_at: now,
                    is_user_created: true,
                    parent_id: Some(parent_id.to_string()),
                    parent_type: Some("folder".to_string()),
                    entries: Vec::new(),
                });
                *folders_created += 1;
                let child_any = import_bookmark_nodes(
                    children,
                    &folder_id,
                    now,
                    existing,
                    counter,
                    imported,
                    skipped,
                    folders_created,
                    pending_folders,
                    pending_index,
                );
                if child_any {
                    any = true;
                } else {
                    let removed = pending_folders.len().saturating_sub(placeholder);
                    pending_folders.truncate(placeholder);
                    *folders_created = folders_created.saturating_sub(removed);
                }
            }
        }
    }
    any
}

fn valid_date_key(key: &str, len: usize) -> bool {
    key.len() == len
        && key.chars().enumerate().all(|(index, ch)| {
            if matches!(index, 4 | 7) {
                ch == '-'
            } else {
                ch.is_ascii_digit()
            }
        })
}

fn parse_numeric_suffix(id: &str) -> u64 {
    id.rsplit('-')
        .next()
        .and_then(|part| part.parse::<u64>().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> (tempfile::TempDir, BrowserDataStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = BrowserDataStore::open(dir.path()).unwrap();
        (dir, store)
    }

    fn add_folder(store: &mut BrowserDataStore, name: &str, parent: Option<&str>) -> String {
        let before: BTreeSet<String> = store
            .bookmarks_snapshot()
            .folders
            .into_iter()
            .map(|folder| folder.id)
            .collect();
        store
            .create_folder(
                BrowserCreateFolderRequest {
                    name: name.into(),
                    parent_id: parent.map(str::to_string),
                    parent_type: parent.map(|_| "folder".to_string()),
                },
                1_000,
            )
            .unwrap();
        store
            .bookmarks_snapshot()
            .folders
            .into_iter()
            .find(|folder| !before.contains(&folder.id))
            .map(|folder| folder.id)
            .unwrap()
    }

    #[test]
    fn bookmark_folders_validation_and_cascade_persist_across_reopen() {
        let (dir, mut store) = temp_store();
        let folder_id = add_folder(&mut store, "Work", None);
        let child_id = add_folder(&mut store, "Docs", Some(&folder_id));
        let req = BrowserAddBookmarkRequest {
            url: "https://example.test/docs".into(),
            title: "Example Docs".into(),
            folder_id: Some(child_id.clone()),
            ..BrowserAddBookmarkRequest::default()
        };
        store.add_bookmark(req.clone(), 2_000).unwrap();
        let duplicate = store.add_bookmark(req, 2_001).unwrap_err();
        assert_eq!(duplicate.kind, BrowserDataErrorKind::Conflict);
        let empty_url = store
            .add_bookmark(
                BrowserAddBookmarkRequest {
                    url: "   ".into(),
                    ..BrowserAddBookmarkRequest::default()
                },
                1,
            )
            .unwrap_err();
        assert_eq!(empty_url.kind, BrowserDataErrorKind::InvalidRequest);

        let snapshot = store.bookmarks_snapshot();
        assert_eq!(snapshot.bookmarks.len(), 1);
        assert_eq!(snapshot.folders.len(), 2);
        let entry = snapshot
            .folders
            .iter()
            .find(|folder| folder.id == child_id)
            .unwrap()
            .entries
            .first()
            .unwrap()
            .clone();

        let renamed = store
            .update_folder(BrowserUpdateFolderRequest {
                id: child_id.clone(),
                name: "Documents".into(),
            })
            .unwrap();
        assert!(
            renamed
                .folders
                .iter()
                .any(|folder| folder.id == child_id && folder.name == "Documents")
        );
        let missing_folder = store
            .delete_folder(BrowserDeleteFolderRequest {
                id: "missing".into(),
            })
            .unwrap_err();
        assert_eq!(missing_folder.kind, BrowserDataErrorKind::NotFound);

        // Persistence across a simulated server restart.
        drop(store);
        let mut reopened = BrowserDataStore::open(dir.path()).unwrap();
        let snapshot = reopened.bookmarks_snapshot();
        assert_eq!(snapshot.bookmarks.len(), 1);
        assert!(
            snapshot
                .folders
                .iter()
                .any(|folder| folder.name == "Documents")
        );
        assert!(
            dir.path()
                .join("browser")
                .join("browser-data.json")
                .is_file()
        );

        // Removing the bookmark entry prunes the orphaned global index tuple.
        let removed = reopened
            .remove_bookmark(BrowserRemoveBookmarkRequest {
                id: entry.id.clone(),
                url: entry.url.clone(),
                folder_id: None,
            })
            .unwrap();
        assert!(removed.bookmarks.is_empty());
        assert!(
            !removed
                .folders
                .iter()
                .any(|folder| folder.id == child_id && !folder.entries.is_empty())
        );
        let missing_bookmark = reopened
            .remove_bookmark(BrowserRemoveBookmarkRequest {
                id: entry.id,
                url: entry.url,
                folder_id: None,
            })
            .unwrap_err();
        assert_eq!(missing_bookmark.kind, BrowserDataErrorKind::NotFound);

        // Cascade folder deletion removes descendant folders and index tuples.
        let req = BrowserAddBookmarkRequest {
            url: "https://example.test/nested".into(),
            title: "Nested".into(),
            folder_id: Some(child_id.clone()),
            ..BrowserAddBookmarkRequest::default()
        };
        reopened.add_bookmark(req, 3_000).unwrap();
        let deleted = reopened
            .delete_folder(BrowserDeleteFolderRequest { id: folder_id })
            .unwrap();
        assert!(deleted.folders.is_empty());
        assert!(deleted.bookmarks.is_empty());
    }

    #[test]
    fn workspace_bookmarks_toggle_and_remove_url_are_consistent() {
        let (dir, mut store) = temp_store();
        let added = store
            .add_bookmark(
                BrowserAddBookmarkRequest {
                    url: "https://ws.test/a".into(),
                    title: "WS".into(),
                    workspace_id: Some("ws-1".into()),
                    source_tab_id: Some("browser-1".into()),
                    ..BrowserAddBookmarkRequest::default()
                },
                10,
            )
            .unwrap();
        assert_eq!(added.workspace_bookmarks["ws-1"].len(), 1);
        let dup = store.add_bookmark(
            BrowserAddBookmarkRequest {
                url: "https://ws.test/a".into(),
                title: "WS".into(),
                workspace_id: Some("ws-1".into()),
                ..BrowserAddBookmarkRequest::default()
            },
            11,
        );
        assert_eq!(dup.unwrap_err().kind, BrowserDataErrorKind::Conflict);

        let toggled = store
            .toggle_bookmark(
                BrowserToggleBookmarkRequest {
                    url: "https://index.test/".into(),
                    title: "Index".into(),
                },
                12,
            )
            .unwrap();
        assert_eq!(toggled.bookmarks.len(), 2);
        assert!(
            toggled
                .bookmarks
                .iter()
                .any(|entry| entry.url == "https://index.test/")
        );
        let cleared = store
            .remove_bookmarks_for_url(BrowserRemoveBookmarkUrlRequest {
                url: "https://index.test".into(),
            })
            .unwrap();
        assert!(
            !cleared
                .bookmarks
                .iter()
                .any(|entry| entry.url == "https://index.test/")
        );

        let workspace_cleared = store
            .remove_bookmarks_for_url(BrowserRemoveBookmarkUrlRequest {
                url: "https://ws.test/a".into(),
            })
            .unwrap();
        assert!(workspace_cleared.workspace_bookmarks.is_empty());
        assert!(workspace_cleared.bookmarks.is_empty());

        let clear_all = store
            .add_bookmark(
                BrowserAddBookmarkRequest {
                    url: "https://keep.test/".into(),
                    title: "Keep".into(),
                    new_folder_name: Some("Saved".into()),
                    ..BrowserAddBookmarkRequest::default()
                },
                20,
            )
            .unwrap();
        assert_eq!(clear_all.folders.len(), 1);
        let after = store.delete_all_bookmarks().unwrap();
        assert!(after.bookmarks.is_empty());
        assert_eq!(after.folders.len(), 1, "folder structure must be kept");
        assert!(after.folders[0].entries.is_empty());
        drop(store);
        let reopened = BrowserDataStore::open(dir.path()).unwrap();
        assert!(reopened.bookmarks_snapshot().bookmarks.is_empty());
    }

    #[test]
    fn history_strips_token_coalesces_dedupes_and_prunes_retention() {
        let (_dir, mut store) = temp_store();
        let base = 1_700_000_000_000_i64;
        store
            .record_history(
                BrowserHistoryRecordRequest {
                    url: "https://site.test/page?token=secret&x=1".into(),
                    title: "Site".into(),
                },
                base,
            )
            .unwrap();
        let first = &store.history_response(None).entries[0];
        assert_eq!(first.url, "https://site.test/page?x=1");
        assert_eq!(first.title, "Site");

        // Same document URL variant inside the 2s coalescing window merges.
        let merged = store
            .record_history(
                BrowserHistoryRecordRequest {
                    url: "https://site.test/page?x=1&from_nav=1".into(),
                    title: "Better Site Title".into(),
                },
                base + 1_500,
            )
            .unwrap();
        assert_eq!(merged.entries.len(), 1);
        assert_eq!(merged.entries[0].title, "Better Site Title");
        assert_eq!(merged.entries[0].visited_at, base + 1_500);

        // Same day same dedup key after the window still dedupes.
        let deduped = store
            .record_history(
                BrowserHistoryRecordRequest {
                    url: "https://www.site.test/page/?x=1&from_nav=1&utm_source=news".into(),
                    title: "Better Site Title".into(),
                },
                base + 50_000,
            )
            .unwrap();
        assert_eq!(deduped.entries.len(), 1);

        // Different content identity on the same path stays a separate entry.
        let other = store
            .record_history(
                BrowserHistoryRecordRequest {
                    url: "https://site.test/page?x=2".into(),
                    title: "Other".into(),
                },
                base + 53_000,
            )
            .unwrap();
        assert_eq!(other.entries.len(), 2);

        // Next day keeps a fresh entry.
        let next_day = base + 86_400_000 + 50_200;
        let day2 = store
            .record_history(
                BrowserHistoryRecordRequest {
                    url: "https://site.test/page?x=1".into(),
                    title: "Better Site Title".into(),
                },
                next_day,
            )
            .unwrap();
        assert_eq!(day2.entries.len(), 3);

        // 180-day retention filters expired entries.
        let far_future = next_day + (BROWSER_HISTORY_RETENTION_DAYS + 1) * 86_400_000;
        let pruned = store
            .record_history(
                BrowserHistoryRecordRequest {
                    url: "https://fresh.test/".into(),
                    title: "Fresh".into(),
                },
                far_future,
            )
            .unwrap();
        assert_eq!(pruned.entries.len(), 1);
        assert_eq!(pruned.entries[0].url, "https://fresh.test/");

        // Title updates ignore placeholders; URL updates rewrite the newest match.
        let ignored = store
            .update_history_title(BrowserHistoryTitleRequest {
                url: "https://fresh.test/".into(),
                title: "https://fresh.test/".into(),
            })
            .unwrap();
        assert_eq!(ignored.entries[0].title, "Fresh");
        let titled = store
            .update_history_title(BrowserHistoryTitleRequest {
                url: "https://fresh.test/".into(),
                title: "Fresh Title".into(),
            })
            .unwrap();
        assert_eq!(titled.entries[0].title, "Fresh Title");
        let moved = store
            .update_history_url(BrowserHistoryUrlRequest {
                old_url: "https://fresh.test/".into(),
                new_url: "https://fresh.test/final?token=abc".into(),
            })
            .unwrap();
        assert_eq!(moved.entries[0].url, "https://fresh.test/final");

        // Delete levels.
        let second_day = far_future + 86_400_000;
        store
            .record_history(
                BrowserHistoryRecordRequest {
                    url: "https://next.test/".into(),
                    title: "Next".into(),
                },
                second_day,
            )
            .unwrap();
        let day_key = history_day_key(far_future);
        let after_day = store
            .delete_history(BrowserHistoryDeleteRequest {
                id: None,
                level: Some("day".into()),
                key: Some(day_key),
            })
            .unwrap();
        assert_eq!(after_day.entries.len(), 1);
        assert_eq!(after_day.entries[0].url, "https://next.test/");
        assert_eq!(
            store
                .delete_history(BrowserHistoryDeleteRequest {
                    id: None,
                    level: Some("year".into()),
                    key: Some("bad".into()),
                })
                .unwrap_err()
                .kind,
            BrowserDataErrorKind::InvalidRequest
        );
        let cleared = store.clear_history().unwrap();
        assert!(cleared.entries.is_empty());
        assert!(cleared.total == 0);
    }

    #[test]
    fn history_caps_entries_at_maximum() {
        let (_dir, mut store) = temp_store();
        let base = 1_700_000_000_000_i64;
        for index in 0..(BROWSER_HISTORY_MAX_ENTRIES + 5) {
            store
                .record_history(
                    BrowserHistoryRecordRequest {
                        url: format!("https://cap.test/{}", index),
                        title: format!("Cap {index}"),
                    },
                    base + index as i64,
                )
                .unwrap();
        }
        let response = store.history_response(None);
        assert_eq!(response.entries.len(), BROWSER_HISTORY_MAX_ENTRIES);
        assert_eq!(response.max_entries, BROWSER_HISTORY_MAX_ENTRIES);
        assert_eq!(response.retention_days, BROWSER_HISTORY_RETENTION_DAYS);
        assert_eq!(
            response.entries[0].url,
            format!("https://cap.test/{}", BROWSER_HISTORY_MAX_ENTRIES + 4)
        );
    }

    #[test]
    fn search_engine_management_validates_and_persists() {
        let (dir, mut store) = temp_store();
        let initial = store.search_engines_snapshot();
        assert_eq!(initial.engines.len(), 7);
        assert_eq!(initial.default_engine_id, "google");
        assert!(initial.engines.iter().any(|engine| engine.name == "Bing"));
        assert!(
            initial
                .engines
                .iter()
                .any(|engine| engine.name == "DuckDuckGo")
        );

        let invalid = store
            .save_search_engine(BrowserSearchEngineSaveRequest {
                id: None,
                name: "Bad".into(),
                url_template: "https://bad.test/search".into(),
            })
            .unwrap_err();
        assert_eq!(invalid.kind, BrowserDataErrorKind::InvalidRequest);

        let saved = store
            .save_search_engine(BrowserSearchEngineSaveRequest {
                id: None,
                name: "My Search".into(),
                url_template: "https://search.test/?q=%s".into(),
            })
            .unwrap();
        let custom = saved
            .engines
            .iter()
            .find(|engine| engine.name == "My Search")
            .unwrap()
            .clone();
        assert!(!custom.is_built_in);
        let custom_id = custom.id.clone();

        let selected = store.select_search_engine(&custom_id).unwrap();
        assert_eq!(selected.default_engine_id, custom_id);
        assert!(
            selected
                .engines
                .iter()
                .find(|engine| engine.id == custom_id)
                .unwrap()
                .is_default
        );

        let updated = store
            .save_search_engine(BrowserSearchEngineSaveRequest {
                id: Some(custom_id.clone()),
                name: "Renamed Search".into(),
                url_template: "https://search.test/find?q=%s".into(),
            })
            .unwrap();
        assert!(
            updated
                .engines
                .iter()
                .any(|engine| engine.id == custom_id && engine.name == "Renamed Search")
        );
        assert_eq!(
            store
                .save_search_engine(BrowserSearchEngineSaveRequest {
                    id: Some("google".into()),
                    name: "Google".into(),
                    url_template: "https://www.google.com/search?q=%s".into(),
                })
                .unwrap_err()
                .kind,
            BrowserDataErrorKind::InvalidRequest
        );
        assert_eq!(
            store
                .delete_search_engine(BrowserSearchEngineDeleteRequest { id: "bing".into() })
                .unwrap_err()
                .kind,
            BrowserDataErrorKind::InvalidRequest
        );

        drop(store);
        let mut reopened = BrowserDataStore::open(dir.path()).unwrap();
        let persisted = reopened.search_engines_snapshot();
        assert_eq!(persisted.default_engine_id, custom_id);
        assert!(
            persisted
                .engines
                .iter()
                .any(|engine| engine.id == custom_id && engine.name == "Renamed Search")
        );
        let deleted = reopened
            .delete_search_engine(BrowserSearchEngineDeleteRequest {
                id: custom_id.clone(),
            })
            .unwrap();
        assert_eq!(deleted.default_engine_id, "google");
        assert!(!deleted.engines.iter().any(|engine| engine.id == custom_id));
        assert_eq!(
            reopened
                .delete_search_engine(BrowserSearchEngineDeleteRequest { id: custom_id })
                .unwrap_err()
                .kind,
            BrowserDataErrorKind::NotFound
        );
    }

    #[test]
    fn netscape_import_export_round_trips_and_skips_duplicates() {
        let (_dir, mut store) = temp_store();
        let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<TITLE>My Bookmarks</TITLE>
<H1>My Bookmarks</H1>
<DL><p>
    <DT><H3>Folder A</H3>
    <DL><p>
        <DT><A HREF="https://a.test/" ADD_DATE="1700000000">Alpha</A>
        <DT><H3>Nested B</H3>
        <DL><p>
            <DT><A HREF="https://b.test/path" ADD_DATE="1700000100">Beta</A>
            <DT><A HREF="javascript:alert(1)">Bad</A>
        </DL><p>
    </DL><p>
    <DT><A HREF="https://top.test/" ADD_DATE="1700000200">Top</A>
</DL><p>"#;
        let imported = store.import_bookmarks(html, 1_700_000_000_000).unwrap();
        assert_eq!(imported.imported, 3);
        assert_eq!(imported.invalid, 1);
        assert_eq!(imported.skipped, 0);
        assert!(imported.folders_created >= 3);
        let folder_a = imported
            .snapshot
            .folders
            .iter()
            .find(|folder| folder.name == "Folder A")
            .expect("folder A imported");
        assert_eq!(folder_a.entries.len(), 1);
        assert_eq!(folder_a.entries[0].url, "https://a.test/");
        let nested = imported
            .snapshot
            .folders
            .iter()
            .find(|folder| folder.name == "Nested B")
            .expect("nested folder imported");
        assert_eq!(nested.entries[0].url, "https://b.test/path");
        assert_eq!(nested.parent_id.as_deref(), Some(folder_a.id.as_str()));
        assert!(
            imported
                .snapshot
                .bookmarks
                .iter()
                .any(|entry| entry.url == "https://top.test/")
        );

        // Re-importing the same file skips duplicates and creates no new folders.
        let folders_before = imported.snapshot.folders.len();
        let again = store.import_bookmarks(html, 1_700_000_100_000).unwrap();
        assert_eq!(again.imported, 0);
        assert_eq!(again.skipped, 3);
        assert_eq!(again.snapshot.folders.len(), folders_before);

        let exported = store.export_bookmarks();
        assert!(
            exported
                .html
                .contains("<!DOCTYPE NETSCAPE-Bookmark-file-1>")
        );
        assert!(exported.html.contains("HREF=\"https://a.test/\""));
        assert!(exported.html.contains("<H3>Folder A</H3>"));
        assert!(exported.html.contains("<H3>Nested B</H3>"));

        // Round-trip into a fresh store.
        let (_dir2, mut fresh) = temp_store();
        let round_trip = fresh
            .import_bookmarks(&exported.html, 1_700_000_200_000)
            .unwrap();
        assert_eq!(round_trip.imported, 3);
        assert_eq!(round_trip.invalid, 0);

        let too_large = "x".repeat(BROWSER_BOOKMARK_IMPORT_LIMIT_BYTES + 1);
        assert_eq!(
            fresh.import_bookmarks(&too_large, 1).unwrap_err().kind,
            BrowserDataErrorKind::InvalidRequest
        );
    }
}
