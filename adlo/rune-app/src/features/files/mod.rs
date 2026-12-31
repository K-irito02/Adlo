//! Workspace/file-panel state for R2b: lazy tree, read-only file preview,
//! search/outline results and explicit file-operation forms. Full editing is
//! deliberately not implemented here; it belongs to R2c.

pub mod view;

use std::collections::{BTreeMap, BTreeSet};

use adlo_protocol::{
    WorkspaceFileDocument, WorkspaceFileNameSearchResponse, WorkspaceMeta, WorkspaceOutlineItem,
    WorkspaceSearchResponse, WorkspaceTreeNode, WorkspaceTreeResponse,
};
use rune::TextEdit;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilesSearchMode {
    #[default]
    FileNames,
    Content,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilesNavigatorMode {
    #[default]
    Tree,
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileOpKind {
    NewFile,
    NewFolder,
    Rename,
    Duplicate,
    Move,
    Delete,
}

impl FileOpKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::NewFile => "new-file",
            Self::NewFolder => "new-folder",
            Self::Rename => "rename",
            Self::Duplicate => "duplicate",
            Self::Move => "move",
            Self::Delete => "delete",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::NewFile => "workspace.newFile",
            Self::NewFolder => "workspace.newFolder",
            Self::Rename => "workspace.rename",
            Self::Duplicate => "workspace.duplicate",
            Self::Move => "workspace.move",
            Self::Delete => "workspace.delete",
        }
    }

    pub fn needs_selection(self) -> bool {
        !matches!(self, Self::NewFile | Self::NewFolder)
    }
}

/// Effects own the actual filesystem work; the reducer only describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkspaceMutation {
    CreateFile {
        relative_path: String,
    },
    CreateFolder {
        relative_path: String,
    },
    Rename {
        relative_path: String,
        new_name: String,
    },
    Delete {
        relative_path: String,
    },
    Duplicate {
        relative_path: String,
        new_path: String,
        target_workspace_path: Option<String>,
    },
    Move {
        relative_path: String,
        new_path: String,
        target_workspace_path: Option<String>,
    },
}

pub struct FileOpForm {
    pub kind: FileOpKind,
    pub input: TextEdit,
    pub error: Option<String>,
    pub target_workspace_id: Option<String>,
}

/// Editable buffer for the selected workspace text file. The original disk
/// content and last-modified time are retained so saving can detect stale
/// writes while a failed save keeps the user's draft intact.
pub struct FileEditor {
    pub path: String,
    pub original: String,
    pub text: TextEdit,
    pub last_modified_at: i64,
    pub dirty: bool,
    pub saving: bool,
    pub error: Option<String>,
    pub conflict: bool,
    pub external_change: bool,
    pub word_wrap: bool,
    pub show_line_numbers: bool,
    pub find_open: bool,
    pub find_query: TextEdit,
    pub font_size: f32,
}

impl FileEditor {
    pub fn from_document(document: &WorkspaceFileDocument) -> Self {
        Self {
            path: document.path.clone(),
            original: document.content.clone(),
            text: TextEdit::new(document.content.clone()),
            last_modified_at: document.last_modified_at,
            dirty: false,
            saving: false,
            error: None,
            conflict: false,
            external_change: false,
            word_wrap: false,
            show_line_numbers: true,
            find_open: false,
            find_query: TextEdit::default(),
            font_size: 12.0,
        }
    }

    pub fn refresh_dirty(&mut self) {
        self.dirty = self.text.text != self.original;
    }
}

