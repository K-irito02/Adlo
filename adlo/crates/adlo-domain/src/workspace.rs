//! Workspace path rules and deterministic tree ordering. Filesystem access is
//! an adapter concern.

use std::path::{Component, Path};

use adlo_protocol::WorkspaceTreeNode;
use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum WorkspacePathError {
    #[error("relative workspace path must stay inside the workspace")]
    Traversal,
    #[error("relative workspace path contains a NUL byte")]
    Nul,
}

/// Validate a client-supplied path relative to the workspace root. Empty is the
/// root itself; absolute paths, drive prefixes and `..` are rejected.
pub fn validate_relative_path(relative: &str) -> Result<(), WorkspacePathError> {
    if relative.contains('\0') {
        return Err(WorkspacePathError::Nul);
    }
    if relative.trim().is_empty() {
        return Ok(());
    }
    if Path::new(relative).is_absolute() {
        return Err(WorkspacePathError::Traversal);
    }
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(WorkspacePathError::Traversal);
            }
        }
    }
    Ok(())
}

/// File-tree rows: directories before files, then case-insensitive name and path.
pub fn sort_tree_nodes(nodes: &mut [WorkspaceTreeNode]) {
    nodes.sort_by(|a, b| {
        let a_dir = a.kind == "directory";
        let b_dir = b.kind == "directory";
        b_dir
            .cmp(&a_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.path.cmp(&b.path))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, kind: &str) -> WorkspaceTreeNode {
        WorkspaceTreeNode {
            path: name.into(),
            name: name.into(),
            kind: kind.into(),
            children: Vec::new(),
        }
    }

    #[test]
    fn relative_paths_reject_traversal_and_absolute_forms() {
        assert!(validate_relative_path("").is_ok());
        assert!(validate_relative_path("src/main.rs").is_ok());
        assert!(validate_relative_path("./src/./main.rs").is_ok());
        assert!(validate_relative_path("../outside").is_err());
        assert!(validate_relative_path("src/../../outside").is_err());
        assert!(validate_relative_path("/etc/passwd").is_err());
        assert!(validate_relative_path("C:\\Windows").is_err());
        assert!(validate_relative_path("a\0b").is_err());
    }

    #[test]
    fn tree_nodes_sort_dirs_first_then_case_insensitive_name() {
        let mut nodes = vec![
            node("zeta.txt", "file"),
            node("Beta", "file"),
            node("src", "directory"),
            node("alpha", "directory"),
        ];
        sort_tree_nodes(&mut nodes);
        assert_eq!(
            nodes
                .iter()
                .map(|node| node.name.as_str())
                .collect::<Vec<_>>(),
            ["alpha", "src", "Beta", "zeta.txt"]
        );
    }
}
