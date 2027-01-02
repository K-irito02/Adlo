//! Pure root reducer and the Effect descriptions it returns.
//!
//! The root `update()` router is exhaustive over `Action` and delegates each
//! action to the matching domain module under `update/`.

mod action;
mod bootstrap;
mod browser;
mod changes;
mod clipboard;
mod dsh;
mod effect;
mod environment;
pub use extra::ExtraAction;
mod extra;
mod files;
mod harness;
mod network;
mod notifications;
mod plugins;
mod plugins_panel;
mod settings;
mod settings_pages;
mod shared;
mod shell;
mod sysmon;
mod terminal;
mod workspace;

pub use action::Action;
pub(crate) use browser::link_open_mode;
pub use effect::Effect;

use crate::app::ops;
use crate::app::state::{AppState, EnvironmentUiState, ShellState};

/// Pure root update: mutate state and return effects; never perform I/O.
pub fn update(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::Extra(extra) => extra::reduce(state, *extra),
        Action::PluginOpenPanel(..) => plugins_panel::reduce(state, action),
        Action::ThemeSelected(..) | Action::LanguageSelected(..) | Action::ResetPreferences => {
            shell::reduce(state, action)
        }
        Action::UpdateCheckRequested { .. }
        | Action::UpdateCheckLoaded(..)
        | Action::UpdateCheckFailed(..)
        | Action::NotificationSkipVersion
        | Action::NotificationsTogglePanel
        | Action::NotificationsClosePanel
        | Action::NotificationMarkRead(..)
        | Action::NotificationsMarkAllRead
        | Action::NotificationClose(..)
        | Action::NotificationsClearAll
        | Action::NotificationToggleExpand(..)
        | Action::NotificationCopy(..) => notifications::reduce(state, action),
        Action::LanguagePreferenceSelected(..)
        | Action::OpenSettingsGroup(..)
        | Action::SettingsSearchHistoryPick(..)
        | Action::SettingsSearchHistoryRemove(..)
        | Action::SettingsSearchHistoryClear
        | Action::SettingsSearchActivate { .. }
        | Action::SettingsSearchIndexStep(..)
        | Action::SettingsSearchActivateSelected
        | Action::SettingsJumpConsumed
        | Action::SettingsResetGroupRequested(..)
        | Action::SettingsResetGroupCancelled
        | Action::SettingsResetGroupConfirmed
        | Action::SettingsResetAllOpen
        | Action::SettingsResetAllClose
        | Action::SettingsResetAllConfirm
        | Action::SettingsResetRow(..)
        | Action::SettingsLogLevelSelected(..)
        | Action::SettingsLogModeSelected { .. }
        | Action::SettingsFontCommit(..)
        | Action::SettingsFontReset(..)
        | Action::SettingsOpenMethodSelected(..)
        | Action::SettingsAgentLinkInterceptToggle
        | Action::SettingsWorkspaceMaxChanged(..)
        | Action::SettingsWorkspaceMaxStep(..)
        | Action::SettingsWorkspaceMove { .. }
        | Action::SettingsWorkspaceRemove { .. }
        | Action::SettingsWorkspaceAssign { .. }
        | Action::SettingsWorkspaceFlush
        | Action::SettingsShortcutCaptureStart(..)
        | Action::SettingsShortcutCaptureCancel
        | Action::SettingsShortcutCaptureKey(..)
        | Action::SettingsShortcutCapturePreview(..)
        | Action::SettingsShortcutResetOne(..)
        | Action::SettingsShortcutResetGroup(..)
        | Action::AppInfoLoaded(..)
        | Action::AppInfoFailed(..)
        | Action::FetchAppInfoRequested
        | Action::SettingsAboutDialogOpen(..)
        | Action::SettingsAboutDialogClose => settings::reduce(state, action),
        Action::StorageRefresh
        | Action::StorageStatusLoaded { .. }
        | Action::StorageStatusFailed { .. }
        | Action::BrowserDefaultStatusRefresh
        | Action::BrowserDefaultRegister
        | Action::BrowserDefaultStatusLoaded { .. }
        | Action::BrowserDefaultStatusFailed { .. }
        | Action::BrowserDefaultRegisterSucceeded { .. }
        | Action::BrowserDefaultRegisterFailed(..)
        | Action::BrowserSettingsDefaultOpenLocation(..)
        | Action::BrowserSettingsShareProfileToggle
        | Action::BrowserSettingsSuspendPreset(..)
        | Action::BrowserSettingsSuspendCustomMode
        | Action::BrowserSettingsSuspendUnit(..)
        | Action::BrowserSettingsSuspendApply
        | Action::BrowserSettingsWhitelistToggle
        | Action::BrowserSettingsWhitelistAdd
        | Action::BrowserSettingsWhitelistRemove(..)
        | Action::BrowserSettingsDownloadMode(..)
        | Action::BrowserSettingsDownloadDirApply
        | Action::BrowserSettingsDownloadDirPicked(..)
        | Action::BrowserSettingsDownloadDirClear
        | Action::BrowserSettingsMigrateToggle => settings_pages::reduce(state, action),
        Action::ToggleLeft
        | Action::ToggleRight
        | Action::ToggleBoth
        | Action::TitleMenuToggle(..)
        | Action::TitleMenuHover(..)
        | Action::TitleMenuOpen(..)
        | Action::CloseTitleMenu
        | Action::CenterTabAdd
        | Action::CenterOpenTerminal
        | Action::CenterOpenBrowser
        | Action::CenterTabSelect(..)
        | Action::CenterTabClose(..)
        | Action::CenterTabReorder { .. }
        | Action::ToolbarCollapsedToggle(..)
        | Action::RightMaximizeToggle
        | Action::SettingsNavCollapsedToggle
        | Action::SettingsSearchToggle
        | Action::SetLeftWidth(..)
        | Action::SetRightWidth(..)
        | Action::PersistShell
        | Action::SelectTool(..)
        | Action::SelectGroup(..)
        | Action::SettingsGroupEnsureLoaded
        | Action::ClearToast(..) => shell::reduce(state, action),
        Action::NetworkEnsureLoaded
        | Action::NetworkRefresh
        | Action::NetworkSelectSource(..)
        | Action::NetworkSelectProxyMode(..)
        | Action::NetworkSave
        | Action::NetworkTestConnection
        | Action::NetworkReset(..)
        | Action::NetworkStatusLoaded { .. }
        | Action::NetworkStatusFailed { .. }
        | Action::NetworkConfigSaved(..)
        | Action::NetworkSaveFailed(..)
        | Action::NetworkTestLoaded(..)
        | Action::NetworkTestFailed(..) => network::reduce(state, action),
        Action::HarnessRefresh { .. }
        | Action::HarnessSnapshotLoaded { .. }
        | Action::HarnessSnapshotFailed { .. }
        | Action::HarnessToggleChannelMenu { .. }
        | Action::HarnessSelectChannelVersion { .. }
        | Action::HarnessSourceModeRequested { .. }
        | Action::HarnessSourceModeConfirm { .. }
        | Action::HarnessSourceModeApplyNext { .. }
        | Action::HarnessSourceModeCancel { .. }
        | Action::HarnessSourceModeSaved { .. }
        | Action::HarnessSourceModeFailed { .. }
        | Action::HarnessGroupReset { .. }
        | Action::HarnessGroupResetDone { .. }
        | Action::HarnessGroupResetFailed { .. }
        | Action::HarnessInstallVersion { .. }
        | Action::HarnessUpdate { .. }
        | Action::HarnessSwitchVersion { .. }
        | Action::HarnessUninstallVersion { .. }
        | Action::HarnessReinstallVersion { .. }
        | Action::HarnessCancelTask { .. }
        | Action::HarnessTaskPoll { .. }
        | Action::HarnessTaskLoaded { .. }
        | Action::HarnessTaskFailed { .. }
        | Action::HarnessMutationSucceeded { .. }
        | Action::HarnessMutationFailed { .. }
        | Action::HarnessCancelAcknowledged { .. }
        | Action::HarnessCancelFailed { .. }
        | Action::HarnessSetIsolatedSessionDb { .. }
        | Action::HarnessIsolatedSaved { .. }
        | Action::HarnessIsolatedFailed { .. } => harness::reduce(state, action),
        Action::DshOpenRequested
        | Action::DshOpenLoaded { .. }
        | Action::DshOpenFailed { .. }
        | Action::DshPortConflictConfirm
        | Action::DshPortConflictCancel
        | Action::DshRestartRequested { .. }
        | Action::DshRestartConfirm
        | Action::DshRestartCancel
        | Action::DshRestartLoaded { .. }
        | Action::DshRestartFailed { .. }
        | Action::DshPoll
        | Action::DshRunningLoaded { .. }
        | Action::DshRunningFailed { .. } => dsh::reduce(state, action),
        Action::BootstrapLoaded(..)
        | Action::BootstrapFailed(..)
        | Action::RetryBootstrap
        | Action::PreferencesPatched { .. }
        | Action::PreferencesFailed(..)
        | Action::UiStateFailed(..)
        | Action::ServerEvent(..)
        | Action::WsConnected(..) => bootstrap::reduce(state, action),
        Action::ClipboardFetch { .. }
        | Action::ClipboardLoaded(..)
        | Action::ClipboardFailed(..)
        | Action::ClipboardSearchToggle
        | Action::ClipboardMatchCaseToggle
        | Action::ClipboardWholeWordToggle
        | Action::ClipboardUseRegexToggle
        | Action::ClipboardKindMenuToggle
        | Action::ClipboardKindSelected(..)
        | Action::ClipboardShowMore
        | Action::ClipboardClearRequested
        | Action::ClipboardClearDismissed
        | Action::ClipboardClearConfirmed
        | Action::ClipboardRemove(..)
        | Action::ClipboardWrite(..)
        | Action::ClipboardViewerOpen(..)
        | Action::ClipboardViewerClose
        | Action::ClipboardEditStart(..)
        | Action::ClipboardEditSave
        | Action::ClipboardEditCancel
        | Action::ClipboardEditUndo
        | Action::ClipboardActionFailed(..)
        | Action::ClipboardThumbLoaded { .. }
        | Action::ClipboardThumbFailed { .. }
        | Action::ClipboardImageLoaded { .. }
        | Action::ClipboardImageFailed(..)
        | Action::ClipboardImageZoomIn
        | Action::ClipboardImageZoomOut
        | Action::ClipboardImageZoomReset => clipboard::reduce(state, action),
        Action::SysmonCollapsedToggle
        | Action::SysmonPoll
        | Action::SysmonLoaded(..)
        | Action::SysmonFailed(..) => sysmon::reduce(state, action),
        Action::BrowserFetchState { .. }
        | Action::BrowserStateLoaded(..)
        | Action::BrowserStateChanged(..)
        | Action::BrowserStateFailed(..)
        | Action::BrowserNewTab
        | Action::BrowserTabCreated { .. }
        | Action::BrowserCreateFailed(..)
        | Action::BrowserActionFailed(..)
        | Action::BrowserResizeFailed { .. }
        | Action::BrowserNavigate { .. }
        | Action::BrowserBack { .. }
        | Action::BrowserForward { .. }
        | Action::BrowserReload { .. }
        | Action::BrowserStop { .. }
        | Action::BrowserFocus(..)
        | Action::BrowserSelectTab(..)
        | Action::BrowserClose { .. }
        | Action::BrowserClosed { .. }
        | Action::BrowserTabUpdated(..)
        | Action::BrowserTabClosed { .. }
        | Action::BrowserFrameUpdated(..)
        | Action::BrowserFrameLoaded { .. }
        | Action::BrowserFrameFailed { .. }
        | Action::BrowserLayoutMeasured { .. }
        | Action::BrowserFetchLibrary { .. }
        | Action::BrowserLibraryLoaded { .. }
        | Action::BrowserLibraryFailed { .. }
        | Action::BrowserBookmarksUpdated(..)
        | Action::BrowserBookmarksAdd(..)
        | Action::BrowserBookmarkToggle { .. }
        | Action::BrowserBookmarkRemoveUrl(..)
        | Action::BrowserBookmarkUpdate { .. }
        | Action::BrowserBookmarkRemove { .. }
        | Action::BrowserBookmarksDeleteAll
        | Action::BrowserFolderCreate { .. }
        | Action::BrowserFolderRenameStart(..)
        | Action::BrowserFolderRenameSubmit
        | Action::BrowserFolderRenameCancel
        | Action::BrowserFolderDelete(..)
        | Action::BrowserNewFolderStart { .. }
        | Action::BrowserNewFolderSubmit
        | Action::BrowserNewFolderCancel
        | Action::BrowserHistoryUpdated(..)
        | Action::BrowserHistoryRecord { .. }
        | Action::BrowserHistoryDelete(..)
        | Action::BrowserHistoryDeleteLevel { .. }
        | Action::BrowserHistoryClear
        | Action::BrowserSearchEnginesUpdated(..)
        | Action::BrowserSelectSearchEngine(..)
        | Action::BrowserSearchEngineMenuToggle
        | Action::BrowserSearchEngineMenuClose
        | Action::BrowserSearchEngineAddStart
        | Action::BrowserSearchEngineEditStart(..)
        | Action::BrowserSearchEngineFormCancel
        | Action::BrowserSearchEngineFormSave
        | Action::BrowserSearchEngineDelete(..)
        | Action::BrowserNavigatorToggle
        | Action::BrowserNavigatorModeSelected(..)
        | Action::BrowserNavScopeSelected(..)
        | Action::BrowserNavFolderToggle(..)
        | Action::BrowserNavFolderSelect(..)
        | Action::BrowserNavExpandAll
        | Action::BrowserNavCollapseAll
        | Action::BrowserOpenUrl { .. }
        | Action::BrowserCloseOthers { .. }
        | Action::BrowserCloseAll
        | Action::BrowserBookmarkDialogOpen
        | Action::BrowserBookmarkDialogClose
        | Action::BrowserBookmarkDialogSelectFolder(..)
        | Action::BrowserBookmarkDialogNewFolderToggle
        | Action::BrowserBookmarkDialogSubmit { .. }
        | Action::BrowserDeleteAllBookmarksRequest
        | Action::BrowserDeleteAllBookmarksCancel
        | Action::BrowserDeleteAllBookmarksConfirm
        | Action::BrowserLibraryActionFailed(..)
        | Action::BrowserBookmarksImportFile(..)
        | Action::BrowserBookmarksImportLoaded(..)
        | Action::BrowserBookmarksExportFile(..)
        | Action::BrowserBookmarksExported(..)
        | Action::BrowserBookmarksTransferFailed(..)
        | Action::BrowserBookmarksTransferDismiss
        | Action::BrowserAuthUrlResolved(..)
        | Action::BrowserAuthUrlFailed(..)
        | Action::BrowserScriptsLoaded(..)
        | Action::BrowserPointerInput(..)
        | Action::BrowserPointerLeave { .. }
        | Action::BrowserWheelInput(..)
        | Action::BrowserKeyInput(..)
        | Action::BrowserImeInput(..)
        | Action::BrowserClipboardInput(..)
        | Action::BrowserClipboardCopied(..)
        | Action::BrowserPageFocus { .. }
        | Action::BrowserShortcutDialogOpenAdd
        | Action::BrowserShortcutDialogOpenEdit(..)
        | Action::BrowserShortcutDialogClose
        | Action::BrowserShortcutDialogSubmit
        | Action::BrowserShortcutDelete(..)
        | Action::BrowserShortcutMove { .. }
        | Action::BrowserOpenShortcut { .. }
        | Action::BrowserOpenLandingUrl { .. }
        | Action::BrowserOpenLocalPort { .. }
        | Action::BrowserOpenInCenter { .. }
        | Action::BrowserPortScan
        | Action::BrowserPortScanLoaded { .. }
        | Action::BrowserPortScanFailed { .. }
        | Action::BrowserManualPortDialogOpen
        | Action::BrowserManualPortDialogClose
        | Action::BrowserManualPortDialogSubmit
        | Action::BrowserPortRemove(..)
        | Action::BrowserPortRenameOpen(..)
        | Action::BrowserPortRenameClose
        | Action::BrowserPortRenameSubmit
        | Action::BrowserPortDetailsOpen(..)
        | Action::BrowserPortDetailsClose
        | Action::BrowserPortDetailsLoaded { .. }
        | Action::BrowserPortDetailsFailed { .. }
        | Action::BrowserCopyPortPid(..)
        | Action::BrowserCopyFailed(..)
        | Action::BrowserPortConfigOpen
        | Action::BrowserPortConfigClose
        | Action::BrowserPortConfigAdd
        | Action::BrowserPortConfigRemove(..)
        | Action::BrowserPortConfigReset
        | Action::BrowserPortConfigApply
        | Action::BrowserBackgroundDialogOpen
        | Action::BrowserBackgroundDialogClose
        | Action::BrowserBackgroundPicked { .. }
        | Action::BrowserBackgroundLoaded { .. }
        | Action::BrowserBackgroundFailed { .. }
        | Action::BrowserBackgroundSetFit(..)
        | Action::BrowserBackgroundScale { .. }
        | Action::BrowserBackgroundOffset { .. }
        | Action::BrowserBackgroundResetAdjust
        | Action::BrowserBackgroundClear
        | Action::BrowserDownloadsToggle
        | Action::BrowserDownloadsClose
        | Action::BrowserDownloadsFetch { .. }
        | Action::BrowserDownloadsLoaded { .. }
        | Action::BrowserDownloadsFailed { .. }
        | Action::BrowserDownloadsSnapshot { .. }
        | Action::BrowserDownloadSettingsFetch { .. }
        | Action::BrowserDownloadSettingsLoaded { .. }
        | Action::BrowserDownloadSettingsFailed { .. }
        | Action::BrowserDownloadSettingsDialogOpen
        | Action::BrowserDownloadSettingsDialogClose
        | Action::BrowserDownloadSettingsModeSelected(..)
        | Action::BrowserDownloadSettingsDefaultDirPicked { .. }
        | Action::BrowserDownloadSettingsMigrateToggle
        | Action::BrowserDownloadSettingsUpdated { .. }
        | Action::BrowserDownloadSettingsUpdateFailed { .. }
        | Action::BrowserDownloadUpdated { .. }
        | Action::BrowserDownloadOpen(..)
        | Action::BrowserDownloadShow(..)
        | Action::BrowserDownloadCopyLink(..)
        | Action::BrowserDownloadRemove(..)
        | Action::BrowserDownloadDeleteFile(..)
        | Action::BrowserDownloadPause(..)
        | Action::BrowserDownloadPauseConfirm
        | Action::BrowserDownloadPauseCancel
        | Action::BrowserDownloadResume(..)
        | Action::BrowserDownloadCancel(..)
        | Action::BrowserDownloadRedownload(..)
        | Action::BrowserDownloadsClear
        | Action::BrowserDownloadsOpenFolder
        | Action::BrowserDownloadActionDone { .. }
        | Action::BrowserDownloadActionFailed { .. } => browser::reduce(state, action),
        Action::WorkspaceLoaded(..)
        | Action::WorkspaceListLoaded(..)
        | Action::WorkspaceFailed(..)
        | Action::WorkspaceOpen(..)
        | Action::WorkspaceAdd(..)
        | Action::WorkspaceRemoveRequested { .. }
        | Action::WorkspaceRemoveCancelled
        | Action::WorkspaceRemoveConfirmed
        | Action::WorkspaceRemoved { .. }
        | Action::WorkspaceRemoveFailed(..)
        | Action::WorkspaceRefresh
        | Action::WorkspaceTreeFetch { .. }
        | Action::WorkspaceTreeLoaded { .. }
        | Action::WorkspaceTreeFailed { .. }
        | Action::WorkspaceNodeToggle(..)
        | Action::WorkspaceNodeSelect(..)
        | Action::WorkspaceNavigatorToggle
        | Action::WorkspaceNavigatorSearchToggle
        | Action::WorkspacePreviewToggle
        | Action::WorkspaceWordWrapToggle
        | Action::WorkspaceLineNumbersToggle
        | Action::WorkspaceEditorFindToggle
        | Action::WorkspaceEditorFindNext
        | Action::WorkspaceEditorFontIncrease
        | Action::WorkspaceEditorFontDecrease
        | Action::WorkspaceHistoryBack
        | Action::WorkspaceHistoryForward => workspace::reduce(state, action),
        Action::WorkspaceSearchSubmitted
        | Action::WorkspaceSearchMore
        | Action::WorkspaceSearchCancel
        | Action::WorkspaceSearchModeSelected(..)
        | Action::WorkspaceSearchMatchCaseToggle
        | Action::WorkspaceSearchWholeWordToggle
        | Action::WorkspaceSearchUseRegexToggle
        | Action::WorkspaceSearchClear
        | Action::WorkspaceFileNameSearchLoaded { .. }
        | Action::WorkspaceFileNameSearchMoreLoaded { .. }
        | Action::WorkspaceContentSearchLoaded { .. }
        | Action::WorkspaceContentSearchMoreLoaded { .. }
        | Action::WorkspaceSearchFailed { .. }
        | Action::WorkspaceOpOpen(..)
        | Action::WorkspaceOpTargetSelected(..)
        | Action::WorkspaceOpSubmit
        | Action::WorkspaceOpCancel
        | Action::WorkspaceOpSucceeded { .. }
        | Action::WorkspaceOpFailed(..)
        | Action::WorkspaceFileLoaded(..)
        | Action::WorkspaceFileReadFailed(..)
        | Action::WorkspaceMediaLoaded { .. }
        | Action::WorkspaceMediaFailed(..)
        | Action::WorkspaceEditorChanged
        | Action::WorkspaceEditorSave
        | Action::WorkspaceEditorSaved(..)
        | Action::WorkspaceEditorSaveFailed(..)
        | Action::WorkspaceEditorConflict(..)
        | Action::WorkspaceEditorReload
        | Action::WorkspaceOutlineRequest(..)
        | Action::WorkspaceOutlineLoaded { .. }
        | Action::WorkspaceOutlineFailed(..) => files::reduce(state, action),
        Action::ChangesRefresh
        | Action::ChangesStatusLoaded { .. }
        | Action::ChangesStatusFailed { .. }
        | Action::ChangesInitRepository
        | Action::ChangesInitSucceeded { .. }
        | Action::ChangesInitFailed { .. }
        | Action::ChangesPreviewLoaded { .. }
        | Action::ChangesPreviewFailed { .. }
        | Action::ChangesPreviewRetry
        | Action::ChangesPreviewToggle
        | Action::ChangesDiffLayoutSelected(..)
        | Action::ChangesLineNumbersToggle
        | Action::ChangesWordWrapToggle
        | Action::ChangesFontIncrease
        | Action::ChangesFontDecrease
        | Action::ChangesNavigatorToggle
        | Action::ChangesModeSelected(..)
        | Action::ChangesStatusFilterToggle(..)
        | Action::ChangesNodeToggle(..)
        | Action::ChangesNodeSelect(..)
        | Action::ChangesExpandAll
        | Action::ChangesCollapseAll
        | Action::ChangesStageFile(..)
        | Action::ChangesUnstageFile(..)
        | Action::ChangesDiscardFileRequest(..)
        | Action::ChangesDiscardFileConfirmed
        | Action::ChangesDiscardFileCancelled
        | Action::ChangesStageAll
        | Action::ChangesUnstageAll
        | Action::ChangesDiscardAllRequest
        | Action::ChangesDiscardAllConfirmed
        | Action::ChangesDiscardAllCancelled
        | Action::ChangesCommitDialogOpen
        | Action::ChangesCommitDialogClose
        | Action::ChangesCommitStageAllToggle
        | Action::ChangesCommitSubmit
        | Action::ChangesGitErrorDismiss
        | Action::ChangesOperationSucceeded { .. }
        | Action::ChangesOperationFailed { .. } => changes::reduce(state, action),
        Action::PluginSelect(..)
        | Action::PluginNavigatorToggle
        | Action::PluginRefresh
        | Action::PluginListLoaded { .. }
        | Action::PluginListFailed { .. }
        | Action::PluginImport(..)
        | Action::PluginImportFailed(..)
        | Action::PluginImported(..)
        | Action::PluginSetStatus { .. }
        | Action::PluginStatusChanged(..)
        | Action::PluginSetGrants { .. }
        | Action::PluginGrantsChanged(..)
        | Action::PluginClearDataRequested(..)
        | Action::PluginClearDataCancelled
        | Action::PluginClearDataConfirmed
        | Action::PluginStorageCleared { .. }
        | Action::PluginUninstallRequested(..)
        | Action::PluginUninstallCancelled
        | Action::PluginUninstallConfirmed
        | Action::PluginUninstalled(..)
        | Action::PluginRestore(..)
        | Action::PluginRestoreRequested(..)
        | Action::PluginRestoreCancelled
        | Action::PluginRestoreConfirmed
        | Action::PluginRestored(..)
        | Action::PluginActionFailed { .. }
        | Action::PluginIconLoaded { .. }
        | Action::PluginIconFailed { .. }
        | Action::PluginNavigatorModeSelected(..)
        | Action::PluginSetNavigatorWidth(..)
        | Action::PluginStatusFilterToggle(..)
        | Action::PluginSearchQueryChanged
        | Action::PluginCategorySelect(..)
        | Action::PluginCategoryToggleExpanded(..)
        | Action::PluginToggleExpandAll
        | Action::PluginOpenCategoryMenu(..)
        | Action::PluginCloseCategoryMenu
        | Action::PluginOpenPluginMenu(..)
        | Action::PluginClosePluginMenu
        | Action::PluginCategoryDialogOpen(..)
        | Action::PluginCategoryDialogCancel
        | Action::PluginCategoryDialogSubmit
        | Action::PluginCategoryDeleteRequested(..)
        | Action::PluginCategoryDeleteCancelled
        | Action::PluginCategoryDeleteConfirmed
        | Action::PluginCategoryMove(..)
        | Action::PluginDragStart { .. }
        | Action::PluginDragMove { .. }
        | Action::PluginDragEnd { .. }
        | Action::PluginRowMeasured { .. }
        | Action::PluginTreeMeasured { .. }
        | Action::PluginToolbarVisibilityToggle { .. } => plugins::reduce(state, action),
        Action::ToggleSourceMenu(..)
        | Action::SelectSource { .. }
        | Action::SaveCustomPath { .. }
        | Action::ResetSource(..)
        | Action::Recheck(..)
        | Action::RecheckDeps(..)
        | Action::Install(..)
        | Action::Uninstall(..)
        | Action::Cancel(..)
        | Action::RetryDep(..)
        | Action::OpenWizard
        | Action::CloseWizard
        | Action::CompleteWizard
        | Action::WizardStart
        | Action::WizardRetryFailed
        | Action::EnvLoaded(..)
        | Action::EnvFailed(..)
        | Action::EnvStatusChanged { .. }
        | Action::EnvTaskUpdated(..)
        | Action::WizardDoneResult(..)
        | Action::WizardFailed(..)
        | Action::RequestFailed { .. } => environment::reduce(state, action),
        Action::TerminalToggleNavigator
        | Action::TerminalToggleSelectorMenu
        | Action::TerminalToggleMoreMenu { .. }
        | Action::TerminalToggleAddPaneMenu { .. }
        | Action::TerminalSetAddPaneHover { .. }
        | Action::TerminalCloseAddPaneMenu
        | Action::TerminalAddPane { .. }
        | Action::TerminalOpenTabMenu { .. }
        | Action::TerminalCloseTabMenu
        | Action::TerminalToggleSearch { .. }
        | Action::TerminalCloseSearch
        | Action::TerminalSearchQueryChanged
        | Action::TerminalSearchStep { .. }
        | Action::TerminalBeginRename(..)
        | Action::TerminalRenameSubmit
        | Action::TerminalRenameCancel
        | Action::TerminalSelectSession(..)
        | Action::TerminalCloseSession(..) => terminal::reduce(state, action),
        Action::TerminalEnsureSession
        | Action::TerminalProfilesRequest
        | Action::TerminalProfilesLoaded(..)
        | Action::TerminalProfilesFailed(..)
        | Action::TerminalNewSession
        | Action::TerminalRestartSession
        | Action::TerminalRestartSessionAt(..)
        | Action::TerminalSelectPreferredShell(..)
        | Action::TerminalSelectPreferredWorkspace(..)
        | Action::TerminalSelectCenterShell(..)
        | Action::TerminalSelectCenterWorkspace(..)
        | Action::TerminalCenterCreate
        | Action::TerminalSessionCreated(..)
        | Action::TerminalCreateFailed(..) => terminal::create::reduce(state, action),
        Action::TerminalCloseAll
        | Action::TerminalMoveSessionToCenter(..)
        | Action::TerminalCenterReturnEntry
        | Action::TerminalCenterReturnToPanel(..) => terminal::restore::reduce(state, action),
        Action::TerminalWslDetectRequested
        | Action::TerminalWslDetected { .. }
        | Action::TerminalWslDetectFailed { .. }
        | Action::TerminalWslProbeLoaded { .. }
        | Action::TerminalWslProbeFailed { .. }
        | Action::TerminalWslToggleInjected { .. }
        | Action::TerminalWslRemoveInjected(..)
        | Action::TerminalWslReset
        | Action::TerminalScreenFocus { .. }
        | Action::TerminalToggleGroup(..)
        | Action::TerminalClickGroupHeader { .. }
        | Action::TerminalClearNavigatorActiveWorkspace
        | Action::TerminalNewSessionInGroup(..)
        | Action::TerminalOpenGroupMenu { .. }
        | Action::TerminalOpenGroupContextMenu { .. }
        | Action::TerminalCloseGroupMenu
        | Action::TerminalGroupMenuDefaultHover(..)
        | Action::TerminalGroupMenuDefaultLeave { .. }
        | Action::TerminalGroupMenuDefaultHideDue { .. }
        | Action::TerminalSelectGroupDefaultProfile { .. }
        | Action::TerminalCloseGroup(..) => terminal::wsl::reduce(state, action),
        Action::TerminalTogglePaneBorders
        | Action::TerminalToggleActiveHighlight
        | Action::TerminalFontIncrease
        | Action::TerminalFontDecrease
        | Action::TerminalFontReset
        | Action::TerminalSplitSession { .. }
        | Action::TerminalSplitSessionAt { .. }
        | Action::TerminalFocusPane { .. }
        | Action::TerminalClosePane(..)
        | Action::TerminalTogglePaneMaximized(..)
        | Action::TerminalPaneLayoutMeasured { .. }
        | Action::TerminalSetLayoutMode { .. }
        | Action::TerminalAutoLayout { .. }
        | Action::TerminalSetSplitRatio { .. }
        | Action::TerminalPersistPaneLayout
        | Action::TerminalSplitLayoutMeasured { .. }
        | Action::TerminalFreeDragStart { .. }
        | Action::TerminalFreeDragMove { .. }
        | Action::TerminalFreeDragEnd
        | Action::TerminalPoll
        | Action::TerminalSnapshotLoaded(..)
        | Action::TerminalSnapshotFailed(..)
        | Action::TerminalInputSubmit
        | Action::TerminalCenterInputSubmit
        | Action::TerminalPaste { .. }
        | Action::TerminalInputSent
        | Action::TerminalInputFailed(..)
        | Action::TerminalKill
        | Action::TerminalKillAt(..)
        | Action::TerminalKillResult { .. }
        | Action::TerminalKillFailed { .. }
        | Action::TerminalViewportResized { .. }
        | Action::TerminalLayoutMeasured { .. }
        | Action::TerminalResizeResult { .. }
        | Action::TerminalResizeFailed { .. } => terminal::layout::reduce(state, action),
        Action::TerminalKey { .. }
        | Action::TerminalPasteText { .. }
        | Action::TerminalMouse { .. }
        | Action::TerminalFocus { .. }
        | Action::TerminalPollEvents { .. }
        | Action::TerminalCwdReported { .. }
        | Action::TerminalKeySent { .. }
        | Action::TerminalKeyFailed { .. }
        | Action::TerminalPasteSent { .. }
        | Action::TerminalPasteFailed { .. }
        | Action::TerminalMouseSent { .. }
        | Action::TerminalMouseFailed { .. }
        | Action::TerminalFocusSent { .. }
        | Action::TerminalFocusFailed { .. }
        | Action::TerminalEventsLoaded { .. }
        | Action::TerminalEventsFailed { .. }
        | Action::TerminalGraphicsLoaded { .. }
        | Action::TerminalGraphicsFailed { .. } => terminal::input::reduce(state, action),
        Action::TerminalToggleLayoutCard { .. }
        | Action::TerminalCloseLayoutCard { .. }
        | Action::TerminalLayoutCardMeasured { .. }
        | Action::TerminalLayoutCardEnterSwap
        | Action::TerminalLayoutCardExitSwap
        | Action::TerminalLayoutCardClick { .. }
        | Action::TerminalLayoutCardConfirmSwap
        | Action::TerminalLayoutCardRevertSwap
        | Action::TerminalLayoutCardBeginLabel { .. }
        | Action::TerminalLayoutCardCommitLabel
        | Action::TerminalLayoutCardCancelLabel
        | Action::TerminalLayoutCardDragStart { .. }
        | Action::TerminalLayoutCardDragMove { .. }
        | Action::TerminalLayoutCardDragEnd { .. } => terminal::layout_card::reduce(state, action),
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