#[derive(Default)]
pub struct FilesUiState {
    pub current: Option<WorkspaceMeta>,
    pub workspaces: Vec<WorkspaceMeta>,
    pub root_children: Vec<WorkspaceTreeNode>,
    pub expanded_children: BTreeMap<String, Vec<WorkspaceTreeNode>>,
    pub expanded: BTreeSet<String>,
    pub selected: Option<String>,
    pub loading: bool,
    pub loaded: bool,
    pub opening: bool,
    pub error: Option<String>,
    pub tree_loading: bool,
    pub tree_error: Option<String>,
    pub search: TextEdit,
    pub search_exclude: TextEdit,
    pub search_generation: u64,
    pub search_mode: FilesSearchMode,
    pub search_match_case: bool,
    pub search_whole_word: bool,
    pub search_use_regex: bool,
    pub search_loading: bool,
    pub search_error: Option<String>,
    pub name_hits: Option<WorkspaceFileNameSearchResponse>,
    pub content_hits: Option<WorkspaceSearchResponse>,
    pub outline_loading: bool,
    pub outline_error: Option<String>,
    pub outline: Option<(String, Vec<WorkspaceOutlineItem>)>,
    pub document_loading: bool,
    pub document_error: Option<String>,
    pub document: Option<WorkspaceFileDocument>,
    pub editor: Option<FileEditor>,
    /// Set when switching files required saving the dirty buffer first.
    pub pending_open: Option<String>,
    pub op: Option<FileOpForm>,
    pub op_busy: bool,
    pub action_error: Option<String>,
    pub navigator_collapsed: bool,
    pub navigator_mode: FilesNavigatorMode,
    pub preview_mode: bool,
    pub file_history: Vec<String>,
    pub history_index: Option<usize>,
    pub pending_history_record: bool,
    pub pending_history_index: Option<usize>,
    pub media_loading: bool,
    pub media_error: Option<String>,
    pub media_preview: Option<(String, rune::Pixels)>,
    /// Workspace awaiting confirmation in the remove-workspace dialog.
    pub workspace_remove_confirm: Option<String>,
    /// Workspace removal waiting for an in-flight editor save to settle.
    pub workspace_remove_pending: Option<String>,
}

fn find_node<'a>(nodes: &'a [WorkspaceTreeNode], path: &str) -> Option<&'a WorkspaceTreeNode> {
    for node in nodes {
        if node.path == path {
            return Some(node);
        }
        if let Some(found) = find_node(&node.children, path) {
            return Some(found);
        }
    }
    None
}

fn parent_dir(path: &str) -> &str {
    match path.rfind('/') {
        Some(index) => &path[..index],
        None => "",
    }
}

fn join_relative(base: &str, name: &str) -> String {
    if base.is_empty() {
        name.to_string()
    } else {
        format!("{base}/{name}")
    }
}

fn leaf_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn copy_relative(path: &str) -> String {
    let (directory, name) = match path.rfind('/') {
        Some(index) => (&path[..=index], &path[index + 1..]),
        None => ("", path),
    };
    match name.rfind('.') {
        Some(index) if index > 0 => format!("{directory}{}-copy{}", &name[..index], &name[index..]),
        _ => format!("{directory}{name}-copy"),
    }
}

impl FilesUiState {
    pub fn apply_tree_response(
        &mut self,
        relative_path: Option<String>,
        response: WorkspaceTreeResponse,
    ) {
        if let Some(path) = relative_path {
            self.expanded_children.insert(path, response.children);
        } else {
            self.root_children = response.children;
        }
        self.tree_loading = false;
        self.tree_error = None;
    }

    /// Toggle a directory row. Returns true when its children must be fetched.
    pub fn toggle_directory(&mut self, path: &str) -> bool {
        if self.expanded.remove(path) {
            false
        } else {
            self.expanded.insert(path.to_string());
            !self.expanded_children.contains_key(path)
        }
    }

    pub fn visible_rows(&self) -> Vec<(WorkspaceTreeNode, usize)> {
        fn push(
            state: &FilesUiState,
            children: &[WorkspaceTreeNode],
            depth: usize,
            out: &mut Vec<(WorkspaceTreeNode, usize)>,
        ) {
            for node in children {
                out.push((node.clone(), depth));
                if node.kind == "directory" && state.expanded.contains(&node.path) {
                    if let Some(kids) = state.expanded_children.get(&node.path) {
                        push(state, kids, depth + 1, out);
                    }
                }
            }
        }
        let mut out = Vec::new();
        push(self, &self.root_children, 0, &mut out);
        out
    }

