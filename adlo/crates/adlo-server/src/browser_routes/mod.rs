//! Browser route handlers and router.

use super::*;

mod support;
use support::*;

fn browser_error(error: AdapterBrowserError) -> ServerError {
    let code = match error.kind {
        BrowserErrorKind::InvalidRequest => ErrorCode::InvalidRequest,
        BrowserErrorKind::NotFound => ErrorCode::NotFound,
        BrowserErrorKind::Unavailable => ErrorCode::Unavailable,
        BrowserErrorKind::Internal => ErrorCode::Internal,
    };
    ServerError::new(code, error.message)
}

fn ensure_browser(state: &ServerState) -> BrowserState {
    state.browser.ensure_started(|| {
        let preferences = state
            .preferences
            .lock()
            .map_err(|_| "preferences lock poisoned".to_string())?
            .clone();
        let custom_paths = state
            .env_config
            .lock()
            .map_err(|_| "environment config lock poisoned".to_string())?
            .custom_paths
            .clone();
        adlo_adapters::browser::resolve_browser_launch(
            &state.data_dir,
            &preferences,
            &custom_paths,
            &state.env_ctx,
        )
    })
}

async fn browser_state(State(state): State<ServerState>) -> Json<BrowserState> {
    Json(ensure_browser(&state))
}

async fn browser_create_tab(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserCreateTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.create_tab(&request).map_err(browser_error)?,
    ))
}

async fn browser_navigate(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserNavigateRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state
            .browser
            .navigate(&request.tab_id, &request.url)
            .map_err(browser_error)?,
    ))
}

async fn browser_back(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.back(&request.tab_id).map_err(browser_error)?,
    ))
}

async fn browser_forward(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state
            .browser
            .forward(&request.tab_id)
            .map_err(browser_error)?,
    ))
}

async fn browser_reload(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state
            .browser
            .reload(&request.tab_id)
            .map_err(browser_error)?,
    ))
}

async fn browser_stop(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.stop(&request.tab_id).map_err(browser_error)?,
    ))
}

async fn browser_focus(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserFocusInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.focus_input(&request).map_err(browser_error)?,
    ))
}

async fn browser_pointer(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserPointerInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.pointer(&request).map_err(browser_error)?,
    ))
}

async fn browser_wheel(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserWheelInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(state.browser.wheel(&request).map_err(browser_error)?))
}

async fn browser_key(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserKeyInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(state.browser.key(&request).map_err(browser_error)?))
}

async fn browser_ime(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserImeInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(state.browser.ime(&request).map_err(browser_error)?))
}

async fn browser_reorder_tabs(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserState>, ServerError> {
    let request: adlo_protocol::BrowserReorderTabsRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state
            .browser
            .reorder_tabs(&request)
            .map_err(browser_error)?,
    ))
}

async fn browser_clipboard(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: adlo_protocol::BrowserClipboardInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state.browser.clipboard(&request).map_err(browser_error)?,
    ))
}

async fn browser_close(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserTabRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state
            .browser
            .close(&request.tab_id)
            .map_err(browser_error)?,
    ))
}

async fn browser_resize(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserTab>, ServerError> {
    let request: BrowserResizeRequest = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(state.browser.resize(&request).map_err(browser_error)?))
}

