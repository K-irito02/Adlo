//! Pure download ledger shared by the CEF download callbacks.

#![allow(dead_code)] // dead-code-allow: download ledger surface shared by CEF callbacks and tests

use std::collections::BTreeMap;
use std::path::Path;

use crate::wire::{DownloadFile, DownloadState};

/// Engine-kept page downloads are capped like Desktop's browser file tool.
pub const MAX_DOWNLOAD_BYTES: u64 = 5 * 1024 * 1024;

/// Normalize a page-suggested download name into one safe file name.
pub fn sanitize_download_name(suggested: &str) -> String {
    let raw = suggested.rsplit(['/', '\\']).next().unwrap_or("");
    let mut out = String::new();
    for (index, ch) in raw.chars().enumerate() {
        if index >= 120 {
            break;
        }
        let mapped = if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
            '_'
        } else {
            ch
        };
        out.push(mapped);
    }
    let trimmed = out.trim().trim_end_matches(['.', ' ']).to_string();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "download".to_string()
    } else {
        trimmed
    }
}

/// Snapshot of one CEF download progress callback.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DownloadProgress {
    pub received: u64,
    pub total: u64,
    pub complete: bool,
    pub canceled: bool,
    pub interrupted: bool,
    pub paused: bool,
    pub interrupt_reason: Option<String>,
    pub full_path: Option<String>,
    pub mime: Option<String>,
}

/// Maps CEF download ids to wire `DownloadFile` snapshots.
#[derive(Debug, Default)]
pub struct DownloadLedger {
    next_id: u64,
    entries: BTreeMap<u32, DownloadFile>,
}

