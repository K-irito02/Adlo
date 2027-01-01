//! changes panel actions

use super::shared::*;
use super::*;

/// Reconcile conflict notifications with the latest applied Git snapshot.
fn sync_conflict_notifications(state: &mut AppState) {
    let snapshot = state.changes.snapshot.clone();
    crate::features::notifications::sync_conflict_notifications(
        &mut state.notifications,
        snapshot.as_ref(),
        state.language,
        crate::features::notifications::system_now_ms(),
    );
}

pub(super) fn begin_changes_preview(state: &mut AppState, keep_existing: bool) -> Option<Effect> {
    let relative_path = state.changes.selected.clone()?;
    let workspace_path = state.files.current.as_ref()?.root_path.clone();
    state.base_url.as_ref()?;
    let generation = state.changes.begin_preview_request(keep_existing);
    Some(Effect::ChangesPreview {
        workspace_path,
        relative_path,
        generation,
    })
}

pub(super) fn begin_changes_git(state: &mut AppState, action: GitAction) -> Vec<Effect> {
    if state.changes.git_busy {
        return Vec::new();
    }
    let Some(workspace_path) = state
        .files
        .current
        .as_ref()
        .map(|workspace| workspace.root_path.clone())
    else {
        return Vec::new();
    };
    if state.base_url.is_none() {
        let message = i18n::t(state.language, "workspace.offline").to_string();
        if matches!(&action, GitAction::Commit { .. }) {
            state.changes.commit_error = Some(message);
        } else {
            state.changes.action_error = Some(message);
        }
        return Vec::new();
    }
    let generation = state.changes.begin_git_operation();
    vec![Effect::ChangesGit {
        workspace_path,
        action,
        generation,
    }]
}