    pub fn current_path(&self) -> Option<&str> {
        self.current
            .as_ref()
            .map(|workspace| workspace.root_path.as_str())
    }

    pub fn selected_node(&self) -> Option<&WorkspaceTreeNode> {
        let path = self.selected.as_deref()?;
        if let Some(node) = find_node(&self.root_children, path) {
            return Some(node);
        }
        self.expanded_children
            .values()
            .find_map(|children| find_node(children, path))
    }

    /// Reset per-workspace content when the active workspace changes.
    pub fn reset_workspace_content(&mut self) {
        self.root_children.clear();
        self.expanded_children.clear();
        self.expanded.clear();
        self.selected = None;
        self.search_generation = self.search_generation.wrapping_add(1);
        self.reset_results();
        self.op = None;
        self.op_busy = false;
        self.action_error = None;
        self.tree_error = None;
        self.navigator_collapsed = false;
        self.navigator_mode = FilesNavigatorMode::Tree;
        self.preview_mode = false;
        self.file_history.clear();
        self.history_index = None;
    }

    pub fn reset_results(&mut self) {
        self.search_loading = false;
        self.search_error = None;
        self.name_hits = None;
        self.content_hits = None;
        self.outline_loading = false;
        self.outline_error = None;
        self.outline = None;
        self.document_loading = false;
        self.document_error = None;
        self.document = None;
        self.editor = None;
        self.pending_open = None;
        self.pending_history_record = false;
        self.pending_history_index = None;
        self.media_loading = false;
        self.media_error = None;
        self.media_preview = None;
        self.workspace_remove_confirm = None;
        self.workspace_remove_pending = None;
    }

