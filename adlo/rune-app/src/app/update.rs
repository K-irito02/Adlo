//! Pure root reducer and the Effect descriptions it returns.

use adlo_protocol::{
    ClipboardKind, ClipboardListResponse, EnvStatusChanged, EnvStatusKind, EnvStatusResponse,
    EnvTask, EventEnvelope, GitSnapshot, Language, Preferences, PreferencesPatch,
    ServerStatusPayload, SourceMode, SystemSnapshot, TaskStatus, TerminalSessionInfo,
    TerminalSnapshot, ThemeMode, UiState, WizardDoneAction, WizardState, WorkspaceChangePreview,
    WorkspaceFileDocument, WorkspaceFileNameSearchResponse, WorkspaceFileSearchRequest,
    WorkspaceMeta, WorkspaceOutlineItem, WorkspaceSearchResponse, WorkspaceTreeResponse,
    WslDetectionResult,
};
use std::collections::{BTreeMap, BTreeSet};

use crate::app::ops;
use crate::app::state::{
    AppState, BootstrapData, CenterTab, CenterTabKind, ConnectionState, DEP_ORDER,
    EnvironmentUiState, HealthInfo, SettingsGroup, ShellSnapshot, ShellState, ToastKind, ToolId,
    WizardRunState,
};
use crate::features::changes::{ChangeState, ChangesMode, DiffLayout, GitAction};
use crate::features::files::{
    FileEditor, FileOpKind, FilesNavigatorMode, FilesSearchMode, WorkspaceMutation,
};
use crate::features::terminal::{
    PaneLayoutMode, PaneNode, PaneRect, SavedTerminalLocation, SavedTerminalTab,
    TERMINAL_FONT_SIZE_DEFAULT, TERMINAL_FONT_SIZE_MAX, TERMINAL_FONT_SIZE_MIN, TerminalFreeDrag,
    TerminalGroupMenu, TerminalLayoutCardDrag, TerminalResizePending, TerminalRestartPending,
    TerminalRestoreActive, TerminalSplitPending, TerminalTabMenu, WslProbeContext, WslProbeIntent,
    WslProbePending, WslProfileStatus, auto_grid_tree, auto_rect_for_index, wsl_distro_name,
};
use crate::i18n;

/// Every user/system input is reduced through this enum.
#[derive(Clone, Debug)]
pub enum Action {
    ThemeSelected(ThemeMode),
    LanguageSelected(Language),
    ResetPreferences,
    ToggleLeft,
    ToggleRight,
    ToggleBoth,
    TitleMenuToggle(crate::app::state::TitleMenu),
    TitleMenuOpen(crate::app::state::TitleMenu),
    TitleMenuHover(crate::app::state::TitleMenu),
    CloseTitleMenu,
    CenterTabAdd,
    CenterOpenTerminal,
    CenterTabSelect(String),
    CenterTabClose(String),
    CenterTabReorder {
        id: String,
        to_index: usize,
    },
    ToolbarCollapsedToggle(ToolId),
    RightMaximizeToggle,
    SettingsNavCollapsedToggle,
    SettingsSearchToggle,
    SetLeftWidth(f32),
    SetRightWidth(f32),
    PersistShell,
    SelectTool(ToolId),
    SelectGroup(SettingsGroup),
    ToggleSourceMenu(String),
    SelectSource {
        dep: String,
        mode: SourceMode,
    },
    SaveCustomPath {
        dep: String,
    },
    ResetSource(String),
    Recheck(Option<String>),
    Install(String),
    Uninstall(String),
    Cancel(String),
    RetryDep(String),
    OpenWizard,
    CloseWizard,
    CompleteWizard,
    WizardStart,
    ClearToast(u64),
    BootstrapLoaded(BootstrapData),
    BootstrapFailed(String),
    RetryBootstrap,
    PreferencesPatched {
        preferences: Preferences,
        refresh_env: bool,
    },
    PreferencesFailed(String),
    UiStateFailed(String),
    ClipboardFetch {
        silent: bool,
    },
    ClipboardLoaded(ClipboardListResponse),
    ClipboardFailed(String),
    ClipboardSearchToggle,
    ClipboardMatchCaseToggle,
    ClipboardWholeWordToggle,
    ClipboardUseRegexToggle,
    ClipboardKindMenuToggle,
    ClipboardKindSelected(Option<ClipboardKind>),
    ClipboardShowMore,
    ClipboardClearRequested,
    ClipboardClearDismissed,
    ClipboardClearConfirmed,
    ClipboardRemove(String),
    ClipboardWrite(String),
    ClipboardViewerOpen(String),
    ClipboardViewerClose,
    ClipboardEditStart(String),
    ClipboardEditSave,
    ClipboardEditCancel,
    ClipboardEditUndo,
    ClipboardActionFailed(String),
    ClipboardThumbLoaded {
        id: String,
        bytes: Vec<u8>,
    },
    ClipboardThumbFailed {
        id: String,
    },
    ClipboardImageLoaded {
        id: String,
        bytes: Vec<u8>,
    },
    ClipboardImageFailed(String),
    ClipboardImageZoomIn,
    ClipboardImageZoomOut,
    ClipboardImageZoomReset,
    WorkspaceLoaded(Option<WorkspaceMeta>),
    WorkspaceListLoaded(Vec<WorkspaceMeta>),
    WorkspaceFailed(String),
    WorkspaceOpen(String),
    WorkspaceRemoveRequested {
        id: String,
    },
    WorkspaceRemoveCancelled,
    WorkspaceRemoveConfirmed,
    WorkspaceRemoved {
        removed: bool,
        current: Option<WorkspaceMeta>,
        workspaces: Vec<WorkspaceMeta>,
    },
    WorkspaceRemoveFailed(String),
    WorkspaceRefresh,
    WorkspaceTreeFetch {
        relative_path: Option<String>,
    },
    WorkspaceTreeLoaded {
        relative_path: Option<String>,
        response: WorkspaceTreeResponse,
    },
    WorkspaceTreeFailed {
        relative_path: Option<String>,
        message: String,
    },
    WorkspaceNodeToggle(String),
    WorkspaceNodeSelect(String),
    WorkspaceNavigatorToggle,
    WorkspaceNavigatorSearchToggle,
    WorkspacePreviewToggle,
    WorkspaceWordWrapToggle,
    WorkspaceLineNumbersToggle,
    WorkspaceEditorFindToggle,
    WorkspaceEditorFindNext,
    WorkspaceEditorFontIncrease,
    WorkspaceEditorFontDecrease,
    WorkspaceHistoryBack,
    WorkspaceHistoryForward,
    WorkspaceSearchSubmitted,
    WorkspaceSearchMore,
    WorkspaceSearchCancel,
    WorkspaceSearchModeSelected(FilesSearchMode),
    WorkspaceSearchMatchCaseToggle,
    WorkspaceSearchWholeWordToggle,
    WorkspaceSearchUseRegexToggle,
    WorkspaceSearchClear,
    WorkspaceFileNameSearchLoaded {
        response: WorkspaceFileNameSearchResponse,
        generation: u64,
    },
    WorkspaceFileNameSearchMoreLoaded {
        response: WorkspaceFileNameSearchResponse,
        generation: u64,
    },
    WorkspaceContentSearchLoaded {
        response: WorkspaceSearchResponse,
        generation: u64,
    },
    WorkspaceContentSearchMoreLoaded {
        response: WorkspaceSearchResponse,
        generation: u64,
    },
    WorkspaceSearchFailed {
        message: String,
        generation: u64,
    },
    WorkspaceOpOpen(FileOpKind),
    WorkspaceOpTargetSelected(String),
    WorkspaceOpSubmit,
    WorkspaceOpCancel,
    WorkspaceOpSucceeded {
        path: Option<String>,
    },
    WorkspaceOpFailed(String),
    WorkspaceFileLoaded(WorkspaceFileDocument),
    WorkspaceFileReadFailed(String),
    WorkspaceMediaLoaded {
        path: String,
        bytes: Vec<u8>,
    },
    WorkspaceMediaFailed(String),
    WorkspaceEditorChanged,
    WorkspaceEditorSave,
    WorkspaceEditorSaved(WorkspaceFileDocument),
    WorkspaceEditorSaveFailed(String),
    WorkspaceEditorConflict(String),
    WorkspaceEditorReload,
    WorkspaceOutlineRequest(String),
    WorkspaceOutlineLoaded {
        path: String,
        items: Vec<WorkspaceOutlineItem>,
    },
    WorkspaceOutlineFailed(String),
    ChangesRefresh,
    ChangesPreviewRetry,
    ChangesPreviewToggle,
    ChangesDiffLayoutSelected(DiffLayout),
    ChangesLineNumbersToggle,
    ChangesWordWrapToggle,
    ChangesFontIncrease,
    ChangesFontDecrease,
    ChangesStatusLoaded {
        snapshot: GitSnapshot,
        generation: u64,
    },
    ChangesStatusFailed {
        message: String,
        generation: u64,
    },
    ChangesInitRepository,
    ChangesInitSucceeded {
        snapshot: GitSnapshot,
        generation: u64,
    },
    ChangesInitFailed {
        message: String,
        generation: u64,
    },
    ChangesPreviewLoaded {
        preview: WorkspaceChangePreview,
        generation: u64,
    },
    ChangesPreviewFailed {
        message: String,
        generation: u64,
    },
    ChangesNavigatorToggle,
    ChangesModeSelected(ChangesMode),
    ChangesStatusFilterToggle(ChangeState),
    ChangesNodeToggle(String),
    ChangesNodeSelect(String),
    ChangesExpandAll,
    ChangesCollapseAll,
    ChangesStageFile(String),
    ChangesUnstageFile(String),
    ChangesDiscardFileRequest(String),
    ChangesDiscardFileConfirmed,
    ChangesDiscardFileCancelled,
    ChangesStageAll,
    ChangesUnstageAll,
    ChangesDiscardAllRequest,
    ChangesDiscardAllConfirmed,
    ChangesDiscardAllCancelled,
    ChangesCommitDialogOpen,
    ChangesCommitDialogClose,
    ChangesCommitStageAllToggle,
    ChangesCommitSubmit,
    ChangesGitErrorDismiss,
    ChangesOperationSucceeded {
        snapshot: GitSnapshot,
        operation: GitAction,
        generation: u64,
    },
    ChangesOperationFailed {
        message: String,
        operation: GitAction,
        generation: u64,
    },
    TerminalEnsureSession,
    TerminalProfilesRequest,
    TerminalProfilesLoaded(Vec<String>),
    TerminalProfilesFailed(String),
    TerminalWslDetectRequested,
    TerminalWslDetected {
        generation: u64,
        result: WslDetectionResult,
    },
    TerminalWslDetectFailed {
        generation: u64,
        message: String,
    },
    TerminalWslProbeLoaded {
        request_id: u64,
        name: String,
        result: WslDetectionResult,
    },
    TerminalWslProbeFailed {
        request_id: u64,
        message: String,
    },
    TerminalWslToggleInjected {
        name: String,
        version: Option<u32>,
    },
    TerminalWslRemoveInjected(String),
    TerminalWslReset,
    TerminalNewSession,
    TerminalToggleNavigator,
    TerminalToggleSelectorMenu,
    TerminalToggleMoreMenu {
        prefix: String,
    },
    TerminalToggleAddPaneMenu {
        prefix: String,
    },
    TerminalSetAddPaneHover {
        prefix: String,
        direction: Option<String>,
        rect: Option<[f32; 4]>,
    },
    TerminalCloseAddPaneMenu,
    TerminalAddPane {
        prefix: String,
        direction: String,
    },
    TerminalOpenTabMenu {
        session_id: String,
        x: f32,
        y: f32,
    },
    TerminalCloseTabMenu,
    TerminalTogglePaneBorders,
    TerminalToggleActiveHighlight,
    TerminalToggleSearch {
        prefix: Option<String>,
    },
    TerminalCloseSearch,
    TerminalSearchQueryChanged,
    TerminalSearchStep {
        backwards: bool,
    },
    TerminalFontIncrease,
    TerminalFontDecrease,
    TerminalFontReset,
    TerminalRestartSession,
    TerminalRestartSessionAt(String),
    TerminalSelectPreferredShell(String),
    TerminalSelectPreferredWorkspace(String),
    TerminalSelectCenterShell(String),
    TerminalSelectCenterWorkspace(String),
    TerminalMoveSessionToCenter(String),
    TerminalCenterReturnToPanel(String),
    TerminalSplitSession {
        direction: String,
    },
    TerminalSplitSessionAt {
        direction: String,
        center: bool,
    },
    TerminalFocusPane {
        session_id: String,
        center: bool,
    },
    TerminalPaste {
        session_id: String,
        text: String,
        has_media: bool,
    },
    TerminalClosePane(String),
    TerminalTogglePaneMaximized(String),
    TerminalPaneLayoutMeasured {
        session_id: String,
        rect: [f32; 4],
    },
    TerminalSetLayoutMode {
        tab_id: String,
        mode: PaneLayoutMode,
    },
    TerminalAutoLayout {
        tab_id: String,
    },
    TerminalSetSplitRatio {
        tab_id: String,
        path: String,
        ratio: f32,
    },
    /// Commit an interactive layout gesture (divider/pointer release) through
    /// the same persisted UI-state channel as the other terminal preferences.
    TerminalPersistPaneLayout,
    TerminalSplitLayoutMeasured {
        tab_id: String,
        rect: [f32; 4],
    },
    TerminalFreeDragStart {
        tab_id: String,
        pane_id: String,
        edge: String,
    },
    TerminalFreeDragMove {
        dx: f32,
        dy: f32,
    },
    TerminalFreeDragEnd,
    TerminalToggleLayoutCard {
        prefix: String,
    },
    TerminalCloseLayoutCard {
        prefix: String,
    },
    TerminalLayoutCardMeasured {
        prefix: String,
        rect: [f32; 4],
    },
    TerminalLayoutCardEnterSwap,
    TerminalLayoutCardExitSwap,
    TerminalLayoutCardClick {
        pane_id: String,
    },
    TerminalLayoutCardConfirmSwap,
    TerminalLayoutCardRevertSwap,
    TerminalLayoutCardBeginLabel {
        pane_id: String,
    },
    TerminalLayoutCardCommitLabel,
    TerminalLayoutCardCancelLabel,
    TerminalLayoutCardDragStart {
        pane_id: String,
        x: f32,
        y: f32,
    },
    TerminalLayoutCardDragMove {
        x: f32,
        y: f32,
    },
    TerminalLayoutCardDragEnd {
        x: f32,
        y: f32,
    },
    TerminalCloseAll,
    TerminalCenterCreate,
    TerminalCenterReturnEntry,
    TerminalScreenFocus {
        key: String,
        focused: bool,
        clock: f64,
    },
    TerminalToggleGroup(String),
    TerminalClickGroupHeader {
        group: String,
        workspace_id: Option<String>,
    },
    TerminalClearNavigatorActiveWorkspace,
    TerminalNewSessionInGroup(Option<String>),
    TerminalOpenGroupMenu {
        group: String,
        workspace_id: Option<String>,
        anchor: String,
    },
    TerminalOpenGroupContextMenu {
        group: String,
        workspace_id: Option<String>,
        x: f32,
        y: f32,
    },
    TerminalCloseGroupMenu,
    TerminalGroupMenuDefaultHover(bool),
    TerminalGroupMenuDefaultLeave {
        due: f64,
    },
    TerminalGroupMenuDefaultHideDue {
        clock: f64,
    },
    TerminalSelectGroupDefaultProfile {
        workspace_id: Option<String>,
        profile: String,
    },
    TerminalCloseGroup(Option<String>),
    TerminalBeginRename(String),
    TerminalRenameSubmit,
    TerminalRenameCancel,
    TerminalSelectSession(String),
    TerminalCloseSession(String),
    TerminalSessionCreated(TerminalSessionInfo),
    TerminalCreateFailed(String),
    TerminalPoll,
    TerminalSnapshotLoaded(TerminalSnapshot),
    TerminalSnapshotFailed(String),
    TerminalInputSubmit,
    TerminalCenterInputSubmit,
    TerminalInputSent,
    TerminalInputFailed(String),
    TerminalKill,
    TerminalKillAt(String),
    TerminalKillResult {
        session_id: String,
        ok: bool,
    },
    TerminalKillFailed {
        session_id: String,
        message: String,
    },
    TerminalViewportResized {
        cols: u16,
        rows: u16,
    },
    TerminalLayoutMeasured {
        rect: [f32; 4],
    },
    TerminalResizeResult {
        session_id: String,
        cols: u16,
        rows: u16,
        ok: bool,
    },
    TerminalResizeFailed {
        session_id: String,
        message: String,
    },
    SysmonCollapsedToggle,
    SysmonPoll,
    SysmonLoaded(SystemSnapshot),
    SysmonFailed(String),
    EnvLoaded(EnvStatusResponse),
    EnvFailed(String),
    EnvStatusChanged {
        deps: Vec<adlo_protocol::EnvDepStatus>,
        tasks: Vec<EnvTask>,
    },
    EnvTaskUpdated(EnvTask),
    WizardDoneResult(WizardState),
    WizardFailed(String),
    RequestFailed {
        dep: Option<String>,
        message: String,
    },
    ServerEvent(EventEnvelope),
    WsConnected(bool),
}

/// Side effects returned by the pure reducer and executed outside `view`.
#[derive(Clone, Debug)]
pub enum Effect {
    Bootstrap,
    FetchEnv,
    PatchPreferences {
        patch: PreferencesPatch,
        refresh_env: bool,
    },
    PersistUiState(UiState),
    FetchClipboard {
        silent: bool,
    },
    ClipboardRemove(String),
    ClipboardClear,
    ClipboardWrite(String),
    ClipboardUpdate {
        id: String,
        content: String,
    },
    FetchClipboardThumb(String),
    FetchClipboardImage(String),
    FetchSysmon,
    FetchWorkspace,
    WorkspaceOpen(String),
    WorkspaceRemove(String),
    WorkspaceTree {
        relative_path: Option<String>,
    },
    WorkspaceRead(String),
    WorkspaceMedia(String),
    WorkspaceSearch {
        request: WorkspaceFileSearchRequest,
        mode: FilesSearchMode,
        generation: u64,
    },
    WorkspaceMutation(WorkspaceMutation),
    WorkspaceOutline(String),
    ChangesStatus {
        workspace_path: String,
        generation: u64,
    },
    ChangesInit {
        workspace_path: String,
        generation: u64,
    },
    ChangesPreview {
        workspace_path: String,
        relative_path: String,
        generation: u64,
    },
    ChangesGit {
        workspace_path: String,
        action: GitAction,
        generation: u64,
    },
    TerminalProfiles,
    TerminalWslDetect {
        generation: u64,
    },
    TerminalWslProbe {
        request_id: u64,
        name: String,
    },
    TerminalCreate {
        shell: Option<String>,
        cwd: Option<String>,
        cols: u16,
        rows: u16,
    },
    TerminalInput {
        session_id: String,
        data: String,
    },
    TerminalSnapshot {
        session_id: String,
    },
    TerminalKill {
        session_id: String,
    },
    TerminalResize {
        session_id: String,
        cols: u16,
        rows: u16,
    },
    WorkspaceSaveFile {
        relative_path: String,
        content: String,
        expected_modified_at: i64,
    },
    SelectSource {
        dep: String,
        mode: SourceMode,
    },
    SetCustomPath {
        dep: String,
        path: String,
    },
    Recheck {
        dep: Option<String>,
    },
    Install(String),
    Uninstall(String),
    Cancel(String),
    WizardDone(WizardDoneAction),
}

