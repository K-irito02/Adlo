//! terminal shared helpers and terminal menu/session actions

pub(super) mod create;
pub(super) mod input;
pub(super) mod layout;
pub(super) mod layout_card;
pub(super) mod restore;
pub(super) mod wsl;

use super::shared::*;
use super::*;
use wsl::{cancel_wsl_probe, report_wsl_missing};

pub(crate) fn submit_terminal_input(state: &mut AppState, center: bool) -> Vec<Effect> {
    if state.terminal.sending {
        return Vec::new();
    }
    let session_id = if center {
        crate::features::terminal::center_session_id(&state.shell).and_then(|root| {
            let pane = state.terminal.active_pane_for_tab(root);
            state.terminal.is_center_session(&pane).then_some(pane)
        })
    } else {
        state.terminal.session_id().map(ToOwned::to_owned)
    };
    let Some(session_id) = session_id else {
        return Vec::new();
    };
    if state.base_url.is_none() {
        state.terminal.error = Some(i18n::t(state.language, "workspace.offline").to_string());
        return Vec::new();
    }
    let running = state
        .terminal
        .sessions
        .iter()
        .find(|session| session.session_id == session_id)
        .map(|session| {
            state
                .terminal
                .snapshots
                .get(&session_id)
                .map(|snapshot| snapshot.running)
                .unwrap_or(session.running)
        })
        .unwrap_or(false);
    if !running {
        return Vec::new();
    }
    let text = if center {
        state.terminal.center_input.text.clone()
    } else {
        state.terminal.input.text.clone()
    };
    let data = format!("{text}\r");
    state.terminal.pending_input = Some(data.clone());
    state.terminal.pending_input_center = center;
    if center {
        state.terminal.center_input = rune::TextEdit::default();
    } else {
        state.terminal.input = rune::TextEdit::default();
    }
    state.terminal.sending = true;
    state.terminal.error = None;
    vec![Effect::TerminalInput { session_id, data }]
}

pub(crate) fn visible_terminal_session_id(state: &AppState) -> Option<String> {
    let host = crate::features::terminal::view::active_host(state)?;
    crate::features::terminal::view::host_session(state, host)
        .map(|session| session.session_id.clone())
}

pub(crate) fn terminal_host_tab_id(state: &AppState, host: &str) -> Option<String> {
    if host == "center-terminal" {
        crate::features::terminal::center_session_id(&state.shell)
            .map(|root| state.terminal.tab_id_for_session(root))
    } else {
        state
            .terminal
            .active_session()
            .map(|session| state.terminal.tab_id_for_session(&session.session_id))
    }
}

pub(crate) fn begin_terminal_split(state: &mut AppState, direction: &str) -> Vec<Effect> {
    let Some(host) = crate::features::terminal::view::active_host(state) else {
        return Vec::new();
    };
    begin_terminal_split_at(state, host, direction)
}

pub(crate) fn begin_terminal_split_at(
    state: &mut AppState,
    host: &str,
    direction: &str,
) -> Vec<Effect> {
    if state.terminal.creating || !matches!(direction, "up" | "down" | "left" | "right") {
        return Vec::new();
    }
    if !matches!(host, "center-terminal" | "terminal") {
        return Vec::new();
    }
    let Some(session) = crate::features::terminal::view::host_session(state, host).cloned() else {
        return Vec::new();
    };
    let horizontal = matches!(direction, "left" | "right");
    let rect = state
        .terminal
        .pane_rects
        .get(&session.session_id)
        .copied()
        .or(state.terminal.viewport_rect);
    if let Some(rect) = rect {
        let too_small = if horizontal {
            rect[2] < 120.0
        } else {
            rect[3] < 100.0
        };
        if too_small {
            toast(
                state,
                ToastKind::Warning,
                i18n::t(state.language, "terminal.splitTooSmall").to_string(),
            );
            return Vec::new();
        }
    }
    if let Some(name) = wsl_distro_name(&session.shell) {
        if !state.terminal.wsl_entry_is_active(name) {
            return report_wsl_missing(state, name, WslProbeContext::Open);
        }
    }
    if state.base_url.is_none() {
        state.terminal.error = Some(i18n::t(state.language, "terminal.offline").to_string());
        return Vec::new();
    }
    let tab_id = state.terminal.tab_id_for_session(&session.session_id);
    state.terminal.creating = true;
    state.terminal.center_create_pending = false;
    state.terminal.center_create_tab_id = None;
    state.terminal.split_pending = Some(TerminalSplitPending {
        tab_id,
        host: host.to_string(),
        active_pane: session.session_id.clone(),
        direction: direction.to_string(),
    });
    state.terminal.error = None;
    state.terminal.next_poll_at = None;
    state.terminal.auto_started = true;
    state.terminal.selector_menu_open = false;
    state.terminal.close_more_menu();
    state.terminal.close_group_menu();
    state.terminal.close_search();
    let cwd = state
        .effective_cwd(&session.session_id)
        .unwrap_or_else(|| session.cwd.clone());
    vec![Effect::TerminalCreate {
        shell: Some(session.shell),
        cwd: Some(cwd),
        cols: 48,
        rows: 32,
    }]
}

