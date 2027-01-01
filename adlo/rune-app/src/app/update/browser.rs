//! Browser panel/center actions, runtime state events, frame fetching and
//! viewport resize coordination. Effects describe all I/O; no reducer arm
//! performs HTTP.

use super::shared::*;
use super::*;

use crate::features::browser::landing::{self, PortDetailsPending, PortRenameState};
use crate::features::browser::{
    BROWSER_HOST_CENTER, BROWSER_HOST_PANEL, BROWSER_RESIZE_EPSILON, BrowserBookmarkDialogState,
    BrowserFolderCreateState, BrowserFolderRenameState, BrowserFrame, BrowserFramePending,
    BrowserHostLayout, BrowserOpenMode, BrowserSearchEngineFormState, BrowserTestTrace,
    display_title, is_new_tab_url,
};
use adlo_protocol::{
    BrowserAddBookmarkRequest, build_search_url, extract_search_query_from_url,
    is_history_candidate, is_placeholder_title, resolve_address_query,
    validate_search_engine_template,
};

fn page_input_allowed(state: &AppState, tab_id: &str) -> bool {
    state.base_url.is_some() && state.browser.connected && state.browser.tab(tab_id).is_some()
}

fn push_focus_effect(state: &mut AppState, tab_id: &str, focused: bool, effects: &mut Vec<Effect>) {
    let input = BrowserFocusInput {
        tab_id: tab_id.to_string(),
        focused,
    };
    state.browser.trace(BrowserTestTrace::Focus(input.clone()));
    if page_input_allowed(state, tab_id) {
        effects.push(Effect::BrowserFocusInput(input));
    }
}

fn cancel_browser_ime(state: &mut AppState, tab_id: &str, effects: &mut Vec<Effect>) {
    if state.browser.ime_tab_id.as_deref() != Some(tab_id) || state.browser.ime_preedit.is_none() {
        return;
    }
    state.browser.clear_ime();
    let input = BrowserImeInput {
        tab_id: tab_id.to_string(),
        action: BrowserImeAction::Cancel,
        text: String::new(),
    };
    state.browser.trace(BrowserTestTrace::Ime(input.clone()));
    if page_input_allowed(state, tab_id) {
        effects.push(Effect::BrowserImeInput(input));
    }
}

/// Clear page focus and emit blur (plus an IME cancel when composing).
fn blur_page_focus(state: &mut AppState, effects: &mut Vec<Effect>) {
    let Some(tab_id) = state.browser.page_focus_tab.take() else {
        return;
    };
    cancel_browser_ime(state, &tab_id, effects);
    let input = BrowserFocusInput {
        tab_id: tab_id.clone(),
        focused: false,
    };
    state.browser.clear_page_focus(&tab_id);
    state.browser.trace(BrowserTestTrace::Focus(input.clone()));
    if page_input_allowed(state, &tab_id) {
        effects.push(Effect::BrowserFocusInput(input));
    }
}

fn set_offline(state: &mut AppState) -> Vec<Effect> {
    state.browser.loaded = true;
    state.browser.loading = false;
    state.browser.connected = false;
    state.browser.error = Some(i18n::t(state.language, "browser.offline").to_string());
    state.browser.frame = None;
    state.browser.frame_pending = None;
    state.browser.frame_error = None;
    state.browser.creating = false;
    state.browser.resize_pending.clear();
    Vec::new()
}

fn request_state_effect(state: &mut AppState, _silent: bool) -> Vec<Effect> {
    if state.base_url.is_none() {
        return set_offline(state);
    }
    if state.browser.loading {
        return Vec::new();
    }
    state.browser.loading = true;
    vec![Effect::BrowserFetchState]
}

fn begin_browser_create(
    state: &mut AppState,
    url: Option<String>,
    center_tab_id: Option<String>,
    host: &str,
) -> Vec<Effect> {
    if state.base_url.is_none() {
        return set_offline(state);
    }
    state.browser.creating = true;
    state.browser.error = None;
    let viewport = state.browser.viewport_for_host(host);
    let request = BrowserCreateTabRequest {
        url,
        width_pt: viewport.map(|viewport| viewport.width_pt),
        height_pt: viewport.map(|viewport| viewport.height_pt),
        scale: viewport.map(|viewport| viewport.scale),
    };
    vec![Effect::BrowserCreateTab {
        request,
        center_tab_id,
    }]
}

fn focused_tab_id(state: &AppState) -> Option<String> {
    if let Some(center) = state
        .shell
        .active_center_tab()
        .filter(|tab| tab.kind == CenterTabKind::Browser)
    {
        return center
            .ref_id
            .clone()
            .filter(|id| state.browser.tab(id).is_some());
    }
    state.browser.panel_tab_id()
}

fn host_tab_id(state: &AppState, host: &str) -> Option<String> {
    if host == BROWSER_HOST_CENTER {
        state
            .shell
            .active_center_tab()
            .filter(|tab| tab.kind == CenterTabKind::Browser)
            .and_then(|tab| tab.ref_id.clone())
            .filter(|id| state.browser.tab(id).is_some())
    } else {
        state.browser.panel_tab_id()
    }
}

fn resolve_tab_for_action(state: &AppState, requested: Option<&str>) -> Option<String> {
    requested
        .filter(|id| state.browser.tab(id).is_some())
        .map(str::to_string)
        .or_else(|| focused_tab_id(state))
        .filter(|id| state.browser.tab(id).is_some())
}

/// Request background image decoding when the persisted config points at an
/// image file not yet loaded for the current generation.
pub(super) fn request_background_load_if_needed(state: &mut AppState, force: bool) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    if !force && !state.browser.background_needs_load() {
        return Vec::new();
    }
    let Some(path) = state.browser.landing.background.asset_path.clone() else {
        return Vec::new();
    };
    if path.trim().is_empty() {
        return Vec::new();
    }
    let generation = state.browser.next_background_generation();
    state.browser.background_loading = true;
    state.browser.background_error = None;
    vec![Effect::BrowserBackgroundLoad { path, generation }]
}

fn begin_port_scan(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.browser.port_scan_loaded = true;
        state.browser.port_scanning = false;
        state.browser.port_scan_error =
            Some(i18n::t(state.language, "browser.offline").to_string());
        return Vec::new();
    }
    let mut ports = landing::scan_request_ports(&state.browser.landing);
    if ports.is_empty() {
        state.browser.port_scan_loaded = true;
        state.browser.port_scanning = false;
        state.browser.port_scan_error =
            Some(i18n::t(state.language, "browser.portScanEmpty").to_string());
        return Vec::new();
    }
    ports.truncate(100);
    let generation = state.browser.next_port_scan_generation();
    state.browser.port_scanning = true;
    state.browser.port_scan_loaded = true;
    state.browser.port_scan_error = None;
    state.browser.port_scan_pending = Some(generation);
    vec![Effect::BrowserPortScan { ports, generation }]
}

fn maybe_request_port_scan(state: &mut AppState) -> Vec<Effect> {
    if state.browser.port_scan_loaded || state.browser.port_scanning {
        return Vec::new();
    }
    begin_port_scan(state)
}

fn begin_port_details_request(state: &mut AppState, port: u16, copy_pid: bool) -> Vec<Effect> {
    if state.base_url.is_none() {
        let message = i18n::t(state.language, "browser.offline").to_string();
        state
            .browser
            .port_details_errors
            .insert(port, message.clone());
        if copy_pid {
            toast(state, ToastKind::Warning, message);
        }
        return Vec::new();
    }
    let generation = state.browser.next_port_details_generation();
    state.browser.port_details_pending = Some(PortDetailsPending {
        port,
        generation,
        copy_pid,
    });
    state.browser.port_details_errors.remove(&port);
    vec![Effect::BrowserPortDetails { port, generation }]
}

