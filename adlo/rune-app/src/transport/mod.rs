//! HTTP/WebSocket transport for adlo-server.
//!
//! This module only speaks protocol types. It never reads application state or
//! renders UI. Native builds use blocking HTTP in workers plus a reconnecting
//! WebSocket thread; wasm builds compile the same surface but degrade clearly
//! until a remote transport is configured.

use adlo_protocol::EventEnvelope;

use crate::app::update::{Action, Effect};
#[cfg(not(target_arch = "wasm32"))]
use crate::features::harness::HarnessKind;
use crate::features::harness::HarnessMutationOutcome;

/// Map a failed Effect to the reducer action that displays it in the right
/// place (row error, preferences error or wizard error).
fn failure_action(effect: &Effect, message: String) -> Action {
    match effect {
        Effect::Bootstrap => Action::BootstrapFailed(message),
        Effect::FetchEnv | Effect::Recheck { dep: None } | Effect::RecheckDeps { .. } => {
            Action::EnvFailed(message)
        }
        Effect::PatchPreferences { .. } => Action::PreferencesFailed(message),
        Effect::PersistUiState(_) => Action::UiStateFailed(message),
        Effect::FetchClipboard { .. } => Action::ClipboardFailed(message),
        Effect::FetchClipboardThumb(id) => Action::ClipboardThumbFailed { id: id.clone() },
        Effect::FetchClipboardImage(_) => Action::ClipboardImageFailed(message),
        Effect::FetchSysmon => Action::SysmonFailed(message),
        Effect::FetchWorkspace | Effect::WorkspaceOpen(_) | Effect::WorkspaceAdd(_) => {
            Action::WorkspaceFailed(message)
        }
        Effect::FetchAppInfo => Action::AppInfoFailed(message),
        Effect::FetchStorageStatus { generation } => Action::StorageStatusFailed {
            message,
            generation: *generation,
        },
        Effect::FetchDefaultBrowserStatus { generation } => Action::BrowserDefaultStatusFailed {
            message,
            generation: *generation,
        },
        Effect::RegisterDefaultBrowser => Action::BrowserDefaultRegisterFailed(message),
        Effect::CheckUpdate { .. } => Action::UpdateCheckFailed(message),
        Effect::WorkspaceRemove(_) => Action::WorkspaceRemoveFailed(message),
        Effect::WorkspaceTree { relative_path } => Action::WorkspaceTreeFailed {
            relative_path: relative_path.clone(),
            message,
        },
        Effect::WorkspaceRead(_) => Action::WorkspaceFileReadFailed(message),
        Effect::WorkspaceMedia(_) => Action::WorkspaceMediaFailed(message),
        Effect::WorkspaceSearch { generation, .. } => Action::WorkspaceSearchFailed {
            message,
            generation: *generation,
        },
        Effect::WorkspaceMutation(_) => Action::WorkspaceOpFailed(message),
        Effect::WorkspaceOutline(_) => Action::WorkspaceOutlineFailed(message),
        Effect::ChangesStatus { generation, .. } => Action::ChangesStatusFailed {
            message,
            generation: *generation,
        },
        Effect::ChangesInit { generation, .. } => Action::ChangesInitFailed {
            message,
            generation: *generation,
        },
        Effect::ChangesPreview { generation, .. } => Action::ChangesPreviewFailed {
            message,
            generation: *generation,
        },
        Effect::ChangesGit {
            action, generation, ..
        } => Action::ChangesOperationFailed {
            message,
            operation: action.clone(),
            generation: *generation,
        },
        Effect::TerminalProfiles => Action::TerminalProfilesFailed(message),
        Effect::TerminalWslDetect { generation } => Action::TerminalWslDetectFailed {
            generation: *generation,
            message,
        },
        Effect::TerminalWslProbe { request_id, .. } => Action::TerminalWslProbeFailed {
            request_id: *request_id,
            message,
        },
        Effect::BrowserFetchState => Action::BrowserStateFailed(message),
        Effect::BrowserCreateTab { .. } => Action::BrowserCreateFailed(message),
        Effect::BrowserNavigate { .. }
        | Effect::BrowserBack { .. }
        | Effect::BrowserForward { .. }
        | Effect::BrowserReload { .. }
        | Effect::BrowserStop { .. }
        | Effect::BrowserFocus { .. }
        | Effect::BrowserClose { .. } => Action::BrowserActionFailed(message),
        Effect::BrowserResize { tab_id, .. } => Action::BrowserResizeFailed {
            tab_id: tab_id.clone(),
            message,
        },
        Effect::BrowserFetchFrame {
            tab_id,
            frame_id,
            generation,
            ..
        } => Action::BrowserFrameFailed {
            tab_id: tab_id.clone(),
            frame_id: *frame_id,
            generation: *generation,
            message,
        },
        Effect::BrowserFetchLibrary { generation } => Action::BrowserLibraryFailed {
            message,
            generation: *generation,
        },
        Effect::BrowserBookmarksAdd(_)
        | Effect::BrowserBookmarkToggle { .. }
        | Effect::BrowserBookmarkRemoveUrl(_)
        | Effect::BrowserBookmarkUpdate { .. }
        | Effect::BrowserBookmarkRemove { .. }
        | Effect::BrowserBookmarksDeleteAll
        | Effect::BrowserFolderCreate { .. }
        | Effect::BrowserFolderUpdate { .. }
        | Effect::BrowserFolderDelete(_)
        | Effect::BrowserHistoryRecord { .. }
        | Effect::BrowserHistoryDelete(_)
        | Effect::BrowserHistoryDeleteLevel { .. }
        | Effect::BrowserHistoryClear
        | Effect::BrowserSearchEngineSelect(_)
        | Effect::BrowserSearchEngineSave { .. }
        | Effect::BrowserSearchEngineDelete(_) => Action::BrowserLibraryActionFailed(message),
        Effect::BrowserPortScan { generation, .. } => Action::BrowserPortScanFailed {
            generation: *generation,
            message,
        },
        Effect::BrowserPortDetails { port, generation } => Action::BrowserPortDetailsFailed {
            port: *port,
            generation: *generation,
            message,
        },
        Effect::BrowserBackgroundLoad { path, generation } => Action::BrowserBackgroundFailed {
            path: path.clone(),
            generation: *generation,
            message,
        },
        Effect::BrowserCopyText { .. } => Action::BrowserCopyFailed(message),
        Effect::BrowserDownloadsFetch { generation } => Action::BrowserDownloadsFailed {
            generation: *generation,
            message,
        },
        Effect::BrowserDownloadSettingsFetch { generation } => {
            Action::BrowserDownloadSettingsFailed {
                generation: *generation,
                message,
            }
        }
        Effect::BrowserDownloadUpdateSettings { generation, .. } => {
            Action::BrowserDownloadSettingsUpdateFailed {
                generation: *generation,
                message,
            }
        }
        Effect::BrowserDownloadOpen { id }
        | Effect::BrowserDownloadShow { id }
        | Effect::BrowserDownloadRemove { id }
        | Effect::BrowserDownloadDeleteFile { id }
        | Effect::BrowserDownloadPause { id }
        | Effect::BrowserDownloadResume { id }
        | Effect::BrowserDownloadCancel { id }
        | Effect::BrowserDownloadRedownload { id, .. } => Action::BrowserDownloadActionFailed {
            id: Some(id.clone()),
            message,
        },
        Effect::BrowserBookmarksImportFile { .. } | Effect::BrowserBookmarksExportFile { .. } => {
            Action::BrowserBookmarksTransferFailed(message)
        }
        Effect::DshResolveAuthUrl { .. } => Action::BrowserAuthUrlFailed(message),
        Effect::BrowserDownloadClearHistory | Effect::BrowserDownloadOpenFolder => {
            Action::BrowserDownloadActionFailed { id: None, message }
        }
        Effect::BrowserPointerInput(_)
        | Effect::BrowserWheelInput(_)
        | Effect::BrowserKeyInput(_)
        | Effect::BrowserImeInput(_)
        | Effect::BrowserFocusInput(_)
        | Effect::BrowserClipboardInput(_)
        | Effect::BrowserFetchContentScripts { .. }
        | Effect::BrowserEvaluateScript { .. }
        | Effect::BrowserReorderTabs { .. }
        | Effect::BrowserMoveBookmark { .. } => Action::BrowserActionFailed(message),
        Effect::TerminalCreate { .. } => Action::TerminalCreateFailed(message),
        Effect::TerminalInput { .. } => Action::TerminalInputFailed(message),
        Effect::TerminalKey(request) => Action::TerminalKeyFailed {
            session_id: request.session_id.clone(),
            message,
        },
        Effect::TerminalPaste(request) => Action::TerminalPasteFailed {
            session_id: request.session_id.clone(),
            message,
        },
        Effect::TerminalMouse(request) => Action::TerminalMouseFailed {
            session_id: request.session_id.clone(),
            message,
        },
        Effect::TerminalFocus(request) => Action::TerminalFocusFailed {
            session_id: request.session_id.clone(),
            message,
        },
        Effect::TerminalEvents { session_id, .. } => Action::TerminalEventsFailed {
            session_id: session_id.clone(),
            message,
        },
        Effect::TerminalGraphics { session_id } => Action::TerminalGraphicsFailed {
            session_id: session_id.clone(),
            message,
        },
        Effect::TerminalSnapshot { .. } => Action::TerminalSnapshotFailed(message),
        Effect::TerminalKill { session_id } => Action::TerminalKillFailed {
            session_id: session_id.clone(),
            message,
        },
        Effect::TerminalResize { session_id, .. } => Action::TerminalResizeFailed {
            session_id: session_id.clone(),
            message,
        },
        Effect::WorkspaceSaveFile { .. } => {
            if message.starts_with("conflict:") {
                Action::WorkspaceEditorConflict(message)
            } else {
                Action::WorkspaceEditorSaveFailed(message)
            }
        }
        Effect::ClipboardRemove(_)
        | Effect::ClipboardClear
        | Effect::ClipboardWrite(_)
        | Effect::ClipboardUpdate { .. } => Action::ClipboardActionFailed(message),
        Effect::SelectSource { dep, .. }
        | Effect::SetCustomPath { dep, .. }
        | Effect::Recheck { dep: Some(dep) }
        | Effect::Install(dep)
        | Effect::Uninstall(dep)
        | Effect::Cancel(dep) => Action::RequestFailed {
            dep: Some(dep.clone()),
            message,
        },
        Effect::WizardDone(_) => Action::WizardFailed(message),
        Effect::FetchPlugins { generation } => Action::PluginListFailed {
            message,
            generation: *generation,
        },
        Effect::PluginImport { .. } => Action::PluginImportFailed(message),
        Effect::PluginSetStatus { id, .. } => Action::PluginActionFailed {
            id: Some(id.clone()),
            operation: "status".into(),
            message,
        },
        Effect::PluginSetGrants { id, .. } => Action::PluginActionFailed {
            id: Some(id.clone()),
            operation: "grants".into(),
            message,
        },
        Effect::PluginStorageClear { id } => Action::PluginActionFailed {
            id: Some(id.clone()),
            operation: "storage-clear".into(),
            message,
        },
        Effect::PluginUninstall { id } => Action::PluginActionFailed {
            id: Some(id.clone()),
            operation: "uninstall".into(),
            message,
        },
        Effect::PluginRestore { id } => Action::PluginActionFailed {
            id: Some(id.clone()),
            operation: "restore".into(),
            message,
        },
        Effect::FetchPluginIcon { id, .. } => Action::PluginIconFailed { id: id.clone() },
        Effect::FetchDownloadSourceStatus { generation } => Action::NetworkStatusFailed {
            message,
            generation: *generation,
        },
        Effect::SaveDownloadSourceConfig(_) => Action::NetworkSaveFailed(message),
        Effect::TestDownloadSource { .. } => Action::NetworkTestFailed(message),
        Effect::FetchHarnessSnapshot { kind, generation } => Action::HarnessSnapshotFailed {
            kind: *kind,
            generation: *generation,
            message,
        },
        Effect::HarnessInstallVersion {
            kind,
            version,
            select,
        } => Action::HarnessMutationFailed {
            kind: *kind,
            outcome: if *select {
                HarnessMutationOutcome::Install
            } else {
                HarnessMutationOutcome::Reinstall
            },
            row: version.clone(),
            message,
        },
        Effect::HarnessUpdate { kind } => Action::HarnessMutationFailed {
            kind: *kind,
            outcome: HarnessMutationOutcome::Update,
            row: "update".to_string(),
            message,
        },
        Effect::HarnessRevertVersion { kind, version } => Action::HarnessMutationFailed {
            kind: *kind,
            outcome: HarnessMutationOutcome::Revert,
            row: version.clone(),
            message,
        },
        Effect::HarnessUninstallVersion { kind, version } => Action::HarnessMutationFailed {
            kind: *kind,
            outcome: HarnessMutationOutcome::Uninstall,
            row: version.clone(),
            message,
        },
        Effect::HarnessReinstallVersion { kind, version } => Action::HarnessMutationFailed {
            kind: *kind,
            outcome: HarnessMutationOutcome::Reinstall,
            row: version.clone(),
            message,
        },
        Effect::HarnessCancelTask { kind } => Action::HarnessCancelFailed {
            kind: *kind,
            message,
        },
        Effect::FetchHarnessVersionTask { kind } => Action::HarnessTaskFailed {
            kind: *kind,
            message,
        },
        Effect::SetHarnessVersionSource { kind, .. } => Action::HarnessSourceModeFailed {
            kind: *kind,
            message,
        },
        Effect::HarnessGroupReset { kind } => Action::HarnessGroupResetFailed {
            kind: *kind,
            message,
        },
        Effect::SetHarnessIsolatedSessionDb { .. } => Action::HarnessIsolatedFailed { message },
        Effect::DshOpen { generation, .. } => Action::DshOpenFailed {
            generation: *generation,
            message,
        },
        Effect::DshRestart { generation, .. } => Action::DshRestartFailed {
            generation: *generation,
            message,
        },
        Effect::FetchDshRunning { generation } => Action::DshRunningFailed {
            generation: *generation,
        },
    }
}

