#![allow(unused_braces, unreachable_patterns)]
use super::*;

// Generated mechanical arm partition of perform_native; behavior is unchanged.
pub(super) fn perform_native_part2(
    base: &str,
    effect: &Effect,
    handled: &mut bool,
) -> Result<Vec<Action>, String> {
    match effect {
        Effect::BrowserFetchState => {
            *handled = true;
            {
                let browser_state: BrowserState = get(base, "/browser/state")?;
                Ok(vec![Action::BrowserStateLoaded(browser_state)])
            }
        }
        Effect::BrowserCreateTab {
            request,
            center_tab_id,
        } => {
            *handled = true;
            {
                let tab: BrowserTab = send(base, Method::POST, "/browser/tabs", request)?;
                Ok(vec![Action::BrowserTabCreated {
                    tab,
                    center_tab_id: center_tab_id.clone(),
                }])
            }
        }
        Effect::BrowserNavigate { tab_id, url } => {
            *handled = true;
            {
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
        }
        Effect::BrowserBack { tab_id } => {
            *handled = true;
            {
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
        }
        Effect::BrowserForward { tab_id } => {
            *handled = true;
            {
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
        }
        Effect::BrowserReload { tab_id } => {
            *handled = true;
            {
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
        }
        Effect::BrowserStop { tab_id } => {
            *handled = true;
            {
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
        }
        Effect::BrowserFocus { tab_id } => {
            *handled = true;
            {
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
        }
        Effect::BrowserClose { tab_id } => {
            *handled = true;
            {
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
        }
        Effect::BrowserResize {
            tab_id,
            width_pt,
            height_pt,
            scale,
        } => {
            *handled = true;
            {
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
        }
        Effect::BrowserFetchFrame {
            tab_id,
            frame_id,
            generation,
            width,
            height,
        } => {
            *handled = true;
            {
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
        }
        Effect::BrowserFetchLibrary { generation } => {
            *handled = true;
            {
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
        }
        Effect::BrowserBookmarksAdd(request) => {
            *handled = true;
            {
                let snapshot: BrowserBookmarksSnapshot =
                    send(base, Method::POST, "/browser/bookmarks/add", request)?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
        }
        Effect::BrowserBookmarkToggle { url, title } => {
            *handled = true;
            {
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
        }
        Effect::BrowserBookmarkRemoveUrl(url) => {
            *handled = true;
            {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/bookmarks/remove-url",
                    &BrowserRemoveBookmarkUrlRequest { url: url.clone() },
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
        }
        Effect::BrowserBookmarkUpdate { id, url, title } => {
            *handled = true;
            {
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
        }
        Effect::BrowserBookmarkRemove { id, url } => {
            *handled = true;
            {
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
        }
        Effect::BrowserBookmarksDeleteAll => {
            *handled = true;
            {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/bookmarks/delete-all",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
        }
        Effect::BrowserFolderCreate {
            name,
            parent_id,
            parent_type,
        } => {
            *handled = true;
            {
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
        }
        Effect::BrowserFolderUpdate { id, name } => {
            *handled = true;
            {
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
        }
        Effect::BrowserFolderDelete(id) => {
            *handled = true;
            {
                let snapshot: BrowserBookmarksSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/folders/delete",
                    &BrowserDeleteFolderRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserBookmarksUpdated(snapshot)])
            }
        }
        Effect::BrowserHistoryRecord { url, title } => {
            *handled = true;
            {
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
        }
        Effect::BrowserHistoryDelete(id) => {
            *handled = true;
            {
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
        }
        Effect::BrowserHistoryDeleteLevel { level, key } => {
            *handled = true;
            {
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
        }
        Effect::BrowserHistoryClear => {
            *handled = true;
            {
                let response: BrowserHistoryResponse = send(
                    base,
                    Method::POST,
                    "/browser/history/clear",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::BrowserHistoryUpdated(response)])
            }
        }
        Effect::BrowserSearchEngineSelect(id) => {
            *handled = true;
            {
                let snapshot: BrowserSearchEnginesSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/search-engines/select",
                    &BrowserSearchEngineSelectRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserSearchEnginesUpdated(snapshot)])
            }
        }
        Effect::BrowserSearchEngineSave {
            id,
            name,
            url_template,
        } => {
            *handled = true;
            {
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
        }
        Effect::BrowserSearchEngineDelete(id) => {
            *handled = true;
            {
                let snapshot: BrowserSearchEnginesSnapshot = send(
                    base,
                    Method::POST,
                    "/browser/search-engines/delete",
                    &BrowserSearchEngineDeleteRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserSearchEnginesUpdated(snapshot)])
            }
        }
        Effect::BrowserPointerInput(input) => {
            *handled = true;
            {
                let _: bool = send(base, Method::POST, "/browser/pointer", input)?;
                Ok(Vec::new())
            }
        }
        Effect::BrowserWheelInput(input) => {
            *handled = true;
            {
                let _: bool = send(base, Method::POST, "/browser/wheel", input)?;
                Ok(Vec::new())
            }
        }
        Effect::BrowserKeyInput(input) => {
            *handled = true;
            {
                let _: bool = send(base, Method::POST, "/browser/key", input)?;
                Ok(Vec::new())
            }
        }
        Effect::BrowserImeInput(input) => {
            *handled = true;
            {
                let _: bool = send(base, Method::POST, "/browser/ime", input)?;
                Ok(Vec::new())
            }
        }
        Effect::BrowserFocusInput(input) => {
            *handled = true;
            {
                let _: BrowserTab = send(base, Method::POST, "/browser/focus", input)?;
                Ok(Vec::new())
            }
        }
        Effect::BrowserPortScan { ports, generation } => {
            *handled = true;
            {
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
        }
        Effect::BrowserPortDetails { port, generation } => {
            *handled = true;
            {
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
        }
        Effect::BrowserBackgroundLoad { .. } | Effect::BrowserCopyText { .. } => {
            *handled = true;
            { perform_local(effect).ok_or_else(|| "local browser effect".to_string()) }
        }
        Effect::BrowserDownloadsFetch { generation } => {
            *handled = true;
            {
                let downloads: Vec<BrowserDownloadRecord> = get(base, "/browser/downloads")?;
                Ok(vec![Action::BrowserDownloadsLoaded {
                    generation: *generation,
                    downloads,
                }])
            }
        }
        _ => Ok(Vec::new()),
    }
}
