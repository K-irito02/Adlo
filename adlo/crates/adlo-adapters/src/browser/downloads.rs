//! Persisted browser download ledger and settings owned by the adapter.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use adlo_protocol::{
    BrowserDownloadMode, BrowserDownloadRecord, BrowserDownloadSettings,
    BrowserDownloadSettingsRequest, BrowserDownloadState,
};
use serde::{Deserialize, Serialize};

use super::BrowserError;
use super::wire::EngineDownloadFile;

/// Bound persisted download history so the ledger file stays small.
pub const MAX_DOWNLOAD_HISTORY: usize = 200;

/// What the platform opener should do with a validated local path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadOpenKind {
    OpenFile,
    RevealFile,
    OpenFolder,
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

/// Platform default download directory (honors OS overrides).
pub fn system_download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Downloads")))
        .unwrap_or_else(|| std::env::temp_dir().join("adlo-downloads"))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedDownloads {
    #[serde(default = "default_version")]
    version: u32,
    #[serde(default)]
    settings: Option<BrowserDownloadSettings>,
    #[serde(default)]
    records: Vec<BrowserDownloadRecord>,
}

fn default_version() -> u32 {
    1
}

#[derive(Clone, Debug)]
struct PendingRedownload {
    record_id: String,
    tab_id: Option<String>,
    url: String,
}

/// Mutable download store guarded by the runtime; all mutations persist
/// atomically to `downloads.json`.
pub struct DownloadStore {
    file_path: PathBuf,
    settings: BrowserDownloadSettings,
    records: Vec<BrowserDownloadRecord>,
    engine_to_record: HashMap<String, String>,
    pending_redownload: Option<PendingRedownload>,
}

impl DownloadStore {
    pub fn load(file_path: PathBuf) -> Self {
        let mut store = Self {
            file_path,
            settings: default_settings(),
            records: Vec::new(),
            engine_to_record: HashMap::new(),
            pending_redownload: None,
        };
        let Ok(text) = fs::read_to_string(&store.file_path) else {
            return store;
        };
        let Ok(mut persisted) = serde_json::from_str::<PersistedDownloads>(&text) else {
            return store;
        };
        if let Some(settings) = persisted.settings.take() {
            store.settings = sanitize_settings(settings);
        }
        store.records = persisted.records;
        store.sanitize_records_on_load();
        store.refresh_paths();
        store
    }

    pub fn settings(&self) -> BrowserDownloadSettings {
        self.settings.clone()
    }

    pub fn clear_live_mappings(&mut self) {
        self.engine_to_record.clear();
        self.pending_redownload = None;
    }

    pub fn engine_id_for_record(&self, id: &str) -> Option<String> {
        self.engine_to_record
            .iter()
            .find(|(_, record_id)| record_id.as_str() == id)
            .map(|(engine_id, _)| engine_id.clone())
    }

    pub fn register_pending_redownload(
        &mut self,
        record_id: &str,
        tab_id: Option<&str>,
        url: &str,
    ) -> Result<(), BrowserError> {
        if self.find(record_id).is_none() {
            return Err(BrowserError::not_found(format!(
                "download not found: {record_id}"
            )));
        }
        self.pending_redownload = Some(PendingRedownload {
            record_id: record_id.to_string(),
            tab_id: tab_id.map(str::to_string),
            url: url.trim().to_string(),
        });
        Ok(())
    }

    pub fn clear_pending_redownload(&mut self, record_id: &str) {
        if self
            .pending_redownload
            .as_ref()
            .is_some_and(|pending| pending.record_id == record_id)
        {
            self.pending_redownload = None;
        }
    }

    pub fn record(&self, id: &str) -> Option<BrowserDownloadRecord> {
        self.records.iter().find(|record| record.id == id).cloned()
    }