/// Turn an HTTP base URL into the events WebSocket URL.
pub fn events_url(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    if let Some(rest) = trimmed.strip_prefix("https://") {
        format!("wss://{rest}/api/v1/events")
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        format!("ws://{rest}/api/v1/events")
    } else if trimmed.starts_with("ws://") || trimmed.starts_with("wss://") {
        format!("{trimmed}/api/v1/events")
    } else {
        format!("ws://{trimmed}/api/v1/events")
    }
}

/// Normalize a configured server URL. Empty values mean "not configured".
pub fn normalize_base(raw: &str) -> Option<String> {
    let value = raw.trim().trim_end_matches('/');
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native;

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;

    pub fn perform(_base: Option<&str>, effect: &Effect) -> Vec<Action> {
        vec![failure_action(
            effect,
            "wasm build: remote server transport is not configured in this slice".into(),
        )]
    }

    pub fn start_event_stream<F, S>(_base: String, _on_event: F, _on_status: S)
    where
        F: Fn(EventEnvelope) + Send + Sync + 'static,
        S: Fn(bool) + Send + Sync + 'static,
    {
    }

    pub fn probe_events(_base: &str) -> bool {
        false
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::{perform, probe_events, start_event_stream};
#[cfg(target_arch = "wasm32")]
pub use web::{perform, probe_events, start_event_stream};

#[cfg(test)]
mod tests {
    use super::*;
    use adlo_protocol::PreferencesPatch;
    use adlo_protocol::WizardDoneAction;

    #[test]
    fn server_url_normalization_and_event_url_are_stable() {
        assert_eq!(
            normalize_base("  http://127.0.0.1:4000/  "),
            Some("http://127.0.0.1:4000".into())
        );
        assert_eq!(normalize_base("   "), None);
        assert_eq!(
            events_url("http://127.0.0.1:4000/"),
            "ws://127.0.0.1:4000/api/v1/events"
        );
        assert_eq!(
            events_url("https://adlo.example"),
            "wss://adlo.example/api/v1/events"
        );
    }

    #[test]
    fn failures_map_to_the_right_state_bucket() {
        assert!(matches!(
            failure_action(&Effect::BrowserDownloadsFetch { generation: 3 }, "x".into()),
            Action::BrowserDownloadsFailed { generation: 3, .. }
        ));
        assert!(matches!(
            failure_action(
                &Effect::BrowserDownloadSettingsFetch { generation: 4 },
                "x".into()
            ),
            Action::BrowserDownloadSettingsFailed { generation: 4, .. }
        ));
        assert!(matches!(
            failure_action(
                &Effect::BrowserDownloadUpdateSettings {
                    request: adlo_protocol::BrowserDownloadSettingsRequest::default(),
                    generation: 5,
                },
                "x".into()
            ),
            Action::BrowserDownloadSettingsUpdateFailed { generation: 5, .. }
        ));
        assert!(matches!(
            failure_action(
                &Effect::BrowserDownloadOpen { id: "d1".into() },
                "x".into()
            ),
            Action::BrowserDownloadActionFailed { id: Some(id), .. } if id == "d1"
        ));
        assert!(matches!(
            failure_action(
                &Effect::BrowserDownloadPause { id: "d1".into() },
                "x".into()
            ),
            Action::BrowserDownloadActionFailed { id: Some(id), .. } if id == "d1"
        ));
        assert!(matches!(
            failure_action(
                &Effect::BrowserDownloadRedownload {
                    id: "d1".into(),
                    tab_id: None,
                },
                "x".into()
            ),
            Action::BrowserDownloadActionFailed { id: Some(id), .. } if id == "d1"
        ));
        assert!(matches!(
            failure_action(&Effect::BrowserDownloadClearHistory, "x".into()),
            Action::BrowserDownloadActionFailed { id: None, .. }
        ));
        assert!(matches!(
            failure_action(&Effect::BrowserDownloadOpenFolder, "x".into()),
            Action::BrowserDownloadActionFailed { id: None, .. }
        ));
        assert!(matches!(
            failure_action(&Effect::Install("node".into()), "x".into()),
            Action::RequestFailed { dep: Some(_), .. }
        ));
        assert!(matches!(
            failure_action(
                &Effect::PatchPreferences {
                    patch: PreferencesPatch::default(),
                    refresh_env: false
                },
                "x".into()
            ),
            Action::PreferencesFailed(_)
        ));
        assert!(matches!(
            failure_action(&Effect::Recheck { dep: None }, "x".into()),
            Action::EnvFailed(_)
        ));
        assert!(matches!(
            failure_action(&Effect::WizardDone(WizardDoneAction::Completed), "x".into()),
            Action::WizardFailed(_)
        ));
        assert!(matches!(
            failure_action(&Effect::Bootstrap, "x".into()),
            Action::BootstrapFailed(_)
        ));
    }

    #[test]
    fn browser_input_failures_map_to_browser_action_failed() {
        use adlo_protocol::{
            BrowserFocusInput, BrowserImeInput, BrowserKeyInput, BrowserPointerInput,
            BrowserWheelInput,
        };
        let effects = [
            Effect::BrowserPointerInput(BrowserPointerInput::default()),
            Effect::BrowserWheelInput(BrowserWheelInput::default()),
            Effect::BrowserKeyInput(BrowserKeyInput::default()),
            Effect::BrowserImeInput(BrowserImeInput::default()),
            Effect::BrowserFocusInput(BrowserFocusInput::default()),
        ];
        for effect in effects {
            match failure_action(&effect, "unavailable: engine disconnected".into()) {
                Action::BrowserActionFailed(message) => {
                    assert_eq!(message, "unavailable: engine disconnected");
                }
                other => panic!("unexpected failure action: {other:?}"),
            }
        }
    }
}
