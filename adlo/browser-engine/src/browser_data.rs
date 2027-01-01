//! Persistent browser data (bookmarks, history, site permissions) and the CDP ledger.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::wire::{PermissionKind, SitePermissionEntry};

pub const MAX_HISTORY_ENTRIES: usize = 500;
pub const DEFAULT_HISTORY_LIMIT: usize = 100;
pub const MAX_CDP_EVENTS: usize = 64;

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookmarkEntry {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub created_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub visited_at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CdpCallEntry {
    pub tab_id: u64,
    pub request_id: u64,
    pub method: String,
    pub session_id: Option<String>,
    pub typed: bool,
    pub frame_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CdpEventEntry {
    pub tab_id: u64,
    pub method: String,
    pub session_id: Option<String>,
}

/// Bookmarks, visited pages and persisted site permission rules.
#[derive(Debug, Default)]
pub struct BrowserData {
    root: Option<PathBuf>,
    next_bookmark_id: u64,
    next_history_id: u64,
    pub bookmarks: Vec<BookmarkEntry>,
    pub history: Vec<HistoryEntry>,
    pub site_permissions: Vec<SitePermissionEntry>,
}

impl BrowserData {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_root(&mut self, root: PathBuf) {
        let _ = std::fs::create_dir_all(&root);
        self.root = Some(root.clone());
        let load = |name: &str| -> Option<Vec<u8>> {
            let path = root.join(name);
            match std::fs::read(&path) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => {
                    eprintln!(
                        "browser-engine: read browser data {} failed: {error}",
                        path.display()
                    );
                    None
                }
            }
        };
        if let Some(bytes) = load("bookmarks.json") {
            match serde_json::from_slice::<Vec<BookmarkEntry>>(&bytes) {
                Ok(bookmarks) => self.bookmarks = bookmarks,
                Err(error) => eprintln!("browser-engine: corrupt bookmarks.json ignored: {error}"),
            }
        }
        if let Some(bytes) = load("history.json") {
            match serde_json::from_slice::<Vec<HistoryEntry>>(&bytes) {
                Ok(history) => self.history = history,
                Err(error) => eprintln!("browser-engine: corrupt history.json ignored: {error}"),
            }
        }
        if let Some(bytes) = load("site_permissions.json") {
            match serde_json::from_slice::<Vec<SitePermissionEntry>>(&bytes) {
                Ok(entries) => self.site_permissions = entries,
                Err(error) => {
                    eprintln!("browser-engine: corrupt site_permissions.json ignored: {error}")
                }
            }
        }
        self.next_bookmark_id = self.bookmarks.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        self.next_history_id = self.history.iter().map(|h| h.id).max().unwrap_or(0) + 1;
    }

    fn save<T: Serialize>(&self, name: &str, value: &T) {
        let Some(root) = &self.root else { return };
        if let Err(error) = std::fs::create_dir_all(root) {
            eprintln!(
                "browser-engine: create browser data dir {} failed: {error}",
                root.display()
            );
            return;
        }
        let bytes = match serde_json::to_vec_pretty(value) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("browser-engine: serialize browser data {name} failed: {error}");
                return;
            }
        };
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let target = root.join(name);
        let tmp = root.join(format!("{name}.{nonce}.tmp"));
        let result = (|| -> std::io::Result<()> {
            use std::io::Write;
            let mut file = std::fs::File::create(&tmp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&tmp, &target)
        })();
        if let Err(error) = result {
            let _ = std::fs::remove_file(&tmp);
            eprintln!(
                "browser-engine: atomic browser data write {} failed: {error}",
                target.display()
            );
        }
    }

    fn save_bookmarks(&self) {
        self.save("bookmarks.json", &self.bookmarks);
    }

    fn save_history(&self) {
        self.save("history.json", &self.history);
    }

    fn save_site_permissions(&self) {
        self.save("site_permissions.json", &self.site_permissions);
    }

    /// Add or update a bookmark by URL and return the current bookmark list.
    pub fn add_bookmark(&mut self, url: &str, title: &str) -> Vec<BookmarkEntry> {
        let url = url.trim();
        if url.is_empty() {
            return self.bookmarks.clone();
        }
        let title = title.trim();
        if let Some(existing) = self.bookmarks.iter_mut().find(|entry| entry.url == url) {
            if !title.is_empty() {
                existing.title = title.to_string();
            }
        } else {
            let id = self.next_bookmark_id;
            self.next_bookmark_id = self.next_bookmark_id.saturating_add(1);
            self.bookmarks.push(BookmarkEntry {
                id,
                url: url.to_string(),
                title: title.to_string(),
                created_at: now_millis(),
            });
        }
        self.save_bookmarks();
        self.bookmarks.clone()
    }

    pub fn remove_bookmark(&mut self, id: u64) -> Vec<BookmarkEntry> {
        self.bookmarks.retain(|entry| entry.id != id);
        self.save_bookmarks();
        self.bookmarks.clone()
    }

    /// Record a committed navigation; consecutive visits to the same URL update
    /// the timestamp/title instead of creating duplicates.
    pub fn record_visit(&mut self, url: &str, title: &str) {
        let url = url.trim();
        if url.is_empty() || url == "about:blank" {
            return;
        }
        let title = title.trim();
        if let Some(last) = self.history.last_mut()
            && last.url == url
        {
            if !title.is_empty() {
                last.title = title.to_string();
            }
            last.visited_at = now_millis();
            self.save_history();
            return;
        }
        let id = self.next_history_id;
        self.next_history_id = self.next_history_id.saturating_add(1);
        self.history.push(HistoryEntry {
            id,
            url: url.to_string(),
            title: title.to_string(),
            visited_at: now_millis(),
        });
        let overflow = self.history.len().saturating_sub(MAX_HISTORY_ENTRIES);
        if overflow > 0 {
            self.history.drain(0..overflow);
        }
        self.save_history();
    }

    /// Update the title of the latest history entry once the page reports it.
    pub fn update_latest_title(&mut self, url: &str, title: &str) {
        let title = title.trim();
        if let Some(last) = self.history.last_mut()
            && last.url == url
            && last.title != title
        {
            last.title = title.to_string();
            self.save_history();
        }
    }

    pub fn history_recent(&self, limit: Option<u32>) -> Vec<HistoryEntry> {
        let limit = limit
            .map(|value| value as usize)
            .unwrap_or(DEFAULT_HISTORY_LIMIT);
        self.history.iter().rev().take(limit).cloned().collect()
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.save_history();
    }

    pub fn set_site_rule(&mut self, entry: SitePermissionEntry) -> Vec<SitePermissionEntry> {
        let origin = entry.origin.trim().to_string();
        if origin.is_empty() {
            return self.site_permissions.clone();
        }
        let entry = SitePermissionEntry { origin, ..entry };
        if let Some(existing) = self
            .site_permissions
            .iter_mut()
            .find(|item| item.origin == entry.origin && item.kind == entry.kind)
        {
            existing.allow = entry.allow;
        } else {
            self.site_permissions.push(entry);
        }
        self.save_site_permissions();
        self.site_permissions.clone()
    }

    pub fn remove_site_rule(
        &mut self,
        origin: &str,
        kind: PermissionKind,
    ) -> Vec<SitePermissionEntry> {
        self.site_permissions
            .retain(|item| !(item.origin == origin && item.kind == kind));
        self.save_site_permissions();
        self.site_permissions.clone()
    }

    pub fn sync_site_permissions(
        &mut self,
        entries: Vec<SitePermissionEntry>,
    ) -> Vec<SitePermissionEntry> {
        let mut merged: Vec<SitePermissionEntry> = Vec::new();
        for entry in entries {
            let origin = entry.origin.trim().to_string();
            if origin.is_empty() {
                continue;
            }
            let entry = SitePermissionEntry { origin, ..entry };
            if let Some(existing) = merged
                .iter_mut()
                .find(|item| item.origin == entry.origin && item.kind == entry.kind)
            {
                existing.allow = entry.allow;
            } else {
                merged.push(entry);
            }
        }
        self.site_permissions = merged;
        self.save_site_permissions();
        self.site_permissions.clone()
    }
}

