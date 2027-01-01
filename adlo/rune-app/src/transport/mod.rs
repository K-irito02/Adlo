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
        Effect::BrowserDownloadClearHistory | Effect::BrowserDownloadOpenFolder => {
            Action::BrowserDownloadActionFailed { id: None, message }
        }
        Effect::BrowserPointerInput(_)
        | Effect::BrowserWheelInput(_)
        | Effect::BrowserKeyInput(_)
        | Effect::BrowserImeInput(_)
        | Effect::BrowserFocusInput(_) => Action::BrowserActionFailed(message),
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
mod native {
    use std::time::Duration;

    use adlo_protocol::{
        ApiError, BrowserBookmarksSnapshot, BrowserCreateFolderRequest, BrowserDeleteFolderRequest,
        BrowserDownloadRecord, BrowserDownloadRedownloadRequest, BrowserDownloadRequest,
        BrowserDownloadSettings, BrowserFrameQuery, BrowserHistoryDeleteRequest,
        BrowserHistoryRecordRequest, BrowserHistoryResponse, BrowserNavigateRequest,
        BrowserPortDetails, BrowserPortDetailsQuery, BrowserPortScanQuery, BrowserPortScanResponse,
        BrowserRemoveBookmarkRequest, BrowserRemoveBookmarkUrlRequest, BrowserResizeRequest,
        BrowserSearchEngineDeleteRequest, BrowserSearchEngineSaveRequest,
        BrowserSearchEngineSelectRequest, BrowserSearchEnginesSnapshot, BrowserState, BrowserTab,
        BrowserTabRequest, BrowserToggleBookmarkRequest, BrowserUpdateBookmarkRequest,
        BrowserUpdateFolderRequest, ClipboardIdRequest, ClipboardItem, ClipboardListResponse,
        ClipboardUpdateRequest, DefaultBrowserStatus, DepRequest, DownloadSourceConfig,
        DownloadSourceStatus, DshOpenRequest, DshOpenResponse, DshRestartRequest,
        DshRestartResponse, DshRunningResponse, EnvStatusResponse, EnvTask, GitSnapshot,
        HarnessInstallVersionRequest, HarnessSettingsSnapshot, HarnessSourceMode,
        HarnessVersionRequest, HarnessVersionSourceRequest, HarnessVersionTaskResponse,
        HealthResponse, OpencodeIsolatedSessionDbRequest, OpencodeIsolatedSessionDbState,
        PluginAssetQuery, PluginBuiltin, PluginGrantsRequest, PluginIdRequest, PluginImportRequest,
        PluginStatusRequest, PluginSummary, Preferences, RecheckRequest, SelectSourceRequest,
        SetCustomPathRequest, SourceTestRequest, SourceTestResult, StorageStatus, SystemSnapshot,
        TerminalCreateRequest, TerminalEventsQuery, TerminalEventsResponse,
        TerminalGraphicsResponse, TerminalInputRequest, TerminalResizeRequest, TerminalSessionInfo,
        TerminalSessionRequest, TerminalSnapshot, TerminalSnapshotQuery, UiState,
        UpdateCheckRequest, UpdateCheckResult, WizardDoneAction, WizardDoneRequest, WizardState,
        WorkspaceChangePreview, WorkspaceCreateFileRequest, WorkspaceEntryRequest,
        WorkspaceFileDocument, WorkspaceFileNameSearchResponse, WorkspaceGitCommitRequest,
        WorkspaceGitFileRequest, WorkspaceGitInitRequest, WorkspaceGitRepoRequest,
        WorkspaceGitRequest, WorkspaceIdRequest, WorkspaceMediaQuery, WorkspaceMeta,
        WorkspaceOutlineItem, WorkspacePathPairRequest, WorkspacePathRequest,
        WorkspaceRemovedResponse, WorkspaceRenameRequest, WorkspaceSearchResponse,
        WorkspaceTreeQuery, WorkspaceTreeResponse, WorkspaceUpdateFileRequest, WslDetectionResult,
    };
    use futures::{SinkExt, StreamExt};
    use reqwest::Method;
    use reqwest::blocking::{Client, RequestBuilder};

    use super::*;
    use crate::features::changes::GitAction;
    use crate::features::files::{FilesSearchMode, WorkspaceMutation};