fn copy_pid_effect(state: &mut AppState, port: u16) -> Vec<Effect> {
    let Some(details) = state.browser.port_details.get(&port).cloned() else {
        return begin_port_details_request(state, port, true);
    };
    if details.process_error.is_some() {
        let message = i18n::t(state.language, "browser.copyPidUnavailable").to_string();
        state.browser.copy_notice = Some(message.clone());
        toast(state, ToastKind::Warning, message);
        return Vec::new();
    }
    if details.processes.is_empty() {
        let message = i18n::t(state.language, "browser.copyPidNotFound").to_string();
        state.browser.copy_notice = Some(message.clone());
        toast(state, ToastKind::Warning, message);
        return Vec::new();
    }
    let text = details
        .processes
        .iter()
        .map(|process| process.pid.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    state.browser.copy_notice = Some(i18n::t(state.language, "browser.copyPidDone").to_string());
    vec![Effect::BrowserCopyText { text }]
}

fn browser_open_url(
    state: &mut AppState,
    url: &str,
    center: bool,
    tab_id: Option<String>,
) -> Vec<Effect> {
    let url = url.trim().to_string();
    if url.is_empty() {
        return Vec::new();
    }
    if center {
        return center_open_browser_url(state, Some(url));
    }
    if state.base_url.is_none() {
        return set_offline(state);
    }
    // DSH loopback auth URL resolution is not available yet; the original
    // URL is opened truthfully instead of fabricating a tokenized entry URL.
    let _ = landing::classify_local_auth_url(&url);
    if let Some(target) = resolve_tab_for_action(state, tab_id.as_deref()) {
        if state.browser.connected {
            state.browser.error = None;
        }
        state.browser.address_synced_url = url.clone();
        vec![Effect::BrowserNavigate {
            tab_id: target,
            url,
        }]
    } else {
        let (host, center_id) = match active_center_browser_id(state) {
            Some(center_id) => (BROWSER_HOST_CENTER, Some(center_id)),
            None => (BROWSER_HOST_PANEL, None),
        };
        begin_browser_create(state, Some(url), center_id, host)
    }
}

/// Keep the shared address draft in sync with the focused browser tab without
/// overwriting an unsaved user edit when unrelated metadata arrives.
pub(super) fn sync_browser_address(state: &mut AppState) {
    if let Some(tab_id) = focused_tab_id(state)
        && let Some(tab) = state.browser.tab(&tab_id)
    {
        let tab_id = tab.id.clone();
        let url = tab.url.clone();
        let tab_changed = state.browser.address_tab_id.as_deref() != Some(tab_id.as_str());
        let url_changed = state.browser.address_synced_url != url;
        let editable = state.browser.address.text.trim().is_empty()
            || state.browser.address.text == state.browser.address_synced_url;
        if tab_changed || (url_changed && editable) {
            state.browser.address = rune::TextEdit::new(url.clone());
        }
        state.browser.address_tab_id = Some(tab_id);
        state.browser.address_synced_url = url;
        return;
    }
    if state.browser.tabs.is_empty() {
        if state.browser.address_tab_id.is_some() {
            state.browser.address = rune::TextEdit::new("");
        }
        state.browser.address_tab_id = None;
        state.browser.address_synced_url.clear();
    }
}

fn same_viewport(
    left: &crate::features::browser::BrowserViewport,
    right: &crate::features::browser::BrowserViewport,
) -> bool {
    (left.width_pt - right.width_pt).abs() < BROWSER_RESIZE_EPSILON
        && (left.height_pt - right.height_pt).abs() < BROWSER_RESIZE_EPSILON
        && (left.scale - right.scale).abs() < 0.001
}

fn maybe_resize_for_host(state: &mut AppState, host: &str) -> Vec<Effect> {
    if state.base_url.is_none() || !state.browser.connected {
        return Vec::new();
    }
    let Some(viewport) = state
        .browser
        .layout(host)
        .and_then(|layout| layout.viewport())
    else {
        return Vec::new();
    };
    let Some(tab_id) = host_tab_id(state, host) else {
        return Vec::new();
    };
    let Some(tab) = state.browser.tab(&tab_id) else {
        return Vec::new();
    };
    let matches = (tab.width_pt - viewport.width_pt).abs() < BROWSER_RESIZE_EPSILON
        && (tab.height_pt - viewport.height_pt).abs() < BROWSER_RESIZE_EPSILON
        && (tab.scale - viewport.scale).abs() < 0.001;
    if matches {
        state.browser.resize_pending.remove(&tab_id);
        return Vec::new();
    }
    if state
        .browser
        .resize_pending
        .get(&tab_id)
        .is_some_and(|pending| same_viewport(pending, &viewport))
    {
        return Vec::new();
    }
    state
        .browser
        .resize_pending
        .insert(tab_id.clone(), viewport);
    vec![Effect::BrowserResize {
        tab_id,
        width_pt: viewport.width_pt,
        height_pt: viewport.height_pt,
        scale: viewport.scale,
    }]
}

fn remove_browser_tab_local(state: &mut AppState, tab_id: &str) -> bool {
    let removed = state.browser.remove_tab(tab_id).is_some();
    let active_removed = state
        .shell
        .center_active_tab_id
        .as_deref()
        .and_then(|active| state.shell.center_tabs.iter().find(|tab| tab.id == active))
        .is_some_and(|tab| {
            tab.kind == CenterTabKind::Browser && tab.ref_id.as_deref() == Some(tab_id)
        });
    let before = state.shell.center_tabs.len();
    state.shell.center_tabs.retain(|tab| {
        !(tab.kind == CenterTabKind::Browser && tab.ref_id.as_deref() == Some(tab_id))
    });
    let mut center_changed = state.shell.center_tabs.len() != before;
    if state.shell.center_tabs.is_empty() {
        let next_id = format!("center-{}", state.shell.next_center_tab);
        state.shell.next_center_tab = state.shell.next_center_tab.wrapping_add(1);
        state
            .shell
            .center_tabs
            .push(CenterTab::launcher(next_id.clone()));
        state.shell.center_active_tab_id = Some(next_id);
        center_changed = true;
    } else if active_removed
        || state
            .shell
            .center_active_tab_id
            .as_deref()
            .is_some_and(|active| !state.shell.center_tabs.iter().any(|tab| tab.id == active))
    {
        state.shell.center_active_tab_id = state.shell.center_tabs.last().map(|tab| tab.id.clone());
        center_changed = true;
    }
    if center_changed {
        recompute_center_chooser(state);
    }
    if removed || center_changed {
        sync_browser_address(state);
    }
    center_changed
}

/// Close one browser tab locally and describe the real `/browser/close`
/// request. Returns whether center tabs changed and therefore need a UI-state
/// persist.
pub(super) fn close_browser_tab(state: &mut AppState, tab_id: &str) -> (Vec<Effect>, bool) {
    let existed = state.browser.tab(tab_id).is_some();
    let mut effects = Vec::new();
    if state.browser.page_focus_tab.as_deref() == Some(tab_id) {
        blur_page_focus(state, &mut effects);
    }
    let center_changed = remove_browser_tab_local(state, tab_id);
    if existed && state.base_url.is_some() {
        effects.push(Effect::BrowserClose {
            tab_id: tab_id.to_string(),
        });
    }
    (effects, center_changed)
}

/// Center launcher "打开浏览器": convert the launcher (or create a center tab)
/// and ensure a real browser tab exists.
pub(super) fn center_open_browser(state: &mut AppState) -> Vec<Effect> {
    center_open_browser_url(state, None)
}

/// Open a center browser tab and optionally navigate it to `url` (used by
/// landing shortcut/port "show in center" actions).
pub(super) fn center_open_browser_url(state: &mut AppState, url: Option<String>) -> Vec<Effect> {
    state.terminal.close_more_menu();
    state.terminal.close_group_menu();
    state.terminal.close_search();
    state.terminal.center_chooser_open = false;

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
    let (center_tab_id, existing_ref) = match active_index {
        Some(index) => match state.shell.center_tabs[index].kind {
            CenterTabKind::Launcher => {
                let tab = &mut state.shell.center_tabs[index];
                tab.kind = CenterTabKind::Browser;
                tab.ref_id = None;
                (tab.id.clone(), None)
            }
            CenterTabKind::Browser => {
                let tab = &state.shell.center_tabs[index];
                let existing = tab
                    .ref_id
                    .clone()
                    .filter(|id| state.browser.tab(id).is_some());
                (tab.id.clone(), existing)
            }
            CenterTabKind::Terminal => {
                let id = format!("center-{}", state.shell.next_center_tab);
                state.shell.next_center_tab = state.shell.next_center_tab.wrapping_add(1);
                state.shell.center_tabs.push(CenterTab {
                    id: id.clone(),
                    kind: CenterTabKind::Browser,
                    ref_id: None,
                });
                (id, None)
            }
        },
        None => {
            let id = format!("center-{}", state.shell.next_center_tab);
            state.shell.next_center_tab = state.shell.next_center_tab.wrapping_add(1);
            state.shell.center_tabs.push(CenterTab {
                id: id.clone(),
                kind: CenterTabKind::Browser,
                ref_id: None,
            });
            (id, None)
        }
    };
    state.shell.center_active_tab_id = Some(center_tab_id.clone());

    let mut effects = Vec::new();
    if state.base_url.is_none() {
        set_offline(state);
        return effects;
    }
    effects.extend(request_state_effect(state, false));
    if let Some(tab_id) = existing_ref {
        state.browser.active_tab_id = Some(tab_id.clone());
        sync_browser_address(state);
        if state.browser.connected {
            effects.push(Effect::BrowserFocus {
                tab_id: tab_id.clone(),
            });
        }
        if let Some(url) = url {
            if state.browser.connected {
                state.browser.error = None;
            }
            state.browser.address_synced_url = url.clone();
            effects.push(Effect::BrowserNavigate {
                tab_id: tab_id.clone(),
                url,
            });
        }
        effects.extend(maybe_resize_for_host(state, BROWSER_HOST_CENTER));
    } else if !state.browser.creating {
        effects.extend(begin_browser_create(
            state,
            url,
            Some(center_tab_id),
            BROWSER_HOST_CENTER,
        ));
    }
    effects.extend(persist_ui(state));
    effects
}

/// Called when the right-panel browser tool becomes visible.
pub(super) fn on_panel_browser_visible(state: &mut AppState) -> Vec<Effect> {
    sync_browser_address(state);
    let mut effects = Vec::new();
    if state.base_url.is_none() {
        return effects;
    }
    if !state.browser.loaded && !state.browser.loading {
        effects.extend(request_state_effect(state, false));
    } else if state.browser.loaded
        && state.browser.connected
        && state.browser.tabs.is_empty()
        && !state.browser.creating
        && state.browser.error.is_none()
    {
        effects.extend(begin_browser_create(state, None, None, BROWSER_HOST_PANEL));
    }
    if !state.browser.library_loaded && !state.browser.library_loading {
        effects.extend(request_library_effect(state));
    }
    effects.extend(maybe_resize_for_host(state, BROWSER_HOST_PANEL));
    effects.extend(maybe_request_port_scan(state));
    effects
}

/// Called when a center browser tab becomes active.
pub(super) fn on_center_browser_visible(state: &mut AppState) -> Vec<Effect> {
    sync_browser_address(state);
    let mut effects = Vec::new();
    if state.base_url.is_none() {
        return effects;
    }
    if !state.browser.loaded && !state.browser.loading {
        effects.extend(request_state_effect(state, false));
    }
    if let Some(tab_id) = host_tab_id(state, BROWSER_HOST_CENTER) {
        state.browser.active_tab_id = Some(tab_id.clone());
        state.browser.error = None;
        if state.browser.connected {
            effects.push(Effect::BrowserFocus { tab_id });
        }
    }
    if !state.browser.library_loaded && !state.browser.library_loading {
        effects.extend(request_library_effect(state));
    }
    effects.extend(maybe_resize_for_host(state, BROWSER_HOST_CENTER));
    effects.extend(maybe_request_port_scan(state));
    effects
}

fn tab_action_effect(
    state: &mut AppState,
    requested: Option<&str>,
    make: impl FnOnce(String) -> Effect,
) -> Vec<Effect> {
    if state.base_url.is_none() {
        return set_offline(state);
    }
    let Some(tab_id) = resolve_tab_for_action(state, requested) else {
        return Vec::new();
    };
    if state.browser.connected {
        state.browser.error = None;
    }
    vec![make(tab_id)]
}

fn active_center_browser_id(state: &AppState) -> Option<String> {
    state
        .shell
        .active_center_tab()
        .filter(|tab| tab.kind == CenterTabKind::Browser)
        .map(|tab| tab.id.clone())
}

fn begin_downloads_fetch(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.browser.downloads.loading = false;
        state.browser.downloads.loaded = true;
        state.browser.downloads.pending_list = None;
        state.browser.downloads.error =
            Some(i18n::t(state.language, "browser.offline").to_string());
        return Vec::new();
    }
    let generation = state.browser.downloads.next_list_generation();
    state.browser.downloads.loading = true;
    state.browser.downloads.error = None;
    state.browser.downloads.pending_list = Some(generation);
    vec![Effect::BrowserDownloadsFetch { generation }]
}