    pub fn refresh_paths(&mut self) {
        let default_dir = PathBuf::from(&self.settings.default_dir);
        for record in &mut self.records {
            record.file_exists =
                !record.path.trim().is_empty() && Path::new(&record.path).is_file();
            record.from_default_path = !record.path.trim().is_empty()
                && !self.settings.default_dir.trim().is_empty()
                && Path::new(&record.path).starts_with(&default_dir);
        }
    }

    pub fn list(&mut self) -> Vec<BrowserDownloadRecord> {
        self.refresh_paths();
        let mut records = self.records.clone();
        records.sort_by(|left, right| {
            right
                .started_at
                .cmp(&left.started_at)
                .then_with(|| left.id.cmp(&right.id))
        });
        records
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.records.iter().position(|record| record.id == id)
    }

    pub fn update_settings(
        &mut self,
        request: &BrowserDownloadSettingsRequest,
    ) -> Result<BrowserDownloadSettings, BrowserError> {
        let mut next = self.settings.clone();
        if let Some(mode) = request.mode {
            next.mode = mode;
        }
        if let Some(migrate) = request.migrate_tracked_on_change {
            next.migrate_tracked_on_change = migrate;
        }
        if let Some(raw_dir) = request.default_dir.as_deref() {
            let trimmed = raw_dir.trim();
            if trimmed.is_empty() {
                return Err(BrowserError::invalid("defaultDir must not be empty"));
            }
            let candidate = PathBuf::from(trimmed);
            if !candidate.is_absolute() {
                return Err(BrowserError::invalid(
                    "defaultDir must be an absolute directory path",
                ));
            }
            next.default_dir = candidate.to_string_lossy().to_string();
        }
        if next.default_dir.trim().is_empty() {
            next.default_dir = system_download_dir().to_string_lossy().to_string();
        }

        let dir_changed = next.default_dir != self.settings.default_dir;
        if dir_changed {
            let new_dir = PathBuf::from(&next.default_dir);
            fs::create_dir_all(&new_dir).map_err(|error| {
                BrowserError::internal(format!(
                    "create download directory {}: {error}",
                    new_dir.display()
                ))
            })?;
            if next.migrate_tracked_on_change {
                if self
                    .records
                    .iter()
                    .any(|record| is_active_state(record.state))
                {
                    return Err(BrowserError::invalid(
                        "downloads_active: active downloads must finish before moving the default directory",
                    ));
                }
                let old_dir = PathBuf::from(&self.settings.default_dir);
                self.migrate_tracked(&old_dir, &new_dir);
            }
        }
        self.settings = next;
        self.refresh_paths();
        self.persist().map_err(BrowserError::internal)?;
        Ok(self.settings.clone())
    }

    fn migrate_tracked(&mut self, old_dir: &Path, new_dir: &Path) {
        for record in &mut self.records {
            let source = PathBuf::from(&record.path);
            if !source.is_file() {
                continue;
            }
            if !old_dir.as_os_str().is_empty() && !source.starts_with(old_dir) {
                continue;
            }
            if source.starts_with(new_dir) {
                continue;
            }
            let filename = file_name_for(&record.path, &record.filename);
            let destination = unique_destination_path(new_dir, &filename, &record.path);
            let moved = match fs::rename(&source, &destination) {
                Ok(()) => true,
                Err(_) => {
                    if fs::copy(&source, &destination).is_ok() {
                        let _ = fs::remove_file(&source);
                        true
                    } else {
                        false
                    }
                }
            };
            if moved {
                record.path = destination.to_string_lossy().to_string();
            }
        }
    }

    pub fn clear_history(&mut self) -> Result<usize, BrowserError> {
        let removed = self.records.len();
        self.records.clear();
        self.engine_to_record.clear();
        self.pending_redownload = None;
        self.persist().map_err(BrowserError::internal)?;
        Ok(removed)
    }

