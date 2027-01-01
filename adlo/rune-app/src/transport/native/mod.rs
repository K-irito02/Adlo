use std::time::Duration;

use adlo_protocol::{
    ApiError, BROWSER_BOOKMARK_IMPORT_LIMIT_BYTES, BrowserBookmarksExportResponse,
    BrowserBookmarksImportRequest, BrowserBookmarksImportResponse, BrowserBookmarksSnapshot,
    BrowserCreateFolderRequest, BrowserDeleteFolderRequest, BrowserDownloadRecord,
    BrowserDownloadRedownloadRequest, BrowserDownloadRequest, BrowserDownloadSettings,
    BrowserFrameQuery, BrowserHistoryDeleteRequest, BrowserHistoryRecordRequest,
    BrowserHistoryResponse, BrowserMoveBookmarkRequest, BrowserNavigateRequest, BrowserPortDetails,
    BrowserPortDetailsQuery, BrowserPortScanQuery, BrowserPortScanResponse,
    BrowserRemoveBookmarkRequest, BrowserRemoveBookmarkUrlRequest, BrowserReorderTabsRequest,
    BrowserResizeRequest, BrowserScriptInput, BrowserSearchEngineDeleteRequest,
    BrowserSearchEngineSaveRequest, BrowserSearchEngineSelectRequest, BrowserSearchEnginesSnapshot,
    BrowserState, BrowserTab, BrowserTabRequest, BrowserToggleBookmarkRequest,
    BrowserUpdateBookmarkRequest, BrowserUpdateFolderRequest, ClipboardIdRequest, ClipboardItem,
    ClipboardListResponse, ClipboardUpdateRequest, DefaultBrowserStatus, DepRequest,
    DownloadSourceConfig, DownloadSourceStatus, DshOpenRequest, DshOpenResponse, DshOpenStatus,
    DshRestartRequest, DshRestartResponse, DshRunningResponse, EnvStatusResponse, EnvTask,
    GitSnapshot, HarnessInstallVersionRequest, HarnessSettingsSnapshot, HarnessSourceMode,
    HarnessVersionRequest, HarnessVersionSourceRequest, HarnessVersionTaskResponse, HealthResponse,
    OpencodeIsolatedSessionDbRequest, OpencodeIsolatedSessionDbState, PluginAssetQuery,
    PluginBuiltin, PluginContentScriptsQuery, PluginContentScriptsResponse, PluginGrantsRequest,
    PluginIdRequest, PluginImportRequest, PluginStatusRequest, PluginSummary, Preferences,
    RecheckRequest, SelectSourceRequest, SetCustomPathRequest, SourceTestRequest, SourceTestResult,
    StorageStatus, SystemSnapshot, TerminalCreateRequest, TerminalEventsQuery,
    TerminalEventsResponse, TerminalGraphicsResponse, TerminalInputRequest, TerminalResizeRequest,
    TerminalSessionInfo, TerminalSessionRequest, TerminalSnapshot, TerminalSnapshotQuery, UiState,
    UpdateCheckRequest, UpdateCheckResult, WizardDoneAction, WizardDoneRequest, WizardState,
    WorkspaceChangePreview, WorkspaceCreateFileRequest, WorkspaceEntryRequest,
    WorkspaceFileDocument, WorkspaceFileNameSearchResponse, WorkspaceGitCommitRequest,
    WorkspaceGitFileRequest, WorkspaceGitInitRequest, WorkspaceGitRepoRequest, WorkspaceGitRequest,
    WorkspaceIdRequest, WorkspaceMediaQuery, WorkspaceMeta, WorkspaceOutlineItem,
    WorkspacePathPairRequest, WorkspacePathRequest, WorkspaceRemovedResponse,
    WorkspaceRenameRequest, WorkspaceSearchResponse, WorkspaceTreeQuery, WorkspaceTreeResponse,
    WorkspaceUpdateFileRequest, WslDetectionResult,
};

use futures::{SinkExt, StreamExt};

use reqwest::Method;

use reqwest::blocking::{Client, RequestBuilder};

use super::*;

use crate::features::changes::GitAction;

use crate::features::files::{FilesSearchMode, WorkspaceMutation};