/// In-flight CDP request and recent event ledger for one engine run.
#[derive(Debug, Default)]
pub struct CdpLedger {
    pending: BTreeMap<(u64, u64), CdpCallEntry>,
    events: VecDeque<CdpEventEntry>,
}

impl CdpLedger {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin(&mut self, entry: CdpCallEntry) -> bool {
        if entry.method.trim().is_empty() {
            return false;
        }
        let key = (entry.tab_id, entry.request_id);
        if self.pending.contains_key(&key) {
            return false;
        }
        self.pending.insert(key, entry);
        true
    }

    pub fn complete(&mut self, tab_id: u64, request_id: u64) -> Option<CdpCallEntry> {
        self.pending.remove(&(tab_id, request_id))
    }

    pub fn record_event(&mut self, event: CdpEventEntry) {
        if event.method.trim().is_empty() {
            return;
        }
        if self.events.len() >= MAX_CDP_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    pub fn clear_tab(&mut self, tab_id: u64) {
        self.pending
            .retain(|(pending_tab, _), _| *pending_tab != tab_id);
        self.events.retain(|event| event.tab_id != tab_id);
    }

    pub fn pending(&self) -> Vec<CdpCallEntry> {
        self.pending.values().cloned().collect()
    }

    pub fn recent_events(&self) -> Vec<CdpEventEntry> {
        self.events.iter().cloned().collect()
    }

    #[cfg(test)]
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    #[cfg(test)]
    pub fn event_count(&self) -> usize {
        self.events.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("adlo-browser-data-{tag}-{}", std::process::id()))
    }