    pub fn remove_record(&mut self, id: &str) -> Result<bool, BrowserError> {
        let Some(index) = self.find(id) else {
            return Err(BrowserError::not_found(format!("download not found: {id}")));
        };
        self.records.remove(index);
        self.engine_to_record.retain(|_, value| value != id);
        self.clear_pending_redownload(id);
        self.persist().map_err(BrowserError::internal)?;
        Ok(true)
    }

    pub fn delete_file(&mut self, id: &str) -> Result<bool, BrowserError> {
        let Some(index) = self.find(id) else {
            return Err(BrowserError::not_found(format!("download not found: {id}")));
        };
        if is_active_state(self.records[index].state) {
            return Err(BrowserError::invalid(
                "download is still in progress and its file cannot be deleted",
            ));
        }
        let path = self.records[index].path.trim().to_string();
        if !path.is_empty() {
            let path_ref = Path::new(&path);
            if path_ref.exists() {
                let metadata = fs::symlink_metadata(path_ref).map_err(|error| {
                    BrowserError::internal(format!("inspect download file: {error}"))
                })?;
                if metadata.is_dir() {
                    return Err(BrowserError::invalid(
                        "download path points to a directory, refusing to delete",
                    ));
                }
                if let Err(error) = fs::remove_file(path_ref)
                    && error.kind() != io::ErrorKind::NotFound
                {
                    return Err(BrowserError::internal(format!(
                        "delete download file: {error}"
                    )));
                }
            }
        }
        self.records.remove(index);
        self.engine_to_record.retain(|_, value| value != id);
        self.clear_pending_redownload(id);
        self.persist().map_err(BrowserError::internal)?;
        Ok(true)
    }

    /// Validate that a record refers to a completed local file before an OS
    /// open/reveal operation. Returns its path.
    pub fn openable_path(&self, id: &str, allow_active: bool) -> Result<PathBuf, BrowserError> {
        let record = self
            .records
            .iter()
            .find(|record| record.id == id)
            .ok_or_else(|| BrowserError::not_found(format!("download not found: {id}")))?;
        if !allow_active && is_active_state(record.state) {
            return Err(BrowserError::invalid(
                "download is still in progress and has no final file yet",
            ));
        }
        let raw = record.path.trim();
        if raw.is_empty() {
            return Err(BrowserError::not_found("download file is missing"));
        }
        let path = PathBuf::from(raw);
        let metadata =
            fs::metadata(&path).map_err(|_| BrowserError::not_found("download file is missing"))?;
        if !metadata.is_file() {
            return Err(BrowserError::invalid("download path is not a regular file"));
        }
        Ok(path)
    }

    pub fn default_folder_for_open(&self) -> Result<PathBuf, BrowserError> {
        let raw = self.settings.default_dir.trim();
        if raw.is_empty() {
            return Err(BrowserError::invalid("defaultDir is not configured"));
        }
        let dir = PathBuf::from(raw);
        if !dir.exists() {
            fs::create_dir_all(&dir).map_err(|error| {
                BrowserError::internal(format!(
                    "create download directory {}: {error}",
                    dir.display()
                ))
            })?;
        }
        if !dir.is_dir() {
            return Err(BrowserError::invalid("defaultDir is not a directory"));
        }
        Ok(dir)
    }

