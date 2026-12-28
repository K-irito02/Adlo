//! Workspace file/changes panel model for the Rune shell.

const MAX_FLATTENED_FILES: usize = 120;
const MAX_FLATTENED_DEPTH: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileNode {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GitView {
    pub is_repo: bool,
    pub branch: Option<String>,
    pub staged: Vec<String>,
    pub unstaged: Vec<String>,
    pub untracked: Vec<String>,
    pub conflicts: Vec<String>,
}

impl GitView {
    pub fn total_changes(&self) -> usize {
        self.staged.len() + self.unstaged.len() + self.untracked.len() + self.conflicts.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkspaceView {
    pub open: bool,
    pub name: String,
    pub root_path: String,
    pub files: Vec<FileNode>,
    pub git: GitView,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSummary {
    pub name: String,
    pub root_path: String,
}

fn ipc_data(body: &str, label: &str) -> Result<serde_json::Value, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("{label} JSON: {e}"))?;
    if value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        let code = value.pointer("/error/code").and_then(|v| v.as_str()).unwrap_or("ERROR");
        let message = value.pointer("/error/message").and_then(|v| v.as_str()).unwrap_or(label);
        return Err(format!("{code}: {message}"));
    }
    Ok(value.get("data").cloned().unwrap_or(serde_json::Value::Null))
}

pub fn parse_workspace_current(body: &str) -> Result<Option<WorkspaceSummary>, String> {
    let data = ipc_data(body, "workspace current")?;
    if !data.is_object() {
        return Ok(None);
    }
    let name = data.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let root_path = data.get("rootPath").and_then(|v| v.as_str()).unwrap_or("").to_string();
    Ok(Some(WorkspaceSummary { name, root_path }))
}

fn flatten_nodes(nodes: &[serde_json::Value], depth: usize, out: &mut Vec<FileNode>) {
    if depth > MAX_FLATTENED_DEPTH || out.len() >= MAX_FLATTENED_FILES {
        return;
    }
    for node in nodes {
        if out.len() >= MAX_FLATTENED_FILES {
            break;
        }
        let path = node.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let name = node.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let kind = node.get("kind").and_then(|v| v.as_str()).unwrap_or("file").to_string();
        out.push(FileNode { path, name, kind, depth });
        if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
            flatten_nodes(children, depth + 1, out);
        }
    }
}

pub fn parse_workspace_tree(body: &str) -> Result<Vec<FileNode>, String> {
    let data = ipc_data(body, "workspace tree")?;
    let tree = data.get("tree").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let mut out = Vec::new();
    flatten_nodes(&tree, 0, &mut out);
    Ok(out)
}

fn string_list(value: Option<&serde_json::Value>) -> Vec<String> {
    value
        .and_then(|v| v.as_array())
        .map(|items| {
            items.iter().filter_map(|v| v.as_str().map(str::to_string)).collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

pub fn parse_git_status(body: &str) -> Result<GitView, String> {
    let data = ipc_data(body, "git status")?;
    Ok(GitView {
        is_repo: data.get("isRepo").and_then(|v| v.as_bool()).unwrap_or(false),
        branch: data.get("branch").and_then(|v| v.as_str()).map(str::to_string),
        staged: string_list(data.get("staged")),
        unstaged: string_list(data.get("unstaged")),
        untracked: string_list(data.get("untracked")),
        conflicts: string_list(data.get("conflicts")),
    })
}

pub fn workspace_from_parts(
    summary: Option<WorkspaceSummary>,
    tree: Result<Vec<FileNode>, String>,
    git: Result<GitView, String>,
) -> WorkspaceView {
    let Some(summary) = summary else {
        return WorkspaceView {
            note: "未打开工作区".to_string(), ..WorkspaceView::default()
        };
    };
    let mut note = String::new();
    let files = match tree {
        Ok(files) => files,
        Err(error) => {
            note = format!("文件树加载失败：{error}");
            Vec::new()
        },
    };
    let git = match git {
        Ok(git) => git,
        Err(error) => {
            if note.is_empty() {
                note = format!("Git 状态加载失败：{error}");
            }
            GitView::default()
        },
    };
    WorkspaceView { open: true, name: summary.name, root_path: summary.root_path, files, git, note }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_workspace_current_returns_none_for_null() {
        assert_eq!(parse_workspace_current(r#"{"ok":true,"data":null}"#), Ok(None));
    }

    #[test]
    fn parse_workspace_current_reads_name_and_root() {
        let body = r#"{"ok":true,"data":{"id":"w1","name":"Adlo","rootPath":"/repo/adlo"}}"#;
        assert_eq!(
            parse_workspace_current(body),
            Ok(Some(WorkspaceSummary { name: "Adlo".into(), root_path: "/repo/adlo".into() }))
        );
    }

    #[test]
    fn parse_workspace_tree_flattens_nested_nodes() {
        let body = r#"{
            "ok": true,
            "data": {
                "tree": [
                    {
                        "path": "src",
                        "name": "src",
                        "kind": "dir",
                        "children": [
                            {"path": "src/main.rs", "name": "main.rs", "kind": "file", "children": []}
                        ]
                    },
                    {"path": "README.md", "name": "README.md", "kind": "file", "children": []}
                ]
            }
        }"#;
        let files = parse_workspace_tree(body).unwrap();
        assert_eq!(files.len(), 3);
        assert_eq!(files[0].name, "src");
        assert_eq!(files[0].kind, "dir");
        assert_eq!(files[1].name, "main.rs");
        assert_eq!(files[1].depth, 1);
        assert_eq!(files[2].name, "README.md");
    }

    #[test]
    fn parse_git_status_collects_change_lists() {
        let body = r#"{
            "ok": true,
            "data": {
                "isRepo": true,
                "branch": "slot-1",
                "staged": ["a.rs"],
                "unstaged": ["b.rs"],
                "untracked": ["new.txt"],
                "conflicts": []
            }
        }"#;
        let git = parse_git_status(body).unwrap();
        assert!(git.is_repo);
        assert_eq!(git.branch.as_deref(), Some("slot-1"));
        assert_eq!(git.staged, vec!["a.rs".to_string()]);
        assert_eq!(git.unstaged, vec!["b.rs".to_string()]);
        assert_eq!(git.untracked, vec!["new.txt".to_string()]);
        assert_eq!(git.total_changes(), 3);
    }

    #[test]
    fn workspace_from_parts_keeps_open_summary_and_surfaces_errors() {
        let summary = Some(WorkspaceSummary { name: "adlo".into(), root_path: "/repo".into() });
        let view = workspace_from_parts(
            summary,
            Err("boom".into()),
            Ok(GitView { is_repo: true, ..GitView::default() }),
        );
        assert!(view.open);
        assert!(view.files.is_empty());
        assert!(view.note.contains("boom"));
        let closed = workspace_from_parts(None, Ok(vec![]), Ok(GitView::default()));
        assert!(!closed.open);
        assert_eq!(closed.note, "未打开工作区");
    }
}
