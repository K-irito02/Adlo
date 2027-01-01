//! terminal WSL profile and group menu actions

use super::super::shared::*;
use super::super::*;
use super::create::{
    begin_terminal_create_target_with_shell, commit_terminal_create_with_shell,
    restart_terminal_session_now,
};

pub(crate) fn cancel_wsl_probe(state: &mut AppState) {
    state.terminal.wsl_probe = None;
    state.terminal.wsl_probe_serial = state.terminal.wsl_probe_serial.wrapping_add(1);
}

pub(crate) fn start_wsl_probe(
    state: &mut AppState,
    name: &str,
    context: WslProbeContext,
    intent: WslProbeIntent,
) -> Vec<Effect> {
    if state.base_url.is_none() {
        toast(
            state,
            ToastKind::Error,
            i18n::t(state.language, "terminal.wsl.probeFailed").to_string(),
        );
        return Vec::new();
    }
    state.terminal.wsl_probe_serial = state.terminal.wsl_probe_serial.wrapping_add(1);
    let request_id = state.terminal.wsl_probe_serial;
    state.terminal.wsl_probe = Some(WslProbePending {
        request_id,
        profile: format!("wsl:{name}"),
        name: name.to_string(),
        context,
        intent,
    });
    vec![Effect::TerminalWslProbe {
        request_id,
        name: name.to_string(),
    }]
}

pub(crate) fn report_wsl_missing(
    state: &mut AppState,
    name: &str,
    context: WslProbeContext,
) -> Vec<Effect> {
    let status = state
        .terminal
        .wsl_entry(name)
        .map(|entry| entry.status)
        .filter(|status| *status != WslProfileStatus::Active)
        .unwrap_or(match context {
            WslProbeContext::Select => WslProfileStatus::Deleted,
            WslProbeContext::Open => WslProfileStatus::Invalid,
        });
    state.terminal.mark_wsl_profile_unavailable(name, status);
    let language = state.language;
    let reason = i18n::t(
        language,
        match status {
            WslProfileStatus::Deleted => "terminal.wsl.reasonDeleted",
            _ => "terminal.wsl.reasonInvalid",
        },
    );
    let (title_key, detail_key) = match context {
        WslProbeContext::Select => (
            "terminal.wsl.selectGoneTitle",
            "terminal.wsl.selectGoneDetail",
        ),
        WslProbeContext::Open => ("terminal.wsl.openGoneTitle", "terminal.wsl.openGoneDetail"),
    };
    let title = i18n::format_t(language, title_key, &[("name", name), ("reason", reason)]);
    let detail = i18n::format_t(language, detail_key, &[("name", name), ("reason", reason)]);
    toast(state, ToastKind::Warning, format!("{title}\n{detail}"));
    persist_ui(state)
}

pub(crate) fn apply_group_default_profile(
    state: &mut AppState,
    workspace_id: Option<&str>,
    shell: &str,
) -> Vec<Effect> {
    if let Some(id) = workspace_id {
        if crate::features::terminal::view::workspace_by_id(state, id).is_none() {
            return Vec::new();
        }
    }
    if !state.terminal.profile_available(shell) {
        return Vec::new();
    }
    match workspace_id {
        Some(id) => {
            state
                .terminal
                .workspace_default_profiles
                .insert(id.to_string(), shell.to_string());
        }
        None => state.terminal.default_terminal_profile = Some(shell.to_string()),
    }
    state.terminal.close_group_menu();
    persist_ui(state)
}