fn toast(state: &mut AppState, kind: ToastKind, text: impl Into<String>) {
    state.push_toast(kind, text);
}

fn preferences_patch(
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
fn persist_ui(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    state.ui_state_revision = state.ui_state_revision.wrapping_add(1);
    let mut snapshot = state.shell.snapshot();
    snapshot.clipboard_scroll_y = state.clipboard.scroll_y;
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
    })]
}

/// Start a real Git status request for the current workspace. Returns `None`
/// when there is no workspace, the server is offline, or an init request owns
/// the current generation. The caller pushes the effect into its result.
fn begin_changes_refresh(state: &mut AppState) -> Option<Effect> {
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

fn begin_changes_preview(state: &mut AppState, keep_existing: bool) -> Option<Effect> {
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

fn begin_changes_git(state: &mut AppState, action: GitAction) -> Vec<Effect> {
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

fn finish_terminal_rename(state: &mut AppState, commit: bool) {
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

fn recompute_center_chooser(state: &mut AppState) {
    state.terminal.center_chooser_open = state
        .shell
        .active_center_tab()
        .is_some_and(|tab| tab.kind == CenterTabKind::Terminal && tab.ref_id.is_none());
}

fn submit_terminal_input(state: &mut AppState, center: bool) -> Vec<Effect> {
    if state.terminal.sending {
        return Vec::new();
    }
    let session_id = if center {
        crate::features::terminal::center_session_id(&state.shell).and_then(|root| {
            let pane = state.terminal.active_pane_for_tab(root);
            state.terminal.is_center_session(&pane).then_some(pane)
        })
    } else {
        state.terminal.session_id().map(ToOwned::to_owned)
    };
    let Some(session_id) = session_id else {
        return Vec::new();
    };
    if state.base_url.is_none() {
        state.terminal.error = Some(i18n::t(state.language, "workspace.offline").to_string());
        return Vec::new();
    }
    let running = state
        .terminal
        .sessions
        .iter()
        .find(|session| session.session_id == session_id)
        .map(|session| {
            state
                .terminal
                .snapshots
                .get(&session_id)
                .map(|snapshot| snapshot.running)
                .unwrap_or(session.running)
        })
        .unwrap_or(false);
    if !running {
        return Vec::new();
    }
    let text = if center {
        state.terminal.center_input.text.clone()
    } else {
        state.terminal.input.text.clone()
    };
    let data = format!("{text}\r");
    state.terminal.pending_input = Some(data.clone());
    state.terminal.pending_input_center = center;
    if center {
        state.terminal.center_input = rune::TextEdit::default();
    } else {
        state.terminal.input = rune::TextEdit::default();
    }
    state.terminal.sending = true;
    state.terminal.error = None;
    vec![Effect::TerminalInput { session_id, data }]
}

fn visible_terminal_session_id(state: &AppState) -> Option<String> {
    let host = crate::features::terminal::view::active_host(state)?;
    crate::features::terminal::view::host_session(state, host)
        .map(|session| session.session_id.clone())
}

fn terminal_host_tab_id(state: &AppState, host: &str) -> Option<String> {
    if host == "center-terminal" {
        crate::features::terminal::center_session_id(&state.shell)
            .map(|root| state.terminal.tab_id_for_session(root))
    } else {
        state
            .terminal
            .active_session()
            .map(|session| state.terminal.tab_id_for_session(&session.session_id))
    }
}

fn begin_terminal_split(state: &mut AppState, direction: &str) -> Vec<Effect> {
    let Some(host) = crate::features::terminal::view::active_host(state) else {
        return Vec::new();
    };
    begin_terminal_split_at(state, host, direction)
}

fn begin_terminal_split_at(state: &mut AppState, host: &str, direction: &str) -> Vec<Effect> {
    if state.terminal.creating || !matches!(direction, "up" | "down" | "left" | "right") {
        return Vec::new();
    }
    if !matches!(host, "center-terminal" | "terminal") {
        return Vec::new();
    }
    let Some(session) = crate::features::terminal::view::host_session(state, host).cloned() else {
        return Vec::new();
    };
    let horizontal = matches!(direction, "left" | "right");
    let rect = state
        .terminal
        .pane_rects
        .get(&session.session_id)
        .copied()
        .or(state.terminal.viewport_rect);
    if let Some(rect) = rect {
        let too_small = if horizontal {
            rect[2] < 120.0
        } else {
            rect[3] < 100.0
        };
        if too_small {
            toast(
                state,
                ToastKind::Warning,
                i18n::t(state.language, "terminal.splitTooSmall").to_string(),
            );
            return Vec::new();
        }
    }
    if let Some(name) = wsl_distro_name(&session.shell) {
        if !state.terminal.wsl_entry_is_active(name) {
            return report_wsl_missing(state, name, WslProbeContext::Open);
        }
    }
    if state.base_url.is_none() {
        state.terminal.error = Some(i18n::t(state.language, "terminal.offline").to_string());
        return Vec::new();
    }
    let tab_id = state.terminal.tab_id_for_session(&session.session_id);
    state.terminal.creating = true;
    state.terminal.center_create_pending = false;
    state.terminal.center_create_tab_id = None;
    state.terminal.split_pending = Some(TerminalSplitPending {
        tab_id,
        host: host.to_string(),
        active_pane: session.session_id.clone(),
        direction: direction.to_string(),
    });
    state.terminal.error = None;
    state.terminal.next_poll_at = None;
    state.terminal.auto_started = true;
    state.terminal.selector_menu_open = false;
    state.terminal.close_more_menu();
    state.terminal.close_group_menu();
    state.terminal.close_search();
    vec![Effect::TerminalCreate {
        shell: Some(session.shell),
        cwd: Some(session.cwd),
        cols: 48,
        rows: 32,
    }]
}

fn queue_pane_resize(state: &mut AppState, session_id: &str, cols: u16, rows: u16) -> Vec<Effect> {
    let cols = cols.clamp(20, 300);
    let rows = rows.clamp(4, 120);
    if state.base_url.is_none() {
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
    let running = state
        .terminal
        .snapshots
        .get(session_id)
        .map(|snapshot| snapshot.running)
        .unwrap_or(session.running);
    if !running || (session.cols == cols && session.rows == rows) {
        return Vec::new();
    }
    if state
        .terminal
        .pane_resize_pending
        .get(session_id)
        .is_some_and(|pending| pending.cols == cols && pending.rows == rows)
    {
        return Vec::new();
    }
    state.terminal.pane_resize_pending.insert(
        session_id.to_string(),
        TerminalResizePending {
            session_id: session_id.to_string(),
            cols,
            rows,
        },
    );
    vec![Effect::TerminalResize {
        session_id: session_id.to_string(),
        cols,
        rows,
    }]
}

fn kill_terminal_session(state: &mut AppState, session_id: Option<String>) -> Vec<Effect> {
    let Some(session_id) = session_id else {
        return Vec::new();
    };
    if state.base_url.is_none() {
        state.terminal.error = Some(i18n::t(state.language, "workspace.offline").to_string());
        return Vec::new();
    }
    state.terminal.error = None;
    vec![Effect::TerminalKill { session_id }]
}

fn remove_center_tab(state: &mut AppState, id: &str) -> Option<CenterTab> {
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

fn fallback_panel_active(state: &mut AppState) {
    let next = state
        .terminal
        .panel_sessions()
        .last()
        .map(|session| session.session_id.clone());
    state.terminal.active_session_id = next;
}

fn drag_free_rect(
    start: PaneRect,
    edge: &str,
    dx: f32,
    dy: f32,
    min_w: f32,
    min_h: f32,
) -> PaneRect {
    let mut x = start.x;
    let mut y = start.y;
    let mut w = start.w;
    let mut h = start.h;
    if edge == "move" {
        x += dx;
        y += dy;
    } else {
        if edge.contains('e') {
            w += dx;
        }
        if edge.contains('w') {
            x += dx;
            w -= dx;
        }
        if edge.contains('s') {
            h += dy;
        }
        if edge.contains('n') {
            y += dy;
            h -= dy;
        }
        if w < min_w {
            if edge.contains('w') {
                x = start.x + start.w - min_w;
            }
            w = min_w;
        }
        if h < min_h {
            if edge.contains('n') {
                y = start.y + start.h - min_h;
            }
            h = min_h;
        }
    }
    w = w.clamp(min_w, 1.0);
    h = h.clamp(min_h, 1.0);
    PaneRect {
        x: x.clamp(0.0, 1.0 - w),
        y: y.clamp(0.0, 1.0 - h),
        w,
        h,
    }
}

fn clamp_pane_label(value: &str) -> String {
    value.chars().next().map(String::from).unwrap_or_default()
}

fn layout_card_active(state: &AppState) -> Option<(String, String)> {
    let host = crate::features::terminal::view::active_host(state)?;
    if !state.terminal.layout_card.is_open(host) {
        return None;
    }
    let tab_id = terminal_host_tab_id(state, host)?;
    Some((host.to_string(), tab_id))
}

fn layout_card_target(
    state: &AppState,
    tab_id: &str,
    pointer: [f32; 2],
    exclude: Option<&str>,
) -> Option<String> {
    let rect = state.terminal.layout_card.rect?;
    if rect[2] <= 1.0 || rect[3] <= 1.0 {
        return None;
    }
    if rect[2] <= 2.0 || rect[3] <= 2.0 {
        return None;
    }
    let nx = (pointer[0] - rect[0] - 1.0) / (rect[2] - 2.0);
    let ny = (pointer[1] - rect[1] - 1.0) / (rect[3] - 2.0);
    if !(0.0..=1.0).contains(&nx) || !(0.0..=1.0).contains(&ny) {
        return None;
    }
    let layout = state
        .terminal
        .tab_layouts
        .get(tab_id)
        .cloned()
        .or_else(|| {
            state
                .terminal
                .pane_ids(tab_id)
                .first()
                .cloned()
                .map(PaneNode::Leaf)
        })?;
    let mut rects = Vec::new();
    layout.rects(PaneRect::FULL, &mut rects);
    rects
        .into_iter()
        .rev()
        .find(|(pane, rect)| {
            exclude != Some(pane.as_str())
                && nx >= rect.x
                && nx <= rect.x + rect.w
                && ny >= rect.y
                && ny <= rect.y + rect.h
        })
        .map(|(pane, _)| pane)
}

fn swap_card_panes(state: &mut AppState, tab_id: &str, a: &str, b: &str) -> bool {
    if !state.terminal.swap_panes(tab_id, a, b) {
        return false;
    }
    state
        .terminal
        .layout_card
        .history
        .push((a.to_string(), b.to_string()));
    true
}

/// Commit an in-progress tile label before the card loses focus or closes.
fn commit_layout_card_label(state: &mut AppState) {
    let Some(pane_id) = state.terminal.layout_card.editing.take() else {
        return;
    };
    let label = clamp_pane_label(&state.terminal.layout_card.label.text);
    state.terminal.layout_card.label = rune::TextEdit::default();
    if !state
        .terminal
        .sessions
        .iter()
        .any(|session| session.session_id == pane_id)
    {
        return;
    }
    if label.is_empty() {
        state.terminal.pane_labels.remove(&pane_id);
    } else {
        state.terminal.pane_labels.insert(pane_id, label);
    }
}

fn cancel_wsl_probe(state: &mut AppState) {
    state.terminal.wsl_probe = None;
    state.terminal.wsl_probe_serial = state.terminal.wsl_probe_serial.wrapping_add(1);
}

fn start_wsl_probe(
    state: &mut AppState,
    name: &str,
    context: WslProbeContext,
    intent: WslProbeIntent,
) -> Vec<Effect> {
    if state.base_url.is_none() {
        toast(
            state,
            ToastKind::Error,
            i18n::t(state.language, "terminal.wsl.probeFailed").to_string(),
        );
        return Vec::new();
    }
    state.terminal.wsl_probe_serial = state.terminal.wsl_probe_serial.wrapping_add(1);
    let request_id = state.terminal.wsl_probe_serial;
    state.terminal.wsl_probe = Some(WslProbePending {
        request_id,
        profile: format!("wsl:{name}"),
        name: name.to_string(),
        context,
        intent,
    });
    vec![Effect::TerminalWslProbe {
        request_id,
        name: name.to_string(),
    }]
}

fn report_wsl_missing(state: &mut AppState, name: &str, context: WslProbeContext) -> Vec<Effect> {
    let status = state
        .terminal
        .wsl_entry(name)
        .map(|entry| entry.status)
        .filter(|status| *status != WslProfileStatus::Active)
        .unwrap_or(match context {
            WslProbeContext::Select => WslProfileStatus::Deleted,
            WslProbeContext::Open => WslProfileStatus::Invalid,
        });
    state.terminal.mark_wsl_profile_unavailable(name, status);
    let language = state.language;
    let reason = i18n::t(
        language,
        match status {
            WslProfileStatus::Deleted => "terminal.wsl.reasonDeleted",
            _ => "terminal.wsl.reasonInvalid",
        },
    );
    let (title_key, detail_key) = match context {
        WslProbeContext::Select => (
            "terminal.wsl.selectGoneTitle",
            "terminal.wsl.selectGoneDetail",
        ),
        WslProbeContext::Open => ("terminal.wsl.openGoneTitle", "terminal.wsl.openGoneDetail"),
    };
    let title = i18n::format_t(language, title_key, &[("name", name), ("reason", reason)]);
    let detail = i18n::format_t(language, detail_key, &[("name", name), ("reason", reason)]);
    toast(state, ToastKind::Warning, format!("{title}\n{detail}"));
    persist_ui(state)
}

fn commit_terminal_create_with_shell(
    state: &mut AppState,
    workspace_id: Option<&str>,
    fallback_current: bool,
    shell: Option<String>,
    center: bool,
) -> Vec<Effect> {
    state.terminal.creating = true;
    state.terminal.center_create_pending = center;
    state.terminal.loading = true;
    state.terminal.error = None;
    state.terminal.next_poll_at = None;
    let cwd = workspace_id
        .and_then(|id| {
            state
                .files
                .workspaces
                .iter()
                .find(|workspace| workspace.id == id)
        })
        .or({
            if fallback_current {
                state.files.current.as_ref()
            } else {
                None
            }
        })
        .map(|workspace| workspace.root_path.clone());
    vec![Effect::TerminalCreate {
        shell,
        cwd,
        cols: 48,
        rows: 32,
    }]
}

fn begin_terminal_create(state: &mut AppState) -> Vec<Effect> {
    finish_terminal_rename(state, true);
    let preferred_workspace = state.terminal.preferred_workspace.clone();
    begin_terminal_create_target(state, preferred_workspace.as_deref(), true)
}

fn begin_terminal_create_target(
    state: &mut AppState,
    workspace_id: Option<&str>,
    fallback_current: bool,
) -> Vec<Effect> {
    let shell = state.terminal.preferred_shell.clone();
    begin_terminal_create_target_with_shell(state, workspace_id, fallback_current, shell, false)
}

fn begin_terminal_create_target_with_shell(
    state: &mut AppState,
    workspace_id: Option<&str>,
    fallback_current: bool,
    shell: Option<String>,
    center: bool,
) -> Vec<Effect> {
    finish_terminal_rename(state, true);
    if state.terminal.creating {
        return Vec::new();
    }
    state.terminal.selector_menu_open = false;
    state.terminal.close_more_menu();
    state.terminal.close_group_menu();
    state.terminal.close_search();
    state.terminal.auto_started = true;
    state.terminal.center_create_tab_id = if center {
        state
            .shell
            .active_center_tab()
            .filter(|tab| tab.kind == CenterTabKind::Terminal && tab.ref_id.is_none())
            .map(|tab| tab.id.clone())
    } else {
        None
    };
    if state.base_url.is_none() {
        state.terminal.error = Some(i18n::t(state.language, "terminal.offline").to_string());
        return Vec::new();
    }
    if let Some(name) = shell
        .as_deref()
        .and_then(wsl_distro_name)
        .map(str::to_owned)
    {
        if !state.terminal.wsl_entry_is_active(&name) {
            return report_wsl_missing(state, &name, WslProbeContext::Open);
        }
        return start_wsl_probe(
            state,
            &name,
            WslProbeContext::Open,
            WslProbeIntent::Create {
                workspace_id: workspace_id.map(str::to_owned),
                fallback_current,
                shell: shell.clone(),
                center,
            },
        );
    }
    cancel_wsl_probe(state);
    commit_terminal_create_with_shell(state, workspace_id, fallback_current, shell, center)
}

fn restart_terminal_session_now(
    state: &mut AppState,
    session_id: &str,
    center: bool,
) -> Vec<Effect> {
    if state.terminal.creating || state.base_url.is_none() {
        return Vec::new();
    }
    let Some(active) = state
        .terminal
        .sessions
        .iter()
        .find(|session| session.session_id == session_id)
        .cloned()
    else {
        return Vec::new();
    };
    let was_running = state
        .terminal
        .snapshots
        .get(&active.session_id)
        .map(|snapshot| snapshot.running)
        .unwrap_or(active.running);
    let title = state
        .terminal
        .session_titles
        .get(&active.session_id)
        .cloned();
    state.terminal.restarting = Some(TerminalRestartPending {
        old_session_id: active.session_id.clone(),
        title,
        center,
    });
    state.terminal.center_create_pending = false;
    state.terminal.center_create_tab_id = None;
    state.terminal.discard_next_create = false;
    state.terminal.snapshots.remove(&active.session_id);
    if let Some(session) = state
        .terminal
        .sessions
        .iter_mut()
        .find(|session| session.session_id == active.session_id)
    {
        session.running = false;
        session.exit_code = None;
    }
    if state
        .terminal
        .resize_pending
        .as_ref()
        .is_some_and(|pending| pending.session_id == active.session_id)
    {
        state.terminal.resize_pending = None;
    }
    state.terminal.creating = true;
    state.terminal.loading = true;
    state.terminal.error = None;
    if center {
        state.terminal.center_input = rune::TextEdit::default();
    } else {
        state.terminal.input = rune::TextEdit::default();
    }
    state.terminal.pending_input = None;
    state.terminal.sending = false;
    state.terminal.next_poll_at = None;
    let mut effects = Vec::new();
    if was_running {
        effects.push(Effect::TerminalKill {
            session_id: active.session_id.clone(),
        });
    }
    effects.push(Effect::TerminalCreate {
        shell: Some(active.shell),
        cwd: Some(active.cwd),
        cols: 48,
        rows: 32,
    });
    effects
}

fn restart_terminal_host(state: &mut AppState, host: &str) -> Vec<Effect> {
    finish_terminal_rename(state, true);
    if state.terminal.creating {
        return Vec::new();
    }
    let center = host == "center-terminal";
    let Some(active) = crate::features::terminal::view::host_session(state, host).cloned() else {
        return Vec::new();
    };
    state.terminal.close_more_menu();
    state.terminal.close_group_menu();
    state.terminal.close_tab_menu();
    state.terminal.close_search();
    state.terminal.selector_menu_open = false;
    if state.base_url.is_none() {
        state.terminal.error = Some(i18n::t(state.language, "workspace.offline").to_string());
        return Vec::new();
    }
    restart_terminal_session_at(state, &active.session_id, center)
}

fn restart_terminal_session_at(
    state: &mut AppState,
    session_id: &str,
    center: bool,
) -> Vec<Effect> {
    if state.terminal.creating || state.base_url.is_none() {
        return Vec::new();
    }
    let Some(active) = state
        .terminal
        .sessions
        .iter()
        .find(|session| session.session_id == session_id)
        .cloned()
    else {
        return Vec::new();
    };
    if let Some(name) = wsl_distro_name(&active.shell).map(str::to_owned) {
        if !state.terminal.wsl_entry_is_active(&name) {
            return report_wsl_missing(state, &name, WslProbeContext::Open);
        }
        return start_wsl_probe(
            state,
            &name,
            WslProbeContext::Open,
            WslProbeIntent::Restart {
                session_id: active.session_id,
                center,
            },
        );
    }
    cancel_wsl_probe(state);
    restart_terminal_session_now(state, session_id, center)
}

fn saved_terminal_tab_is_restorable(state: &AppState, tab: &SavedTerminalTab) -> bool {
    tab.panes.iter().all(|pane| {
        if let Some(name) = wsl_distro_name(&pane.shell) {
            state.terminal.wsl_entry_is_active(name)
        } else {
            state.terminal.saved_profile_available(&pane.shell)
        }
    })
}

fn create_next_saved_terminal_pane(state: &mut AppState) -> Vec<Effect> {
    let Some(active) = state.terminal.restore_active.as_ref() else {
        return Vec::new();
    };
    let Some(pane) = active.tab.panes.get(active.next) else {
        let Some(active) = state.terminal.restore_active.take() else {
            return Vec::new();
        };
        if !active.created.is_empty() {
            commit_restored_terminal_tab(state, &active.tab, &active.created);
        }
        return continue_saved_terminal_restore_queue(state);
    };
    state.terminal.creating = true;
    state.terminal.loading = true;
    state.terminal.error = None;
    state.terminal.next_poll_at = None;
    vec![Effect::TerminalCreate {
        shell: Some(pane.shell.clone()),
        cwd: (!pane.cwd.is_empty()).then(|| pane.cwd.clone()),
        cols: 48,
        rows: 32,
    }]
}

fn continue_saved_terminal_restore_queue(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    if state.terminal.restore_active.is_some() {
        return create_next_saved_terminal_pane(state);
    }
    while let Some(tab) = state.terminal.restore_queue.pop_front() {
        if !saved_terminal_tab_is_restorable(state, &tab) {
            continue;
        }
        state.terminal.restore_active = Some(TerminalRestoreActive {
            tab,
            created: Vec::new(),
            next: 0,
        });
        return create_next_saved_terminal_pane(state);
    }
    state.terminal.creating = false;
    state.terminal.loading = state.terminal.active_session().is_some()
        && state.terminal.active_snapshot().is_none()
        && state.terminal.running();
    state.terminal.auto_started =
        state.terminal.auto_started || state.terminal.has_panel_sessions();
    if state.terminal.active_session_id.is_none() {
        state.terminal.active_session_id = state
            .terminal
            .sessions
            .iter()
            .find(|session| !state.terminal.is_center_session(&session.session_id))
            .map(|session| session.session_id.clone());
    }
    if state.terminal.sessions.is_empty() {
        state.terminal.saved_pane_layouts.clear();
    }
    state.terminal.saved_tabs.clear();
    state.terminal.saved_active_panel_root = None;
    state.terminal.saved_active_center_root = None;
    state.terminal.restore_target_panel = None;
    state.terminal.restore_target_center = None;
    recompute_center_chooser(state);
    persist_ui(state)
}

fn begin_saved_terminal_restore(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none()
        || state.terminal.restore_active.is_some()
        || state.terminal.restore_queue.is_empty()
        || !state.terminal.sessions.is_empty()
    {
        return Vec::new();
    }
    state.terminal.auto_started = true;
    state.terminal.creating = false;
    state.terminal.loading = false;
    continue_saved_terminal_restore_queue(state)
}

fn advance_restored_terminal_tab(state: &mut AppState, session_id: &str) -> Vec<Effect> {
    let Some(mut active) = state.terminal.restore_active.take() else {
        return Vec::new();
    };
    active.created.push(session_id.to_string());
    active.next += 1;
    if active.next < active.tab.panes.len() {
        state.terminal.restore_active = Some(active);
        state.terminal.creating = false;
        return create_next_saved_terminal_pane(state);
    }
    commit_restored_terminal_tab(state, &active.tab, &active.created);
    continue_saved_terminal_restore_queue(state)
}

fn commit_restored_terminal_tab(state: &mut AppState, tab: &SavedTerminalTab, created: &[String]) {
    let Some(root_new) = created.first().cloned() else {
        return;
    };
    let mapping: BTreeMap<String, String> = tab
        .panes
        .iter()
        .zip(created.iter())
        .map(|(pane, new_id)| (pane.id.clone(), new_id.clone()))
        .collect();
    let panes = created.to_vec();
    if panes.len() > 1 {
        state
            .terminal
            .tab_panes
            .insert(root_new.clone(), panes.clone());
    }
    let active_new = tab
        .active_pane
        .as_ref()
        .and_then(|old| mapping.get(old))
        .cloned()
        .unwrap_or_else(|| root_new.clone());
    if panes.len() > 1 || active_new != root_new {
        state
            .terminal
            .pane_active
            .insert(root_new.clone(), active_new);
    }

    let saved_layout = state.terminal.saved_pane_layouts.get(&tab.root_id).cloned();
    let mode = saved_layout
        .as_ref()
        .map(|layout| layout.mode)
        .unwrap_or(PaneLayoutMode::Equal);
    let mut tree = saved_layout
        .as_ref()
        .and_then(|layout| layout.tree.clone())
        .or_else(|| auto_grid_tree(&panes));
    if let Some(candidate) = tree.as_mut() {
        candidate.remap_leaves(&mapping);
    }
    let pane_set: BTreeSet<String> = panes.iter().cloned().collect();
    if let Some(candidate) = tree.as_ref() {
        let mut rects = Vec::new();
        candidate.rects(PaneRect::FULL, &mut rects);
        let saved_panes: BTreeSet<String> = rects.into_iter().map(|(pane, _)| pane).collect();
        if saved_panes != pane_set {
            tree = auto_grid_tree(&panes);
        }
    }
    if let Some(tree) = tree {
        state.terminal.tab_layouts.insert(root_new.clone(), tree);
    }
    state
        .terminal
        .tab_layout_modes
        .insert(root_new.clone(), mode);
    if mode == PaneLayoutMode::Free {
        let rects = panes
            .iter()
            .enumerate()
            .map(|(index, new_id)| {
                let old_id = &tab.panes[index].id;
                let rect = saved_layout
                    .as_ref()
                    .and_then(|layout| layout.free_rects.get(old_id))
                    .copied()
                    .unwrap_or_else(|| auto_rect_for_index(index, panes.len()));
                (new_id.clone(), rect)
            })
            .collect();
        state
            .terminal
            .free_pane_rects
            .insert(root_new.clone(), rects);
    } else {
        state.terminal.free_pane_rects.remove(&root_new);
    }

    for (index, pane) in tab.panes.iter().enumerate() {
        let Some(new_id) = created.get(index) else {
            continue;
        };
        if let Some(title) = pane.title.as_ref().filter(|title| !title.trim().is_empty()) {
            state
                .terminal
                .session_titles
                .insert(new_id.clone(), title.clone());
        }
        if let Some(label) = pane.label.as_ref().filter(|label| !label.is_empty()) {
            state
                .terminal
                .pane_labels
                .insert(new_id.clone(), label.clone());
        }
        if let Some(color) = pane.color {
            state.terminal.pane_colors.insert(new_id.clone(), color);
        } else {
            state.terminal.ensure_pane_color(&root_new, new_id);
        }
    }
    state.terminal.layout_card.panes_changed();

    match tab.location {
        SavedTerminalLocation::Panel => {
            for new_id in created {
                state.terminal.center_sessions.remove(new_id);
            }
            if state.terminal.restore_target_panel.as_deref() == Some(tab.root_id.as_str())
                || state.terminal.active_session_id.is_none()
            {
                state.terminal.active_session_id = Some(root_new.clone());
            }
        }
        SavedTerminalLocation::Center => {
            for new_id in created {
                state.terminal.center_sessions.insert(new_id.clone());
            }
            let base = format!("center-terminal-{root_new}");
            let mut id = base.clone();
            let mut suffix = 2;
            while state.shell.center_tabs.iter().any(|tab| tab.id == id) {
                id = format!("{base}-{suffix}");
                suffix += 1;
            }
            state.shell.center_tabs.push(CenterTab {
                id: id.clone(),
                kind: CenterTabKind::Terminal,
                ref_id: Some(root_new.clone()),
            });
            if state.terminal.restore_target_center.as_deref() == Some(tab.root_id.as_str()) {
                state.shell.center_active_tab_id = Some(id);
            }
            recompute_center_chooser(state);
        }
    }
}

fn abort_saved_terminal_restore(state: &mut AppState) -> Vec<Effect> {
    let Some(active) = state.terminal.restore_active.take() else {
        return Vec::new();
    };
    let mut effects = Vec::new();
    for session_id in &active.created {
        if let Some(index) = state
            .terminal
            .sessions
            .iter()
            .position(|session| &session.session_id == session_id)
        {
            state.terminal.sessions.remove(index);
        }
        state.terminal.snapshots.remove(session_id);
        if state.base_url.is_some() {
            effects.push(Effect::TerminalKill {
                session_id: session_id.clone(),
            });
        }
    }
    state.terminal.restore_queue.clear();
    state.terminal.creating = false;
    state.terminal.loading = false;
    state.terminal.auto_started = true;
    state.terminal.restore_target_panel = None;
    state.terminal.restore_target_center = None;
    state.terminal.saved_tabs.clear();
    state.terminal.saved_active_panel_root = None;
    state.terminal.saved_active_center_root = None;
    if state.terminal.sessions.is_empty() {
        state.terminal.saved_pane_layouts.clear();
    }
    recompute_center_chooser(state);
    effects.extend(persist_ui(state));
    effects
}

fn apply_group_default_profile(
    state: &mut AppState,
    workspace_id: Option<&str>,
    shell: &str,
) -> Vec<Effect> {
    if let Some(id) = workspace_id {
        if crate::features::terminal::view::workspace_by_id(state, id).is_none() {
            return Vec::new();
        }
    }
    if !state.terminal.profile_available(shell) {
        return Vec::new();
    }
    match workspace_id {
        Some(id) => {
            state
                .terminal
                .workspace_default_profiles
                .insert(id.to_string(), shell.to_string());
        }
        None => state.terminal.default_terminal_profile = Some(shell.to_string()),
    }
    state.terminal.close_group_menu();
    persist_ui(state)
}

fn handle_wsl_probe_result(
    state: &mut AppState,
    request_id: u64,
    name: &str,
    result: Result<WslDetectionResult, String>,
) -> Vec<Effect> {
    let pending = state.terminal.wsl_probe.as_ref();
    if pending.is_none_or(|pending| pending.request_id != request_id || pending.name != name) {
        return Vec::new();
    }
    let Some(pending) = state.terminal.wsl_probe.take() else {
        return Vec::new();
    };
    let language = state.language;
    let result = match result {
        Ok(result) => result,
        Err(_) => {
            toast(
                state,
                ToastKind::Error,
                i18n::t(language, "terminal.wsl.probeFailed").to_string(),
            );
            return Vec::new();
        }
    };
    if !result.supported {
        toast(
            state,
            ToastKind::Error,
            i18n::t(language, "terminal.wsl.probeFailed").to_string(),
        );
        return Vec::new();
    }
    if !state.terminal.wsl_entry_is_active(name) {
        return Vec::new();
    }
    if !result.distros.iter().any(|distro| distro.name == name) {
        return report_wsl_missing(state, name, pending.context);
    }
    match pending.intent {
        WslProbeIntent::SelectPreferred { shell } => {
            if !state.terminal.profile_available(&shell) {
                return Vec::new();
            }
            state.terminal.preferred_shell = Some(shell);
            state.terminal.selector_menu_open = false;
            persist_ui(state)
        }
        WslProbeIntent::SelectCenterPreferred { shell } => {
            if !state.terminal.profile_available(&shell) {
                return Vec::new();
            }
            state.terminal.center_terminal_profile = Some(shell);
            state.terminal.selector_menu_open = false;
            persist_ui(state)
        }
        WslProbeIntent::Create {
            workspace_id,
            fallback_current,
            shell,
            center,
        } => {
            if state.terminal.creating {
                return Vec::new();
            }
            commit_terminal_create_with_shell(
                state,
                workspace_id.as_deref(),
                fallback_current,
                shell,
                center,
            )
        }
        WslProbeIntent::SetDefaultProfile {
            workspace_id,
            shell,
        } => apply_group_default_profile(state, workspace_id.as_deref(), &shell),
        WslProbeIntent::Restart { session_id, center } => {
            restart_terminal_session_now(state, &session_id, center)
        }
    }
}

/// Request a resize for the active session when the visible terminal host has
/// measured a different grid size. A pending request with the same target is
/// not retried until its result arrives.
fn terminal_resize_effect(state: &mut AppState) -> Vec<Effect> {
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

/// Recompute the measured grid after a font-size change and sync the active
/// PTY when the visible host is already known. The layout rect stays fixed;
/// only the cell metrics change.
fn reflow_terminal_after_font_change(state: &mut AppState) -> Vec<Effect> {
    if let Some(host) = crate::features::terminal::view::active_host(state) {
        if let Some(tab_id) = terminal_host_tab_id(state, host) {
            let panes = state.terminal.pane_ids(&tab_id);
            if panes.len() > 1 {
                let font_size = state.terminal.display.font_size;
                let rects: Vec<(String, [f32; 4])> = panes
                    .iter()
                    .filter_map(|pane| {
                        state
                            .terminal
                            .pane_rects
                            .get(pane)
                            .map(|rect| (pane.clone(), *rect))
                    })
                    .collect();
                let mut effects = Vec::new();
                for (pane, rect) in rects {
                    let (cols, rows) =
                        crate::features::terminal::view::grid_for_rect_with_font(rect, font_size);
                    state
                        .terminal
                        .pane_viewports
                        .insert(pane.clone(), (cols, rows));
                    effects.extend(queue_pane_resize(state, &pane, cols, rows));
                }
                return effects;
            }
        }
    }
    if let Some(rect) = state.terminal.viewport_rect {
        let (cols, rows) = crate::features::terminal::view::grid_for_rect_with_font(
            rect,
            state.terminal.display.font_size,
        );
        state.terminal.viewport = Some((cols, rows));
    }
    terminal_resize_effect(state)
}

fn clipboard_thumb_effects(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    let ids: Vec<String> = state
        .clipboard
        .filtered_items()
        .into_iter()
        .take(state.clipboard.visible_count)
        .filter(|item| {
            item.kind == ClipboardKind::Image
                && !state.clipboard.thumbnails.contains_key(&item.id)
                && !state.clipboard.thumb_requested.contains(&item.id)
        })
        .map(|item| item.id)
        .collect();
    let mut effects = Vec::new();
    for id in ids {
        state.clipboard.thumb_requested.insert(id.clone());
        effects.push(Effect::FetchClipboardThumb(id));
    }
    effects
}

fn decode_pixels(bytes: &[u8]) -> Option<rune::Pixels> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    Some(rune::Pixels::from_rgba(width, height, image.into_raw()))
}

fn apply_env(state: &mut AppState, env: EnvStatusResponse, initial: bool) {
    state.environment.deps = env.deps;
    state.environment.tasks = env.tasks;
    state.environment.loading = false;
    state.environment.error = None;
    state.environment.row_errors.clear();
    let wizard = env.wizard.clone();
    state.environment.wizard = env.wizard;
    if !state.environment.wizard_initialized {
        state.environment.wizard_visible =
            wizard.required && !state.environment.suppress_wizard_autoshow;
        state.environment.wizard_initialized = true;
    } else if initial {
        state.environment.wizard_visible = (wizard.required
            && !state.environment.suppress_wizard_autoshow)
            || state.environment.wizard_visible;
    }
    state.environment.sync_drafts();
    let ready: Vec<String> = state
        .environment
        .deps
        .iter()
        .filter(|dep| dep.status == EnvStatusKind::Ready)
        .map(|dep| dep.key.clone())
        .collect();
    state
        .environment
        .wizard_run
        .failed
        .retain(|dep| !ready.contains(dep));
}

fn apply_status(state: &mut AppState, deps: Vec<adlo_protocol::EnvDepStatus>, tasks: Vec<EnvTask>) {
    state.environment.deps = deps;
    state.environment.tasks = tasks;
    state.environment.error = None;
    state.environment.row_errors.clear();
    state.environment.sync_drafts();
    let ready: Vec<String> = state
        .environment
        .deps
        .iter()
        .filter(|dep| dep.status == EnvStatusKind::Ready)
        .map(|dep| dep.key.clone())
        .collect();
    state
        .environment
        .wizard_run
        .failed
        .retain(|dep| !ready.contains(dep));
}

/// Find the next not-yet-attempted, not-ready dependency for the wizard runner.
fn advance_wizard(state: &mut AppState) -> Vec<Effect> {
    if !state.environment.wizard_run.running {
        return Vec::new();
    }
    for key in DEP_ORDER {
        if state
            .environment
            .wizard_run
            .attempted
            .iter()
            .any(|dep| dep == key)
        {
            continue;
        }
        let ready = state
            .environment
            .dep(key)
            .is_some_and(|dep| dep.status == EnvStatusKind::Ready);
        if ready {
            continue;
        }
        state.environment.wizard_run.attempted.push(key.to_string());
        state.environment.wizard_run.awaiting_dep = Some(key.to_string());
        state.environment.wizard_run.awaiting_task_id = None;
        state.environment.wizard_run.error = None;
        return vec![Effect::Install(key.to_string())];
    }
    state.environment.wizard_run.running = false;
    state.environment.wizard_run.awaiting_dep = None;
    state.environment.wizard_run.awaiting_task_id = None;
    Vec::new()
}

fn start_wizard_run(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.environment.wizard_run.error =
            Some(i18n::t(state.language, "env.offline").to_string());
        return Vec::new();
    }
    if state.environment.deps.is_empty() {
        state.environment.wizard_run.error =
            Some(i18n::t(state.language, "wizard.noData").to_string());
        return Vec::new();
    }
    state.environment.wizard_run = WizardRunState {
        running: true,
        ..WizardRunState::default()
    };
    advance_wizard(state)
}

fn handle_task_update(state: &mut AppState, task: EnvTask) -> Vec<Effect> {
    if let Some(existing) = state
        .environment
        .tasks
        .iter_mut()
        .find(|existing| existing.dep == task.dep)
    {
        *existing = task.clone();
    } else {
        state.environment.tasks.push(task.clone());
    }
    if !state.environment.wizard_run.running {
        return Vec::new();
    }
    if state.environment.wizard_run.awaiting_dep.as_deref() != Some(task.dep.as_str()) {
        return Vec::new();
    }
    if task.status == TaskStatus::Running {
        if state.environment.wizard_run.awaiting_task_id.is_none() {
            state.environment.wizard_run.awaiting_task_id = Some(task.id.clone());
        }
        return Vec::new();
    }
    if let Some(expected) = &state.environment.wizard_run.awaiting_task_id
        && expected != &task.id
    {
        return Vec::new();
    }
    state.environment.wizard_run.awaiting_dep = None;
    state.environment.wizard_run.awaiting_task_id = None;
    if task.status != TaskStatus::Succeeded
        && !state.environment.wizard_run.failed.contains(&task.dep)
    {
        state.environment.wizard_run.failed.push(task.dep.clone());
    }
    advance_wizard(state)
}

fn fail_wizard_dep(state: &mut AppState, dep: &str) -> Vec<Effect> {
    if !state.environment.wizard_run.running
        || state.environment.wizard_run.awaiting_dep.as_deref() != Some(dep)
    {
        return Vec::new();
    }
    if !state
        .environment
        .wizard_run
        .failed
        .iter()
        .any(|failed| failed == dep)
    {
        state.environment.wizard_run.failed.push(dep.to_string());
    }
    state.environment.wizard_run.awaiting_dep = None;
    state.environment.wizard_run.awaiting_task_id = None;
    advance_wizard(state)
}

fn source_failure(state: &mut AppState, dep: &str, message: String) -> Vec<Effect> {
    state
        .environment
        .row_errors
        .insert(dep.to_string(), message.clone());
    let effects = fail_wizard_dep(state, dep);
    if effects.is_empty() && state.environment.wizard_run.running {
        // `fail_wizard_dep` returns an empty effect list when the failed
        // dependency was the last one; still keep the summary visible.
    }
    toast(state, ToastKind::Error, message);
    effects
}

fn begin_file_read(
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

fn search_excluded_paths(state: &AppState) -> Vec<String> {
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

fn begin_navigation(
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

fn finish_history_load(state: &mut AppState, loaded_path: &str) {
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

fn update_server_event(state: &mut AppState, event: EventEnvelope) -> Vec<Effect> {
    match event.event_type.as_str() {
        "preferences.changed" => {
            if let Ok(preferences) = serde_json::from_value::<Preferences>(event.payload) {
                state.theme_mode = preferences.theme_mode;
                state.language = preferences.language;
                state.preferences = preferences;
                state.preferences_loaded = true;
                state.preferences_error = None;
                state.environment.set_sources(&state.preferences);
            }
        }
        "env.status.changed" => {
            if let Ok(status) = serde_json::from_value::<EnvStatusChanged>(event.payload) {
                apply_status(state, status.deps, status.tasks);
            }
        }
        "env.task.progress" => {
            if let Some(task) = event.payload.get("task").cloned()
                && let Ok(task) = serde_json::from_value::<EnvTask>(task)
            {
                return handle_task_update(state, task);
            }
        }
        "clipboard.changed" => {
            if state.base_url.is_some() {
                return vec![Effect::FetchClipboard { silent: true }];
            }
        }
        "workspace.file.changed" => {
            if state.base_url.is_some() && state.files.current.is_some() {
                if event
                    .payload
                    .get("operation")
                    .and_then(serde_json::Value::as_str)
                    == Some("external")
                    && let Some(path) = event
                        .payload
                        .get("path")
                        .and_then(serde_json::Value::as_str)
                    && let Some(editor) = state.files.editor.as_mut()
                    && editor.path == path
                {
                    editor.external_change = true;
                }
                state.files.tree_loading = true;
                let mut effects = vec![Effect::WorkspaceTree {
                    relative_path: None,
                }];
                effects.extend(state.files.expanded.iter().cloned().map(|relative_path| {
                    Effect::WorkspaceTree {
                        relative_path: Some(relative_path),
                    }
                }));
                if let Some(effect) = begin_changes_refresh(state) {
                    effects.push(effect);
                }
                return effects;
            }
        }
        "server.status" => {
            if let Ok(status) = serde_json::from_value::<ServerStatusPayload>(event.payload)
                && !matches!(state.connection, ConnectionState::Connected(_))
            {
                state.connection = ConnectionState::Connected(HealthInfo {
                    port: status.port,
                    data_dir: status.data_dir,
                    version: "?".to_string(),
                });
            }
        }
        _ => {}
    }
    Vec::new()
}

fn start_pending_workspace_remove(state: &mut AppState) -> Vec<Effect> {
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

fn pending_workspace_remove_after_save(state: &mut AppState, saved: bool) -> Vec<Effect> {
    if !saved && state.files.workspace_remove_pending.is_some() {
        toast(
            state,
            ToastKind::Warning,
            i18n::t(state.language, "workspace.unsavedDiscardedOnRemove").to_string(),
        );
    }
    start_pending_workspace_remove(state)
}

/// Pure root update: mutate state and return effects; never perform I/O.
pub fn update(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::ThemeSelected(mode) => {
            state.theme_mode = mode;
            state.preferences.theme_mode = mode;
            let patch = PreferencesPatch {
                theme_mode: Some(mode),
                ..PreferencesPatch::default()
            };
            preferences_patch(state, patch, false)
        }
        Action::LanguageSelected(language) => {
            state.language = language;
            state.preferences.language = language;
            let patch = PreferencesPatch {
                language: Some(language),
                ..PreferencesPatch::default()
            };
            preferences_patch(state, patch, false)
        }
        Action::ResetPreferences => {
            state.preferences = Preferences::default();
            state.theme_mode = ThemeMode::System;
            state.language = Language::ZhCn;
            state.environment.set_sources(&state.preferences);
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "settings.general.resetDone"),
            );
            preferences_patch(
                state,
                PreferencesPatch {
                    reset: Some(true),
                    ..PreferencesPatch::default()
                },
                true,
            )
        }
        Action::ToggleLeft => {
            state.shell.left_collapsed = !state.shell.left_collapsed;
            persist_ui(state)
        }
        Action::ToggleRight => {
            state.shell.right_collapsed = !state.shell.right_collapsed;
            persist_ui(state)
        }
        Action::ToggleBoth => {
            let both_collapsed = state.shell.left_collapsed && state.shell.right_collapsed;
            state.shell.left_collapsed = !both_collapsed;
            state.shell.right_collapsed = !both_collapsed;
            persist_ui(state)
        }
        Action::TitleMenuToggle(menu) => {
            state.shell.title_menu = if state.shell.title_menu == Some(menu) {
                None
            } else {
                Some(menu)
            };
            Vec::new()
        }
        Action::TitleMenuHover(menu) => {
            if state.shell.title_menu.is_some() {
                state.shell.title_menu = Some(menu);
            }
            Vec::new()
        }
        Action::TitleMenuOpen(menu) => {
            state.shell.title_menu = Some(menu);
            Vec::new()
        }
        Action::CloseTitleMenu => {
            state.shell.title_menu = None;
            Vec::new()
        }
        Action::CenterTabAdd => {
            let id = format!("center-{}", state.shell.next_center_tab);
            state.shell.next_center_tab = state.shell.next_center_tab.wrapping_add(1);
            state
                .shell
                .center_tabs
                .push(crate::app::state::CenterTab::launcher(id.clone()));
            state.shell.center_active_tab_id = Some(id);
            state.terminal.center_chooser_open = false;
            persist_ui(state)
        }
        Action::CenterOpenTerminal => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            state.terminal.center_chooser_open = true;
            let active_index = state
                .shell
                .center_active_tab_id
                .as_deref()
                .and_then(|active| {
                    state
                        .shell
                        .center_tabs
                        .iter()
                        .position(|tab| tab.id == active)
                });
            match active_index {
                Some(index) => {
                    let kind = state.shell.center_tabs[index].kind;
                    match kind {
                        CenterTabKind::Launcher => {
                            let tab = &mut state.shell.center_tabs[index];
                            tab.kind = CenterTabKind::Terminal;
                            tab.ref_id = None;
                        }
                        CenterTabKind::Terminal => {
                            let tab = &mut state.shell.center_tabs[index];
                            tab.ref_id = None;
                        }
                        CenterTabKind::Browser => {
                            let id = format!("center-{}", state.shell.next_center_tab);
                            state.shell.next_center_tab =
                                state.shell.next_center_tab.wrapping_add(1);
                            state.shell.center_tabs.push(CenterTab {
                                id: id.clone(),
                                kind: CenterTabKind::Terminal,
                                ref_id: None,
                            });
                            state.shell.center_active_tab_id = Some(id);
                        }
                    }
                }
                None => {
                    let id = format!("center-{}", state.shell.next_center_tab);
                    state.shell.next_center_tab = state.shell.next_center_tab.wrapping_add(1);
                    state.shell.center_tabs.push(CenterTab {
                        id: id.clone(),
                        kind: CenterTabKind::Terminal,
                        ref_id: None,
                    });
                    state.shell.center_active_tab_id = Some(id);
                }
            }
            state.terminal.next_poll_at = None;
            persist_ui(state)
        }
        Action::CenterTabSelect(id) => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            if state.shell.center_tabs.iter().any(|tab| tab.id == id) {
                state.shell.center_active_tab_id = Some(id);
            }
            state.terminal.center_chooser_open = state
                .shell
                .active_center_tab()
                .is_some_and(|tab| tab.kind == CenterTabKind::Terminal && tab.ref_id.is_none());
            let mut effects = persist_ui(state);
            effects.extend(terminal_resize_effect(state));
            effects
        }
        Action::CenterTabClose(id) => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            let Some(removed) = remove_center_tab(state, &id) else {
                return Vec::new();
            };
            let mut effects = Vec::new();
            if removed.kind == CenterTabKind::Terminal
                && let Some(session_id) = removed.ref_id
            {
                effects.extend(update(state, Action::TerminalCloseSession(session_id)));
            }
            recompute_center_chooser(state);
            effects.extend(persist_ui(state));
            effects.extend(terminal_resize_effect(state));
            effects
        }
        Action::CenterTabReorder { id, to_index } => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            let Some(from) = state.shell.center_tabs.iter().position(|tab| tab.id == id) else {
                return Vec::new();
            };
            let to = to_index.min(state.shell.center_tabs.len().saturating_sub(1));
            if from != to {
                let tab = state.shell.center_tabs.remove(from);
                state.shell.center_tabs.insert(to, tab);
            }
            persist_ui(state)
        }
        Action::ToolbarCollapsedToggle(tool) => {
            let current = state.shell.toolbar_is_collapsed(tool);
            state.shell.toolbar_collapsed.insert(tool, !current);
            persist_ui(state)
        }
        Action::RightMaximizeToggle => {
            state.shell.right_collapsed = false;
            state.shell.right_maximized = !state.shell.right_maximized;
            persist_ui(state)
        }
        Action::SettingsNavCollapsedToggle => {
            state.shell.settings_nav_collapsed = !state.shell.settings_nav_collapsed;
            persist_ui(state)
        }
        Action::SettingsSearchToggle => {
            state.settings_search_open = !state.settings_search_open;
            if !state.settings_search_open {
                state.settings_search.text.clear();
            }
            Vec::new()
        }
        Action::ClipboardFetch { silent } => {
            if state.base_url.is_none() {
                state.clipboard.loaded = true;
                state.clipboard.loading = false;
                return Vec::new();
            }
            if !silent && !state.clipboard.loaded {
                state.clipboard.loading = true;
            }
            state.clipboard.error = None;
            vec![Effect::FetchClipboard { silent }]
        }
        Action::ClipboardLoaded(response) => {
            state.clipboard.apply_response(response);
            clipboard_thumb_effects(state)
        }
        Action::ClipboardFailed(message) => {
            state.clipboard.loading = false;
            state.clipboard.loaded = true;
            state.clipboard.error = Some(message);
            Vec::new()
        }
        Action::ClipboardSearchToggle => {
            state.clipboard.search_open = !state.clipboard.search_open;
            state.clipboard.reset_page();
            state.clipboard.scroll_y = 0.0;
            state.clipboard.scroll_restored = false;
            clipboard_thumb_effects(state)
        }
        Action::ClipboardMatchCaseToggle => {
            state.clipboard.match_case = !state.clipboard.match_case;
            state.clipboard.reset_page();
            state.clipboard.scroll_y = 0.0;
            state.clipboard.scroll_restored = false;
            clipboard_thumb_effects(state)
        }
        Action::ClipboardWholeWordToggle => {
            state.clipboard.whole_word = !state.clipboard.whole_word;
            state.clipboard.reset_page();
            state.clipboard.scroll_y = 0.0;
            state.clipboard.scroll_restored = false;
            clipboard_thumb_effects(state)
        }
        Action::ClipboardUseRegexToggle => {
            state.clipboard.use_regex = !state.clipboard.use_regex;
            state.clipboard.reset_page();
            state.clipboard.scroll_y = 0.0;
            state.clipboard.scroll_restored = false;
            clipboard_thumb_effects(state)
        }
        Action::ClipboardKindMenuToggle => {
            state.clipboard.kind_menu_open = !state.clipboard.kind_menu_open;
            Vec::new()
        }
        Action::ClipboardKindSelected(kind) => {
            state.clipboard.kind_filter = kind;
            state.clipboard.kind_menu_open = false;
            state.clipboard.reset_page();
            state.clipboard.scroll_y = 0.0;
            state.clipboard.scroll_restored = false;
            clipboard_thumb_effects(state)
        }
        Action::ClipboardShowMore => {
            state.clipboard.visible_count = state
                .clipboard
                .visible_count
                .saturating_add(crate::features::clipboard::PAGE_SIZE);
            clipboard_thumb_effects(state)
        }
        Action::ClipboardClearRequested => {
            state.clipboard.confirm_clear = true;
            Vec::new()
        }
        Action::ClipboardClearDismissed => {
            state.clipboard.confirm_clear = false;
            Vec::new()
        }
        Action::ClipboardClearConfirmed => {
            state.clipboard.confirm_clear = false;
            if state.base_url.is_none() {
                return Vec::new();
            }
            if !state.clipboard.has_active_filter() {
                vec![Effect::ClipboardClear]
            } else {
                state
                    .clipboard
                    .filtered_items()
                    .into_iter()
                    .map(|item| Effect::ClipboardRemove(item.id))
                    .collect()
            }
        }
        Action::ClipboardRemove(id) => {
            if state.base_url.is_some() {
                vec![Effect::ClipboardRemove(id)]
            } else {
                Vec::new()
            }
        }
        Action::ClipboardWrite(id) => {
            if state.base_url.is_some() {
                vec![Effect::ClipboardWrite(id)]
            } else {
                Vec::new()
            }
        }
        Action::ClipboardViewerOpen(id) => {
            state.clipboard.viewer_id = Some(id.clone());
            state.clipboard.edit_id = None;
            state.clipboard.action_error = None;
            state.clipboard.image_zoom = 1.0;
            if state.base_url.is_some()
                && state
                    .clipboard
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .is_some_and(|item| item.kind == ClipboardKind::Image)
                && !state.clipboard.full_images.contains_key(&id)
            {
                vec![Effect::FetchClipboardImage(id)]
            } else {
                Vec::new()
            }
        }
        Action::ClipboardViewerClose => {
            state.clipboard.viewer_id = None;
            state.clipboard.edit_id = None;
            state.clipboard.action_error = None;
            Vec::new()
        }
        Action::ClipboardEditStart(id) => {
            if let Some(item) = state.clipboard.items.iter().find(|item| item.id == id)
                && matches!(item.kind, ClipboardKind::Text | ClipboardKind::Html)
            {
                state.clipboard.edit_id = Some(id);
                state.clipboard.edit_draft =
                    rune::TextEdit::new(item.content.clone().unwrap_or_default());
            }
            Vec::new()
        }
        Action::ClipboardEditSave => {
            let Some(id) = state.clipboard.edit_id.clone() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return Vec::new();
            }
            let content = state.clipboard.edit_draft.text.clone();
            vec![Effect::ClipboardUpdate { id, content }]
        }
        Action::ClipboardEditCancel => {
            state.clipboard.edit_id = None;
            state.clipboard.edit_draft = rune::TextEdit::new("");
            Vec::new()
        }
        Action::ClipboardEditUndo => {
            state.clipboard.edit_draft.undo();
            Vec::new()
        }
        Action::ClipboardActionFailed(message) => {
            state.clipboard.loading = false;
            state.clipboard.action_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::ClipboardThumbLoaded { id, bytes } => {
            state.clipboard.thumb_requested.remove(&id);
            if let Some(pixels) = decode_pixels(&bytes) {
                state.clipboard.thumbnails.insert(id, pixels);
            }
            Vec::new()
        }
        Action::ClipboardThumbFailed { id } => {
            state.clipboard.thumb_requested.remove(&id);
            Vec::new()
        }
        Action::ClipboardImageLoaded { id, bytes } => {
            if let Some(pixels) = decode_pixels(&bytes) {
                state.clipboard.full_images.insert(id, pixels);
                state.clipboard.action_error = None;
            } else {
                state.clipboard.action_error =
                    Some(i18n::t(state.language, "clipboard.imageDecodeFailed").to_string());
            }
            Vec::new()
        }
        Action::ClipboardImageFailed(message) => {
            state.clipboard.action_error = Some(message);
            Vec::new()
        }
        Action::ClipboardImageZoomIn => {
            state.clipboard.image_zoom = (state.clipboard.image_zoom * 1.25).min(5.0);
            Vec::new()
        }
        Action::ClipboardImageZoomOut => {
            state.clipboard.image_zoom = (state.clipboard.image_zoom / 1.25).max(0.25);
            Vec::new()
        }
        Action::ClipboardImageZoomReset => {
            state.clipboard.image_zoom = 1.0;
            Vec::new()
        }
        Action::SysmonCollapsedToggle => {
            state.shell.sysmon_collapsed = !state.shell.sysmon_collapsed;
            state.sysmon.next_due = None;
            persist_ui(state)
        }
        Action::SysmonPoll => {
            if state.base_url.is_none() {
                return Vec::new();
            }
            if state.sysmon.snapshot.is_none() {
                state.sysmon.loading = true;
            }
            vec![Effect::FetchSysmon]
        }
        Action::SysmonLoaded(snapshot) => {
            state.sysmon.snapshot = Some(snapshot);
            state.sysmon.loading = false;
            state.sysmon.error = None;
            Vec::new()
        }
        Action::SysmonFailed(message) => {
            state.sysmon.loading = false;
            state.sysmon.error = Some(message);
            Vec::new()
        }
        Action::WorkspaceLoaded(current) => {
            state.files.current = current;
            state.files.loaded = true;
            state.files.loading = false;
            state.files.opening = false;
            state.files.error = None;
            state.changes.reset_for_workspace();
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
            state.changes.apply_init_result(snapshot, generation);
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
        Action::TerminalEnsureSession => {
            if state.terminal.has_panel_sessions() || state.terminal.auto_started {
                Vec::new()
            } else {
                begin_terminal_create(state)
            }
        }
        Action::TerminalProfilesRequest => {
            if state.base_url.is_none()
                || state.terminal.profiles_loaded
                || state.terminal.profiles_loading
            {
                return Vec::new();
            }
            state.terminal.profiles_loading = true;
            state.terminal.profiles_error = None;
            vec![Effect::TerminalProfiles]
        }
        Action::TerminalProfilesLoaded(profiles) => {
            let profiles: Vec<String> = profiles
                .into_iter()
                .filter(|profile| {
                    !profile.starts_with("wsl:")
                        && crate::features::terminal::is_supported_profile(profile)
                })
                .collect();
            let reset = state.terminal.apply_detected_profiles(profiles);
            if state.terminal.available_profiles.is_empty() {
                state.terminal.profiles_error =
                    Some(i18n::t(state.language, "terminal.profilesEmpty").to_string());
            }
            if reset { persist_ui(state) } else { Vec::new() }
        }
        Action::TerminalProfilesFailed(message) => {
            state.terminal.profiles_loading = false;
            state.terminal.profiles_error = Some(message);
            Vec::new()
        }
        Action::TerminalWslDetectRequested => {
            if state.terminal.wsl_detecting {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.terminal.wsl_detecting = false;
                state.terminal.wsl_detection_failed = true;
                state.terminal.wsl_detection_error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                toast(
                    state,
                    ToastKind::Error,
                    i18n::t(state.language, "terminal.wsl.detectErrorToast").to_string(),
                );
                return Vec::new();
            }
            state.terminal.wsl_detection_generation =
                state.terminal.wsl_detection_generation.wrapping_add(1);
            state.terminal.wsl_detecting = true;
            state.terminal.wsl_detection_failed = false;
            state.terminal.wsl_detection_error = None;
            vec![Effect::TerminalWslDetect {
                generation: state.terminal.wsl_detection_generation,
            }]
        }
        Action::TerminalWslDetected { generation, result } => {
            if !state.terminal.wsl_detecting
                || generation != state.terminal.wsl_detection_generation
            {
                return Vec::new();
            }
            state.terminal.wsl_detecting = false;
            state.terminal.wsl_detection_failed = false;
            state.terminal.wsl_detection_error = None;
            if result.supported {
                state
                    .terminal
                    .reconcile_wsl_after_detection(&result.distros);
            }
            let language = state.language;
            if !result.supported {
                toast(
                    state,
                    ToastKind::Warning,
                    i18n::t(language, "terminal.wsl.detectUnsupportedToast").to_string(),
                );
            } else if result.distros.is_empty() {
                toast(
                    state,
                    ToastKind::Warning,
                    i18n::t(language, "terminal.wsl.detectEmptyToast").to_string(),
                );
            } else {
                let count = result.distros.len().to_string();
                toast(
                    state,
                    ToastKind::Success,
                    i18n::format_t(
                        language,
                        "terminal.wsl.detectFoundToast",
                        &[("count", &count)],
                    ),
                );
            }
            state.terminal.wsl_detection_result = Some(result);
            persist_ui(state)
        }
        Action::TerminalWslDetectFailed {
            generation,
            message,
        } => {
            if !state.terminal.wsl_detecting
                || generation != state.terminal.wsl_detection_generation
            {
                return Vec::new();
            }
            state.terminal.wsl_detecting = false;
            state.terminal.wsl_detection_failed = true;
            state.terminal.wsl_detection_error = Some(message);
            toast(
                state,
                ToastKind::Error,
                i18n::t(state.language, "terminal.wsl.detectErrorToast").to_string(),
            );
            Vec::new()
        }
        Action::TerminalWslProbeLoaded {
            request_id,
            name,
            result,
        } => handle_wsl_probe_result(state, request_id, &name, Ok(result)),
        Action::TerminalWslProbeFailed {
            request_id,
            message,
        } => {
            let name = state
                .terminal
                .wsl_probe
                .as_ref()
                .filter(|pending| pending.request_id == request_id)
                .map(|pending| pending.name.clone())
                .unwrap_or_default();
            handle_wsl_probe_result(state, request_id, &name, Err(message))
        }
        Action::TerminalWslToggleInjected { name, version } => {
            let was_injected = state
                .terminal
                .wsl_entry(&name)
                .is_some_and(|entry| entry.status == WslProfileStatus::Active && entry.in_menus);
            state
                .terminal
                .set_wsl_profile_injected(&name, version, !was_injected);
            if was_injected
                && state
                    .terminal
                    .wsl_probe
                    .as_ref()
                    .is_some_and(|pending| pending.name == name)
            {
                cancel_wsl_probe(state);
            }
            persist_ui(state)
        }
        Action::TerminalWslRemoveInjected(name) => {
            state.terminal.remove_wsl_profile(&name);
            if state
                .terminal
                .wsl_probe
                .as_ref()
                .is_some_and(|pending| pending.name == name)
            {
                cancel_wsl_probe(state);
            }
            persist_ui(state)
        }
        Action::TerminalWslReset => {
            state.terminal.reset_wsl_group();
            persist_ui(state)
        }
        Action::TerminalNewSession => {
            if state.terminal.creating {
                return Vec::new();
            }
            begin_terminal_create(state)
        }
        Action::TerminalToggleNavigator => {
            finish_terminal_rename(state, true);
            state.terminal.navigator_collapsed = !state.terminal.navigator_collapsed;
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            persist_ui(state)
        }
        Action::TerminalToggleSelectorMenu => {
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = !state.terminal.selector_menu_open;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            Vec::new()
        }
        Action::TerminalToggleMoreMenu { prefix } => {
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = false;
            state.terminal.close_add_pane_menu();
            state.terminal.add_pane_hover = None;
            state.terminal.close_tab_menu();
            if state.terminal.more_menu_open_for(&prefix) {
                state.terminal.close_more_menu();
                state.terminal.close_group_menu();
            } else {
                state.terminal.more_menu_open = true;
                state.terminal.more_menu_host = Some(prefix);
            }
            Vec::new()
        }
        Action::TerminalToggleAddPaneMenu { prefix } => {
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_tab_menu();
            state.terminal.add_pane_hover = None;
            if state.terminal.add_pane_menu_open_for(&prefix) {
                state.terminal.close_add_pane_menu();
            } else if crate::features::terminal::view::host_session(state, &prefix).is_some()
                && !state.terminal.creating
            {
                state.terminal.add_pane_menu_host = Some(prefix);
            }
            Vec::new()
        }
        Action::TerminalSetAddPaneHover {
            prefix,
            direction,
            rect,
        } => {
            let valid = matches!(direction.as_deref(), Some("up" | "down" | "left" | "right"));
            if valid
                && !state.terminal.add_pane_menu_open_for(&prefix)
                && crate::features::terminal::view::host_session(state, &prefix).is_some()
                && !state.terminal.creating
            {
                state.terminal.add_pane_hover = Some((
                    prefix,
                    direction.unwrap_or_default(),
                    rect.unwrap_or([0.0; 4]),
                ));
            } else if state
                .terminal
                .add_pane_hover
                .as_ref()
                .is_some_and(|(host, _, _)| *host == prefix)
            {
                state.terminal.add_pane_hover = None;
            }
            Vec::new()
        }
        Action::TerminalCloseAddPaneMenu => {
            state.terminal.close_add_pane_menu();
            Vec::new()
        }
        Action::TerminalAddPane { prefix, direction } => {
            state.terminal.close_add_pane_menu();
            state.terminal.add_pane_hover = None;
            let host = if prefix == "center-terminal" {
                "center-terminal"
            } else {
                "terminal"
            };
            let effects = begin_terminal_split_at(state, host, &direction);
            if state.terminal.split_pending.is_some() {
                state.terminal.add_pane_focus_pending = Some(prefix);
            }
            effects
        }
        Action::TerminalOpenTabMenu { session_id, x, y } => {
            finish_terminal_rename(state, true);
            if !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == session_id)
            {
                return Vec::new();
            }
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.tab_menu = Some(TerminalTabMenu { session_id, x, y });
            Vec::new()
        }
        Action::TerminalCloseTabMenu => {
            state.terminal.close_tab_menu();
            Vec::new()
        }
        Action::TerminalTogglePaneBorders => {
            state.terminal.display.show_pane_borders = !state.terminal.display.show_pane_borders;
            persist_ui(state)
        }
        Action::TerminalToggleSearch { prefix } => {
            let host = prefix
                .or_else(|| crate::features::terminal::view::active_host(state).map(str::to_owned));
            let Some(host) = host else {
                return Vec::new();
            };
            finish_terminal_rename(state, true);
            if state.terminal.search_open_for(&host) {
                state.terminal.close_search();
            } else {
                state.terminal.selector_menu_open = false;
                state.terminal.close_more_menu();
                state.terminal.close_group_menu();
                state.terminal.close_tab_menu();
                state.terminal.search_open = true;
                state.terminal.search_host = Some(host);
                state.terminal.search_input = rune::TextEdit::default();
                state.terminal.search_current = 0;
                state.terminal.search_index_query.clear();
            }
            Vec::new()
        }
        Action::TerminalCloseSearch => {
            state.terminal.close_search();
            Vec::new()
        }
        Action::TerminalSearchQueryChanged => {
            state.terminal.search_current = 0;
            state.terminal.search_index_query = state.terminal.search_input.text.clone();
            Vec::new()
        }
        Action::TerminalSearchStep { backwards } => {
            if !state.terminal.search_open {
                return Vec::new();
            }
            let query = state.terminal.search_input.text.clone();
            let matches = state.terminal.search_matches();
            if matches.is_empty() {
                state.terminal.search_current = 0;
                state.terminal.search_index_query = query;
                return Vec::new();
            }
            let current = state.terminal.search_effective_current();
            let next = if backwards {
                (current + matches.len() - 1) % matches.len()
            } else {
                (current + 1) % matches.len()
            };
            state.terminal.search_current = next;
            state.terminal.search_index_query = query;
            Vec::new()
        }
        Action::TerminalToggleActiveHighlight => {
            state.terminal.display.show_active_highlight =
                !state.terminal.display.show_active_highlight;
            persist_ui(state)
        }
        Action::TerminalFontIncrease => {
            if state.terminal.display.font_size >= TERMINAL_FONT_SIZE_MAX {
                return Vec::new();
            }
            state.terminal.display.font_size = (state.terminal.display.font_size + 1)
                .clamp(TERMINAL_FONT_SIZE_MIN, TERMINAL_FONT_SIZE_MAX);
            let mut effects = persist_ui(state);
            effects.extend(reflow_terminal_after_font_change(state));
            effects
        }
        Action::TerminalFontDecrease => {
            if state.terminal.display.font_size <= TERMINAL_FONT_SIZE_MIN {
                return Vec::new();
            }
            state.terminal.display.font_size = state.terminal.display.font_size.saturating_sub(1);
            let mut effects = persist_ui(state);
            effects.extend(reflow_terminal_after_font_change(state));
            effects
        }
        Action::TerminalFontReset => {
            if state.terminal.display.font_size == TERMINAL_FONT_SIZE_DEFAULT {
                return Vec::new();
            }
            state.terminal.display.font_size = TERMINAL_FONT_SIZE_DEFAULT;
            let mut effects = persist_ui(state);
            effects.extend(reflow_terminal_after_font_change(state));
            effects
        }
        Action::TerminalRestartSession => {
            let Some(host) = crate::features::terminal::view::active_host(state).map(str::to_owned)
            else {
                return Vec::new();
            };
            restart_terminal_host(state, &host)
        }
        Action::TerminalRestartSessionAt(host) => restart_terminal_host(state, &host),
        Action::TerminalSelectPreferredShell(shell) => {
            if !state.terminal.profile_available(&shell) {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = false;
            if let Some(name) = wsl_distro_name(&shell).map(str::to_owned) {
                if !state.terminal.wsl_entry_is_active(&name) {
                    return report_wsl_missing(state, &name, WslProbeContext::Select);
                }
                return start_wsl_probe(
                    state,
                    &name,
                    WslProbeContext::Select,
                    WslProbeIntent::SelectPreferred { shell },
                );
            }
            cancel_wsl_probe(state);
            state.terminal.preferred_shell = Some(shell);
            persist_ui(state)
        }
        Action::TerminalSelectPreferredWorkspace(workspace_id) => {
            if !state
                .files
                .workspaces
                .iter()
                .any(|workspace| workspace.id == workspace_id)
            {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.preferred_workspace = Some(workspace_id);
            state.terminal.selector_menu_open = false;
            state.terminal.close_group_menu();
            persist_ui(state)
        }
        Action::TerminalSelectCenterShell(shell) => {
            if !state.terminal.profile_available(&shell) {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = false;
            if let Some(name) = wsl_distro_name(&shell).map(str::to_owned) {
                if !state.terminal.wsl_entry_is_active(&name) {
                    return report_wsl_missing(state, &name, WslProbeContext::Select);
                }
                return start_wsl_probe(
                    state,
                    &name,
                    WslProbeContext::Select,
                    WslProbeIntent::SelectCenterPreferred { shell },
                );
            }
            cancel_wsl_probe(state);
            state.terminal.center_terminal_profile = Some(shell);
            persist_ui(state)
        }
        Action::TerminalSelectCenterWorkspace(workspace_id) => {
            if !state
                .files
                .workspaces
                .iter()
                .any(|workspace| workspace.id == workspace_id)
            {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.center_workspace_id = Some(workspace_id);
            state.terminal.selector_menu_open = false;
            persist_ui(state)
        }
        Action::TerminalCloseAll => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            cancel_wsl_probe(state);
            if !state.terminal.has_panel_sessions() {
                state.terminal.selector_menu_open = false;
                return Vec::new();
            }
            let restarting_panel =
                state.terminal.restarting.as_ref().is_some_and(|pending| {
                    !state.terminal.is_center_session(&pending.old_session_id)
                });
            if restarting_panel && state.terminal.restarting.take().is_some() {
                state.terminal.discard_next_create = true;
            }
            let kills = if state.base_url.is_some() {
                state
                    .terminal
                    .panel_sessions()
                    .filter_map(|session| {
                        let running = state
                            .terminal
                            .snapshots
                            .get(&session.session_id)
                            .map(|snapshot| snapshot.running)
                            .unwrap_or(session.running);
                        running.then(|| Effect::TerminalKill {
                            session_id: session.session_id.clone(),
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let closed: Vec<String> = state
                .terminal
                .panel_sessions()
                .map(|session| session.session_id.clone())
                .collect();
            let closed_roots: Vec<String> = closed
                .iter()
                .map(|id| state.terminal.tab_id_for_session(id))
                .collect();
            for root in &closed_roots {
                state.terminal.forget_tab_group(root);
            }
            for id in &closed {
                state.terminal.pane_rects.remove(id);
                state.terminal.pane_viewports.remove(id);
                state.terminal.pane_resize_pending.remove(id);
            }
            if state
                .terminal
                .maximized_pane
                .as_ref()
                .is_some_and(|pane| closed.contains(pane))
            {
                state.terminal.maximized_pane = None;
            }
            let center_ids = state.terminal.center_sessions.clone();
            state
                .terminal
                .sessions
                .retain(|session| center_ids.contains(&session.session_id));
            state
                .terminal
                .snapshots
                .retain(|id, _| center_ids.contains(id));
            state
                .terminal
                .session_titles
                .retain(|id, _| center_ids.contains(id));
            state
                .terminal
                .pane_labels
                .retain(|id, _| center_ids.contains(id));
            state
                .terminal
                .pane_colors
                .retain(|id, _| center_ids.contains(id));
            state.terminal.layout_card.panes_changed();
            if state
                .terminal
                .renaming_session_id
                .as_ref()
                .is_some_and(|id| closed.contains(id))
            {
                state.terminal.renaming_session_id = None;
                state.terminal.rename_input = rune::TextEdit::default();
            }
            state.terminal.active_session_id = None;
            state.terminal.loading = false;
            state.terminal.error = None;
            state.terminal.input = rune::TextEdit::default();
            state.terminal.pending_input = None;
            state.terminal.pending_input_center = false;
            state.terminal.sending = false;
            state.terminal.next_poll_at = None;
            state.terminal.resize_pending = None;
            state.terminal.selector_menu_open = false;
            let mut effects = kills;
            effects.extend(persist_ui(state));
            effects
        }
        Action::TerminalCenterCreate => {
            if state.terminal.creating {
                return Vec::new();
            }
            let workspace_id = state.terminal.center_workspace_id.clone().filter(|id| {
                state
                    .files
                    .workspaces
                    .iter()
                    .any(|workspace| workspace.id == *id)
            });
            let shell = Some(state.terminal.center_effective_profile());
            let effects = begin_terminal_create_target_with_shell(
                state,
                workspace_id.as_deref(),
                false,
                shell,
                true,
            );
            if state.terminal.creating || state.terminal.wsl_probe.is_some() {
                state.terminal.center_chooser_open = false;
            }
            effects
        }
        Action::TerminalMoveSessionToCenter(session_id) => {
            finish_terminal_rename(state, true);
            let tab_root = state.terminal.tab_id_for_session(&session_id);
            let panes = state.terminal.pane_ids(&tab_root);
            let active_pane = state.terminal.active_pane_for_tab(&tab_root);
            let Some(session) = state
                .terminal
                .sessions
                .iter()
                .find(|session| session.session_id == active_pane)
                .cloned()
            else {
                return Vec::new();
            };
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            let was_panel_active = state
                .terminal
                .active_session_id
                .as_deref()
                .is_some_and(|active| panes.iter().any(|pane| pane == active));
            for pane in &panes {
                state.terminal.center_sessions.insert(pane.clone());
            }
            if was_panel_active {
                fallback_panel_active(state);
                state.terminal.input = rune::TextEdit::default();
                state.terminal.pending_input = None;
                state.terminal.sending = false;
                state.terminal.error = None;
                state.terminal.loading = state.terminal.active_session().is_some()
                    && state.terminal.active_snapshot().is_none()
                    && state.terminal.running();
            }
            let existing = state.shell.center_tabs.iter().find_map(|tab| {
                (tab.kind == CenterTabKind::Terminal
                    && tab.ref_id.as_deref() == Some(tab_root.as_str()))
                .then(|| tab.id.clone())
            });
            let center_id = if let Some(id) = existing {
                id
            } else if let Some(index) = state
                .shell
                .center_active_tab_id
                .as_deref()
                .and_then(|active| {
                    state
                        .shell
                        .center_tabs
                        .iter()
                        .position(|tab| tab.id == active)
                })
                .filter(|index| {
                    state.shell.center_tabs[*index].kind == CenterTabKind::Terminal
                        && state.shell.center_tabs[*index].ref_id.is_none()
                })
            {
                let tab = &mut state.shell.center_tabs[index];
                tab.ref_id = Some(tab_root.clone());
                tab.id.clone()
            } else {
                let mut id = format!("center-terminal-{tab_root}");
                let mut suffix = 1u32;
                while state.shell.center_tabs.iter().any(|tab| tab.id == id) {
                    suffix += 1;
                    id = format!("center-terminal-{tab_root}-{suffix}");
                }
                state.shell.center_tabs.push(CenterTab {
                    id: id.clone(),
                    kind: CenterTabKind::Terminal,
                    ref_id: Some(tab_root),
                });
                id
            };
            state.shell.center_active_tab_id = Some(center_id);
            state.terminal.center_chooser_open = false;
            state.terminal.center_input = rune::TextEdit::default();
            state.terminal.next_poll_at = None;
            let mut effects = persist_ui(state);
            if !state.terminal.snapshots.contains_key(&active_pane)
                && session.running
                && state.base_url.is_some()
            {
                effects.push(Effect::TerminalSnapshot {
                    session_id: active_pane,
                });
            }
            effects.extend(terminal_resize_effect(state));
            effects
        }
        Action::TerminalSplitSession { direction } => begin_terminal_split(state, &direction),
        Action::TerminalSplitSessionAt { direction, center } => {
            let host = if center {
                "center-terminal"
            } else {
                "terminal"
            };
            begin_terminal_split_at(state, host, &direction)
        }
        Action::TerminalFocusPane { session_id, center } => {
            let tab_root = state.terminal.tab_id_for_session(&session_id);
            let pane = session_id.clone();
            if !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == pane)
            {
                return Vec::new();
            }
            let running = state
                .terminal
                .snapshots
                .get(&pane)
                .map(|snapshot| snapshot.running)
                .or_else(|| {
                    state
                        .terminal
                        .sessions
                        .iter()
                        .find(|session| session.session_id == pane)
                        .map(|session| session.running)
                })
                .unwrap_or(false);
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            if center {
                let Some(tab_id) = state
                    .shell
                    .center_tabs
                    .iter()
                    .find(|tab| {
                        tab.kind == CenterTabKind::Terminal
                            && tab.ref_id.as_deref() == Some(tab_root.as_str())
                    })
                    .map(|tab| tab.id.clone())
                else {
                    return Vec::new();
                };
                state.shell.center_active_tab_id = Some(tab_id);
                state.terminal.pane_active.insert(tab_root, pane.clone());
                state.terminal.center_chooser_open = false;
                state.terminal.center_input = rune::TextEdit::default();
                state.terminal.pending_input = None;
                state.terminal.sending = false;
                state.terminal.error = None;
                state.terminal.next_poll_at = None;
                let needs_snapshot = !state.terminal.snapshots.contains_key(&pane);
                let mut effects = persist_ui(state);
                if needs_snapshot && running && state.base_url.is_some() {
                    effects.push(Effect::TerminalSnapshot {
                        session_id: pane.clone(),
                    });
                }
                effects.extend(terminal_resize_effect(state));
                if !running {
                    effects.extend(restart_terminal_session_at(state, &pane, true));
                }
                effects
            } else {
                if state.terminal.is_center_session(&tab_root) {
                    return Vec::new();
                }
                state.terminal.pane_active.insert(tab_root, pane.clone());
                state.terminal.active_session_id = Some(pane.clone());
                state.terminal.error = None;
                state.terminal.input = rune::TextEdit::default();
                state.terminal.pending_input = None;
                state.terminal.sending = false;
                state.terminal.next_poll_at = None;
                let needs_snapshot = !state.terminal.snapshots.contains_key(&pane);
                state.terminal.loading = needs_snapshot;
                let mut effects = persist_ui(state);
                if needs_snapshot && running && state.base_url.is_some() {
                    effects.push(Effect::TerminalSnapshot {
                        session_id: pane.clone(),
                    });
                }
                effects.extend(terminal_resize_effect(state));
                if !running {
                    effects.extend(restart_terminal_session_at(state, &pane, false));
                }
                effects
            }
        }
        Action::TerminalClosePane(session_id) => {
            let tab_root = state.terminal.tab_id_for_session(&session_id);
            let panes = state.terminal.pane_ids(&tab_root);
            if panes.len() <= 1 {
                return update(state, Action::TerminalCloseSession(tab_root));
            }
            let pane = if panes.contains(&session_id) {
                session_id
            } else {
                state.terminal.active_pane_for_tab(&tab_root)
            };
            let was_center = state.terminal.is_center_session(&tab_root)
                || state
                    .terminal
                    .active_session_id
                    .as_deref()
                    .is_some_and(|_| state.terminal.is_center_session(&pane));
            let closing_root = pane == tab_root;
            if closing_root {
                let new_root = panes
                    .iter()
                    .find(|id| id.as_str() != pane.as_str())
                    .cloned()
                    .unwrap_or_else(|| tab_root.clone());
                let remaining: Vec<String> = panes
                    .iter()
                    .filter(|id| id.as_str() != pane)
                    .cloned()
                    .collect();
                state.terminal.tab_panes.remove(&tab_root);
                if remaining.len() >= 2 {
                    state.terminal.tab_panes.insert(new_root.clone(), remaining);
                }
                let active = state
                    .terminal
                    .pane_active
                    .remove(&tab_root)
                    .map(|active| {
                        if active == pane {
                            new_root.clone()
                        } else {
                            active
                        }
                    })
                    .unwrap_or_else(|| new_root.clone());
                if state.terminal.tab_panes.contains_key(&new_root) {
                    state.terminal.pane_active.insert(new_root.clone(), active);
                } else {
                    state.terminal.pane_active.remove(&new_root);
                }
                if let Some(layout) = state.terminal.tab_layouts.remove(&tab_root) {
                    if let Some(next) = layout.remove_leaf(&pane) {
                        if state.terminal.tab_panes.contains_key(&new_root) {
                            state.terminal.tab_layouts.insert(new_root.clone(), next);
                        }
                    }
                }
                for tab in state
                    .shell
                    .center_tabs
                    .iter_mut()
                    .filter(|tab| tab.kind == CenterTabKind::Terminal)
                {
                    if tab.ref_id.as_deref() == Some(tab_root.as_str()) {
                        tab.ref_id = Some(new_root.clone());
                    }
                }
            } else {
                state.terminal.remove_pane_from_group(&tab_root, &pane);
            }
            state.terminal.remove_pane_metadata(&pane);
            state.terminal.layout_card.panes_changed();
            let mut effects = update(state, Action::TerminalCloseSession(pane));
            if was_center {
                recompute_center_chooser(state);
            } else if !state.terminal.is_center_session(&tab_root) {
                let root_now = if closing_root {
                    state.terminal.tab_id_for_session(&tab_root)
                } else {
                    tab_root.clone()
                };
                let exists = state
                    .terminal
                    .sessions
                    .iter()
                    .any(|session| session.session_id == root_now);
                if exists && !closing_root {
                    let active = state.terminal.active_pane_for_tab(&root_now);
                    state.terminal.active_session_id = Some(active);
                    state.terminal.input = rune::TextEdit::default();
                    state.terminal.pending_input = None;
                    state.terminal.sending = false;
                    state.terminal.loading = state.terminal.active_session().is_some()
                        && state.terminal.active_snapshot().is_none()
                        && state.terminal.running();
                }
            }
            effects.extend(terminal_resize_effect(state));
            effects
        }
        Action::TerminalTogglePaneMaximized(session_id) => {
            let tab_root = state.terminal.tab_id_for_session(&session_id);
            if state.terminal.pane_ids(&tab_root).len() <= 1 {
                return Vec::new();
            }
            state.terminal.maximized_pane =
                if state.terminal.maximized_pane.as_deref() == Some(session_id.as_str()) {
                    None
                } else {
                    Some(session_id)
                };
            Vec::new()
        }
        Action::TerminalPaneLayoutMeasured { session_id, rect } => {
            if !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == session_id)
            {
                return Vec::new();
            }
            state.terminal.pane_rects.insert(session_id.clone(), rect);
            let font_size = state.terminal.display.font_size;
            let (cols, rows) =
                crate::features::terminal::view::grid_for_rect_with_font(rect, font_size);
            state
                .terminal
                .pane_viewports
                .insert(session_id.clone(), (cols, rows));
            queue_pane_resize(state, &session_id, cols, rows)
        }
        Action::TerminalSetLayoutMode { tab_id, mode } => {
            let tab_id = state.terminal.tab_id_for_session(&tab_id);
            if !state.terminal.pane_ids(&tab_id).iter().any(|pane| {
                state
                    .terminal
                    .sessions
                    .iter()
                    .any(|session| session.session_id == *pane)
            }) {
                return Vec::new();
            }
            commit_layout_card_label(state);
            state.terminal.set_layout_mode(&tab_id, mode);
            state.terminal.free_drag = None;
            state.terminal.layout_card.close_all();
            persist_ui(state)
        }
        Action::TerminalAutoLayout { tab_id } => {
            let tab_id = state.terminal.tab_id_for_session(&tab_id);
            if state.terminal.pane_ids(&tab_id).len() <= 1 {
                return Vec::new();
            }
            state.terminal.reset_auto_layout(&tab_id);
            state.terminal.free_drag = None;
            persist_ui(state)
        }
        Action::TerminalSetSplitRatio {
            tab_id,
            path,
            ratio,
        } => {
            let tab_id = state.terminal.tab_id_for_session(&tab_id);
            if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal {
                return Vec::new();
            }
            let host = state
                .terminal
                .split_rects
                .get(&tab_id)
                .map(|rect| (rect[2], rect[3]))
                .or_else(|| {
                    state
                        .terminal
                        .pane_rects
                        .get(&tab_id)
                        .map(|rect| (rect[2], rect[3]))
                })
                .unwrap_or((800.0, 500.0));
            let Some(layout) = state.terminal.tab_layouts.get_mut(&tab_id) else {
                return Vec::new();
            };
            if layout.set_ratio_clamped(&path, ratio, host, (200.0, 120.0)) {
                state.terminal.free_drag = None;
            }
            Vec::new()
        }
        Action::TerminalPersistPaneLayout => persist_ui(state),
        Action::TerminalSplitLayoutMeasured { tab_id, rect } => {
            let tab_id = state.terminal.tab_id_for_session(&tab_id);
            if !state.terminal.pane_ids(&tab_id).iter().any(|pane| {
                state
                    .terminal
                    .sessions
                    .iter()
                    .any(|session| session.session_id == *pane)
            }) {
                return Vec::new();
            }
            state.terminal.split_rects.insert(tab_id, rect);
            Vec::new()
        }
        Action::TerminalFreeDragStart {
            tab_id,
            pane_id,
            edge,
        } => {
            let tab_id = state.terminal.tab_id_for_session(&tab_id);
            if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Free {
                return Vec::new();
            }
            let valid_edge = matches!(
                edge.as_str(),
                "move" | "n" | "s" | "e" | "w" | "nw" | "ne" | "sw" | "se"
            );
            if !valid_edge || !state.terminal.pane_ids(&tab_id).contains(&pane_id) {
                return Vec::new();
            }
            let Some(rect) = state.terminal.split_rects.get(&tab_id).copied() else {
                return Vec::new();
            };
            if rect[2] <= 1.0 || rect[3] <= 1.0 {
                return Vec::new();
            }
            let Some(start) = state
                .terminal
                .free_rects_for_tab(&tab_id)
                .get(&pane_id)
                .copied()
            else {
                return Vec::new();
            };
            state.terminal.free_drag = Some(TerminalFreeDrag {
                tab_id,
                pane_id,
                edge,
                start,
                host: (rect[2], rect[3]),
            });
            Vec::new()
        }
        Action::TerminalFreeDragMove { dx, dy } => {
            let Some(drag) = state.terminal.free_drag.clone() else {
                return Vec::new();
            };
            if drag.host.0 <= 1.0 || drag.host.1 <= 1.0 {
                return Vec::new();
            }
            let min_w = (200.0 / drag.host.0).min(0.45);
            let min_h = (120.0 / drag.host.1).min(0.45);
            let next = drag_free_rect(
                drag.start,
                &drag.edge,
                dx / drag.host.0,
                dy / drag.host.1,
                min_w,
                min_h,
            );
            let mut rects = state.terminal.free_rects_for_tab(&drag.tab_id);
            rects.insert(drag.pane_id.clone(), next);
            state
                .terminal
                .free_pane_rects
                .insert(drag.tab_id.clone(), rects);
            Vec::new()
        }
        Action::TerminalFreeDragEnd => {
            if state.terminal.free_drag.take().is_some() {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalToggleLayoutCard { prefix } => {
            let host = if prefix == "center-terminal" {
                "center-terminal"
            } else {
                "terminal"
            };
            let Some(tab_id) = terminal_host_tab_id(state, host) else {
                return Vec::new();
            };
            let was_open = state.terminal.layout_card.is_open(host);
            if was_open {
                commit_layout_card_label(state);
            }
            let opened = state.terminal.toggle_layout_card(host, &tab_id);
            if opened {
                let other = if host == "center-terminal" {
                    "terminal"
                } else {
                    "center-terminal"
                };
                state.terminal.layout_card.set_open(other, false);
                state.terminal.close_more_menu();
                state.terminal.close_add_pane_menu();
                state.terminal.close_tab_menu();
                state.terminal.close_group_menu();
                state.terminal.selector_menu_open = false;
            }
            Vec::new()
        }
        Action::TerminalCloseLayoutCard { prefix } => {
            let host = if prefix == "center-terminal" {
                "center-terminal"
            } else {
                "terminal"
            };
            commit_layout_card_label(state);
            state.terminal.layout_card.set_open(host, false);
            Vec::new()
        }
        Action::TerminalLayoutCardMeasured { prefix, rect } => {
            let host = if prefix == "center-terminal" {
                "center-terminal"
            } else {
                "terminal"
            };
            if state.terminal.layout_card.is_open(host) {
                state.terminal.layout_card.rect = Some(rect);
            }
            Vec::new()
        }
        Action::TerminalLayoutCardEnterSwap => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal {
                return Vec::new();
            }
            let card = &mut state.terminal.layout_card;
            if !card.is_open(&host) {
                return Vec::new();
            }
            card.swap_mode = true;
            card.selected.clear();
            card.history.clear();
            card.editing = None;
            card.label = rune::TextEdit::default();
            card.drag = None;
            card.drop_target = None;
            card.suppress_click = false;
            Vec::new()
        }
        Action::TerminalLayoutCardExitSwap => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal {
                return Vec::new();
            }
            let card = &mut state.terminal.layout_card;
            if !card.is_open(&host) {
                return Vec::new();
            }
            card.swap_mode = false;
            card.selected.clear();
            card.history.clear();
            card.editing = None;
            card.label = rune::TextEdit::default();
            card.drag = None;
            card.drop_target = None;
            card.suppress_click = false;
            Vec::new()
        }
        Action::TerminalLayoutCardClick { pane_id } => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            if state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal {
                return Vec::new();
            }
            if !state.terminal.layout_card.is_open(&host) {
                return Vec::new();
            }
            let valid_pane = state.terminal.pane_ids(&tab_id).contains(&pane_id);
            let card = &mut state.terminal.layout_card;
            if card.suppress_click {
                card.suppress_click = false;
                return Vec::new();
            }
            if !card.swap_mode || !valid_pane {
                return Vec::new();
            }
            if let Some(position) = card.selected.iter().position(|pane| *pane == pane_id) {
                card.selected.remove(position);
            } else if card.selected.len() < 2 {
                card.selected.push(pane_id);
            }
            Vec::new()
        }
        Action::TerminalLayoutCardConfirmSwap => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let card = &state.terminal.layout_card;
            if !card.is_open(&host)
                || !card.swap_mode
                || state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal
                || card.selected.len() != 2
            {
                return Vec::new();
            }
            let a = card.selected[0].clone();
            let b = card.selected[1].clone();
            let swapped = swap_card_panes(state, &tab_id, &a, &b);
            if swapped {
                state.terminal.layout_card.selected.clear();
                state.terminal.layout_card.suppress_click = false;
            }
            if swapped {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalLayoutCardRevertSwap => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let card = &state.terminal.layout_card;
            if !card.is_open(&host)
                || !card.swap_mode
                || state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal
            {
                return Vec::new();
            }
            let Some((a, b)) = card.history.last().cloned() else {
                return Vec::new();
            };
            let swapped = state.terminal.swap_panes(&tab_id, &a, &b);
            if swapped {
                let card = &mut state.terminal.layout_card;
                card.history.pop();
                card.selected.clear();
                card.suppress_click = false;
            }
            if swapped {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalLayoutCardBeginLabel { pane_id } => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let card = &state.terminal.layout_card;
            if !card.is_open(&host)
                || card.swap_mode
                || card.editing.is_some()
                || state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal
                || !state.terminal.pane_ids(&tab_id).contains(&pane_id)
            {
                return Vec::new();
            }
            let existing = state
                .terminal
                .pane_label(&pane_id)
                .unwrap_or_default()
                .to_string();
            let card = &mut state.terminal.layout_card;
            card.editing = Some(pane_id);
            card.label = rune::TextEdit::new(existing);
            card.suppress_click = false;
            card.drag = None;
            card.drop_target = None;
            Vec::new()
        }
        Action::TerminalLayoutCardCommitLabel => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            if !state.terminal.layout_card.is_open(&host)
                || state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal
            {
                return Vec::new();
            }
            commit_layout_card_label(state);
            Vec::new()
        }
        Action::TerminalLayoutCardCancelLabel => {
            let Some((host, _tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let card = &mut state.terminal.layout_card;
            if !card.is_open(&host) {
                return Vec::new();
            }
            card.editing = None;
            card.label = rune::TextEdit::default();
            Vec::new()
        }
        Action::TerminalLayoutCardDragStart { pane_id, x, y } => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            if !state.terminal.layout_card.is_open(&host)
                || state.terminal.layout_card.swap_mode
                || state.terminal.layout_card.editing.is_some()
                || state.terminal.layout_mode(&tab_id) != PaneLayoutMode::Equal
                || !state.terminal.pane_ids(&tab_id).contains(&pane_id)
            {
                return Vec::new();
            }
            let card = &mut state.terminal.layout_card;
            card.suppress_click = false;
            card.drop_target = None;
            card.drag = Some(TerminalLayoutCardDrag {
                tab_id,
                pane_id,
                start_window: [x, y],
                pointer: [x, y],
                active: false,
            });
            Vec::new()
        }
        Action::TerminalLayoutCardDragMove { x, y } => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let active_pane = {
                let card = &mut state.terminal.layout_card;
                if !card.is_open(&host) {
                    return Vec::new();
                }
                let Some(drag) = card.drag.as_mut() else {
                    return Vec::new();
                };
                if drag.tab_id != tab_id {
                    return Vec::new();
                }
                drag.pointer = [x, y];
                if !drag.active {
                    let dx = x - drag.start_window[0];
                    let dy = y - drag.start_window[1];
                    if dx * dx + dy * dy > 16.0 {
                        drag.active = true;
                    }
                }
                drag.active.then(|| drag.pane_id.clone())
            };
            if let Some(pane_id) = active_pane {
                let target = layout_card_target(state, &tab_id, [x, y], Some(&pane_id));
                state.terminal.layout_card.drop_target = target;
            }
            Vec::new()
        }
        Action::TerminalLayoutCardDragEnd { x, y } => {
            let Some((host, tab_id)) = layout_card_active(state) else {
                return Vec::new();
            };
            let card = &mut state.terminal.layout_card;
            if !card.is_open(&host) {
                return Vec::new();
            }
            let Some(drag) = card.drag.take() else {
                return Vec::new();
            };
            card.drop_target = None;
            let mut swapped = false;
            if drag.tab_id == tab_id
                && drag.active
                && state.terminal.layout_mode(&tab_id) == PaneLayoutMode::Equal
            {
                if let Some(target) =
                    layout_card_target(state, &tab_id, [x, y], Some(&drag.pane_id))
                {
                    swapped = swap_card_panes(state, &tab_id, &drag.pane_id, &target);
                }
                state.terminal.layout_card.suppress_click = true;
            }
            if swapped {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalCenterReturnEntry => {
            finish_terminal_rename(state, true);
            let Some(active) = state.shell.center_active_tab_id.clone() else {
                return Vec::new();
            };
            let is_chooser = state.shell.center_tabs.iter().any(|tab| {
                tab.id == active && tab.kind == CenterTabKind::Terminal && tab.ref_id.is_none()
            });
            if !is_chooser {
                return Vec::new();
            }
            if let Some(tab) = state
                .shell
                .center_tabs
                .iter_mut()
                .find(|tab| tab.id == active && tab.kind == CenterTabKind::Terminal)
            {
                tab.kind = CenterTabKind::Launcher;
                tab.ref_id = None;
            }
            state.terminal.center_chooser_open = false;
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            state.terminal.next_poll_at = None;
            persist_ui(state)
        }
        Action::TerminalCenterReturnToPanel(tab_id) => {
            finish_terminal_rename(state, true);
            let Some(tab) = state
                .shell
                .center_tabs
                .iter()
                .find(|tab| tab.id == tab_id)
                .cloned()
            else {
                return Vec::new();
            };
            let Some(tab_root) = tab.ref_id.filter(|_| tab.kind == CenterTabKind::Terminal) else {
                return Vec::new();
            };
            let panes = state.terminal.pane_ids(&tab_root);
            let active_pane = state.terminal.active_pane_for_tab(&tab_root);
            remove_center_tab(state, &tab_id);
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            for pane in &panes {
                state.terminal.center_sessions.remove(pane);
            }
            let Some(session) = state
                .terminal
                .sessions
                .iter()
                .find(|session| session.session_id == active_pane)
                .cloned()
            else {
                recompute_center_chooser(state);
                return persist_ui(state);
            };
            state.terminal.active_session_id = Some(active_pane.clone());
            state.terminal.error = None;
            state.terminal.input = rune::TextEdit::default();
            state.terminal.pending_input = None;
            state.terminal.sending = false;
            state.terminal.next_poll_at = None;
            let needs_snapshot = !state.terminal.snapshots.contains_key(&active_pane);
            state.terminal.loading = needs_snapshot && session.running;
            let mut effects = persist_ui(state);
            if needs_snapshot && session.running && state.base_url.is_some() {
                effects.push(Effect::TerminalSnapshot {
                    session_id: active_pane,
                });
            }
            effects.extend(terminal_resize_effect(state));
            effects
        }
        Action::TerminalScreenFocus {
            key,
            focused,
            clock,
        } => {
            if focused {
                state.terminal.cursor_focus = Some(key);
                state.terminal.cursor_blink_epoch = clock;
                state.terminal.cursor_blink_hidden = false;
            } else if state.terminal.cursor_focus.as_deref() == Some(key.as_str()) {
                state.terminal.cursor_focus = None;
            }
            Vec::new()
        }
        Action::TerminalToggleGroup(group) => {
            finish_terminal_rename(state, true);
            state.terminal.close_group_menu();
            if !state.terminal.collapsed_groups.remove(&group) {
                state.terminal.collapsed_groups.insert(group);
            }
            persist_ui(state)
        }
        Action::TerminalClickGroupHeader {
            group,
            workspace_id,
        } => {
            finish_terminal_rename(state, true);
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_more_menu();
            state.terminal.selector_menu_open = false;
            state.terminal.navigator_active_workspace = Some(workspace_id.unwrap_or_else(|| {
                crate::features::terminal::TERMINAL_INDEPENDENT_GROUP_ID.into()
            }));
            if !state.terminal.collapsed_groups.remove(&group) {
                state.terminal.collapsed_groups.insert(group);
            }
            persist_ui(state)
        }
        Action::TerminalClearNavigatorActiveWorkspace => {
            if state.terminal.navigator_active_workspace.take().is_some() {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalNewSessionInGroup(workspace_id) => match workspace_id {
            Some(id) => {
                let Some(name) = state
                    .files
                    .workspaces
                    .iter()
                    .find(|workspace| workspace.id == id)
                    .map(|workspace| workspace.name.clone())
                else {
                    return Vec::new();
                };
                finish_terminal_rename(state, true);
                state.terminal.preferred_workspace = Some(id.clone());
                state.terminal.collapsed_groups.remove(&name);
                let shell = state.terminal.effective_group_profile(Some(&id));
                let mut effects = begin_terminal_create_target_with_shell(
                    state,
                    Some(&id),
                    false,
                    Some(shell),
                    false,
                );
                effects.extend(persist_ui(state));
                effects
            }
            None => {
                finish_terminal_rename(state, true);
                let default_group =
                    i18n::t(state.language, "terminal.defaultDirectory").to_string();
                state.terminal.collapsed_groups.remove(&default_group);
                let shell = state.terminal.effective_group_profile(None);
                begin_terminal_create_target_with_shell(state, None, false, Some(shell), false)
            }
        },
        Action::TerminalOpenGroupMenu {
            group,
            workspace_id,
            anchor,
        } => {
            finish_terminal_rename(state, true);
            if workspace_id.as_ref().is_some_and(|id| {
                crate::features::terminal::view::workspace_by_id(state, id).is_none()
            }) {
                return Vec::new();
            }
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.group_menu = Some(TerminalGroupMenu {
                group,
                workspace_id,
                anchor,
                pointer: None,
                default_submenu_open: false,
                default_submenu_hide_at: None,
            });
            Vec::new()
        }
        Action::TerminalOpenGroupContextMenu {
            group,
            workspace_id,
            x,
            y,
        } => {
            finish_terminal_rename(state, true);
            if workspace_id.as_ref().is_some_and(|id| {
                crate::features::terminal::view::workspace_by_id(state, id).is_none()
            }) {
                return Vec::new();
            }
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.group_menu = Some(TerminalGroupMenu {
                group,
                workspace_id,
                anchor: String::new(),
                pointer: Some((x, y)),
                default_submenu_open: false,
                default_submenu_hide_at: None,
            });
            Vec::new()
        }
        Action::TerminalCloseGroupMenu => {
            state.terminal.close_group_menu();
            Vec::new()
        }
        Action::TerminalGroupMenuDefaultHover(open) => {
            if let Some(menu) = state.terminal.group_menu.as_mut() {
                menu.default_submenu_open = open;
                menu.default_submenu_hide_at = None;
            }
            Vec::new()
        }
        Action::TerminalGroupMenuDefaultLeave { due } => {
            if let Some(menu) = state.terminal.group_menu.as_mut()
                && menu.default_submenu_open
            {
                menu.default_submenu_hide_at = Some(due);
            }
            Vec::new()
        }
        Action::TerminalGroupMenuDefaultHideDue { clock } => {
            if let Some(menu) = state.terminal.group_menu.as_mut()
                && menu.default_submenu_open
                && menu.default_submenu_hide_at.is_some_and(|due| clock >= due)
            {
                menu.default_submenu_open = false;
                menu.default_submenu_hide_at = None;
            }
            Vec::new()
        }
        Action::TerminalSelectGroupDefaultProfile {
            workspace_id,
            profile,
        } => {
            if !state.terminal.profile_available(&profile) {
                return Vec::new();
            }
            if workspace_id.as_ref().is_some_and(|id| {
                crate::features::terminal::view::workspace_by_id(state, id).is_none()
            }) {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.close_group_menu();
            if let Some(name) = wsl_distro_name(&profile).map(str::to_owned) {
                if !state.terminal.wsl_entry_is_active(&name) {
                    return report_wsl_missing(state, &name, WslProbeContext::Select);
                }
                return start_wsl_probe(
                    state,
                    &name,
                    WslProbeContext::Select,
                    WslProbeIntent::SetDefaultProfile {
                        workspace_id,
                        shell: profile,
                    },
                );
            }
            cancel_wsl_probe(state);
            apply_group_default_profile(state, workspace_id.as_deref(), &profile)
        }
        Action::TerminalCloseGroup(workspace_id) => {
            finish_terminal_rename(state, true);
            state.terminal.close_group_menu();
            let group_name = match workspace_id.as_deref() {
                Some(id) => {
                    let Some(name) = crate::features::terminal::view::workspace_by_id(state, id)
                        .map(|workspace| workspace.name.clone())
                    else {
                        return Vec::new();
                    };
                    Some(name)
                }
                None => None,
            };
            let ids: Vec<String> = state
                .terminal
                .sessions
                .iter()
                .filter(|session| {
                    if state.terminal.is_center_session(&session.session_id) {
                        return false;
                    }
                    let name = crate::features::terminal::view::workspace_name_for_cwd(
                        state,
                        &session.cwd,
                    );
                    match group_name.as_deref() {
                        Some(group) => name.as_deref() == Some(group),
                        None => name.is_none(),
                    }
                })
                .map(|session| session.session_id.clone())
                .collect();
            let mut effects = Vec::new();
            for session_id in ids {
                effects.extend(update(state, Action::TerminalCloseSession(session_id)));
            }
            effects
        }
        Action::TerminalBeginRename(session_id) => {
            if !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == session_id)
            {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            let title = state
                .terminal
                .session_label(&session_id)
                .unwrap_or_default();
            state.terminal.renaming_session_id = Some(session_id);
            state.terminal.rename_input = rune::TextEdit::new(title);
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            Vec::new()
        }
        Action::TerminalRenameSubmit => {
            let renaming = state.terminal.renaming_session_id.is_some();
            finish_terminal_rename(state, true);
            if renaming {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalRenameCancel => {
            finish_terminal_rename(state, false);
            Vec::new()
        }
        Action::TerminalSelectSession(session_id) => {
            finish_terminal_rename(state, true);
            let tab_id = state.terminal.tab_id_for_session(&session_id);
            if state.terminal.is_center_session(&tab_id) {
                return Vec::new();
            }
            let pane_id = if state.terminal.pane_ids(&tab_id).len() > 1 {
                state.terminal.active_pane_for_tab(&tab_id)
            } else {
                tab_id.clone()
            };
            if !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == pane_id)
            {
                return Vec::new();
            }
            state.terminal.active_session_id = Some(pane_id.clone());
            state.terminal.error = None;
            state.terminal.loading = !state.terminal.snapshots.contains_key(&pane_id);
            state.terminal.input = rune::TextEdit::default();
            state.terminal.pending_input = None;
            state.terminal.sending = false;
            state.terminal.next_poll_at = None;
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            let needs_snapshot = !state.terminal.snapshots.contains_key(&pane_id);
            let mut effects = Vec::new();
            if needs_snapshot && state.terminal.running() && state.base_url.is_some() {
                effects.push(Effect::TerminalSnapshot {
                    session_id: pane_id,
                });
            }
            effects.extend(terminal_resize_effect(state));
            effects.extend(persist_ui(state));
            effects
        }
        Action::TerminalCloseSession(session_id) => {
            finish_terminal_rename(state, true);
            let tab_id = state.terminal.tab_id_for_session(&session_id);
            let panes = state.terminal.pane_ids(&tab_id);
            if panes.len() > 1 {
                state.terminal.forget_tab_group(&tab_id);
                let mut effects = Vec::new();
                for pane in panes {
                    effects.extend(update(state, Action::TerminalCloseSession(pane)));
                }
                return effects;
            }
            let Some(index) = state
                .terminal
                .sessions
                .iter()
                .position(|session| session.session_id == session_id)
            else {
                return Vec::new();
            };
            let was_running = state
                .terminal
                .snapshots
                .get(&session_id)
                .map(|snapshot| snapshot.running)
                .unwrap_or(state.terminal.sessions[index].running);
            if state.terminal.wsl_probe.as_ref().is_some_and(|pending| {
                matches!(
                    &pending.intent,
                    WslProbeIntent::Restart {
                        session_id: id, ..
                    } if id == &session_id
                )
            }) {
                cancel_wsl_probe(state);
            }
            if state
                .terminal
                .restarting
                .as_ref()
                .is_some_and(|pending| pending.old_session_id == session_id)
            {
                state.terminal.restarting = None;
                state.terminal.discard_next_create = true;
            }
            let was_panel_active =
                state.terminal.active_session_id.as_deref() == Some(session_id.as_str());
            let was_center = state.terminal.center_sessions.remove(&session_id);
            state.terminal.sessions.remove(index);
            state.terminal.snapshots.remove(&session_id);
            state.terminal.session_titles.remove(&session_id);
            state.terminal.pane_rects.remove(&session_id);
            state.terminal.pane_viewports.remove(&session_id);
            state.terminal.pane_resize_pending.remove(&session_id);
            state.terminal.remove_pane_metadata(&session_id);
            state.terminal.layout_card.panes_changed();
            if state.terminal.maximized_pane.as_deref() == Some(session_id.as_str()) {
                state.terminal.maximized_pane = None;
            }
            if was_panel_active {
                fallback_panel_active(state);
            }
            for tab in state
                .shell
                .center_tabs
                .iter_mut()
                .filter(|tab| tab.kind == CenterTabKind::Terminal)
            {
                if tab.ref_id.as_deref() == Some(session_id.as_str()) {
                    tab.ref_id = None;
                }
            }
            recompute_center_chooser(state);
            state.terminal.error = None;
            if was_panel_active {
                state.terminal.input = rune::TextEdit::default();
            }
            if was_center {
                state.terminal.center_input = rune::TextEdit::default();
            }
            state.terminal.pending_input = None;
            state.terminal.sending = false;
            state.terminal.next_poll_at = None;
            if state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| pending.session_id == session_id)
            {
                state.terminal.resize_pending = None;
            }
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            state.terminal.loading = state.terminal.active_session().is_some()
                && state.terminal.active_snapshot().is_none()
                && state.terminal.running();
            let mut effects = Vec::new();
            if was_running && state.base_url.is_some() {
                effects.push(Effect::TerminalKill { session_id });
            }
            effects.extend(terminal_resize_effect(state));
            effects.extend(persist_ui(state));
            effects
        }
        Action::TerminalSessionCreated(info) => {
            let center_create_pending = state.terminal.center_create_pending;
            let center_tab_id = state.terminal.center_create_tab_id.take();
            state.terminal.center_create_pending = false;
            if state.terminal.discard_next_create {
                state.terminal.discard_next_create = false;
                state.terminal.creating = false;
                state.terminal.loading = false;
                state.terminal.restarting = None;
                state.terminal.split_pending = None;
                return if state.base_url.is_some() {
                    vec![Effect::TerminalKill {
                        session_id: info.session_id,
                    }]
                } else {
                    Vec::new()
                };
            }
            if state.terminal.restore_active.is_some() {
                if let Some(existing) = state
                    .terminal
                    .sessions
                    .iter_mut()
                    .find(|session| session.session_id == info.session_id)
                {
                    *existing = info.clone();
                } else {
                    state.terminal.sessions.push(info.clone());
                }
                state.terminal.creating = false;
                state.terminal.loading = true;
                let mut effects = vec![Effect::TerminalSnapshot {
                    session_id: info.session_id.clone(),
                }];
                effects.extend(advance_restored_terminal_tab(state, &info.session_id));
                return effects;
            }
            state.terminal.creating = false;
            if let Some(pending) = state.terminal.split_pending.take() {
                let tab = state.terminal.tab_id_for_session(&pending.tab_id);
                let was_center =
                    state.terminal.is_center_session(&tab) || pending.host == "center-terminal";
                if let Some(existing) = state
                    .terminal
                    .sessions
                    .iter_mut()
                    .find(|session| session.session_id == info.session_id)
                {
                    *existing = info.clone();
                } else {
                    state.terminal.sessions.push(info.clone());
                }
                let panes = state
                    .terminal
                    .tab_panes
                    .entry(tab.clone())
                    .or_insert_with(|| vec![tab.clone()]);
                if !panes.contains(&info.session_id) {
                    panes.push(info.session_id.clone());
                }
                state
                    .terminal
                    .pane_active
                    .insert(tab.clone(), info.session_id.clone());
                let layout = state
                    .terminal
                    .tab_layouts
                    .get(&tab)
                    .cloned()
                    .unwrap_or_else(|| PaneNode::leaf(tab.clone()));
                let (layout, _) =
                    layout.split_leaf(&pending.active_pane, &pending.direction, &info.session_id);
                state.terminal.tab_layouts.insert(tab.clone(), layout);
                if state.terminal.layout_mode(&tab) == PaneLayoutMode::Free {
                    state.terminal.split_free_pane(
                        &tab,
                        &pending.active_pane,
                        &pending.direction,
                        &info.session_id,
                    );
                }
                state.terminal.ensure_pane_color(&tab, &tab);
                state.terminal.ensure_pane_color(&tab, &info.session_id);
                state.terminal.layout_card.panes_changed();
                if was_center {
                    state
                        .terminal
                        .center_sessions
                        .insert(info.session_id.clone());
                    state.terminal.center_input = rune::TextEdit::default();
                } else {
                    state.terminal.center_sessions.remove(&info.session_id);
                    state.terminal.active_session_id = Some(info.session_id.clone());
                    state.terminal.input = rune::TextEdit::default();
                }
                state.terminal.error = None;
                state.terminal.next_poll_at = None;
                state.terminal.loading = state.terminal.active_session().is_some()
                    && state.terminal.active_snapshot().is_none()
                    && state.terminal.running();
                let mut effects = vec![Effect::TerminalSnapshot {
                    session_id: info.session_id,
                }];
                effects.extend(terminal_resize_effect(state));
                effects.extend(persist_ui(state));
                return effects;
            }
            let restart = state.terminal.restarting.take();
            let restart_old_id = restart
                .as_ref()
                .map(|pending| pending.old_session_id.clone());
            let restart_center = restart.as_ref().is_some_and(|pending| {
                pending.center || state.terminal.is_center_session(&pending.old_session_id)
            });
            let restart_old_root = restart_old_id
                .as_deref()
                .map(|old| state.terminal.tab_id_for_session(old));
            let restart_was_active = restart_old_id
                .as_deref()
                .is_some_and(|old| state.terminal.active_session_id.as_deref() == Some(old));
            let replaced = restart.and_then(|pending| {
                let index = state
                    .terminal
                    .sessions
                    .iter()
                    .position(|session| session.session_id == pending.old_session_id)?;
                state.terminal.snapshots.remove(&pending.old_session_id);
                state
                    .terminal
                    .session_titles
                    .remove(&pending.old_session_id);
                if let Some(title) = pending.title {
                    state
                        .terminal
                        .session_titles
                        .insert(info.session_id.clone(), title);
                }
                Some(index)
            });
            let is_center = if replaced.is_some() {
                restart_center
            } else {
                center_create_pending
            };
            if let Some(index) = replaced {
                state.terminal.sessions[index] = info.clone();
            } else if let Some(existing) = state
                .terminal
                .sessions
                .iter_mut()
                .find(|session| session.session_id == info.session_id)
            {
                *existing = info.clone();
            } else {
                state.terminal.sessions.push(info.clone());
            }
            if let Some(old_id) = restart_old_id.as_deref() {
                state.terminal.center_sessions.remove(old_id);
                if let Some(old_root) = restart_old_root.clone() {
                    if old_root == old_id {
                        let new_root = info.session_id.clone();
                        if let Some(mut panes) = state.terminal.tab_panes.remove(&old_root) {
                            for pane in &mut panes {
                                if pane == old_id {
                                    *pane = new_root.clone();
                                }
                            }
                            state.terminal.tab_panes.insert(new_root.clone(), panes);
                        }
                        if let Some(active) = state.terminal.pane_active.remove(&old_root) {
                            let active = if active == old_id {
                                new_root.clone()
                            } else {
                                active
                            };
                            state.terminal.pane_active.insert(new_root.clone(), active);
                        }
                        if let Some(mut layout) = state.terminal.tab_layouts.remove(&old_root) {
                            layout.rename_leaf(old_id, &new_root);
                            state.terminal.tab_layouts.insert(new_root.clone(), layout);
                        }
                        if let Some(rect) = state.terminal.pane_rects.remove(old_id) {
                            state.terminal.pane_rects.insert(new_root.clone(), rect);
                        }
                        if let Some(size) = state.terminal.pane_viewports.remove(old_id) {
                            state.terminal.pane_viewports.insert(new_root.clone(), size);
                        }
                        if let Some(pending) = state.terminal.pane_resize_pending.remove(old_id) {
                            let mut pending = pending;
                            pending.session_id = new_root.clone();
                            state
                                .terminal
                                .pane_resize_pending
                                .insert(new_root.clone(), pending);
                        }
                        if state.terminal.maximized_pane.as_deref() == Some(old_id) {
                            state.terminal.maximized_pane = Some(new_root.clone());
                        }
                        for tab in state
                            .shell
                            .center_tabs
                            .iter_mut()
                            .filter(|tab| tab.kind == CenterTabKind::Terminal)
                        {
                            if tab.ref_id.as_deref() == Some(old_root.as_str()) {
                                tab.ref_id = Some(new_root.clone());
                            }
                        }
                    } else {
                        for panes in state.terminal.tab_panes.values_mut() {
                            for pane in panes {
                                if pane == old_id {
                                    *pane = info.session_id.clone();
                                }
                            }
                        }
                        for active in state.terminal.pane_active.values_mut() {
                            if active == old_id {
                                *active = info.session_id.clone();
                            }
                        }
                        for layout in state.terminal.tab_layouts.values_mut() {
                            layout.rename_leaf(old_id, &info.session_id);
                        }
                        if let Some(rect) = state.terminal.pane_rects.remove(old_id) {
                            state
                                .terminal
                                .pane_rects
                                .insert(info.session_id.clone(), rect);
                        }
                        if let Some(size) = state.terminal.pane_viewports.remove(old_id) {
                            state
                                .terminal
                                .pane_viewports
                                .insert(info.session_id.clone(), size);
                        }
                        if let Some(pending) = state.terminal.pane_resize_pending.remove(old_id) {
                            let mut pending = pending;
                            pending.session_id = info.session_id.clone();
                            state
                                .terminal
                                .pane_resize_pending
                                .insert(info.session_id.clone(), pending);
                        }
                        if state.terminal.maximized_pane.as_deref() == Some(old_id) {
                            state.terminal.maximized_pane = Some(info.session_id.clone());
                        }
                    }
                }
                state
                    .terminal
                    .rename_pane_metadata(old_id, &info.session_id);
                state.terminal.layout_card.panes_changed();
            }
            if is_center {
                state
                    .terminal
                    .center_sessions
                    .insert(info.session_id.clone());
                let restart_of_child = restart_old_id
                    .as_deref()
                    .is_some_and(|old| restart_old_root.as_deref() != Some(old));
                let bound = state.shell.center_tabs.iter_mut().find(|tab| {
                    tab.kind == CenterTabKind::Terminal
                        && tab.ref_id.as_deref() == Some(info.session_id.as_str())
                });
                if bound.is_none() && !restart_of_child {
                    let target = center_tab_id
                        .filter(|id| {
                            state.shell.center_tabs.iter().any(|tab| {
                                &tab.id == id
                                    && tab.kind == CenterTabKind::Terminal
                                    && tab.ref_id.is_none()
                            })
                        })
                        .or_else(|| {
                            state.shell.center_active_tab_id.clone().filter(|id| {
                                state.shell.center_tabs.iter().any(|tab| {
                                    &tab.id == id
                                        && tab.kind == CenterTabKind::Terminal
                                        && tab.ref_id.is_none()
                                })
                            })
                        });
                    if let Some(target) = target {
                        if let Some(tab) = state
                            .shell
                            .center_tabs
                            .iter_mut()
                            .find(|tab| tab.id == target)
                        {
                            tab.ref_id = Some(info.session_id.clone());
                        }
                    } else {
                        let mut id = format!("center-terminal-{}", info.session_id);
                        let mut suffix = 1u32;
                        while state.shell.center_tabs.iter().any(|tab| tab.id == id) {
                            suffix += 1;
                            id = format!("center-terminal-{}-{suffix}", info.session_id);
                        }
                        state.shell.center_tabs.push(CenterTab {
                            id: id.clone(),
                            kind: CenterTabKind::Terminal,
                            ref_id: Some(info.session_id.clone()),
                        });
                        state.shell.center_active_tab_id = Some(id);
                    }
                }
                recompute_center_chooser(state);
                state.terminal.center_input = rune::TextEdit::default();
            } else {
                state.terminal.center_sessions.remove(&info.session_id);
                if replaced.is_none() || restart_was_active {
                    state.terminal.active_session_id = Some(info.session_id.clone());
                }
            }
            let created_root = state.terminal.tab_id_for_session(&info.session_id);
            state.terminal.hydrate_pane_layout(&created_root);
            state.terminal.loading = state.terminal.active_session().is_some()
                && state.terminal.active_snapshot().is_none()
                && state.terminal.running();
            state.terminal.error = None;
            state.terminal.next_poll_at = None;
            let mut effects = vec![Effect::TerminalSnapshot {
                session_id: info.session_id,
            }];
            effects.extend(terminal_resize_effect(state));
            effects.extend(persist_ui(state));
            effects
        }
        Action::TerminalCreateFailed(message) => {
            let effects = if state.terminal.restore_active.is_some() {
                abort_saved_terminal_restore(state)
            } else {
                Vec::new()
            };
            state.terminal.creating = false;
            state.terminal.loading = false;
            state.terminal.restarting = None;
            state.terminal.discard_next_create = false;
            state.terminal.center_create_pending = false;
            state.terminal.center_create_tab_id = None;
            state.terminal.split_pending = None;
            state.terminal.add_pane_focus_pending = None;
            recompute_center_chooser(state);
            state.terminal.error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            effects
        }
        Action::TerminalPoll => {
            if state.base_url.is_none() {
                return Vec::new();
            }
            let mut effects = Vec::new();
            for session in &state.terminal.sessions {
                let running = state
                    .terminal
                    .snapshots
                    .get(&session.session_id)
                    .map(|snapshot| snapshot.running)
                    .unwrap_or(session.running);
                if running {
                    effects.push(Effect::TerminalSnapshot {
                        session_id: session.session_id.clone(),
                    });
                }
            }
            let host_has_snapshot = crate::features::terminal::view::active_host(state)
                .and_then(|host| crate::features::terminal::view::host_snapshot(state, host))
                .is_some();
            if !host_has_snapshot {
                state.terminal.loading = true;
            }
            effects
        }
        Action::TerminalSnapshotLoaded(snapshot) => {
            let Some(session) = state
                .terminal
                .sessions
                .iter_mut()
                .find(|session| session.session_id == snapshot.session_id)
            else {
                return Vec::new();
            };
            session.running = snapshot.running;
            session.exit_code = snapshot.exit_code;
            session.cols = snapshot.cols;
            session.rows = snapshot.rows;
            let snapshot_id = snapshot.session_id.clone();
            let stopped = !snapshot.running;
            state
                .terminal
                .snapshots
                .insert(snapshot_id.clone(), snapshot);
            if visible_terminal_session_id(state).as_deref() == Some(snapshot_id.as_str()) {
                state.terminal.loading = false;
                state.terminal.error = None;
            }
            if stopped {
                state.terminal.next_poll_at = None;
            }
            Vec::new()
        }
        Action::TerminalSnapshotFailed(message) => {
            state.terminal.loading = false;
            state.terminal.error = Some(message);
            Vec::new()
        }
        Action::TerminalInputSubmit => submit_terminal_input(state, false),
        Action::TerminalCenterInputSubmit => submit_terminal_input(state, true),
        Action::TerminalPaste {
            session_id,
            text,
            has_media,
        } => {
            let data = if !text.is_empty() {
                text
            } else if has_media {
                "\u{16}".to_string()
            } else {
                return Vec::new();
            };
            let Some(session) = state
                .terminal
                .sessions
                .iter()
                .find(|session| session.session_id == session_id)
            else {
                return Vec::new();
            };
            let running = state
                .terminal
                .snapshots
                .get(&session_id)
                .map(|snapshot| snapshot.running)
                .unwrap_or(session.running);
            if !running {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.terminal.error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                return Vec::new();
            }
            state.terminal.error = None;
            vec![Effect::TerminalInput { session_id, data }]
        }
        Action::TerminalInputSent => {
            state.terminal.sending = false;
            state.terminal.pending_input = None;
            state.terminal.pending_input_center = false;
            state.terminal.error = None;
            Vec::new()
        }
        Action::TerminalInputFailed(message) => {
            state.terminal.sending = false;
            let target_is_center = state.terminal.pending_input_center;
            state.terminal.pending_input_center = false;
            if let Some(data) = state.terminal.pending_input.take() {
                let target = if target_is_center {
                    &mut state.terminal.center_input
                } else {
                    &mut state.terminal.input
                };
                if target.text.is_empty() {
                    target.text = data.trim_end_matches('\r').to_string();
                }
            }
            state.terminal.error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::TerminalKill => kill_terminal_session(state, visible_terminal_session_id(state)),
        Action::TerminalKillAt(host) => {
            let session_id = crate::features::terminal::view::host_session(state, &host)
                .map(|session| session.session_id.clone());
            kill_terminal_session(state, session_id)
        }
        Action::TerminalKillResult { session_id, ok } => {
            if ok {
                if let Some(session) = state
                    .terminal
                    .sessions
                    .iter_mut()
                    .find(|session| session.session_id == session_id)
                {
                    session.running = false;
                }
                if let Some(snapshot) = state.terminal.snapshots.get_mut(&session_id) {
                    snapshot.running = false;
                }
                state.terminal.next_poll_at = None;
            } else {
                state.terminal.error =
                    Some(i18n::t(state.language, "terminal.exitedHint").to_string());
            }
            Vec::new()
        }
        Action::TerminalKillFailed {
            session_id,
            message,
        } => {
            if visible_terminal_session_id(state).as_deref() == Some(session_id.as_str()) {
                state.terminal.error = Some(message.clone());
            }
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::TerminalViewportResized { cols, rows } => {
            let cols = cols.clamp(20, 300);
            let rows = rows.clamp(4, 120);
            if state.terminal.viewport == Some((cols, rows)) {
                return Vec::new();
            }
            state.terminal.viewport = Some((cols, rows));
            terminal_resize_effect(state)
        }
        Action::TerminalLayoutMeasured { rect } => {
            let (cols, rows) = crate::features::terminal::view::grid_for_rect_with_font(
                rect,
                state.terminal.display.font_size,
            );
            let cols = cols.clamp(20, 300);
            let rows = rows.clamp(4, 120);
            state.terminal.viewport_rect = Some(rect);
            if state.terminal.viewport == Some((cols, rows)) {
                return Vec::new();
            }
            state.terminal.viewport = Some((cols, rows));
            terminal_resize_effect(state)
        }
        Action::TerminalResizeResult {
            session_id,
            cols,
            rows,
            ok,
        } => {
            let pane_pending = state
                .terminal
                .pane_resize_pending
                .get(&session_id)
                .is_some_and(|pending| pending.cols == cols && pending.rows == rows);
            if pane_pending {
                state.terminal.pane_resize_pending.remove(&session_id);
            } else if state.terminal.pane_resize_pending.contains_key(&session_id) {
                return Vec::new();
            }
            let matches_pending = state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| {
                    pending.session_id == session_id && pending.cols == cols && pending.rows == rows
                });
            if !matches_pending
                && state
                    .terminal
                    .resize_pending
                    .as_ref()
                    .is_some_and(|pending| pending.session_id == session_id)
            {
                // A newer geometry superseded this in-flight request.
                return Vec::new();
            }
            if matches_pending {
                state.terminal.resize_pending = None;
            }
            if ok {
                if let Some(session) = state
                    .terminal
                    .sessions
                    .iter_mut()
                    .find(|session| session.session_id == session_id)
                {
                    session.cols = cols;
                    session.rows = rows;
                }
                if let Some(snapshot) = state.terminal.snapshots.get_mut(&session_id) {
                    snapshot.cols = cols;
                    snapshot.rows = rows;
                }
                if visible_terminal_session_id(state).as_deref() == Some(session_id.as_str()) {
                    state.terminal.next_poll_at = None;
                }
            } else if visible_terminal_session_id(state).as_deref() == Some(session_id.as_str()) {
                state.terminal.error =
                    Some(i18n::t(state.language, "terminal.resizeFailed").to_string());
            }
            Vec::new()
        }
        Action::TerminalResizeFailed {
            session_id,
            message,
        } => {
            state.terminal.pane_resize_pending.remove(&session_id);
            if state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| pending.session_id == session_id)
            {
                state.terminal.resize_pending = None;
            }
            if visible_terminal_session_id(state).as_deref() == Some(session_id.as_str()) {
                state.terminal.error = Some(message);
            }
            Vec::new()
        }
        Action::SetLeftWidth(width) => {
            state.shell.left_width = width.clamp(crate::design::LEFT_MIN, crate::design::LEFT_MAX);
            Vec::new()
        }
        Action::SetRightWidth(width) => {
            state.shell.right_width =
                width.clamp(crate::design::RIGHT_MIN, crate::design::RIGHT_MAX);
            Vec::new()
        }
        Action::PersistShell => persist_ui(state),
        Action::SelectTool(tool) => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            state.shell.active_tool = tool;
            state.shell.title_menu = None;
            persist_ui(state)
        }
        Action::SelectGroup(group) => {
            state.shell.settings_group = group;
            state.shell.active_tool = ToolId::Settings;
            persist_ui(state)
        }
        Action::ToggleSourceMenu(dep) => {
            state.environment.source_menu_open =
                if state.environment.source_menu_open.as_deref() == Some(dep.as_str()) {
                    None
                } else {
                    Some(dep)
                };
            Vec::new()
        }
        Action::SelectSource { dep, mode } => {
            state.environment.source_menu_open = None;
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            if state.environment.is_busy(&dep) {
                let message = "a task is already running for this dependency".to_string();
                state.environment.row_errors.insert(dep, message.clone());
                toast(state, ToastKind::Error, message);
                return Vec::new();
            }
            state.environment.row_errors.remove(&dep);
            vec![Effect::SelectSource { dep, mode }]
        }
        Action::SaveCustomPath { dep } => {
            let path = state.environment.draft_text(&dep).trim().to_string();
            if path.is_empty() {
                let message = i18n::t(state.language, "env.pathRequired").to_string();
                state.environment.row_errors.insert(dep, message.clone());
                toast(state, ToastKind::Error, message);
                return Vec::new();
            }
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            state.environment.row_errors.remove(&dep);
            vec![Effect::SetCustomPath { dep, path }]
        }
        Action::ResetSource(dep) => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            state.environment.row_errors.remove(&dep);
            vec![Effect::SelectSource {
                dep,
                mode: SourceMode::Auto,
            }]
        }
        Action::Recheck(dep) => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                if let Some(dep) = &dep {
                    state.environment.row_errors.insert(dep.clone(), message);
                } else {
                    state.environment.error = Some(message);
                }
                return Vec::new();
            }
            if let Some(dep) = &dep {
                state.environment.row_errors.remove(dep);
            }
            vec![Effect::Recheck { dep }]
        }
        Action::Install(dep) => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            if state.environment.is_busy(&dep) {
                let message = "a task is already running for this dependency".to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            state.environment.row_errors.remove(&dep);
            toast(
                state,
                ToastKind::Info,
                i18n::t(state.language, "env.installStarted"),
            );
            vec![Effect::Install(dep)]
        }
        Action::Uninstall(dep) => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            if state.environment.is_busy(&dep) {
                let message = "a task is already running for this dependency".to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            state.environment.row_errors.remove(&dep);
            toast(
                state,
                ToastKind::Info,
                i18n::t(state.language, "env.uninstallStarted"),
            );
            vec![Effect::Uninstall(dep)]
        }
        Action::Cancel(dep) => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            toast(
                state,
                ToastKind::Info,
                i18n::t(state.language, "env.cancelRequested"),
            );
            vec![Effect::Cancel(dep)]
        }
        Action::RetryDep(dep) => update(state, Action::Install(dep)),
        Action::OpenWizard => {
            state.environment.wizard_visible = true;
            state.environment.wizard_run = WizardRunState::default();
            state.environment.wizard = WizardState {
                required: true,
                completed: false,
                dismissed: false,
            };
            if state.base_url.is_some() {
                vec![Effect::WizardDone(WizardDoneAction::Reopen)]
            } else {
                Vec::new()
            }
        }
        Action::CloseWizard => {
            state.environment.wizard_visible = false;
            state.environment.wizard_run = WizardRunState::default();
            state.environment.wizard = WizardState {
                required: false,
                completed: false,
                dismissed: true,
            };
            if state.base_url.is_some() {
                vec![Effect::WizardDone(WizardDoneAction::Dismissed)]
            } else {
                Vec::new()
            }
        }
        Action::CompleteWizard => {
            state.environment.wizard_visible = false;
            state.environment.wizard_run = WizardRunState::default();
            state.environment.wizard = WizardState {
                required: false,
                completed: true,
                dismissed: false,
            };
            if state.base_url.is_some() {
                vec![Effect::WizardDone(WizardDoneAction::Completed)]
            } else {
                Vec::new()
            }
        }
        Action::WizardStart => start_wizard_run(state),
        Action::ClearToast(id) => {
            state.clear_toast(id);
            Vec::new()
        }
        Action::BootstrapLoaded(data) => {
            let BootstrapData {
                health,
                preferences,
                env,
                ui_state,
            } = data;
            state.connection = ConnectionState::Connected(HealthInfo {
                port: health.port,
                data_dir: health.data_dir,
                version: health.version,
            });
            state.theme_mode = preferences.theme_mode;
            state.language = preferences.language;
            state.preferences = preferences;
            state.preferences_loaded = true;
            state.preferences_error = None;
            state.environment.set_sources(&state.preferences);
            apply_env(state, env, true);
            let mut effects = Vec::new();
            if !state.ui_state_initialized {
                if let Some(shell) = ui_state.shell.as_ref()
                    && let Ok(snapshot) = serde_json::from_value::<ShellSnapshot>(shell.clone())
                {
                    // Dangling browser/terminal references are pruned until the
                    // shared PTY/CEF runtime can resolve them.
                    state.clipboard.scroll_y = snapshot.clipboard_scroll_y;
                    state.clipboard.scroll_restored = false;
                    let terminal_preferences = snapshot.terminal.clone();
                    state.shell = ShellState::restore(snapshot, |_| false);
                    state.terminal.restore_preferences(terminal_preferences);
                    effects.extend(begin_saved_terminal_restore(state));
                }
                state.ui_state_revision = ui_state.revision;
                state.ui_state_initialized = true;
            }
            effects
        }
        Action::BootstrapFailed(message) => {
            state.connection = ConnectionState::Error(message.clone());
            state.ws_connected = false;
            state.preferences_error = Some(message.clone());
            state.environment.loading = false;
            state.environment.error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::RetryBootstrap => {
            if state.base_url.is_none() {
                return Vec::new();
            }
            state.connection = ConnectionState::Connecting;
            state.environment.loading = true;
            state.preferences_error = None;
            vec![Effect::Bootstrap]
        }
        Action::PreferencesPatched {
            preferences,
            refresh_env,
        } => {
            state.theme_mode = preferences.theme_mode;
            state.language = preferences.language;
            state.preferences = preferences;
            state.preferences_loaded = true;
            state.preferences_error = None;
            state.environment.set_sources(&state.preferences);
            if refresh_env {
                state.environment.loading = true;
                vec![Effect::FetchEnv]
            } else {
                Vec::new()
            }
        }
        Action::PreferencesFailed(message) => {
            state.preferences_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::UiStateFailed(_message) => Vec::new(),
        Action::EnvLoaded(env) => {
            apply_env(state, env, false);
            state.environment.row_errors.clear();
            Vec::new()
        }
        Action::EnvFailed(message) => {
            state.environment.loading = false;
            state.environment.error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::EnvStatusChanged { deps, tasks } => {
            apply_status(state, deps, tasks);
            Vec::new()
        }
        Action::EnvTaskUpdated(task) => handle_task_update(state, task),
        Action::WizardDoneResult(wizard) => {
            state.environment.wizard = wizard;
            state.environment.wizard_initialized = true;
            state.environment.wizard_visible = state.environment.wizard.required;
            Vec::new()
        }
        Action::WizardFailed(message) => {
            state.environment.wizard_run.error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::RequestFailed { dep, message } => {
            if let Some(dep) = dep {
                source_failure(state, &dep, message)
            } else {
                state.environment.error = Some(message.clone());
                toast(state, ToastKind::Error, message);
                Vec::new()
            }
        }
        Action::ServerEvent(event) => update_server_event(state, event),
        Action::WsConnected(connected) => {
            state.ws_connected = connected;
            Vec::new()
        }
    }
}

/// Reduce then execute returned Effects off the frame thread.
pub fn dispatch(state: &mut AppState, action: Action) {
    let effects = update(state, action);
    ops::execute_async(state, effects);
}

/// Shared helper for fixtures: apply a list of actions without effects.
pub fn apply_silent(state: &mut AppState, actions: impl IntoIterator<Item = Action>) {
    for action in actions {
        let _ = update(state, action);
    }
}

/// Reduce an incoming worker batch and run any follow-up effects.
pub fn receive_batch(state: &mut AppState, actions: Vec<Action>) {
    let mut effects = Vec::new();
    for action in actions {
        effects.extend(update(state, action));
    }
    ops::execute_async(state, effects);
}

/// Reset only the shell state (used by scenes/tests).
pub fn reset_shell(state: &mut AppState) {
    state.shell = ShellState::default();
}

/// Expose fixture environment data as a plain value for tests.
pub fn fixture_environment() -> EnvironmentUiState {
    EnvironmentUiState::default()
}