fn begin_download_settings_fetch(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.browser.downloads.settings_loading = false;
        state.browser.downloads.pending_settings = None;
        state.browser.downloads.settings_error =
            Some(i18n::t(state.language, "browser.offline").to_string());
        return Vec::new();
    }
    let generation = state.browser.downloads.next_settings_generation();
    state.browser.downloads.settings_loading = true;
    state.browser.downloads.settings_error = None;
    state.browser.downloads.pending_settings = Some(generation);
    vec![Effect::BrowserDownloadSettingsFetch { generation }]
}

fn begin_download_settings_update(
    state: &mut AppState,
    request: BrowserDownloadSettingsRequest,
) -> Vec<Effect> {
    if state.base_url.is_none() {
        let message = i18n::t(state.language, "browser.offline").to_string();
        state.browser.downloads.settings_error = Some(message.clone());
        toast(state, ToastKind::Warning, message);
        return Vec::new();
    }
    let generation = state.browser.downloads.next_settings_generation();
    state.browser.downloads.settings_loading = true;
    state.browser.downloads.settings_error = None;
    state.browser.downloads.pending_settings = Some(generation);
    vec![Effect::BrowserDownloadUpdateSettings {
        request,
        generation,
    }]
}

fn download_action_failed(
    state: &mut AppState,
    id: Option<String>,
    message: String,
) -> Vec<Effect> {
    if let Some(id) = id {
        state.browser.downloads.redownloading.remove(&id);
    }
    state.browser.downloads.action_error = Some(message.clone());
    toast(state, ToastKind::Warning, message);
    Vec::new()
}

fn download_offline_failure(state: &mut AppState, id: Option<String>) -> Vec<Effect> {
    let message = i18n::t(state.language, "browser.offline").to_string();
    download_action_failed(state, id, message)
}

fn request_library_effect(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.browser.library_loading = false;
        state.browser.library_loaded = true;
        if state.browser.library_error.is_none() {
            state.browser.library_error =
                Some(i18n::t(state.language, "browser.offline").to_string());
        }
        return Vec::new();
    }
    if state.browser.library_loading {
        return Vec::new();
    }
    state.browser.library_loading = true;
    state.browser.library_error = None;
    let generation = state.browser.next_library_generation();
    vec![Effect::BrowserFetchLibrary { generation }]
}

fn library_mutation_effect(state: &mut AppState, effect: Effect) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.browser.library_error = Some(i18n::t(state.language, "browser.offline").to_string());
        return Vec::new();
    }
    vec![effect]
}

fn open_url_effects(state: &mut AppState, raw: &str, mode: BrowserOpenMode) -> Vec<Effect> {
    let url = resolve_address_query(raw, Some(&state.browser.current_engine()));
    if url.is_empty() {
        return Vec::new();
    }
    if state.base_url.is_none() {
        state.browser.error = Some(i18n::t(state.language, "browser.offline").to_string());
        return Vec::new();
    }
    match mode {
        BrowserOpenMode::Current => {
            if let Some(tab_id) = focused_tab_id(state) {
                state.browser.error = None;
                state.browser.address_synced_url = url.clone();
                vec![Effect::BrowserNavigate { tab_id, url }]
            } else {
                let (host, center_id) = match active_center_browser_id(state) {
                    Some(center_id) => (BROWSER_HOST_CENTER, Some(center_id)),
                    None => (BROWSER_HOST_PANEL, None),
                };
                begin_browser_create(state, Some(url), center_id, host)
            }
        }
        BrowserOpenMode::NewTab => begin_browser_create(state, Some(url), None, BROWSER_HOST_PANEL),
        BrowserOpenMode::Center => {
            let active_center = state
                .shell
                .active_center_tab()
                .filter(|tab| tab.kind == CenterTabKind::Browser)
                .cloned();
            if let Some(center) = active_center {
                if let Some(tab_id) = center
                    .ref_id
                    .clone()
                    .filter(|id| state.browser.tab(id).is_some())
                {
                    state.browser.error = None;
                    state.browser.address_synced_url = url.clone();
                    return vec![Effect::BrowserNavigate { tab_id, url }];
                }
                return begin_browser_create(
                    state,
                    Some(url),
                    Some(center.id),
                    BROWSER_HOST_CENTER,
                );
            }
            let id = format!("center-{}", state.shell.next_center_tab);
            state.shell.next_center_tab = state.shell.next_center_tab.wrapping_add(1);
            state.shell.center_tabs.push(CenterTab {
                id: id.clone(),
                kind: CenterTabKind::Browser,
                ref_id: None,
            });
            state.shell.center_active_tab_id = Some(id.clone());
            let mut effects = persist_ui(state);
            effects.extend(begin_browser_create(
                state,
                Some(url),
                Some(id),
                BROWSER_HOST_CENTER,
            ));
            effects
        }
    }
}