    /// Open an operation form with a useful relative-path or name default.
    pub fn open_op(&mut self, kind: FileOpKind) -> Result<(), &'static str> {
        let selected = self.selected.clone();
        if kind.needs_selection() && selected.is_none() {
            return Err("workspace.selectFirst");
        }
        let is_directory = self
            .selected_node()
            .map(|node| node.kind == "directory")
            .unwrap_or(false);
        let initial = match kind {
            FileOpKind::NewFile => {
                let base = match &selected {
                    Some(path) if is_directory => path.as_str(),
                    Some(path) => parent_dir(path),
                    None => "",
                };
                join_relative(base, "untitled.txt")
            }
            FileOpKind::NewFolder => {
                let base = match &selected {
                    Some(path) if is_directory => path.as_str(),
                    Some(path) => parent_dir(path),
                    None => "",
                };
                join_relative(base, "new-folder")
            }
            FileOpKind::Rename => leaf_name(selected.as_deref().unwrap_or("")).to_string(),
            FileOpKind::Duplicate => copy_relative(selected.as_deref().unwrap_or("")),
            FileOpKind::Move => selected.clone().unwrap_or_default(),
            FileOpKind::Delete => String::new(),
        };
        self.op = Some(FileOpForm {
            kind,
            input: TextEdit::new(initial),
            error: None,
            target_workspace_id: self.current.as_ref().map(|workspace| workspace.id.clone()),
        });
        self.action_error = None;
        Ok(())
    }

    /// Build the concrete mutation from the open form. The reducer validates
    /// this before emitting an Effect and the transport reports real I/O errors.
    pub fn pending_mutation(&self) -> Result<WorkspaceMutation, &'static str> {
        let form = self.op.as_ref().ok_or("workspace.noPendingOperation")?;
        let input = form.input.text.trim();
        let selected = self.selected.as_deref().unwrap_or_default();
        if form.kind.needs_selection() && selected.is_empty() {
            return Err("workspace.selectFirst");
        }
        if form.kind != FileOpKind::Delete && input.is_empty() {
            return Err("workspace.pathRequired");
        }
        Ok(match form.kind {
            FileOpKind::NewFile => WorkspaceMutation::CreateFile {
                relative_path: input.to_string(),
            },
            FileOpKind::NewFolder => WorkspaceMutation::CreateFolder {
                relative_path: input.to_string(),
            },
            FileOpKind::Rename => WorkspaceMutation::Rename {
                relative_path: selected.to_string(),
                new_name: input.to_string(),
            },
            FileOpKind::Duplicate => WorkspaceMutation::Duplicate {
                relative_path: selected.to_string(),
                new_path: input.to_string(),
                target_workspace_path: self.target_workspace_path(),
            },
            FileOpKind::Move => WorkspaceMutation::Move {
                relative_path: selected.to_string(),
                new_path: input.to_string(),
                target_workspace_path: self.target_workspace_path(),
            },
            FileOpKind::Delete => WorkspaceMutation::Delete {
                relative_path: selected.to_string(),
            },
        })
    }

    pub fn target_workspace_path(&self) -> Option<String> {
        let form = self.op.as_ref()?;
        if !matches!(form.kind, FileOpKind::Duplicate | FileOpKind::Move) {
            return None;
        }
        let selected_id = form.target_workspace_id.as_deref()?;
        if self
            .current
            .as_ref()
            .is_some_and(|workspace| workspace.id == selected_id)
        {
            return None;
        }
        self.workspaces
            .iter()
            .find(|workspace| workspace.id == selected_id)
            .map(|workspace| workspace.path.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_operation_defaults_and_mutations_stay_relative() {
        let mut state = FilesUiState {
            selected: Some("src/main.rs".into()),
            root_children: vec![WorkspaceTreeNode {
                path: "src".into(),
                name: "src".into(),
                kind: "directory".into(),
                children: Vec::new(),
            }],
            ..FilesUiState::default()
        };
        state.open_op(FileOpKind::NewFile).unwrap();
        assert_eq!(state.op.as_ref().unwrap().input.text, "src/untitled.txt");
        assert_eq!(
            state.pending_mutation().unwrap(),
            WorkspaceMutation::CreateFile {
                relative_path: "src/untitled.txt".into()
            }
        );
        state.open_op(FileOpKind::Duplicate).unwrap();
        assert_eq!(state.op.as_ref().unwrap().input.text, "src/main-copy.rs");
        assert_eq!(
            state.pending_mutation().unwrap(),
            WorkspaceMutation::Duplicate {
                relative_path: "src/main.rs".into(),
                new_path: "src/main-copy.rs".into(),
                target_workspace_path: None,
            }
        );
        let workspace = |id: &str, path: &str| WorkspaceMeta {
            id: id.into(),
            path: path.into(),
            root_path: path.into(),
            name: id.into(),
            created_at: 1,
            updated_at: 1,
            last_opened_at: 1,
        };
        state.current = Some(workspace("workspace-a", "E:/workspaces/a"));
        state.workspaces = vec![
            workspace("workspace-a", "E:/workspaces/a"),
            workspace("workspace-b", "E:/workspaces/b"),
        ];
        state.open_op(FileOpKind::Duplicate).unwrap();
        state.op.as_mut().unwrap().target_workspace_id = Some("workspace-b".into());
        assert_eq!(
            state.pending_mutation().unwrap(),
            WorkspaceMutation::Duplicate {
                relative_path: "src/main.rs".into(),
                new_path: "src/main-copy.rs".into(),
                target_workspace_path: Some("E:/workspaces/b".into()),
            }
        );
        state.open_op(FileOpKind::Rename).unwrap();
        assert_eq!(state.op.as_ref().unwrap().input.text, "main.rs");
        assert_eq!(
            state.pending_mutation().unwrap(),
            WorkspaceMutation::Rename {
                relative_path: "src/main.rs".into(),
                new_name: "main.rs".into()
            }
        );
        state.open_op(FileOpKind::Delete).unwrap();
        assert_eq!(
            state.pending_mutation().unwrap(),
            WorkspaceMutation::Delete {
                relative_path: "src/main.rs".into()
            }
        );

        let mut empty = FilesUiState::default();
        assert!(empty.open_op(FileOpKind::Rename).is_err());
        empty.open_op(FileOpKind::NewFolder).unwrap();
        assert_eq!(empty.op.as_ref().unwrap().input.text, "new-folder");
    }
}
