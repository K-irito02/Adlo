//! Minimal host-side building blocks used by version management.
//!
//! Ported from the legacy hosted helpers with the old error type replaced by
//! [`super::HarnessError`] and all directories passed in explicitly.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use super::HarnessError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProgressPhase {
    Preparing,
    Installing,
    Removing,
    Finalizing,
}

/// Progress snapshot with `kind` as a string so callers can share one DTO
/// shape for install/uninstall/update tasks.
#[derive(Debug, Clone, Serialize)]
pub struct ProgressSnapshot {
    pub kind: String,
    pub version: String,
    pub phase: ProgressPhase,
    pub percent: Option<u8>,
    pub done: u64,
    pub total: u64,
    pub cancellable: bool,
    pub error: Option<String>,
}

#[derive(Clone, Default)]
pub struct ProgressTask {
    state: Arc<Mutex<Option<ProgressSnapshot>>>,
    cancelled: Arc<AtomicBool>,
}

impl ProgressTask {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin(&self, kind: &str, label: &str) -> bool {
        self.begin_with(kind, label, true)
    }

    /// Begin a task with an explicit cancellability flag. A snapshot carrying
    /// an `error` is finished-but-failed and does not block the next begin.
    pub fn begin_with(&self, kind: &str, label: &str, cancellable: bool) -> bool {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_ref().is_some_and(|task| task.error.is_none()) {
            return false;
        }
        self.cancelled.store(false, Ordering::SeqCst);
        *guard = Some(ProgressSnapshot {
            kind: kind.to_string(),
            version: label.to_string(),
            phase: ProgressPhase::Preparing,
            percent: Some(0),
            done: 0,
            total: 0,
            cancellable,
            error: None,
        });
        true
    }

    pub fn update(
        &self,
        phase: ProgressPhase,
        percent: Option<u8>,
        done: u64,
        total: u64,
        cancellable: bool,
    ) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(task) = guard.as_mut() {
            task.phase = phase;
            task.percent = percent.map(|p| p.min(100));
            task.done = done;
            task.total = total;
            task.cancellable = cancellable;
        }
    }

    pub fn set_version(&self, version: &str) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(task) = guard.as_mut() {
            task.version = version.to_string();
        }
    }

    pub fn set_error(&self, message: &str) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(task) = guard.as_mut() {
            task.error = Some(message.to_string());
        }
    }

    /// Fail the task and release the running slot without discarding the
    /// reason: the error snapshot stays pollable and is treated as finished.
    pub fn abort_with(&self, message: &str) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(task) = guard.as_mut() {
            task.error = Some(message.to_string());
            task.cancellable = false;
            task.phase = ProgressPhase::Finalizing;
        }
        self.cancelled.store(false, Ordering::SeqCst);
    }

    pub fn snapshot(&self) -> Option<ProgressSnapshot> {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Drop a finished-but-failed snapshot without touching a running task.
    pub fn clear_errored(&self) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_ref().is_some_and(|task| task.error.is_some()) {
            *guard = None;
        }
    }

    pub fn finish(&self) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
        self.cancelled.store(false, Ordering::SeqCst);
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(task) = guard.as_mut() {
            task.cancellable = false;
            task.phase = ProgressPhase::Finalizing;
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Version directory + marker view. `root` is the version root holding
/// `installed/` and `selected.txt`; `name` is empty for a direct layout.
pub struct HostedVersions {
    root: PathBuf,
    name: String,
    marker_rel: PathBuf,
}

impl HostedVersions {
    pub fn open(root: &Path, name: &str, marker_rel: &str) -> Self {
        Self {
            root: root.to_path_buf(),
            name: name.to_string(),
            marker_rel: PathBuf::from(marker_rel),
        }
    }

    fn installed_dir(&self) -> PathBuf {
        self.root.join(&self.name).join("installed")
    }

    pub fn version_dir(&self, version: &str) -> PathBuf {
        self.installed_dir().join(version)
    }

    pub fn installed_marker(&self, version: &str) -> PathBuf {
        self.version_dir(version).join(&self.marker_rel)
    }

    pub fn is_installed(&self, version: &str) -> bool {
        self.installed_marker(version).is_file()
    }

    pub fn mark_installed(&self, version: &str) -> Result<(), HarnessError> {
        let marker = self.installed_marker(version);
        std::fs::create_dir_all(marker.parent().expect("marker has parent"))
            .map_err(|e| HarnessError::Io(format!("create {}: {e}", marker.display())))?;
        std::fs::write(&marker, "")
            .map_err(|e| HarnessError::Io(format!("write {}: {e}", marker.display())))
    }

    /// Installed versions sorted ascending by semver (not lexicographic).
    pub fn installed_versions(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.installed_dir()) else {
            return Vec::new();
        };
        let mut parsed: Vec<(semver::Version, String)> = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !self.is_installed(&name) {
                continue;
            }
            if let Ok(version) = semver::Version::parse(&name) {
                parsed.push((version, name));
            }
        }
        parsed.sort_by(|a, b| a.0.cmp(&b.0));
        parsed.into_iter().map(|(_, version)| version).collect()
    }

    pub fn best_fallback(&self) -> Option<String> {
        self.installed_versions().into_iter().next_back()
    }

    pub fn selected_file_path(&self) -> PathBuf {
        self.root.join(&self.name).join("selected.txt")
    }

    pub fn read_selected(&self) -> Result<Option<String>, HarnessError> {
        let path = self.selected_file_path();
        if !path.exists() {
            return Ok(None);
        }
        let raw = std::fs::read_to_string(&path)
            .map_err(|e| HarnessError::Io(format!("read {}: {e}", path.display())))?;
        let version = raw.trim().to_string();
        if !semver_check(&version) {
            return Ok(None);
        }
        Ok(if self.is_installed(&version) {
            Some(version)
        } else {
            None
        })
    }

    pub fn write_selected(&self, version: &str) -> Result<(), HarnessError> {
        if !self.is_installed(version) {
            return Err(HarnessError::InvalidInput(format!(
                "{version} not installed"
            )));
        }
        let path = self.selected_file_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| HarnessError::Io(format!("create {}: {e}", parent.display())))?;
        }
        std::fs::write(&path, version)
            .map_err(|e| HarnessError::Io(format!("write {}: {e}", path.display())))
    }
}

