//! Workspace registry persistence and read-only filesystem tree scanning.

use std::fs;
use std::path::{Path, PathBuf};

use adlo_domain::workspace::{sort_tree_nodes, validate_relative_path};
use adlo_protocol::{WorkspaceMeta, WorkspaceTreeNode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRegistry {
    #[serde(default)]
    pub current: Option<WorkspaceMeta>,
    #[serde(default)]
    pub workspaces: Vec<WorkspaceMeta>,
}

fn registry_path(data_dir: &Path) -> PathBuf {
    data_dir.join("workspaces.json")
}

pub fn load_workspace_registry(data_dir: &Path) -> Result<WorkspaceRegistry, String> {
    crate::config::read_json(&registry_path(data_dir))
}

pub fn save_workspace_registry(
    data_dir: &Path,
    registry: &WorkspaceRegistry,
) -> Result<(), String> {
    crate::config::write_json(&registry_path(data_dir), registry)
}

fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

fn workspace_id(path: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(path.as_bytes());
    let hash = hex::encode(hasher.finalize());
    format!("workspace-{}", &hash[..16])
}

/// Resolve an existing workspace directory (or create it when requested) into
/// canonical workspace metadata. Missing paths fail unless `create` is true.
pub fn open_workspace(path: &Path, create: bool, now_ms: i64) -> Result<WorkspaceMeta, String> {
    if create {
        fs::create_dir_all(path)
            .map_err(|error| format!("create workspace {}: {error}", path.display()))?;
    }
    let canonical = fs::canonicalize(path).map_err(|error| {
        format!(
            "workspace path does not exist: {} ({error})",
            path.display()
        )
    })?;
    if !canonical.is_dir() {
        return Err(format!(
            "workspace path is not a directory: {}",
            path.display()
        ));
    }
    let root_path = display_path(&canonical);
    let name = canonical
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| root_path.clone());
    Ok(WorkspaceMeta {
        id: workspace_id(&root_path),
        path: root_path.clone(),
        root_path,
        name,
        created_at: now_ms,
        updated_at: now_ms,
        last_opened_at: now_ms,
    })
}

/// Insert or refresh a workspace. Existing ids keep their original id and
/// creation time; `activate` also makes it the current workspace.
pub fn register_workspace(
    registry: &mut WorkspaceRegistry,
    meta: WorkspaceMeta,
    activate: bool,
    now_ms: i64,
) -> WorkspaceMeta {
    let existing = registry
        .workspaces
        .iter()
        .position(|item| item.id == meta.id || item.root_path == meta.root_path);
    let mut next = meta;
    if let Some(index) = existing {
        let previous = registry.workspaces.remove(index);
        next.id = previous.id;
        next.created_at = previous.created_at;
    }
    next.updated_at = now_ms;
    next.last_opened_at = now_ms;
    registry.workspaces.push(next.clone());
    if activate {
        registry.current = Some(next.clone());
    }
    next
}

/// Remove a workspace from the persisted registry without touching the
/// directory on disk. Removing the active workspace also clears `current`.
pub fn remove_workspace(registry: &mut WorkspaceRegistry, id: &str) -> bool {
    let before = registry.workspaces.len();
    registry.workspaces.retain(|workspace| workspace.id != id);
    let removed = registry.workspaces.len() != before;
    if registry
        .current
        .as_ref()
        .is_some_and(|current| current.id == id)
    {
        registry.current = None;
    }
    removed
}

/// Read one directory level inside a workspace. Paths returned to clients are
/// forward-slash relative paths; canonical containment rejects escapes and
/// symlink traversal outside the root.
pub fn list_tree_children(root: &Path, relative: &str) -> Result<Vec<WorkspaceTreeNode>, String> {
    validate_relative_path(relative).map_err(|error| error.to_string())?;
    let canonical_root =
        fs::canonicalize(root).map_err(|error| format!("workspace root: {error}"))?;
    let target = if relative.trim().is_empty() {
        canonical_root.clone()
    } else {
        canonical_root.join(relative)
    };
    let canonical_target = fs::canonicalize(&target)
        .map_err(|error| format!("workspace directory does not exist: {relative} ({error})"))?;
    if !canonical_target.starts_with(&canonical_root) {
        return Err("workspace path escapes the workspace root".into());
    }
    if !canonical_target.is_dir() {
        return Err(format!("workspace path is not a directory: {relative}"));
    }
    let entries = fs::read_dir(&canonical_target)
        .map_err(|error| format!("read workspace directory: {error}"))?;
    let mut nodes = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("workspace directory entry: {error}"))?;
        let path = entry.path();
        let relative_path = path
            .strip_prefix(&canonical_root)
            .map_err(|_| "workspace entry escaped the root".to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let kind = if path.is_dir() { "directory" } else { "file" };
        nodes.push(WorkspaceTreeNode {
            path: relative_path,
            name: entry.file_name().to_string_lossy().into_owned(),
            kind: kind.to_string(),
            children: Vec::new(),
        });
    }
    sort_tree_nodes(&mut nodes);
    Ok(nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_registry_round_trips_and_tree_is_sorted_and_confined() {
        let data = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        fs::create_dir_all(workspace.path().join("src")).unwrap();
        fs::write(workspace.path().join("README.md"), "hello").unwrap();
        fs::write(workspace.path().join("src/main.rs"), "fn main() {}").unwrap();
        let meta = open_workspace(workspace.path(), false, 100).unwrap();
        let mut registry = WorkspaceRegistry::default();
        let registered = register_workspace(&mut registry, meta, true, 200);
        assert_eq!(registered.id, registry.current.as_ref().unwrap().id);
        save_workspace_registry(data.path(), &registry).unwrap();
        let loaded = load_workspace_registry(data.path()).unwrap();
        assert_eq!(loaded.current.unwrap().root_path, registered.root_path);

        let root = list_tree_children(Path::new(&registered.root_path), "").unwrap();
        assert_eq!(root[0].kind, "directory");
        assert_eq!(root[0].path, "src");
        assert_eq!(root[1].name, "README.md");
        let src = list_tree_children(Path::new(&registered.root_path), "src").unwrap();
        assert_eq!(src[0].path, "src/main.rs");
        assert!(list_tree_children(Path::new(&registered.root_path), "../").is_err());
        assert!(list_tree_children(Path::new(&registered.root_path), "missing").is_err());
    }

    #[test]
    fn remove_workspace_clears_current_and_leaves_other_entries() {
        let mut registry = WorkspaceRegistry::default();
        let first = WorkspaceMeta {
            id: "workspace-first".into(),
            path: "E:/first".into(),
            root_path: "E:/first".into(),
            name: "first".into(),
            created_at: 1,
            updated_at: 1,
            last_opened_at: 1,
        };
        let second = WorkspaceMeta {
            id: "workspace-second".into(),
            name: "second".into(),
            root_path: "E:/second".into(),
            path: "E:/second".into(),
            ..first.clone()
        };
        registry.workspaces = vec![first.clone(), second.clone()];
        registry.current = Some(first.clone());
        assert!(!remove_workspace(&mut registry, "missing"));
        assert!(registry.current.is_some());
        assert!(remove_workspace(&mut registry, &first.id));
        assert!(registry.current.is_none());
        assert_eq!(registry.workspaces, vec![second.clone()]);
        registry.current = Some(second.clone());
        assert!(remove_workspace(&mut registry, &second.id));
        assert!(registry.current.is_none());
        assert!(registry.workspaces.is_empty());
    }
}
