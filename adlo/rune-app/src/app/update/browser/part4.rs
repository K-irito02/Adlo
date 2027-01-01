#![allow(clippy::redundant_closure_call, unreachable_patterns)]
use super::*;

// Mechanical partition of reduce() match arms; behavior is unchanged.
pub(super) fn reduce_part4(
    state: &mut AppState,
    action: Option<Action>,
) -> (Vec<Effect>, Option<Action>) {
    let Some(action) = action else {
        return (Vec::new(), None);
    };
    match action {
        Action::BrowserPointerInput(input) => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserPointerLeave { tab_id } => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserWheelInput(input) => (
            (|| -> Vec<Effect> {
                if state.browser.tab(&input.tab_id).is_none() {
                    return Vec::new();
                }
                state.browser.trace(BrowserTestTrace::Wheel(input.clone()));
                if !page_input_allowed(state, &input.tab_id) {
                    return Vec::new();
                }
                vec![Effect::BrowserWheelInput(input)]
            })(),
            None,
        ),
        Action::BrowserKeyInput(input) => (
            (|| -> Vec<Effect> {
                if state.browser.tab(&input.tab_id).is_none() {
                    return Vec::new();
                }
                state.browser.trace(BrowserTestTrace::Key(input.clone()));
                if !page_input_allowed(state, &input.tab_id) {
                    return Vec::new();
                }
                vec![Effect::BrowserKeyInput(input)]
            })(),
            None,
        ),
        Action::BrowserImeInput(input) => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserPageFocus { tab_id, focused } => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserShortcutDialogOpenAdd => (
            (|| -> Vec<Effect> {
                state.browser.shortcut_dialog.open_add();
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserShortcutDialogOpenEdit(id) => (
            (|| -> Vec<Effect> {
                if let Some(shortcut) = state.browser.shortcut(&id).cloned() {
                    state.browser.shortcut_dialog.open_edit(&shortcut);
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserShortcutDialogClose => (
            (|| -> Vec<Effect> {
                state.browser.shortcut_dialog.close();
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserShortcutDialogSubmit => (
            (|| -> Vec<Effect> {
                let name = state.browser.shortcut_dialog.name.text.clone();
                let url = state.browser.shortcut_dialog.url.text.clone();
                let editing = state.browser.shortcut_dialog.editing_id.clone();
                let result = match editing {
                    Some(id) => {
                        landing::update_shortcut(&mut state.browser.landing, &id, &name, &url)
                    }
                    None => {
                        landing::add_shortcut(&mut state.browser.landing, &name, &url).map(|_| ())
                    }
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
            })(),
            None,
        ),
        Action::BrowserShortcutDelete(id) => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserShortcutMove { id, offset } => (
            (|| -> Vec<Effect> {
                if landing::move_shortcut(&mut state.browser.landing, &id, offset) {
                    persist_ui(state)
                } else {
                    Vec::new()
                }
            })(),
            None,
        ),
        Action::BrowserOpenShortcut { id, center, tab_id } => (
            (|| -> Vec<Effect> {
                let Some(shortcut) = state.browser.shortcut(&id).cloned() else {
                    return Vec::new();
                };
                browser_open_url(state, &shortcut.url, center, tab_id)
            })(),
            None,
        ),
        Action::BrowserOpenLandingUrl {
            url,
            center,
            tab_id,
        } => (
            (|| -> Vec<Effect> { browser_open_url(state, &url, center, tab_id) })(),
            None,
        ),
        Action::BrowserOpenLocalPort {
            port,
            center,
            tab_id,
        } => (
            (|| -> Vec<Effect> {
                let url = state
                    .browser
                    .local_port_by_port(port)
                    .map(landing::local_port_url)
                    .unwrap_or_else(|| format!("http://localhost:{port}"));
                browser_open_url(state, &url, center, tab_id)
            })(),
            None,
        ),
        Action::BrowserOpenInCenter { url } => (
            (|| -> Vec<Effect> {
                if url.trim().is_empty() {
                    Vec::new()
                } else {
                    center_open_browser_url(state, Some(url.trim().to_string()))
                }
            })(),
            None,
        ),
        Action::BrowserPortScan => ((|| -> Vec<Effect> { begin_port_scan(state) })(), None),
        Action::BrowserPortScanLoaded {
            generation,
            response,
        } => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserPortScanFailed {
            generation,
            message,
        } => (
            (|| -> Vec<Effect> {
                if state.browser.port_scan_pending != Some(generation) {
                    return Vec::new();
                }
                state.browser.port_scan_pending = None;
                state.browser.port_scanning = false;
                state.browser.port_scan_loaded = true;
                state.browser.port_scan_error = Some(message);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserManualPortDialogOpen => (
            (|| -> Vec<Effect> {
                state.browser.manual_port_dialog.open();
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserManualPortDialogClose => (
            (|| -> Vec<Effect> {
                state.browser.manual_port_dialog.close();
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserManualPortDialogSubmit => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserPortRemove(id) => (
            (|| -> Vec<Effect> {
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
            })(),
            None,
        ),
        Action::BrowserPortRenameOpen(id) => (
            (|| -> Vec<Effect> {
                if let Some(entry) = state.browser.local_port_by_id(&id).cloned() {
                    state.browser.port_rename = Some(PortRenameState {
                        id: entry.id,
                        port: entry.port,
                        label: rune::TextEdit::new(entry.label.unwrap_or_default()),
                    });
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserPortRenameClose => (
            (|| -> Vec<Effect> {
                state.browser.port_rename = None;
                Vec::new()
            })(),
            None,
        ),
        other => (Vec::new(), Some(other)),
    }
}