pub(crate) fn handle_wsl_probe_result(
    state: &mut AppState,
    request_id: u64,
    name: &str,
    result: Result<WslDetectionResult, String>,
) -> Vec<Effect> {
    let pending = state.terminal.wsl_probe.as_ref();
    if pending.is_none_or(|pending| pending.request_id != request_id || pending.name != name) {
        return Vec::new();
    }
    let Some(pending) = state.terminal.wsl_probe.take() else {
        return Vec::new();
    };
    let language = state.language;
    let result = match result {
        Ok(result) => result,
        Err(_) => {
            toast(
                state,
                ToastKind::Error,
                i18n::t(language, "terminal.wsl.probeFailed").to_string(),
            );
            return Vec::new();
        }
    };
    if !result.supported {
        toast(
            state,
            ToastKind::Error,
            i18n::t(language, "terminal.wsl.probeFailed").to_string(),
        );
        return Vec::new();
    }
    if !state.terminal.wsl_entry_is_active(name) {
        return Vec::new();
    }
    if !result.distros.iter().any(|distro| distro.name == name) {
        return report_wsl_missing(state, name, pending.context);
    }
    match pending.intent {
        WslProbeIntent::SelectPreferred { shell } => {
            if !state.terminal.profile_available(&shell) {
                return Vec::new();
            }
            state.terminal.preferred_shell = Some(shell);
            state.terminal.selector_menu_open = false;
            persist_ui(state)
        }
        WslProbeIntent::SelectCenterPreferred { shell } => {
            if !state.terminal.profile_available(&shell) {
                return Vec::new();
            }
            state.terminal.center_terminal_profile = Some(shell);
            state.terminal.selector_menu_open = false;
            persist_ui(state)
        }
        WslProbeIntent::Create {
            workspace_id,
            fallback_current,
            shell,
            center,
        } => {
            if state.terminal.creating {
                return Vec::new();
            }
            commit_terminal_create_with_shell(
                state,
                workspace_id.as_deref(),
                fallback_current,
                shell,
                center,
            )
        }
        WslProbeIntent::SetDefaultProfile {
            workspace_id,
            shell,
        } => apply_group_default_profile(state, workspace_id.as_deref(), &shell),
        WslProbeIntent::Restart { session_id, center } => {
            restart_terminal_session_now(state, &session_id, center)
        }
    }
}

