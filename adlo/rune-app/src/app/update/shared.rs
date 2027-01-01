//! Shared reducer helpers used across update domains.

use super::Effect;

pub(super) use adlo_protocol::{
    BrowserAddBookmarkRequest, BrowserBackgroundFit, BrowserBookmarksImportResponse,
    BrowserBookmarksSnapshot, BrowserClipboardInput, BrowserCreateTabRequest,
    BrowserDownloadRecord, BrowserDownloadSettings, BrowserDownloadSettingsRequest,
    BrowserDownloadState, BrowserDownloadsChanged, BrowserFocusInput, BrowserFrameMeta,
    BrowserHistoryResponse, BrowserImeAction, BrowserImeInput, BrowserKeyInput, BrowserModifiers,
    BrowserPointerAction, BrowserPointerButton, BrowserPointerInput, BrowserPortDetails,
    BrowserPortScanResponse, BrowserSearchEnginesSnapshot, BrowserState, BrowserTab,
    BrowserWheelInput, ClipboardKind, ClipboardListResponse, EnvStatusChanged, EnvStatusKind,
    EnvStatusResponse, EnvTask, EventEnvelope, GitSnapshot, Language, PluginBuiltin,
    PluginContentScript, PluginStatus, PluginSummary, Preferences, PreferencesPatch,
    ServerStatusPayload, SourceMode, SystemSnapshot, TaskStatus, TerminalEventRecord,
    TerminalFocusRequest, TerminalGraphic, TerminalKeyAction, TerminalKeyRequest,
    TerminalMouseAction, TerminalMouseButton, TerminalMouseGeometry, TerminalMouseRequest,
    TerminalPasteRequest, TerminalSessionInfo, TerminalSnapshot, TerminalWin32Key, ThemeMode,
    UiState, WizardDoneAction, WizardState, WorkspaceChangePreview, WorkspaceFileDocument,
    WorkspaceFileNameSearchResponse, WorkspaceFileSearchRequest, WorkspaceMeta,
    WorkspaceOutlineItem, WorkspaceSearchResponse, WorkspaceTreeResponse, WslDetectionResult,
};
pub(super) use std::collections::{BTreeMap, BTreeSet};

pub(super) use crate::features::harness::{HarnessChannel, HarnessKind, HarnessMutationOutcome};
pub(super) use crate::features::network::{NetworkResetKind, NetworkSourceChoice};
pub(super) use adlo_protocol::{
    AppInfo, BrowserDefaultOpenLocation, BrowserDownloadMode, DefaultBrowserStatus,
    DownloadSourceStatus, DshOpenResponse, DshRestartResponse, DshRunningResponse,
    HarnessSettingsSnapshot, HarnessSourceMode, HarnessVersionTask, LanguagePreference,
    LinkOpenMethod, LogLevel, LogMode, ProxyMode, SourceTestResult, StorageStatus,
    UpdateCheckResult,
};

pub(super) use crate::app::state::{
    AppState, BootstrapData, CenterTab, CenterTabKind, ConnectionState, DEP_ORDER, HealthInfo,
    SettingsGroup, ShellSnapshot, ShellState, ToastKind, ToolId, WizardRunState,
};
pub(super) use crate::features::browser::{BrowserNavMode, BrowserOpenMode, BrowserSearchScope};
pub(super) use crate::features::changes::{ChangeState, ChangesMode, DiffLayout, GitAction};
pub(super) use crate::features::files::{
    FileEditor, FileOpKind, FilesNavigatorMode, FilesSearchMode, WorkspaceMutation,
};
pub(super) use crate::features::plugins::{
    CategoryDialogState, PluginCategoryMove, PluginDragPayload, PluginNavigatorMode,
    PluginStatusFilter, PluginToolbarSurface,
};
pub(super) use crate::features::settings::browser::SuspendUnit;
pub(super) use crate::features::settings::model::{
    AboutDialogKind, LogModeKind, SettingsRow, WorkspaceListKind,
};
pub(super) use crate::features::settings::shortcuts::CommandGroup;
pub(super) use crate::features::terminal::{
    PaneLayoutMode, PaneNode, PaneRect, SavedTerminalLocation, SavedTerminalTab,
    TERMINAL_FONT_SIZE_DEFAULT, TERMINAL_FONT_SIZE_MAX, TERMINAL_FONT_SIZE_MIN, TerminalFreeDrag,
    TerminalGroupMenu, TerminalLayoutCardDrag, TerminalResizePending, TerminalRestartPending,
    TerminalRestoreActive, TerminalSplitPending, TerminalTabMenu, WslProbeContext, WslProbeIntent,
    WslProbePending, WslProfileStatus, auto_grid_tree, auto_rect_for_index, wsl_distro_name,
};
pub(super) use crate::i18n;

