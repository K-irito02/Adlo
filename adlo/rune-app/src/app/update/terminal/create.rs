//! terminal session creation, restart and profile selection actions

use super::super::shared::*;
use super::super::*;
use super::restore::{abort_saved_terminal_restore, advance_restored_terminal_tab};
use super::wsl::{cancel_wsl_probe, report_wsl_missing, start_wsl_probe};

pub(crate) fn commit_terminal_create_with_shell(
    state: &mut AppState,
    workspace_id: Option<&str>,
    fallback_current: bool,
    shell: Option<String>,
    center: bool,
) -> Vec<Effect> {
    state.terminal.creating = true;
    state.terminal.center_create_pending = center;
    state.terminal.loading = true;
    state.terminal.error = None;
    state.terminal.next_poll_at = None;
    let cwd = workspace_id
        .and_then(|id| {
            state
                .files
                .workspaces
                .iter()
                .find(|workspace| workspace.id == id)
        })
        .or({
            if fallback_current {
                state.files.current.as_ref()
            } else {
                None
            }
        })
        .map(|workspace| workspace.root_path.clone());
    vec![Effect::TerminalCreate {
        shell,
        cwd,
        cols: 48,
        rows: 32,
    }]
}

pub(crate) fn begin_terminal_create(state: &mut AppState) -> Vec<Effect> {
    finish_terminal_rename(state, true);
    let preferred_workspace = state.terminal.preferred_workspace.clone();
    begin_terminal_create_target(state, preferred_workspace.as_deref(), true)
}

pub(crate) fn begin_terminal_create_target(
    state: &mut AppState,
    workspace_id: Option<&str>,
    fallback_current: bool,
) -> Vec<Effect> {
    let shell = state.terminal.preferred_shell.clone();
    begin_terminal_create_target_with_shell(state, workspace_id, fallback_current, shell, false)
}

pub(crate) fn begin_terminal_create_target_with_shell(
    state: &mut AppState,
    workspace_id: Option<&str>,
    fallback_current: bool,
    shell: Option<String>,
    center: bool,
) -> Vec<Effect> {
    finish_terminal_rename(state, true);
    if state.terminal.creating {
        return Vec::new();
    }
    state.terminal.selector_menu_open = false;
    state.terminal.close_more_menu();
    state.terminal.close_group_menu();
    state.terminal.close_search();
    state.terminal.auto_started = true;
    state.terminal.center_create_tab_id = if center {
        state
            .shell
            .active_center_tab()
            .filter(|tab| tab.kind == CenterTabKind::Terminal && tab.ref_id.is_none())
            .map(|tab| tab.id.clone())
    } else {
        None
    };
    if state.base_url.is_none() {
        state.terminal.error = Some(i18n::t(state.language, "terminal.offline").to_string());
        return Vec::new();
    }
    if let Some(name) = shell
        .as_deref()
        .and_then(wsl_distro_name)
        .map(str::to_owned)
    {
        if !state.terminal.wsl_entry_is_active(&name) {
            return report_wsl_missing(state, &name, WslProbeContext::Open);
        }
        return start_wsl_probe(
            state,
            &name,
            WslProbeContext::Open,
            WslProbeIntent::Create {
                workspace_id: workspace_id.map(str::to_owned),
                fallback_current,
                shell: shell.clone(),
                center,
            },
        );
    }
    cancel_wsl_probe(state);
    commit_terminal_create_with_shell(state, workspace_id, fallback_current, shell, center)
}

