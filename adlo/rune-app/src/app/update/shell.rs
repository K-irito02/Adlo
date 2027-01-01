//! shell, title menu and center-tab actions

use super::browser as browser_update;
use super::shared::*;
use super::*;

/// Reduce shell, title menu and center-tab actions actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::ThemeSelected(mode) => {
            if state.settings_ui.preferences_rollback.is_none() {
                state.settings_ui.preferences_rollback = Some(state.preferences.clone());
            }
            state.theme_mode = mode;
            state.preferences.theme_mode = mode;
            let patch = PreferencesPatch {
                theme_mode: Some(mode),
                ..PreferencesPatch::default()
            };
            if state.base_url.is_none() {
                state.settings_ui.preferences_rollback = None;
            }
            preferences_patch(state, patch, false)
        }
        Action::LanguageSelected(language) => {
            if state.settings_ui.preferences_rollback.is_none() {
                state.settings_ui.preferences_rollback = Some(state.preferences.clone());
            }
            state.language = language;
            state.preferences.language = adlo_protocol::LanguagePreference::from(language);
            let patch = PreferencesPatch {
                language: Some(state.preferences.language),
                ..PreferencesPatch::default()
            };
            if state.base_url.is_none() {
                state.settings_ui.preferences_rollback = None;
            }
            preferences_patch(state, patch, false)
        }
        Action::ResetPreferences => {
            if state.settings_ui.preferences_rollback.is_none() {
                state.settings_ui.preferences_rollback = Some(state.preferences.clone());
            }
            state.preferences = Preferences::default();
            state.theme_mode = ThemeMode::System;
            state.language = state
                .preferences
                .language
                .resolve(i18n::detect_system_language());
            state.environment.set_sources(&state.preferences);
            state
                .settings_ui
                .sync_inputs_from_preferences(&state.preferences);
            state
                .browser_settings
                .sync_from_preferences(&state.preferences);
            state.settings_ui.workspace_pending = None;
            state.settings_ui.workspace_inflight = None;
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "settingsResetComplete"),
            );
            if state.base_url.is_none() {
                state.settings_ui.preferences_rollback = None;
                return Vec::new();
            }
            preferences_patch(
                state,
                PreferencesPatch {
                    reset: Some(true),
                    ..PreferencesPatch::default()
                },
                true,
            )
        }
        Action::ToggleLeft => {
            state.shell.left_collapsed = !state.shell.left_collapsed;
            persist_ui(state)
        }
        Action::ToggleRight => {
            state.shell.right_collapsed = !state.shell.right_collapsed;
            persist_ui(state)
        }
        Action::ToggleBoth => {
            let both_collapsed = state.shell.left_collapsed && state.shell.right_collapsed;
            state.shell.left_collapsed = !both_collapsed;
            state.shell.right_collapsed = !both_collapsed;
            persist_ui(state)
        }
        Action::TitleMenuToggle(menu) => {
            state.notifications.panel_open = false;
            state.shell.title_menu = if state.shell.title_menu == Some(menu) {
                None
            } else {
                Some(menu)
            };
            Vec::new()
        }
        Action::TitleMenuHover(menu) => {
            if state.shell.title_menu.is_some() {
                state.shell.title_menu = Some(menu);
            }
            Vec::new()
        }
        Action::TitleMenuOpen(menu) => {
            state.notifications.panel_open = false;
            state.shell.title_menu = Some(menu);
            Vec::new()
        }
        Action::CloseTitleMenu => {
            state.shell.title_menu = None;
            Vec::new()
        }
        Action::CenterTabAdd => {
            let id = format!("center-{}", state.shell.next_center_tab);
            state.shell.next_center_tab = state.shell.next_center_tab.wrapping_add(1);
            state
                .shell
                .center_tabs
                .push(crate::app::state::CenterTab::launcher(id.clone()));
            state.shell.center_active_tab_id = Some(id);
            state.terminal.center_chooser_open = false;
            persist_ui(state)
        }
        Action::CenterOpenTerminal => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            state.terminal.center_chooser_open = true;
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
            match active_index {
                Some(index) => {
                    let kind = state.shell.center_tabs[index].kind;
                    match kind {
                        CenterTabKind::Launcher => {
                            let tab = &mut state.shell.center_tabs[index];
                            tab.kind = CenterTabKind::Terminal;
                            tab.ref_id = None;
                        }
                        CenterTabKind::Terminal => {
                            let tab = &mut state.shell.center_tabs[index];
                            tab.ref_id = None;
                        }
                        CenterTabKind::Browser => {
                            let id = format!("center-{}", state.shell.next_center_tab);
                            state.shell.next_center_tab =
                                state.shell.next_center_tab.wrapping_add(1);
                            state.shell.center_tabs.push(CenterTab {
                                id: id.clone(),
                                kind: CenterTabKind::Terminal,
                                ref_id: None,
                            });
                            state.shell.center_active_tab_id = Some(id);
                        }
                    }
                }
                None => {
                    let id = format!("center-{}", state.shell.next_center_tab);
                    state.shell.next_center_tab = state.shell.next_center_tab.wrapping_add(1);
                    state.shell.center_tabs.push(CenterTab {
                        id: id.clone(),
                        kind: CenterTabKind::Terminal,
                        ref_id: None,
                    });
                    state.shell.center_active_tab_id = Some(id);
                }
            }
            state.terminal.next_poll_at = None;
            persist_ui(state)
        }
        Action::CenterOpenBrowser => browser_update::center_open_browser(state),
        Action::CenterTabSelect(id) => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            if state.shell.center_tabs.iter().any(|tab| tab.id == id) {
                state.shell.center_active_tab_id = Some(id);
            }
            state.terminal.center_chooser_open = state
                .shell
                .active_center_tab()
                .is_some_and(|tab| tab.kind == CenterTabKind::Terminal && tab.ref_id.is_none());
            let mut effects = persist_ui(state);
            effects.extend(terminal_resize_effect(state));
            if state
                .shell
                .active_center_tab()
                .is_some_and(|tab| tab.kind == CenterTabKind::Browser)
            {
                effects.extend(browser_update::on_center_browser_visible(state));
            }
            effects
        }
        Action::CenterTabClose(id) => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            let Some(removed) = remove_center_tab(state, &id) else {
                return Vec::new();
            };
            let mut effects = Vec::new();
            if removed.kind == CenterTabKind::Terminal
                && let Some(session_id) = removed.ref_id.clone()
            {
                effects.extend(update(state, Action::TerminalCloseSession(session_id)));
            }
            if removed.kind == CenterTabKind::Browser
                && let Some(tab_id) = removed.ref_id.clone()
            {
                let (browser_effects, _) = browser_update::close_browser_tab(state, &tab_id);
                effects.extend(browser_effects);
            }
            recompute_center_chooser(state);
            effects.extend(persist_ui(state));
            effects.extend(terminal_resize_effect(state));
            effects
        }
        Action::CenterTabReorder { id, to_index } => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            let Some(from) = state.shell.center_tabs.iter().position(|tab| tab.id == id) else {
                return Vec::new();
            };
            let to = to_index.min(state.shell.center_tabs.len().saturating_sub(1));
            if from != to {
                let tab = state.shell.center_tabs.remove(from);
                state.shell.center_tabs.insert(to, tab);
            }
            persist_ui(state)
        }
        Action::ToolbarCollapsedToggle(tool) => {
            let current = state.shell.toolbar_is_collapsed(tool);
            state.shell.toolbar_collapsed.insert(tool, !current);
            persist_ui(state)
        }
        Action::RightMaximizeToggle => {
            state.shell.right_collapsed = false;
            state.shell.right_maximized = !state.shell.right_maximized;
            persist_ui(state)
        }
        Action::SettingsNavCollapsedToggle => {
            state.shell.settings_nav_collapsed = !state.shell.settings_nav_collapsed;
            persist_ui(state)
        }
        Action::SettingsSearchToggle => {
            state.settings_search_open = !state.settings_search_open;
            if !state.settings_search_open {
                state.settings_search.text.clear();
            }
            Vec::new()
        }
        Action::SetLeftWidth(width) => {
            state.shell.left_width = width.clamp(crate::design::LEFT_MIN, crate::design::LEFT_MAX);
            Vec::new()
        }
        Action::SetRightWidth(width) => {
            state.shell.right_width =
                width.clamp(crate::design::RIGHT_MIN, crate::design::RIGHT_MAX);
            Vec::new()
        }
        Action::PersistShell => persist_ui(state),
        Action::SelectTool(tool) => {
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_search();
            state.shell.active_tool = tool;
            state.shell.title_menu = None;
            let mut effects = persist_ui(state);
            if tool == ToolId::Browser {
                effects.extend(browser_update::on_panel_browser_visible(state));
            }
            if tool == ToolId::Plugins {
                effects.extend(super::plugins::fetch_if_needed(state));
            }
            if tool == ToolId::Settings {
                effects.extend(ensure_settings_group_loaded(state));
            }
            effects
        }
        Action::SelectGroup(group) => {
            state.shell.settings_group = group;
            state.shell.active_tool = ToolId::Settings;
            let mut effects = persist_ui(state);
            effects.extend(ensure_settings_group_loaded(state));
            effects
        }
        Action::SettingsGroupEnsureLoaded => ensure_settings_group_loaded(state),
        Action::ClearToast(id) => {
            state.clear_toast(id);
            Vec::new()
        }
        _ => unreachable!("shell received an action outside its domain"),
    }
}

/// Lazily load settings-group data when that group becomes visible.
pub(super) fn ensure_settings_group_loaded(state: &mut AppState) -> Vec<Effect> {
    let group = state.shell.settings_group;
    match group {
        SettingsGroup::Network => super::network::ensure_loaded(state),
        SettingsGroup::Dsh | SettingsGroup::Opencode => {
            super::harness::fetch_for_group(state, group)
        }
        SettingsGroup::Storage => super::settings_pages::ensure_storage_loaded(state),
        SettingsGroup::Browser => super::settings_pages::ensure_default_browser_loaded(state),
        _ => Vec::new(),
    }
}
