//! settings search, resets, general/workspace/shortcuts/about actions

use super::shared::*;
use super::*;
use crate::features::settings::model::{
    self, JumpKind, RESET_ALL_ORDER, ResetAllPhase, ResetAllSummary, ResetTarget, SettingsJump,
    SettingsRow, ShortcutCapture, ShortcutCaptureTarget, WorkspacePending, WorkspaceValues,
};
use crate::features::settings::search;
use crate::features::settings::shortcuts;
use crate::i18n::format_t;

fn visible_workspace_ids(state: &AppState) -> Vec<String> {
    let mut ids = Vec::new();
    for workspace in &state.files.workspaces {
        if !ids.contains(&workspace.id) {
            ids.push(workspace.id.clone());
        }
    }
    if let Some(current) = &state.files.current
        && !ids.contains(&current.id)
    {
        ids.push(current.id.clone());
    }
    ids
}

pub(super) fn sync_resolution(state: &mut AppState) {
    state.theme_mode = state.preferences.theme_mode;
    state.language = state
        .preferences
        .language
        .resolve(i18n::detect_system_language());
    state.environment.set_sources(&state.preferences);
    state
        .browser_settings
        .sync_from_preferences(&state.preferences);
}

pub(super) fn optimistic_patch(
    state: &mut AppState,
    patch: PreferencesPatch,
    refresh_env: bool,
    toast_on_error: bool,
) -> Vec<Effect> {
    match model::apply_preferences_patch(&state.preferences, &patch) {
        Ok(next) => {
            if state.settings_ui.preferences_rollback.is_none() {
                state.settings_ui.preferences_rollback = Some(state.preferences.clone());
            }
            state.preferences = next;
            sync_resolution(state);
            state
                .settings_ui
                .sync_inputs_from_preferences(&state.preferences);
            if state.base_url.is_none() {
                state.settings_ui.preferences_rollback = None;
                return Vec::new();
            }
            vec![Effect::PatchPreferences { patch, refresh_env }]
        }
        Err(message) => {
            if toast_on_error {
                toast(state, ToastKind::Error, message);
            }
            Vec::new()
        }
    }
}

fn mark_workspace_pending(state: &mut AppState, previous: WorkspaceValues) {
    let previous = state
        .settings_ui
        .workspace_pending
        .as_ref()
        .map(|pending| pending.previous.clone())
        .unwrap_or(previous);
    state.settings_ui.workspace_pending = Some(WorkspacePending {
        previous,
        due: state.settings_ui.clock + 0.2,
    });
}

fn finish_reset_all_success(state: &mut AppState) {
    let skipped = RESET_ALL_ORDER
        .iter()
        .filter(|step| !step.available)
        .map(|step| step.target)
        .collect();
    state.settings_ui.reset_all_phase = ResetAllPhase::Finished(ResetAllSummary {
        done: vec![ResetTarget::Preferences],
        failed: None,
        error: None,
        skipped,
        restart_required: false,
    });
    toast(
        state,
        ToastKind::Success,
        i18n::t(state.language, "settingsResetAllDoneAll").to_string(),
    );
}

fn finish_reset_all_failed(state: &mut AppState, error: String) {
    let skipped = RESET_ALL_ORDER
        .iter()
        .filter(|step| !step.available)
        .map(|step| step.target)
        .collect();
    state.settings_ui.reset_all_phase = ResetAllPhase::Finished(ResetAllSummary {
        done: Vec::new(),
        failed: Some(ResetTarget::Preferences),
        error: Some(error),
        skipped,
        restart_required: false,
    });
}

/// Called by the bootstrap slice when a preference patch succeeded.
pub(super) fn on_preferences_patched(state: &mut AppState, preferences: Preferences) {
    let materialize = matches!(
        state.settings_ui.reset_all_phase,
        ResetAllPhase::Running {
            target: ResetTarget::Preferences
        }
    ) && state.settings_ui.reset_all_open;
    let pending_workspace = state.settings_ui.workspace_pending.is_some();
    let local_workspace = WorkspaceValues::from_preferences(&state.preferences);
    let mut next = preferences;
    if pending_workspace {
        local_workspace.apply_to(&mut next);
    }
    state.preferences = next;
    state.preferences_loaded = true;
    state.preferences_error = None;
    sync_resolution(state);
    state.settings_ui.preferences_rollback = None;
    state.settings_ui.workspace_inflight = None;
    state
        .settings_ui
        .sync_inputs_from_preferences(&state.preferences);
    if materialize {
        finish_reset_all_success(state);
    }
}

