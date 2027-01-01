use super::*;

pub(crate) fn page_input_allowed(state: &AppState, tab_id: &str) -> bool {
    state.base_url.is_some() && state.browser.connected && state.browser.tab(tab_id).is_some()
}

pub(crate) fn push_focus_effect(
    state: &mut AppState,
    tab_id: &str,
    focused: bool,
    effects: &mut Vec<Effect>,
) {
    let input = BrowserFocusInput {
        tab_id: tab_id.to_string(),
        focused,
    };
    state.browser.trace(BrowserTestTrace::Focus(input.clone()));
    if page_input_allowed(state, tab_id) {
        effects.push(Effect::BrowserFocusInput(input));
    }
}

pub(crate) fn cancel_browser_ime(state: &mut AppState, tab_id: &str, effects: &mut Vec<Effect>) {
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
pub(crate) fn blur_page_focus(state: &mut AppState, effects: &mut Vec<Effect>) {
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

pub(crate) fn set_offline(state: &mut AppState) -> Vec<Effect> {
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

pub(crate) fn request_state_effect(state: &mut AppState, _silent: bool) -> Vec<Effect> {
    if state.base_url.is_none() {
        return set_offline(state);
    }
    if state.browser.loading {
        return Vec::new();
    }
    state.browser.loading = true;
    vec![Effect::BrowserFetchState]
}

pub(crate) fn begin_browser_create(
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

pub(crate) fn focused_tab_id(state: &AppState) -> Option<String> {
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

pub(crate) fn host_tab_id(state: &AppState, host: &str) -> Option<String> {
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

pub(crate) fn resolve_tab_for_action(state: &AppState, requested: Option<&str>) -> Option<String> {
    requested
        .filter(|id| state.browser.tab(id).is_some())
        .map(str::to_string)
        .or_else(|| focused_tab_id(state))
        .filter(|id| state.browser.tab(id).is_some())
}

/// Request background image decoding when the persisted config points at an
/// image file not yet loaded for the current generation.
pub(crate) fn request_background_load_if_needed(state: &mut AppState, force: bool) -> Vec<Effect> {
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

pub(crate) fn begin_port_scan(state: &mut AppState) -> Vec<Effect> {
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

pub(crate) fn maybe_request_port_scan(state: &mut AppState) -> Vec<Effect> {
    if state.browser.port_scan_loaded || state.browser.port_scanning {
        return Vec::new();
    }
    begin_port_scan(state)
}

pub(crate) fn begin_port_details_request(
    state: &mut AppState,
    port: u16,
    copy_pid: bool,
) -> Vec<Effect> {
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

pub(crate) fn copy_pid_effect(state: &mut AppState, port: u16) -> Vec<Effect> {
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

pub(crate) fn browser_open_url(
    state: &mut AppState,
    url: &str,
    center: bool,
    tab_id: Option<String>,
) -> Vec<Effect> {
    browser_open_url_with_auth(state, url, center, tab_id, true)
}

pub(crate) fn browser_open_url_with_auth(
    state: &mut AppState,
    url: &str,
    center: bool,
    tab_id: Option<String>,
    resolve_local_auth: bool,
) -> Vec<Effect> {
    let url = url.trim().to_string();
    if url.is_empty() {
        return Vec::new();
    }
    if resolve_local_auth
        && state.base_url.is_some()
        && landing::classify_local_auth_url(&url) == Some(landing::LocalAuthOpener::Dsh)
    {
        return vec![Effect::DshResolveAuthUrl {
            url,
            mode: if center {
                BrowserOpenMode::Center
            } else {
                BrowserOpenMode::Current
            },
            tab_id,
        }];
    }
    if center {
        return center_open_browser_url(state, Some(url));
    }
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

/// Keep the shared address draft in sync with the focused browser tab without
/// overwriting an unsaved user edit when unrelated metadata arrives.
pub(crate) fn sync_browser_address(state: &mut AppState) {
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

pub(crate) fn same_viewport(
    left: &crate::features::browser::BrowserViewport,
    right: &crate::features::browser::BrowserViewport,
) -> bool {
    (left.width_pt - right.width_pt).abs() < BROWSER_RESIZE_EPSILON
        && (left.height_pt - right.height_pt).abs() < BROWSER_RESIZE_EPSILON
        && (left.scale - right.scale).abs() < 0.001
}

pub(crate) fn maybe_resize_for_host(state: &mut AppState, host: &str) -> Vec<Effect> {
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

pub(crate) fn remove_browser_tab_local(state: &mut AppState, tab_id: &str) -> bool {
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
pub(crate) fn close_browser_tab(state: &mut AppState, tab_id: &str) -> (Vec<Effect>, bool) {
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
pub(crate) fn center_open_browser(state: &mut AppState) -> Vec<Effect> {
    center_open_browser_url(state, None)
}

/// Open a center browser tab and optionally navigate it to `url` (used by
/// landing shortcut/port "show in center" actions).
pub(crate) fn center_open_browser_url(state: &mut AppState, url: Option<String>) -> Vec<Effect> {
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
pub(crate) fn on_panel_browser_visible(state: &mut AppState) -> Vec<Effect> {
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
pub(crate) fn on_center_browser_visible(state: &mut AppState) -> Vec<Effect> {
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
