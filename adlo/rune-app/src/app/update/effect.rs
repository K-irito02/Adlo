//! Side effects returned by the pure reducer.

use super::shared::*;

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
    FetchPlugins {
        generation: u64,
    },
    PluginImport {
        source_path: String,
    },
    PluginSetStatus {
        id: String,
        status: PluginStatus,
    },
    PluginSetGrants {
        id: String,
        grants: Vec<String>,
    },
    PluginStorageClear {
        id: String,
    },
    PluginUninstall {
        id: String,
    },
    PluginRestore {
        id: String,
    },
    FetchPluginIcon {
        id: String,
        path: String,
    },
}