fn semver_check(version: &str) -> bool {
    !version.contains(['/', '\\']) && version.parse::<semver::Version>().is_ok()
}

/// Report leftover `*.old-<nonce>` backups directly inside `dir`.
///
/// Deletion is deliberately NOT performed here so a crash during swap remains
/// manually recoverable.
pub fn warn_stale_backups(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.contains(".old-") {
            continue;
        }
        let path = entry.path();
        tracing::warn!(
            path = %path.display(),
            "swap: leftover backup found (kept for manual recovery; not deleted)"
        );
    }
}

fn swap_nonce() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default()
}

/// Move/copy a staging version directory into its final location, keeping the
/// previous target recoverable until the new copy is in place.
pub fn swap_into_place(staging: &Path, target: &Path) -> Result<(), HarnessError> {
    let io = |ctx: &str, e: std::io::Error| HarnessError::Io(format!("{ctx}: {e}"));
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| io(&format!("create {}", parent.display()), e))?;
    }
    if target.exists() {
        let old = target.with_extension(format!("old-{}", swap_nonce()));
        std::fs::rename(target, &old).map_err(|e| io("backup old", e))?;
        let result = swap_rename_or_copy(staging, target);
        if result.is_err() {
            if let Err(e) = std::fs::rename(&old, target) {
                tracing::warn!(
                    from = %old.display(),
                    to = %target.display(),
                    error = %e,
                    "swap: restore old version failed"
                );
            }
            return result;
        }
        if let Err(e) = std::fs::remove_dir_all(&old) {
            tracing::warn!(
                path = %old.display(),
                error = %e,
                "swap: remove backup failed (new version kept)"
            );
        }
    } else {
        swap_rename_or_copy(staging, target)?;
    }
    Ok(())
}

fn swap_rename_or_copy(staging: &Path, target: &Path) -> Result<(), HarnessError> {
    if std::fs::rename(staging, target).is_ok() {
        return Ok(());
    }
    if let Err(e) = copy_dir(staging, target) {
        if let Err(cleanup) = std::fs::remove_dir_all(target) {
            tracing::warn!(
                path = %target.display(),
                error = %cleanup,
                "swap: remove half-copied target failed"
            );
        }
        return Err(e);
    }
    if let Err(e) = std::fs::remove_dir_all(staging) {
        tracing::warn!(
            path = %staging.display(),
            error = %e,
            "swap: remove staging failed after successful copy (target complete)"
        );
    }
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), HarnessError> {
    std::fs::create_dir_all(to)
        .map_err(|e| HarnessError::Io(format!("create {}: {e}", to.display())))?;
    let entries = std::fs::read_dir(from)
        .map_err(|e| HarnessError::Io(format!("read {}: {e}", from.display())))?;
    for entry in entries {
        let entry = entry
            .map_err(|e| HarnessError::Io(format!("read entry in {}: {e}", from.display())))?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if is_link(&src) {
            return Err(HarnessError::Io(format!("refuse link {}", src.display())));
        }
        let file_type = entry
            .file_type()
            .map_err(|e| HarnessError::Io(format!("stat {}: {e}", src.display())))?;
        if file_type.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst)
                .map_err(|e| HarnessError::Io(format!("copy {}: {e}", src.display())))?;
        }
    }
    Ok(())
}