pub(crate) fn restart_terminal_session_now(
    state: &mut AppState,
    session_id: &str,
    center: bool,
) -> Vec<Effect> {
    if state.terminal.creating || state.base_url.is_none() {
        return Vec::new();
    }
    let Some(active) = state
        .terminal
        .sessions
        .iter()
        .find(|session| session.session_id == session_id)
        .cloned()
    else {
        return Vec::new();
    };
    let was_running = state
        .terminal
        .snapshots
        .get(&active.session_id)
        .map(|snapshot| snapshot.running)
        .unwrap_or(active.running);
    let title = state
        .terminal
        .session_titles
        .get(&active.session_id)
        .cloned();
    state.terminal.restarting = Some(TerminalRestartPending {
        old_session_id: active.session_id.clone(),
        title,
        center,
    });
    state.terminal.center_create_pending = false;
    state.terminal.center_create_tab_id = None;
    state.terminal.discard_next_create = false;
    state.terminal.snapshots.remove(&active.session_id);
    if let Some(session) = state
        .terminal
        .sessions
        .iter_mut()
        .find(|session| session.session_id == active.session_id)
    {
        session.running = false;
        session.exit_code = None;
    }
    if state
        .terminal
        .resize_pending
        .as_ref()
        .is_some_and(|pending| pending.session_id == active.session_id)
    {
        state.terminal.resize_pending = None;
    }
    state.terminal.creating = true;
    state.terminal.loading = true;
    state.terminal.error = None;
    if center {
        state.terminal.center_input = rune::TextEdit::default();
    } else {
        state.terminal.input = rune::TextEdit::default();
    }
    state.terminal.pending_input = None;
    state.terminal.sending = false;
    state.terminal.next_poll_at = None;
    let mut effects = Vec::new();
    if was_running {
        effects.push(Effect::TerminalKill {
            session_id: active.session_id.clone(),
        });
    }
    let cwd = state
        .effective_cwd(&active.session_id)
        .unwrap_or_else(|| active.cwd.clone());
    effects.push(Effect::TerminalCreate {
        shell: Some(active.shell),
        cwd: Some(cwd),
        cols: 48,
        rows: 32,
    });
    effects
}

pub(crate) fn restart_terminal_host(state: &mut AppState, host: &str) -> Vec<Effect> {
    finish_terminal_rename(state, true);
    if state.terminal.creating {
        return Vec::new();
    }
    let center = host == "center-terminal";
    let Some(active) = crate::features::terminal::view::host_session(state, host).cloned() else {
        return Vec::new();
    };
    state.terminal.close_more_menu();
    state.terminal.close_group_menu();
    state.terminal.close_tab_menu();
    state.terminal.close_search();
    state.terminal.selector_menu_open = false;
    if state.base_url.is_none() {
        state.terminal.error = Some(i18n::t(state.language, "workspace.offline").to_string());
        return Vec::new();
    }
    restart_terminal_session_at(state, &active.session_id, center)
}

pub(crate) fn restart_terminal_session_at(
    state: &mut AppState,
    session_id: &str,
    center: bool,
) -> Vec<Effect> {
    if state.terminal.creating || state.base_url.is_none() {
        return Vec::new();
    }
    let Some(active) = state
        .terminal
        .sessions
        .iter()
        .find(|session| session.session_id == session_id)
        .cloned()
    else {
        return Vec::new();
    };
    if let Some(name) = wsl_distro_name(&active.shell).map(str::to_owned) {
        if !state.terminal.wsl_entry_is_active(&name) {
            return report_wsl_missing(state, &name, WslProbeContext::Open);
        }
        return start_wsl_probe(
            state,
            &name,
            WslProbeContext::Open,
            WslProbeIntent::Restart {
                session_id: active.session_id,
                center,
            },
        );
    }
    cancel_wsl_probe(state);
    restart_terminal_session_now(state, session_id, center)
}

