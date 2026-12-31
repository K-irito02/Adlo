//! Clipboard-history storage adapter. The JSON file plus per-kind asset folders
//! live under the server data root; OS clipboard capture/write lives in the
//! platform native module.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use adlo_domain::clipboard::{
    ClipboardFilter, MAX_HISTORY_ITEMS, filter_items, kind_counts, page, should_bump_latest,
    validate_edit,
};
use adlo_protocol::{ClipboardItem, ClipboardKind, ClipboardListQuery, ClipboardListResponse};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClipboardFile {
    #[serde(default)]
    items: Vec<StoredClipboardItem>,
}

/// Persisted row. `item` is the public DTO; the remaining fields are internal
/// asset filenames relative to the clipboard store root.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredClipboardItem {
    #[serde(flatten)]
    pub item: ClipboardItem,
    #[serde(default)]
    pub image_file: Option<String>,
    #[serde(default)]
    pub thumb_file: Option<String>,
    #[serde(default)]
    pub html_file: Option<String>,
    #[serde(default)]
    pub rtf_file: Option<String>,
}

impl StoredClipboardItem {
    pub fn new(item: ClipboardItem) -> Self {
        Self {
            item,
            image_file: None,
            thumb_file: None,
            html_file: None,
            rtf_file: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardAsset {
    Image,
    Thumb,
    Html,
    Rtf,
}

pub struct ClipboardStore {
    root: PathBuf,
    file: PathBuf,
    state: Mutex<ClipboardFile>,
}

pub type SharedClipboardStore = Arc<ClipboardStore>;

impl ClipboardStore {
    pub fn open(root: impl AsRef<Path>) -> Result<Self, String> {
        let root = root.as_ref().to_path_buf();
        for dir in ["images", "thumbs", "html", "rtf"] {
            fs::create_dir_all(root.join(dir))
                .map_err(|error| format!("create {}: {error}", root.join(dir).display()))?;
        }
        let file = root.join("history.json");
        let mut data: ClipboardFile = crate::config::read_json(&file)?;
        data.items.sort_by(|a, b| {
            b.item
                .created_at
                .cmp(&a.item.created_at)
                .then_with(|| a.item.id.cmp(&b.item.id))
        });
        let store = Self {
            root,
            file,
            state: Mutex::new(data),
        };
        store.prune_to(MAX_HISTORY_ITEMS)?;
        Ok(store)
    }

    /// Fresh store after a corrupt history file was logged; the caller keeps
    /// the original file untouched until the next write.
    pub fn empty(root: impl AsRef<Path>) -> Result<Self, String> {
        let root = root.as_ref().to_path_buf();
        for dir in ["images", "thumbs", "html", "rtf"] {
            fs::create_dir_all(root.join(dir))
                .map_err(|error| format!("create {}: {error}", root.join(dir).display()))?;
        }
        Ok(Self {
            file: root.join("history.json"),
            root,
            state: Mutex::new(ClipboardFile::default()),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, ClipboardFile>, String> {
        self.state
            .lock()
            .map_err(|_| "clipboard store lock poisoned".to_string())
    }

    fn persist(&self, data: &ClipboardFile) -> Result<(), String> {
        crate::config::write_json(&self.file, data)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn images_dir(&self) -> PathBuf {
        self.root.join("images")
    }
    pub fn thumbs_dir(&self) -> PathBuf {
        self.root.join("thumbs")
    }
    pub fn html_dir(&self) -> PathBuf {
        self.root.join("html")
    }
    pub fn rtf_dir(&self) -> PathBuf {
        self.root.join("rtf")
    }

    fn file_path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn delete_files(&self, stored: &StoredClipboardItem) {
        for name in [
            &stored.image_file,
            &stored.thumb_file,
            &stored.html_file,
            &stored.rtf_file,
        ]
        .into_iter()
        .flatten()
        {
            let _ = fs::remove_file(self.file_path(name));
        }
    }

    pub fn remove_files(&self, stored: &StoredClipboardItem) {
        self.delete_files(stored);
    }

    fn prune_to(&self, max: usize) -> Result<(), String> {
        let mut data = self.lock()?;
        if data.items.len() <= max {
            return Ok(());
        }
        let removed: Vec<_> = data.items.drain(max..).collect();
        self.persist(&data)?;
        drop(data);
        for stored in removed {
            self.delete_files(&stored);
        }
        Ok(())
    }

    pub fn list(&self, query: &ClipboardListQuery) -> Result<ClipboardListResponse, String> {
        let data = self.lock()?;
        let all: Vec<ClipboardItem> = data
            .items
            .iter()
            .map(|stored| stored.item.clone())
            .collect();
        let counts = kind_counts(&all);
        let kind_filter = query
            .kind
            .as_deref()
            .map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| !value.is_empty() && value != "all")
            .and_then(|value| ClipboardKind::parse(&value));
        let filter = ClipboardFilter {
            kind: kind_filter,
            query: query.query.clone().unwrap_or_default(),
            match_case: query.match_case.unwrap_or(false),
            whole_word: query.whole_word.unwrap_or(false),
            use_regex: query.use_regex.unwrap_or(false),
        };
        let filtered = filter_items(&all, &filter);
        let total = filtered.len();
        let (offset, limit, has_more) =
            page(total, query.limit.unwrap_or(100), query.offset.unwrap_or(0));
        let items = filtered.into_iter().skip(offset).take(limit).collect();
        Ok(ClipboardListResponse {
            items,
            total,
            limit,
            offset,
            has_more,
            kind_counts: counts,
        })
    }

    pub fn get(&self, id: &str) -> Result<Option<StoredClipboardItem>, String> {
        let data = self.lock()?;
        Ok(data
            .items
            .iter()
            .find(|stored| stored.item.id == id)
            .cloned())
    }

    pub fn upsert(&self, candidate: StoredClipboardItem) -> Result<(ClipboardItem, bool), String> {
        let mut data = self.lock()?;
        if let Some(previous) = data.items.first().cloned()
            && should_bump_latest(&previous.item, &candidate.item)
        {
            let mut merged = candidate;
            merged.item.id = previous.item.id.clone();
            let result = merged.item.clone();
            data.items[0] = merged;
            if let Err(error) = self.persist(&data) {
                data.items[0] = previous;
                return Err(error);
            }
            drop(data);
            self.delete_files(&previous);
            return Ok((result, false));
        }
        let item = candidate.item.clone();
        data.items.push(candidate);
        data.items.sort_by(|a, b| {
            b.item
                .created_at
                .cmp(&a.item.created_at)
                .then_with(|| a.item.id.cmp(&b.item.id))
        });
        if data.items.len() > MAX_HISTORY_ITEMS {
            let removed: Vec<_> = data.items.drain(MAX_HISTORY_ITEMS..).collect();
            self.persist(&data)?;
            drop(data);
            for stored in removed {
                self.delete_files(&stored);
            }
            return Ok((item, true));
        }
        self.persist(&data)?;
        Ok((item, true))
    }

    pub fn remove(&self, id: &str) -> Result<bool, String> {
        let mut data = self.lock()?;
        let Some(index) = data.items.iter().position(|stored| stored.item.id == id) else {
            return Ok(false);
        };
        let removed = data.items.remove(index);
        self.persist(&data)?;
        drop(data);
        self.delete_files(&removed);
        Ok(true)
    }

    pub fn clear(&self) -> Result<usize, String> {
        let mut data = self.lock()?;
        let count = data.items.len();
        data.items.clear();
        self.persist(&data)?;
        drop(data);
        for dir in [
            self.images_dir(),
            self.thumbs_dir(),
            self.html_dir(),
            self.rtf_dir(),
        ] {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        Ok(count)
    }

    pub fn update_text(&self, id: &str, content: &str) -> Result<ClipboardItem, String> {
        let mut data = self.lock()?;
        let stored = data
            .items
            .iter_mut()
            .find(|stored| stored.item.id == id)
            .ok_or_else(|| "clipboard item not found".to_string())?;
        validate_edit(&stored.item, content).map_err(|error| error.to_string())?;
        stored.item.content = Some(content.to_string());
        let item = stored.item.clone();
        self.persist(&data)?;
        Ok(item)
    }

    pub fn asset_bytes(&self, id: &str, asset: ClipboardAsset) -> Result<Option<Vec<u8>>, String> {
        let data = self.lock()?;
        let Some(stored) = data.items.iter().find(|stored| stored.item.id == id) else {
            return Ok(None);
        };
        let name = match asset {
            ClipboardAsset::Image => &stored.image_file,
            ClipboardAsset::Thumb => &stored.thumb_file,
            ClipboardAsset::Html => &stored.html_file,
            ClipboardAsset::Rtf => &stored.rtf_file,
        };
        let Some(name) = name else {
            return Ok(None);
        };
        match fs::read(self.file_path(name)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }
}

#[cfg(windows)]
#[path = "clipboard_windows.rs"]
mod native;
#[cfg(not(windows))]
#[path = "clipboard_stub.rs"]
mod native;

pub use native::{ClipboardMonitorHandle, spawn_monitor, write_item_to_clipboard};

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, kind: ClipboardKind, content: Option<&str>, at: i64) -> ClipboardItem {
        ClipboardItem {
            id: id.into(),
            kind,
            content: content.map(str::to_string),
            digest: None,
            image_width: None,
            image_height: None,
            image_bytes: None,
            source_app: None,
            created_at: at,
        }
    }

    #[test]
    fn list_search_remove_clear_and_edit_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let store = ClipboardStore::open(dir.path()).unwrap();
        let (first, created) = store
            .upsert(StoredClipboardItem::new(item(
                "a",
                ClipboardKind::Text,
                Some("Alpha Beta"),
                1,
            )))
            .unwrap();
        assert!(created);
        assert_eq!(first.id, "a");
        store
            .upsert(StoredClipboardItem::new(item(
                "b",
                ClipboardKind::Text,
                Some("alphabet"),
                2,
            )))
            .unwrap();
        store
            .upsert(StoredClipboardItem::new(item(
                "c",
                ClipboardKind::Image,
                None,
                3,
            )))
            .unwrap();

        let all = store
            .list(&ClipboardListQuery {
                limit: Some(500),
                ..ClipboardListQuery::default()
            })
            .unwrap();
        assert_eq!(
            all.items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            ["c", "b", "a"]
        );
        assert_eq!(all.kind_counts["text"], 2);
        assert_eq!(all.total, 3);

        let search = store
            .list(&ClipboardListQuery {
                query: Some("Alpha".into()),
                match_case: Some(true),
                ..ClipboardListQuery::default()
            })
            .unwrap();
        assert_eq!(search.items[0].id, "a");
        assert_eq!(search.total, 1);
        let images = store
            .list(&ClipboardListQuery {
                kind: Some("image".into()),
                ..ClipboardListQuery::default()
            })
            .unwrap();
        assert_eq!(images.items[0].id, "c");

        let edited = store.update_text("a", "changed").unwrap();
        assert_eq!(edited.content.as_deref(), Some("changed"));
        assert_eq!(edited.created_at, 1);
        assert!(store.update_text("c", "no").is_err());

        // A late duplicate of the latest row bumps that row instead of adding one.
        let (bumped, created) = store
            .upsert(StoredClipboardItem::new(item(
                "late",
                ClipboardKind::Image,
                None,
                3000,
            )))
            .unwrap();
        assert!(!created);
        assert_eq!(bumped.id, "c");
        assert_eq!(store.list(&ClipboardListQuery::default()).unwrap().total, 3);

        assert!(store.remove("b").unwrap());
        assert!(!store.remove("b").unwrap());
        assert_eq!(store.clear().unwrap(), 2);
        assert!(
            store
                .list(&ClipboardListQuery::default())
                .unwrap()
                .items
                .is_empty()
        );
    }
}
