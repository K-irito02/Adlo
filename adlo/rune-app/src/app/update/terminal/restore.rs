//! terminal saved-session restore helpers and center/close actions

use super::super::shared::*;
use super::super::*;
use super::*;

pub(crate) fn saved_terminal_tab_is_restorable(state: &AppState, tab: &SavedTerminalTab) -> bool {
    tab.panes.iter().all(|pane| {
        if let Some(name) = wsl_distro_name(&pane.shell) {
            state.terminal.wsl_entry_is_active(name)
        } else {
            state.terminal.saved_profile_available(&pane.shell)
        }
    })
}

pub(crate) fn create_next_saved_terminal_pane(state: &mut AppState) -> Vec<Effect> {
    let Some(active) = state.terminal.restore_active.as_ref() else {
        return Vec::new();
    };
    let Some(pane) = active.tab.panes.get(active.next) else {
        let Some(active) = state.terminal.restore_active.take() else {
            return Vec::new();
        };
        if !active.created.is_empty() {
            commit_restored_terminal_tab(state, &active.tab, &active.created);
        }
        return continue_saved_terminal_restore_queue(state);
    };
    state.terminal.creating = true;
    state.terminal.loading = true;
    state.terminal.error = None;
    state.terminal.next_poll_at = None;
    vec![Effect::TerminalCreate {
        shell: Some(pane.shell.clone()),
        cwd: (!pane.cwd.is_empty()).then(|| pane.cwd.clone()),
        cols: 48,
        rows: 32,
    }]
}

pub(crate) fn continue_saved_terminal_restore_queue(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    if state.terminal.restore_active.is_some() {
        return create_next_saved_terminal_pane(state);
    }
    while let Some(tab) = state.terminal.restore_queue.pop_front() {
        if !saved_terminal_tab_is_restorable(state, &tab) {
            continue;
        }
        state.terminal.restore_active = Some(TerminalRestoreActive {
            tab,
            created: Vec::new(),
            next: 0,
        });
        return create_next_saved_terminal_pane(state);
    }
    state.terminal.creating = false;
    state.terminal.loading = state.terminal.active_session().is_some()
        && state.terminal.active_snapshot().is_none()
        && state.terminal.running();
    state.terminal.auto_started =
        state.terminal.auto_started || state.terminal.has_panel_sessions();
    if state.terminal.active_session_id.is_none() {
        state.terminal.active_session_id = state
            .terminal
            .sessions
            .iter()
            .find(|session| !state.terminal.is_center_session(&session.session_id))
            .map(|session| session.session_id.clone());
    }
    if state.terminal.sessions.is_empty() {
        state.terminal.saved_pane_layouts.clear();
    }
    state.terminal.saved_tabs.clear();
    state.terminal.saved_active_panel_root = None;
    state.terminal.saved_active_center_root = None;
    state.terminal.restore_target_panel = None;
    state.terminal.restore_target_center = None;
    recompute_center_chooser(state);
    persist_ui(state)
}

pub(crate) fn begin_saved_terminal_restore(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none()
        || state.terminal.restore_active.is_some()
        || state.terminal.restore_queue.is_empty()
        || !state.terminal.sessions.is_empty()
    {
        return Vec::new();
    }
    state.terminal.auto_started = true;
    state.terminal.creating = false;
    state.terminal.loading = false;
    continue_saved_terminal_restore_queue(state)
}

pub(crate) fn advance_restored_terminal_tab(state: &mut AppState, session_id: &str) -> Vec<Effect> {
    let Some(mut active) = state.terminal.restore_active.take() else {
        return Vec::new();
    };
    active.created.push(session_id.to_string());
    active.next += 1;
    if active.next < active.tab.panes.len() {
        state.terminal.restore_active = Some(active);
        state.terminal.creating = false;
        return create_next_saved_terminal_pane(state);
    }
    commit_restored_terminal_tab(state, &active.tab, &active.created);
    continue_saved_terminal_restore_queue(state)
}

