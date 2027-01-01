//! Side effects returned by the pure reducer.

use super::shared::*;
use crate::features::harness::HarnessKind;
use adlo_protocol::{DownloadSourceConfig, HarnessSourceMode};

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
    WorkspaceAdd(String),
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
    TerminalKey(TerminalKeyRequest),
    TerminalPaste(TerminalPasteRequest),
    TerminalMouse(TerminalMouseRequest),
    TerminalFocus(TerminalFocusRequest),
    TerminalEvents {
        session_id: String,
        since: Option<u64>,
    },
    TerminalGraphics {
        session_id: String,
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
    BrowserFetchState,
    BrowserCreateTab {
        request: BrowserCreateTabRequest,
        center_tab_id: Option<String>,
    },
    BrowserNavigate {
        tab_id: String,
        url: String,
    },
    BrowserBack {
        tab_id: String,
    },
    BrowserForward {
        tab_id: String,
    },
    BrowserReload {
        tab_id: String,
    },
    BrowserStop {
        tab_id: String,
    },
    BrowserFocus {
        tab_id: String,
    },
    BrowserClose {
        tab_id: String,
    },
    BrowserResize {
        tab_id: String,
        width_pt: f32,
        height_pt: f32,
        scale: f32,
    },
    BrowserFetchFrame {
        tab_id: String,
        frame_id: u64,
        generation: u64,
        width: u32,
        height: u32,
    },
    BrowserFetchLibrary {
        generation: u64,
    },
    BrowserBookmarksAdd(BrowserAddBookmarkRequest),
    BrowserBookmarkToggle {
        url: String,
        title: String,
    },
    BrowserBookmarkRemoveUrl(String),
    BrowserBookmarkUpdate {
        id: String,
        url: String,
        title: String,
    },
    BrowserBookmarkRemove {
        id: String,
        url: String,
    },
    BrowserBookmarksDeleteAll,
    BrowserBookmarksImportFile {
        path: String,
    },
    BrowserBookmarksExportFile {
        path: String,
    },
    DshResolveAuthUrl {
        url: String,
        mode: BrowserOpenMode,
        tab_id: Option<String>,
    },
    BrowserFolderCreate {
        name: String,
        parent_id: Option<String>,
        parent_type: Option<String>,
    },
    BrowserFolderUpdate {
        id: String,
        name: String,
    },
    BrowserFolderDelete(String),
    BrowserHistoryRecord {
        url: String,
        title: String,
    },
    BrowserHistoryDelete(String),
    BrowserHistoryDeleteLevel {
        level: String,
        key: String,
    },
    BrowserHistoryClear,
    BrowserSearchEngineSelect(String),
    BrowserSearchEngineSave {
        id: Option<String>,
        name: String,
        url_template: String,
    },
    BrowserSearchEngineDelete(String),
    BrowserPortScan {
        ports: Vec<u16>,
        generation: u64,
    },
    BrowserPortDetails {
        port: u16,
        generation: u64,
    },
    BrowserBackgroundLoad {
        path: String,
        generation: u64,
    },
    BrowserCopyText {
        text: String,
    },
    BrowserDownloadsFetch {
        generation: u64,
    },
    BrowserDownloadSettingsFetch {
        generation: u64,
    },
    BrowserDownloadUpdateSettings {
        request: BrowserDownloadSettingsRequest,
        generation: u64,
    },
    BrowserDownloadOpen {
        id: String,
    },
    BrowserDownloadShow {
        id: String,
    },
    BrowserDownloadRemove {
        id: String,
    },
    BrowserDownloadDeleteFile {
        id: String,
    },
    BrowserDownloadPause {
        id: String,
    },
    BrowserDownloadResume {
        id: String,
    },
    BrowserDownloadCancel {
        id: String,
    },
    BrowserDownloadRedownload {
        id: String,
        tab_id: Option<String>,
    },
    BrowserDownloadClearHistory,
    BrowserDownloadOpenFolder,
    BrowserPointerInput(BrowserPointerInput),
    BrowserWheelInput(BrowserWheelInput),
    BrowserKeyInput(BrowserKeyInput),
    BrowserImeInput(BrowserImeInput),
    BrowserFocusInput(BrowserFocusInput),
    BrowserClipboardInput(BrowserClipboardInput),
    BrowserFetchContentScripts {
        tab_id: String,
        url: String,
    },
    BrowserEvaluateScript {
        tab_id: String,
        script: String,
    },
    BrowserReorderTabs {
        ids: Vec<String>,
    },
    BrowserMoveBookmark {
        kind: String,
        id: String,
        target_id: Option<String>,
        zone: String,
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
    FetchDownloadSourceStatus {
        generation: u64,
    },
    SaveDownloadSourceConfig(DownloadSourceConfig),
    TestDownloadSource {
        url: String,
    },
    FetchHarnessSnapshot {
        kind: HarnessKind,
        generation: u64,
    },
    HarnessInstallVersion {
        kind: HarnessKind,
        version: String,
        select: bool,
    },
    HarnessUpdate {
        kind: HarnessKind,
    },
    HarnessRevertVersion {
        kind: HarnessKind,
        version: String,
    },
    HarnessUninstallVersion {
        kind: HarnessKind,
        version: String,
    },
    HarnessReinstallVersion {
        kind: HarnessKind,
        version: String,
    },
    HarnessCancelTask {
        kind: HarnessKind,
    },
    FetchHarnessVersionTask {
        kind: HarnessKind,
    },
    SetHarnessVersionSource {
        kind: HarnessKind,
        mode: HarnessSourceMode,
    },
    HarnessGroupReset {
        kind: HarnessKind,
    },
    SetHarnessIsolatedSessionDb {
        enabled: bool,
    },
    DshOpen {
        force: bool,
        generation: u64,
    },
    DshRestart {
        force: bool,
        generation: u64,
    },
    FetchDshRunning {
        generation: u64,
    },
    FetchAppInfo,
    FetchStorageStatus {
        generation: u64,
    },
    FetchDefaultBrowserStatus {
        generation: u64,
    },
    RegisterDefaultBrowser,
    RecheckDeps {
        deps: Vec<String>,
    },
    CheckUpdate {
        current_version: String,
        language: String,
    },
}
