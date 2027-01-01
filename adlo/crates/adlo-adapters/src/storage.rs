//! Read-only storage status scanning for the fresh Adlo data layout.
//!
//! Only categories that actually exist in the new architecture are scanned.
//! Legacy SQLite/tree-cache/snapshot/credential-file categories are reported as
//! omitted instead of being fabricated with zero-byte placeholders.

use std::fs;
use std::path::{Path, PathBuf};

use adlo_protocol::{StorageCategoryStatus, StorageMode, StorageOmittedCategory, StorageStatus};

/// Recursion depth cap so a pathological directory tree cannot hang status.
const MAX_DEPTH: usize = 64;
/// Entry budget per scanned target.
const MAX_ENTRIES: usize = 200_000;
/// Maximum foreign paths returned per category.
const MAX_FOREIGN: usize = 200;

struct WalkResult {
    bytes: u64,
    files: u64,
    entries: usize,
}

/// Bounded, symlink-avoiding recursive size/file count.
fn walk_usage(root: &Path, budget: &mut usize) -> WalkResult {
    let mut result = WalkResult {
        bytes: 0,
        files: 0,
        entries: 0,
    };
    if root.is_file() {
        if let Ok(meta) = fs::metadata(root) {
            result.bytes = meta.len();
            result.files = 1;
            result.entries = 1;
        }
        return result;
    }
    if !root.is_dir() {
        return result;
    }
    walk_dir(root, 0, budget, &mut result);
    result
}

fn walk_dir(dir: &Path, depth: usize, budget: &mut usize, result: &mut WalkResult) {
    if depth > MAX_DEPTH || *budget == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if *budget == 0 {
            break;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        *budget -= 1;
        result.entries += 1;
        if meta.is_dir() {
            walk_dir(&path, depth + 1, budget, result);
        } else if meta.is_file() {
            result.bytes = result.bytes.saturating_add(meta.len());
            result.files = result.files.saturating_add(1);
        }
    }
}

/// Collect files under `root` whose relative path is rejected by `owns`.
fn collect_foreign(root: &Path, owns: &dyn Fn(&Path) -> bool, budget: &mut usize) -> Vec<String> {
    let mut foreign = Vec::new();
    if !root.is_dir() {
        return foreign;
    }
    collect_foreign_dir(root, root, 0, owns, budget, &mut foreign);
    foreign.sort();
    foreign.truncate(MAX_FOREIGN);
    foreign
}