pub(crate) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::TerminalWslDetectRequested => {
            if state.terminal.wsl_detecting {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.terminal.wsl_detecting = false;
                state.terminal.wsl_detection_failed = true;
                state.terminal.wsl_detection_error =
                    Some(i18n::t(state.language, "workspace.offline").to_string());
                toast(
                    state,
                    ToastKind::Error,
                    i18n::t(state.language, "terminal.wsl.detectErrorToast").to_string(),
                );
                return Vec::new();
            }
            state.terminal.wsl_detection_generation =
                state.terminal.wsl_detection_generation.wrapping_add(1);
            state.terminal.wsl_detecting = true;
            state.terminal.wsl_detection_failed = false;
            state.terminal.wsl_detection_error = None;
            vec![Effect::TerminalWslDetect {
                generation: state.terminal.wsl_detection_generation,
            }]
        }
        Action::TerminalWslDetected { generation, result } => {
            if !state.terminal.wsl_detecting
                || generation != state.terminal.wsl_detection_generation
            {
                return Vec::new();
            }
            state.terminal.wsl_detecting = false;
            state.terminal.wsl_detection_failed = false;
            state.terminal.wsl_detection_error = None;
            if result.supported {
                state
                    .terminal
                    .reconcile_wsl_after_detection(&result.distros);
            }
            let language = state.language;
            if !result.supported {
                toast(
                    state,
                    ToastKind::Warning,
                    i18n::t(language, "terminal.wsl.detectUnsupportedToast").to_string(),
                );
            } else if result.distros.is_empty() {
                toast(
                    state,
                    ToastKind::Warning,
                    i18n::t(language, "terminal.wsl.detectEmptyToast").to_string(),
                );
            } else {
                let count = result.distros.len().to_string();
                toast(
                    state,
                    ToastKind::Success,
                    i18n::format_t(
                        language,
                        "terminal.wsl.detectFoundToast",
                        &[("count", &count)],
                    ),
                );
            }
            state.terminal.wsl_detection_result = Some(result);
            persist_ui(state)
        }
        Action::TerminalWslDetectFailed {
            generation,
            message,
        } => {
            if !state.terminal.wsl_detecting
                || generation != state.terminal.wsl_detection_generation
            {
                return Vec::new();
            }
            state.terminal.wsl_detecting = false;
            state.terminal.wsl_detection_failed = true;
            state.terminal.wsl_detection_error = Some(message);
            toast(
                state,
                ToastKind::Error,
                i18n::t(state.language, "terminal.wsl.detectErrorToast").to_string(),
            );
            Vec::new()
        }
        Action::TerminalWslProbeLoaded {
            request_id,
            name,
            result,
        } => handle_wsl_probe_result(state, request_id, &name, Ok(result)),
        Action::TerminalWslProbeFailed {
            request_id,
            message,
        } => {
            let name = state
                .terminal
                .wsl_probe
                .as_ref()
                .filter(|pending| pending.request_id == request_id)
                .map(|pending| pending.name.clone())
                .unwrap_or_default();
            handle_wsl_probe_result(state, request_id, &name, Err(message))
        }
        Action::TerminalWslToggleInjected { name, version } => {
            let was_injected = state
                .terminal
                .wsl_entry(&name)
                .is_some_and(|entry| entry.status == WslProfileStatus::Active && entry.in_menus);
            state
                .terminal
                .set_wsl_profile_injected(&name, version, !was_injected);
            if was_injected
                && state
                    .terminal
                    .wsl_probe
                    .as_ref()
                    .is_some_and(|pending| pending.name == name)
            {
                cancel_wsl_probe(state);
            }
            persist_ui(state)
        }
        Action::TerminalWslRemoveInjected(name) => {
            state.terminal.remove_wsl_profile(&name);
            if state
                .terminal
                .wsl_probe
                .as_ref()
                .is_some_and(|pending| pending.name == name)
            {
                cancel_wsl_probe(state);
            }
            persist_ui(state)
        }
        Action::TerminalWslReset => {
            state.terminal.reset_wsl_group();
            persist_ui(state)
        }
        Action::TerminalScreenFocus {
            key,
            focused,
            clock,
        } => {
            if focused {
                state.terminal.cursor_focus = Some(key);
                state.terminal.cursor_blink_epoch = clock;
                state.terminal.cursor_blink_hidden = false;
            } else if state.terminal.cursor_focus.as_deref() == Some(key.as_str()) {
                state.terminal.cursor_focus = None;
            }
            Vec::new()
        }
        Action::TerminalToggleGroup(group) => {
            finish_terminal_rename(state, true);
            state.terminal.close_group_menu();
            if !state.terminal.collapsed_groups.remove(&group) {
                state.terminal.collapsed_groups.insert(group);
            }
            persist_ui(state)
        }
        Action::TerminalClickGroupHeader {
            group,
            workspace_id,
        } => {
            finish_terminal_rename(state, true);
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.close_more_menu();
            state.terminal.selector_menu_open = false;
            state.terminal.navigator_active_workspace = Some(workspace_id.unwrap_or_else(|| {
                crate::features::terminal::TERMINAL_INDEPENDENT_GROUP_ID.into()
            }));
            if !state.terminal.collapsed_groups.remove(&group) {
                state.terminal.collapsed_groups.insert(group);
            }
            persist_ui(state)
        }
        Action::TerminalClearNavigatorActiveWorkspace => {
            if state.terminal.navigator_active_workspace.take().is_some() {
                persist_ui(state)
            } else {
                Vec::new()
            }
        }
        Action::TerminalNewSessionInGroup(workspace_id) => match workspace_id {
            Some(id) => {
                let Some(name) = state
                    .files
                    .workspaces
                    .iter()
                    .find(|workspace| workspace.id == id)
                    .map(|workspace| workspace.name.clone())
                else {
                    return Vec::new();
                };
                finish_terminal_rename(state, true);
                state.terminal.preferred_workspace = Some(id.clone());
                state.terminal.collapsed_groups.remove(&name);
                let shell = state.terminal.effective_group_profile(Some(&id));
                let mut effects = begin_terminal_create_target_with_shell(
                    state,
                    Some(&id),
                    false,
                    Some(shell),
                    false,
                );
                effects.extend(persist_ui(state));
                effects
            }
            None => {
                finish_terminal_rename(state, true);
                let default_group =
                    i18n::t(state.language, "terminal.defaultDirectory").to_string();
                state.terminal.collapsed_groups.remove(&default_group);
                let shell = state.terminal.effective_group_profile(None);
                begin_terminal_create_target_with_shell(state, None, false, Some(shell), false)
            }
        },
        Action::TerminalOpenGroupMenu {
            group,
            workspace_id,
            anchor,
        } => {
            finish_terminal_rename(state, true);
            if workspace_id.as_ref().is_some_and(|id| {
                crate::features::terminal::view::workspace_by_id(state, id).is_none()
            }) {
                return Vec::new();
            }
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.group_menu = Some(TerminalGroupMenu {
                group,
                workspace_id,
                anchor,
                pointer: None,
                default_submenu_open: false,
                default_submenu_hide_at: None,
            });
            Vec::new()
        }
        Action::TerminalOpenGroupContextMenu {
            group,
            workspace_id,
            x,
            y,
        } => {
            finish_terminal_rename(state, true);
            if workspace_id.as_ref().is_some_and(|id| {
                crate::features::terminal::view::workspace_by_id(state, id).is_none()
            }) {
                return Vec::new();
            }
            state.terminal.selector_menu_open = false;
            state.terminal.close_more_menu();
            state.terminal.close_group_menu();
            state.terminal.close_tab_menu();
            state.terminal.group_menu = Some(TerminalGroupMenu {
                group,
                workspace_id,
                anchor: String::new(),
                pointer: Some((x, y)),
                default_submenu_open: false,
                default_submenu_hide_at: None,
            });
            Vec::new()
        }
        Action::TerminalCloseGroupMenu => {
            state.terminal.close_group_menu();
            Vec::new()
        }
        Action::TerminalGroupMenuDefaultHover(open) => {
            if let Some(menu) = state.terminal.group_menu.as_mut() {
                menu.default_submenu_open = open;
                menu.default_submenu_hide_at = None;
            }
            Vec::new()
        }
        Action::TerminalGroupMenuDefaultLeave { due } => {
            if let Some(menu) = state.terminal.group_menu.as_mut()
                && menu.default_submenu_open
            {
                menu.default_submenu_hide_at = Some(due);
            }
            Vec::new()
        }
        Action::TerminalGroupMenuDefaultHideDue { clock } => {
            if let Some(menu) = state.terminal.group_menu.as_mut()
                && menu.default_submenu_open
                && menu.default_submenu_hide_at.is_some_and(|due| clock >= due)
            {
                menu.default_submenu_open = false;
                menu.default_submenu_hide_at = None;
            }
            Vec::new()
        }
        Action::TerminalSelectGroupDefaultProfile {
            workspace_id,
            profile,
        } => {
            if !state.terminal.profile_available(&profile) {
                return Vec::new();
            }
            if workspace_id.as_ref().is_some_and(|id| {
                crate::features::terminal::view::workspace_by_id(state, id).is_none()
            }) {
                return Vec::new();
            }
            finish_terminal_rename(state, true);
            state.terminal.close_group_menu();
            if let Some(name) = wsl_distro_name(&profile).map(str::to_owned) {
                if !state.terminal.wsl_entry_is_active(&name) {
                    return report_wsl_missing(state, &name, WslProbeContext::Select);
                }
                return start_wsl_probe(
                    state,
                    &name,
                    WslProbeContext::Select,
                    WslProbeIntent::SetDefaultProfile {
                        workspace_id,
                        shell: profile,
                    },
                );
            }
            cancel_wsl_probe(state);
            apply_group_default_profile(state, workspace_id.as_deref(), &profile)
        }
        Action::TerminalCloseGroup(workspace_id) => {
            finish_terminal_rename(state, true);
            state.terminal.close_group_menu();
            let group_name = match workspace_id.as_deref() {
                Some(id) => {
                    let Some(name) = crate::features::terminal::view::workspace_by_id(state, id)
                        .map(|workspace| workspace.name.clone())
                    else {
                        return Vec::new();
                    };
                    Some(name)
                }
                None => None,
            };
            let ids: Vec<String> = state
                .terminal
                .sessions
                .iter()
                .filter(|session| {
                    if state.terminal.is_center_session(&session.session_id) {
                        return false;
                    }
                    let name = crate::features::terminal::view::workspace_name_for_cwd(
                        state,
                        &session.cwd,
                    );
                    match group_name.as_deref() {
                        Some(group) => name.as_deref() == Some(group),
                        None => name.is_none(),
                    }
                })
                .map(|session| session.session_id.clone())
                .collect();
            let mut effects = Vec::new();
            for session_id in ids {
                effects.extend(update(state, Action::TerminalCloseSession(session_id)));
            }
            effects
        }
        _ => unreachable!("terminal/wsl received an action outside its domain"),
    }
}
