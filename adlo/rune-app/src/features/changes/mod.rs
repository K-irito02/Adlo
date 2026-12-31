//! R3 Changes panel state: real Git snapshot, tree/list navigation, filters,
//! selection and local repository initialization. The feature owns only
//! presentation state; the workspace current/selection stays in `features::files`.

pub mod view;

use std::collections::{BTreeMap, BTreeSet};

use adlo_protocol::{GitSnapshot, WorkspaceChangePreview};
use rune::TextEdit;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChangesMode {
    #[default]
    Tree,
    List,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffLayout {
    #[default]
    Inline,
    SideBySide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineKind {
    Equal,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitAction {
    StageFile { relative_path: String },
    UnstageFile { relative_path: String },
    DiscardFile { relative_path: String },
    StageAll,
    UnstageAll,
    DiscardAll,
    Commit { message: String, stage_all: bool },
}

impl GitAction {
    pub fn success_key(&self) -> &'static str {
        match self {
            Self::StageFile { .. } | Self::StageAll => "changes.stageDone",
            Self::UnstageFile { .. } | Self::UnstageAll => "changes.unstageDone",
            Self::DiscardFile { .. } | Self::DiscardAll => "changes.discardDone",
            Self::Commit { .. } => "changes.commitDone",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SideBySideRow {
    pub left: Option<(usize, String)>,
    pub right: Option<(usize, String)>,
}

/// Status priority matches the legacy changes tree: conflicts win over
/// unstaged edits, which win over staged-only and untracked entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChangeState {
    Conflicted,
    Modified,
    Staged,
    Untracked,
}

impl ChangeState {
    pub fn key(self) -> &'static str {
        match self {
            Self::Conflicted => "conflicted",
            Self::Modified => "modified",
            Self::Staged => "staged",
            Self::Untracked => "untracked",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Conflicted => "changes.conflicts",
            Self::Modified => "changes.modified",
            Self::Staged => "changes.staged",
            Self::Untracked => "changes.untracked",
        }
    }

    pub fn badge(self) -> (&'static str, &'static str) {
        match self {
            Self::Conflicted => ("C", "danger"),
            Self::Modified => ("M", "warning"),
            Self::Staged => ("S", "warning"),
            Self::Untracked => ("U", "neutral"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeEntry {
    pub path: String,
    pub states: Vec<ChangeState>,
}

impl ChangeEntry {
    /// Visible badge order differs from the state priority: untracked wins
    /// over staged and modified in the legacy `getPrimaryBadge` helper.
    pub fn badge(&self) -> Option<(&'static str, &'static str)> {
        if self.states.contains(&ChangeState::Conflicted) {
            Some(ChangeState::Conflicted.badge())
        } else if self.states.contains(&ChangeState::Untracked) {
            Some(ChangeState::Untracked.badge())
        } else if self.states.contains(&ChangeState::Staged) {
            Some(ChangeState::Staged.badge())
        } else if self.states.contains(&ChangeState::Modified) {
            Some(ChangeState::Modified.badge())
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeNode {
    pub path: String,
    pub name: String,
    pub is_directory: bool,
    pub children: Vec<ChangeNode>,
    pub file_count: usize,
    pub states: Vec<ChangeState>,
}

impl ChangeNode {
    pub fn badge(&self) -> Option<(&'static str, &'static str)> {
        if self.states.contains(&ChangeState::Conflicted) {
            Some(ChangeState::Conflicted.badge())
        } else if self.states.contains(&ChangeState::Untracked) {
            Some(ChangeState::Untracked.badge())
        } else if self.states.contains(&ChangeState::Staged) {
            Some(ChangeState::Staged.badge())
        } else if self.states.contains(&ChangeState::Modified) {
            Some(ChangeState::Modified.badge())
        } else {
            None
        }
    }
}

/// Snapshot counters displayed in the navigator header and summary row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeCounts {
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub conflicts: usize,
    pub total: usize,
}

pub struct ChangesUiState {
    pub snapshot: Option<GitSnapshot>,
    pub loading: bool,
    pub refreshing: bool,
    pub error: Option<String>,
    pub mode: ChangesMode,
    pub filters: BTreeSet<ChangeState>,
    pub expanded: BTreeSet<String>,
    pub selected: Option<String>,
    pub navigator_collapsed: bool,
    pub init_busy: bool,
    pub init_error: Option<String>,
    pub preview: Option<WorkspaceChangePreview>,
    pub preview_loading: bool,
    pub preview_error: Option<String>,
    pub preview_mode: bool,
    pub diff_layout: DiffLayout,
    pub line_numbers: bool,
    pub word_wrap: bool,
    pub font_size: f32,
    /// Incremented on every status/init request and workspace reset. Responses
    /// from an older generation are ignored.
    pub generation: u64,
    /// Separate token for change-preview responses so a status refresh cannot
    /// invalidate an unrelated in-flight file preview (and vice versa).
    pub preview_generation: u64,
    pub git_busy: bool,
    pub action_error: Option<String>,
    pub discard_file_confirm: Option<String>,
    pub discard_all_confirm: bool,
    pub commit_open: bool,
    pub commit_message: TextEdit,
    pub commit_stage_all: bool,
    pub commit_error: Option<String>,
}

impl Default for ChangesUiState {
    fn default() -> Self {
        Self {
            snapshot: None,
            loading: false,
            refreshing: false,
            error: None,
            mode: ChangesMode::Tree,
            filters: BTreeSet::new(),
            expanded: BTreeSet::new(),
            selected: None,
            navigator_collapsed: false,
            init_busy: false,
            init_error: None,
            preview: None,
            preview_loading: false,
            preview_error: None,
            preview_mode: false,
            diff_layout: DiffLayout::Inline,
            line_numbers: true,
            word_wrap: true,
            font_size: 12.0,
            generation: 0,
            preview_generation: 0,
            git_busy: false,
            action_error: None,
            discard_file_confirm: None,
            discard_all_confirm: false,
            commit_open: false,
            commit_message: TextEdit::default(),
            commit_stage_all: false,
            commit_error: None,
        }
    }
}

impl ChangesUiState {
    pub fn reset_for_workspace(&mut self) {
        self.snapshot = None;
        self.loading = false;
        self.refreshing = false;
        self.error = None;
        self.mode = ChangesMode::Tree;
        self.filters.clear();
        self.expanded.clear();
        self.selected = None;
        self.navigator_collapsed = false;
        self.init_busy = false;
        self.init_error = None;
        self.preview = None;
        self.preview_loading = false;
        self.preview_error = None;
        self.preview_mode = false;
        self.generation = self.generation.wrapping_add(1);
        self.preview_generation = self.preview_generation.wrapping_add(1);
        self.git_busy = false;
        self.action_error = None;
        self.discard_file_confirm = None;
        self.discard_all_confirm = false;
        self.commit_open = false;
        self.commit_message = TextEdit::default();
        self.commit_stage_all = false;
        self.commit_error = None;
    }

    pub fn begin_status_request(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        if self.snapshot.is_some() {
            self.refreshing = true;
        } else {
            self.loading = true;
        }
        self.error = None;
        self.generation
    }

    /// Start a Git mutation and invalidate any in-flight status response. The
    /// returned token must match the generation when the mutation finishes.
    pub fn begin_git_operation(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.git_busy = true;
        self.action_error = None;
        self.generation
    }

    pub fn operation_dialog_open(&self) -> bool {
        self.discard_file_confirm.is_some() || self.discard_all_confirm || self.commit_open
    }

    pub fn begin_init_request(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.init_busy = true;
        self.init_error = None;
        self.generation
    }

    pub fn apply_status(&mut self, snapshot: GitSnapshot, generation: u64) -> bool {
        if generation != self.generation {
            return false;
        }
        self.loading = false;
        self.refreshing = false;
        self.error = None;
        self.init_busy = false;
        self.init_error = None;
        if snapshot.is_repo {
            let entries = entries_from_snapshot(&snapshot);
            if self
                .selected
                .as_deref()
                .is_some_and(|selected| !entries.iter().any(|entry| entry.path == selected))
            {
                self.clear_preview();
            }
            let directories: BTreeSet<String> = tree_from_entries(&entries)
                .into_iter()
                .flat_map(|node| collect_directories(&node))
                .collect();
            self.expanded.retain(|path| directories.contains(path));
        } else {
            self.selected = None;
            self.expanded.clear();
            self.preview = None;
            self.preview_loading = false;
            self.preview_error = None;
            self.preview_mode = false;
            self.preview_generation = self.preview_generation.wrapping_add(1);
        }
        self.snapshot = Some(snapshot);
        true
    }

    pub fn apply_status_error(&mut self, message: String, generation: u64) {
        if generation != self.generation {
            return;
        }
        self.loading = false;
        self.refreshing = false;
        self.error = Some(message);
    }

    pub fn apply_init_result(&mut self, snapshot: GitSnapshot, generation: u64) -> bool {
        self.apply_status(snapshot, generation)
    }

    pub fn apply_init_error(&mut self, message: String, generation: u64) {
        if generation != self.generation {
            return;
        }
        self.init_busy = false;
        self.init_error = Some(message);
        self.loading = false;
        self.refreshing = false;
    }

    pub fn select_file(&mut self, path: String) {
        self.selected = Some(path);
        self.preview = None;
        self.preview_error = None;
        self.preview_loading = false;
        self.preview_mode = false;
        self.preview_generation = self.preview_generation.wrapping_add(1);
    }

    pub fn clear_preview(&mut self) {
        self.selected = None;
        self.preview = None;
        self.preview_loading = false;
        self.preview_error = None;
        self.preview_mode = false;
        self.preview_generation = self.preview_generation.wrapping_add(1);
    }

    /// Start a preview request. When `keep_existing` is true (status refresh
    /// for the same selected file) the old content stays visible until the
    /// newer response arrives.
    pub fn begin_preview_request(&mut self, keep_existing: bool) -> u64 {
        self.preview_generation = self.preview_generation.wrapping_add(1);
        if !keep_existing {
            self.preview = None;
            self.preview_mode = false;
        }
        self.preview_error = None;
        self.preview_loading = true;
        self.preview_generation
    }

    pub fn apply_preview(&mut self, preview: WorkspaceChangePreview, generation: u64) -> bool {
        if generation != self.preview_generation {
            return false;
        }
        self.preview_loading = false;
        self.preview_error = None;
        self.selected = Some(preview.path.clone());
        self.preview = Some(preview);
        true
    }

    pub fn apply_preview_error(&mut self, message: String, generation: u64) {
        if generation != self.preview_generation {
            return;
        }
        self.preview_loading = false;
        self.preview = None;
        self.preview_error = Some(message);
    }

    pub fn counts(&self) -> ChangeCounts {
        let Some(snapshot) = &self.snapshot else {
            return ChangeCounts::default();
        };
        if !snapshot.is_repo {
            return ChangeCounts::default();
        }
        let staged = snapshot.staged.len();
        let unstaged = snapshot.unstaged.len();
        let untracked = snapshot.untracked.len();
        let conflicts = snapshot.conflicts.len();
        ChangeCounts {
            staged,
            unstaged,
            untracked,
            conflicts,
            total: staged + unstaged + untracked + conflicts,
        }
    }

    pub fn entries(&self) -> Vec<ChangeEntry> {
        self.snapshot
            .as_ref()
            .filter(|snapshot| snapshot.is_repo)
            .map(entries_from_snapshot)
            .unwrap_or_default()
    }

    pub fn visible_entries(&self) -> Vec<ChangeEntry> {
        let entries = self.entries();
        let active: BTreeSet<ChangeState> = self
            .filters
            .iter()
            .copied()
            .filter(|state| *state != ChangeState::Conflicted)
            .collect();
        if active.is_empty()
            || active.contains(&ChangeState::Staged)
                && active.contains(&ChangeState::Modified)
                && active.contains(&ChangeState::Untracked)
        {
            return entries;
        }
        entries
            .into_iter()
            .filter(|entry| entry.states.iter().any(|state| active.contains(state)))
            .collect()
    }

    pub fn visible_nodes(&self) -> Vec<ChangeNode> {
        let entries = self.visible_entries();
        match self.mode {
            ChangesMode::Tree => tree_from_entries(&entries),
            ChangesMode::List => flat_nodes_from_entries(&entries),
        }
    }

    pub fn visible_rows(&self) -> Vec<(ChangeNode, usize)> {
        let nodes = self.visible_nodes();
        let mut rows = Vec::new();
        collect_rows(&nodes, 0, &self.expanded, &mut rows);
        rows
    }

    pub fn directory_paths(&self) -> BTreeSet<String> {
        self.visible_nodes()
            .iter()
            .flat_map(collect_directories)
            .collect()
    }

    pub fn toggle_filter(&mut self, state: ChangeState) {
        if state == ChangeState::Conflicted {
            return;
        }
        if !self.filters.remove(&state) {
            self.filters.insert(state);
        }
    }

    pub fn toggle_node(&mut self, path: &str, is_directory: bool) {
        if !is_directory {
            return;
        }
        if !self.expanded.remove(path) {
            self.expanded.insert(path.to_string());
        }
    }
}

pub fn entries_from_snapshot(snapshot: &GitSnapshot) -> Vec<ChangeEntry> {
    let mut map: BTreeMap<String, BTreeSet<ChangeState>> = BTreeMap::new();
    for path in &snapshot.conflicts {
        map.entry(path.clone())
            .or_default()
            .insert(ChangeState::Conflicted);
    }
    for path in &snapshot.unstaged {
        map.entry(path.clone())
            .or_default()
            .insert(ChangeState::Modified);
    }
    for path in &snapshot.staged {
        map.entry(path.clone())
            .or_default()
            .insert(ChangeState::Staged);
    }
    for path in &snapshot.untracked {
        map.entry(path.clone())
            .or_default()
            .insert(ChangeState::Untracked);
    }
    let mut entries: Vec<ChangeEntry> = map
        .into_iter()
        .map(|(path, states)| ChangeEntry {
            path,
            states: states.into_iter().collect(),
        })
        .collect();
    entries.sort_by(|left, right| {
        left.path
            .to_lowercase()
            .cmp(&right.path.to_lowercase())
            .then_with(|| left.path.cmp(&right.path))
    });
    entries
}

fn tree_from_entries(entries: &[ChangeEntry]) -> Vec<ChangeNode> {
    #[derive(Default)]
    struct Builder {
        path: String,
        name: String,
        is_directory: bool,
        children: Vec<Builder>,
        file_count: usize,
        states: BTreeSet<ChangeState>,
    }

    fn insert(nodes: &mut Vec<Builder>, entry: &ChangeEntry, segments: &[&str]) {
        let Some(segment) = segments.first() else {
            return;
        };
        let is_directory = segments.len() > 1;
        let full_path = if segments.len() == 1 {
            entry.path.clone()
        } else {
            let count = entry.path.split('/').count() - segments.len();
            entry
                .path
                .split('/')
                .take(count + 1)
                .collect::<Vec<_>>()
                .join("/")
        };
        let position = nodes
            .iter()
            .position(|node| node.path == full_path)
            .unwrap_or_else(|| {
                nodes.push(Builder {
                    path: full_path.clone(),
                    name: (*segment).to_string(),
                    is_directory,
                    ..Builder::default()
                });
                nodes.len() - 1
            });
        let node = &mut nodes[position];
        node.file_count += 1;
        node.states.extend(entry.states.iter().copied());
        if is_directory {
            insert(&mut node.children, entry, &segments[1..]);
        }
    }

    fn finish(mut nodes: Vec<Builder>) -> Vec<ChangeNode> {
        nodes.sort_by(|left, right| {
            right
                .is_directory
                .cmp(&left.is_directory)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
                .then_with(|| left.name.cmp(&right.name))
        });
        nodes
            .into_iter()
            .map(|node| ChangeNode {
                path: node.path,
                name: node.name,
                is_directory: node.is_directory,
                children: finish(node.children),
                file_count: node.file_count,
                states: node.states.into_iter().collect(),
            })
            .collect()
    }

    let mut roots: Vec<Builder> = Vec::new();
    for entry in entries {
        let segments: Vec<&str> = entry
            .path
            .split('/')
            .filter(|part| !part.is_empty())
            .collect();
        if !segments.is_empty() {
            insert(&mut roots, entry, &segments);
        }
    }
    finish(roots)
}

fn flat_nodes_from_entries(entries: &[ChangeEntry]) -> Vec<ChangeNode> {
    let mut nodes: Vec<ChangeNode> = entries
        .iter()
        .map(|entry| ChangeNode {
            path: entry.path.clone(),
            name: entry
                .path
                .rsplit('/')
                .next()
                .unwrap_or(entry.path.as_str())
                .to_string(),
            is_directory: false,
            children: Vec::new(),
            file_count: 1,
            states: entry.states.clone(),
        })
        .collect();
    nodes.sort_by(|left, right| {
        left.path
            .to_lowercase()
            .cmp(&right.path.to_lowercase())
            .then_with(|| left.path.cmp(&right.path))
    });
    nodes
}

fn collect_directories(node: &ChangeNode) -> Vec<String> {
    let mut directories = Vec::new();
    if node.is_directory {
        directories.push(node.path.clone());
    }
    for child in &node.children {
        directories.extend(collect_directories(child));
    }
    directories
}

fn collect_rows(
    nodes: &[ChangeNode],
    depth: usize,
    expanded: &BTreeSet<String>,
    rows: &mut Vec<(ChangeNode, usize)>,
) {
    for node in nodes {
        rows.push((node.clone(), depth));
        if node.is_directory && expanded.contains(&node.path) {
            collect_rows(&node.children, depth + 1, expanded, rows);
        }
    }
}

const MAX_DIFF_CELLS: usize = 1_000_000;

/// Minimal LCS line diff. Files whose line matrix would exceed the bounded
/// cell budget fall back to one removal block followed by one addition block,
/// which remains truthful but does not compute a minimal edit script.
fn lcs_table(old: &[&str], new: &[&str]) -> Vec<Vec<u32>> {
    let mut table = vec![vec![0u32; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            table[i][j] = if old[i] == new[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    table
}

pub fn compute_line_diff(base: &str, current: &str) -> Vec<DiffLine> {
    let old: Vec<&str> = base.lines().collect();
    let new: Vec<&str> = current.lines().collect();
    let mut lines = Vec::new();
    if old
        .len()
        .checked_mul(new.len())
        .is_none_or(|cells| cells > MAX_DIFF_CELLS)
    {
        lines.extend(old.iter().enumerate().map(|(index, text)| DiffLine {
            kind: DiffLineKind::Removed,
            old_line: Some(index + 1),
            new_line: None,
            text: (*text).to_string(),
        }));
        lines.extend(new.iter().enumerate().map(|(index, text)| DiffLine {
            kind: DiffLineKind::Added,
            old_line: None,
            new_line: Some(index + 1),
            text: (*text).to_string(),
        }));
        return lines;
    }
    let table = lcs_table(&old, &new);
    let (mut old_index, mut new_index) = (0usize, 0usize);
    while old_index < old.len() && new_index < new.len() {
        if old[old_index] == new[new_index] {
            lines.push(DiffLine {
                kind: DiffLineKind::Equal,
                old_line: Some(old_index + 1),
                new_line: Some(new_index + 1),
                text: old[old_index].to_string(),
            });
            old_index += 1;
            new_index += 1;
        } else if table[old_index + 1][new_index] >= table[old_index][new_index + 1] {
            lines.push(DiffLine {
                kind: DiffLineKind::Removed,
                old_line: Some(old_index + 1),
                new_line: None,
                text: old[old_index].to_string(),
            });
            old_index += 1;
        } else {
            lines.push(DiffLine {
                kind: DiffLineKind::Added,
                old_line: None,
                new_line: Some(new_index + 1),
                text: new[new_index].to_string(),
            });
            new_index += 1;
        }
    }
    while old_index < old.len() {
        lines.push(DiffLine {
            kind: DiffLineKind::Removed,
            old_line: Some(old_index + 1),
            new_line: None,
            text: old[old_index].to_string(),
        });
        old_index += 1;
    }
    while new_index < new.len() {
        lines.push(DiffLine {
            kind: DiffLineKind::Added,
            old_line: None,
            new_line: Some(new_index + 1),
            text: new[new_index].to_string(),
        });
        new_index += 1;
    }
    lines
}

/// Pair removed/added blocks for the side-by-side renderer. Unpaired lines
/// keep an explicit empty cell on the opposite side.
pub fn build_side_by_side_rows(lines: &[DiffLine]) -> Vec<SideBySideRow> {
    let mut rows = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        match lines[index].kind {
            DiffLineKind::Equal => {
                let line = &lines[index];
                rows.push(SideBySideRow {
                    left: line.old_line.map(|number| (number, line.text.clone())),
                    right: line.new_line.map(|number| (number, line.text.clone())),
                });
                index += 1;
            }
            DiffLineKind::Removed => {
                let mut removed = Vec::new();
                while index < lines.len() && lines[index].kind == DiffLineKind::Removed {
                    removed.push(&lines[index]);
                    index += 1;
                }
                let mut added = Vec::new();
                while index < lines.len() && lines[index].kind == DiffLineKind::Added {
                    added.push(&lines[index]);
                    index += 1;
                }
                let count = removed.len().max(added.len());
                for pair in 0..count {
                    rows.push(SideBySideRow {
                        left: removed
                            .get(pair)
                            .map(|line| (line.old_line.unwrap_or_default(), line.text.clone())),
                        right: added
                            .get(pair)
                            .map(|line| (line.new_line.unwrap_or_default(), line.text.clone())),
                    });
                }
            }
            DiffLineKind::Added => {
                let mut added = Vec::new();
                while index < lines.len() && lines[index].kind == DiffLineKind::Added {
                    added.push(&lines[index]);
                    index += 1;
                }
                for line in added {
                    rows.push(SideBySideRow {
                        left: None,
                        right: line.new_line.map(|number| (number, line.text.clone())),
                    });
                }
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> GitSnapshot {
        GitSnapshot {
            is_repo: true,
            branch: Some("main".into()),
            head: Some("abc1234".into()),
            ahead: None,
            behind: None,
            staged: vec!["src/staged.rs".into(), "src/shared.rs".into()],
            unstaged: vec!["src/modified.rs".into(), "src/shared.rs".into()],
            untracked: vec!["new.txt".into()],
            conflicts: vec!["src/conflict.rs".into()],
            captured_at: 1,
        }
    }

    #[test]
    fn entries_merge_states_with_legacy_priority_and_badge_order() {
        let entries = entries_from_snapshot(&snapshot());
        let shared = entries
            .iter()
            .find(|entry| entry.path == "src/shared.rs")
            .unwrap();
        assert_eq!(shared.states, [ChangeState::Modified, ChangeState::Staged]);
        assert_eq!(shared.badge(), Some(("S", "warning")));
        let conflict = entries
            .iter()
            .find(|entry| entry.path == "src/conflict.rs")
            .unwrap();
        assert_eq!(conflict.states, [ChangeState::Conflicted]);
        assert_eq!(conflict.badge(), Some(("C", "danger")));
    }

    #[test]
    fn tree_aggregates_directories_and_rows_respect_expansion() {
        let mut state = ChangesUiState::default();
        assert!(state.apply_status(snapshot(), state.generation));
        let nodes = state.visible_nodes();
        assert!(nodes[0].is_directory);
        assert_eq!(nodes[0].path, "src");
        assert_eq!(nodes[0].file_count, 4);
        assert!(
            nodes
                .iter()
                .any(|node| !node.is_directory && node.path == "new.txt")
        );
        assert_eq!(state.visible_rows().len(), 2);
        state.toggle_node("src", true);
        let rows = state.visible_rows();
        assert!(
            rows.iter()
                .any(|(node, depth)| node.path == "src/shared.rs" && *depth == 1)
        );

        state.mode = ChangesMode::List;
        let rows = state.visible_rows();
        assert!(rows.iter().all(|(node, _)| !node.is_directory));
        assert_eq!(rows.len(), state.visible_entries().len());
    }

    #[test]
    fn status_filters_and_stale_generation_are_safe() {
        let mut state = ChangesUiState::default();
        let generation = state.begin_status_request();
        assert!(state.apply_status(snapshot(), generation));
        state.toggle_filter(ChangeState::Untracked);
        assert_eq!(state.visible_entries().len(), 1);
        assert_eq!(state.visible_entries()[0].path, "new.txt");
        state.toggle_filter(ChangeState::Modified);
        state.toggle_filter(ChangeState::Staged);
        // All three visible status filters are active: show everything again.
        assert_eq!(state.visible_entries().len(), 5);

        let older = state.begin_status_request();
        let newest = state.begin_status_request();
        assert!(!state.apply_status(snapshot(), older));
        assert!(state.apply_status(snapshot(), newest));
        let mut empty = snapshot();
        empty.staged.clear();
        empty.unstaged.clear();
        empty.untracked.clear();
        empty.conflicts.clear();
        assert!(state.apply_status(empty, newest));
        assert_eq!(state.counts().total, 0);
    }

    #[test]
    fn reset_invalidates_inflight_status_and_clears_selection() {
        let mut state = ChangesUiState::default();
        let generation = state.begin_status_request();
        state.apply_status(snapshot(), generation);
        state.selected = Some("src/shared.rs".into());
        state.expanded.insert("src".into());
        state.reset_for_workspace();
        assert!(state.snapshot.is_none());
        assert!(state.selected.is_none());
        assert!(state.expanded.is_empty());
        assert!(!state.apply_status(snapshot(), generation));
    }

    #[test]
    fn line_diff_pairs_changes_for_inline_and_side_by_side() {
        let lines = compute_line_diff("one\ntwo\nthree\n", "one\nTWO\nthree\nfour\n");
        assert_eq!(
            lines.iter().map(|line| line.kind).collect::<Vec<_>>(),
            [
                DiffLineKind::Equal,
                DiffLineKind::Removed,
                DiffLineKind::Added,
                DiffLineKind::Equal,
                DiffLineKind::Added
            ]
        );
        assert_eq!(lines[1].old_line, Some(2));
        assert_eq!(lines[1].new_line, None);
        assert_eq!(lines[2].old_line, None);
        assert_eq!(lines[2].new_line, Some(2));
        let rows = build_side_by_side_rows(&lines);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].left, Some((1, "one".into())));
        assert_eq!(rows[0].right, Some((1, "one".into())));
        assert_eq!(rows[1].left, Some((2, "two".into())));
        assert_eq!(rows[1].right, Some((2, "TWO".into())));
        assert_eq!(rows[2].left, Some((3, "three".into())));
        assert_eq!(rows[3].left, None);
        assert_eq!(rows[3].right, Some((4, "four".into())));
        assert!(compute_line_diff("", "").is_empty());
    }

    #[test]
    fn preview_generation_and_status_pruning_stay_consistent() {
        let mut state = ChangesUiState::default();
        let status_generation = state.begin_status_request();
        assert!(state.apply_status(snapshot(), status_generation));
        state.selected = Some("src/shared.rs".into());
        let preview_generation = state.begin_preview_request(false);
        assert!(state.preview_loading);
        let preview = WorkspaceChangePreview {
            path: "src/shared.rs".into(),
            change_kind: adlo_protocol::WorkspaceChangeKind::Modified,
            status: adlo_protocol::WorkspaceChangeStatus::Modified,
            base_exists: true,
            current_exists: true,
            base_content: "old\n".into(),
            current_content: "new\n".into(),
        };
        assert!(state.apply_preview(preview.clone(), preview_generation));
        assert!(!state.preview_loading);
        assert_eq!(state.preview, Some(preview));

        let newer = state.begin_preview_request(false);
        assert!(!state.apply_preview(
            WorkspaceChangePreview {
                path: "src/shared.rs".into(),
                change_kind: adlo_protocol::WorkspaceChangeKind::Modified,
                status: adlo_protocol::WorkspaceChangeStatus::Modified,
                base_exists: true,
                current_exists: true,
                base_content: "older\n".into(),
                current_content: "older\n".into(),
            },
            preview_generation
        ));
        state.apply_preview_error("failed".into(), newer);
        assert_eq!(state.preview_error.as_deref(), Some("failed"));

        let clean = GitSnapshot {
            staged: Vec::new(),
            unstaged: Vec::new(),
            untracked: Vec::new(),
            conflicts: Vec::new(),
            ..snapshot()
        };
        let status_generation = state.begin_status_request();
        assert!(state.apply_status(clean, status_generation));
        assert!(state.selected.is_none());
        assert!(state.preview.is_none());
        assert!(state.preview_error.is_none());
        assert!(!state.preview_loading);
    }
}