mod part1;
mod part2;
mod part3;
mod part4;
use part1::*;
use part2::*;
use part3::*;
use part4::*;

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
    let _clipboard =
        Clipboard::new_attempts(10).map_err(|error| format!("clipboard open failed: {error}"))?;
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
    let bytes =
        std::fs::read(path).map_err(|error| format!("background image read failed: {error}"))?;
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
    if let Effect::BrowserReorderTabs { ids } = effect {
        let state: BrowserState = send(
            base,
            Method::POST,
            "/browser/tabs/reorder",
            &BrowserReorderTabsRequest { ids: ids.clone() },
        )?;
        return Ok(vec![Action::BrowserStateLoaded(state)]);
    }
    if let Effect::BrowserMoveBookmark {
        kind,
        id,
        target_id,
        zone,
    } = effect
    {
        let snapshot: BrowserBookmarksSnapshot = send(
            base,
            Method::POST,
            "/browser/bookmarks/move",
            &BrowserMoveBookmarkRequest {
                kind: kind.clone(),
                id: id.clone(),
                target_id: target_id.clone(),
                zone: zone.clone(),
            },
        )?;
        return Ok(vec![Action::Extra(Box::new(
            crate::app::update::ExtraAction::BrowserBookmarksMoved(snapshot),
        ))]);
    }
    if let Effect::BrowserFetchContentScripts { tab_id, url } = effect {
        let query = PluginContentScriptsQuery {
            url: url.clone(),
            plugin_id: None,
        };
        let response: PluginContentScriptsResponse =
            get_query(base, "/plugin/content-scripts", &query)?;
        return Ok(vec![Action::BrowserScriptsLoaded(
            tab_id.clone(),
            url.clone(),
            response.scripts,
        )]);
    }
    if let Effect::BrowserEvaluateScript { tab_id, script } = effect {
        let _: bool = send(
            base,
            Method::POST,
            "/browser/script",
            &BrowserScriptInput {
                tab_id: tab_id.clone(),
                script: script.clone(),
            },
        )?;
        return Ok(Vec::new());
    }
    if let Effect::BrowserClipboardInput(input) = effect {
        let _: bool = send(base, Method::POST, "/browser/clipboard", input)?;
        return Ok(Vec::new());
    }
    if let Effect::DshResolveAuthUrl { url, mode, tab_id } = effect {
        let _ = url;
        let response: DshOpenResponse = get(base, "/dsh/open")?;
        match response.status {
            DshOpenStatus::Opened => {
                let Some(resolved) = response.url.filter(|value| !value.trim().is_empty()) else {
                    return Err("DSH open returned no authenticated URL".into());
                };
                return Ok(vec![Action::BrowserAuthUrlResolved(
                    resolved,
                    *mode,
                    tab_id.clone(),
                )]);
            }
            DshOpenStatus::PortOccupied => {
                let occupant = response.occupant;
                let detail = occupant
                    .map(|info| {
                        let pids = info
                            .processes
                            .iter()
                            .map(|process| process.pid.to_string())
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!("DSH port {} is occupied by process(es) {pids}", info.port)
                    })
                    .unwrap_or_else(|| "DSH port is occupied".to_string());
                return Err(detail);
            }
        }
    }
    if let Effect::BrowserBookmarksImportFile { path } = effect {
        let metadata = std::fs::metadata(path)
            .map_err(|error| format!("read bookmark import file: {error}"))?;
        if metadata.len() > BROWSER_BOOKMARK_IMPORT_LIMIT_BYTES as u64 {
            return Err(format!(
                "bookmark import exceeds {} bytes",
                BROWSER_BOOKMARK_IMPORT_LIMIT_BYTES
            ));
        }
        let html = std::fs::read_to_string(path)
            .map_err(|error| format!("read bookmark import file: {error}"))?;
        let response: BrowserBookmarksImportResponse = send(
            base,
            Method::POST,
            "/browser/bookmarks/import",
            &BrowserBookmarksImportRequest { html },
        )?;
        return Ok(vec![Action::BrowserBookmarksImportLoaded(response)]);
    }
    if let Effect::BrowserBookmarksExportFile { path } = effect {
        let response: BrowserBookmarksExportResponse = get(base, "/browser/bookmarks/export")?;
        std::fs::write(path, response.html.as_bytes())
            .map_err(|error| format!("write bookmark export file: {error}"))?;
        return Ok(vec![Action::BrowserBookmarksExported(
            path.clone(),
            response.html.len(),
        )]);
    }
    let mut handled = false;
    for part in [
        perform_native_part1 as fn(&str, &Effect, &mut bool) -> Result<Vec<Action>, String>,
        perform_native_part2,
        perform_native_part3,
        perform_native_part4,
    ] {
        let result = part(base, effect, &mut handled);
        if handled {
            return result;
        }
    }
    let _ = handled;
    Ok(Vec::new())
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
                    if let Ok((mut socket, _)) = tokio_tungstenite::connect_async(&endpoint).await {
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
                                Ok(tokio_tungstenite::tungstenite::Message::Close(_)) | Err(_) => {
                                    break;
                                }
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
