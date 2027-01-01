//! Startup restore of previously saved browser tabs against the real engine.

use super::*;

pub(super) fn create_saved_browser_tab(
    state: &mut AppState,
    mut saved: SavedBrowserTab,
    resolve_dsh_auth: bool,
) -> Vec<Effect> {
    if resolve_dsh_auth
        && state.base_url.is_some()
        && landing::classify_local_auth_url(&saved.url) == Some(landing::LocalAuthOpener::Dsh)
    {
        // Refreshing the DSH tab on startup needs a fresh token from the
        // running server; keep the restore descriptor until the URL resolves.
        saved.url = saved.url.trim().to_string();
        state.browser.restore_active = Some(saved.clone());
        state.browser.creating = true;
        state.browser.error = None;
        return vec![Effect::DshResolveAuthUrl {
            url: saved.url,
            mode: BrowserOpenMode::Current,
            tab_id: None,
        }];
    }
    state.browser.restore_active = Some(saved.clone());
    state.browser.creating = true;
    state.browser.error = None;
    let host = if saved.center_tab_id.is_some() {
        BROWSER_HOST_CENTER
    } else {
        BROWSER_HOST_PANEL
    };
    let viewport = state.browser.viewport_for_host(host);
    let request = BrowserCreateTabRequest {
        url: (!saved.url.trim().is_empty()).then(|| saved.url.clone()),
        width_pt: viewport.map(|viewport| viewport.width_pt),
        height_pt: viewport.map(|viewport| viewport.height_pt),
        scale: viewport.map(|viewport| viewport.scale),
    };
    vec![Effect::BrowserCreateTab {
        request,
        center_tab_id: saved.center_tab_id.clone(),
    }]
}

pub(crate) fn continue_saved_browser_restore(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() || state.browser.restore_active.is_some() {
        return Vec::new();
    }
    while let Some(mut saved) = state.browser.restore_queue.pop_front() {
        if saved.id.trim().is_empty() {
            continue;
        }
        if let Some(center_id) = saved.center_tab_id.clone()
            && !state.shell.center_tabs.iter().any(|center| {
                center.id == center_id && center.kind == crate::app::state::CenterTabKind::Browser
            })
        {
            saved.center_tab_id = None;
        }
        return create_saved_browser_tab(state, saved, true);
    }
    let had_saved = !state.browser.saved_tabs.is_empty();
    state.browser.clear_saved_tabs();
    if had_saved {
        persist_ui(state)
    } else {
        Vec::new()
    }
}

pub(crate) fn begin_saved_browser_restore(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none()
        || !state.browser.browser_restoring()
        || state.browser.restore_active.is_some()
        || state.browser.restore_queue.is_empty()
        || !state.browser.tabs.is_empty()
    {
        return Vec::new();
    }
    continue_saved_browser_restore(state)
}

pub(crate) fn complete_restored_browser_tab(state: &mut AppState, tab: BrowserTab) -> Vec<Effect> {
    let Some(saved) = state.browser.restore_active.take() else {
        return Vec::new();
    };
    state.browser.creating = false;
    state.browser.error = None;
    let new_id = tab.id.clone();
    state.browser.upsert_tab(tab);
    if let Some(center_id) = saved.center_tab_id.as_deref()
        && let Some(center) = state.shell.center_tabs.iter_mut().find(|center| {
            center.id == center_id && center.kind == crate::app::state::CenterTabKind::Browser
        })
    {
        center.ref_id = Some(new_id.clone());
    }
    if saved.active {
        state.browser.active_tab_id = Some(new_id.clone());
    }
    sync_browser_address(state);
    let mut effects = if saved.center_tab_id.is_some() {
        maybe_resize_for_host(state, BROWSER_HOST_CENTER)
    } else {
        maybe_resize_for_host(state, BROWSER_HOST_PANEL)
    };
    effects.extend(continue_saved_browser_restore(state));
    effects
}

/// Abort the restore queue when an engine tab creation fails; returns true when
/// a restore was in flight so callers can decide whether to persist.
pub(crate) fn fail_saved_browser_restore(state: &mut AppState) -> bool {
    if !state.browser.browser_restoring() {
        return false;
    }
    state.browser.clear_saved_tabs();
    state.browser.creating = false;
    true
}