/// Called by the bootstrap slice when a preference patch failed.
pub(super) fn on_preferences_failed(state: &mut AppState, message: String) {
    if let Some(previous) = state.settings_ui.preferences_rollback.take() {
        state.preferences = previous;
        state.preferences_loaded = true;
        sync_resolution(state);
        state
            .settings_ui
            .sync_inputs_from_preferences(&state.preferences);
    }
    state.settings_ui.workspace_pending = None;
    state.settings_ui.workspace_inflight = None;
    if matches!(
        state.settings_ui.reset_all_phase,
        ResetAllPhase::Running {
            target: ResetTarget::Preferences
        }
    ) {
        finish_reset_all_failed(state, message);
    }
}

fn search_results(state: &AppState) -> Vec<search::SearchEntry> {
    let index = search::build_index(state.language, &state.preferences);
    search::filter_index(&index, &state.settings_search.text)
}

fn activate_search_result(
    state: &mut AppState,
    group: SettingsGroup,
    anchor: String,
    is_group: bool,
) -> Vec<Effect> {
    let query = state.settings_search.text.clone();
    search::record_history(&mut state.settings_ui.history, &query);
    state.settings_search.text.clear();
    state.settings_search_open = false;
    state.settings_ui.search_index = 0;
    state.shell_settings_group_set(group);
    let jump = SettingsJump {
        group,
        anchor,
        kind: if is_group {
            JumpKind::Group
        } else {
            JumpKind::Row
        },
    };
    state.settings_ui.jump = Some(jump);
    persist_ui(state)
}

impl AppState {
    fn shell_settings_group_set(&mut self, group: SettingsGroup) {
        self.shell.settings_group = group;
        self.shell.active_tool = ToolId::Settings;
        self.shell.title_menu = None;
    }
}

pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::OpenSettingsGroup(group) => {
            state.shell_settings_group_set(group);
            state.settings_search.text.clear();
            state.settings_search_open = false;
            persist_ui(state)
        }
        Action::LanguagePreferenceSelected(preference) => optimistic_patch(
            state,
            PreferencesPatch {
                language: Some(preference),
                ..PreferencesPatch::default()
            },
            false,
            true,
        ),
        Action::SettingsSearchHistoryPick(value) => {
            state.settings_search = rune::TextEdit::new(value);
            state.settings_ui.search_index = 0;
            Vec::new()
        }
        Action::SettingsSearchHistoryRemove(value) => {
            search::remove_history(&mut state.settings_ui.history, &value);
            persist_ui(state)
        }
        Action::SettingsSearchHistoryClear => {
            state.settings_ui.history.clear();
            persist_ui(state)
        }
        Action::SettingsSearchActivate {
            group,
            anchor,
            is_group,
        } => activate_search_result(state, group, anchor, is_group),
        Action::SettingsSearchIndexStep(delta) => {
            let results = search_results(state);
            if !results.is_empty() {
                let len = results.len();
                let current = state.settings_ui.search_index.min(len - 1) as i64;
                let next = (current + delta as i64).rem_euclid(len as i64);
                state.settings_ui.search_index = next as usize;
            }
            Vec::new()
        }
        Action::SettingsSearchActivateSelected => {
            let results = search_results(state);
            let Some(entry) = results.get(state.settings_ui.search_index).cloned() else {
                return Vec::new();
            };
            activate_search_result(state, entry.group, entry.anchor, entry.is_group)
        }
        Action::SettingsJumpConsumed => {
            state.settings_ui.jump = None;
            Vec::new()
        }
        Action::SettingsResetGroupRequested(group) => {
            if model::group_reset_available(group) {
                state.settings_ui.reset_group_pending = Some(group);
            }
            Vec::new()
        }
        Action::SettingsResetGroupCancelled => {
            state.settings_ui.reset_group_pending = None;
            Vec::new()
        }
        Action::SettingsResetGroupConfirmed => {
            let Some(group) = state.settings_ui.reset_group_pending.take() else {
                return Vec::new();
            };
            if group == SettingsGroup::Terminal {
                let mut effects = crate::app::update::update(state, Action::TerminalWslReset);
                toast(
                    state,
                    ToastKind::Success,
                    i18n::t(state.language, "settingsResetComplete").to_string(),
                );
                effects.extend(persist_ui(state));
                return effects;
            }
            let Some(patch) = model::group_reset_patch(group) else {
                return Vec::new();
            };
            state.settings_ui.workspace_pending = None;
            state.settings_ui.workspace_inflight = None;
            let refresh_env = group == SettingsGroup::Environment;
            let effects = optimistic_patch(state, patch, refresh_env, true);
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "settingsResetComplete").to_string(),
            );
            effects
        }
        Action::SettingsResetAllOpen => {
            if matches!(state.settings_ui.reset_all_phase, ResetAllPhase::Idle) {
                state.settings_ui.reset_all_open = true;
            }
            Vec::new()
        }
        Action::SettingsResetAllClose => {
            if !matches!(
                state.settings_ui.reset_all_phase,
                ResetAllPhase::Running { .. }
            ) {
                state.settings_ui.reset_all_open = false;
                if matches!(
                    state.settings_ui.reset_all_phase,
                    ResetAllPhase::Finished(_)
                ) {
                    state.settings_ui.reset_all_phase = ResetAllPhase::Idle;
                }
            }
            Vec::new()
        }
        Action::SettingsResetAllConfirm => {
            if !state.settings_ui.reset_all_open
                || !matches!(state.settings_ui.reset_all_phase, ResetAllPhase::Idle)
            {
                return Vec::new();
            }
            let Some(step) = RESET_ALL_ORDER.iter().find(|step| step.available) else {
                let skipped = RESET_ALL_ORDER.iter().map(|step| step.target).collect();
                state.settings_ui.reset_all_phase = ResetAllPhase::Finished(ResetAllSummary {
                    done: Vec::new(),
                    failed: None,
                    error: None,
                    skipped,
                    restart_required: false,
                });
                return Vec::new();
            };
            if step.target != ResetTarget::Preferences {
                return Vec::new();
            }
            state.settings_ui.workspace_pending = None;
            state.settings_ui.workspace_inflight = None;
            let patch = model::reset_all_patch();
            match model::apply_preferences_patch(&state.preferences, &patch) {
                Ok(next) => {
                    state.settings_ui.reset_all_phase = ResetAllPhase::Running {
                        target: ResetTarget::Preferences,
                    };
                    state.settings_ui.preferences_rollback = Some(state.preferences.clone());
                    state.preferences = next;
                    sync_resolution(state);
                    state
                        .settings_ui
                        .sync_inputs_from_preferences(&state.preferences);
                    if state.base_url.is_none() {
                        state.settings_ui.preferences_rollback = None;
                        finish_reset_all_success(state);
                        return Vec::new();
                    }
                    vec![Effect::PatchPreferences {
                        patch,
                        refresh_env: false,
                    }]
                }
                Err(message) => {
                    toast(state, ToastKind::Error, message);
                    Vec::new()
                }
            }
        }
        Action::SettingsResetRow(row) => {
            let patch = model::row_reset_patch(row);
            if matches!(
                row,
                SettingsRow::MaxConcurrent
                    | SettingsRow::PriorityList
                    | SettingsRow::DeferredList
                    | SettingsRow::NaturalOrder
            ) {
                state.settings_ui.workspace_pending = None;
                state.settings_ui.workspace_inflight = None;
            }
            optimistic_patch(state, patch, false, true)
        }
        Action::SettingsLogLevelSelected(level) => optimistic_patch(
            state,
            PreferencesPatch {
                log_level: Some(level),
                ..PreferencesPatch::default()
            },
            false,
            true,
        ),
        Action::SettingsLogModeSelected { kind, mode } => {
            let patch = match kind {
                model::LogModeKind::Terminal => PreferencesPatch {
                    terminal_log_mode: Some(mode),
                    ..PreferencesPatch::default()
                },
                model::LogModeKind::Debug => PreferencesPatch {
                    debug_log_mode: Some(mode),
                    ..PreferencesPatch::default()
                },
            };
            optimistic_patch(state, patch, false, true)
        }
        Action::SettingsFontCommit(index) => {
            let draft = state
                .settings_ui
                .font_drafts
                .get(index)
                .map(|draft| draft.text.trim().to_string())
                .unwrap_or_default();
            let mut fonts = state.preferences.fonts.clone();
            match index {
                0 => fonts.ui_font = draft,
                1 => fonts.code_font = draft,
                2 => fonts.terminal_font = draft,
                _ => return Vec::new(),
            }
            optimistic_patch(
                state,
                PreferencesPatch {
                    fonts: Some(fonts),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::SettingsFontReset(index) => {
            let row = match index {
                0 => SettingsRow::FontUi,
                1 => SettingsRow::FontCode,
                2 => SettingsRow::FontTerminal,
                _ => return Vec::new(),
            };
            let patch = model::row_reset_patch(row);
            optimistic_patch(state, patch, false, true)
        }
        Action::SettingsOpenMethodSelected(method) => optimistic_patch(
            state,
            PreferencesPatch {
                link_open_method: Some(method),
                ..PreferencesPatch::default()
            },
            false,
            true,
        ),
        Action::SettingsAgentLinkInterceptToggle => {
            let next = !state.preferences.agent_link_intercept;
            optimistic_patch(
                state,
                PreferencesPatch {
                    agent_link_intercept: Some(next),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::SettingsWorkspaceMaxChanged(value) => {
            let clamped = value.clamp(
                adlo_protocol::MIN_CONCURRENT_WORKSPACES,
                adlo_protocol::MAX_CONCURRENT_WORKSPACES,
            );
            if state.preferences.max_concurrent_workspaces != clamped {
                let previous = WorkspaceValues::from_preferences(&state.preferences);
                state.preferences.max_concurrent_workspaces = clamped;
                mark_workspace_pending(state, previous);
            }
            state.settings_ui.workspace_max_input = rune::TextEdit::new(clamped.to_string());
            Vec::new()
        }
        Action::SettingsWorkspaceMaxStep(delta) => {
            let clamped = model::clamp_max_concurrent(
                state.preferences.max_concurrent_workspaces as i64 + delta as i64,
            );
            if state.preferences.max_concurrent_workspaces != clamped {
                let previous = WorkspaceValues::from_preferences(&state.preferences);
                state.preferences.max_concurrent_workspaces = clamped;
                mark_workspace_pending(state, previous);
            }
            state.settings_ui.workspace_max_input = rune::TextEdit::new(clamped.to_string());
            Vec::new()
        }
        Action::SettingsWorkspaceMove { list, id, up } => {
            let visible = visible_workspace_ids(state);
            let previous = WorkspaceValues::from_preferences(&state.preferences);
            let mut values = previous.clone();
            if model::workspace_move(&mut values, &visible, list, &id, up) {
                values.apply_to(&mut state.preferences);
                mark_workspace_pending(state, previous);
            }
            Vec::new()
        }
        Action::SettingsWorkspaceRemove { list, id } => {
            let visible = visible_workspace_ids(state);
            let previous = WorkspaceValues::from_preferences(&state.preferences);
            let mut values = previous.clone();
            if model::workspace_remove(&mut values, &visible, list, &id) {
                values.apply_to(&mut state.preferences);
                mark_workspace_pending(state, previous);
            }
            Vec::new()
        }
        Action::SettingsWorkspaceAssign { list, id } => {
            let visible = visible_workspace_ids(state);
            let previous = WorkspaceValues::from_preferences(&state.preferences);
            let mut values = previous.clone();
            if model::workspace_assign(&mut values, &visible, &id, list) {
                values.apply_to(&mut state.preferences);
                mark_workspace_pending(state, previous);
            }
            Vec::new()
        }
        Action::SettingsWorkspaceFlush => {
            let Some(pending) = state.settings_ui.workspace_pending.take() else {
                return Vec::new();
            };
            let values = WorkspaceValues::from_preferences(&state.preferences);
            state.settings_ui.workspace_inflight = Some(values.clone());
            if state.base_url.is_none() {
                state.settings_ui.workspace_inflight = None;
                return Vec::new();
            }
            if state.settings_ui.preferences_rollback.is_none() {
                let mut previous = state.preferences.clone();
                pending.previous.apply_to(&mut previous);
                state.settings_ui.preferences_rollback = Some(previous);
            }
            vec![Effect::PatchPreferences {
                patch: model::workspace_patch(&values),
                refresh_env: false,
            }]
        }
        Action::SettingsShortcutCaptureStart(id) => {
            let target = if id == "__search__" {
                state.settings_ui.shortcut_capture_previous_search =
                    state.settings_ui.shortcut_search.text.clone();
                ShortcutCaptureTarget::Search
            } else if shortcuts::command(&id).is_some() {
                ShortcutCaptureTarget::Command(id)
            } else {
                return Vec::new();
            };
            state.settings_ui.shortcut_capture = Some(ShortcutCapture {
                target,
                preview: String::new(),
            });
            state.settings_ui.shortcut_warning = None;
            Vec::new()
        }
        Action::SettingsShortcutCaptureCancel => {
            if let Some(capture) = state.settings_ui.shortcut_capture.take()
                && capture.target == ShortcutCaptureTarget::Search
            {
                let previous =
                    std::mem::take(&mut state.settings_ui.shortcut_capture_previous_search);
                state.settings_ui.shortcut_search = rune::TextEdit::new(previous);
            }
            state.settings_ui.shortcut_warning = None;
            Vec::new()
        }
        Action::SettingsShortcutCapturePreview(preview) => {
            if let Some(capture) = state.settings_ui.shortcut_capture.as_mut() {
                capture.preview = preview;
            }
            Vec::new()
        }
        Action::SettingsShortcutCaptureKey(raw) => {
            let Some(capture) = state.settings_ui.shortcut_capture.take() else {
                return Vec::new();
            };
            let binding = raw.trim().to_ascii_lowercase();
            if binding.is_empty() {
                return Vec::new();
            }
            if capture.target == ShortcutCaptureTarget::Search {
                let formatted = shortcuts::format_keybind(&binding);
                state.settings_ui.shortcut_search = rune::TextEdit::new(formatted);
                state.settings_ui.shortcut_capture_previous_search.clear();
                return Vec::new();
            }
            let ShortcutCaptureTarget::Command(id) = capture.target else {
                return Vec::new();
            };
            if binding != "none" {
                if shortcuts::is_reserved_system_keybind(&binding) {
                    let text = format_t(
                        state.language,
                        "settingsShortcutsReservedDesc",
                        &[("keybind", &shortcuts::format_keybind(&binding))],
                    );
                    state.settings_ui.shortcut_warning = Some(text.clone());
                    toast(state, ToastKind::Warning, text);
                    return Vec::new();
                }
                let conflicts = shortcuts::conflicting_commands(&state.preferences, &id, &binding);
                if !conflicts.is_empty() {
                    let titles = conflicts
                        .iter()
                        .map(|command| i18n::t(state.language, command.title_key).to_string())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let text = format_t(
                        state.language,
                        "settingsShortcutsConflictDesc",
                        &[
                            ("keybind", &shortcuts::format_keybind(&binding)),
                            ("titles", &titles),
                        ],
                    );
                    state.settings_ui.shortcut_warning = Some(text.clone());
                    toast(state, ToastKind::Warning, text);
                    return Vec::new();
                }
            }
            let mut keybinds = state.preferences.keybinds.clone();
            keybinds.insert(id, binding);
            optimistic_patch(
                state,
                PreferencesPatch {
                    keybinds: Some(keybinds),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::SettingsShortcutResetOne(id) => {
            let mut keybinds = state.preferences.keybinds.clone();
            match shortcuts::default_keybind_of(&id) {
                Some(default) => {
                    keybinds.insert(id, default.to_string());
                }
                None => {
                    keybinds.remove(&id);
                }
            }
            optimistic_patch(
                state,
                PreferencesPatch {
                    keybinds: Some(keybinds),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::SettingsShortcutResetGroup(group) => {
            let mut keybinds = state.preferences.keybinds.clone();
            for command in shortcuts::DEFAULT_COMMANDS
                .iter()
                .filter(|command| command.group == group)
            {
                match command.default_keybind {
                    Some(default) => {
                        keybinds.insert(command.id.to_string(), default.to_string());
                    }
                    None => {
                        keybinds.remove(command.id);
                    }
                }
            }
            optimistic_patch(
                state,
                PreferencesPatch {
                    keybinds: Some(keybinds),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::FetchAppInfoRequested => {
            state.app_info_loading = true;
            state.app_info_error = None;
            if state.base_url.is_none() {
                state.app_info_loading = false;
                state.app_info_error =
                    Some(i18n::t(state.language, "common.unavailable").to_string());
                return Vec::new();
            }
            vec![Effect::FetchAppInfo]
        }
        Action::AppInfoLoaded(info) => {
            state.app_info = Some(info);
            state.app_info_loading = false;
            state.app_info_error = None;
            Vec::new()
        }
        Action::AppInfoFailed(message) => {
            state.app_info_loading = false;
            state.app_info_error = Some(message);
            Vec::new()
        }
        Action::SettingsAboutDialogOpen(kind) => {
            state.shell.settings_group = SettingsGroup::About;
            state.shell.active_tool = ToolId::Settings;
            state.shell.title_menu = None;
            state.settings_ui.about_dialog = Some(kind);
            persist_ui(state)
        }
        Action::SettingsAboutDialogClose => {
            state.settings_ui.about_dialog = None;
            Vec::new()
        }
        _ => unreachable!("settings received an action outside its domain"),
    }
}
