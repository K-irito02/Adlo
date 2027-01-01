//! workspace search, file operations and editor buffer actions

use super::shared::*;
use super::*;

/// Reduce workspace search, file operations and editor buffer actions actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::WorkspaceSearchSubmitted => {
            state.files.search_generation = state.files.search_generation.wrapping_add(1);
            let generation = state.files.search_generation;
            let query = state.files.search.text.trim().to_string();
            if query.is_empty() {
                state.files.name_hits = None;
                state.files.content_hits = None;
                state.files.search_error = None;
                state.files.search_loading = false;
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.files.search_error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            state.files.search_loading = true;
            state.files.search_error = None;
            state.files.name_hits = None;
            state.files.content_hits = None;
            state.files.outline = None;
            let mode = state.files.search_mode;
            let request = WorkspaceFileSearchRequest {
                query,
                excluded_paths: search_excluded_paths(state),
                match_case: state.files.search_match_case,
                whole_word: state.files.search_whole_word,
                use_regex: state.files.search_use_regex,
                offset: None,
                limit: None,
                workspace_path: None,
            };
            vec![Effect::WorkspaceSearch {
                request,
                mode,
                generation,
            }]
        }
        Action::WorkspaceSearchMore => {
            let query = state.files.search.text.trim().to_string();
            if query.is_empty() || state.files.search_loading {
                return Vec::new();
            }
            let mode = state.files.search_mode;
            let offset = match mode {
                FilesSearchMode::FileNames => match &state.files.name_hits {
                    Some(response) if response.has_more => response.hits.len(),
                    _ => return Vec::new(),
                },
                FilesSearchMode::Content => match &state.files.content_hits {
                    Some(response) if response.has_more => response.hits.len(),
                    _ => return Vec::new(),
                },
            };
            if state.base_url.is_none() {
                state.files.search_error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            state.files.search_loading = true;
            state.files.search_error = None;
            let request = WorkspaceFileSearchRequest {
                query,
                excluded_paths: search_excluded_paths(state),
                match_case: state.files.search_match_case,
                whole_word: state.files.search_whole_word,
                use_regex: state.files.search_use_regex,
                offset: Some(offset),
                limit: None,
                workspace_path: None,
            };
            vec![Effect::WorkspaceSearch {
                request,
                mode,
                generation: state.files.search_generation,
            }]
        }
        Action::WorkspaceSearchCancel => {
            state.files.search_generation = state.files.search_generation.wrapping_add(1);
            state.files.search_loading = false;
            state.files.name_hits = None;
            state.files.content_hits = None;
            state.files.search_error = None;
            Vec::new()
        }
        Action::WorkspaceSearchModeSelected(mode) => {
            state.files.search_mode = mode;
            state.files.name_hits = None;
            state.files.content_hits = None;
            state.files.search_error = None;
            state.files.search_loading = false;
            Vec::new()
        }
        Action::WorkspaceSearchMatchCaseToggle => {
            state.files.search_match_case = !state.files.search_match_case;
            state.files.name_hits = None;
            state.files.content_hits = None;
            state.files.search_error = None;
            Vec::new()
        }
        Action::WorkspaceSearchWholeWordToggle => {
            state.files.search_whole_word = !state.files.search_whole_word;
            state.files.name_hits = None;
            state.files.content_hits = None;
            state.files.search_error = None;
            Vec::new()
        }
        Action::WorkspaceSearchUseRegexToggle => {
            state.files.search_use_regex = !state.files.search_use_regex;
            state.files.name_hits = None;
            state.files.content_hits = None;
            state.files.search_error = None;
            Vec::new()
        }
        Action::WorkspaceSearchClear => {
            state.files.name_hits = None;
            state.files.content_hits = None;
            state.files.search_error = None;
            state.files.search_loading = false;
            Vec::new()
        }
        Action::WorkspaceFileNameSearchLoaded {
            response,
            generation,
        } => {
            if generation != state.files.search_generation {
                return Vec::new();
            }
            state.files.name_hits = Some(response);
            state.files.content_hits = None;
            state.files.search_loading = false;
            state.files.search_error = None;
            Vec::new()
        }
        Action::WorkspaceFileNameSearchMoreLoaded {
            response,
            generation,
        } => {
            if generation != state.files.search_generation {
                return Vec::new();
            }
            if let Some(existing) = state.files.name_hits.as_mut() {
                existing.hits.extend(response.hits);
                existing.has_more = response.has_more;
            } else {
                state.files.name_hits = Some(response);
            }
            state.files.content_hits = None;
            state.files.search_loading = false;
            state.files.search_error = None;
            Vec::new()
        }
        Action::WorkspaceContentSearchLoaded {
            response,
            generation,
        } => {
            if generation != state.files.search_generation {
                return Vec::new();
            }
            state.files.content_hits = Some(response);
            state.files.name_hits = None;
            state.files.search_loading = false;
            state.files.search_error = None;
            Vec::new()
        }
        Action::WorkspaceContentSearchMoreLoaded {
            response,
            generation,
        } => {
            if generation != state.files.search_generation {
                return Vec::new();
            }
            if let Some(existing) = state.files.content_hits.as_mut() {
                existing.hits.extend(response.hits);
                existing.has_more = response.has_more;
            } else {
                state.files.content_hits = Some(response);
            }
            state.files.name_hits = None;
            state.files.search_loading = false;
            state.files.search_error = None;
            Vec::new()
        }
        Action::WorkspaceSearchFailed {
            message,
            generation,
        } => {
            if generation != state.files.search_generation {
                return Vec::new();
            }
            state.files.search_loading = false;
            state.files.search_error = Some(message);
            Vec::new()
        }
        Action::WorkspaceOpOpen(kind) => {
            if state
                .files
                .editor
                .as_ref()
                .is_some_and(|editor| editor.dirty || editor.saving)
            {
                state.files.action_error =
                    Some(i18n::t(state.language, "workspace.saveBeforeOp").to_string());
                return Vec::new();
            }
            match state.files.open_op(kind) {
                Ok(()) => {}
                Err(key) => {
                    state.files.action_error = Some(i18n::t(state.language, key).to_string());
                }
            }
            Vec::new()
        }
        Action::WorkspaceOpTargetSelected(id) => {
            if let Some(form) = state.files.op.as_mut() {
                form.target_workspace_id = Some(id);
            }
            Vec::new()
        }
        Action::WorkspaceOpSubmit => {
            if state.files.op_busy {
                return Vec::new();
            }
            let mutation = match state.files.pending_mutation() {
                Ok(mutation) => mutation,
                Err(key) => {
                    let message = i18n::t(state.language, key).to_string();
                    if let Some(form) = state.files.op.as_mut() {
                        form.error = Some(message);
                    } else {
                        state.files.action_error = Some(message);
                    }
                    return Vec::new();
                }
            };
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "workspace.offline").to_string();
                if let Some(form) = state.files.op.as_mut() {
                    form.error = Some(message);
                } else {
                    state.files.action_error = Some(message);
                }
                return Vec::new();
            }
            state.files.op_busy = true;
            state.files.action_error = None;
            if let Some(form) = state.files.op.as_mut() {
                form.error = None;
            }
            vec![Effect::WorkspaceMutation(mutation)]
        }
        Action::WorkspaceOpCancel => {
            state.files.op = None;
            state.files.op_busy = false;
            Vec::new()
        }
        Action::WorkspaceOpSucceeded { path } => {
            state.files.op = None;
            state.files.op_busy = false;
            state.files.action_error = None;
            if let Some(path) = path {
                state.files.selected = Some(path);
            }
            state.files.document = None;
            state.files.document_error = None;
            state.files.editor = None;
            state.files.pending_open = None;
            state.files.outline = None;
            state.files.name_hits = None;
            state.files.content_hits = None;
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "workspace.opSuccess"),
            );
            vec![Effect::FetchWorkspace]
        }
        Action::WorkspaceOpFailed(message) => {
            state.files.op_busy = false;
            if let Some(form) = state.files.op.as_mut() {
                form.error = Some(message);
            } else {
                state.files.action_error = Some(message);
            }
            Vec::new()
        }
        Action::WorkspaceFileLoaded(document) => {
            let loaded_path = document.path.clone();
            finish_history_load(state, &loaded_path);
            state.files.editor = Some(FileEditor::from_document(&document));
            state.files.pending_open = None;
            state.files.document = Some(document);
            state.files.document_loading = false;
            state.files.document_error = None;
            Vec::new()
        }
        Action::WorkspaceFileReadFailed(message) => {
            state.files.document_loading = false;
            state.files.document = None;
            state.files.editor = None;
            state.files.pending_open = None;
            state.files.pending_history_record = false;
            state.files.pending_history_index = None;
            state.files.document_error = Some(message);
            Vec::new()
        }
        Action::WorkspaceMediaLoaded { path, bytes } => {
            finish_history_load(state, &path);
            state.files.pending_open = None;
            state.files.media_loading = false;
            state.files.document = None;
            state.files.editor = None;
            state.files.document_error = None;
            state.files.outline = None;
            state.files.preview_mode = true;
            match decode_pixels(&bytes) {
                Some(pixels) => {
                    state.files.media_preview = Some((path, pixels));
                    state.files.media_error = None;
                }
                None => {
                    state.files.media_preview = None;
                    state.files.media_error =
                        Some(i18n::t(state.language, "workspace.imageDecodeFailed").to_string());
                }
            }
            Vec::new()
        }
        Action::WorkspaceMediaFailed(message) => {
            state.files.media_loading = false;
            state.files.media_preview = None;
            state.files.media_error = Some(message);
            state.files.pending_history_record = false;
            state.files.pending_history_index = None;
            Vec::new()
        }
        Action::WorkspaceEditorChanged => {
            if let Some(editor) = state.files.editor.as_mut() {
                editor.refresh_dirty();
            }
            Vec::new()
        }
        Action::WorkspaceEditorSave => {
            let Some(editor) = state.files.editor.as_ref() else {
                return Vec::new();
            };
            if editor.saving || !editor.dirty {
                return Vec::new();
            }
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "workspace.offline").to_string();
                if let Some(editor) = state.files.editor.as_mut() {
                    editor.error = Some(message);
                }
                return Vec::new();
            }
            let relative_path = editor.path.clone();
            let content = editor.text.text.clone();
            let expected_modified_at = editor.last_modified_at;
            if let Some(editor) = state.files.editor.as_mut() {
                editor.saving = true;
                editor.error = None;
                editor.conflict = false;
            }
            vec![Effect::WorkspaceSaveFile {
                relative_path,
                content,
                expected_modified_at,
            }]
        }
        Action::WorkspaceEditorSaved(document) => {
            let pending = state.files.pending_open.take();
            let pending_history_record = state.files.pending_history_record;
            let pending_history_index = state.files.pending_history_index;
            if let Some(editor) = state.files.editor.as_mut() {
                editor.original = document.content.clone();
                editor.last_modified_at = document.last_modified_at;
                editor.dirty = editor.text.text != editor.original;
                editor.saving = false;
                editor.error = None;
                editor.conflict = false;
                editor.external_change = false;
            }
            state.files.document = Some(document);
            state.files.document_loading = false;
            state.files.document_error = None;
            if state.files.workspace_remove_pending.is_some() {
                state.files.pending_open = None;
                state.files.pending_history_record = false;
                state.files.pending_history_index = None;
                return pending_workspace_remove_after_save(state, true);
            }
            let changes_effect = begin_changes_refresh(state);
            if let Some(path) = pending {
                let mut effects =
                    begin_file_read(state, path, pending_history_record, pending_history_index);
                if let Some(effect) = changes_effect {
                    effects.push(effect);
                }
                return effects;
            }
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "workspace.saveSuccess"),
            );
            changes_effect.into_iter().collect()
        }
        Action::WorkspaceEditorSaveFailed(message) => {
            state.files.pending_open = None;
            state.files.pending_history_record = false;
            state.files.pending_history_index = None;
            if let Some(editor) = state.files.editor.as_mut() {
                editor.saving = false;
                editor.error = Some(message);
                editor.conflict = false;
            }
            if state.base_url.is_some() && state.files.workspace_remove_pending.is_some() {
                return pending_workspace_remove_after_save(state, false);
            }
            Vec::new()
        }
        Action::WorkspaceEditorConflict(message) => {
            state.files.pending_open = None;
            state.files.pending_history_record = false;
            state.files.pending_history_index = None;
            if let Some(editor) = state.files.editor.as_mut() {
                editor.saving = false;
                editor.error = Some(message);
                editor.conflict = true;
                editor.external_change = true;
            }
            if state.base_url.is_some() && state.files.workspace_remove_pending.is_some() {
                return pending_workspace_remove_after_save(state, false);
            }
            Vec::new()
        }
        Action::WorkspaceEditorReload => {
            if let Some(editor) = state.files.editor.as_ref() {
                let path = editor.path.clone();
                return begin_file_read(state, path, false, None);
            }
            Vec::new()
        }
        Action::WorkspaceOutlineRequest(path) => {
            if state.base_url.is_none() {
                state.files.outline_error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            state.files.outline_loading = true;
            state.files.outline_error = None;
            state.files.outline = None;
            state.files.name_hits = None;
            state.files.content_hits = None;
            state.files.search_error = None;
            vec![Effect::WorkspaceOutline(path)]
        }
        Action::WorkspaceOutlineLoaded { path, items } => {
            state.files.outline = Some((path, items));
            state.files.outline_loading = false;
            state.files.outline_error = None;
            Vec::new()
        }
        Action::WorkspaceOutlineFailed(message) => {
            state.files.outline_loading = false;
            state.files.outline = None;
            state.files.outline_error = Some(message);
            Vec::new()
        }
        _ => unreachable!("files received an action outside its domain"),
    }
}