pub(crate) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::TerminalEnsureSession => {
            if state.terminal.has_panel_sessions() || state.terminal.auto_started {
                Vec::new()
            } else {
                begin_terminal_create(state)
            }
        }
        Action::TerminalProfilesRequest => {
            if state.base_url.is_none()
                || state.terminal.profiles_loaded
                || state.terminal.profiles_loading
            {
                return Vec::new();
            }
            state.terminal.profiles_loading = true;
            state.terminal.profiles_error = None;
            vec![Effect::TerminalProfiles]
        }
        Action::TerminalProfilesLoaded(profiles) => {
            let profiles: Vec<String> = profiles
                .into_iter()
                .filter(|profile| {
                    !profile.starts_with("wsl:")
                        && crate::features::terminal::is_supported_profile(profile)
                })
                .collect();
            let reset = state.terminal.apply_detected_profiles(profiles);
            if state.terminal.available_profiles.is_empty() {
                state.terminal.profiles_error =
                    Some(i18n::t(state.language, "terminal.profilesEmpty").to_string());
            }
            if reset { persist_ui(state) } else { Vec::new() }
        }
        Action::TerminalProfilesFailed(message) => {
            state.terminal.profiles_loading = false;
            state.terminal.profiles_error = Some(message);
            Vec::new()
        }
        Action::TerminalNewSession => {
            if state.terminal.creating {
                return Vec::new();
            }
            begin_terminal_create(state)
        }
        Action::TerminalRestartSession => {
            let Some(host) = crate::features::terminal::view::active_host(state).map(str::to_owned)
            else {
                return Vec::new();
            };
            restart_terminal_host(state, &host)
        }
        Action::TerminalRestartSessionAt(host) => restart_terminal_host(state, &host),
        Action::TerminalSelectPreferredShell(shell) => {
            if !state.terminal.profile_available(&shell) {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = false;
            if let Some(name) = wsl_distro_name(&shell).map(str::to_owned) {
                if !state.terminal.wsl_entry_is_active(&name) {
                    return report_wsl_missing(state, &name, WslProbeContext::Select);
                }
                return start_wsl_probe(
                    state,
                    &name,
                    WslProbeContext::Select,
                    WslProbeIntent::SelectPreferred { shell },
                );
            }
            cancel_wsl_probe(state);
            state.terminal.preferred_shell = Some(shell);
            persist_ui(state)
        }
        Action::TerminalSelectPreferredWorkspace(workspace_id) => {
            if !state
                .files
                .workspaces
                .iter()
                .any(|workspace| workspace.id == workspace_id)
            {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.preferred_workspace = Some(workspace_id);
            state.terminal.selector_menu_open = false;
            state.terminal.close_group_menu();
            persist_ui(state)
        }
        Action::TerminalSelectCenterShell(shell) => {
            if !state.terminal.profile_available(&shell) {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.selector_menu_open = false;
            if let Some(name) = wsl_distro_name(&shell).map(str::to_owned) {
                if !state.terminal.wsl_entry_is_active(&name) {
                    return report_wsl_missing(state, &name, WslProbeContext::Select);
                }
                return start_wsl_probe(
                    state,
                    &name,
                    WslProbeContext::Select,
                    WslProbeIntent::SelectCenterPreferred { shell },
                );
            }
            cancel_wsl_probe(state);
            state.terminal.center_terminal_profile = Some(shell);
            persist_ui(state)
        }
        Action::TerminalSelectCenterWorkspace(workspace_id) => {
            if !state
                .files
                .workspaces
                .iter()
                .any(|workspace| workspace.id == workspace_id)
            {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.center_workspace_id = Some(workspace_id);
            state.terminal.selector_menu_open = false;
            persist_ui(state)
        }
        Action::TerminalCenterCreate => {
            if state.terminal.creating {
                return Vec::new();
            }
            let workspace_id = state.terminal.center_workspace_id.clone().filter(|id| {
                state
                    .files
                    .workspaces
                    .iter()
                    .any(|workspace| workspace.id == *id)
            });
            let shell = Some(state.terminal.center_effective_profile());
            let effects = begin_terminal_create_target_with_shell(
                state,
                workspace_id.as_deref(),
                false,
                shell,
                true,
            );
            if state.terminal.creating || state.terminal.wsl_probe.is_some() {
                state.terminal.center_chooser_open = false;
            }
            effects
        }
        Action::TerminalSessionCreated(info) => {
            let center_create_pending = state.terminal.center_create_pending;
            let center_tab_id = state.terminal.center_create_tab_id.take();
            state.terminal.center_create_pending = false;
            if state.terminal.discard_next_create {
                state.terminal.discard_next_create = false;
                state.terminal.creating = false;
                state.terminal.loading = false;
                state.terminal.restarting = None;
                state.terminal.split_pending = None;
                return if state.base_url.is_some() {
                    vec![Effect::TerminalKill {
                        session_id: info.session_id,
                    }]
                } else {
                    Vec::new()
                };
            }
            if state.terminal.restore_active.is_some() {
                if let Some(existing) = state
                    .terminal
                    .sessions
                    .iter_mut()
                    .find(|session| session.session_id == info.session_id)
                {
                    *existing = info.clone();
                } else {
                    state.terminal.sessions.push(info.clone());
                }
                state.terminal.creating = false;
                state.terminal.loading = true;
                let mut effects = vec![Effect::TerminalSnapshot {
                    session_id: info.session_id.clone(),
                }];
                effects.extend(advance_restored_terminal_tab(state, &info.session_id));
                return effects;
            }
            state.terminal.creating = false;
            if let Some(pending) = state.terminal.split_pending.take() {
                let tab = state.terminal.tab_id_for_session(&pending.tab_id);
                let was_center =
                    state.terminal.is_center_session(&tab) || pending.host == "center-terminal";
                if let Some(existing) = state
                    .terminal
                    .sessions
                    .iter_mut()
                    .find(|session| session.session_id == info.session_id)
                {
                    *existing = info.clone();
                } else {
                    state.terminal.sessions.push(info.clone());
                }
                let panes = state
                    .terminal
                    .tab_panes
                    .entry(tab.clone())
                    .or_insert_with(|| vec![tab.clone()]);
                if !panes.contains(&info.session_id) {
                    panes.push(info.session_id.clone());
                }
                state
                    .terminal
                    .pane_active
                    .insert(tab.clone(), info.session_id.clone());
                let layout = state
                    .terminal
                    .tab_layouts
                    .get(&tab)
                    .cloned()
                    .unwrap_or_else(|| PaneNode::leaf(tab.clone()));
                let (layout, _) =
                    layout.split_leaf(&pending.active_pane, &pending.direction, &info.session_id);
                state.terminal.tab_layouts.insert(tab.clone(), layout);
                if state.terminal.layout_mode(&tab) == PaneLayoutMode::Free {
                    state.terminal.split_free_pane(
                        &tab,
                        &pending.active_pane,
                        &pending.direction,
                        &info.session_id,
                    );
                }
                state.terminal.ensure_pane_color(&tab, &tab);
                state.terminal.ensure_pane_color(&tab, &info.session_id);
                state.terminal.layout_card.panes_changed();
                if was_center {
                    state
                        .terminal
                        .center_sessions
                        .insert(info.session_id.clone());
                    state.terminal.center_input = rune::TextEdit::default();
                } else {
                    state.terminal.center_sessions.remove(&info.session_id);
                    state.terminal.active_session_id = Some(info.session_id.clone());
                    state.terminal.input = rune::TextEdit::default();
                }
                state.terminal.error = None;
                state.terminal.next_poll_at = None;
                state.terminal.loading = state.terminal.active_session().is_some()
                    && state.terminal.active_snapshot().is_none()
                    && state.terminal.running();
                let mut effects = vec![Effect::TerminalSnapshot {
                    session_id: info.session_id,
                }];
                effects.extend(terminal_resize_effect(state));
                effects.extend(persist_ui(state));
                return effects;
            }
            let restart = state.terminal.restarting.take();
            let restart_old_id = restart
                .as_ref()
                .map(|pending| pending.old_session_id.clone());
            let restart_center = restart.as_ref().is_some_and(|pending| {
                pending.center || state.terminal.is_center_session(&pending.old_session_id)
            });
            let restart_old_root = restart_old_id
                .as_deref()
                .map(|old| state.terminal.tab_id_for_session(old));
            let restart_was_active = restart_old_id
                .as_deref()
                .is_some_and(|old| state.terminal.active_session_id.as_deref() == Some(old));
            let replaced = restart.and_then(|pending| {
                let index = state
                    .terminal
                    .sessions
                    .iter()
                    .position(|session| session.session_id == pending.old_session_id)?;
                state.terminal.snapshots.remove(&pending.old_session_id);
                state
                    .terminal
                    .session_titles
                    .remove(&pending.old_session_id);
                if let Some(title) = pending.title {
                    state
                        .terminal
                        .session_titles
                        .insert(info.session_id.clone(), title);
                }
                Some(index)
            });
            let is_center = if replaced.is_some() {
                restart_center
            } else {
                center_create_pending
            };
            if let Some(index) = replaced {
                state.terminal.sessions[index] = info.clone();
            } else if let Some(existing) = state
                .terminal
                .sessions
                .iter_mut()
                .find(|session| session.session_id == info.session_id)
            {
                *existing = info.clone();
            } else {
                state.terminal.sessions.push(info.clone());
            }
            if let Some(old_id) = restart_old_id.as_deref() {
                state.terminal.center_sessions.remove(old_id);
                if let Some(old_root) = restart_old_root.clone() {
                    if old_root == old_id {
                        let new_root = info.session_id.clone();
                        if let Some(mut panes) = state.terminal.tab_panes.remove(&old_root) {
                            for pane in &mut panes {
                                if pane == old_id {
                                    *pane = new_root.clone();
                                }
                            }
                            state.terminal.tab_panes.insert(new_root.clone(), panes);
                        }
                        if let Some(active) = state.terminal.pane_active.remove(&old_root) {
                            let active = if active == old_id {
                                new_root.clone()
                            } else {
                                active
                            };
                            state.terminal.pane_active.insert(new_root.clone(), active);
                        }
                        if let Some(mut layout) = state.terminal.tab_layouts.remove(&old_root) {
                            layout.rename_leaf(old_id, &new_root);
                            state.terminal.tab_layouts.insert(new_root.clone(), layout);
                        }
                        if let Some(rect) = state.terminal.pane_rects.remove(old_id) {
                            state.terminal.pane_rects.insert(new_root.clone(), rect);
                        }
                        if let Some(size) = state.terminal.pane_viewports.remove(old_id) {
                            state.terminal.pane_viewports.insert(new_root.clone(), size);
                        }
                        if let Some(pending) = state.terminal.pane_resize_pending.remove(old_id) {
                            let mut pending = pending;
                            pending.session_id = new_root.clone();
                            state
                                .terminal
                                .pane_resize_pending
                                .insert(new_root.clone(), pending);
                        }
                        if state.terminal.maximized_pane.as_deref() == Some(old_id) {
                            state.terminal.maximized_pane = Some(new_root.clone());
                        }
                        for tab in state
                            .shell
                            .center_tabs
                            .iter_mut()
                            .filter(|tab| tab.kind == CenterTabKind::Terminal)
                        {
                            if tab.ref_id.as_deref() == Some(old_root.as_str()) {
                                tab.ref_id = Some(new_root.clone());
                            }
                        }
                    } else {
                        for panes in state.terminal.tab_panes.values_mut() {
                            for pane in panes {
                                if pane == old_id {
                                    *pane = info.session_id.clone();
                                }
                            }
                        }
                        for active in state.terminal.pane_active.values_mut() {
                            if active == old_id {
                                *active = info.session_id.clone();
                            }
                        }
                        for layout in state.terminal.tab_layouts.values_mut() {
                            layout.rename_leaf(old_id, &info.session_id);
                        }
                        if let Some(rect) = state.terminal.pane_rects.remove(old_id) {
                            state
                                .terminal
                                .pane_rects
                                .insert(info.session_id.clone(), rect);
                        }
                        if let Some(size) = state.terminal.pane_viewports.remove(old_id) {
                            state
                                .terminal
                                .pane_viewports
                                .insert(info.session_id.clone(), size);
                        }
                        if let Some(pending) = state.terminal.pane_resize_pending.remove(old_id) {
                            let mut pending = pending;
                            pending.session_id = info.session_id.clone();
                            state
                                .terminal
                                .pane_resize_pending
                                .insert(info.session_id.clone(), pending);
                        }
                        if state.terminal.maximized_pane.as_deref() == Some(old_id) {
                            state.terminal.maximized_pane = Some(info.session_id.clone());
                        }
                    }
                }
                state
                    .terminal
                    .rename_pane_metadata(old_id, &info.session_id);
                state.terminal.layout_card.panes_changed();
            }
            if is_center {
                state
                    .terminal
                    .center_sessions
                    .insert(info.session_id.clone());
                let restart_of_child = restart_old_id
                    .as_deref()
                    .is_some_and(|old| restart_old_root.as_deref() != Some(old));
                let bound = state.shell.center_tabs.iter_mut().find(|tab| {
                    tab.kind == CenterTabKind::Terminal
                        && tab.ref_id.as_deref() == Some(info.session_id.as_str())
                });
                if bound.is_none() && !restart_of_child {
                    let target = center_tab_id
                        .filter(|id| {
                            state.shell.center_tabs.iter().any(|tab| {
                                &tab.id == id
                                    && tab.kind == CenterTabKind::Terminal
                                    && tab.ref_id.is_none()
                            })
                        })
                        .or_else(|| {
                            state.shell.center_active_tab_id.clone().filter(|id| {
                                state.shell.center_tabs.iter().any(|tab| {
                                    &tab.id == id
                                        && tab.kind == CenterTabKind::Terminal
                                        && tab.ref_id.is_none()
                                })
                            })
                        });
                    if let Some(target) = target {
                        if let Some(tab) = state
                            .shell
                            .center_tabs
                            .iter_mut()
                            .find(|tab| tab.id == target)
                        {
                            tab.ref_id = Some(info.session_id.clone());
                        }
                    } else {
                        let mut id = format!("center-terminal-{}", info.session_id);
                        let mut suffix = 1u32;
                        while state.shell.center_tabs.iter().any(|tab| tab.id == id) {
                            suffix += 1;
                            id = format!("center-terminal-{}-{suffix}", info.session_id);
                        }
                        state.shell.center_tabs.push(CenterTab {
                            id: id.clone(),
                            kind: CenterTabKind::Terminal,
                            ref_id: Some(info.session_id.clone()),
                        });
                        state.shell.center_active_tab_id = Some(id);
                    }
                }
                recompute_center_chooser(state);
                state.terminal.center_input = rune::TextEdit::default();
            } else {
                state.terminal.center_sessions.remove(&info.session_id);
                if replaced.is_none() || restart_was_active {
                    state.terminal.active_session_id = Some(info.session_id.clone());
                }
            }
            let created_root = state.terminal.tab_id_for_session(&info.session_id);
            state.terminal.hydrate_pane_layout(&created_root);
            state.terminal.loading = state.terminal.active_session().is_some()
                && state.terminal.active_snapshot().is_none()
                && state.terminal.running();
            state.terminal.error = None;
            state.terminal.next_poll_at = None;
            let mut effects = vec![Effect::TerminalSnapshot {
                session_id: info.session_id,
            }];
            effects.extend(terminal_resize_effect(state));
            effects.extend(persist_ui(state));
            effects
        }
        Action::TerminalCreateFailed(message) => {
            let effects = if state.terminal.restore_active.is_some() {
                abort_saved_terminal_restore(state)
            } else {
                Vec::new()
            };
            state.terminal.creating = false;
            state.terminal.loading = false;
            state.terminal.restarting = None;
            state.terminal.discard_next_create = false;
            state.terminal.center_create_pending = false;
            state.terminal.center_create_tab_id = None;
            state.terminal.split_pending = None;
            state.terminal.add_pane_focus_pending = None;
            recompute_center_chooser(state);
            state.terminal.error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            effects
        }
        _ => unreachable!("terminal/create received an action outside its domain"),
    }
}