async fn browser_frame(
    State(state): State<ServerState>,
    Query(query): Query<BrowserFrameQuery>,
) -> Response {
    ensure_browser(&state);
    match state.browser.frame(&query.tab_id, query.frame_id) {
        Some(frame) => (
            [
                (header::CONTENT_TYPE, "application/octet-stream"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            frame.rgba.as_ref().clone(),
        )
            .into_response(),
        None => StatusCode::NO_CONTENT.into_response(),
    }
}

async fn browser_downloads(State(state): State<ServerState>) -> Json<Vec<BrowserDownloadRecord>> {
    Json(state.browser.downloads())
}

async fn browser_download_settings(
    State(state): State<ServerState>,
) -> Json<BrowserDownloadSettings> {
    Json(state.browser.download_settings())
}

async fn browser_download_update_settings(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserDownloadSettings>, ServerError> {
    let request: BrowserDownloadSettingsRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .update_download_settings(&request)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_clear_history(
    State(state): State<ServerState>,
) -> Result<Json<usize>, ServerError> {
    Ok(Json(
        state
            .browser
            .clear_download_history()
            .map_err(browser_error)?,
    ))
}

async fn browser_download_remove(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .remove_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_delete_file(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .delete_download_file(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_open(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .open_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_show(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .reveal_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_open_folder(
    State(state): State<ServerState>,
) -> Result<Json<bool>, ServerError> {
    Ok(Json(
        state
            .browser
            .open_download_folder()
            .map_err(browser_error)?,
    ))
}

async fn browser_download_pause(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserDownloadRecord>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .pause_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_resume(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserDownloadRecord>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .resume_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_cancel(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserDownloadRecord>, ServerError> {
    let request: BrowserDownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .cancel_download(&request.id)
            .map_err(browser_error)?,
    ))
}

async fn browser_download_redownload(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserDownloadRecord>, ServerError> {
    let request: BrowserDownloadRedownloadRequest = parse_body(body)?;
    Ok(Json(
        state
            .browser
            .redownload_download(&request.id, request.tab_id.as_deref())
            .map_err(browser_error)?,
    ))
}

fn browser_data_error(error: BrowserDataError) -> ServerError {
    let code = match error.kind {
        BrowserDataErrorKind::InvalidRequest => ErrorCode::InvalidRequest,
        BrowserDataErrorKind::NotFound => ErrorCode::NotFound,
        BrowserDataErrorKind::Conflict => ErrorCode::Conflict,
        BrowserDataErrorKind::Internal => ErrorCode::Internal,
    };
    ServerError::new(code, error.message)
}

async fn browser_bookmarks_get(
    State(state): State<ServerState>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    with_browser_data(&state, |data| Ok(data.bookmarks_snapshot()))
}

async fn browser_bookmarks_add(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserAddBookmarkRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.add_bookmark(request, now_ms()))
}

async fn browser_bookmarks_toggle(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserToggleBookmarkRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.toggle_bookmark(request, now_ms()))
}

async fn browser_bookmarks_update(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserUpdateBookmarkRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.update_bookmark(request, now_ms()))
}

async fn browser_bookmarks_remove(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserRemoveBookmarkRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.remove_bookmark(request))
}

async fn browser_bookmarks_remove_url(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserRemoveBookmarkUrlRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.remove_bookmarks_for_url(request))
}

async fn browser_bookmarks_delete_all(
    State(state): State<ServerState>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    with_browser_data(&state, |data| data.delete_all_bookmarks())
}

async fn browser_bookmarks_import(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksImportResponse>, ServerError> {
    let request: BrowserBookmarksImportRequest = parse_body(body)?;
    with_browser_data(&state, |data| {
        data.import_bookmarks(&request.html, now_ms())
    })
}

async fn browser_bookmarks_export(
    State(state): State<ServerState>,
) -> Result<Json<BrowserBookmarksExportResponse>, ServerError> {
    with_browser_data(&state, |data| Ok(data.export_bookmarks()))
}

async fn browser_folder_create(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserCreateFolderRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.create_folder(request, now_ms()))
}

async fn browser_folder_update(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserUpdateFolderRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.update_folder(request))
}

async fn browser_folder_delete(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserBookmarksSnapshot>, ServerError> {
    let request: BrowserDeleteFolderRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.delete_folder(request))
}

async fn browser_history_get(
    State(state): State<ServerState>,
    Query(query): Query<BrowserHistoryQuery>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    with_browser_data(&state, |data| {
        Ok(data.history_response(query.query.as_deref()))
    })
}

async fn browser_history_record(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    let request: BrowserHistoryRecordRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.record_history(request, now_ms()))
}

async fn browser_history_title(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    let request: BrowserHistoryTitleRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.update_history_title(request))
}

async fn browser_history_url(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    let request: BrowserHistoryUrlRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.update_history_url(request))
}

async fn browser_history_delete(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    let request: BrowserHistoryDeleteRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.delete_history(request))
}

async fn browser_history_clear(
    State(state): State<ServerState>,
) -> Result<Json<BrowserHistoryResponse>, ServerError> {
    with_browser_data(&state, |data| data.clear_history())
}

async fn browser_search_engines_get(
    State(state): State<ServerState>,
) -> Result<Json<BrowserSearchEnginesSnapshot>, ServerError> {
    with_browser_data(&state, |data| Ok(data.search_engines_snapshot()))
}

async fn browser_search_engines_select(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserSearchEnginesSnapshot>, ServerError> {
    let request: BrowserSearchEngineSelectRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.select_search_engine(&request.id))
}

async fn browser_search_engines_save(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserSearchEnginesSnapshot>, ServerError> {
    let request: BrowserSearchEngineSaveRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.save_search_engine(request))
}

async fn browser_search_engines_delete(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<BrowserSearchEnginesSnapshot>, ServerError> {
    let request: BrowserSearchEngineDeleteRequest = parse_body(body)?;
    with_browser_data(&state, |data| data.delete_search_engine(request))
}

/// `GET /api/v1/browser/ports/scan?ports=3000,8080` — probes real localhost
/// TCP ports and reports health, endpoint and listener process details.
async fn browser_ports_scan(
    Query(query): Query<BrowserPortScanQuery>,
) -> Result<Json<BrowserPortScanResponse>, ServerError> {
    let ports = parse_scan_ports(query.ports.as_deref())?;
    let scanned = scan_ports(&ports).await.map_err(invalid_request)?;
    let mut entries = Vec::with_capacity(scanned.len());
    for item in scanned {
        let details = if item.is_open {
            Some(get_port_details(item.port).await)
        } else {
            None
        };
        let entry = match details {
            Some(details) => {
                let details = map_port_details(details);
                BrowserPortScanEntry {
                    port: item.port,
                    is_open: details.is_open,
                    healthy: details.is_open,
                    response_time_ms: item.response_time_ms,
                    host: "localhost".to_string(),
                    protocol: details.protocol,
                    local_address: details.local_address,
                    processes: details.processes,
                    process_error: details.process_error,
                }
            }
            None => BrowserPortScanEntry {
                port: item.port,
                is_open: false,
                healthy: false,
                response_time_ms: item.response_time_ms,
                host: "localhost".to_string(),
                protocol: "TCP".to_string(),
                local_address: format!("127.0.0.1:{}", item.port),
                processes: Vec::new(),
                process_error: None,
            },
        };
        entries.push(entry);
    }
    Ok(Json(BrowserPortScanResponse { ports: entries }))
}

/// `GET /api/v1/browser/ports/details?port=3000` — probe one port and collect
/// listening process details through the platform command runner.
async fn browser_port_details(
    Query(query): Query<RawPortQuery>,
) -> Result<Json<BrowserPortDetails>, ServerError> {
    let port = parse_port_param(query.port.as_deref())?;
    let details = get_port_details(port).await;
    Ok(Json(map_port_details(details)))
}

/// Browser routes merged into the main app router.
pub(super) fn router() -> Router<ServerState> {
    Router::new()
        .route(
            "/api/v1/browser/default-status",
            get(get_default_browser_status),
        )
        .route(
            "/api/v1/browser/default-register",
            post(register_default_browser),
        )
        .route(
            "/api/v1/browser/default-open-settings",
            post(open_default_browser_settings),
        )
        .route("/api/v1/browser/state", get(browser_state))
        .route("/api/v1/browser/tabs", post(browser_create_tab))
        .route("/api/v1/browser/navigate", post(browser_navigate))
        .route("/api/v1/browser/back", post(browser_back))
        .route("/api/v1/browser/forward", post(browser_forward))
        .route("/api/v1/browser/reload", post(browser_reload))
        .route("/api/v1/browser/stop", post(browser_stop))
        .route("/api/v1/browser/focus", post(browser_focus))
        .route("/api/v1/browser/pointer", post(browser_pointer))
        .route("/api/v1/browser/wheel", post(browser_wheel))
        .route("/api/v1/browser/key", post(browser_key))
        .route("/api/v1/browser/ime", post(browser_ime))
        .route("/api/v1/browser/clipboard", post(browser_clipboard))
        .route("/api/v1/browser/script", post(support::browser_script))
        .route("/api/v1/browser/tabs/reorder", post(browser_reorder_tabs))
        .route(
            "/api/v1/browser/bookmarks/move",
            post(support::browser_move_bookmark),
        )
        .route("/api/v1/browser/close", post(browser_close))
        .route("/api/v1/browser/resize", post(browser_resize))
        .route("/api/v1/browser/frame", get(browser_frame))
        .route("/api/v1/browser/downloads", get(browser_downloads))
        .route(
            "/api/v1/browser/downloads/settings",
            get(browser_download_settings),
        )
        .route(
            "/api/v1/browser/downloads/update-settings",
            post(browser_download_update_settings),
        )
        .route(
            "/api/v1/browser/downloads/clear-history",
            post(browser_download_clear_history),
        )
        .route(
            "/api/v1/browser/downloads/remove",
            post(browser_download_remove),
        )
        .route(
            "/api/v1/browser/downloads/delete-file",
            post(browser_download_delete_file),
        )
        .route(
            "/api/v1/browser/downloads/open",
            post(browser_download_open),
        )
        .route(
            "/api/v1/browser/downloads/show",
            post(browser_download_show),
        )
        .route(
            "/api/v1/browser/downloads/reveal",
            post(browser_download_show),
        )
        .route(
            "/api/v1/browser/downloads/open-folder",
            post(browser_download_open_folder),
        )
        .route(
            "/api/v1/browser/downloads/pause",
            post(browser_download_pause),
        )
        .route(
            "/api/v1/browser/downloads/resume",
            post(browser_download_resume),
        )
        .route(
            "/api/v1/browser/downloads/cancel",
            post(browser_download_cancel),
        )
        .route(
            "/api/v1/browser/downloads/redownload",
            post(browser_download_redownload),
        )
        .route("/api/v1/browser/bookmarks", get(browser_bookmarks_get))
        .route("/api/v1/browser/bookmarks/add", post(browser_bookmarks_add))
        .route(
            "/api/v1/browser/bookmarks/toggle",
            post(browser_bookmarks_toggle),
        )
        .route(
            "/api/v1/browser/bookmarks/update",
            post(browser_bookmarks_update),
        )
        .route(
            "/api/v1/browser/bookmarks/remove",
            post(browser_bookmarks_remove),
        )
        .route(
            "/api/v1/browser/bookmarks/remove-url",
            post(browser_bookmarks_remove_url),
        )
        .route(
            "/api/v1/browser/bookmarks/delete-all",
            post(browser_bookmarks_delete_all),
        )
        .route(
            "/api/v1/browser/bookmarks/import",
            post(browser_bookmarks_import),
        )
        .route(
            "/api/v1/browser/bookmarks/export",
            get(browser_bookmarks_export),
        )
        .route(
            "/api/v1/browser/folders/create",
            post(browser_folder_create),
        )
        .route(
            "/api/v1/browser/folders/update",
            post(browser_folder_update),
        )
        .route(
            "/api/v1/browser/folders/delete",
            post(browser_folder_delete),
        )
        .route("/api/v1/browser/history", get(browser_history_get))
        .route(
            "/api/v1/browser/history/record",
            post(browser_history_record),
        )
        .route("/api/v1/browser/history/title", post(browser_history_title))
        .route("/api/v1/browser/history/url", post(browser_history_url))
        .route(
            "/api/v1/browser/history/delete",
            post(browser_history_delete),
        )
        .route("/api/v1/browser/history/clear", post(browser_history_clear))
        .route(
            "/api/v1/browser/search-engines",
            get(browser_search_engines_get),
        )
        .route(
            "/api/v1/browser/search-engines/select",
            post(browser_search_engines_select),
        )
        .route(
            "/api/v1/browser/search-engines/save",
            post(browser_search_engines_save),
        )
        .route(
            "/api/v1/browser/search-engines/delete",
            post(browser_search_engines_delete),
        )
        .route("/api/v1/browser/ports/scan", get(browser_ports_scan))
        .route("/api/v1/browser/ports/details", get(browser_port_details))
}

fn with_browser_data<T>(
    state: &ServerState,
    action: impl FnOnce(&mut BrowserDataStore) -> Result<T, BrowserDataError>,
) -> Result<Json<T>, ServerError> {
    let mut guard = state
        .browser_data
        .lock()
        .map_err(|_| internal("browser data lock poisoned"))?;
    let value = action(&mut guard).map_err(browser_data_error)?;
    Ok(Json(value))
}