pub(super) fn toast(state: &mut AppState, kind: ToastKind, text: impl Into<String>) {
    state.push_toast(kind, text);
}

pub(super) fn preferences_patch(
    state: &mut AppState,
    patch: PreferencesPatch,
    refresh_env: bool,
) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    vec![Effect::PatchPreferences { patch, refresh_env }]
}

/// Write the current shell snapshot through the server-owned UI-state store.
pub(super) fn persist_ui(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    state.ui_state_revision = state.ui_state_revision.wrapping_add(1);
    let mut snapshot = state.shell.snapshot();
    snapshot.clipboard_scroll_y = state.clipboard.scroll_y;
    snapshot.settings_search_history = state.settings_ui.history.clone();
    snapshot.browser_saved_tabs = state.browser.persisted_saved_tabs(&state.shell);
    snapshot.pending_dsh_source = state
        .harness
        .pending_dsh_source
        .map(|mode| mode.as_str().to_string());
    let mut terminal_preferences = state.terminal.preferences();
    terminal_preferences.active_center_root = state
        .shell
        .center_tabs
        .iter()
        .find(|tab| Some(&tab.id) == state.shell.center_active_tab_id.as_ref())
        .filter(|tab| tab.kind == CenterTabKind::Terminal)
        .and_then(|tab| tab.ref_id.clone());
    snapshot.terminal = terminal_preferences;
    vec![Effect::PersistUiState(UiState {
        revision: state.ui_state_revision,
        shell: serde_json::to_value(snapshot).ok(),
        browser: state.browser.landing.clone().sanitized(),
        plugins: serde_json::to_value(state.plugins.preferences()).ok(),
    })]
}

/// Start a real Git status request for the current workspace. Returns `None`
/// when there is no workspace, the server is offline, or an init request owns
/// the current generation. The caller pushes the effect into its result.
pub(super) fn begin_changes_refresh(state: &mut AppState) -> Option<Effect> {
    let workspace_path = state.files.current.as_ref()?.root_path.clone();
    if state.base_url.is_none() || state.changes.init_busy {
        return None;
    }
    let generation = state.changes.begin_status_request();
    Some(Effect::ChangesStatus {
        workspace_path,
        generation,
    })
}

pub(super) fn finish_terminal_rename(state: &mut AppState, commit: bool) {
    let Some(session_id) = state.terminal.renaming_session_id.take() else {
        return;
    };
    if commit {
        let title = state.terminal.rename_input.text.trim().to_string();
        if !title.is_empty()
            && state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == session_id)
        {
            state.terminal.session_titles.insert(session_id, title);
        }
    }
    state.terminal.rename_input = rune::TextEdit::default();
}

pub(super) fn recompute_center_chooser(state: &mut AppState) {
    state.terminal.center_chooser_open = state
        .shell
        .active_center_tab()
        .is_some_and(|tab| tab.kind == CenterTabKind::Terminal && tab.ref_id.is_none());
}

/// Request a resize for the active session when the visible terminal host has
/// measured a different grid size. A pending request with the same target is
/// not retried until its result arrives.
pub(super) fn terminal_resize_effect(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    let Some((cols, rows)) = state.terminal.viewport else {
        return Vec::new();
    };
    let Some(host) = crate::features::terminal::view::active_host(state) else {
        return Vec::new();
    };
    let Some(session_id) = crate::features::terminal::view::host_session(state, host)
        .map(|session| session.session_id.clone())
    else {
        return Vec::new();
    };
    let tab_id = state.terminal.tab_id_for_session(&session_id);
    if state.terminal.pane_ids(&tab_id).len() > 1 {
        // Split panes are sized independently from their own measured rects.
        return Vec::new();
    }
    if !crate::features::terminal::view::host_running(state, host) {
        return Vec::new();
    }
    let Some(session) = state
        .terminal
        .sessions
        .iter()
        .find(|session| session.session_id == session_id)
    else {
        return Vec::new();
    };
    if session.cols == cols && session.rows == rows {
        return Vec::new();
    }
    if state
        .terminal
        .resize_pending
        .as_ref()
        .is_some_and(|pending| {
            pending.session_id == session_id && pending.cols == cols && pending.rows == rows
        })
    {
        return Vec::new();
    }
    state.terminal.resize_pending = Some(TerminalResizePending {
        session_id: session_id.clone(),
        cols,
        rows,
    });
    vec![Effect::TerminalResize {
        session_id,
        cols,
        rows,
    }]
}