pub(crate) fn commit_restored_terminal_tab(
    state: &mut AppState,
    tab: &SavedTerminalTab,
    created: &[String],
) {
    let Some(root_new) = created.first().cloned() else {
        return;
    };
    let mapping: BTreeMap<String, String> = tab
        .panes
        .iter()
        .zip(created.iter())
        .map(|(pane, new_id)| (pane.id.clone(), new_id.clone()))
        .collect();
    let panes = created.to_vec();
    if panes.len() > 1 {
        state
            .terminal
            .tab_panes
            .insert(root_new.clone(), panes.clone());
    }
    let active_new = tab
        .active_pane
        .as_ref()
        .and_then(|old| mapping.get(old))
        .cloned()
        .unwrap_or_else(|| root_new.clone());
    if panes.len() > 1 || active_new != root_new {
        state
            .terminal
            .pane_active
            .insert(root_new.clone(), active_new);
    }

    let saved_layout = state.terminal.saved_pane_layouts.get(&tab.root_id).cloned();
    let mode = saved_layout
        .as_ref()
        .map(|layout| layout.mode)
        .unwrap_or(PaneLayoutMode::Equal);
    let mut tree = saved_layout
        .as_ref()
        .and_then(|layout| layout.tree.clone())
        .or_else(|| auto_grid_tree(&panes));
    if let Some(candidate) = tree.as_mut() {
        candidate.remap_leaves(&mapping);
    }
    let pane_set: BTreeSet<String> = panes.iter().cloned().collect();
    if let Some(candidate) = tree.as_ref() {
        let mut rects = Vec::new();
        candidate.rects(PaneRect::FULL, &mut rects);
        let saved_panes: BTreeSet<String> = rects.into_iter().map(|(pane, _)| pane).collect();
        if saved_panes != pane_set {
            tree = auto_grid_tree(&panes);
        }
    }
    if let Some(tree) = tree {
        state.terminal.tab_layouts.insert(root_new.clone(), tree);
    }
    state
        .terminal
        .tab_layout_modes
        .insert(root_new.clone(), mode);
    if mode == PaneLayoutMode::Free {
        let rects = panes
            .iter()
            .enumerate()
            .map(|(index, new_id)| {
                let old_id = &tab.panes[index].id;
                let rect = saved_layout
                    .as_ref()
                    .and_then(|layout| layout.free_rects.get(old_id))
                    .copied()
                    .unwrap_or_else(|| auto_rect_for_index(index, panes.len()));
                (new_id.clone(), rect)
            })
            .collect();
        state
            .terminal
            .free_pane_rects
            .insert(root_new.clone(), rects);
    } else {
        state.terminal.free_pane_rects.remove(&root_new);
    }

    for (index, pane) in tab.panes.iter().enumerate() {
        let Some(new_id) = created.get(index) else {
            continue;
        };
        if let Some(title) = pane.title.as_ref().filter(|title| !title.trim().is_empty()) {
            state
                .terminal
                .session_titles
                .insert(new_id.clone(), title.clone());
        }
        if let Some(label) = pane.label.as_ref().filter(|label| !label.is_empty()) {
            state
                .terminal
                .pane_labels
                .insert(new_id.clone(), label.clone());
        }
        if let Some(color) = pane.color {
            state.terminal.pane_colors.insert(new_id.clone(), color);
        } else {
            state.terminal.ensure_pane_color(&root_new, new_id);
        }
    }
    state.terminal.layout_card.panes_changed();

    match tab.location {
        SavedTerminalLocation::Panel => {
            for new_id in created {
                state.terminal.center_sessions.remove(new_id);
            }
            if state.terminal.restore_target_panel.as_deref() == Some(tab.root_id.as_str())
                || state.terminal.active_session_id.is_none()
            {
                state.terminal.active_session_id = Some(root_new.clone());
            }
        }
        SavedTerminalLocation::Center => {
            for new_id in created {
                state.terminal.center_sessions.insert(new_id.clone());
            }
            let base = format!("center-terminal-{root_new}");
            let mut id = base.clone();
            let mut suffix = 2;
            while state.shell.center_tabs.iter().any(|tab| tab.id == id) {
                id = format!("{base}-{suffix}");
                suffix += 1;
            }
            state.shell.center_tabs.push(CenterTab {
                id: id.clone(),
                kind: CenterTabKind::Terminal,
                ref_id: Some(root_new.clone()),
            });
            if state.terminal.restore_target_center.as_deref() == Some(tab.root_id.as_str()) {
                state.shell.center_active_tab_id = Some(id);
            }
            recompute_center_chooser(state);
        }
    }
}