/// Reduce changes panel actions actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::ChangesRefresh => {
            if state.changes.init_busy || state.changes.git_busy || state.files.current.is_none() {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.changes.loading = false;
                state.changes.refreshing = false;
                state.changes.error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            begin_changes_refresh(state).into_iter().collect()
        }
        Action::ChangesStatusLoaded {
            snapshot,
            generation,
        } => {
            let applied = state.changes.apply_status(snapshot, generation);
            if applied {
                sync_conflict_notifications(state);
            }
            if applied
                && state.changes.selected.is_some()
                && state.base_url.is_some()
                && state
                    .changes
                    .snapshot
                    .as_ref()
                    .is_some_and(|snapshot| snapshot.is_repo)
            {
                return begin_changes_preview(state, true).into_iter().collect();
            }
            Vec::new()
        }
        Action::ChangesStatusFailed {
            message,
            generation,
        } => {
            state.changes.apply_status_error(message, generation);
            Vec::new()
        }
        Action::ChangesInitRepository => {
            if state.changes.init_busy
                || !state
                    .changes
                    .snapshot
                    .as_ref()
                    .is_some_and(|snapshot| !snapshot.is_repo)
            {
                return Vec::new();
            }
            let Some(workspace_path) = state
                .files
                .current
                .as_ref()
                .map(|workspace| workspace.root_path.clone())
            else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                state.changes.init_error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            let generation = state.changes.begin_init_request();
            vec![Effect::ChangesInit {
                workspace_path,
                generation,
            }]
        }
        Action::ChangesInitSucceeded {
            snapshot,
            generation,
        } => {
            if state.changes.apply_init_result(snapshot, generation) {
                sync_conflict_notifications(state);
            }
            Vec::new()
        }
        Action::ChangesInitFailed {
            message,
            generation,
        } => {
            state.changes.apply_init_error(message, generation);
            Vec::new()
        }
        Action::ChangesPreviewLoaded {
            preview,
            generation,
        } => {
            state.changes.apply_preview(preview, generation);
            Vec::new()
        }
        Action::ChangesPreviewFailed {
            message,
            generation,
        } => {
            state.changes.apply_preview_error(message, generation);
            Vec::new()
        }
        Action::ChangesPreviewRetry => {
            if state.changes.selected.is_none() {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.changes.preview_loading = false;
                state.changes.preview_error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            begin_changes_preview(state, true).into_iter().collect()
        }
        Action::ChangesPreviewToggle => {
            if state.changes.preview.is_some() {
                state.changes.preview_mode = !state.changes.preview_mode;
            }
            Vec::new()
        }
        Action::ChangesDiffLayoutSelected(layout) => {
            state.changes.diff_layout = layout;
            Vec::new()
        }
        Action::ChangesLineNumbersToggle => {
            state.changes.line_numbers = !state.changes.line_numbers;
            Vec::new()
        }
        Action::ChangesWordWrapToggle => {
            state.changes.word_wrap = !state.changes.word_wrap;
            Vec::new()
        }
        Action::ChangesFontIncrease => {
            state.changes.font_size = (state.changes.font_size + 1.0).min(24.0);
            Vec::new()
        }
        Action::ChangesFontDecrease => {
            state.changes.font_size = (state.changes.font_size - 1.0).max(9.0);
            Vec::new()
        }
        Action::ChangesNavigatorToggle => {
            state.changes.navigator_collapsed = !state.changes.navigator_collapsed;
            Vec::new()
        }
        Action::ChangesModeSelected(mode) => {
            state.changes.mode = mode;
            Vec::new()
        }
        Action::ChangesStatusFilterToggle(filter) => {
            state.changes.toggle_filter(filter);
            Vec::new()
        }
        Action::ChangesNodeToggle(path) => {
            let is_directory = state.changes.directory_paths().contains(&path);
            state.changes.toggle_node(&path, is_directory);
            Vec::new()
        }
        Action::ChangesNodeSelect(path) => {
            if state
                .changes
                .entries()
                .iter()
                .any(|entry| entry.path == path)
            {
                state.changes.select_file(path);
                if state.base_url.is_none() {
                    state.changes.preview_error =
                        Some(i18n::t(state.language, "workspace.offline").to_string());
                    return Vec::new();
                }
                return begin_changes_preview(state, false).into_iter().collect();
            }
            Vec::new()
        }
        Action::ChangesExpandAll => {
            state.changes.expanded = state.changes.directory_paths();
            Vec::new()
        }
        Action::ChangesCollapseAll => {
            state.changes.expanded.clear();
            Vec::new()
        }
        Action::ChangesStageFile(path) => {
            if state.changes.git_busy
                || !state
                    .changes
                    .entries()
                    .iter()
                    .any(|entry| entry.path == path)
            {
                return Vec::new();
            }
            begin_changes_git(
                state,
                GitAction::StageFile {
                    relative_path: path,
                },
            )
        }
        Action::ChangesUnstageFile(path) => {
            if state.changes.git_busy
                || !state
                    .changes
                    .entries()
                    .iter()
                    .any(|entry| entry.path == path)
            {
                return Vec::new();
            }
            begin_changes_git(
                state,
                GitAction::UnstageFile {
                    relative_path: path,
                },
            )
        }
        Action::ChangesDiscardFileRequest(path) => {
            if state.changes.git_busy
                || !state
                    .changes
                    .entries()
                    .iter()
                    .any(|entry| entry.path == path)
            {
                return Vec::new();
            }
            state.changes.action_error = None;
            state.changes.discard_file_confirm = Some(path);
            Vec::new()
        }
        Action::ChangesDiscardFileConfirmed => {
            let Some(path) = state.changes.discard_file_confirm.clone() else {
                return Vec::new();
            };
            begin_changes_git(
                state,
                GitAction::DiscardFile {
                    relative_path: path,
                },
            )
        }
        Action::ChangesDiscardFileCancelled => {
            if !state.changes.git_busy {
                state.changes.discard_file_confirm = None;
                state.changes.action_error = None;
            }
            Vec::new()
        }
        Action::ChangesStageAll => {
            if state.changes.git_busy || state.changes.counts().total == 0 {
                return Vec::new();
            }
            begin_changes_git(state, GitAction::StageAll)
        }
        Action::ChangesUnstageAll => {
            if state.changes.git_busy {
                return Vec::new();
            }
            let has_staged = state
                .changes
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| !snapshot.staged.is_empty());
            if !has_staged {
                return Vec::new();
            }
            begin_changes_git(state, GitAction::UnstageAll)
        }
        Action::ChangesDiscardAllRequest => {
            if state.changes.git_busy || state.changes.counts().total == 0 {
                return Vec::new();
            }
            state.changes.action_error = None;
            state.changes.discard_all_confirm = true;
            Vec::new()
        }
        Action::ChangesDiscardAllConfirmed => {
            if !state.changes.discard_all_confirm {
                return Vec::new();
            }
            begin_changes_git(state, GitAction::DiscardAll)
        }
        Action::ChangesDiscardAllCancelled => {
            if !state.changes.git_busy {
                state.changes.discard_all_confirm = false;
                state.changes.action_error = None;
            }
            Vec::new()
        }
        Action::ChangesCommitDialogOpen => {
            if state.changes.git_busy
                || !state
                    .changes
                    .snapshot
                    .as_ref()
                    .is_some_and(|snapshot| snapshot.is_repo)
                || state.changes.counts().total == 0
            {
                return Vec::new();
            }
            state.changes.commit_open = true;
            state.changes.commit_message = rune::TextEdit::default();
            state.changes.commit_stage_all = false;
            state.changes.commit_error = None;
            state.changes.action_error = None;
            Vec::new()
        }
        Action::ChangesCommitDialogClose => {
            if state.changes.git_busy {
                return Vec::new();
            }
            state.changes.commit_open = false;
            state.changes.commit_message = rune::TextEdit::default();
            state.changes.commit_stage_all = false;
            state.changes.commit_error = None;
            state.changes.action_error = None;
            Vec::new()
        }
        Action::ChangesCommitStageAllToggle => {
            if !state.changes.git_busy {
                state.changes.commit_stage_all = !state.changes.commit_stage_all;
            }
            Vec::new()
        }
        Action::ChangesCommitSubmit => {
            if state.changes.git_busy || !state.changes.commit_open {
                return Vec::new();
            }
            let message = state.changes.commit_message.text.trim().to_string();
            if message.is_empty() {
                state.changes.commit_error =
                    Some(i18n::t(state.language, "changes.commitMessageEmpty").to_string());
                return Vec::new();
            }
            let counts = state.changes.counts();
            if counts.total == 0 {
                state.changes.commit_error =
                    Some(i18n::t(state.language, "changes.commitNoChanges").to_string());
                return Vec::new();
            }
            if !state.changes.commit_stage_all && counts.staged == 0 {
                state.changes.commit_error =
                    Some(i18n::t(state.language, "changes.commitNothingStaged").to_string());
                return Vec::new();
            }
            let stage_all = state.changes.commit_stage_all;
            begin_changes_git(state, GitAction::Commit { message, stage_all })
        }
        Action::ChangesGitErrorDismiss => {
            state.changes.action_error = None;
            Vec::new()
        }
        Action::ChangesOperationSucceeded {
            snapshot,
            operation,
            generation,
        } => {
            if generation != state.changes.generation {
                return Vec::new();
            }
            if !state.changes.apply_status(snapshot, generation) {
                return Vec::new();
            }
            sync_conflict_notifications(state);
            state.changes.git_busy = false;
            state.changes.action_error = None;
            match &operation {
                GitAction::DiscardFile { .. } => state.changes.discard_file_confirm = None,
                GitAction::DiscardAll => state.changes.discard_all_confirm = false,
                GitAction::Commit { .. } => {
                    state.changes.commit_open = false;
                    state.changes.commit_message = rune::TextEdit::default();
                    state.changes.commit_stage_all = false;
                    state.changes.commit_error = None;
                }
                _ => {}
            }
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, operation.success_key()),
            );
            let mut effects = Vec::new();
            if state.changes.selected.is_some()
                && state.base_url.is_some()
                && state
                    .changes
                    .snapshot
                    .as_ref()
                    .is_some_and(|snapshot| snapshot.is_repo)
                && let Some(effect) = begin_changes_preview(state, true)
            {
                effects.push(effect);
            }
            effects
        }
        Action::ChangesOperationFailed {
            message,
            operation,
            generation,
        } => {
            if generation != state.changes.generation {
                return Vec::new();
            }
            state.changes.git_busy = false;
            state.changes.action_error = Some(message.clone());
            if matches!(&operation, GitAction::Commit { .. }) {
                state.changes.commit_error = Some(message.clone());
            }
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        _ => unreachable!("changes received an action outside its domain"),
    }
}