pub(super) fn remove_center_tab(state: &mut AppState, id: &str) -> Option<CenterTab> {
    let index = state
        .shell
        .center_tabs
        .iter()
        .position(|tab| tab.id == id)?;
    let was_active = state.shell.center_active_tab_id.as_deref() == Some(id);
    let removed = state.shell.center_tabs.remove(index);
    if state.shell.center_tabs.is_empty() {
        let next_id = format!("center-{}", state.shell.next_center_tab);
        state.shell.next_center_tab = state.shell.next_center_tab.wrapping_add(1);
        state
            .shell
            .center_tabs
            .push(CenterTab::launcher(next_id.clone()));
        state.shell.center_active_tab_id = Some(next_id);
    } else if was_active {
        let next_index = index.min(state.shell.center_tabs.len() - 1);
        state.shell.center_active_tab_id = Some(state.shell.center_tabs[next_index].id.clone());
    }
    recompute_center_chooser(state);
    Some(removed)
}

pub(super) fn decode_pixels(bytes: &[u8]) -> Option<rune::Pixels> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    Some(rune::Pixels::from_rgba(width, height, image.into_raw()))
}

pub(super) fn begin_file_read(
    state: &mut AppState,
    path: String,
    record_history: bool,
    history_index: Option<usize>,
) -> Vec<Effect> {
    let is_image = crate::kit::preview::is_image_path(&path);
    state.files.selected = Some(path.clone());
    state.files.action_error = None;
    state.files.preview_mode = is_image;
    state.files.reset_results();
    state.files.pending_history_record = record_history;
    state.files.pending_history_index = history_index;
    if state.base_url.is_some() {
        if is_image {
            state.files.media_loading = true;
            vec![Effect::WorkspaceMedia(path)]
        } else {
            state.files.document_loading = true;
            vec![Effect::WorkspaceRead(path)]
        }
    } else {
        if is_image {
            state.files.media_error =
                Some(i18n::t(state.language, "workspace.offline").to_string());
        }
        Vec::new()
    }
}

pub(super) fn search_excluded_paths(state: &AppState) -> Vec<String> {
    state
        .files
        .search_exclude
        .text
        .split(|ch: char| ch == ',' || ch == ';' || ch.is_whitespace())
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect()
}

pub(super) fn begin_navigation(
    state: &mut AppState,
    target: String,
    record_history: bool,
    history_index: Option<usize>,
) -> Vec<Effect> {
    if let Some(editor) = state.files.editor.as_ref() {
        if editor.saving {
            return Vec::new();
        }
        if editor.dirty {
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
            state.files.pending_open = Some(target);
            state.files.pending_history_record = record_history;
            state.files.pending_history_index = history_index;
            if let Some(editor) = state.files.editor.as_mut() {
                editor.saving = true;
                editor.error = None;
                editor.conflict = false;
            }
            return vec![Effect::WorkspaceSaveFile {
                relative_path,
                content,
                expected_modified_at,
            }];
        }
    }
    begin_file_read(state, target, record_history, history_index)
}

pub(super) fn finish_history_load(state: &mut AppState, loaded_path: &str) {
    if state.files.pending_history_record {
        let insert_at = match state.files.history_index {
            Some(index)
                if state
                    .files
                    .file_history
                    .get(index)
                    .is_some_and(|path| path == loaded_path) =>
            {
                None
            }
            Some(index) => Some((index + 1).min(state.files.file_history.len())),
            None => Some(state.files.file_history.len()),
        };
        if let Some(index) = insert_at {
            state.files.file_history.truncate(index);
            state.files.file_history.push(loaded_path.to_string());
            state.files.history_index = Some(state.files.file_history.len() - 1);
        }
    } else if let Some(index) = state.files.pending_history_index
        && !state.files.file_history.is_empty()
    {
        state.files.history_index = Some(index.min(state.files.file_history.len() - 1));
    }
    state.files.pending_history_record = false;
    state.files.pending_history_index = None;
}

pub(super) fn start_pending_workspace_remove(state: &mut AppState) -> Vec<Effect> {
    let Some(id) = state.files.workspace_remove_pending.clone() else {
        return Vec::new();
    };
    if state.base_url.is_none() {
        state.files.workspace_remove_pending = None;
        toast(
            state,
            ToastKind::Error,
            i18n::t(state.language, "workspace.removeFailed").to_string(),
        );
        return Vec::new();
    }
    vec![Effect::WorkspaceRemove(id)]
}

pub(super) fn pending_workspace_remove_after_save(
    state: &mut AppState,
    saved: bool,
) -> Vec<Effect> {
    if !saved && state.files.workspace_remove_pending.is_some() {
        toast(
            state,
            ToastKind::Warning,
            i18n::t(state.language, "workspace.unsavedDiscardedOnRemove").to_string(),
        );
    }
    start_pending_workspace_remove(state)
}