fn collect_foreign_dir(
    base: &Path,
    dir: &Path,
    depth: usize,
    owns: &dyn Fn(&Path) -> bool,
    budget: &mut usize,
    foreign: &mut Vec<String>,
) {
    if depth > MAX_DEPTH || *budget == 0 || foreign.len() >= MAX_FOREIGN * 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if *budget == 0 {
            break;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        *budget -= 1;
        if meta.is_dir() {
            collect_foreign_dir(base, &path, depth + 1, owns, budget, foreign);
        } else if meta.is_file() {
            let relative = path.strip_prefix(base).unwrap_or(&path);
            if !owns(relative) {
                foreign.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

fn top_component(relative: &Path) -> Option<String> {
    relative.components().find_map(|component| match component {
        std::path::Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
        _ => None,
    })
}

fn file_category(key: &str, path: &Path) -> StorageCategoryStatus {
    let exists = path.is_file();
    let (bytes, files) = if exists {
        (fs::metadata(path).map(|meta| meta.len()).unwrap_or(0), 1)
    } else {
        (0, 0)
    };
    StorageCategoryStatus {
        key: key.to_string(),
        path: path.to_string_lossy().into_owned(),
        exists,
        bytes,
        file_count: files,
        foreign_files: Vec::new(),
        immutable: false,
    }
}

fn dir_category(
    key: &str,
    display_path: &Path,
    targets: &[PathBuf],
    owns: Option<&dyn Fn(&Path) -> bool>,
) -> StorageCategoryStatus {
    let mut budget = MAX_ENTRIES;
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut exists = false;
    let mut foreign = Vec::new();
    for target in targets {
        if target.is_file() {
            exists = true;
            let usage = walk_usage(target, &mut budget);
            bytes = bytes.saturating_add(usage.bytes);
            files = files.saturating_add(usage.files);
            continue;
        }
        if target.is_dir() {
            exists = true;
            let usage = walk_usage(target, &mut budget);
            bytes = bytes.saturating_add(usage.bytes);
            files = files.saturating_add(usage.files);
            if let Some(owns) = owns {
                let mut foreign_budget = MAX_ENTRIES;
                foreign.extend(collect_foreign(target, owns, &mut foreign_budget));
            }
        }
    }
    foreign.sort();
    foreign.truncate(MAX_FOREIGN);
    StorageCategoryStatus {
        key: key.to_string(),
        path: display_path.to_string_lossy().into_owned(),
        exists,
        bytes,
        file_count: files,
        foreign_files: foreign,
        immutable: false,
    }
}

fn clipboard_owns(relative: &Path) -> bool {
    match top_component(relative).as_deref() {
        Some("history.json") => relative.components().count() == 1,
        Some("images" | "thumbs" | "html" | "rtf") => true,
        _ => false,
    }
}

fn logs_owns(relative: &Path) -> bool {
    relative
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".log"))
}

fn browser_owns(relative: &Path) -> bool {
    matches!(
        top_component(relative).as_deref(),
        Some("engine.sock" | "profile")
    )
}

fn harnesses_owns(relative: &Path) -> bool {
    matches!(top_component(relative).as_deref(), Some("dsh" | "opencode"))
}

fn env_hosted_owns(relative: &Path) -> bool {
    matches!(
        top_component(relative).as_deref(),
        Some("node" | "git" | "bash" | "cef" | "dsh" | "opencode")
    )
}

/// Scan the fresh data layout under `data_dir` and `log_dir` (read-only).
pub fn status(data_dir: &Path, log_dir: &Path) -> Result<StorageStatus, String> {
    let root_text = data_dir.to_string_lossy().into_owned();
    let mut categories = Vec::new();

    categories.push(dir_category(
        "config",
        &data_dir.join("config"),
        &[data_dir.join("config")],
        None,
    ));
    for (key, file_name) in [
        ("preferences", "preferences.json"),
        ("env_config", "env-config.json"),
        ("wizard", "wizard.json"),
        ("ui_state", "ui-state.json"),
        ("workspaces", "workspaces.json"),
    ] {
        categories.push(file_category(key, &data_dir.join(file_name)));
    }
    categories.push(dir_category(
        "clipboard",
        &data_dir.join("clipboard"),
        &[data_dir.join("clipboard")],
        Some(&clipboard_owns),
    ));
    categories.push(dir_category(
        "logs",
        log_dir,
        &[log_dir.to_path_buf()],
        Some(&logs_owns),
    ));
    categories.push(dir_category(
        "plugins",
        &data_dir.join("plugins"),
        &[
            data_dir.join("plugins.db"),
            data_dir.join("plugins"),
            data_dir.join("builtin-plugins"),
        ],
        None,
    ));
    categories.push(dir_category(
        "browser",
        &data_dir.join("browser"),
        &[data_dir.join("browser")],
        Some(&browser_owns),
    ));
    categories.push(dir_category(
        "harnesses",
        &data_dir.join("harnesses"),
        &[data_dir.join("harnesses")],
        Some(&harnesses_owns),
    ));
    categories.push(dir_category(
        "env_hosted",
        &data_dir.join("env-hosted"),
        &[data_dir.join("env-hosted")],
        Some(&env_hosted_owns),
    ));
    Ok(StorageStatus {
        mode: StorageMode::Unified,
        root: root_text.clone(),
        default_root: root_text.clone(),
        data_dir: root_text,
        log_dir: log_dir.to_string_lossy().into_owned(),
        read_only: true,
        categories,
        omitted_categories: omitted_categories(),
        tool_paths: Vec::new(),
    })
}

fn omitted(key: &str, reason: &str) -> StorageOmittedCategory {
    StorageOmittedCategory {
        key: key.to_string(),
        reason: reason.to_string(),
    }
}

fn omitted_categories() -> Vec<StorageOmittedCategory> {
    vec![
        omitted(
            "database",
            "the new architecture stores settings as JSON files; no SQLite application database exists",
        ),
        omitted(
            "downloads_db",
            "browser download history is not implemented in this build",
        ),
        omitted(
            "site_meta_db",
            "browser site metadata caching is not implemented in this build",
        ),
        omitted(
            "tree_cache",
            "workspace tree caching is not implemented in this build",
        ),
        omitted(
            "snapshot",
            "patch snapshots are not implemented in this build",
        ),
        omitted(
            "credentials_fallback",
            "credentials are managed by the OS keyring, not an app-data file",
        ),
        omitted(
            "downloads_default",
            "the user download directory is not application data and is never scanned here",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, bytes: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, vec![b'x'; bytes]).unwrap();
    }

    #[test]
    fn status_scans_real_categories_and_reports_foreign_files() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let logs = data.join("logs");
        write(&data.join("preferences.json"), 10);
        write(&data.join("env-config.json"), 20);
        write(&data.join("config").join("download-sources.json"), 30);
        write(&data.join("clipboard").join("history.json"), 5);
        write(&data.join("clipboard").join("images").join("a.png"), 7);
        write(&data.join("clipboard").join("user.txt"), 3);
        write(&logs.join("adlo-server.log"), 11);
        write(&logs.join("notes.txt"), 4);
        write(&data.join("plugins.db"), 13);
        write(
            &data.join("plugins").join("sample").join("manifest.json"),
            6,
        );
        write(&data.join("browser").join("profile").join("Preferences"), 8);
        write(&data.join("browser").join("stray.bin"), 2);
        write(
            &data
                .join("harnesses")
                .join("dsh")
                .join("versions")
                .join("selected.txt"),
            1,
        );
        write(&data.join("harnesses").join("other.txt"), 2);
        write(&data.join("env-hosted").join("node").join("VERSION"), 6);
        write(&data.join("env-hosted").join("intruder.txt"), 1);

        let status = status(&data, &logs).unwrap();
        assert_eq!(status.mode, StorageMode::Unified);
        assert_eq!(status.root, data.to_string_lossy());
        assert_eq!(status.default_root, data.to_string_lossy());
        assert_eq!(status.log_dir, logs.to_string_lossy());
        assert!(status.read_only);

        let category = |key: &str| {
            status
                .categories
                .iter()
                .find(|category| category.key == key)
                .unwrap_or_else(|| panic!("missing category {key}"))
        };
        assert!(category("config").exists);
        assert_eq!(category("config").bytes, 30);
        assert_eq!(category("preferences").bytes, 10);
        assert_eq!(category("preferences").file_count, 1);
        assert_eq!(category("clipboard").bytes, 15);
        assert_eq!(category("clipboard").file_count, 3);
        assert_eq!(category("clipboard").foreign_files, vec!["user.txt"]);
        assert_eq!(category("logs").bytes, 15);
        assert_eq!(category("logs").foreign_files, vec!["notes.txt"]);
        assert_eq!(category("plugins").bytes, 19);
        assert_eq!(category("plugins").file_count, 2);
        assert_eq!(category("browser").bytes, 10);
        assert_eq!(category("browser").foreign_files, vec!["stray.bin"]);
        assert_eq!(category("harnesses").bytes, 3);
        assert_eq!(category("harnesses").foreign_files, vec!["other.txt"]);
        assert_eq!(category("env_hosted").bytes, 7);
        assert_eq!(category("env_hosted").foreign_files, vec!["intruder.txt"]);
        assert!(!category("wizard").exists);
        for category in &status.categories {
            assert!(!category.immutable);
        }
        let omitted: Vec<&str> = status
            .omitted_categories
            .iter()
            .map(|category| category.key.as_str())
            .collect();
        assert!(omitted.contains(&"database"));
        assert!(omitted.contains(&"tree_cache"));
        assert!(status.tool_paths.is_empty());
    }

    #[test]
    fn missing_root_reports_empty_categories_without_error() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("does-not-exist");
        let status = status(&missing, &missing.join("logs")).unwrap();
        assert!(status.categories.iter().all(|category| !category.exists));
        assert!(status.categories.iter().all(|category| category.bytes == 0));
    }
}