fn is_link(path: &Path) -> bool {
    let Ok(md) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if md.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nanos() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    }

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("adlo_hosted_{tag}_{}", nanos()))
    }

    #[test]
    fn second_begin_while_running_returns_false_and_cancel_marks() {
        let task = ProgressTask::new();
        assert!(task.begin("install", "node 22.14.0"));
        assert!(!task.begin("install", "node 22.14.0"));
        task.cancel();
        assert!(task.is_cancelled());
        task.finish();
        assert!(task.snapshot().is_none());
        assert!(task.begin("install", "node 22.14.0"));
    }

    #[test]
    fn begin_update_set_version_set_error_finish() {
        let task = ProgressTask::new();
        task.update(ProgressPhase::Installing, Some(10), 1, 2, true);
        task.set_version("x");
        task.set_error("boom");
        assert!(task.snapshot().is_none());

        assert!(task.begin("dsh-install", "1.2.3"));
        let snap = task.snapshot().expect("task");
        assert_eq!(snap.kind, "dsh-install");
        assert_eq!(snap.version, "1.2.3");
        assert_eq!(snap.phase, ProgressPhase::Preparing);
        assert_eq!(snap.percent, Some(0));
        assert!(snap.error.is_none());

        task.update(ProgressPhase::Installing, Some(142), 10, 20, true);
        task.set_version("2.0.0");
        task.set_error("mirror timeout");
        let snap = task.snapshot().expect("task");
        assert_eq!(snap.phase, ProgressPhase::Installing);
        assert_eq!(snap.percent, Some(100));
        assert_eq!(snap.done, 10);
        assert_eq!(snap.total, 20);
        assert_eq!(snap.version, "2.0.0");
        assert_eq!(snap.error.as_deref(), Some("mirror timeout"));

        task.finish();
        assert!(task.snapshot().is_none());
        assert!(!task.is_cancelled());
    }

    #[test]
    fn snapshot_serializes_snake_case_for_caller_dto() {
        let task = ProgressTask::new();
        assert!(task.begin("env-node-install", "node 22.14.0"));
        let json = serde_json::to_value(task.snapshot().expect("task")).expect("json");
        assert_eq!(json["kind"], "env-node-install");
        assert_eq!(json["phase"], "preparing");
        assert_eq!(json["version"], "node 22.14.0");
    }

    #[test]
    fn clear_errored_only_drops_failed_snapshots() {
        let task = ProgressTask::new();
        assert!(task.begin_with("env-node-install", "node 22.14.0", false));
        task.clear_errored();
        assert!(task.snapshot().is_some(), "running task must stay");

        task.set_error("boom");
        task.clear_errored();
        assert!(
            task.snapshot().is_none(),
            "errored snapshot must be cleared"
        );

        task.clear_errored();
        assert!(task.snapshot().is_none(), "no-op when empty");
    }

    #[test]
    fn begin_with_sets_cancellable_false_for_env_tasks() {
        let task = ProgressTask::new();
        assert!(task.begin_with("env-node-install", "node 22.14.0", false));
        assert!(!task.snapshot().expect("task").cancellable);
        task.finish();
        assert!(task.begin("dsh-install", "1.2.3"));
        assert!(task.snapshot().expect("task").cancellable);
    }

    #[test]
    fn abort_with_keeps_error_and_unblocks_next_begin() {
        let task = ProgressTask::new();
        assert!(task.begin_with("env-node-install", "node 22.14.0", false));
        task.abort_with("task aborted unexpectedly");
        let snap = task.snapshot().expect("error snapshot stays pollable");
        assert_eq!(snap.error.as_deref(), Some("task aborted unexpectedly"));
        assert!(!snap.cancellable);
        assert!(task.begin_with("env-node-install", "node 22.14.0", false));
        assert!(task.snapshot().expect("fresh task").error.is_none());
    }

    #[test]
    fn ignores_empty_dirs_and_non_semver() {
        let tmp = temp_path("hv_basic");
        let hv = HostedVersions::open(&tmp, "node", ".installed-ok");
        std::fs::create_dir_all(tmp.join("node").join("installed").join("empty")).unwrap();
        std::fs::create_dir_all(tmp.join("node").join("installed").join("xx")).unwrap();
        hv.mark_installed("22.14.0").expect("mark");
        assert_eq!(hv.installed_versions(), vec!["22.14.0".to_string()]);
        assert_eq!(hv.best_fallback().as_deref(), Some("22.14.0"));
        hv.write_selected("22.14.0").expect("select");
        assert_eq!(
            hv.read_selected().expect("read").as_deref(),
            Some("22.14.0")
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn selected_file_path_lands_under_name_dir() {
        let hv = HostedVersions::open(Path::new("D:/d"), "env-hosted/node", "node.exe");
        assert_eq!(
            hv.selected_file_path(),
            PathBuf::from("D:/d/env-hosted/node/selected.txt")
        );
    }

    #[test]
    fn installed_versions_sorts_by_semver_not_lexicographic() {
        let tmp = temp_path("hv_semver_sort");
        let hv = HostedVersions::open(&tmp, "node", ".installed-ok");
        hv.mark_installed("10.0.0").expect("mark 10");
        hv.mark_installed("9.0.0").expect("mark 9");
        assert_eq!(
            hv.installed_versions(),
            vec!["9.0.0".to_string(), "10.0.0".to_string()]
        );
        assert_eq!(hv.best_fallback().as_deref(), Some("10.0.0"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn stable_outranks_prerelease_but_prerelease_sorts_first() {
        let tmp = temp_path("hv_pre_sort");
        let hv = HostedVersions::open(&tmp, "node", ".installed-ok");
        hv.mark_installed("24.22.1-rc.1").expect("mark rc");
        hv.mark_installed("24.22.1").expect("mark stable");
        assert_eq!(
            hv.installed_versions(),
            vec!["24.22.1-rc.1".to_string(), "24.22.1".to_string()]
        );
        assert_eq!(hv.best_fallback().as_deref(), Some("24.22.1"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn read_selected_rejects_non_semver_values() {
        let tmp = temp_path("hv_bad_selected");
        let hv = HostedVersions::open(&tmp, "node", ".installed-ok");
        std::fs::create_dir_all(tmp.join("node")).expect("mkdir");
        std::fs::write(hv.selected_file_path(), "../../evil\n").expect("write selected");
        assert_eq!(hv.read_selected().expect("read"), None);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn swap_replaces_target_and_keeps_old_on_nothing_else() {
        let tmp = temp_path("swap");
        let target = tmp.join("installed").join("1.0.0");
        std::fs::create_dir_all(target.join("lib")).unwrap();
        std::fs::write(target.join("lib").join("old.txt"), "old").unwrap();
        let staging = tmp.join(".tmp-1.0.0-x");
        std::fs::create_dir_all(staging.join("lib")).unwrap();
        std::fs::write(staging.join("lib").join("new.txt"), "new").unwrap();
        swap_into_place(&staging, &target).expect("swap");
        assert!(target.join("lib").join("new.txt").is_file());
        assert!(!staging.exists(), "staging must be gone");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn warn_stale_backups_keeps_old_residue() {
        let tmp = temp_path("swap_stale");
        let live = tmp.join("1.0.0");
        let stale = tmp.join("1.0.old-123");
        std::fs::create_dir_all(live.join("lib")).unwrap();
        std::fs::create_dir_all(stale.join("lib")).unwrap();
        std::fs::write(stale.join("lib").join("old.txt"), "old").unwrap();
        warn_stale_backups(&tmp);
        assert!(live.is_dir(), "live version must stay");
        assert!(stale.is_dir(), "leftover backup must not be deleted");
        assert!(stale.join("lib").join("old.txt").is_file());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn swap_creates_missing_target_parent() {
        let tmp = temp_path("swap_parent");
        let target = tmp.join("nested").join("created").join("1.0.0");
        let staging = tmp.join(".tmp-1.0.0-x");
        std::fs::create_dir_all(staging.join("lib")).unwrap();
        std::fs::write(staging.join("lib").join("new.txt"), "new").unwrap();
        assert!(
            !target.parent().expect("parent").exists(),
            "parent must start absent"
        );
        swap_into_place(&staging, &target).expect("swap with missing parent");
        assert!(target.join("lib").join("new.txt").is_file());
        assert!(!staging.exists(), "rename path must consume staging");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