pub(crate) fn queue_pane_resize(
    state: &mut AppState,
    session_id: &str,
    cols: u16,
    rows: u16,
) -> Vec<Effect> {
    let cols = cols.clamp(20, 300);
    let rows = rows.clamp(4, 120);
    if state.base_url.is_none() {
        return Vec::new();
    }
    let Some(session) = state
        .terminal
        .sessions
        .iter()
        .find(|session| session.session_id == session_id)
    else {
        return Vec::new();
    };
    let running = state
        .terminal
        .snapshots
        .get(session_id)
        .map(|snapshot| snapshot.running)
        .unwrap_or(session.running);
    if !running || (session.cols == cols && session.rows == rows) {
        return Vec::new();
    }
    if state
        .terminal
        .pane_resize_pending
        .get(session_id)
        .is_some_and(|pending| pending.cols == cols && pending.rows == rows)
    {
        return Vec::new();
    }
    state.terminal.pane_resize_pending.insert(
        session_id.to_string(),
        TerminalResizePending {
            session_id: session_id.to_string(),
            cols,
            rows,
        },
    );
    vec![Effect::TerminalResize {
        session_id: session_id.to_string(),
        cols,
        rows,
    }]
}

pub(crate) fn kill_terminal_session(
    state: &mut AppState,
    session_id: Option<String>,
) -> Vec<Effect> {
    let Some(session_id) = session_id else {
        return Vec::new();
    };
    if state.base_url.is_none() {
        state.terminal.error = Some(i18n::t(state.language, "workspace.offline").to_string());
        return Vec::new();
    }
    state.terminal.error = None;
    vec![Effect::TerminalKill { session_id }]
}

pub(crate) fn fallback_panel_active(state: &mut AppState) {
    let next = state
        .terminal
        .panel_sessions()
        .last()
        .map(|session| session.session_id.clone());
    state.terminal.active_session_id = next;
}