    fn client() -> Result<Client, String> {
        Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| format!("http client: {error}"))
    }

    fn parse<T: serde::de::DeserializeOwned>(
        response: reqwest::blocking::Response,
    ) -> Result<T, String> {
        let status = response.status();
        let bytes = response
            .bytes()
            .map_err(|error| format!("read response: {error}"))?;
        if status.is_success() {
            return serde_json::from_slice(&bytes)
                .map_err(|error| format!("invalid response JSON: {error}"));
        }
        match serde_json::from_slice::<ApiError>(&bytes) {
            Ok(error) => Err(format!("{}: {}", error.code.as_str(), error.message)),
            Err(_) => Err(format!(
                "HTTP {}: {}",
                status.as_u16(),
                String::from_utf8_lossy(&bytes)
            )),
        }
    }

    fn execute<T: serde::de::DeserializeOwned>(request: RequestBuilder) -> Result<T, String> {
        let response = request
            .send()
            .map_err(|error| format!("request failed: {error}"))?;
        parse(response)
    }

    fn url(base: &str, path: &str) -> String {
        format!("{}/api/v1{path}", base.trim_end_matches('/'))
    }

    fn get<T: serde::de::DeserializeOwned>(base: &str, path: &str) -> Result<T, String> {
        execute(client()?.get(url(base, path)))
    }

    fn get_query<T: serde::de::DeserializeOwned, Q: serde::Serialize>(
        base: &str,
        path: &str,
        query: &Q,
    ) -> Result<T, String> {
        execute(client()?.get(url(base, path)).query(query))
    }

    fn get_bytes(base: &str, path: &str) -> Result<Vec<u8>, String> {
        let response = client()?
            .get(url(base, path))
            .send()
            .map_err(|error| format!("request failed: {error}"))?;
        let status = response.status();
        let bytes = response
            .bytes()
            .map_err(|error| format!("read response: {error}"))?;
        if status.is_success() {
            Ok(bytes.to_vec())
        } else {
            Err(format!("HTTP {}", status.as_u16()))
        }
    }

    fn get_bytes_query<Q: serde::Serialize>(
        base: &str,
        path: &str,
        query: &Q,
    ) -> Result<Vec<u8>, String> {
        let response = client()?
            .get(url(base, path))
            .query(query)
            .send()
            .map_err(|error| format!("request failed: {error}"))?;
        let status = response.status();
        let bytes = response
            .bytes()
            .map_err(|error| format!("read response: {error}"))?;
        if status.is_success() {
            Ok(bytes.to_vec())
        } else {
            Err(format!("HTTP {}", status.as_u16()))
        }
    }

    fn get_bytes_query_optional<Q: serde::Serialize>(
        base: &str,
        path: &str,
        query: &Q,
    ) -> Result<Option<Vec<u8>>, String> {
        let response = client()?
            .get(url(base, path))
            .query(query)
            .send()
            .map_err(|error| format!("request failed: {error}"))?;
        let status = response.status();
        let bytes = response
            .bytes()
            .map_err(|error| format!("read response: {error}"))?;
        if status.as_u16() == 204 {
            return Ok(None);
        }
        if status.is_success() {
            return Ok(Some(bytes.to_vec()));
        }
        match serde_json::from_slice::<ApiError>(&bytes) {
            Ok(error) => Err(format!("{}: {}", error.code.as_str(), error.message)),
            Err(_) => Err(format!("HTTP {}", status.as_u16())),
        }
    }

    fn send<T: serde::de::DeserializeOwned>(
        base: &str,
        method: Method,
        path: &str,
        body: &impl serde::Serialize,
    ) -> Result<T, String> {
        let request = client()?.request(method, url(base, path)).json(body);
        execute(request)
    }

    #[cfg(windows)]
    fn write_text_to_clipboard(text: &str) -> Result<(), String> {
        use clipboard_win::{Clipboard, raw};
        let _clipboard = Clipboard::new_attempts(10)
            .map_err(|error| format!("clipboard open failed: {error}"))?;
        clipboard_win::empty().map_err(|error| format!("clipboard clear failed: {error}"))?;
        raw::set_string(text).map_err(|error| format!("clipboard text write: {error}"))
    }

    #[cfg(not(windows))]
    fn write_text_to_clipboard(_text: &str) -> Result<(), String> {
        Err("clipboard text write is not supported on this platform".to_string())
    }

    fn read_background_file(path: &str, generation: u64) -> Result<Vec<Action>, String> {
        const MAX_BACKGROUND_BYTES: u64 = 64 * 1024 * 1024;
        let metadata = std::fs::metadata(path)
            .map_err(|error| format!("background image read failed: {error}"))?;
        if metadata.len() > MAX_BACKGROUND_BYTES {
            return Err("background image exceeds the 64 MiB limit".to_string());
        }
        let bytes = std::fs::read(path)
            .map_err(|error| format!("background image read failed: {error}"))?;
        Ok(vec![Action::BrowserBackgroundLoaded {
            path: path.to_string(),
            generation,
            bytes,
        }])
    }

    /// Effects that use only local host capabilities and need no server URL.
    fn perform_local(effect: &Effect) -> Option<Vec<Action>> {
        match effect {
            Effect::BrowserBackgroundLoad { path, generation } => {
                Some(match read_background_file(path, *generation) {
                    Ok(actions) => actions,
                    Err(message) => vec![Action::BrowserBackgroundFailed {
                        path: path.clone(),
                        generation: *generation,
                        message,
                    }],
                })
            }
            Effect::BrowserCopyText { text } => Some(match write_text_to_clipboard(text) {
                Ok(()) => Vec::new(),
                Err(message) => vec![Action::BrowserCopyFailed(message)],
            }),
            _ => None,
        }
    }

    fn perform_native(base: &str, effect: &Effect) -> Result<Vec<Action>, String> {
        match effect {
            Effect::Bootstrap => {
                let health: HealthResponse = get(base, "/health")?;
                let preferences: Preferences = get(base, "/preferences")?;
                let env: EnvStatusResponse = get(base, "/env/status")?;
                let ui_state: UiState = get(base, "/ui-state")?;
                Ok(vec![Action::BootstrapLoaded(
                    crate::app::state::BootstrapData {
                        health,
                        preferences,
                        env,
                        ui_state,
                    },
                )])
            }
            Effect::FetchEnv => {
                let env: EnvStatusResponse = get(base, "/env/status")?;
                Ok(vec![Action::EnvLoaded(env)])
            }
            Effect::PatchPreferences { patch, refresh_env } => {
                let preferences: Preferences = send(base, Method::PATCH, "/preferences", patch)?;
                Ok(vec![Action::PreferencesPatched {
                    preferences,
                    refresh_env: *refresh_env,
                }])
            }
            Effect::PersistUiState(ui_state) => {
                let _: UiState = send(base, Method::PUT, "/ui-state", ui_state)?;
                Ok(Vec::new())
            }
            Effect::FetchClipboard { .. } => {
                let response: ClipboardListResponse = get(base, "/clipboard/list?limit=500")?;
                Ok(vec![Action::ClipboardLoaded(response)])
            }
            Effect::FetchClipboardThumb(id) => {
                let bytes = get_bytes(base, &format!("/clipboard/items/{id}/thumb"))?;
                Ok(vec![Action::ClipboardThumbLoaded {
                    id: id.clone(),
                    bytes,
                }])
            }
            Effect::FetchClipboardImage(id) => {
                let bytes = get_bytes(base, &format!("/clipboard/items/{id}/image"))?;
                Ok(vec![Action::ClipboardImageLoaded {
                    id: id.clone(),
                    bytes,
                }])
            }
            Effect::ClipboardRemove(id) => {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/clipboard/remove",
                    &ClipboardIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::ClipboardFetch { silent: true }])
            }
            Effect::ClipboardClear => {
                let _: usize = send(
                    base,
                    Method::POST,
                    "/clipboard/clear",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::ClipboardFetch { silent: true }])
            }
            Effect::ClipboardWrite(id) => {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/clipboard/write",
                    &ClipboardIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::ClipboardFetch { silent: true }])
            }
            Effect::ClipboardUpdate { id, content } => {
                let _: ClipboardItem = send(
                    base,
                    Method::POST,
                    "/clipboard/update",
                    &ClipboardUpdateRequest {
                        id: id.clone(),
                        content: content.clone(),
                    },
                )?;
                Ok(vec![Action::ClipboardFetch { silent: true }])
            }
            Effect::FetchSysmon => {
                let snapshot: SystemSnapshot = get(base, "/sysmon/snapshot")?;
                Ok(vec![Action::SysmonLoaded(snapshot)])
            }
            Effect::FetchWorkspace => {
                let current: Option<WorkspaceMeta> = get(base, "/workspace/current")?;
                let list: Vec<WorkspaceMeta> = get(base, "/workspace/list")?;
                Ok(vec![
                    Action::WorkspaceListLoaded(list),
                    Action::WorkspaceLoaded(current),
                ])
            }
            Effect::WorkspaceOpen(path) => {
                let meta: WorkspaceMeta = send(
                    base,
                    Method::POST,
                    "/workspace/open",
                    &WorkspacePathRequest {
                        workspace_path: path.clone(),
                        create: false,
                    },
                )?;
                let list: Vec<WorkspaceMeta> = get(base, "/workspace/list")?;
                Ok(vec![
                    Action::WorkspaceListLoaded(list),
                    Action::WorkspaceLoaded(Some(meta)),
                ])
            }
            Effect::WorkspaceAdd(path) => {
                let _meta: WorkspaceMeta = send(
                    base,
                    Method::POST,
                    "/workspace/add",
                    &WorkspacePathRequest {
                        workspace_path: path.clone(),
                        create: false,
                    },
                )?;
                let list: Vec<WorkspaceMeta> = get(base, "/workspace/list")?;
                Ok(vec![Action::WorkspaceListLoaded(list)])
            }
            Effect::WorkspaceRemove(id) => {
                let response: WorkspaceRemovedResponse = send(
                    base,
                    Method::POST,
                    "/workspace/remove",
                    &WorkspaceIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::WorkspaceRemoved {
                    removed: response.removed,
                    current: response.current,
                    workspaces: response.workspaces,
                }])
            }
            Effect::WorkspaceTree { relative_path } => {
                let response: WorkspaceTreeResponse = get_query(
                    base,
                    "/workspace/tree",
                    &WorkspaceTreeQuery {
                        workspace_path: None,
                        relative_path: relative_path.clone(),
                    },
                )?;
                Ok(vec![Action::WorkspaceTreeLoaded {
                    relative_path: relative_path.clone(),
                    response,
                }])
            }
            Effect::WorkspaceRead(relative_path) => {
                let document: WorkspaceFileDocument = send(
                    base,
                    Method::POST,
                    "/workspace/read",
                    &WorkspaceEntryRequest {
                        relative_path: relative_path.clone(),
                        workspace_path: None,
                    },
                )?;
                Ok(vec![Action::WorkspaceFileLoaded(document)])
            }
            Effect::WorkspaceMedia(relative_path) => {
                let bytes = get_bytes_query(
                    base,
                    "/workspace/media",
                    &WorkspaceMediaQuery {
                        relative_path: relative_path.clone(),
                        workspace_path: None,
                    },
                )?;
                Ok(vec![Action::WorkspaceMediaLoaded {
                    path: relative_path.clone(),
                    bytes,
                }])
            }
            Effect::WorkspaceSaveFile {
                relative_path,
                content,
                expected_modified_at,
            } => {
                let document: WorkspaceFileDocument = send(
                    base,
                    Method::POST,
                    "/workspace/update-file",
                    &WorkspaceUpdateFileRequest {
                        relative_path: relative_path.clone(),
                        content: content.clone(),
                        expected_modified_at: Some(*expected_modified_at),
                        workspace_path: None,
                    },
                )?;
                Ok(vec![Action::WorkspaceEditorSaved(document)])
            }
            Effect::WorkspaceSearch {
                request,
                mode,
                generation,
            } => match mode {
                FilesSearchMode::FileNames => {
                    let response: WorkspaceFileNameSearchResponse =
                        send(base, Method::POST, "/workspace/search-file-names", request)?;
                    if request.offset.is_some() {
                        Ok(vec![Action::WorkspaceFileNameSearchMoreLoaded {
                            response,
                            generation: *generation,
                        }])
                    } else {
                        Ok(vec![Action::WorkspaceFileNameSearchLoaded {
                            response,
                            generation: *generation,
                        }])
                    }
                }
                FilesSearchMode::Content => {
                    let response: WorkspaceSearchResponse =
                        send(base, Method::POST, "/workspace/search-in-files", request)?;
                    if request.offset.is_some() {
                        Ok(vec![Action::WorkspaceContentSearchMoreLoaded {
                            response,
                            generation: *generation,
                        }])
                    } else {
                        Ok(vec![Action::WorkspaceContentSearchLoaded {
                            response,
                            generation: *generation,
                        }])
                    }
                }
            },
            Effect::WorkspaceMutation(mutation) => match mutation {
                WorkspaceMutation::CreateFile { relative_path } => {
                    let document: WorkspaceFileDocument = send(
                        base,
                        Method::POST,
                        "/workspace/file",
                        &WorkspaceCreateFileRequest {
                            relative_path: relative_path.clone(),
                            content: None,
                            workspace_path: None,
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded {
                        path: Some(document.path),
                    }])
                }
                WorkspaceMutation::CreateFolder { relative_path } => {
                    let _: bool = send(
                        base,
                        Method::POST,
                        "/workspace/folder",
                        &WorkspaceEntryRequest {
                            relative_path: relative_path.clone(),
                            workspace_path: None,
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded {
                        path: Some(relative_path.clone()),
                    }])
                }
                WorkspaceMutation::Rename {
                    relative_path,
                    new_name,
                } => {
                    let path: String = send(
                        base,
                        Method::POST,
                        "/workspace/rename",
                        &WorkspaceRenameRequest {
                            relative_path: relative_path.clone(),
                            new_name: new_name.clone(),
                            workspace_path: None,
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded { path: Some(path) }])
                }
                WorkspaceMutation::Delete { relative_path } => {
                    let _: bool = send(
                        base,
                        Method::POST,
                        "/workspace/delete",
                        &WorkspaceEntryRequest {
                            relative_path: relative_path.clone(),
                            workspace_path: None,
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded { path: None }])
                }
                WorkspaceMutation::Duplicate {
                    relative_path,
                    new_path,
                    target_workspace_path,
                } => {
                    let _: bool = send(
                        base,
                        Method::POST,
                        "/workspace/duplicate",
                        &WorkspacePathPairRequest {
                            relative_path: relative_path.clone(),
                            new_path: new_path.clone(),
                            workspace_path: None,
                            target_workspace_path: target_workspace_path.clone(),
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded {
                        path: Some(new_path.clone()),
                    }])
                }
                WorkspaceMutation::Move {
                    relative_path,
                    new_path,
                    target_workspace_path,
                } => {
                    let _: bool = send(
                        base,
                        Method::POST,
                        "/workspace/move",
                        &WorkspacePathPairRequest {
                            relative_path: relative_path.clone(),
                            new_path: new_path.clone(),
                            workspace_path: None,
                            target_workspace_path: target_workspace_path.clone(),
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded {
                        path: Some(new_path.clone()),
                    }])
                }
            },
            Effect::WorkspaceOutline(relative_path) => {
                let items: Vec<WorkspaceOutlineItem> = send(
                    base,
                    Method::POST,
                    "/workspace/outline",
                    &WorkspaceEntryRequest {
                        relative_path: relative_path.clone(),
                        workspace_path: None,
                    },
                )?;
                Ok(vec![Action::WorkspaceOutlineLoaded {
                    path: relative_path.clone(),
                    items,
                }])
            }
            Effect::ChangesStatus {
                workspace_path,
                generation,
            } => {
                let snapshot: GitSnapshot = send(
                    base,
                    Method::POST,
                    "/workspace/git/status",
                    &WorkspaceGitRequest {
                        workspace_path: Some(workspace_path.clone()),
                    },
                )?;
                Ok(vec![Action::ChangesStatusLoaded {
                    snapshot,
                    generation: *generation,
                }])
            }
            Effect::ChangesInit {
                workspace_path,
                generation,
            } => {
                let snapshot: GitSnapshot = send(
                    base,
                    Method::POST,
                    "/workspace/git/init",
                    &WorkspaceGitInitRequest {
                        workspace_path: workspace_path.clone(),
                    },
                )?;
                Ok(vec![Action::ChangesInitSucceeded {
                    snapshot,
                    generation: *generation,
                }])
            }
            Effect::ChangesPreview {
                workspace_path,
                relative_path,
                generation,
            } => {
                let preview: WorkspaceChangePreview = send(
                    base,
                    Method::POST,
                    "/workspace/change-preview",
                    &WorkspaceEntryRequest {
                        relative_path: relative_path.clone(),
                        workspace_path: Some(workspace_path.clone()),
                    },
                )?;
                Ok(vec![Action::ChangesPreviewLoaded {
                    preview,
                    generation: *generation,
                }])
            }
            Effect::ChangesGit {
                workspace_path,
                action,
                generation,
            } => {
                let snapshot: GitSnapshot = match action {
                    GitAction::StageFile { relative_path } => send(
                        base,
                        Method::POST,
                        "/workspace/git/stage",
                        &WorkspaceGitFileRequest {
                            relative_path: relative_path.clone(),
                            workspace_path: Some(workspace_path.clone()),
                        },
                    )?,
                    GitAction::UnstageFile { relative_path } => send(
                        base,
                        Method::POST,
                        "/workspace/git/unstage",
                        &WorkspaceGitFileRequest {
                            relative_path: relative_path.clone(),
                            workspace_path: Some(workspace_path.clone()),
                        },
                    )?,
                    GitAction::DiscardFile { relative_path } => send(
                        base,
                        Method::POST,
                        "/workspace/git/discard",
                        &WorkspaceGitFileRequest {
                            relative_path: relative_path.clone(),
                            workspace_path: Some(workspace_path.clone()),
                        },
                    )?,
                    GitAction::StageAll => send(
                        base,
                        Method::POST,
                        "/workspace/git/stage-all",
                        &WorkspaceGitRepoRequest {
                            workspace_path: workspace_path.clone(),
                        },
                    )?,
                    GitAction::UnstageAll => send(
                        base,
                        Method::POST,
                        "/workspace/git/unstage-all",
                        &WorkspaceGitRepoRequest {
                            workspace_path: workspace_path.clone(),
                        },
                    )?,
                    GitAction::DiscardAll => send(
                        base,
                        Method::POST,
                        "/workspace/git/discard-all",
                        &WorkspaceGitRepoRequest {
                            workspace_path: workspace_path.clone(),
                        },
                    )?,
                    GitAction::Commit { message, stage_all } => send(
                        base,
                        Method::POST,
                        "/workspace/git/commit",
                        &WorkspaceGitCommitRequest {
                            workspace_path: workspace_path.clone(),
                            message: message.clone(),
                            stage_all: *stage_all,
                        },
                    )?,
                };
                Ok(vec![Action::ChangesOperationSucceeded {
                    snapshot,
                    operation: action.clone(),
                    generation: *generation,
                }])
            }
            Effect::BrowserFetchState => {
                let browser_state: BrowserState = get(base, "/browser/state")?;
                Ok(vec![Action::BrowserStateLoaded(browser_state)])
            }
            Effect::BrowserCreateTab {
                request,
                center_tab_id,
            } => {
                let tab: BrowserTab = send(base, Method::POST, "/browser/tabs", request)?;
                Ok(vec![Action::BrowserTabCreated {
                    tab,
                    center_tab_id: center_tab_id.clone(),
                }])
            }
            Effect::BrowserNavigate { tab_id, url } => {
                let tab: BrowserTab = send(
                    base,
                    Method::POST,
                    "/browser/navigate",
                    &BrowserNavigateRequest {
                        tab_id: tab_id.clone(),
                        url: url.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserTabUpdated(tab)])
            }
            Effect::BrowserBack { tab_id } => {
                let tab: BrowserTab = send(
                    base,
                    Method::POST,
                    "/browser/back",
                    &BrowserTabRequest {
                        tab_id: tab_id.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserTabUpdated(tab)])
            }
            Effect::BrowserForward { tab_id } => {
                let tab: BrowserTab = send(
                    base,
                    Method::POST,
                    "/browser/forward",
                    &BrowserTabRequest {
                        tab_id: tab_id.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserTabUpdated(tab)])
            }
            Effect::BrowserReload { tab_id } => {
                let tab: BrowserTab = send(
                    base,
                    Method::POST,
                    "/browser/reload",
                    &BrowserTabRequest {
                        tab_id: tab_id.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserTabUpdated(tab)])
            }
            Effect::BrowserStop { tab_id } => {
                let tab: BrowserTab = send(
                    base,
                    Method::POST,
                    "/browser/stop",
                    &BrowserTabRequest {
                        tab_id: tab_id.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserTabUpdated(tab)])
            }
            Effect::BrowserFocus { tab_id } => {
                let tab: BrowserTab = send(
                    base,
                    Method::POST,
                    "/browser/focus",
                    &BrowserTabRequest {
                        tab_id: tab_id.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserTabUpdated(tab)])
            }
            Effect::BrowserClose { tab_id } => {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/close",
                    &BrowserTabRequest {
                        tab_id: tab_id.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserClosed {
                    tab_id: tab_id.clone(),
                    ok: true,
                }])
            }
            Effect::BrowserResize {
                tab_id,
                width_pt,
                height_pt,
                scale,
            } => {
                let tab: BrowserTab = send(
                    base,
                    Method::POST,
                    "/browser/resize",
                    &BrowserResizeRequest {
                        tab_id: tab_id.clone(),
                        width_pt: Some(*width_pt),
                        height_pt: Some(*height_pt),
                        scale: Some(*scale),
                    },
                )?;
                Ok(vec![Action::BrowserTabUpdated(tab)])
            }
            Effect::BrowserFetchFrame {
                tab_id,
                frame_id,
                generation,
                width,
                height,
            } => {
                let bytes = get_bytes_query_optional(
                    base,
                    "/browser/frame",
                    &BrowserFrameQuery {
                        tab_id: tab_id.clone(),
                        frame_id: Some(*frame_id),
                    },
                )?
                .unwrap_or_default();
                Ok(vec![Action::BrowserFrameLoaded {
                    tab_id: tab_id.clone(),
                    frame_id: *frame_id,
                    generation: *generation,
                    width: *width,
                    height: *height,
                    bytes,
                }])
            }
            Effect::BrowserFetchLibrary { generation } => {
                let bookmarks: BrowserBookmarksSnapshot = get(base, "/browser/bookmarks")?;
                let history: BrowserHistoryResponse = get(base, "/browser/history")?;
                let search_engines: BrowserSearchEnginesSnapshot =
                    get(base, "/browser/search-engines")?;
                Ok(vec![Action::BrowserLibraryLoaded {
                    bookmarks,
                    history,
                    search_engines,
                    generation: *generation,
                }])
            }
            Effect::BrowserBookmarksAdd(request) => {
                let snapshot: BrowserBookmarksSnapshot =
                    send(base, Method::POST, "/browser/bookmarks/add", request)?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
            Effect::BrowserBookmarkToggle { url, title } => {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/bookmarks/toggle",
                    &BrowserToggleBookmarkRequest {
                        url: url.clone(),
                        title: title.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
            Effect::BrowserBookmarkRemoveUrl(url) => {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/bookmarks/remove-url",
                    &BrowserRemoveBookmarkUrlRequest { url: url.clone() },
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
            Effect::BrowserBookmarkUpdate { id, url, title } => {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/bookmarks/update",
                    &BrowserUpdateBookmarkRequest {
                        id: id.clone(),
                        url: url.clone(),
                        title: title.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
            Effect::BrowserBookmarkRemove { id, url } => {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/bookmarks/remove",
                    &BrowserRemoveBookmarkRequest {
                        id: id.clone(),
                        url: url.clone(),
                        folder_id: None,
                    },
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
            Effect::BrowserBookmarksDeleteAll => {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/bookmarks/delete-all",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
            Effect::BrowserFolderCreate {
                name,
                parent_id,
                parent_type,
            } => {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/folders/create",
                    &BrowserCreateFolderRequest {
                        name: name.clone(),
                        parent_id: parent_id.clone(),
                        parent_type: parent_type.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
            Effect::BrowserFolderUpdate { id, name } => {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/folders/update",
                    &BrowserUpdateFolderRequest {
                        id: id.clone(),
                        name: name.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
            Effect::BrowserFolderDelete(id) => {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/folders/delete",
                    &BrowserDeleteFolderRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
            Effect::BrowserHistoryRecord { url, title } => {
                let response: BrowserHistoryResponse = send(
                    base,
                    Method::POST,
                    "/browser/history/record",
                    &BrowserHistoryRecordRequest {
                        url: url.clone(),
                        title: title.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserHistoryUpdated(response)])
            }
            Effect::BrowserHistoryDelete(id) => {
                let response: BrowserHistoryResponse = send(
                    base,
                    Method::POST,
                    "/browser/history/delete",
                    &BrowserHistoryDeleteRequest {
                        id: Some(id.clone()),
                        level: None,
                        key: None,
                    },
                )?;
                Ok(vec![Action::BrowserHistoryUpdated(response)])
            }
            Effect::BrowserHistoryDeleteLevel { level, key } => {
                let response: BrowserHistoryResponse = send(
                    base,
                    Method::POST,
                    "/browser/history/delete",
                    &BrowserHistoryDeleteRequest {
                        id: None,
                        level: Some(level.clone()),
                        key: Some(key.clone()),
                    },
                )?;
                Ok(vec![Action::BrowserHistoryUpdated(response)])
            }
            Effect::BrowserHistoryClear => {
                let response: BrowserHistoryResponse = send(
                    base,
                    Method::POST,
                    "/browser/history/clear",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::BrowserHistoryUpdated(response)])
            }
            Effect::BrowserSearchEngineSelect(id) => {
                let snapshot: BrowserSearchEnginesSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/search-engines/select",
                    &BrowserSearchEngineSelectRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserSearchEnginesUpdated(snapshot)])
            }
            Effect::BrowserSearchEngineSave {
                id,
                name,
                url_template,
            } => {
                let snapshot: BrowserSearchEnginesSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/search-engines/save",
                    &BrowserSearchEngineSaveRequest {
                        id: id.clone(),
                        name: name.clone(),
                        url_template: url_template.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserSearchEnginesUpdated(snapshot)])
            }
            Effect::BrowserSearchEngineDelete(id) => {
                let snapshot: BrowserSearchEnginesSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/search-engines/delete",
                    &BrowserSearchEngineDeleteRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserSearchEnginesUpdated(snapshot)])
            }
            Effect::BrowserPointerInput(input) => {
                let _: bool = send(base, Method::POST, "/browser/pointer", input)?;
                Ok(Vec::new())
            }
            Effect::BrowserWheelInput(input) => {
                let _: bool = send(base, Method::POST, "/browser/wheel", input)?;
                Ok(Vec::new())
            }
            Effect::BrowserKeyInput(input) => {
                let _: bool = send(base, Method::POST, "/browser/key", input)?;
                Ok(Vec::new())
            }
            Effect::BrowserImeInput(input) => {
                let _: bool = send(base, Method::POST, "/browser/ime", input)?;
                Ok(Vec::new())
            }
            Effect::BrowserFocusInput(input) => {
                let _: BrowserTab = send(base, Method::POST, "/browser/focus", input)?;
                Ok(Vec::new())
            }
            Effect::BrowserPortScan { ports, generation } => {
                let query = BrowserPortScanQuery {
                    ports: if ports.is_empty() {
                        None
                    } else {
                        Some(
                            ports
                                .iter()
                                .map(u16::to_string)
                                .collect::<Vec<_>>()
                                .join(","),
                        )
                    },
                };
                let response: BrowserPortScanResponse =
                    get_query(base, "/browser/ports/scan", &query)?;
                Ok(vec![Action::BrowserPortScanLoaded {
                    generation: *generation,
                    response,
                }])
            }
            Effect::BrowserPortDetails { port, generation } => {
                let details: BrowserPortDetails = get_query(
                    base,
                    "/browser/ports/details",
                    &BrowserPortDetailsQuery { port: *port },
                )?;
                Ok(vec![Action::BrowserPortDetailsLoaded {
                    port: *port,
                    generation: *generation,
                    details,
                }])
            }
            Effect::BrowserBackgroundLoad { .. } | Effect::BrowserCopyText { .. } => {
                perform_local(effect).ok_or_else(|| "local browser effect".to_string())
            }
            Effect::BrowserDownloadsFetch { generation } => {
                let downloads: Vec<BrowserDownloadRecord> = get(base, "/browser/downloads")?;
                Ok(vec![Action::BrowserDownloadsLoaded {
                    generation: *generation,
                    downloads,
                }])
            }
            Effect::BrowserDownloadSettingsFetch { generation } => {
                let settings: BrowserDownloadSettings = get(base, "/browser/downloads/settings")?;
                Ok(vec![Action::BrowserDownloadSettingsLoaded {
                    generation: *generation,
                    settings,
                }])
            }
            Effect::BrowserDownloadUpdateSettings {
                request,
                generation,
            } => {
                let settings: BrowserDownloadSettings = send(
                    base,
                    Method::POST,
                    "/browser/downloads/update-settings",
                    request,
                )?;
                let downloads: Vec<BrowserDownloadRecord> = get(base, "/browser/downloads")?;
                Ok(vec![Action::BrowserDownloadSettingsUpdated {
                    generation: *generation,
                    settings,
                    downloads,
                }])
            }
            Effect::BrowserDownloadOpen { id } => {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/downloads/open",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserDownloadActionDone {
                    action: "open".into(),
                }])
            }
            Effect::BrowserDownloadShow { id } => {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/downloads/show",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserDownloadActionDone {
                    action: "show".into(),
                }])
            }
            Effect::BrowserDownloadRemove { id } => {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/downloads/remove",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                let downloads: Vec<BrowserDownloadRecord> = get(base, "/browser/downloads")?;
                Ok(vec![
                    Action::BrowserDownloadActionDone {
                        action: "remove".into(),
                    },
                    Action::BrowserDownloadsSnapshot { downloads },
                ])
            }
            Effect::BrowserDownloadDeleteFile { id } => {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/downloads/delete-file",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                let downloads: Vec<BrowserDownloadRecord> = get(base, "/browser/downloads")?;
                Ok(vec![
                    Action::BrowserDownloadActionDone {
                        action: "delete-file".into(),
                    },
                    Action::BrowserDownloadsSnapshot { downloads },
                ])
            }
            Effect::BrowserDownloadPause { id } => {
                let record: BrowserDownloadRecord = send(
                    base,
                    Method::POST,
                    "/browser/downloads/pause",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserDownloadUpdated {
                    record,
                    at: crate::features::browser::downloads::now_unix_secs_f64(),
                }])
            }
            Effect::BrowserDownloadResume { id } => {
                let record: BrowserDownloadRecord = send(
                    base,
                    Method::POST,
                    "/browser/downloads/resume",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserDownloadUpdated {
                    record,
                    at: crate::features::browser::downloads::now_unix_secs_f64(),
                }])
            }
            Effect::BrowserDownloadCancel { id } => {
                let record: BrowserDownloadRecord = send(
                    base,
                    Method::POST,
                    "/browser/downloads/cancel",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserDownloadUpdated {
                    record,
                    at: crate::features::browser::downloads::now_unix_secs_f64(),
                }])
            }
            Effect::BrowserDownloadRedownload { id, tab_id } => {
                let record: BrowserDownloadRecord = send(
                    base,
                    Method::POST,
                    "/browser/downloads/redownload",
                    &BrowserDownloadRedownloadRequest {
                        id: id.clone(),
                        tab_id: tab_id.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserDownloadUpdated {
                    record,
                    at: crate::features::browser::downloads::now_unix_secs_f64(),
                }])
            }
            Effect::BrowserDownloadClearHistory => {
                let _: usize = send(
                    base,
                    Method::POST,
                    "/browser/downloads/clear-history",
                    &serde_json::json!({}),
                )?;
                let downloads: Vec<BrowserDownloadRecord> = get(base, "/browser/downloads")?;
                Ok(vec![
                    Action::BrowserDownloadActionDone {
                        action: "clear".into(),
                    },
                    Action::BrowserDownloadsSnapshot { downloads },
                ])
            }
            Effect::BrowserDownloadOpenFolder => {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/downloads/open-folder",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::BrowserDownloadActionDone {
                    action: "open-folder".into(),
                }])
            }
            Effect::TerminalProfiles => {
                let profiles: Vec<String> = get(base, "/pty/profiles")?;
                Ok(vec![Action::TerminalProfilesLoaded(profiles)])
            }
            Effect::TerminalWslDetect { generation } => {
                let result: WslDetectionResult = send(
                    base,
                    Method::POST,
                    "/pty/wsl-detect",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::TerminalWslDetected {
                    generation: *generation,
                    result,
                }])
            }
            Effect::TerminalWslProbe { request_id, name } => {
                let result: WslDetectionResult = send(
                    base,
                    Method::POST,
                    "/pty/wsl-detect",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::TerminalWslProbeLoaded {
                    request_id: *request_id,
                    name: name.clone(),
                    result,
                }])
            }
            Effect::TerminalCreate {
                shell,
                cwd,
                cols,
                rows,
            } => {
                let info: TerminalSessionInfo = send(
                    base,
                    Method::POST,
                    "/pty/create",
                    &TerminalCreateRequest {
                        shell: shell.clone(),
                        cwd: cwd.clone(),
                        cols: Some(*cols),
                        rows: Some(*rows),
                    },
                )?;
                Ok(vec![Action::TerminalSessionCreated(info)])
            }
            Effect::TerminalInput { session_id, data } => {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/pty/input",
                    &TerminalInputRequest {
                        session_id: session_id.clone(),
                        data: data.clone(),
                    },
                )?;
                Ok(vec![Action::TerminalInputSent])
            }
            Effect::TerminalKey(request) => {
                let ok: bool = send(base, Method::POST, "/pty/key", request)?;
                Ok(vec![Action::TerminalKeySent {
                    session_id: request.session_id.clone(),
                    ok,
                }])
            }
            Effect::TerminalPaste(request) => {
                let ok: bool = send(base, Method::POST, "/pty/paste", request)?;
                Ok(vec![Action::TerminalPasteSent {
                    session_id: request.session_id.clone(),
                    ok,
                }])
            }
            Effect::TerminalMouse(request) => {
                let ok: bool = send(base, Method::POST, "/pty/mouse", request)?;
                Ok(vec![Action::TerminalMouseSent {
                    session_id: request.session_id.clone(),
                    ok,
                }])
            }
            Effect::TerminalFocus(request) => {
                let ok: bool = send(base, Method::POST, "/pty/focus", request)?;
                Ok(vec![Action::TerminalFocusSent {
                    session_id: request.session_id.clone(),
                    ok,
                }])
            }
            Effect::TerminalEvents { session_id, since } => {
                let response: TerminalEventsResponse = get_query(
                    base,
                    "/pty/events",
                    &TerminalEventsQuery {
                        session_id: session_id.clone(),
                        since: *since,
                    },
                )?;
                Ok(vec![Action::TerminalEventsLoaded {
                    session_id: session_id.clone(),
                    events: response.events,
                    next_seq: response.next_seq,
                    dropped: response.dropped,
                }])
            }
            Effect::TerminalGraphics { session_id } => {
                let response: TerminalGraphicsResponse = get_query(
                    base,
                    "/pty/graphics",
                    &TerminalSnapshotQuery {
                        session_id: session_id.clone(),
                    },
                )?;
                Ok(vec![Action::TerminalGraphicsLoaded {
                    session_id: session_id.clone(),
                    graphics: response.graphics,
                }])
            }
            Effect::TerminalSnapshot { session_id } => {
                let snapshot: TerminalSnapshot = get_query(
                    base,
                    "/pty/snapshot",
                    &TerminalSnapshotQuery {
                        session_id: session_id.clone(),
                    },
                )?;
                Ok(vec![Action::TerminalSnapshotLoaded(snapshot)])
            }
            Effect::TerminalKill { session_id } => {
                let ok: bool = send(
                    base,
                    Method::POST,
                    "/pty/kill",
                    &TerminalSessionRequest {
                        session_id: session_id.clone(),
                    },
                )?;
                Ok(vec![Action::TerminalKillResult {
                    session_id: session_id.clone(),
                    ok,
                }])
            }
            Effect::TerminalResize {
                session_id,
                cols,
                rows,
            } => {
                let ok: bool = send(
                    base,
                    Method::POST,
                    "/pty/resize",
                    &TerminalResizeRequest {
                        session_id: session_id.clone(),
                        cols: *cols,
                        rows: *rows,
                    },
                )?;
                Ok(vec![Action::TerminalResizeResult {
                    session_id: session_id.clone(),
                    cols: *cols,
                    rows: *rows,
                    ok,
                }])
            }
            Effect::SelectSource { dep, mode } => {
                let body = SelectSourceRequest {
                    dep: dep.clone(),
                    mode: mode.as_str().to_string(),
                };
                let env: EnvStatusResponse = send(base, Method::POST, "/env/select-source", &body)?;
                Ok(vec![Action::EnvLoaded(env)])
            }
            Effect::SetCustomPath { dep, path } => {
                let body = SetCustomPathRequest {
                    dep: dep.clone(),
                    path: path.clone(),
                };
                let env: EnvStatusResponse =
                    send(base, Method::POST, "/env/set-custom-path", &body)?;
                Ok(vec![Action::EnvLoaded(env)])
            }
            Effect::Recheck { dep } => {
                let body = RecheckRequest { dep: dep.clone() };
                let env: EnvStatusResponse = send(base, Method::POST, "/env/recheck", &body)?;
                Ok(vec![Action::EnvLoaded(env)])
            }
            Effect::RecheckDeps { deps } => {
                let mut last: Option<EnvStatusResponse> = None;
                for dep in deps {
                    let body = RecheckRequest {
                        dep: Some(dep.clone()),
                    };
                    last = Some(send(base, Method::POST, "/env/recheck", &body)?);
                }
                Ok(last.map(Action::EnvLoaded).into_iter().collect())
            }
            Effect::Install(dep) => {
                let task: EnvTask = send(
                    base,
                    Method::POST,
                    "/env/install",
                    &DepRequest { dep: dep.clone() },
                )?;
                Ok(vec![Action::EnvTaskUpdated(task)])
            }
            Effect::Uninstall(dep) => {
                let task: EnvTask = send(
                    base,
                    Method::POST,
                    "/env/uninstall",
                    &DepRequest { dep: dep.clone() },
                )?;
                Ok(vec![Action::EnvTaskUpdated(task)])
            }
            Effect::Cancel(dep) => {
                let task: EnvTask = send(
                    base,
                    Method::POST,
                    "/env/cancel",
                    &DepRequest { dep: dep.clone() },
                )?;
                Ok(vec![Action::EnvTaskUpdated(task)])
            }
            Effect::WizardDone(action) => {
                let action = match action {
                    WizardDoneAction::Completed => WizardDoneAction::Completed,
                    WizardDoneAction::Dismissed => WizardDoneAction::Dismissed,
                    WizardDoneAction::Reopen => WizardDoneAction::Reopen,
                };
                let wizard: WizardState = send(
                    base,
                    Method::POST,
                    "/env/wizard-done",
                    &WizardDoneRequest { action },
                )?;
                Ok(vec![Action::WizardDoneResult(wizard)])
            }
            Effect::FetchPlugins { generation } => {
                let plugins: Vec<PluginSummary> = get(base, "/plugin/list")?;
                let builtins: Vec<PluginBuiltin> = get(base, "/plugin/builtin")?;
                Ok(vec![Action::PluginListLoaded {
                    plugins,
                    builtins,
                    generation: *generation,
                }])
            }
            Effect::PluginImport { source_path } => {
                let plugin: PluginSummary = send(
                    base,
                    Method::POST,
                    "/plugin/import",
                    &PluginImportRequest {
                        source_path: source_path.clone(),
                    },
                )?;
                Ok(vec![Action::PluginImported(plugin)])
            }
            Effect::PluginSetStatus { id, status } => {
                let plugin: PluginSummary = send(
                    base,
                    Method::POST,
                    "/plugin/status",
                    &PluginStatusRequest {
                        id: id.clone(),
                        status: *status,
                    },
                )?;
                Ok(vec![Action::PluginStatusChanged(plugin)])
            }
            Effect::PluginSetGrants { id, grants } => {
                let plugin: PluginSummary = send(
                    base,
                    Method::POST,
                    "/plugin/grants",
                    &PluginGrantsRequest {
                        id: id.clone(),
                        grants: grants.clone(),
                    },
                )?;
                Ok(vec![Action::PluginGrantsChanged(plugin)])
            }
            Effect::PluginStorageClear { id } => {
                let removed: u64 = send(
                    base,
                    Method::POST,
                    "/plugin/storage/clear",
                    &PluginIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::PluginStorageCleared {
                    id: id.clone(),
                    removed,
                }])
            }
            Effect::PluginUninstall { id } => {
                let _: serde_json::Value = send(
                    base,
                    Method::POST,
                    "/plugin/uninstall",
                    &PluginIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::PluginUninstalled(id.clone())])
            }
            Effect::PluginRestore { id } => {
                let plugin: PluginSummary = send(
                    base,
                    Method::POST,
                    "/plugin/restore",
                    &PluginIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::PluginRestored(plugin)])
            }
            Effect::FetchPluginIcon { id, path } => {
                let bytes = get_bytes_query(
                    base,
                    "/plugin-asset",
                    &PluginAssetQuery {
                        id: id.clone(),
                        path: path.clone(),
                    },
                )?;
                Ok(vec![Action::PluginIconLoaded {
                    id: id.clone(),
                    bytes,
                }])
            }
            Effect::FetchDownloadSourceStatus { generation } => {
                let status: DownloadSourceStatus = get(base, "/source/status")?;
                Ok(vec![Action::NetworkStatusLoaded {
                    status,
                    generation: *generation,
                }])
            }
            Effect::SaveDownloadSourceConfig(config) => {
                let _: DownloadSourceConfig = send(base, Method::POST, "/source/config", config)?;
                let status: DownloadSourceStatus = get(base, "/source/status")?;
                Ok(vec![Action::NetworkConfigSaved(status)])
            }
            Effect::TestDownloadSource { url } => {
                let result: SourceTestResult = send(
                    base,
                    Method::POST,
                    "/source/test",
                    &SourceTestRequest { url: url.clone() },
                )?;
                Ok(vec![Action::NetworkTestLoaded(result)])
            }
            Effect::FetchHarnessSnapshot { kind, generation } => {
                let snapshot: HarnessSettingsSnapshot =
                    get(base, &format!("/{}/settings-snapshot", kind.key()))?;
                Ok(vec![Action::HarnessSnapshotLoaded {
                    kind: *kind,
                    generation: *generation,
                    snapshot,
                }])
            }
            Effect::HarnessInstallVersion {
                kind,
                version,
                select,
            } => {
                let installed: String = send(
                    base,
                    Method::POST,
                    &format!("/{}/install-version", kind.key()),
                    &HarnessInstallVersionRequest {
                        version: version.clone(),
                        select: Some(*select),
                    },
                )?;
                let outcome = if *select {
                    HarnessMutationOutcome::Install
                } else {
                    HarnessMutationOutcome::Reinstall
                };
                Ok(vec![Action::HarnessMutationSucceeded {
                    kind: *kind,
                    outcome,
                    version: Some(installed),
                }])
            }
            Effect::HarnessUpdate { kind } => {
                let updated: String = send(
                    base,
                    Method::POST,
                    &format!("/{}/update", kind.key()),
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::HarnessMutationSucceeded {
                    kind: *kind,
                    outcome: HarnessMutationOutcome::Update,
                    version: Some(updated),
                }])
            }
            Effect::HarnessRevertVersion { kind, version } => {
                let switched: String = send(
                    base,
                    Method::POST,
                    &format!("/{}/revert", kind.key()),
                    &HarnessVersionRequest {
                        version: version.clone(),
                    },
                )?;
                Ok(vec![Action::HarnessMutationSucceeded {
                    kind: *kind,
                    outcome: HarnessMutationOutcome::Revert,
                    version: Some(switched),
                }])
            }
            Effect::HarnessUninstallVersion { kind, version } => {
                let _: bool = send(
                    base,
                    Method::POST,
                    &format!("/{}/uninstall", kind.key()),
                    &HarnessVersionRequest {
                        version: version.clone(),
                    },
                )?;
                Ok(vec![Action::HarnessMutationSucceeded {
                    kind: *kind,
                    outcome: HarnessMutationOutcome::Uninstall,
                    version: Some(version.clone()),
                }])
            }
            Effect::HarnessReinstallVersion { kind, version } => {
                let reinstalled: String = send(
                    base,
                    Method::POST,
                    &format!("/{}/reinstall", kind.key()),
                    &serde_json::json!({}),
                )?;
                let result_version = if reinstalled.trim().is_empty() {
                    version.clone()
                } else {
                    reinstalled
                };
                Ok(vec![Action::HarnessMutationSucceeded {
                    kind: *kind,
                    outcome: HarnessMutationOutcome::Reinstall,
                    version: Some(result_version),
                }])
            }
            Effect::HarnessCancelTask { kind } => {
                let _: bool = send(
                    base,
                    Method::POST,
                    &format!("/{}/cancel-version-task", kind.key()),
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::HarnessCancelAcknowledged { kind: *kind }])
            }
            Effect::FetchHarnessVersionTask { kind } => {
                let response: HarnessVersionTaskResponse =
                    get(base, &format!("/{}/version-task", kind.key()))?;
                Ok(vec![Action::HarnessTaskLoaded {
                    kind: *kind,
                    task: response.task,
                }])
            }
            Effect::SetHarnessVersionSource { kind, mode } => {
                let _: bool = send(
                    base,
                    Method::POST,
                    &format!("/{}/version-source", kind.key()),
                    &HarnessVersionSourceRequest { mode: *mode },
                )?;
                Ok(vec![Action::HarnessSourceModeSaved {
                    kind: *kind,
                    mode: *mode,
                }])
            }
            Effect::HarnessGroupReset { kind } => {
                let _: bool = send(
                    base,
                    Method::POST,
                    &format!("/{}/version-source", kind.key()),
                    &HarnessVersionSourceRequest {
                        mode: HarnessSourceMode::Auto,
                    },
                )?;
                if *kind == HarnessKind::Opencode {
                    let _: OpencodeIsolatedSessionDbState = send(
                        base,
                        Method::POST,
                        "/opencode/isolated-session-db",
                        &OpencodeIsolatedSessionDbRequest { enabled: false },
                    )?;
                }
                Ok(vec![Action::HarnessGroupResetDone { kind: *kind }])
            }
            Effect::SetHarnessIsolatedSessionDb { enabled } => {
                let state: OpencodeIsolatedSessionDbState = send(
                    base,
                    Method::POST,
                    "/opencode/isolated-session-db",
                    &OpencodeIsolatedSessionDbRequest { enabled: *enabled },
                )?;
                Ok(vec![Action::HarnessIsolatedSaved {
                    enabled: state.enabled,
                }])
            }
            Effect::DshOpen { force, generation } => {
                let response: DshOpenResponse = send(
                    base,
                    Method::POST,
                    "/dsh/open",
                    &DshOpenRequest { force: *force },
                )?;
                Ok(vec![Action::DshOpenLoaded {
                    generation: *generation,
                    response,
                }])
            }
            Effect::DshRestart { force, generation } => {
                let response: DshRestartResponse = send(
                    base,
                    Method::POST,
                    "/dsh/restart",
                    &DshRestartRequest { force: *force },
                )?;
                Ok(vec![Action::DshRestartLoaded {
                    generation: *generation,
                    response,
                }])
            }
            Effect::FetchDshRunning { generation } => {
                let response: DshRunningResponse = get(base, "/dsh/running")?;
                Ok(vec![Action::DshRunningLoaded {
                    generation: *generation,
                    response,
                }])
            }
            Effect::FetchAppInfo => {
                let info: adlo_protocol::AppInfo = get(base, "/app/info")?;
                Ok(vec![Action::AppInfoLoaded(info)])
            }
            Effect::FetchStorageStatus { generation } => {
                let status: StorageStatus = get(base, "/storage/status")?;
                Ok(vec![Action::StorageStatusLoaded {
                    status,
                    generation: *generation,
                }])
            }
            Effect::FetchDefaultBrowserStatus { generation } => {
                let status: DefaultBrowserStatus = get(base, "/browser/default-status")?;
                Ok(vec![Action::BrowserDefaultStatusLoaded {
                    status,
                    generation: *generation,
                }])
            }
            Effect::RegisterDefaultBrowser => {
                let status: DefaultBrowserStatus = send(
                    base,
                    Method::POST,
                    "/browser/default-register",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::BrowserDefaultRegisterSucceeded { status }])
            }
            Effect::CheckUpdate {
                current_version,
                language,
            } => {
                let result: UpdateCheckResult = send(
                    base,
                    Method::POST,
                    "/update/check",
                    &UpdateCheckRequest {
                        current_version: Some(current_version.clone()),
                        language: Some(language.clone()),
                        target: None,
                    },
                )?;
                Ok(vec![Action::UpdateCheckLoaded(result)])
            }
        }
    }

    /// Execute one Effect across the real HTTP contract.
    pub fn perform(base: Option<&str>, effect: &Effect) -> Vec<Action> {
        if let Some(actions) = perform_local(effect) {
            return actions;
        }
        let Some(base) = base else {
            return vec![failure_action(effect, "server is not configured".into())];
        };
        match perform_native(base, effect) {
            Ok(actions) => actions,
            Err(message) => vec![failure_action(effect, message)],
        }
    }

    /// Start the reconnect loop for `/api/v1/events`. It reconnects after one
    /// second and answers protocol-level pings; the server pings every 20s.
    pub fn start_event_stream<F, S>(base: String, on_event: F, on_status: S)
    where
        F: Fn(EventEnvelope) + Send + Sync + 'static,
        S: Fn(bool) + Send + Sync + 'static,
    {
        use std::sync::Arc;

        let on_event = Arc::new(on_event);
        let on_status = Arc::new(on_status);
        let endpoint = events_url(&base);
        let _ = std::thread::Builder::new()
            .name("adlo-events".into())
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                runtime.block_on(async move {
                    loop {
                        if let Ok((mut socket, _)) =
                            tokio_tungstenite::connect_async(&endpoint).await
                        {
                            on_status(true);
                            while let Some(message) = socket.next().await {
                                match message {
                                    Ok(tokio_tungstenite::tungstenite::Message::Text(text)) => {
                                        if let Ok(event) =
                                            serde_json::from_str::<EventEnvelope>(text.as_str())
                                        {
                                            on_event(event);
                                        }
                                    }
                                    Ok(tokio_tungstenite::tungstenite::Message::Ping(payload)) => {
                                        let _ = socket
                                            .send(tokio_tungstenite::tungstenite::Message::Pong(
                                                payload,
                                            ))
                                            .await;
                                    }
                                    Ok(tokio_tungstenite::tungstenite::Message::Close(_))
                                    | Err(_) => break,
                                    _ => {}
                                }
                            }
                        }
                        on_status(false);
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                });
            });
    }

    /// Establish one short-lived WebSocket session and require the initial
    /// `server.status` envelope. Used by startup so headless frame 0 reports
    /// the real event-stream connection state rather than "connecting".
    pub fn probe_events(base: &str) -> bool {
        let endpoint = events_url(base);
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return false;
        };
        runtime.block_on(async move {
            let Ok(Ok((mut socket, _))) = tokio::time::timeout(
                Duration::from_secs(2),
                tokio_tungstenite::connect_async(&endpoint),
            )
            .await
            else {
                return false;
            };
            loop {
                match tokio::time::timeout(Duration::from_secs(2), socket.next()).await {
                    Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Text(text)))) => {
                        if let Ok(event) = serde_json::from_str::<EventEnvelope>(text.as_str())
                            && event.event_type == "server.status"
                        {
                            return true;
                        }
                    }
                    Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Ping(payload)))) => {
                        let _ = socket
                            .send(tokio_tungstenite::tungstenite::Message::Pong(payload))
                            .await;
                    }
                    Ok(Some(Ok(_))) => {}
                    _ => return false,
                }
            }
        })
    }
}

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
