//! Harness (DSH / OpenCode) version management actions.

use super::shared::*;
use super::*;
use crate::features::harness::{
    GroupResetRollback, HarnessKind, HarnessPageUi, HarnessPendingAction, describe_harness_error,
    is_cancelled_message,
};
use adlo_protocol::{HarnessEffectiveSource, HarnessSourceMode};

fn offline_message(state: &mut AppState, kind: HarnessKind, row: String) -> Vec<Effect> {
    let message = i18n::t(state.language, "harness.offline").to_string();
    state
        .harness
        .page_mut(kind)
        .version
        .row_errors
        .insert(row, message.clone());
    toast(state, ToastKind::Error, message);
    Vec::new()
}

fn reject_offline(state: &mut AppState, kind: HarnessKind, row: String) -> Vec<Effect> {
    offline_message(state, kind, row)
}

pub(crate) fn begin_refresh(state: &mut AppState, kind: HarnessKind) -> Vec<Effect> {
    if state.base_url.is_none() {
        let page = state.harness.page_mut(kind);
        page.version.loaded = true;
        page.version.loading = false;
        if page.version.error.is_none() {
            page.version.error = Some(i18n::t(state.language, "harness.offline").to_string());
        }
        return Vec::new();
    }
    let page = state.harness.page_mut(kind);
    page.version.load_generation = page.version.load_generation.wrapping_add(1);
    page.version.loading = true;
    page.version.error = None;
    vec![Effect::FetchHarnessSnapshot {
        kind,
        generation: page.version.load_generation,
    }]
}

pub(crate) fn ensure_loaded(state: &mut AppState, kind: HarnessKind) -> Vec<Effect> {
    {
        let page = state.harness.page(kind);
        if page.version.loading || page.version.loaded {
            return Vec::new();
        }
    }
    begin_refresh(state, kind)
}

pub(crate) fn fetch_for_group(state: &mut AppState, group: SettingsGroup) -> Vec<Effect> {
    match group {
        SettingsGroup::Dsh => ensure_loaded(state, HarnessKind::Dsh),
        SettingsGroup::Opencode => ensure_loaded(state, HarnessKind::Opencode),
        _ => Vec::new(),
    }
}

fn set_source_mode(kind: HarnessKind, page: &mut HarnessPageUi, mode: HarnessSourceMode) {
    if let Some(status) = page.source_status.as_mut() {
        status.version_source.mode = mode;
        let resolved = match mode {
            HarnessSourceMode::Auto => status.version_source.resolved_by_mode.auto,
            HarnessSourceMode::System => status.version_source.resolved_by_mode.system,
            HarnessSourceMode::Host => status.version_source.resolved_by_mode.host,
        };
        status.version_source.effective = resolved;
        match kind {
            HarnessKind::Dsh => status.config.version_source = mode,
            HarnessKind::Opencode => status.config.opencode_version_source = mode,
        }
    }
}

fn set_isolated(page: &mut HarnessPageUi, enabled: bool) {
    if let Some(status) = page.source_status.as_mut() {
        status.isolated_session_db = Some(enabled);
    }
}

fn mutation_success_text(
    language: Language,
    outcome: crate::features::harness::HarnessMutationOutcome,
    version: Option<&str>,
) -> String {
    let value = version.unwrap_or("");
    i18n::format_t(language, outcome.success_key(), &[("version", value)])
}

fn harness_url_origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() {
        return None;
    }
    Some(format!("{scheme}://{authority}"))
}

fn close_dsh_browser_tabs(state: &mut AppState, effects: &mut Vec<Effect>) {
    let previous_origin = state.dsh.last_url.as_deref().and_then(harness_url_origin);
    let ids: Vec<String> = state
        .browser
        .tabs
        .iter()
        .filter(|tab| {
            let url = tab.url.as_str();
            url.contains("127.0.0.1:3080")
                || url.contains("localhost:3080")
                || url.contains("://[::1]:3080")
                || (previous_origin.is_some() && harness_url_origin(url) == previous_origin)
        })
        .map(|tab| tab.id.clone())
        .collect();
    for id in ids {
        let (mut close_effects, _) = super::browser::close_browser_tab(state, &id);
        effects.append(&mut close_effects);
    }
}

pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::HarnessRefresh { kind } => begin_refresh(state, kind),
        Action::HarnessSnapshotLoaded {
            kind,
            generation,
            snapshot,
        } => {
            let page = state.harness.page_mut(kind);
            if generation != page.version.load_generation {
                return Vec::new();
            }
            page.apply_snapshot(snapshot);
            page.version.loaded = true;
            page.version.loading = false;
            page.version.error = None;
            if kind == HarnessKind::Dsh
                && let Some(status) = page.source_status.as_ref()
            {
                state.dsh.running = status.running.clone();
                state.dsh.starting = status.starting;
                if let Some(info) = state.dsh.running.as_ref() {
                    state.dsh.last_url = Some(info.url.clone());
                }
            }
            Vec::new()
        }
        Action::HarnessSnapshotFailed {
            kind,
            generation,
            message,
        } => {
            let page = state.harness.page_mut(kind);
            if generation != page.version.load_generation {
                return Vec::new();
            }
            page.version.loaded = true;
            page.version.loading = false;
            page.version.error = Some(message);
            Vec::new()
        }
        Action::HarnessToggleChannelMenu { kind, channel } => {
            let page = state.harness.page_mut(kind);
            page.version.open_channel = if page.version.open_channel == Some(channel) {
                None
            } else {
                Some(channel)
            };
            Vec::new()
        }
        Action::HarnessSelectChannelVersion {
            kind,
            channel,
            version,
        } => {
            let page = state.harness.page_mut(kind);
            page.version.open_channel = None;
            match channel {
                crate::features::harness::HarnessChannel::Stable => {
                    page.version.stable_choice = Some(version.clone());
                }
                crate::features::harness::HarnessChannel::Prerelease => {
                    page.version.prerelease_choice = Some(version.clone());
                }
            }
            page.version.row_errors.remove(&version);
            Vec::new()
        }
        Action::HarnessSourceModeRequested { kind, mode } => {
            let page = state.harness.page_mut(kind);
            if page.version.busy() {
                return Vec::new();
            }
            if page.source_mode() == mode {
                page.version.pending_source_mode = None;
                return Vec::new();
            }
            page.version.pending_source_mode = Some(mode);
            page.version.row_errors.remove("source");
            Vec::new()
        }
        Action::HarnessSourceModeConfirm { kind } => {
            if state.base_url.is_none() {
                return reject_offline(state, kind, "source".to_string());
            }
            let page = state.harness.page_mut(kind);
            if page.version.busy() {
                return Vec::new();
            }
            let Some(mode) = page.version.pending_source_mode.take() else {
                return Vec::new();
            };
            page.version.source_saving = true;
            page.version.row_errors.remove("source");
            vec![Effect::SetHarnessVersionSource { kind, mode }]
        }
        Action::HarnessSourceModeCancel { kind } => {
            state.harness.page_mut(kind).version.pending_source_mode = None;
            Vec::new()
        }
        Action::HarnessSourceModeApplyNext { kind } => {
            let Some(mode) = state
                .harness
                .page_mut(kind)
                .version
                .pending_source_mode
                .take()
            else {
                return Vec::new();
            };
            if kind != HarnessKind::Dsh {
                return Vec::new();
            }
            state.harness.pending_dsh_source = Some(mode);
            let effects = persist_ui(state);
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "dsh.versionSourceNextLaunchSaved"),
            );
            effects
        }
        Action::HarnessSourceModeSaved { kind, mode } => {
            let target_empty = {
                let page = state.harness.page(kind);
                page.source_status
                    .as_ref()
                    .is_some_and(|status| match mode {
                        HarnessSourceMode::Auto => {
                            status.version_source.resolved_by_mode.auto
                                == HarnessEffectiveSource::None
                        }
                        HarnessSourceMode::System => {
                            status.version_source.resolved_by_mode.system
                                == HarnessEffectiveSource::None
                        }
                        HarnessSourceMode::Host => {
                            status.version_source.resolved_by_mode.host
                                == HarnessEffectiveSource::None
                        }
                    })
            };
            {
                let page = state.harness.page_mut(kind);
                page.version.source_saving = false;
                page.version.pending_source_mode = None;
                page.version.row_errors.remove("source");
                set_source_mode(kind, page, mode);
            }
            let mut effects = Vec::new();
            if kind == HarnessKind::Dsh {
                if state.harness.pending_dsh_source == Some(mode) {
                    state.harness.pending_dsh_source = None;
                    effects.extend(persist_ui(state));
                }
                if target_empty {
                    close_dsh_browser_tabs(state, &mut effects);
                    state.dsh.running = None;
                    state.dsh.last_url = None;
                }
            }
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "harness.sourceSaved"),
            );
            effects
        }
        Action::HarnessSourceModeFailed { kind, message } => {
            let language = state.language;
            let localized = describe_harness_error(language, &message);
            let page = state.harness.page_mut(kind);
            page.version.source_saving = false;
            page.version
                .row_errors
                .insert("source".to_string(), localized.clone());
            toast(state, ToastKind::Error, localized);
            Vec::new()
        }
        Action::HarnessGroupReset { kind } => {
            if state.base_url.is_none() {
                return reject_offline(state, kind, "group".to_string());
            }
            let page = state.harness.page_mut(kind);
            if page.version.busy() {
                return Vec::new();
            }
            let source_mode = page.source_mode();
            let isolated = page
                .source_status
                .as_ref()
                .and_then(|status| status.isolated_session_db)
                .unwrap_or(false);
            page.version.group_reset_rollback = Some(GroupResetRollback {
                source_mode,
                isolated,
            });
            page.version.group_reset_busy = true;
            page.version.pending_source_mode = None;
            page.version.row_errors.remove("group");
            page.version.row_errors.remove("source");
            page.version.row_errors.remove("isolated");
            set_source_mode(kind, page, HarnessSourceMode::Auto);
            if kind == HarnessKind::Opencode {
                page.isolated_pending = None;
                set_isolated(page, false);
            }
            vec![Effect::HarnessGroupReset { kind }]
        }
        Action::HarnessGroupResetDone { kind } => {
            let page = state.harness.page_mut(kind);
            page.version.group_reset_busy = false;
            page.version.group_reset_rollback = None;
            page.version.row_errors.remove("group");
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "harness.resetDone"),
            );
            Vec::new()
        }
        Action::HarnessGroupResetFailed { kind, message } => {
            let language = state.language;
            let localized = describe_harness_error(language, &message);
            let page = state.harness.page_mut(kind);
            page.version.group_reset_busy = false;
            if let Some(rollback) = page.version.group_reset_rollback.take() {
                set_source_mode(kind, page, rollback.source_mode);
                if kind == HarnessKind::Opencode {
                    set_isolated(page, rollback.isolated);
                    page.isolated_pending = None;
                }
            }
            page.version
                .row_errors
                .insert("group".to_string(), localized.clone());
            toast(state, ToastKind::Error, localized);
            Vec::new()
        }
        Action::HarnessInstallVersion { kind, version } => {
            if state.base_url.is_none() {
                return reject_offline(state, kind, version);
            }
            let page = state.harness.page_mut(kind);
            if page.version.busy() {
                return Vec::new();
            }
            let version = version.trim().to_string();
            if version.is_empty() {
                return Vec::new();
            }
            page.version.pending = Some(HarnessPendingAction::Install);
            page.version.uninstall_armed = None;
            page.version.task = None;
            page.version.row_errors.remove(&version);
            vec![Effect::HarnessInstallVersion {
                kind,
                version,
                select: true,
            }]
        }
        Action::HarnessUpdate { kind } => {
            if state.base_url.is_none() {
                return reject_offline(state, kind, "update".to_string());
            }
            let page = state.harness.page_mut(kind);
            if page.version.busy() {
                return Vec::new();
            }
            page.version.pending = Some(HarnessPendingAction::Update);
            page.version.task = None;
            page.version.row_errors.remove("update");
            vec![Effect::HarnessUpdate { kind }]
        }
        Action::HarnessSwitchVersion { kind, version } => {
            if state.base_url.is_none() {
                return reject_offline(state, kind, version);
            }
            let page = state.harness.page_mut(kind);
            if page.version.busy() {
                return Vec::new();
            }
            let version = version.trim().to_string();
            if version.is_empty() {
                return Vec::new();
            }
            page.version.pending = Some(HarnessPendingAction::Revert);
            page.version.task = None;
            page.version.uninstall_armed = None;
            page.version.row_errors.remove(&version);
            vec![Effect::HarnessRevertVersion { kind, version }]
        }
        Action::HarnessUninstallVersion { kind, version } => {
            if state.base_url.is_none() {
                return reject_offline(state, kind, version);
            }
            let page = state.harness.page_mut(kind);
            if page.version.busy() {
                return Vec::new();
            }
            let version = version.trim().to_string();
            if version.is_empty() {
                return Vec::new();
            }
            let current = page.current_selected().map(str::to_string);
            if current.as_deref() == Some(version.as_str())
                && page.version.uninstall_armed.as_deref() != Some(version.as_str())
            {
                page.version.uninstall_armed = Some(version);
                return Vec::new();
            }
            page.version.uninstall_armed = None;
            page.version.pending = Some(HarnessPendingAction::Uninstall);
            page.version.task = None;
            page.version.row_errors.remove(&version);
            vec![Effect::HarnessUninstallVersion { kind, version }]
        }
        Action::HarnessReinstallVersion { kind, version } => {
            if state.base_url.is_none() {
                return reject_offline(state, kind, version);
            }
            let page = state.harness.page_mut(kind);
            if page.version.busy() {
                return Vec::new();
            }
            let version = version.trim().to_string();
            if version.is_empty() {
                return Vec::new();
            }
            let is_current = page.current_selected() == Some(version.as_str());
            page.version.pending = Some(HarnessPendingAction::Reinstall);
            page.version.task = None;
            page.version.uninstall_armed = None;
            page.version.row_errors.remove(&version);
            if is_current {
                vec![Effect::HarnessReinstallVersion { kind, version }]
            } else {
                vec![Effect::HarnessInstallVersion {
                    kind,
                    version,
                    select: false,
                }]
            }
        }
        Action::HarnessCancelTask { kind } => {
            if state.base_url.is_none() {
                return reject_offline(state, kind, "task".to_string());
            }
            vec![Effect::HarnessCancelTask { kind }]
        }
        Action::HarnessTaskPoll { kind } => {
            if state.base_url.is_none() {
                return Vec::new();
            }
            let page = state.harness.page(kind);
            if page.version.pending.is_some() {
                vec![Effect::FetchHarnessVersionTask { kind }]
            } else {
                Vec::new()
            }
        }
        Action::HarnessTaskLoaded { kind, task } => {
            state.harness.page_mut(kind).version.task = task;
            Vec::new()
        }
        Action::HarnessTaskFailed {
            kind: _,
            message: _,
        } => Vec::new(),
        Action::HarnessMutationSucceeded {
            kind,
            outcome,
            version,
        } => {
            let language = state.language;
            {
                let page = state.harness.page_mut(kind);
                page.version.pending = None;
                page.version.task = None;
                page.version.uninstall_armed = None;
                match outcome {
                    crate::features::harness::HarnessMutationOutcome::Update => {
                        page.version.row_errors.remove("update");
                    }
                    _ => {
                        if let Some(version) = &version {
                            page.version.row_errors.remove(version);
                        }
                    }
                }
            }
            toast(
                state,
                ToastKind::Success,
                mutation_success_text(language, outcome, version.as_deref()),
            );
            begin_refresh(state, kind)
        }
        Action::HarnessMutationFailed {
            kind,
            outcome,
            row,
            message,
        } => {
            let language = state.language;
            let localized = describe_harness_error(language, &message);
            let cancelled = is_cancelled_message(&message);
            {
                let page = state.harness.page_mut(kind);
                page.version.pending = None;
                page.version.task = None;
                page.version.uninstall_armed = None;
                let row_key = match outcome {
                    crate::features::harness::HarnessMutationOutcome::Update => {
                        "update".to_string()
                    }
                    _ => row,
                };
                page.version.row_errors.insert(row_key, localized.clone());
            }
            if cancelled {
                toast(state, ToastKind::Warning, localized);
            } else {
                toast(state, ToastKind::Error, localized);
            }
            Vec::new()
        }
        Action::HarnessCancelAcknowledged { kind: _ } => {
            toast(
                state,
                ToastKind::Info,
                i18n::t(state.language, "harness.cancelRequested"),
            );
            Vec::new()
        }
        Action::HarnessCancelFailed { kind, message } => {
            let language = state.language;
            let localized = describe_harness_error(language, &message);
            state
                .harness
                .page_mut(kind)
                .version
                .row_errors
                .insert("task".to_string(), localized.clone());
            toast(state, ToastKind::Error, localized);
            Vec::new()
        }
        Action::HarnessSetIsolatedSessionDb { enabled } => {
            if state.base_url.is_none() {
                return reject_offline(state, HarnessKind::Opencode, "isolated".to_string());
            }
            let page = state.harness.page_mut(HarnessKind::Opencode);
            if page.version.busy() || page.isolated_pending.is_some() {
                return Vec::new();
            }
            let rollback = page
                .source_status
                .as_ref()
                .and_then(|status| status.isolated_session_db)
                .unwrap_or(false);
            page.isolated_rollback = Some(rollback);
            page.isolated_pending = Some(enabled);
            page.version.row_errors.remove("isolated");
            set_isolated(page, enabled);
            vec![Effect::SetHarnessIsolatedSessionDb { enabled }]
        }
        Action::HarnessIsolatedSaved { enabled } => {
            let page = state.harness.page_mut(HarnessKind::Opencode);
            page.isolated_pending = None;
            page.isolated_rollback = None;
            page.version.row_errors.remove("isolated");
            set_isolated(page, enabled);
            Vec::new()
        }
        Action::HarnessIsolatedFailed { message } => {
            let language = state.language;
            let localized = describe_harness_error(language, &message);
            {
                let page = state.harness.page_mut(HarnessKind::Opencode);
                page.isolated_pending = None;
                if let Some(rollback) = page.isolated_rollback.take() {
                    set_isolated(page, rollback);
                }
                page.version
                    .row_errors
                    .insert("isolated".to_string(), localized.clone());
            }
            toast(state, ToastKind::Error, localized);
            Vec::new()
        }
        _ => unreachable!("harness received an action outside its domain"),
    }
}

#[allow(dead_code)]
fn _effective_marker(_: HarnessEffectiveSource) {}