    pub fn apply_engine_download(
        &mut self,
        tab_id: Option<String>,
        file: EngineDownloadFile,
    ) -> Result<BrowserDownloadRecord, BrowserError> {
        let now = unix_now();
        let engine_key = file.id.trim().to_string();
        let source_url = file
            .source_url
            .as_deref()
            .map(str::trim)
            .map(str::to_string);
        let redownload_match = !engine_key.is_empty()
            && !self.engine_to_record.contains_key(&engine_key)
            && self.pending_redownload.as_ref().is_some_and(|pending| {
                source_url.as_deref() == Some(pending.url.as_str())
                    && (pending.tab_id.is_none() || pending.tab_id == tab_id)
            });
        if redownload_match && let Some(pending) = self.pending_redownload.take() {
            self.engine_to_record
                .insert(engine_key.clone(), pending.record_id);
        }
        let record_id = self.resolve_record_id(&file.id);
        let position = self.find(&record_id);
        let mut record = match position {
            Some(index) => self.records[index].clone(),
            None => BrowserDownloadRecord {
                id: record_id.clone(),
                started_at: now,
                state: BrowserDownloadState::InProgress,
                ..BrowserDownloadRecord::default()
            },
        };
        if redownload_match {
            record.started_at = now;
            record.completed_at = None;
            record.error = None;
        }
        if tab_id.is_some() {
            record.tab_id = tab_id;
        }
        if let Some(url) = file.source_url.filter(|value| !value.trim().is_empty()) {
            record.url = url;
        }
        let name = file.name.trim();
        if !name.is_empty() {
            record.filename = name.to_string();
        } else if record.filename.trim().is_empty() {
            record.filename = "download".to_string();
        }
        let path = file.path.trim();
        if !path.is_empty() {
            record.path = path.to_string();
        } else if record.path.trim().is_empty() {
            record.path = PathBuf::from(&self.settings.default_dir)
                .join(&record.filename)
                .to_string_lossy()
                .to_string();
        }
        record.received_bytes = file.bytes;
        record.total_bytes = file
            .total_bytes
            .filter(|total| *total > 0)
            .or(record.total_bytes);
        if !file.mime.trim().is_empty() {
            record.mime_type = Some(file.mime);
        }
        match file.state.trim().to_ascii_lowercase().as_str() {
            "completed" | "complete" => {
                record.state = BrowserDownloadState::Completed;
                record.paused = false;
                record.error = None;
                record.completed_at = Some(now);
            }
            "failed" | "error" | "canceled" | "cancelled" => {
                let canceled = file
                    .error
                    .as_deref()
                    .is_some_and(|reason| reason.eq_ignore_ascii_case("canceled"));
                record.state = if canceled {
                    BrowserDownloadState::Canceled
                } else {
                    BrowserDownloadState::Failed
                };
                record.paused = false;
                record.error = file.error.or_else(|| Some("interrupted".to_string()));
                record.completed_at = None;
            }
            "paused" => {
                record.state = BrowserDownloadState::Paused;
                record.paused = true;
                record.error = None;
                record.completed_at = None;
            }
            _ => {
                record.state = BrowserDownloadState::InProgress;
                record.paused = false;
                record.error = None;
                record.completed_at = None;
            }
        }
        if record.state == BrowserDownloadState::Canceled && record.error.is_none() {
            record.error = Some("canceled".to_string());
        }
        match position {
            Some(index) => self.records[index] = record.clone(),
            None => self.records.push(record.clone()),
        }
        self.trim_history();
        self.refresh_paths();
        let record = self
            .records
            .iter()
            .find(|entry| entry.id == record.id)
            .cloned()
            .unwrap_or(record);
        Ok(record)
    }

    fn resolve_record_id(&mut self, engine_id: &str) -> String {
        let key = engine_id.trim().to_string();
        if let Some(existing) = self.engine_to_record.get(&key) {
            return existing.clone();
        }
        let base = if key.is_empty() {
            format!("download-{}", self.records.len() + 1)
        } else {
            key.clone()
        };
        let mut candidate = base.clone();
        let mut suffix = 1u64;
        while self.records.iter().any(|record| record.id == candidate) {
            suffix += 1;
            candidate = format!("{base}-{suffix}");
        }
        if !key.is_empty() {
            self.engine_to_record.insert(key, candidate.clone());
        }
        candidate
    }

    fn trim_history(&mut self) {
        while self.records.len() > MAX_DOWNLOAD_HISTORY {
            let remove_index = self
                .records
                .iter()
                .enumerate()
                .filter(|(_, record)| !is_active_state(record.state))
                .min_by_key(|(_, record)| record.started_at)
                .map(|(index, _)| index)
                .unwrap_or(0);
            let removed = self.records.remove(remove_index);
            self.engine_to_record
                .retain(|_, value| value != &removed.id);
            self.clear_pending_redownload(&removed.id);
        }
    }