/// Reduce browser actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::BrowserFetchState { silent } => request_state_effect(state, silent),
        Action::BrowserStateLoaded(snapshot) | Action::BrowserStateChanged(snapshot) => {
            state.browser.apply_state(snapshot);
            sync_browser_address(state);
            let mut effects = Vec::new();
            if state.browser.connected
                && state.base_url.is_some()
                && !state.browser.library_loaded
                && !state.browser.library_loading
            {
                effects.extend(request_library_effect(state));
            }
            if state.browser.connected && state.screen == crate::app::state::Screen::Shell {
                if state.shell.active_tool == ToolId::Browser {
                    effects.extend(maybe_resize_for_host(state, BROWSER_HOST_PANEL));
                }
                if state
                    .shell
                    .active_center_tab()
                    .is_some_and(|tab| tab.kind == CenterTabKind::Browser)
                {
                    effects.extend(maybe_resize_for_host(state, BROWSER_HOST_CENTER));
                }
            }
            effects
        }
        Action::BrowserStateFailed(message) => {
            state.browser.loading = false;
            state.browser.loaded = true;
            state.browser.connected = false;
            state.browser.error = Some(message);
            state.browser.frame = None;
            state.browser.frame_pending = None;
            state.browser.frame_error = None;
            state.browser.creating = false;
            state.browser.resize_pending.clear();
            Vec::new()
        }
        Action::BrowserNewTab => {
            if state.base_url.is_none() {
                return set_offline(state);
            }
            if state.browser.creating {
                return Vec::new();
            }
            if let Some(center_id) = active_center_browser_id(state)
                && state
                    .shell
                    .center_tabs
                    .iter()
                    .find(|tab| tab.id == center_id)
                    .is_some_and(|tab| tab.ref_id.is_none())
            {
                return begin_browser_create(state, None, Some(center_id), BROWSER_HOST_CENTER);
            }
            begin_browser_create(state, None, None, BROWSER_HOST_PANEL)
        }
        Action::BrowserTabCreated { tab, center_tab_id } => {
            state.browser.creating = false;
            state.browser.error = None;
            let tab_id = tab.id.clone();
            let history_tab = tab.clone();
            state.browser.upsert_tab(tab);
            state.browser.active_tab_id = Some(tab_id.clone());
            let mut effects = Vec::new();
            let mut persist = false;
            let mut orphan = false;
            if let Some(center_id) = center_tab_id.as_deref() {
                if let Some(center) =
                    state.shell.center_tabs.iter_mut().find(|center| {
                        center.id == center_id && center.kind == CenterTabKind::Browser
                    })
                {
                    if center.ref_id.is_none() {
                        center.ref_id = Some(tab_id.clone());
                        persist = true;
                    } else if center.ref_id.as_deref() != Some(tab_id.as_str()) {
                        orphan = true;
                    }
                } else {
                    orphan = true;
                }
            }
            if orphan {
                let _ = remove_browser_tab_local(state, &tab_id);
                effects.push(Effect::BrowserClose { tab_id });
                if persist {
                    effects.extend(persist_ui(state));
                }
                return effects;
            }
            sync_browser_address(state);
            if state.base_url.is_some() && is_history_candidate(&history_tab.url) {
                effects.push(Effect::BrowserHistoryRecord {
                    url: history_tab.url.clone(),
                    title: history_tab.title.clone(),
                });
            }
            effects.extend(maybe_resize_for_host(state, BROWSER_HOST_PANEL));
            if active_center_browser_id(state).is_some() {
                effects.extend(maybe_resize_for_host(state, BROWSER_HOST_CENTER));
            }
            if persist {
                effects.extend(persist_ui(state));
            }
            effects
        }
        Action::BrowserCreateFailed(message) => {
            state.browser.creating = false;
            if message.starts_with("unavailable") {
                state.browser.connected = false;
                state.browser.frame = None;
                state.browser.frame_pending = None;
                state.browser.resize_pending.clear();
            }
            state.browser.error = Some(message);
            Vec::new()
        }
        Action::BrowserActionFailed(message) => {
            state.browser.error = Some(message.clone());
            if message.starts_with("unavailable") {
                state.browser.connected = false;
                state.browser.frame = None;
                state.browser.frame_pending = None;
                state.browser.resize_pending.clear();
            }
            if message.starts_with("not_found") {
                return request_state_effect(state, true);
            }
            Vec::new()
        }
        Action::BrowserResizeFailed { tab_id, message } => {
            state.browser.resize_pending.remove(&tab_id);
            state.browser.error = Some(message.clone());
            if message.starts_with("unavailable") {
                state.browser.connected = false;
                state.browser.frame = None;
                state.browser.frame_pending = None;
            }
            Vec::new()
        }
        Action::BrowserNavigate { tab_id, url } => {
            let raw = url.trim();
            if raw.is_empty() {
                return Vec::new();
            }
            let url = resolve_address_query(raw, Some(&state.browser.current_engine()));
            if state.base_url.is_none() {
                return set_offline(state);
            }
            if let Some(target) = resolve_tab_for_action(state, tab_id.as_deref()) {
                if state.browser.connected {
                    state.browser.error = None;
                }
                state.browser.address_synced_url = url.clone();
                vec![Effect::BrowserNavigate {
                    tab_id: target,
                    url,
                }]
            } else {
                let (host, center_id) = match active_center_browser_id(state) {
                    Some(center_id) => (BROWSER_HOST_CENTER, Some(center_id)),
                    None => (BROWSER_HOST_PANEL, None),
                };
                begin_browser_create(state, Some(url), center_id, host)
            }
        }
        Action::BrowserBack { tab_id } => tab_action_effect(state, tab_id.as_deref(), |tab_id| {
            Effect::BrowserBack { tab_id }
        }),
        Action::BrowserForward { tab_id } => {
            tab_action_effect(state, tab_id.as_deref(), |tab_id| Effect::BrowserForward {
                tab_id,
            })
        }
        Action::BrowserReload { tab_id } => tab_action_effect(state, tab_id.as_deref(), |tab_id| {
            Effect::BrowserReload { tab_id }
        }),
        Action::BrowserStop { tab_id } => tab_action_effect(state, tab_id.as_deref(), |tab_id| {
            Effect::BrowserStop { tab_id }
        }),
        Action::BrowserFocus(tab_id) | Action::BrowserSelectTab(tab_id) => {
            if state.browser.tab(&tab_id).is_none() {
                return Vec::new();
            }
            let mut effects = Vec::new();
            if state
                .browser
                .page_focus_tab
                .as_deref()
                .is_some_and(|focused| focused != tab_id.as_str())
            {
                blur_page_focus(state, &mut effects);
            }
            state.browser.active_tab_id = Some(tab_id.clone());
            sync_browser_address(state);
            if state.base_url.is_some() && state.browser.connected {
                effects.push(Effect::BrowserFocus { tab_id });
                effects.extend(maybe_resize_for_host(state, BROWSER_HOST_PANEL));
                if active_center_browser_id(state).is_some() {
                    effects.extend(maybe_resize_for_host(state, BROWSER_HOST_CENTER));
                }
            }
            effects
        }
        Action::BrowserClose { tab_id } => {
            let (effects, center_changed) = close_browser_tab(state, &tab_id);
            if center_changed {
                let mut effects = effects;
                effects.extend(persist_ui(state));
                effects
            } else {
                effects
            }
        }
        Action::BrowserClosed { tab_id, .. } => {
            let center_changed = remove_browser_tab_local(state, &tab_id);
            if center_changed {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::BrowserTabUpdated(tab) => {
            let previous = state.browser.tab(&tab.id).cloned();
            let url_changed = previous.as_ref().is_none_or(|old| old.url != tab.url);
            let title_changed = previous.as_ref().is_none_or(|old| old.title != tab.title);
            let history_url = tab.url.clone();
            let history_title = tab.title.clone();
            let record_history = state.base_url.is_some()
                && is_history_candidate(&history_url)
                && (url_changed
                    || (title_changed && !is_placeholder_title(&history_title, &history_url)));
            state.browser.apply_tab_updated(tab);
            if state.browser.connected {
                state.browser.error = None;
            }
            sync_browser_address(state);
            let mut effects = Vec::new();
            if record_history {
                effects.push(Effect::BrowserHistoryRecord {
                    url: history_url,
                    title: history_title,
                });
            }
            if state.browser.connected && state.screen == crate::app::state::Screen::Shell {
                if state.shell.active_tool == ToolId::Browser {
                    effects.extend(maybe_resize_for_host(state, BROWSER_HOST_PANEL));
                }
                if active_center_browser_id(state).is_some() {
                    effects.extend(maybe_resize_for_host(state, BROWSER_HOST_CENTER));
                }
            }
            effects
        }
        Action::BrowserTabClosed { tab_id } => {
            let center_changed = remove_browser_tab_local(state, &tab_id);
            if center_changed {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::BrowserFrameUpdated(meta) => {
            if !state.browser.connected
                || meta.width == 0
                || meta.height == 0
                || state.browser.tab(&meta.tab_id).is_none()
            {
                return Vec::new();
            }
            if let Some(frame) = state.browser.frame.as_ref()
                && frame.tab_id == meta.tab_id
                && frame.frame_id >= meta.frame_id
            {
                return Vec::new();
            }
            if let Some(pending) = state.browser.frame_pending.as_ref()
                && pending.tab_id == meta.tab_id
                && pending.frame_id >= meta.frame_id
            {
                return Vec::new();
            }
            let generation = state.browser.next_frame_generation();
            state.browser.frame_pending = Some(BrowserFramePending {
                tab_id: meta.tab_id.clone(),
                frame_id: meta.frame_id,
                width: meta.width,
                height: meta.height,
                generation,
            });
            state.browser.frame_error = None;
            vec![Effect::BrowserFetchFrame {
                tab_id: meta.tab_id,
                frame_id: meta.frame_id,
                generation,
                width: meta.width,
                height: meta.height,
            }]
        }
        Action::BrowserFrameLoaded {
            tab_id,
            frame_id,
            generation,
            width,
            height,
            bytes,
        } => {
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
        }
        Action::BrowserFrameFailed {
            tab_id,
            frame_id,
            generation,
            message,
        } => {
            if let Some(pending) = state.browser.frame_pending.as_ref()
                && pending.tab_id == tab_id
                && pending.frame_id == frame_id
                && pending.generation == generation
            {
                state.browser.frame_pending = None;
                state.browser.frame_error = Some(message);
            }
            Vec::new()
        }
        Action::BrowserLayoutMeasured { host, rect, scale } => {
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
        }
        Action::BrowserFetchLibrary { .. } => request_library_effect(state),
        Action::BrowserLibraryLoaded {
            bookmarks,
            history,
            search_engines,
            generation,
        } => {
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
        }
        Action::BrowserLibraryFailed {
            message,
            generation,
        } => {
            if generation != state.browser.library_generation {
                return Vec::new();
            }
            state.browser.library_loading = false;
            state.browser.library_loaded = true;
            state.browser.library_error = Some(message);
            Vec::new()
        }
        Action::BrowserLibraryActionFailed(message) => {
            state.browser.library_error = Some(message);
            Vec::new()
        }
        Action::BrowserBookmarksUpdated(snapshot) => {
            state.browser.apply_bookmarks(snapshot);
            if let Some(url) = state.browser.bookmark_open_after.take() {
                return open_url_effects(state, &url, BrowserOpenMode::NewTab);
            }
            Vec::new()
        }
        Action::BrowserBookmarksAdd(request) => {
            library_mutation_effect(state, Effect::BrowserBookmarksAdd(request))
        }
        Action::BrowserBookmarkToggle { url, title } => {
            library_mutation_effect(state, Effect::BrowserBookmarkToggle { url, title })
        }
        Action::BrowserBookmarkRemoveUrl(url) => {
            library_mutation_effect(state, Effect::BrowserBookmarkRemoveUrl(url))
        }
        Action::BrowserBookmarkUpdate { id, url, title } => {
            library_mutation_effect(state, Effect::BrowserBookmarkUpdate { id, url, title })
        }
        Action::BrowserBookmarkRemove { id, url } => {
            library_mutation_effect(state, Effect::BrowserBookmarkRemove { id, url })
        }
        Action::BrowserBookmarksDeleteAll => {
            library_mutation_effect(state, Effect::BrowserBookmarksDeleteAll)
        }
        Action::BrowserFolderCreate {
            name,
            parent_id,
            parent_type,
        } => library_mutation_effect(
            state,
            Effect::BrowserFolderCreate {
                name,
                parent_id,
                parent_type,
            },
        ),
        Action::BrowserFolderRenameStart(id) => {
            let Some(name) = state.browser.folder(&id).map(|folder| folder.name.clone()) else {
                return Vec::new();
            };
            state.browser.folder_rename = Some(BrowserFolderRenameState {
                id,
                name: rune::TextEdit::new(name),
            });
            Vec::new()
        }
        Action::BrowserFolderRenameSubmit => {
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
        }
        Action::BrowserFolderRenameCancel => {
            state.browser.folder_rename = None;
            Vec::new()
        }
        Action::BrowserFolderDelete(id) => {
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
        }
        Action::BrowserNewFolderStart { parent_id } => {
            state.browser.folder_create = Some(BrowserFolderCreateState {
                parent_id,
                name: rune::TextEdit::new(""),
            });
            Vec::new()
        }
        Action::BrowserNewFolderSubmit => {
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
        }
        Action::BrowserNewFolderCancel => {
            state.browser.folder_create = None;
            Vec::new()
        }
        Action::BrowserHistoryUpdated(response) => {
            state.browser.apply_history(response);
            Vec::new()
        }
        Action::BrowserHistoryRecord { url, title } => {
            if state.base_url.is_none() || !is_history_candidate(&url) {
                return Vec::new();
            }
            vec![Effect::BrowserHistoryRecord { url, title }]
        }
        Action::BrowserHistoryDelete(id) => {
            library_mutation_effect(state, Effect::BrowserHistoryDelete(id))
        }
        Action::BrowserHistoryDeleteLevel { level, key } => {
            library_mutation_effect(state, Effect::BrowserHistoryDeleteLevel { level, key })
        }
        Action::BrowserHistoryClear => library_mutation_effect(state, Effect::BrowserHistoryClear),
        Action::BrowserSearchEnginesUpdated(snapshot) => {
            state.browser.apply_search_engines(snapshot);
            let had_form = state.browser.search_engine_form.take().is_some();
            state.browser.search_engine_error = None;
            if had_form {
                state.browser.search_engine_menu_open = false;
            }
            Vec::new()
        }
        Action::BrowserSelectSearchEngine(id) => {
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
        }
        Action::BrowserSearchEngineMenuToggle => {
            state.browser.search_engine_menu_open = !state.browser.search_engine_menu_open;
            if !state.browser.search_engine_menu_open {
                state.browser.search_engine_form = None;
                state.browser.search_engine_error = None;
            }
            Vec::new()
        }
        Action::BrowserSearchEngineMenuClose => {
            state.browser.search_engine_menu_open = false;
            state.browser.search_engine_form = None;
            state.browser.search_engine_error = None;
            Vec::new()
        }
        Action::BrowserSearchEngineAddStart => {
            state.browser.search_engine_menu_open = true;
            state.browser.search_engine_form = Some(BrowserSearchEngineFormState {
                editing_id: None,
                name: rune::TextEdit::new(""),
                url_template: rune::TextEdit::new(""),
                error: None,
            });
            state.browser.search_engine_error = None;
            Vec::new()
        }
        Action::BrowserSearchEngineEditStart(id) => {
            let Some(engine) = state
                .browser
                .search_engines
                .iter()
                .find(|engine| engine.id == id)
                .cloned()
            else {
                return Vec::new();
            };
            state.browser.search_engine_menu_open = true;
            state.browser.search_engine_form = Some(BrowserSearchEngineFormState {
                editing_id: Some(id),
                name: rune::TextEdit::new(engine.name),
                url_template: rune::TextEdit::new(engine.url_template),
                error: None,
            });
            state.browser.search_engine_error = None;
            Vec::new()
        }
        Action::BrowserSearchEngineFormCancel => {
            state.browser.search_engine_form = None;
            state.browser.search_engine_error = None;
            Vec::new()
        }
        Action::BrowserSearchEngineFormSave => {
            let Some(mut form) = state.browser.search_engine_form.take() else {
                return Vec::new();
            };
            let name = form.name.text.trim().to_string();
            let template = form.url_template.text.trim().to_string();
            if let Err(error) = validate_search_engine_template(&template) {
                form.error = Some(error);
                state.browser.search_engine_form = Some(form);
                return Vec::new();
            }
            state.browser.search_engine_error = None;
            library_mutation_effect(
                state,
                Effect::BrowserSearchEngineSave {
                    id: form.editing_id,
                    name,
                    url_template: template,
                },
            )
        }
        Action::BrowserSearchEngineDelete(id) => {
            if state
                .browser
                .search_engine_form
                .as_ref()
                .and_then(|form| form.editing_id.as_deref())
                == Some(id.as_str())
            {
                state.browser.search_engine_form = None;
            }
            library_mutation_effect(state, Effect::BrowserSearchEngineDelete(id))
        }
        Action::BrowserNavigatorToggle => {
            state.shell.browser_navigator_collapsed = !state.shell.browser_navigator_collapsed;
            persist_ui(state)
        }
        Action::BrowserNavigatorModeSelected(mode) => {
            state.shell.browser_navigator_mode = mode;
            persist_ui(state)
        }
        Action::BrowserNavScopeSelected(scope) => {
            state.browser.nav_scope = scope;
            Vec::new()
        }
        Action::BrowserNavFolderToggle(id) => {
            let current = state.browser.nav_expanded.get(&id).copied().unwrap_or(true);
            state.browser.nav_expanded.insert(id, !current);
            Vec::new()
        }
        Action::BrowserNavFolderSelect(id) => {
            state.shell.browser_selected_folder_id = id;
            persist_ui(state)
        }
        Action::BrowserNavExpandAll => {
            let ids: Vec<String> = state
                .browser
                .folders
                .iter()
                .map(|folder| folder.id.clone())
                .collect();
            for id in ids {
                state.browser.nav_expanded.insert(id, true);
            }
            Vec::new()
        }
        Action::BrowserNavCollapseAll => {
            let ids: Vec<String> = state
                .browser
                .folders
                .iter()
                .map(|folder| folder.id.clone())
                .collect();
            for id in ids {
                state.browser.nav_expanded.insert(id, false);
            }
            Vec::new()
        }
        Action::BrowserOpenUrl { url, mode } => open_url_effects(state, &url, mode),
        Action::BrowserCloseOthers { keep_tab_id } => {
            let keep = keep_tab_id
                .filter(|id| state.browser.tab(id).is_some())
                .or_else(|| focused_tab_id(state))
                .or_else(|| state.browser.active_tab_id.clone());
            let ids: Vec<String> = state
                .browser
                .tabs
                .iter()
                .filter(|tab| Some(tab.id.as_str()) != keep.as_deref())
                .map(|tab| tab.id.clone())
                .collect();
            let mut effects = Vec::new();
            let mut center_changed = false;
            for id in ids {
                let (mut close_effects, changed) = close_browser_tab(state, &id);
                effects.append(&mut close_effects);
                center_changed |= changed;
            }
            if center_changed {
                effects.extend(persist_ui(state));
            }
            effects
        }
        Action::BrowserCloseAll => {
            let ids: Vec<String> = state
                .browser
                .tabs
                .iter()
                .map(|tab| tab.id.clone())
                .collect();
            let mut effects = Vec::new();
            let mut center_changed = false;
            for id in ids {
                let (mut close_effects, changed) = close_browser_tab(state, &id);
                effects.append(&mut close_effects);
                center_changed |= changed;
            }
            if center_changed {
                effects.extend(persist_ui(state));
            }
            effects
        }
        Action::BrowserBookmarkDialogOpen => {
            let Some(tab_id) = focused_tab_id(state) else {
                return Vec::new();
            };
            let Some(tab) = state.browser.tab(&tab_id).cloned() else {
                return Vec::new();
            };
            if is_new_tab_url(&tab.url) {
                return Vec::new();
            }
            let title = display_title(&tab.title, &tab.url);
            let selected = state
                .shell
                .browser_selected_folder_id
                .clone()
                .filter(|id| state.browser.folder(id).is_some());
            state.browser.bookmark_dialog = Some(BrowserBookmarkDialogState {
                url: tab.url,
                title: title.clone(),
                title_input: rune::TextEdit::new(title),
                selected_folder_id: selected,
                creating_folder: false,
                new_folder_name: rune::TextEdit::new(""),
            });
            state.browser.search_engine_menu_open = false;
            Vec::new()
        }
        Action::BrowserBookmarkDialogClose => {
            state.browser.bookmark_dialog = None;
            Vec::new()
        }
        Action::BrowserBookmarkDialogSelectFolder(id) => {
            let valid = id.clone().filter(|id| state.browser.folder(id).is_some());
            if let Some(dialog) = state.browser.bookmark_dialog.as_mut() {
                dialog.selected_folder_id = valid.clone();
                dialog.creating_folder = false;
            }
            state.shell.browser_selected_folder_id = valid;
            Vec::new()
        }
        Action::BrowserBookmarkDialogNewFolderToggle => {
            if let Some(dialog) = state.browser.bookmark_dialog.as_mut() {
                dialog.creating_folder = !dialog.creating_folder;
                if dialog.creating_folder {
                    dialog.new_folder_name = rune::TextEdit::new("");
                    dialog.selected_folder_id = None;
                }
            }
            Vec::new()
        }
        Action::BrowserBookmarkDialogSubmit { open_after } => {
            let Some(dialog) = state.browser.bookmark_dialog.take() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                state.browser.bookmark_dialog = Some(dialog);
                state.browser.library_error =
                    Some(i18n::t(state.language, "browser.offline").to_string());
                return Vec::new();
            }
            let title = dialog.title_input.text.trim().to_string();
            let title = if title.is_empty() {
                dialog.title.clone()
            } else {
                title
            };
            let new_folder = if dialog.creating_folder {
                let name = dialog.new_folder_name.text.trim().to_string();
                if name.is_empty() {
                    state.browser.bookmark_dialog = Some(dialog);
                    state.browser.library_error =
                        Some(i18n::t(state.language, "browser.folderNameRequired").to_string());
                    return Vec::new();
                }
                Some(name)
            } else {
                None
            };
            let folder_id = if new_folder.is_none() {
                dialog.selected_folder_id.clone()
            } else {
                None
            };
            let source_tab_id = focused_tab_id(state).filter(|id| {
                state
                    .browser
                    .tab(id)
                    .is_some_and(|tab| tab.url == dialog.url)
            });
            state.browser.bookmark_open_after = if open_after {
                Some(dialog.url.clone())
            } else {
                None
            };
            library_mutation_effect(
                state,
                Effect::BrowserBookmarksAdd(BrowserAddBookmarkRequest {
                    url: dialog.url,
                    title,
                    folder_id,
                    workspace_id: None,
                    new_folder_name: new_folder,
                    source_tab_id,
                    icon_uri: None,
                }),
            )
        }
        Action::BrowserDeleteAllBookmarksRequest => {
            state.browser.delete_all_confirm = true;
            Vec::new()
        }
        Action::BrowserDeleteAllBookmarksCancel => {
            state.browser.delete_all_confirm = false;
            Vec::new()
        }
        Action::BrowserDeleteAllBookmarksConfirm => {
            state.browser.delete_all_confirm = false;
            library_mutation_effect(state, Effect::BrowserBookmarksDeleteAll)
        }
        Action::BrowserPointerInput(input) => {
            if state.browser.tab(&input.tab_id).is_none() {
                return Vec::new();
            }
            if input.action != BrowserPointerAction::Leave {
                state
                    .browser
                    .pointer_positions
                    .insert(input.tab_id.clone(), (input.x, input.y));
            }
            state
                .browser
                .trace(BrowserTestTrace::Pointer(input.clone()));
            if !page_input_allowed(state, &input.tab_id) {
                return Vec::new();
            }
            vec![Effect::BrowserPointerInput(input)]
        }
        Action::BrowserPointerLeave { tab_id } => {
            if state.browser.tab(&tab_id).is_none() {
                return Vec::new();
            }
            let (x, y) = state
                .browser
                .pointer_positions
                .get(&tab_id)
                .copied()
                .unwrap_or((0.0, 0.0));
            let input = BrowserPointerInput {
                tab_id,
                action: BrowserPointerAction::Leave,
                x,
                y,
                button: BrowserPointerButton::Left,
                modifiers: BrowserModifiers::default(),
                click_count: 1,
            };
            state
                .browser
                .trace(BrowserTestTrace::Pointer(input.clone()));
            if !page_input_allowed(state, &input.tab_id) {
                return Vec::new();
            }
            vec![Effect::BrowserPointerInput(input)]
        }
        Action::BrowserWheelInput(input) => {
            if state.browser.tab(&input.tab_id).is_none() {
                return Vec::new();
            }
            state.browser.trace(BrowserTestTrace::Wheel(input.clone()));
            if !page_input_allowed(state, &input.tab_id) {
                return Vec::new();
            }
            vec![Effect::BrowserWheelInput(input)]
        }
        Action::BrowserKeyInput(input) => {
            if state.browser.tab(&input.tab_id).is_none() {
                return Vec::new();
            }
            state.browser.trace(BrowserTestTrace::Key(input.clone()));
            if !page_input_allowed(state, &input.tab_id) {
                return Vec::new();
            }
            vec![Effect::BrowserKeyInput(input)]
        }
        Action::BrowserImeInput(input) => {
            if state.browser.tab(&input.tab_id).is_none() {
                return Vec::new();
            }
            match input.action {
                BrowserImeAction::Start | BrowserImeAction::Update => {
                    if input.text.is_empty() {
                        state.browser.clear_ime();
                    } else {
                        state.browser.ime_preedit = Some(input.text.clone());
                        state.browser.ime_tab_id = Some(input.tab_id.clone());
                    }
                }
                BrowserImeAction::Commit | BrowserImeAction::Cancel => {
                    if state.browser.ime_tab_id.as_deref() == Some(input.tab_id.as_str()) {
                        state.browser.clear_ime();
                    }
                }
            }
            state.browser.trace(BrowserTestTrace::Ime(input.clone()));
            if !page_input_allowed(state, &input.tab_id) {
                return Vec::new();
            }
            vec![Effect::BrowserImeInput(input)]
        }
        Action::BrowserPageFocus { tab_id, focused } => {
            if focused {
                if state.browser.tab(&tab_id).is_none() {
                    return Vec::new();
                }
                if state.browser.page_focus_tab.as_deref() == Some(tab_id.as_str()) {
                    return Vec::new();
                }
                let mut effects = Vec::new();
                if state.browser.page_focus_tab.is_some() {
                    blur_page_focus(state, &mut effects);
                }
                state.browser.page_focus_tab = Some(tab_id.clone());
                push_focus_effect(state, &tab_id, true, &mut effects);
                effects
            } else {
                if state.browser.page_focus_tab.as_deref() != Some(tab_id.as_str()) {
                    return Vec::new();
                }
                let mut effects = Vec::new();
                state.browser.page_focus_tab = None;
                cancel_browser_ime(state, &tab_id, &mut effects);
                state.browser.clear_page_focus(&tab_id);
                push_focus_effect(state, &tab_id, false, &mut effects);
                effects
            }
        }
        Action::BrowserShortcutDialogOpenAdd => {
            state.browser.shortcut_dialog.open_add();
            Vec::new()
        }
        Action::BrowserShortcutDialogOpenEdit(id) => {
            if let Some(shortcut) = state.browser.shortcut(&id).cloned() {
                state.browser.shortcut_dialog.open_edit(&shortcut);
            }
            Vec::new()
        }
        Action::BrowserShortcutDialogClose => {
            state.browser.shortcut_dialog.close();
            Vec::new()
        }
        Action::BrowserShortcutDialogSubmit => {
            let name = state.browser.shortcut_dialog.name.text.clone();
            let url = state.browser.shortcut_dialog.url.text.clone();
            let editing = state.browser.shortcut_dialog.editing_id.clone();
            let result = match editing {
                Some(id) => landing::update_shortcut(&mut state.browser.landing, &id, &name, &url),
                None => landing::add_shortcut(&mut state.browser.landing, &name, &url).map(|_| ()),
            };
            match result {
                Ok(()) => {
                    state.browser.shortcut_dialog.close();
                    persist_ui(state)
                }
                Err(key) => {
                    state.browser.shortcut_dialog.error =
                        Some(i18n::t(state.language, key).to_string());
                    Vec::new()
                }
            }
        }
        Action::BrowserShortcutDelete(id) => {
            if landing::delete_shortcut(&mut state.browser.landing, &id) {
                if state
                    .browser
                    .shortcut_dialog
                    .editing_id
                    .as_deref()
                    .is_some_and(|editing| editing == id)
                {
                    state.browser.shortcut_dialog.close();
                }
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::BrowserShortcutMove { id, offset } => {
            if landing::move_shortcut(&mut state.browser.landing, &id, offset) {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::BrowserOpenShortcut { id, center, tab_id } => {
            let Some(shortcut) = state.browser.shortcut(&id).cloned() else {
                return Vec::new();
            };
            browser_open_url(state, &shortcut.url, center, tab_id)
        }
        Action::BrowserOpenLandingUrl {
            url,
            center,
            tab_id,
        } => browser_open_url(state, &url, center, tab_id),
        Action::BrowserOpenLocalPort {
            port,
            center,
            tab_id,
        } => {
            let url = state
                .browser
                .local_port_by_port(port)
                .map(landing::local_port_url)
                .unwrap_or_else(|| format!("http://localhost:{port}"));
            browser_open_url(state, &url, center, tab_id)
        }
        Action::BrowserOpenInCenter { url } => {
            if url.trim().is_empty() {
                Vec::new()
            } else {
                center_open_browser_url(state, Some(url.trim().to_string()))
            }
        }
        Action::BrowserPortScan => begin_port_scan(state),
        Action::BrowserPortScanLoaded {
            generation,
            response,
        } => {
            if state.browser.port_scan_pending != Some(generation) {
                return Vec::new();
            }
            state.browser.port_scan_pending = None;
            state.browser.port_scanning = false;
            state.browser.port_scan_loaded = true;
            state.browser.port_scan_error = None;
            let changed = state.browser.apply_port_scan_response(&response);
            if changed {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::BrowserPortScanFailed {
            generation,
            message,
        } => {
            if state.browser.port_scan_pending != Some(generation) {
                return Vec::new();
            }
            state.browser.port_scan_pending = None;
            state.browser.port_scanning = false;
            state.browser.port_scan_loaded = true;
            state.browser.port_scan_error = Some(message);
            Vec::new()
        }
        Action::BrowserManualPortDialogOpen => {
            state.browser.manual_port_dialog.open();
            Vec::new()
        }
        Action::BrowserManualPortDialogClose => {
            state.browser.manual_port_dialog.close();
            Vec::new()
        }
        Action::BrowserManualPortDialogSubmit => {
            let raw_port = state.browser.manual_port_dialog.port.text.clone();
            let label = state.browser.manual_port_dialog.label.text.clone();
            match landing::add_manual_port(&mut state.browser.landing, &raw_port, &label) {
                Ok(_) => {
                    state.browser.manual_port_dialog.close();
                    let mut effects = persist_ui(state);
                    if !state.browser.port_scanning {
                        effects.extend(begin_port_scan(state));
                    }
                    effects
                }
                Err(key) => {
                    state.browser.manual_port_dialog.error =
                        Some(i18n::t(state.language, key).to_string());
                    Vec::new()
                }
            }
        }
        Action::BrowserPortRemove(id) => {
            let port = state.browser.local_port_by_id(&id).map(|entry| entry.port);
            if landing::remove_local_port(&mut state.browser.landing, &id) {
                if let Some(port) = port {
                    state.browser.port_details.remove(&port);
                    state.browser.port_details_errors.remove(&port);
                    if state.browser.port_details_open == Some(port) {
                        state.browser.port_details_open = None;
                    }
                }
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::BrowserPortRenameOpen(id) => {
            if let Some(entry) = state.browser.local_port_by_id(&id).cloned() {
                state.browser.port_rename = Some(PortRenameState {
                    id: entry.id,
                    port: entry.port,
                    label: rune::TextEdit::new(entry.label.unwrap_or_default()),
                });
            }
            Vec::new()
        }
        Action::BrowserPortRenameClose => {
            state.browser.port_rename = None;
            Vec::new()
        }
        Action::BrowserPortRenameSubmit => {
            let Some(rename) = state.browser.port_rename.take() else {
                return Vec::new();
            };
            if landing::rename_local_port(
                &mut state.browser.landing,
                &rename.id,
                &rename.label.text,
            ) {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::BrowserPortDetailsOpen(port) => {
            state.browser.port_details_open = Some(port);
            begin_port_details_request(state, port, false)
        }
        Action::BrowserPortDetailsClose => {
            state.browser.port_details_open = None;
            state.browser.port_details_pending = None;
            Vec::new()
        }
        Action::BrowserPortDetailsLoaded {
            port,
            generation,
            details,
        } => {
            let Some(pending) = state.browser.port_details_pending.clone() else {
                return Vec::new();
            };
            if pending.port != port || pending.generation != generation {
                return Vec::new();
            }
            state.browser.port_details_pending = None;
            state.browser.port_details.insert(port, details);
            state.browser.port_details_errors.remove(&port);
            if pending.copy_pid {
                return copy_pid_effect(state, port);
            }
            Vec::new()
        }
        Action::BrowserPortDetailsFailed {
            port,
            generation,
            message,
        } => {
            let Some(pending) = state.browser.port_details_pending.clone() else {
                return Vec::new();
            };
            if pending.port != port || pending.generation != generation {
                return Vec::new();
            }
            state.browser.port_details_pending = None;
            state
                .browser
                .port_details_errors
                .insert(port, message.clone());
            if pending.copy_pid {
                state.browser.copy_notice = Some(message.clone());
                toast(state, ToastKind::Warning, message);
            }
            Vec::new()
        }
        Action::BrowserCopyPortPid(port) => copy_pid_effect(state, port),
        Action::BrowserCopyFailed(message) => {
            state.browser.copy_notice = Some(message.clone());
            toast(state, ToastKind::Warning, message);
            Vec::new()
        }
        Action::BrowserPortConfigOpen => {
            state
                .browser
                .port_config_dialog
                .open(&state.browser.landing.configured_ports);
            Vec::new()
        }
        Action::BrowserPortConfigClose => {
            state.browser.port_config_dialog.close();
            Vec::new()
        }
        Action::BrowserPortConfigAdd => {
            state.browser.port_config_dialog.add_input();
            Vec::new()
        }
        Action::BrowserPortConfigRemove(port) => {
            state.browser.port_config_dialog.remove(port);
            Vec::new()
        }
        Action::BrowserPortConfigReset => {
            state
                .browser
                .port_config_dialog
                .reset(&adlo_protocol::default_browser_configured_ports());
            Vec::new()
        }
        Action::BrowserPortConfigApply => {
            let draft = state.browser.port_config_dialog.draft.clone();
            state.browser.landing.configured_ports = draft;
            state.browser.port_config_dialog.close();
            persist_ui(state)
        }
        Action::BrowserBackgroundDialogOpen => {
            state.browser.background_dialog_open = true;
            Vec::new()
        }
        Action::BrowserBackgroundDialogClose => {
            state.browser.background_dialog_open = false;
            Vec::new()
        }
        Action::BrowserBackgroundPicked { path } => {
            let Some(path) = landing::pick_background(&mut state.browser.landing, &path) else {
                state.browser.background_error =
                    Some(i18n::t(state.language, "browser.bgPickFailed").to_string());
                return Vec::new();
            };
            state.browser.background_pixels = None;
            state.browser.background_loaded_path = None;
            state.browser.background_error = None;
            state.browser.background_loading = false;
            let _ = path;
            let mut effects = persist_ui(state);
            effects.extend(request_background_load_if_needed(state, true));
            effects
        }
        Action::BrowserBackgroundLoaded {
            path,
            generation,
            bytes,
        } => {
            if generation != state.browser.background_generation
                || state.browser.landing.background.mode
                    != adlo_protocol::BrowserBackgroundMode::Image
                || state.browser.landing.background.asset_path.as_deref() != Some(path.as_str())
            {
                return Vec::new();
            }
            state.browser.background_loading = false;
            match decode_pixels(&bytes) {
                Some(pixels) => {
                    state.browser.background_pixels = Some(pixels);
                    state.browser.background_loaded_path = Some(path);
                    state.browser.background_error = None;
                }
                None => {
                    state.browser.background_pixels = None;
                    state.browser.background_loaded_path = None;
                    state.browser.background_error =
                        Some(i18n::t(state.language, "browser.bgDecodeFailed").to_string());
                }
            }
            Vec::new()
        }
        Action::BrowserBackgroundFailed {
            path,
            generation,
            message,
        } => {
            if generation != state.browser.background_generation
                || state.browser.landing.background.asset_path.as_deref() != Some(path.as_str())
            {
                return Vec::new();
            }
            state.browser.background_loading = false;
            state.browser.background_pixels = None;
            state.browser.background_loaded_path = None;
            state.browser.background_error = Some(message);
            Vec::new()
        }
        Action::BrowserBackgroundSetFit(fit) => {
            landing::set_background_fit(&mut state.browser.landing, fit);
            persist_ui(state)
        }
        Action::BrowserBackgroundScale { delta } => {
            landing::adjust_background_scale(&mut state.browser.landing, delta);
            persist_ui(state)
        }
        Action::BrowserBackgroundOffset { dx, dy } => {
            landing::adjust_background_offset(&mut state.browser.landing, dx, dy);
            persist_ui(state)
        }
        Action::BrowserBackgroundResetAdjust => {
            landing::reset_background_adjust(&mut state.browser.landing);
            persist_ui(state)
        }
        Action::BrowserBackgroundClear => {
            landing::clear_background(&mut state.browser.landing);
            state.browser.clear_background_runtime();
            persist_ui(state)
        }
        Action::BrowserDownloadsToggle => {
            let open = !state.browser.downloads.open;
            state.browser.downloads.open = open;
            if !open {
                state.browser.downloads.pause_confirm = None;
                return Vec::new();
            }
            state.browser.downloads.action_error = None;
            state.browser.downloads.notice = None;
            let mut effects = begin_downloads_fetch(state);
            effects.extend(begin_download_settings_fetch(state));
            effects
        }
        Action::BrowserDownloadsClose => {
            state.browser.downloads.open = false;
            state.browser.downloads.pause_confirm = None;
            Vec::new()
        }
        Action::BrowserDownloadsFetch { .. } => begin_downloads_fetch(state),
        Action::BrowserDownloadsLoaded {
            generation,
            downloads,
        } => {
            if state.browser.downloads.pending_list != Some(generation) {
                return Vec::new();
            }
            state.browser.downloads.apply_snapshot(downloads);
            Vec::new()
        }
        Action::BrowserDownloadsFailed {
            generation,
            message,
        } => {
            if state.browser.downloads.pending_list != Some(generation) {
                return Vec::new();
            }
            state.browser.downloads.pending_list = None;
            state.browser.downloads.loading = false;
            state.browser.downloads.loaded = true;
            state.browser.downloads.error = Some(message);
            Vec::new()
        }
        Action::BrowserDownloadsSnapshot { downloads } => {
            state.browser.downloads.apply_snapshot(downloads);
            Vec::new()
        }
        Action::BrowserDownloadSettingsFetch { .. } => begin_download_settings_fetch(state),
        Action::BrowserDownloadSettingsLoaded {
            generation,
            settings,
        } => {
            if state.browser.downloads.pending_settings != Some(generation) {
                return Vec::new();
            }
            state.browser.downloads.apply_settings(settings);
            Vec::new()
        }
        Action::BrowserDownloadSettingsFailed {
            generation,
            message,
        } => {
            if state.browser.downloads.pending_settings != Some(generation) {
                return Vec::new();
            }
            state.browser.downloads.pending_settings = None;
            state.browser.downloads.settings_loading = false;
            state.browser.downloads.settings_loaded = true;
            state.browser.downloads.settings_error = Some(message);
            Vec::new()
        }
        Action::BrowserDownloadSettingsDialogOpen => {
            state.browser.downloads.settings_dialog_open = true;
            state.browser.downloads.settings_error = None;
            if state.base_url.is_none() {
                state.browser.downloads.settings_error =
                    Some(i18n::t(state.language, "browser.offline").to_string());
                return Vec::new();
            }
            if !state.browser.downloads.settings_loading {
                begin_download_settings_fetch(state)
            } else {
                Vec::new()
            }
        }
        Action::BrowserDownloadSettingsDialogClose => {
            state.browser.downloads.settings_dialog_open = false;
            Vec::new()
        }
        Action::BrowserDownloadSettingsModeSelected(mode) => {
            if state.browser.downloads.settings_loading {
                return Vec::new();
            }
            begin_download_settings_update(
                state,
                BrowserDownloadSettingsRequest {
                    mode: Some(mode),
                    ..BrowserDownloadSettingsRequest::default()
                },
            )
        }
        Action::BrowserDownloadSettingsDefaultDirPicked { path } => {
            let path = path.trim().to_string();
            if path.is_empty()
                || path == state.browser.downloads.settings.default_dir.trim()
                || state.browser.downloads.settings_loading
            {
                return Vec::new();
            }
            begin_download_settings_update(
                state,
                BrowserDownloadSettingsRequest {
                    default_dir: Some(path),
                    ..BrowserDownloadSettingsRequest::default()
                },
            )
        }
        Action::BrowserDownloadSettingsMigrateToggle => {
            if state.browser.downloads.settings_loading {
                return Vec::new();
            }
            let next = !state.browser.downloads.settings.migrate_tracked_on_change;
            begin_download_settings_update(
                state,
                BrowserDownloadSettingsRequest {
                    migrate_tracked_on_change: Some(next),
                    ..BrowserDownloadSettingsRequest::default()
                },
            )
        }
        Action::BrowserDownloadSettingsUpdated {
            generation,
            settings,
            downloads,
        } => {
            if state.browser.downloads.pending_settings != Some(generation) {
                return Vec::new();
            }
            state.browser.downloads.apply_settings(settings);
            state.browser.downloads.apply_snapshot(downloads);
            Vec::new()
        }
        Action::BrowserDownloadSettingsUpdateFailed {
            generation,
            message,
        } => {
            if state.browser.downloads.pending_settings != Some(generation) {
                return Vec::new();
            }
            state.browser.downloads.pending_settings = None;
            state.browser.downloads.settings_loading = false;
            state.browser.downloads.settings_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::BrowserDownloadUpdated { record, at } => {
            state.browser.downloads.upsert_record(record, at);
            Vec::new()
        }
        Action::BrowserDownloadOpen(id) => {
            let Some(record) = state.browser.downloads.record(&id).cloned() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return download_offline_failure(state, None);
            }
            if record.state != BrowserDownloadState::Completed || record.path.trim().is_empty() {
                return Vec::new();
            }
            vec![Effect::BrowserDownloadOpen { id }]
        }
        Action::BrowserDownloadShow(id) => {
            let Some(record) = state.browser.downloads.record(&id).cloned() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return download_offline_failure(state, None);
            }
            if record.state != BrowserDownloadState::Completed || record.path.trim().is_empty() {
                return Vec::new();
            }
            vec![Effect::BrowserDownloadShow { id }]
        }
        Action::BrowserDownloadCopyLink(id) => {
            let Some(record) = state.browser.downloads.record(&id).cloned() else {
                return Vec::new();
            };
            if record.url.trim().is_empty() {
                return Vec::new();
            }
            state.browser.downloads.notice =
                Some(i18n::t(state.language, "browser.downloadCopyDone").to_string());
            vec![Effect::BrowserCopyText { text: record.url }]
        }
        Action::BrowserDownloadRemove(id) => {
            if state.browser.downloads.record(&id).is_none() {
                return Vec::new();
            }
            if state.base_url.is_none() {
                return download_offline_failure(state, Some(id));
            }
            vec![Effect::BrowserDownloadRemove { id }]
        }
        Action::BrowserDownloadDeleteFile(id) => {
            let Some(record) = state.browser.downloads.record(&id).cloned() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return download_offline_failure(state, Some(id));
            }
            if matches!(
                record.state,
                BrowserDownloadState::InProgress | BrowserDownloadState::Paused
            ) {
                return Vec::new();
            }
            vec![Effect::BrowserDownloadDeleteFile { id }]
        }
        Action::BrowserDownloadPause(id) => {
            let Some(record) = state.browser.downloads.record(&id).cloned() else {
                return Vec::new();
            };
            if record.state != BrowserDownloadState::InProgress {
                return Vec::new();
            }
            if !record.can_resume {
                state.browser.downloads.pause_confirm = Some(id);
                return Vec::new();
            }
            if state.base_url.is_none() {
                return download_offline_failure(state, Some(id));
            }
            vec![Effect::BrowserDownloadPause { id }]
        }
        Action::BrowserDownloadPauseConfirm => {
            let Some(id) = state.browser.downloads.pause_confirm.take() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return download_offline_failure(state, Some(id));
            }
            vec![Effect::BrowserDownloadPause { id }]
        }
        Action::BrowserDownloadPauseCancel => {
            state.browser.downloads.pause_confirm = None;
            Vec::new()
        }
        Action::BrowserDownloadResume(id) => {
            let Some(record) = state.browser.downloads.record(&id).cloned() else {
                return Vec::new();
            };
            if record.state != BrowserDownloadState::Paused {
                return Vec::new();
            }
            if state.base_url.is_none() {
                return download_offline_failure(state, Some(id));
            }
            vec![Effect::BrowserDownloadResume { id }]
        }
        Action::BrowserDownloadCancel(id) => {
            let Some(record) = state.browser.downloads.record(&id).cloned() else {
                return Vec::new();
            };
            if !matches!(
                record.state,
                BrowserDownloadState::InProgress | BrowserDownloadState::Paused
            ) {
                return Vec::new();
            }
            if state.base_url.is_none() {
                return download_offline_failure(state, Some(id));
            }
            vec![Effect::BrowserDownloadCancel { id }]
        }
        Action::BrowserDownloadRedownload(id) => {
            let Some(record) = state.browser.downloads.record(&id).cloned() else {
                return Vec::new();
            };
            if record.state == BrowserDownloadState::InProgress {
                return Vec::new();
            }
            let url = record.url.trim();
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                let message = format!(
                    "{}: non-http(s) URL",
                    i18n::t(state.language, "browser.downloadActionFailed")
                );
                return download_action_failed(state, Some(id), message);
            }
            if state.base_url.is_none() {
                return download_offline_failure(state, Some(id));
            }
            state.browser.downloads.redownloading.insert(id.clone());
            vec![Effect::BrowserDownloadRedownload {
                id,
                tab_id: focused_tab_id(state),
            }]
        }
        Action::BrowserDownloadsClear => {
            if state.base_url.is_none() {
                return download_offline_failure(state, None);
            }
            vec![Effect::BrowserDownloadClearHistory]
        }
        Action::BrowserDownloadsOpenFolder => {
            if state.base_url.is_none() {
                return download_offline_failure(state, None);
            }
            vec![Effect::BrowserDownloadOpenFolder]
        }
        Action::BrowserDownloadActionDone { action } => {
            state.browser.downloads.action_error = None;
            let key = match action.as_str() {
                "open" => Some("browser.downloadOpenedFile"),
                "show" => Some("browser.downloadShownInFolder"),
                "open-folder" => Some("browser.downloadFolderOpened"),
                "remove" => Some("browser.downloadRemoved"),
                "delete-file" => Some("browser.downloadFileDeleted"),
                "clear" => Some("browser.downloadsCleared"),
                _ => None,
            };
            if let Some(key) = key {
                state.browser.downloads.notice = Some(i18n::t(state.language, key).to_string());
            }
            Vec::new()
        }
        Action::BrowserDownloadActionFailed { id, message } => {
            download_action_failed(state, id, message)
        }
        _ => unreachable!("browser received an action outside its domain"),
    }
}
