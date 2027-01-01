//! workspace lifecycle, tree and editor-view actions

use super::shared::*;
use super::*;

/// Reduce workspace lifecycle, tree and editor-view actions actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::WorkspaceLoaded(current) => {
            state.files.current = current;
            state.files.loaded = true;
            state.files.loading = false;
            state.files.opening = false;
            state.files.error = None;
            state.changes.reset_for_workspace();
            crate::features::notifications::sync_conflict_notifications(
                &mut state.notifications,
                None,
                state.language,
                crate::features::notifications::system_now_ms(),
            );
            state.files.reset_workspace_content();
            let mut effects = Vec::new();
            if state.files.current.is_some() && state.base_url.is_some() {
                state.files.tree_loading = true;
                effects.push(Effect::WorkspaceTree {
                    relative_path: None,
                });
                if let Some(effect) = begin_changes_refresh(state) {
                    effects.push(effect);
                }
            } else {
                state.files.tree_loading = false;
            }
            effects
        }
        Action::WorkspaceListLoaded(workspaces) => {
            state.files.workspaces = workspaces;
            Vec::new()
        }
        Action::WorkspaceFailed(message) => {
            state.files.opening = false;
            state.files.loading = false;
            state.files.error = Some(message);
            Vec::new()
        }
        Action::WorkspaceOpen(path) => {
            if state.base_url.is_none() {
                state.files.error = Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            state.files.opening = true;
            state.files.error = None;
            vec![Effect::WorkspaceOpen(path)]
        }
        Action::WorkspaceAdd(path) => {
            if state.base_url.is_none() {
                state.files.error = Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            state.files.error = None;
            vec![Effect::WorkspaceAdd(path)]
        }
        Action::WorkspaceRemoveRequested { id } => {
            let exists = state
                .files
                .current
                .as_ref()
                .is_some_and(|workspace| workspace.id == id)
                || state
                    .files
                    .workspaces
                    .iter()
                    .any(|workspace| workspace.id == id);
            if !exists || state.files.workspace_remove_pending.is_some() {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.close_group_menu();
            state.files.workspace_remove_confirm = Some(id);
            Vec::new()
        }
        Action::WorkspaceRemoveCancelled => {
            if state.files.workspace_remove_pending.is_none() {
                state.files.workspace_remove_confirm = None;
            }
            Vec::new()
        }
        Action::WorkspaceRemoveConfirmed => {
            let Some(id) = state.files.workspace_remove_confirm.take() else {
                return Vec::new();
            };
            if state.files.workspace_remove_pending.is_some() {
                return Vec::new();
            }
            if state.base_url.is_none() {
                toast(
                    state,
                    ToastKind::Error,
                    i18n::t(state.language, "workspace.removeFailed").to_string(),
                );
                return Vec::new();
            }
            if let Some(editor) = state.files.editor.as_ref() {
                if editor.saving {
                    state.files.workspace_remove_pending = Some(id);
                    return Vec::new();
                }
                if editor.dirty {
                    let relative_path = editor.path.clone();
                    let content = editor.text.text.clone();
                    let expected_modified_at = editor.last_modified_at;
                    if let Some(editor) = state.files.editor.as_mut() {
                        editor.saving = true;
                        editor.error = None;
                        editor.conflict = false;
                    }
                    state.files.workspace_remove_pending = Some(id);
                    return vec![Effect::WorkspaceSaveFile {
                        relative_path,
                        content,
                        expected_modified_at,
                    }];
                }
            }
            state.files.workspace_remove_pending = Some(id);
            start_pending_workspace_remove(state)
        }
        Action::WorkspaceRemoved {
            removed,
            current,
            workspaces,
        } => {
            let Some(removed_id) = state.files.workspace_remove_pending.take() else {
                return Vec::new();
            };
            let was_current = state
                .files
                .current
                .as_ref()
                .is_some_and(|workspace| workspace.id == removed_id);
            let removed_name = state
                .files
                .current
                .as_ref()
                .into_iter()
                .chain(state.files.workspaces.iter())
                .find(|workspace| workspace.id == removed_id)
                .map(|workspace| workspace.name.clone());
            if !removed {
                state.files.workspaces = workspaces;
                state.files.current = current;
                toast(
                    state,
                    ToastKind::Error,
                    i18n::t(state.language, "workspace.removeFailed").to_string(),
                );
                return Vec::new();
            }
            let mut effects = Vec::new();
            if let Some(name) = removed_name.as_deref() {
                let session_ids: Vec<String> = state
                    .terminal
                    .sessions
                    .iter()
                    .filter(|session| {
                        crate::features::terminal::view::workspace_name_for_cwd(state, &session.cwd)
                            .as_deref()
                            == Some(name)
                    })
                    .map(|session| session.session_id.clone())
                    .collect();
                for session_id in session_ids {
                    effects.extend(update(state, Action::TerminalCloseSession(session_id)));
                }
                state.terminal.collapsed_groups.remove(name);
            }
            state.files.workspaces = workspaces;
            state
                .terminal
                .workspace_default_profiles
                .remove(&removed_id);
            if state.terminal.preferred_workspace.as_deref() == Some(removed_id.as_str()) {
                state.terminal.preferred_workspace = None;
            }
            if state.terminal.center_workspace_id.as_deref() == Some(removed_id.as_str()) {
                state.terminal.center_workspace_id = None;
            }
            if was_current {
                effects.extend(update(state, Action::WorkspaceLoaded(current)));
            } else {
                state.files.current = current;
            }
            effects.extend(persist_ui(state));
            effects
        }
        Action::WorkspaceRemoveFailed(_message) => {
            state.files.workspace_remove_pending = None;
            toast(
                state,
                ToastKind::Error,
                i18n::t(state.language, "workspace.removeFailed").to_string(),
            );
            Vec::new()
        }
        Action::WorkspaceRefresh => {
            if state.base_url.is_none() {
                return Vec::new();
            }
            state.files.loading = true;
            state.files.error = None;
            vec![Effect::FetchWorkspace]
        }
        Action::WorkspaceTreeFetch { relative_path } => {
            if state.base_url.is_none() {
                return Vec::new();
            }
            state.files.tree_loading = true;
            state.files.tree_error = None;
            vec![Effect::WorkspaceTree { relative_path }]
        }
        Action::WorkspaceTreeLoaded {
            relative_path,
            response,
        } => {
            state.files.apply_tree_response(relative_path, response);
            Vec::new()
        }
        Action::WorkspaceTreeFailed {
            relative_path,
            message,
        } => {
            state.files.tree_loading = false;
            if let Some(path) = relative_path {
                state.files.expanded.remove(&path);
            }
            state.files.tree_error = Some(message);
            Vec::new()
        }
        Action::WorkspaceNodeToggle(path) => {
            let needs_fetch = state.files.toggle_directory(&path);
            if needs_fetch && state.base_url.is_some() {
                state.files.tree_loading = true;
                state.files.tree_error = None;
                vec![Effect::WorkspaceTree {
                    relative_path: Some(path),
                }]
            } else {
                Vec::new()
            }
        }
        Action::WorkspaceNodeSelect(path) => begin_navigation(state, path, true, None),
        Action::WorkspaceNavigatorToggle => {
            state.files.navigator_collapsed = !state.files.navigator_collapsed;
            Vec::new()
        }
        Action::WorkspaceNavigatorSearchToggle => {
            state.files.navigator_mode = match state.files.navigator_mode {
                FilesNavigatorMode::Tree => FilesNavigatorMode::Search,
                FilesNavigatorMode::Search => FilesNavigatorMode::Tree,
            };
            Vec::new()
        }
        Action::WorkspacePreviewToggle => {
            if state.files.media_preview.is_some() || state.files.media_loading {
                return Vec::new();
            }
            state.files.preview_mode = !state.files.preview_mode;
            Vec::new()
        }
        Action::WorkspaceWordWrapToggle => {
            if let Some(editor) = state.files.editor.as_mut() {
                editor.word_wrap = !editor.word_wrap;
            }
            Vec::new()
        }
        Action::WorkspaceLineNumbersToggle => {
            if let Some(editor) = state.files.editor.as_mut() {
                editor.show_line_numbers = !editor.show_line_numbers;
            }
            Vec::new()
        }
        Action::WorkspaceEditorFindToggle => {
            if let Some(editor) = state.files.editor.as_mut() {
                editor.find_open = !editor.find_open;
            }
            Vec::new()
        }
        Action::WorkspaceEditorFindNext => {
            let Some(editor) = state.files.editor.as_mut() else {
                return Vec::new();
            };
            let query = editor.find_query.text.trim().to_lowercase();
            if query.is_empty() {
                return Vec::new();
            }
            let found = {
                let lower = editor.text.text.to_lowercase();
                let (_, focus) = editor.text.range();
                let mut start = focus.min(lower.len());
                while start > 0 && !lower.is_char_boundary(start) {
                    start -= 1;
                }
                lower
                    .get(start..)
                    .and_then(|rest| rest.find(&query).map(|index| start + index))
                    .or_else(|| lower.find(&query))
            };
            if let Some(start) = found {
                let end = start + query.len();
                if editor.text.text.is_char_boundary(start)
                    && editor.text.text.is_char_boundary(end)
                {
                    editor.text.set_selection(start, end);
                }
            }
            Vec::new()
        }
        Action::WorkspaceEditorFontIncrease => {
            if let Some(editor) = state.files.editor.as_mut() {
                editor.font_size = (editor.font_size + 1.0).clamp(9.0, 24.0);
            }
            Vec::new()
        }
        Action::WorkspaceEditorFontDecrease => {
            if let Some(editor) = state.files.editor.as_mut() {
                editor.font_size = (editor.font_size - 1.0).clamp(9.0, 24.0);
            }
            Vec::new()
        }
        Action::WorkspaceHistoryBack => {
            let current = state.files.history_index.unwrap_or(0);
            if current == 0 || state.files.file_history.is_empty() {
                return Vec::new();
            }
            let target_index = current - 1;
            let Some(path) = state.files.file_history.get(target_index).cloned() else {
                return Vec::new();
            };
            begin_navigation(state, path, false, Some(target_index))
        }
        Action::WorkspaceHistoryForward => {
            let Some(current) = state.files.history_index else {
                return Vec::new();
            };
            let target_index = current + 1;
            let Some(path) = state.files.file_history.get(target_index).cloned() else {
                return Vec::new();
            };
            begin_navigation(state, path, false, Some(target_index))
        }
        _ => unreachable!("workspace received an action outside its domain"),
    }
}
