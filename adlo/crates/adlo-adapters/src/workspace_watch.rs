//! Filesystem watcher for the active workspace. API mutations already emit
//! precise events; this watcher reports changes made outside the server.

use std::fs;
use std::path::{Path, PathBuf};

use notify::event::ModifyKind;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

pub struct WorkspaceWatcher {
    _watcher: RecommendedWatcher,
    pub root: PathBuf,
}

/// Watch `root` recursively and forward normalized workspace-relative paths
/// with a coarse operation kind (`created`, `updated`, `renamed`, `deleted`).
pub fn watch_workspace(
    root: &Path,
    on_event: impl Fn(String, &'static str) + Send + 'static,
) -> Result<WorkspaceWatcher, String> {
    let canonical = fs::canonicalize(root).map_err(|error| format!("watch root: {error}"))?;
    let callback_root = canonical.clone();
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        let Ok(event) = result else {
            return;
        };
        let kind = match event.kind {
            EventKind::Create(_) => "created",
            EventKind::Modify(ModifyKind::Name(_)) => "renamed",
            EventKind::Modify(_) => "updated",
            EventKind::Remove(_) => "deleted",
            _ => return,
        };
        for path in event.paths {
            if path
                .components()
                .any(|component| component.as_os_str() == ".git")
            {
                continue;
            }
            let Ok(relative) = path.strip_prefix(&callback_root) else {
                continue;
            };
            if relative.as_os_str().is_empty() {
                continue;
            }
            let relative = relative.to_string_lossy().replace('\\', "/");
            on_event(relative, kind);
        }
    })
    .map_err(|error| format!("create workspace watcher: {error}"))?;
    watcher
        .watch(&canonical, RecursiveMode::Recursive)
        .map_err(|error| format!("watch workspace: {error}"))?;
    Ok(WorkspaceWatcher {
        _watcher: watcher,
        root: canonical,
    })
}