impl DownloadLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a new download and choose its private destination path.
    pub fn begin(
        &mut self,
        cef_id: u32,
        suggested_name: &str,
        mime: &str,
        source_url: Option<String>,
        download_dir: &Path,
    ) -> Result<DownloadFile, String> {
        if let Some(existing) = self.entries.get(&cef_id) {
            return Ok(existing.clone());
        }
        std::fs::create_dir_all(download_dir).map_err(|e| format!("create download dir: {e}"))?;
        self.next_id = self.next_id.saturating_add(1);
        let id = format!("file_{}", self.next_id);
        let name = sanitize_download_name(suggested_name);
        let path = download_dir.join(format!("{id}_{name}"));
        let file = DownloadFile {
            id,
            name,
            mime: if mime.trim().is_empty() {
                "application/octet-stream".to_string()
            } else {
                mime.to_string()
            },
            bytes: 0,
            state: DownloadState::Pending,
            path: path.to_string_lossy().to_string(),
            error: None,
            source_url,
        };
        self.entries.insert(cef_id, file.clone());
        Ok(file)
    }

    /// Apply a progress callback and report whether the download should be canceled.
    pub fn update(
        &mut self,
        cef_id: u32,
        progress: DownloadProgress,
    ) -> Option<(DownloadFile, bool)> {
        let existing = self.entries.get_mut(&cef_id)?;
        existing.bytes = progress.received;
        if let Some(mime) = progress.mime.filter(|mime| !mime.trim().is_empty()) {
            existing.mime = mime;
        }
        if let Some(full_path) = progress.full_path.filter(|path| !path.trim().is_empty()) {
            existing.path = full_path;
        }
        let mut cancel = false;
        if progress.canceled {
            if existing.error.as_deref() != Some("too_large") {
                existing.state = DownloadState::Failed;
                existing.error = Some("canceled".to_string());
            }
        } else if progress.interrupted {
            existing.state = DownloadState::Failed;
            existing.error = Some(
                progress
                    .interrupt_reason
                    .unwrap_or_else(|| "interrupted".to_string()),
            );
        } else if progress.received > MAX_DOWNLOAD_BYTES || progress.total > MAX_DOWNLOAD_BYTES {
            existing.state = DownloadState::Failed;
            existing.error = Some("too_large".to_string());
            cancel = true;
        } else if progress.complete {
            existing.state = DownloadState::Completed;
            existing.error = None;
        } else if progress.paused {
            existing.state = DownloadState::Paused;
            existing.error = None;
        } else {
            existing.state = DownloadState::Pending;
            existing.error = None;
        }
        Some((existing.clone(), cancel))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("adlo-downloads-{tag}-{}", std::process::id()))
    }

    #[test]
    fn sanitize_download_name_strips_paths_and_reserved_chars() {
        assert_eq!(sanitize_download_name("report.txt"), "report.txt");
        assert_eq!(sanitize_download_name("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_download_name("a<b>c:d?.bin"), "a_b_c_d_.bin");
        assert_eq!(sanitize_download_name("   "), "download");
        assert_eq!(sanitize_download_name(".."), "download");
        assert_eq!(sanitize_download_name("dir\\file.txt"), "file.txt");
    }

    #[test]
    fn ledger_tracks_progress_completion_and_failure() {
        let dir = temp_dir("progress");
        let _ = std::fs::remove_dir_all(&dir);
        let mut ledger = DownloadLedger::new();
        let file = ledger
            .begin(
                7,
                "hello.txt",
                "text/plain",
                Some("https://a.test/f".into()),
                &dir,
            )
            .unwrap();
        assert_eq!(file.id, "file_1");
        assert_eq!(file.name, "hello.txt");
        assert_eq!(file.state, DownloadState::Pending);
        assert!(!std::path::Path::new(&file.path).is_file());

        let (pending, cancel) = ledger
            .update(
                7,
                DownloadProgress {
                    received: 12,
                    total: 24,
                    mime: Some("text/plain".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(!cancel);
        assert_eq!(pending.bytes, 12);
        assert_eq!(pending.state, DownloadState::Pending);

        let (done, cancel) = ledger
            .update(
                7,
                DownloadProgress {
                    received: 24,
                    total: 24,
                    complete: true,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(!cancel);
        assert_eq!(done.state, DownloadState::Completed);
        assert_eq!(done.error, None);

        let (failed, cancel) = ledger
            .update(
                7,
                DownloadProgress {
                    received: 24,
                    interrupted: true,
                    interrupt_reason: Some("network_failed".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(!cancel);
        assert_eq!(failed.state, DownloadState::Failed);
        assert_eq!(failed.error.as_deref(), Some("network_failed"));

        let (canceled, cancel) = ledger
            .update(
                7,
                DownloadProgress {
                    canceled: true,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(!cancel);
        assert_eq!(canceled.state, DownloadState::Failed);
        assert_eq!(canceled.error.as_deref(), Some("canceled"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ledger_cancels_downloads_over_the_size_cap() {
        let dir = temp_dir("cap");
        let _ = std::fs::remove_dir_all(&dir);
        let mut ledger = DownloadLedger::new();
        let first = ledger.begin(1, "big.bin", "", None, &dir).unwrap();
        assert_eq!(first.id, "file_1");
        assert_eq!(first.mime, "application/octet-stream");
        let (over, cancel) = ledger
            .update(
                1,
                DownloadProgress {
                    received: MAX_DOWNLOAD_BYTES + 1,
                    total: MAX_DOWNLOAD_BYTES + 1,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(cancel);
        assert_eq!(over.error.as_deref(), Some("too_large"));
        let (after_cancel, cancel) = ledger
            .update(
                1,
                DownloadProgress {
                    canceled: true,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(!cancel);
        assert_eq!(after_cancel.error.as_deref(), Some("too_large"));

        let second = ledger
            .begin(2, "small.txt", "text/plain", None, &dir)
            .unwrap();
        assert_eq!(second.id, "file_2");
        assert_eq!(second.name, "small.txt");
        assert_eq!(ledger.len(), 2);
        assert!(ledger.update(99, DownloadProgress::default()).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ledger_tracks_paused_and_resumed_state() {
        let dir = temp_dir("paused");
        let _ = std::fs::remove_dir_all(&dir);
        let mut ledger = DownloadLedger::new();
        ledger
            .begin(3, "stream.bin", "", Some("https://a.test/s".into()), &dir)
            .unwrap();
        let (paused, cancel) = ledger
            .update(
                3,
                DownloadProgress {
                    received: 10,
                    total: 100,
                    paused: true,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(!cancel);
        assert_eq!(paused.state, DownloadState::Paused);
        assert_eq!(paused.error, None);
        let (resumed, cancel) = ledger
            .update(
                3,
                DownloadProgress {
                    received: 20,
                    total: 100,
                    paused: false,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(!cancel);
        assert_eq!(resumed.state, DownloadState::Pending);
        assert_eq!(resumed.bytes, 20);
        let (canceled, cancel) = ledger
            .update(
                3,
                DownloadProgress {
                    received: 20,
                    canceled: true,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(!cancel);
        assert_eq!(canceled.state, DownloadState::Failed);
        assert_eq!(canceled.error.as_deref(), Some("canceled"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
