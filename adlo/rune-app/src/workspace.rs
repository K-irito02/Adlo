//! Workspace file/changes panel model for the Rune shell.

use std::collections::{BTreeMap, BTreeSet};

use rune::TextEdit;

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

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecentWorkspace {
    pub id: String,
    pub path: String,
    pub root_path: String,
    pub name: String,
    pub last_opened_at: i64,
    pub is_pinned: bool,
    pub pinned_order: i32,
    pub unpinned_order: i32,
    pub removed_from_sidebar: bool,
    pub available: bool,
}

impl RecentWorkspace {
    pub fn visible(&self) -> bool {
        !self.removed_from_sidebar && self.available
    }

    pub fn effective_root(&self) -> &str {
        if self.root_path.is_empty() { &self.path } else { &self.root_path }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TreeNode {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub children: Vec<TreeNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchHit {
    pub path: String,
    pub line: u64,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileNameHit {
    pub path: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutlineItem {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub line: u64,
    pub end_line: Option<u64>,
    pub depth: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileDocument {
    pub path: String,
    pub content: String,
    pub last_modified_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChangePreview {
    pub path: String,
    pub change_kind: String,
    pub status: String,
    pub base_exists: bool,
    pub current_exists: bool,
    pub base_content: String,
    pub current_content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchMode {
    #[default]
    Content,
    FileName,
}

impl SearchMode {
    pub fn id(self) -> &'static str {
        match self {
            Self::Content => "content",
            Self::FileName => "name",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Content => "searchScopeContent",
            Self::FileName => "searchScopeFile",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SelectedFile {
    pub workspace_path: String,
    pub relative_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum WorkspaceDialog {
    #[default]
    None,
    AddWorkspace,
    OpenWorkspace,
    CreateWorkspace,
    CreateFile {
        workspace_path: String,
    },
    CreateFolder {
        workspace_path: String,
    },
    Rename {
        workspace_path: String,
        relative_path: String,
    },
    Delete {
        workspace_path: String,
        relative_path: String,
    },
    RemoveWorkspace {
        workspace_id: String,
        name: String,
    },
}

impl WorkspaceDialog {
    pub fn is_open(&self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn needs_input(&self) -> bool {
        !matches!(self, Self::None | Self::Delete { .. } | Self::RemoveWorkspace { .. })
    }

    pub fn title_key(&self) -> &'static str {
        match self {
            Self::None => "",
            Self::AddWorkspace | Self::OpenWorkspace => "workspaceOpenTitle",
            Self::CreateWorkspace => "workspaceNewTitle",
            Self::CreateFile { .. } => "fileNewFile",
            Self::CreateFolder { .. } => "fileNewFolder",
            Self::Rename { .. } => "rename",
            Self::Delete { .. } => "delete",
            Self::RemoveWorkspace { .. } => "workspaceRemoveConfirmTitle",
        }
    }

    pub fn confirm_key(&self) -> &'static str {
        match self {
            Self::None => "",
            Self::CreateWorkspace => "workspaceNewCreate",
            Self::Delete { .. } | Self::RemoveWorkspace { .. } => "confirm",
            Self::AddWorkspace | Self::OpenWorkspace => "workspaceOpenFolder",
            Self::CreateFile { .. } | Self::CreateFolder { .. } | Self::Rename { .. } => "confirm",
        }
    }
}

/// Key for a directory's children bucket: `<workspace path>\n<relative dir>`.
pub fn dir_key(workspace_path: &str, relative_path: &str) -> String {
    format!("{workspace_path}\n{relative_path}")
}

/// Runtime state for the workspace/file/changes slice.
#[derive(Default)]
pub struct WorkspaceState {
    pub recent: Vec<RecentWorkspace>,
    pub current: Option<WorkspaceSummary>,
    /// Root children per workspace path (`POST /workspace/tree-children`, relativePath `""`).
    pub trees: BTreeMap<String, Vec<TreeNode>>,
    /// Lazily loaded children per `<workspace>\n<relative dir>`.
    pub children: BTreeMap<String, Vec<TreeNode>>,
    pub expanded: BTreeSet<String>,
    pub dir_loading: BTreeSet<String>,
    pub dir_errors: BTreeMap<String, String>,
    pub git: BTreeMap<String, GitView>,
    pub git_errors: BTreeMap<String, String>,
    pub selected_workspace: Option<String>,
    pub selected_file: Option<SelectedFile>,
    pub file_doc: Option<FileDocument>,
    pub file_error: Option<String>,
    pub outline: Vec<OutlineItem>,
    pub outline_error: Option<String>,
    pub search_input: TextEdit,
    pub search_query: String,
    pub search_mode: SearchMode,
    pub search_match_case: bool,
    pub search_hits: Vec<SearchHit>,
    pub search_file_hits: Vec<FileNameHit>,
    pub search_has_more: bool,
    pub search_loading: bool,
    pub search_error: Option<String>,
    pub search_offset: usize,
    pub dialog: WorkspaceDialog,
    pub dialog_input: TextEdit,
    pub banner_error: Option<String>,
    pub loading: bool,
    pub generation: u64,
}

impl WorkspaceState {
    pub fn visible_workspaces(&self) -> Vec<&RecentWorkspace> {
        self.recent.iter().filter(|ws| ws.visible()).collect()
    }

    pub fn ensure_selected(&mut self) {
        let visible = self.visible_workspaces();
        if let Some(current) = &self.current {
            if visible.iter().any(|ws| ws.path == current.root_path) {
                self.selected_workspace = Some(current.root_path.clone());
                return;
            }
        }
        if self.selected_workspace.as_deref().is_none_or(|selected| {
            !visible.iter().any(|ws| ws.path == selected || ws.root_path == selected)
        }) {
            self.selected_workspace = visible
                .first()
                .map(|ws| ws.effective_root().to_string())
                .or_else(|| self.current.as_ref().map(|ws| ws.root_path.clone()));
        }
    }

    pub fn workspace_root_for_selected(&self) -> Option<String> {
        self.selected_workspace
            .clone()
            .or_else(|| self.current.as_ref().map(|c| c.root_path.clone()))
    }

    pub fn dir_expanded(&self, workspace_path: &str, relative_path: &str) -> bool {
        self.expanded.contains(&dir_key(workspace_path, relative_path))
    }

    pub fn toggle_dir_expanded(&mut self, workspace_path: &str, relative_path: &str) -> bool {
        let key = dir_key(workspace_path, relative_path);
        if self.expanded.contains(&key) {
            self.expanded.remove(&key);
            false
        } else {
            self.expanded.insert(key);
            true
        }
    }

    pub fn has_children(&self, workspace_path: &str, relative_path: &str) -> bool {
        self.children.contains_key(&dir_key(workspace_path, relative_path))
    }

    pub fn children_for(
        &self,
        workspace_path: &str,
        relative_path: &str,
    ) -> Option<&Vec<TreeNode>> {
        self.children.get(&dir_key(workspace_path, relative_path))
    }

    pub fn root_children(&self, workspace_path: &str) -> Option<&Vec<TreeNode>> {
        self.trees.get(workspace_path)
    }

    pub fn total_changes(&self) -> usize {
        self.git.values().map(GitView::total_changes).sum()
    }

    pub fn start_dialog(&mut self, dialog: WorkspaceDialog, initial: &str) {
        self.dialog = dialog;
        self.dialog_input = TextEdit::new(initial);
    }

    pub fn close_dialog(&mut self) {
        self.dialog = WorkspaceDialog::None;
        self.dialog_input = TextEdit::new("");
    }
}

pub fn parse_recent_workspaces(body: &str) -> Result<Vec<RecentWorkspace>, String> {
    let data = ipc_data(body, "workspace sidebar")?;
    let items = data.as_array().ok_or_else(|| "workspace sidebar: expected array".to_string())?;
    Ok(items
        .iter()
        .map(|item| RecentWorkspace {
            id: item.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            path: item.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            root_path: item.get("rootPath").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            name: item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            last_opened_at: item.get("lastOpenedAt").and_then(|v| v.as_i64()).unwrap_or(0),
            is_pinned: item.get("isPinned").and_then(|v| v.as_bool()).unwrap_or(false),
            pinned_order: item.get("pinnedOrder").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            unpinned_order: item.get("unpinnedOrder").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            removed_from_sidebar: item
                .get("removedFromSidebar")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            available: item.get("available").and_then(|v| v.as_bool()).unwrap_or(true),
        })
        .collect())
}

fn parse_tree_node(value: &serde_json::Value) -> TreeNode {
    TreeNode {
        path: value.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        name: value.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        kind: value.get("kind").and_then(|v| v.as_str()).unwrap_or("file").to_string(),
        children: value
            .get("children")
            .and_then(|v| v.as_array())
            .map(|items| items.iter().map(parse_tree_node).collect())
            .unwrap_or_default(),
    }
}

pub fn parse_tree_children(body: &str) -> Result<Vec<TreeNode>, String> {
    let data = ipc_data(body, "workspace tree children")?;
    let children = data
        .get("children")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "workspace tree children: missing children".to_string())?;
    Ok(children.iter().map(parse_tree_node).collect())
}

pub fn parse_search_content(body: &str) -> Result<(Vec<SearchHit>, bool), String> {
    let data = ipc_data(body, "workspace search")?;
    let hits = data
        .get("hits")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .map(|item| SearchHit {
                    path: item.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    line: item.get("line").and_then(|v| v.as_u64()).unwrap_or(0),
                    preview: item.get("preview").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let has_more = data.get("hasMore").and_then(|v| v.as_bool()).unwrap_or(false);
    Ok((hits, has_more))
}

pub fn parse_search_file_names(body: &str) -> Result<(Vec<FileNameHit>, bool), String> {
    let data = ipc_data(body, "workspace file name search")?;
    let hits = data
        .get("hits")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .map(|item| FileNameHit {
                    path: item.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    name: item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let has_more = data.get("hasMore").and_then(|v| v.as_bool()).unwrap_or(false);
    Ok((hits, has_more))
}

pub fn parse_outline(body: &str) -> Result<Vec<OutlineItem>, String> {
    let data = ipc_data(body, "workspace outline")?;
    let items = data.as_array().ok_or_else(|| "workspace outline: expected array".to_string())?;
    Ok(items
        .iter()
        .map(|item| OutlineItem {
            id: item.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            label: item.get("label").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            kind: item.get("kind").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            line: item.get("line").and_then(|v| v.as_u64()).unwrap_or(1),
            end_line: item.get("endLine").and_then(|v| v.as_u64()),
            depth: item.get("depth").and_then(|v| v.as_u64()),
        })
        .collect())
}

pub fn parse_file_document(body: &str) -> Result<FileDocument, String> {
    let data = ipc_data(body, "workspace file")?;
    Ok(FileDocument {
        path: data.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        content: data.get("content").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        last_modified_at: data.get("lastModifiedAt").and_then(|v| v.as_i64()).unwrap_or(0),
    })
}

pub fn parse_change_preview(body: &str) -> Result<ChangePreview, String> {
    let data = ipc_data(body, "workspace change preview")?;
    Ok(ChangePreview {
        path: data.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        change_kind: data.get("changeKind").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        status: data.get("status").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        base_exists: data.get("baseExists").and_then(|v| v.as_bool()).unwrap_or(false),
        current_exists: data.get("currentExists").and_then(|v| v.as_bool()).unwrap_or(false),
        base_content: data.get("baseContent").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        current_content: data
            .get("currentContent")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_recent_workspaces_reads_visibility_and_order() {
        let body = r#"{"ok":true,"data":[
            {"id":"w1","path":"C:/repo","rootPath":"C:/repo","name":"repo","lastOpenedAt":10,"isPinned":true,"pinnedOrder":0,"unpinnedOrder":0,"removedFromSidebar":false,"available":true},
            {"id":"w2","path":"C:/gone","rootPath":"C:/gone","name":"gone","lastOpenedAt":5,"isPinned":false,"pinnedOrder":0,"unpinnedOrder":1,"removedFromSidebar":true,"available":false}
        ]}"#;
        let recent = parse_recent_workspaces(body).unwrap();
        assert_eq!(recent.len(), 2);
        assert!(recent[0].visible());
        assert!(recent[0].is_pinned);
        assert!(!recent[1].visible());
        assert_eq!(recent[0].effective_root(), "C:/repo");
    }

    #[test]
    fn parse_tree_children_keeps_nested_children() {
        let body = r#"{"ok":true,"data":{"children":[
            {"path":"src","name":"src","kind":"dir","children":[
                {"path":"src/main.rs","name":"main.rs","kind":"file","children":[]}
            ]},
            {"path":"README.md","name":"README.md","kind":"file","children":[]}
        ]}}"#;
        let nodes = parse_tree_children(body).unwrap();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].children.len(), 1);
        assert_eq!(nodes[0].children[0].path, "src/main.rs");
    }

    #[test]
    fn parse_search_outline_and_file_document() {
        let (hits, more) = parse_search_content(
            r#"{"ok":true,"data":{"hits":[{"path":"a.rs","line":3,"preview":"let x = 1;"}],"hasMore":true}}"#,
        )
        .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, 3);
        assert!(more);
        let (file_hits, more) = parse_search_file_names(
            r#"{"ok":true,"data":{"hits":[{"path":"src/main.rs","name":"main.rs"}],"hasMore":false}}"#,
        )
        .unwrap();
        assert_eq!(file_hits[0].name, "main.rs");
        assert!(!more);
        let outline = parse_outline(
            r#"{"ok":true,"data":[{"id":"1","label":"fn main","kind":"function","line":12,"endLine":20,"depth":0}]}"#,
        )
        .unwrap();
        assert_eq!(outline[0].label, "fn main");
        assert_eq!(outline[0].end_line, Some(20));
        let doc = parse_file_document(
            r#"{"ok":true,"data":{"path":"src/main.rs","content":"fn main() {}","lastModifiedAt":99}}"#,
        )
        .unwrap();
        assert_eq!(doc.content, "fn main() {}");
        assert_eq!(doc.last_modified_at, 99);
        let preview = parse_change_preview(
            r#"{"ok":true,"data":{"path":"a.rs","changeKind":"modified","status":"modified","baseExists":true,"currentExists":true,"baseContent":"old","currentContent":"new"}}"#,
        )
        .unwrap();
        assert_eq!(preview.change_kind, "modified");
        assert_eq!(preview.base_content, "old");
        assert_eq!(preview.current_content, "new");
    }

    #[test]
    fn workspace_state_toggles_dirs_and_selects_visible_workspace() {
        let mut state = WorkspaceState {
            recent: vec![RecentWorkspace {
                id: "w1".into(),
                path: "C:/repo".into(),
                root_path: "C:/repo".into(),
                name: "repo".into(),
                available: true,
                ..Default::default()
            }],
            ..Default::default()
        };
        state.ensure_selected();
        assert_eq!(state.selected_workspace.as_deref(), Some("C:/repo"));
        assert!(state.toggle_dir_expanded("C:/repo", "src"));
        assert!(state.dir_expanded("C:/repo", "src"));
        assert!(!state.toggle_dir_expanded("C:/repo", "src"));
        state.start_dialog(WorkspaceDialog::CreateFile { workspace_path: "C:/repo".into() }, "");
        assert!(state.dialog.needs_input());
        assert_eq!(state.dialog.title_key(), "fileNewFile");
        state.close_dialog();
        assert!(!state.dialog.is_open());
    }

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
