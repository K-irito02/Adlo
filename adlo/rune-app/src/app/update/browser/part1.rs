#![allow(clippy::redundant_closure_call, unreachable_patterns)]
use super::*;

// Mechanical partition of reduce() match arms; behavior is unchanged.
pub(super) fn reduce_part1(
    state: &mut AppState,
    action: Option<Action>,
) -> (Vec<Effect>, Option<Action>) {
    let Some(action) = action else {
        return (Vec::new(), None);
    };
    match action {
        Action::BrowserFetchState { silent } => (
            (|| -> Vec<Effect> { request_state_effect(state, silent) })(),
            None,
        ),
        Action::BrowserStateLoaded(snapshot) | Action::BrowserStateChanged(snapshot) => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserStateFailed(message) => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserNewTab => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserTabCreated { tab, center_tab_id } => (
            (|| -> Vec<Effect> {
                if state.browser.restore_active.is_some() {
                    return complete_restored_browser_tab(state, tab);
                }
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
                    if let Some(center) = state.shell.center_tabs.iter_mut().find(|center| {
                        center.id == center_id && center.kind == CenterTabKind::Browser
                    }) {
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
            })(),
            None,
        ),
        Action::BrowserCreateFailed(message) => (
            (|| -> Vec<Effect> {
                let aborted_restore = fail_saved_browser_restore(state);
                state.browser.creating = false;
                if message.starts_with("unavailable") {
                    state.browser.connected = false;
                    state.browser.frame = None;
                    state.browser.frame_pending = None;
                    state.browser.resize_pending.clear();
                }
                state.browser.error = Some(message);
                if aborted_restore {
                    persist_ui(state)
                } else {
                    Vec::new()
                }
            })(),
            None,
        ),
        Action::BrowserActionFailed(message) => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserResizeFailed { tab_id, message } => (
            (|| -> Vec<Effect> {
                state.browser.resize_pending.remove(&tab_id);
                state.browser.error = Some(message.clone());
                if message.starts_with("unavailable") {
                    state.browser.connected = false;
                    state.browser.frame = None;
                    state.browser.frame_pending = None;
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserNavigate { tab_id, url } => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserBack { tab_id } => (
            (|| -> Vec<Effect> {
                tab_action_effect(state, tab_id.as_deref(), |tab_id| Effect::BrowserBack {
                    tab_id,
                })
            })(),
            None,
        ),
        Action::BrowserForward { tab_id } => (
            (|| -> Vec<Effect> {
                tab_action_effect(state, tab_id.as_deref(), |tab_id| Effect::BrowserForward {
                    tab_id,
                })
            })(),
            None,
        ),
        Action::BrowserReload { tab_id } => (
            (|| -> Vec<Effect> {
                tab_action_effect(state, tab_id.as_deref(), |tab_id| Effect::BrowserReload {
                    tab_id,
                })
            })(),
            None,
        ),
        Action::BrowserStop { tab_id } => (
            (|| -> Vec<Effect> {
                tab_action_effect(state, tab_id.as_deref(), |tab_id| Effect::BrowserStop {
                    tab_id,
                })
            })(),
            None,
        ),
        Action::BrowserFocus(tab_id) | Action::BrowserSelectTab(tab_id) => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserClose { tab_id } => (
            (|| -> Vec<Effect> {
                let (effects, center_changed) = close_browser_tab(state, &tab_id);
                if center_changed {
                    let mut effects = effects;
                    effects.extend(persist_ui(state));
                    effects
                } else {
                    effects
                }
            })(),
            None,
        ),
        Action::BrowserClosed { tab_id, .. } => (
            (|| -> Vec<Effect> {
                let center_changed = remove_browser_tab_local(state, &tab_id);
                if center_changed {
                    persist_ui(state)
                } else {
                    Vec::new()
                }
            })(),
            None,
        ),
        Action::BrowserTabUpdated(tab) => (
            (|| -> Vec<Effect> {
                let previous = state.browser.tab(&tab.id).cloned();
                let url_changed = previous.as_ref().is_none_or(|old| old.url != tab.url);
                let title_changed = previous.as_ref().is_none_or(|old| old.title != tab.title);
                let history_url = tab.url.clone();
                let history_title = tab.title.clone();
                let record_history = state.base_url.is_some()
                    && is_history_candidate(&history_url)
                    && (url_changed
                        || (title_changed && !is_placeholder_title(&history_title, &history_url)));
                let script_tab_id = tab.id.clone();
                let script_tab_url = tab.url.clone();
                let script_tab_loading = tab.loading;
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
                let script_prefix = format!("{script_tab_id}\n");
                if script_tab_loading {
                    state
                        .browser
                        .content_script_marks
                        .retain(|key| !key.starts_with(&script_prefix));
                } else if (script_tab_url.starts_with("http://")
                    || script_tab_url.starts_with("https://"))
                    && state
                        .browser
                        .content_script_marks
                        .insert(format!("{script_tab_id}\n{script_tab_url}"))
                {
                    effects.push(Effect::BrowserFetchContentScripts {
                        tab_id: script_tab_id,
                        url: script_tab_url,
                    });
                }
                effects
            })(),
            None,
        ),
        Action::BrowserTabClosed { tab_id } => (
            (|| -> Vec<Effect> {
                let center_changed = remove_browser_tab_local(state, &tab_id);
                if center_changed {
                    persist_ui(state)
                } else {
                    Vec::new()
                }
            })(),
            None,
        ),
        Action::BrowserFrameUpdated(meta) => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        other => (Vec::new(), Some(other)),
    }
}
