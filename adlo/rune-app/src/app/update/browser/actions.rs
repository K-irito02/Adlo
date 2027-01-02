use super::*;

pub(crate) fn tab_action_effect(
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

pub(crate) fn active_center_browser_id(state: &AppState) -> Option<String> {
    state
        .shell
        .active_center_tab()
        .filter(|tab| tab.kind == CenterTabKind::Browser)
        .map(|tab| tab.id.clone())
}

pub(crate) fn begin_downloads_fetch(state: &mut AppState) -> Vec<Effect> {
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

pub(crate) fn begin_download_settings_fetch(state: &mut AppState) -> Vec<Effect> {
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

pub(crate) fn begin_download_settings_update(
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

pub(crate) fn download_action_failed(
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

pub(crate) fn download_offline_failure(state: &mut AppState, id: Option<String>) -> Vec<Effect> {
    let message = i18n::t(state.language, "browser.offline").to_string();
    download_action_failed(state, id, message)
}

pub(crate) fn request_library_effect(state: &mut AppState) -> Vec<Effect> {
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

pub(crate) fn library_mutation_effect(state: &mut AppState, effect: Effect) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.browser.library_error = Some(i18n::t(state.language, "browser.offline").to_string());
        return Vec::new();
    }
    vec![effect]
}

/// Mapping from the R8 Open-method preference to the browser host: legacy
/// `middle` opens in the center area, `panel` opens in the right panel tool.
pub(crate) fn link_open_mode(method: adlo_protocol::LinkOpenMethod) -> BrowserOpenMode {
    match method {
        adlo_protocol::LinkOpenMethod::Middle => BrowserOpenMode::Center,
        adlo_protocol::LinkOpenMethod::Panel => BrowserOpenMode::NewTab,
    }
}

pub(crate) fn open_url_effects(
    state: &mut AppState,
    raw: &str,
    mode: BrowserOpenMode,
) -> Vec<Effect> {
    open_url_effects_inner(state, raw, mode, true)
}

pub(crate) fn open_url_effects_inner(
    state: &mut AppState,
    raw: &str,
    mode: BrowserOpenMode,
    resolve_local_auth: bool,
) -> Vec<Effect> {
    let url = resolve_address_query(raw, Some(&state.browser.current_engine()));
    if url.is_empty() {
        return Vec::new();
    }
    if state.base_url.is_none() {
        state.browser.error = Some(i18n::t(state.language, "browser.offline").to_string());
        return Vec::new();
    }
    if resolve_local_auth
        && landing::classify_local_auth_url(&url) == Some(landing::LocalAuthOpener::Dsh)
    {
        return vec![Effect::DshResolveAuthUrl {
            url,
            mode,
            tab_id: None,
        }];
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
        BrowserOpenMode::NewTab => {
            state.shell.active_tool = crate::app::state::ToolId::Browser;
            begin_browser_create(state, Some(url), None, BROWSER_HOST_PANEL)
        }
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
