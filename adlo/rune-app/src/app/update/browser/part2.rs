#![allow(clippy::redundant_closure_call, unreachable_patterns)]
use super::*;

// Mechanical partition of reduce() match arms; behavior is unchanged.
pub(super) fn reduce_part2(
    state: &mut AppState,
    action: Option<Action>,
) -> (Vec<Effect>, Option<Action>) {
    let Some(action) = action else {
        return (Vec::new(), None);
    };
    match action {
        Action::BrowserFrameLoaded {
            tab_id,
            frame_id,
            generation,
            width,
            height,
            bytes,
        } => (
            (|| -> Vec<Effect> {
                let Some(pending) = state.browser.frame_pending.as_ref() else {
                    return Vec::new();
                };
                if pending.tab_id != tab_id
                    || pending.frame_id != frame_id
                    || pending.generation != generation
                    || pending.width != width
                    || pending.height != height
                {
                    return Vec::new();
                }
                state.browser.frame_pending = None;
                if state.browser.tab(&tab_id).is_none() {
                    return Vec::new();
                }
                // 204 No Content for a stale frame: keep the previous real frame.
                if bytes.is_empty() {
                    return Vec::new();
                }
                let expected = u64::from(width) * u64::from(height) * 4;
                if expected == 0 || bytes.len() as u64 != expected {
                    state.browser.frame_error = Some(format!(
                        "browser frame size mismatch: expected {expected} bytes, got {}",
                        bytes.len()
                    ));
                    return Vec::new();
                }
                let pixels = rune::Pixels::from_rgba(width, height, bytes);
                if pixels.size() != (width, height) {
                    state.browser.frame_error =
                        Some("browser frame decode failed: invalid RGBA dimensions".to_string());
                    return Vec::new();
                }
                let url = state
                    .browser
                    .tab(&tab_id)
                    .map(|tab| tab.url.clone())
                    .unwrap_or_default();
                state.browser.frame = Some(BrowserFrame {
                    tab_id,
                    url,
                    frame_id,
                    width,
                    height,
                    pixels,
                });
                state.browser.frame_error = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserFrameFailed {
            tab_id,
            frame_id,
            generation,
            message,
        } => (
            (|| -> Vec<Effect> {
                if let Some(pending) = state.browser.frame_pending.as_ref()
                    && pending.tab_id == tab_id
                    && pending.frame_id == frame_id
                    && pending.generation == generation
                {
                    state.browser.frame_pending = None;
                    state.browser.frame_error = Some(message);
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserLayoutMeasured { host, rect, scale } => (
            (|| -> Vec<Effect> {
                if !rect[2].is_finite()
                    || !rect[3].is_finite()
                    || rect[2] <= 0.0
                    || rect[3] <= 0.0
                    || !scale.is_finite()
                    || scale <= 0.0
                {
                    return Vec::new();
                }
                let changed = match state.browser.layout(&host) {
                    Some(previous) => {
                        (previous.rect[2] - rect[2]).abs() >= BROWSER_RESIZE_EPSILON
                            || (previous.rect[3] - rect[3]).abs() >= BROWSER_RESIZE_EPSILON
                            || (previous.scale - scale).abs() >= 0.001
                    }
                    None => true,
                };
                if !changed {
                    return Vec::new();
                }
                state
                    .browser
                    .layouts
                    .insert(host.clone(), BrowserHostLayout { rect, scale });
                maybe_resize_for_host(state, &host)
            })(),
            None,
        ),
        Action::BrowserFetchLibrary { .. } => (
            (|| -> Vec<Effect> { request_library_effect(state) })(),
            None,
        ),
        Action::BrowserLibraryLoaded {
            bookmarks,
            history,
            search_engines,
            generation,
        } => (
            (|| -> Vec<Effect> {
                if generation != state.browser.library_generation {
                    return Vec::new();
                }
                state.browser.library_loading = false;
                state.browser.library_loaded = true;
                state.browser.library_error = None;
                state.browser.apply_bookmarks(bookmarks);
                state.browser.apply_history(history);
                state.browser.apply_search_engines(search_engines);
                if let Some(url) = state.browser.bookmark_open_after.take() {
                    return open_url_effects(state, &url, BrowserOpenMode::NewTab);
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserLibraryFailed {
            message,
            generation,
        } => (
            (|| -> Vec<Effect> {
                if generation != state.browser.library_generation {
                    return Vec::new();
                }
                state.browser.library_loading = false;
                state.browser.library_loaded = true;
                state.browser.library_error = Some(message);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserLibraryActionFailed(message) => (
            (|| -> Vec<Effect> {
                state.browser.library_error = Some(message);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBookmarksUpdated(snapshot) => (
            (|| -> Vec<Effect> {
                state.browser.apply_bookmarks(snapshot);
                if let Some(url) = state.browser.bookmark_open_after.take() {
                    return open_url_effects(state, &url, BrowserOpenMode::NewTab);
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBookmarksAdd(request) => (
            (|| -> Vec<Effect> {
                library_mutation_effect(state, Effect::BrowserBookmarksAdd(request))
            })(),
            None,
        ),
        Action::BrowserBookmarkToggle { url, title } => (
            (|| -> Vec<Effect> {
                library_mutation_effect(state, Effect::BrowserBookmarkToggle { url, title })
            })(),
            None,
        ),
        Action::BrowserBookmarkRemoveUrl(url) => (
            (|| -> Vec<Effect> {
                library_mutation_effect(state, Effect::BrowserBookmarkRemoveUrl(url))
            })(),
            None,
        ),
        Action::BrowserBookmarkUpdate { id, url, title } => (
            (|| -> Vec<Effect> {
                library_mutation_effect(state, Effect::BrowserBookmarkUpdate { id, url, title })
            })(),
            None,
        ),
        Action::BrowserBookmarkRemove { id, url } => (
            (|| -> Vec<Effect> {
                library_mutation_effect(state, Effect::BrowserBookmarkRemove { id, url })
            })(),
            None,
        ),
        Action::BrowserBookmarksDeleteAll => (
            (|| -> Vec<Effect> {
                library_mutation_effect(state, Effect::BrowserBookmarksDeleteAll)
            })(),
            None,
        ),
        Action::BrowserFolderCreate {
            name,
            parent_id,
            parent_type,
        } => (
            (|| -> Vec<Effect> {
                library_mutation_effect(
                    state,
                    Effect::BrowserFolderCreate {
                        name,
                        parent_id,
                        parent_type,
                    },
                )
            })(),
            None,
        ),
        Action::BrowserFolderRenameStart(id) => (
            (|| -> Vec<Effect> {
                let Some(name) = state.browser.folder(&id).map(|folder| folder.name.clone()) else {
                    return Vec::new();
                };
                state.browser.folder_rename = Some(BrowserFolderRenameState {
                    id,
                    name: rune::TextEdit::new(name),
                });
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserFolderRenameSubmit => (
            (|| -> Vec<Effect> {
                let Some(rename) = state.browser.folder_rename.take() else {
                    return Vec::new();
                };
                let name = rename.name.text.trim().to_string();
                if name.is_empty() {
                    state.browser.library_error =
                        Some(i18n::t(state.language, "browser.folderNameRequired").to_string());
                    return Vec::new();
                }
                library_mutation_effect(
                    state,
                    Effect::BrowserFolderUpdate {
                        id: rename.id,
                        name,
                    },
                )
            })(),
            None,
        ),
        Action::BrowserFolderRenameCancel => (
            (|| -> Vec<Effect> {
                state.browser.folder_rename = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserFolderDelete(id) => (
            (|| -> Vec<Effect> {
                if state
                    .browser
                    .folder_rename
                    .as_ref()
                    .is_some_and(|rename| rename.id == id)
                {
                    state.browser.folder_rename = None;
                }
                if state.shell.browser_selected_folder_id.as_deref() == Some(id.as_str()) {
                    state.shell.browser_selected_folder_id = None;
                }
                library_mutation_effect(state, Effect::BrowserFolderDelete(id))
            })(),
            None,
        ),
        Action::BrowserNewFolderStart { parent_id } => (
            (|| -> Vec<Effect> {
                state.browser.folder_create = Some(BrowserFolderCreateState {
                    parent_id,
                    name: rune::TextEdit::new(""),
                });
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserNewFolderSubmit => (
            (|| -> Vec<Effect> {
                let Some(create) = state.browser.folder_create.take() else {
                    return Vec::new();
                };
                let name = create.name.text.trim().to_string();
                if name.is_empty() {
                    state.browser.folder_create = Some(create);
                    state.browser.library_error =
                        Some(i18n::t(state.language, "browser.folderNameRequired").to_string());
                    return Vec::new();
                }
                let parent_type = create.parent_id.as_ref().map(|_| "folder".to_string());
                library_mutation_effect(
                    state,
                    Effect::BrowserFolderCreate {
                        name,
                        parent_id: create.parent_id,
                        parent_type,
                    },
                )
            })(),
            None,
        ),
        Action::BrowserNewFolderCancel => (
            (|| -> Vec<Effect> {
                state.browser.folder_create = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserHistoryUpdated(response) => (
            (|| -> Vec<Effect> {
                state.browser.apply_history(response);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserHistoryRecord { url, title } => (
            (|| -> Vec<Effect> {
                if state.base_url.is_none() || !is_history_candidate(&url) {
                    return Vec::new();
                }
                vec![Effect::BrowserHistoryRecord { url, title }]
            })(),
            None,
        ),
        Action::BrowserHistoryDelete(id) => (
            (|| -> Vec<Effect> {
                library_mutation_effect(state, Effect::BrowserHistoryDelete(id))
            })(),
            None,
        ),
        Action::BrowserHistoryDeleteLevel { level, key } => (
            (|| -> Vec<Effect> {
                library_mutation_effect(state, Effect::BrowserHistoryDeleteLevel { level, key })
            })(),
            None,
        ),
        Action::BrowserHistoryClear => (
            (|| -> Vec<Effect> { library_mutation_effect(state, Effect::BrowserHistoryClear) })(),
            None,
        ),
        Action::BrowserSearchEnginesUpdated(snapshot) => (
            (|| -> Vec<Effect> {
                state.browser.apply_search_engines(snapshot);
                let had_form = state.browser.search_engine_form.take().is_some();
                state.browser.search_engine_error = None;
                if had_form {
                    state.browser.search_engine_menu_open = false;
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserSelectSearchEngine(id) => (
            (|| -> Vec<Effect> {
                let engines = if state.browser.search_engines.is_empty() {
                    adlo_protocol::builtin_search_engines()
                } else {
                    state.browser.search_engines.clone()
                };
                let Some(engine) = engines.iter().find(|engine| engine.id == id).cloned() else {
                    return Vec::new();
                };
                state.browser.default_search_engine_id = id.clone();
                for entry in &mut state.browser.search_engines {
                    entry.is_default = entry.id == id;
                }
                state.browser.search_engine_menu_open = false;
                state.browser.search_engine_form = None;
                state.browser.search_engine_error = None;
                if state.base_url.is_none() {
                    return Vec::new();
                }
                let mut effects = vec![Effect::BrowserSearchEngineSelect(id)];
                if let Some(tab_id) = focused_tab_id(state)
                    && let Some(tab) = state.browser.tab(&tab_id).cloned()
                {
                    let query = extract_search_query_from_url(&tab.url, &engines);
                    if !query.is_empty() {
                        let next = build_search_url(&engine, &query);
                        if next != tab.url {
                            state.browser.address_synced_url = next.clone();
                            effects.push(Effect::BrowserNavigate { tab_id, url: next });
                        }
                    }
                }
                effects
            })(),
            None,
        ),
        other => (Vec::new(), Some(other)),
    }
}