/// Reduce terminal shared helpers and terminal menu/session actions actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::TerminalToggleNavigator => {
            finish_terminal_rename(state, true);
            state.terminal.navigator_collapsed = !state.terminal.navigator_collapsed;
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            persist_ui(state)
        }
        Action::TerminalToggleSelectorMenu => {
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = !state.terminal.selector_menu_open;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            Vec::new()
        }
        Action::TerminalToggleMoreMenu { prefix } => {
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = false;
            state.terminal.close_add_pane_menu();
            state.terminal.add_pane_hover = None;
            state.terminal.close_tab_menu();
            if state.terminal.more_menu_open_for(&prefix) {
                state.terminal.close_more_menu();
                state.terminal.close_group_menu();
            } else {
                state.terminal.more_menu_open = true;
                state.terminal.more_menu_host = Some(prefix);
            }
            Vec::new()
        }
        Action::TerminalToggleAddPaneMenu { prefix } => {
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_tab_menu();
            state.terminal.add_pane_hover = None;
            if state.terminal.add_pane_menu_open_for(&prefix) {
                state.terminal.close_add_pane_menu();
            } else if crate::features::terminal::view::host_session(state, &prefix).is_some()
                && !state.terminal.creating
            {
                state.terminal.add_pane_menu_host = Some(prefix);
            }
            Vec::new()
        }
        Action::TerminalSetAddPaneHover {
            prefix,
            direction,
            rect,
        } => {
            let valid = matches!(direction.as_deref(), Some("up" | "down" | "left" | "right"));
            if valid
                && !state.terminal.add_pane_menu_open_for(&prefix)
                && crate::features::terminal::view::host_session(state, &prefix).is_some()
                && !state.terminal.creating
            {
                state.terminal.add_pane_hover = Some((
                    prefix,
                    direction.unwrap_or_default(),
                    rect.unwrap_or([0.0; 4]),
                ));
            } else if state
                .terminal
                .add_pane_hover
                .as_ref()
                .is_some_and(|(host, _, _)| *host == prefix)
            {
                state.terminal.add_pane_hover = None;
            }
            Vec::new()
        }
        Action::TerminalCloseAddPaneMenu => {
            state.terminal.close_add_pane_menu();
            Vec::new()
        }
        Action::TerminalAddPane { prefix, direction } => {
            state.terminal.close_add_pane_menu();
            state.terminal.add_pane_hover = None;
            let host = if prefix == "center-terminal" {
                "center-terminal"
            } else {
                "terminal"
            };
            let effects = begin_terminal_split_at(state, host, &direction);
            if state.terminal.split_pending.is_some() {
                state.terminal.add_pane_focus_pending = Some(prefix);
            }
            effects
        }
        Action::TerminalOpenTabMenu { session_id, x, y } => {
            finish_terminal_rename(state, true);
            if !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == session_id)
            {
                return Vec::new();
            }
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.tab_menu = Some(TerminalTabMenu { session_id, x, y });
            Vec::new()
        }
        Action::TerminalCloseTabMenu => {
            state.terminal.close_tab_menu();
            Vec::new()
        }
        Action::TerminalToggleSearch { prefix } => {
            let host = prefix
                .or_else(|| crate::features::terminal::view::active_host(state).map(str::to_owned));
            let Some(host) = host else {
                return Vec::new();
            };
            finish_terminal_rename(state, true);
            if state.terminal.search_open_for(&host) {
                state.terminal.close_search();
            } else {
                state.terminal.selector_menu_open = false;
                state.terminal.close_more_menu();
                state.terminal.close_group_menu();
                state.terminal.close_tab_menu();
                state.terminal.search_open = true;
                state.terminal.search_host = Some(host);
                state.terminal.search_input = rune::TextEdit::default();
                state.terminal.search_current = 0;
                state.terminal.search_index_query.clear();
            }
            Vec::new()
        }
        Action::TerminalCloseSearch => {
            state.terminal.close_search();
            Vec::new()
        }
        Action::TerminalSearchQueryChanged => {
            state.terminal.search_current = 0;
            state.terminal.search_index_query = state.terminal.search_input.text.clone();
            Vec::new()
        }
        Action::TerminalSearchStep { backwards } => {
            if !state.terminal.search_open {
                return Vec::new();
            }
            let query = state.terminal.search_input.text.clone();
            let matches = state.terminal.search_matches();
            if matches.is_empty() {
                state.terminal.search_current = 0;
                state.terminal.search_index_query = query;
                return Vec::new();
            }
            let current = state.terminal.search_effective_current();
            let next = if backwards {
                (current + matches.len() - 1) % matches.len()
            } else {
                (current + 1) % matches.len()
            };
            state.terminal.search_current = next;
            state.terminal.search_index_query = query;
            Vec::new()
        }
        Action::TerminalBeginRename(session_id) => {
            if !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == session_id)
            {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            let title = state
                .terminal
                .session_label(&session_id)
                .unwrap_or_default();
            state.terminal.renaming_session_id = Some(session_id);
            state.terminal.rename_input = rune::TextEdit::new(title);
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            Vec::new()
        }
        Action::TerminalRenameSubmit => {
            let renaming = state.terminal.renaming_session_id.is_some();
            finish_terminal_rename(state, true);
            if renaming {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalRenameCancel => {
            finish_terminal_rename(state, false);
            Vec::new()
        }
        Action::TerminalSelectSession(session_id) => {
            finish_terminal_rename(state, true);
            let tab_id = state.terminal.tab_id_for_session(&session_id);
            if state.terminal.is_center_session(&tab_id) {
                return Vec::new();
            }
            let pane_id = if state.terminal.pane_ids(&tab_id).len() > 1 {
                state.terminal.active_pane_for_tab(&tab_id)
            } else {
                tab_id.clone()
            };
            if !state
                .terminal
                .sessions
                .iter()
                .any(|session| session.session_id == pane_id)
            {
                return Vec::new();
            }
            state.terminal.active_session_id = Some(pane_id.clone());
            state.terminal.error = None;
            state.terminal.loading = !state.terminal.snapshots.contains_key(&pane_id);
            state.terminal.input = rune::TextEdit::default();
            state.terminal.pending_input = None;
            state.terminal.sending = false;
            state.terminal.next_poll_at = None;
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            let needs_snapshot = !state.terminal.snapshots.contains_key(&pane_id);
            let mut effects = Vec::new();
            if needs_snapshot && state.terminal.running() && state.base_url.is_some() {
                effects.push(Effect::TerminalSnapshot {
                    session_id: pane_id,
                });
            }
            effects.extend(terminal_resize_effect(state));
            effects.extend(persist_ui(state));
            effects
        }
        Action::TerminalCloseSession(session_id) => {
            finish_terminal_rename(state, true);
            let tab_id = state.terminal.tab_id_for_session(&session_id);
            let panes = state.terminal.pane_ids(&tab_id);
            if panes.len() > 1 {
                state.terminal.forget_tab_group(&tab_id);
                let mut effects = Vec::new();
                for pane in panes {
                    effects.extend(update(state, Action::TerminalCloseSession(pane)));
                }
                return effects;
            }
            let Some(index) = state
                .terminal
                .sessions
                .iter()
                .position(|session| session.session_id == session_id)
            else {
                return Vec::new();
            };
            let was_running = state
                .terminal
                .snapshots
                .get(&session_id)
                .map(|snapshot| snapshot.running)
                .unwrap_or(state.terminal.sessions[index].running);
            if state.terminal.wsl_probe.as_ref().is_some_and(|pending| {
                matches!(
                    &pending.intent,
                    WslProbeIntent::Restart {
                        session_id: id, ..
                    } if id == &session_id
                )
            }) {
                cancel_wsl_probe(state);
            }
            if state
                .terminal
                .restarting
                .as_ref()
                .is_some_and(|pending| pending.old_session_id == session_id)
            {
                state.terminal.restarting = None;
                state.terminal.discard_next_create = true;
            }
            let was_panel_active =
                state.terminal.active_session_id.as_deref() == Some(session_id.as_str());
            let was_center = state.terminal.center_sessions.remove(&session_id);
            state.terminal.sessions.remove(index);
            state.terminal.snapshots.remove(&session_id);
            state.terminal_runtime.forget_session(&session_id);
            state.terminal.graphics.remove(&session_id);
            state.terminal.graphics_placements.remove(&session_id);
            state.terminal.scroll_metrics.remove(&session_id);
            state.terminal.clear_ime_for(&session_id);
            if state
                .terminal
                .pointer_button
                .as_ref()
                .is_some_and(|(owner, _)| owner == &session_id)
            {
                state.terminal.pointer_button = None;
            }
            state.terminal.session_titles.remove(&session_id);
            state.terminal.pane_rects.remove(&session_id);
            state.terminal.pane_viewports.remove(&session_id);
            state.terminal.pane_resize_pending.remove(&session_id);
            state.terminal.remove_pane_metadata(&session_id);
            state.terminal.layout_card.panes_changed();
            if state.terminal.maximized_pane.as_deref() == Some(session_id.as_str()) {
                state.terminal.maximized_pane = None;
            }
            if was_panel_active {
                fallback_panel_active(state);
            }
            for tab in state
                .shell
                .center_tabs
                .iter_mut()
                .filter(|tab| tab.kind == CenterTabKind::Terminal)
            {
                if tab.ref_id.as_deref() == Some(session_id.as_str()) {
                    tab.ref_id = None;
                }
            }
            recompute_center_chooser(state);
            state.terminal.error = None;
            if was_panel_active {
                state.terminal.input = rune::TextEdit::default();
            }
            if was_center {
                state.terminal.center_input = rune::TextEdit::default();
            }
            state.terminal.pending_input = None;
            state.terminal.sending = false;
            state.terminal.next_poll_at = None;
            if state
                .terminal
                .resize_pending
                .as_ref()
                .is_some_and(|pending| pending.session_id == session_id)
            {
                state.terminal.resize_pending = None;
            }
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            state.terminal.loading = state.terminal.active_session().is_some()
                && state.terminal.active_snapshot().is_none()
                && state.terminal.running();
            let mut effects = Vec::new();
            if was_running && state.base_url.is_some() {
                effects.push(Effect::TerminalKill { session_id });
            }
            effects.extend(terminal_resize_effect(state));
            effects.extend(persist_ui(state));
            effects
        }
        _ => unreachable!("terminal/mod received an action outside its domain"),
    }
}