pub(crate) fn abort_saved_terminal_restore(state: &mut AppState) -> Vec<Effect> {
    let Some(active) = state.terminal.restore_active.take() else {
        return Vec::new();
    };
    let mut effects = Vec::new();
    for session_id in &active.created {
        if let Some(index) = state
            .terminal
            .sessions
            .iter()
            .position(|session| &session.session_id == session_id)
        {
            state.terminal.sessions.remove(index);
        }
        state.terminal.snapshots.remove(session_id);
        if state.base_url.is_some() {
            effects.push(Effect::TerminalKill {
                session_id: session_id.clone(),
            });
        }
    }
    state.terminal.restore_queue.clear();
    state.terminal.creating = false;
    state.terminal.loading = false;
    state.terminal.auto_started = true;
    state.terminal.restore_target_panel = None;
    state.terminal.restore_target_center = None;
    state.terminal.saved_tabs.clear();
    state.terminal.saved_active_panel_root = None;
    state.terminal.saved_active_center_root = None;
    if state.terminal.sessions.is_empty() {
        state.terminal.saved_pane_layouts.clear();
    }
    recompute_center_chooser(state);
    effects.extend(persist_ui(state));
    effects
}

pub(crate) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::TerminalCloseAll => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            cancel_wsl_probe(state);
            if !state.terminal.has_panel_sessions() {
                state.terminal.selector_menu_open = false;
                return Vec::new();
            }
            let restarting_panel =
                state.terminal.restarting.as_ref().is_some_and(|pending| {
                    !state.terminal.is_center_session(&pending.old_session_id)
                });
            if restarting_panel && state.terminal.restarting.take().is_some() {
                state.terminal.discard_next_create = true;
            }
            let kills = if state.base_url.is_some() {
                state
                    .terminal
                    .panel_sessions()
                    .filter_map(|session| {
                        let running = state
                            .terminal
                            .snapshots
                            .get(&session.session_id)
                            .map(|snapshot| snapshot.running)
                            .unwrap_or(session.running);
                        running.then(|| Effect::TerminalKill {
                            session_id: session.session_id.clone(),
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let closed: Vec<String> = state
                .terminal
                .panel_sessions()
                .map(|session| session.session_id.clone())
                .collect();
            let closed_roots: Vec<String> = closed
                .iter()
                .map(|id| state.terminal.tab_id_for_session(id))
                .collect();
            for root in &closed_roots {
                state.terminal.forget_tab_group(root);
            }
            for id in &closed {
                state.terminal.pane_rects.remove(id);
                state.terminal.pane_viewports.remove(id);
                state.terminal.pane_resize_pending.remove(id);
            }
            if state
                .terminal
                .maximized_pane
                .as_ref()
                .is_some_and(|pane| closed.contains(pane))
            {
                state.terminal.maximized_pane = None;
            }
            let center_ids = state.terminal.center_sessions.clone();
            state
                .terminal
                .sessions
                .retain(|session| center_ids.contains(&session.session_id));
            state
                .terminal
                .snapshots
                .retain(|id, _| center_ids.contains(id));
            state
                .terminal
                .session_titles
                .retain(|id, _| center_ids.contains(id));
            state
                .terminal
                .pane_labels
                .retain(|id, _| center_ids.contains(id));
            state
                .terminal
                .pane_colors
                .retain(|id, _| center_ids.contains(id));
            state.terminal.layout_card.panes_changed();
            if state
                .terminal
                .renaming_session_id
                .as_ref()
                .is_some_and(|id| closed.contains(id))
            {
                state.terminal.renaming_session_id = None;
                state.terminal.rename_input = rune::TextEdit::default();
            }
            state.terminal.active_session_id = None;
            state.terminal.loading = false;
            state.terminal.error = None;
            state.terminal.input = rune::TextEdit::default();
            state.terminal.pending_input = None;
            state.terminal.pending_input_center = false;
            state.terminal.sending = false;
            state.terminal.next_poll_at = None;
            state.terminal.resize_pending = None;
            state.terminal.selector_menu_open = false;
            let mut effects = kills;
            effects.extend(persist_ui(state));
            effects
        }
        Action::TerminalMoveSessionToCenter(session_id) => {
            finish_terminal_rename(state, true);
            let tab_root = state.terminal.tab_id_for_session(&session_id);
            let panes = state.terminal.pane_ids(&tab_root);
            let active_pane = state.terminal.active_pane_for_tab(&tab_root);
            let Some(session) = state
                .terminal
                .sessions
                .iter()
                .find(|session| session.session_id == active_pane)
                .cloned()
            else {
                return Vec::new();
            };
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            let was_panel_active = state
                .terminal
                .active_session_id
                .as_deref()
                .is_some_and(|active| panes.iter().any(|pane| pane == active));
            for pane in &panes {
                state.terminal.center_sessions.insert(pane.clone());
            }
            if was_panel_active {
                fallback_panel_active(state);
                state.terminal.input = rune::TextEdit::default();
                state.terminal.pending_input = None;
                state.terminal.sending = false;
                state.terminal.error = None;
                state.terminal.loading = state.terminal.active_session().is_some()
                    && state.terminal.active_snapshot().is_none()
                    && state.terminal.running();
            }
            let existing = state.shell.center_tabs.iter().find_map(|tab| {
                (tab.kind == CenterTabKind::Terminal
                    && tab.ref_id.as_deref() == Some(tab_root.as_str()))
                .then(|| tab.id.clone())
            });
            let center_id = if let Some(id) = existing {
                id
            } else if let Some(index) = state
                .shell
                .center_active_tab_id
                .as_deref()
                .and_then(|active| {
                    state
                        .shell
                        .center_tabs
                        .iter()
                        .position(|tab| tab.id == active)
                })
                .filter(|index| {
                    state.shell.center_tabs[*index].kind == CenterTabKind::Terminal
                        && state.shell.center_tabs[*index].ref_id.is_none()
                })
            {
                let tab = &mut state.shell.center_tabs[index];
                tab.ref_id = Some(tab_root.clone());
                tab.id.clone()
            } else {
                let mut id = format!("center-terminal-{tab_root}");
                let mut suffix = 1u32;
                while state.shell.center_tabs.iter().any(|tab| tab.id == id) {
                    suffix += 1;
                    id = format!("center-terminal-{tab_root}-{suffix}");
                }
                state.shell.center_tabs.push(CenterTab {
                    id: id.clone(),
                    kind: CenterTabKind::Terminal,
                    ref_id: Some(tab_root),
                });
                id
            };
            state.shell.center_active_tab_id = Some(center_id);
            state.terminal.center_chooser_open = false;
            state.terminal.center_input = rune::TextEdit::default();
            state.terminal.next_poll_at = None;
            let mut effects = persist_ui(state);
            if !state.terminal.snapshots.contains_key(&active_pane)
                && session.running
                && state.base_url.is_some()
            {
                effects.push(Effect::TerminalSnapshot {
                    session_id: active_pane,
                });
            }
            effects.extend(terminal_resize_effect(state));
            effects
        }
        Action::TerminalCenterReturnEntry => {
            finish_terminal_rename(state, true);
            let Some(active) = state.shell.center_active_tab_id.clone() else {
                return Vec::new();
            };
            let is_chooser = state.shell.center_tabs.iter().any(|tab| {
                tab.id == active && tab.kind == CenterTabKind::Terminal && tab.ref_id.is_none()
            });
            if !is_chooser {
                return Vec::new();
            }
            if let Some(tab) = state
                .shell
                .center_tabs
                .iter_mut()
                .find(|tab| tab.id == active && tab.kind == CenterTabKind::Terminal)
            {
                tab.kind = CenterTabKind::Launcher;
                tab.ref_id = None;
            }
            state.terminal.center_chooser_open = false;
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            state.terminal.next_poll_at = None;
            persist_ui(state)
        }
        Action::TerminalCenterReturnToPanel(tab_id) => {
            finish_terminal_rename(state, true);
            let Some(tab) = state
                .shell
                .center_tabs
                .iter()
                .find(|tab| tab.id == tab_id)
                .cloned()
            else {
                return Vec::new();
            };
            let Some(tab_root) = tab.ref_id.filter(|_| tab.kind == CenterTabKind::Terminal) else {
                return Vec::new();
            };
            let panes = state.terminal.pane_ids(&tab_root);
            let active_pane = state.terminal.active_pane_for_tab(&tab_root);
            remove_center_tab(state, &tab_id);
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_search();
            for pane in &panes {
                state.terminal.center_sessions.remove(pane);
            }
            let Some(session) = state
                .terminal
                .sessions
                .iter()
                .find(|session| session.session_id == active_pane)
                .cloned()
            else {
                recompute_center_chooser(state);
                return persist_ui(state);
            };
            state.terminal.active_session_id = Some(active_pane.clone());
            state.terminal.error = None;
            state.terminal.input = rune::TextEdit::default();
            state.terminal.pending_input = None;
            state.terminal.sending = false;
            state.terminal.next_poll_at = None;
            let needs_snapshot = !state.terminal.snapshots.contains_key(&active_pane);
            state.terminal.loading = needs_snapshot && session.running;
            let mut effects = persist_ui(state);
            if needs_snapshot && session.running && state.base_url.is_some() {
                effects.push(Effect::TerminalSnapshot {
                    session_id: active_pane,
                });
            }
            effects.extend(terminal_resize_effect(state));
            effects
        }
        _ => unreachable!("terminal/restore received an action outside its domain"),
    }
}