    fn sanitize_records_on_load(&mut self) {
        self.records.retain(|record| !record.id.trim().is_empty());
        for record in &mut self.records {
            if record.filename.trim().is_empty() {
                record.filename = file_name_for(&record.path, "download");
            }
            record.can_resume = false;
            match record.state {
                BrowserDownloadState::InProgress | BrowserDownloadState::Paused => {
                    // The old engine session is gone; no transfer can continue.
                    record.state = BrowserDownloadState::Failed;
                    record.paused = false;
                    record.error = Some("interrupted".to_string());
                    record.completed_at = None;
                }
                BrowserDownloadState::Completed => {
                    if record.completed_at.is_none() {
                        record.completed_at = Some(record.started_at);
                    }
                }
                BrowserDownloadState::Failed | BrowserDownloadState::Canceled => {}
            }
        }
        // Deduplicate ids defensively.
        let mut seen = std::collections::HashSet::new();
        self.records.retain(|record| seen.insert(record.id.clone()));
        self.trim_history();
    }

    pub fn persist(&self) -> Result<(), String> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("create download ledger directory: {error}"))?;
        }
        let persisted = PersistedDownloads {
            version: 1,
            settings: Some(self.settings.clone()),
            records: self.records.clone(),
        };
        let body = serde_json::to_string_pretty(&persisted)
            .map_err(|error| format!("serialize download ledger: {error}"))?;
        let temp = self.file_path.with_extension("json.tmp");
        fs::write(&temp, body.as_bytes())
            .map_err(|error| format!("write download ledger temp: {error}"))?;
        match fs::rename(&temp, &self.file_path) {
            Ok(()) => Ok(()),
            Err(first_error) => {
                if self.file_path.exists() {
                    let _ = fs::remove_file(&self.file_path);
                }
                fs::rename(&temp, &self.file_path).map_err(|error| {
                    let _ = fs::remove_file(&temp);
                    format!("replace download ledger ({first_error}; {error})")
                })
            }
        }
    }
}

fn default_settings() -> BrowserDownloadSettings {
    BrowserDownloadSettings {
        mode: BrowserDownloadMode::Auto,
        default_dir: system_download_dir().to_string_lossy().to_string(),
        migrate_tracked_on_change: false,
    }
}

fn sanitize_settings(mut settings: BrowserDownloadSettings) -> BrowserDownloadSettings {
    if settings.default_dir.trim().is_empty()
        || !Path::new(settings.default_dir.trim()).is_absolute()
    {
        settings.default_dir = system_download_dir().to_string_lossy().to_string();
    } else {
        settings.default_dir = settings.default_dir.trim().to_string();
    }
    settings
}

fn is_active_state(state: BrowserDownloadState) -> bool {
    matches!(
        state,
        BrowserDownloadState::InProgress | BrowserDownloadState::Paused
    )
}

fn file_name_for(path: &str, fallback: &str) -> String {
    let from_path = Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let raw = if from_path.trim().is_empty() {
        fallback.trim()
    } else {
        from_path.as_str()
    };
    let cleaned: String = raw
        .chars()
        .filter(|ch| {
            !ch.is_control() && !matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "download".to_string()
    } else {
        trimmed
    }
}

fn unique_destination_path(dir: &Path, filename: &str, current: &str) -> PathBuf {
    let first = dir.join(filename);
    if !first.exists() || first.to_string_lossy() == current {
        return first;
    }
    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "download".to_string());
    let extension = path
        .extension()
        .map(|value| format!(".{}", value.to_string_lossy()));
    for index in 1..10_000u32 {
        let candidate = dir.join(format!(
            "{stem} ({index}){}",
            extension.as_deref().unwrap_or("")
        ));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-new{}", extension.as_deref().unwrap_or("")))
}