    #[test]
    fn bookmarks_upsert_remove_and_persist() {
        let root = temp_root("bookmarks");
        let _ = std::fs::remove_dir_all(&root);
        let mut data = BrowserData::new();
        data.set_root(root.clone());
        let list = data.add_bookmark(" https://a.test/ ", "A");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, 1);
        let list = data.add_bookmark("https://a.test/", "A Updated");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "A Updated");
        let list = data.add_bookmark("https://b.test/", "B");
        assert_eq!(list.len(), 2);

        let mut reloaded = BrowserData::new();
        reloaded.set_root(root.clone());
        assert_eq!(reloaded.bookmarks.len(), 2);
        assert_eq!(reloaded.bookmarks[0].title, "A Updated");
        let list = reloaded.remove_bookmark(1);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].url, "https://b.test/");
        assert!(reloaded.add_bookmark("   ", "ignored").len() == 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn history_dedupes_consecutive_visits_and_persists() {
        let root = temp_root("history");
        let _ = std::fs::remove_dir_all(&root);
        let mut data = BrowserData::new();
        data.set_root(root.clone());
        data.record_visit("about:blank", "Blank");
        data.record_visit("https://a.test/", "");
        data.update_latest_title("https://a.test/", "Page A");
        data.record_visit("https://a.test/", "Page A");
        data.record_visit("https://b.test/", "Page B");
        assert_eq!(data.history.len(), 2);
        data.update_latest_title("https://b.test/", "");
        assert_eq!(data.history.last().unwrap().title, "");
        data.update_latest_title("https://b.test/", "Page B");
        let recent = data.history_recent(Some(1));
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].url, "https://b.test/");
        assert_eq!(recent[0].title, "Page B");

        let mut reloaded = BrowserData::new();
        reloaded.set_root(root.clone());
        assert_eq!(reloaded.history.len(), 2);
        assert_eq!(reloaded.history[0].title, "Page A");
        reloaded.clear_history();
        assert!(reloaded.history.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn site_rules_upsert_remove_sync_and_persist() {
        let root = temp_root("site-rules");
        let _ = std::fs::remove_dir_all(&root);
        let mut data = BrowserData::new();
        data.set_root(root.clone());
        let entries = data.set_site_rule(SitePermissionEntry {
            origin: "https://a.test".into(),
            kind: PermissionKind::Location,
            allow: true,
        });
        assert_eq!(entries.len(), 1);
        let entries = data.set_site_rule(SitePermissionEntry {
            origin: "https://a.test".into(),
            kind: PermissionKind::Location,
            allow: false,
        });
        assert_eq!(entries.len(), 1);
        assert!(!entries[0].allow);
        data.set_site_rule(SitePermissionEntry {
            origin: "https://b.test".into(),
            kind: PermissionKind::ClipboardRead,
            allow: true,
        });
        let entries = data.remove_site_rule("https://a.test", PermissionKind::Location);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].origin, "https://b.test");

        let synced = data.sync_site_permissions(vec![
            SitePermissionEntry {
                origin: "https://c.test".into(),
                kind: PermissionKind::Notifications,
                allow: true,
            },
            SitePermissionEntry {
                origin: "https://c.test".into(),
                kind: PermissionKind::Notifications,
                allow: false,
            },
        ]);
        assert_eq!(synced.len(), 1);
        assert!(!synced[0].allow);
        let mut reloaded = BrowserData::new();
        reloaded.set_root(root.clone());
        assert_eq!(reloaded.site_permissions, synced);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn corrupt_browser_data_files_are_ignored_without_panicking() {
        let root = temp_root("corrupt");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("bookmarks.json"), "{broken").unwrap();
        std::fs::write(root.join("history.json"), "not-json").unwrap();
        let mut data = BrowserData::new();
        data.set_root(root.clone());
        assert!(data.bookmarks.is_empty());
        assert!(data.history.is_empty());
        data.add_bookmark("https://a.test/", "A");
        assert!(root.join("bookmarks.json").is_file());
        assert!(
            !std::fs::read_dir(&root)
                .unwrap()
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cdp_ledger_tracks_pending_and_events_with_limits() {
        let mut ledger = CdpLedger::new();
        let entry = CdpCallEntry {
            tab_id: 1,
            request_id: 7,
            method: "Page.navigate".into(),
            session_id: None,
            typed: true,
            frame_id: None,
        };
        assert!(ledger.begin(entry.clone()));
        assert!(!ledger.begin(entry.clone()));
        assert!(!ledger.begin(CdpCallEntry {
            method: " ".into(),
            ..entry.clone()
        }));
        assert_eq!(ledger.pending_count(), 1);
        assert_eq!(ledger.pending()[0].method, "Page.navigate");
        for index in 0..(MAX_CDP_EVENTS + 5) {
            ledger.record_event(CdpEventEntry {
                tab_id: 1,
                method: format!("Event.{index}"),
                session_id: None,
            });
        }
        assert_eq!(ledger.event_count(), MAX_CDP_EVENTS);
        assert_eq!(ledger.recent_events()[0].method, "Event.5");
        let completed = ledger.complete(1, 7).unwrap();
        assert_eq!(completed.method, "Page.navigate");
        assert!(ledger.complete(1, 7).is_none());
        ledger.begin(entry.clone());
        ledger.clear_tab(1);
        assert_eq!(ledger.pending_count(), 0);
        assert_eq!(ledger.event_count(), 0);
    }
}
