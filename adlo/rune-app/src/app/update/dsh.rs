//! DSH runtime actions: open/restart effects, port-conflict and restart
//! confirmation dialogs, running-state polling and center-browser opening.

use super::shared::*;
use super::*;
use crate::features::harness::HarnessKind;
use adlo_protocol::{
    DshOpenResponse, DshOpenStatus, DshRunningResponse, HarnessEffectiveSource, HarnessRunningInfo,
};

fn dsh_busy(state: &AppState) -> bool {
    state.harness.dsh.version.busy() || state.dsh.opening || state.dsh.restarting
}

fn dsh_known_unavailable(state: &AppState) -> bool {
    state
        .harness
        .dsh
        .source_status
        .as_ref()
        .is_some_and(|status| status.version_source.effective == HarnessEffectiveSource::None)
}

fn url_port(url: &str) -> u16 {
    let authority = url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(url)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    authority
        .rsplit_once(':')
        .and_then(|(_, port)| port.parse::<u16>().ok())
        .unwrap_or(3080)
}

fn url_origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() {
        return None;
    }
    Some(format!("{scheme}://{authority}"))
}

fn sync_runtime_into_harness(state: &mut AppState) {
    let running = state.dsh.running.clone();
    let starting = state.dsh.starting;
    if let Some(status) = state
        .harness
        .page_mut(HarnessKind::Dsh)
        .source_status
        .as_mut()
    {
        let version_source = &mut status.version_source;
        version_source.effective = if running.is_some() {
            HarnessEffectiveSource::Running
        } else {
            match version_source.mode {
                adlo_protocol::HarnessSourceMode::Auto => version_source.resolved_by_mode.auto,
                adlo_protocol::HarnessSourceMode::System => version_source.resolved_by_mode.system,
                adlo_protocol::HarnessSourceMode::Host => version_source.resolved_by_mode.host,
            }
        };
        status.running = running;
        status.starting = starting;
    }
}

fn running_from_url(url: &str) -> HarnessRunningInfo {
    HarnessRunningInfo {
        url: url.to_string(),
        port: url_port(url),
        managed: true,
        version: None,
        source: "host".to_string(),
    }
}

fn localized_open_error(language: Language, message: &str) -> (ToastKind, String) {
    let lower = message.to_ascii_lowercase();
    if lower.contains("no dsh source") || lower.contains("not found") || lower.contains("not_found")
    {
        return (
            ToastKind::Warning,
            i18n::t(language, "dsh.openNoVersion").to_string(),
        );
    }
    let detail = message.trim();
    let text = if detail.is_empty() {
        i18n::t(language, "dsh.openFailed").to_string()
    } else {
        format!("{}: {detail}", i18n::t(language, "dsh.openFailed"))
    };
    (ToastKind::Warning, text)
}

fn begin_open(state: &mut AppState, force: bool) -> Vec<Effect> {
    state.dsh.opening = true;
    state.dsh.error = None;
    state.dsh.open_generation = state.dsh.open_generation.wrapping_add(1);
    vec![Effect::DshOpen {
        force,
        generation: state.dsh.open_generation,
    }]
}

fn open_succeeded(state: &mut AppState, url: String) -> Vec<Effect> {
    state.dsh.opening = false;
    state.dsh.error = None;
    state.dsh.starting = false;
    state.dsh.last_url = Some(url.clone());
    state.dsh.running = Some(running_from_url(&url));
    state.dsh.next_poll_at = None;
    sync_runtime_into_harness(state);
    super::browser::center_open_browser_url(state, Some(url))
}

fn restart_navigates_existing_tabs(state: &mut AppState, url: &str, effects: &mut Vec<Effect>) {
    let Some(target_origin) = url_origin(url) else {
        return;
    };
    let old_origin = state.dsh.last_url.as_deref().and_then(url_origin);
    let ids: Vec<String> = state
        .browser
        .tabs
        .iter()
        .filter(|tab| {
            url_origin(&tab.url).is_some_and(|origin| {
                origin == target_origin || old_origin.as_deref() == Some(origin.as_str())
            })
        })
        .map(|tab| tab.id.clone())
        .collect();
    for id in ids {
        if state.browser.connected {
            state.browser.address_synced_url = url.to_string();
        }
        effects.push(Effect::BrowserNavigate {
            tab_id: id,
            url: url.to_string(),
        });
    }
}

pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::DshOpenRequested => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "harness.offline").to_string();
                state.dsh.error = Some(message.clone());
                toast(state, ToastKind::Warning, message);
                return Vec::new();
            }
            if dsh_busy(state) {
                toast(
                    state,
                    ToastKind::Warning,
                    i18n::t(state.language, "dsh.versionBusyRetry"),
                );
                return Vec::new();
            }
            if dsh_known_unavailable(state) {
                let message = i18n::t(state.language, "dsh.openNoVersion").to_string();
                state.dsh.error = Some(message.clone());
                toast(state, ToastKind::Warning, message);
                return Vec::new();
            }
            state.dsh.port_occupant = None;
            begin_open(state, false)
        }
        Action::DshOpenLoaded {
            generation,
            response,
        } => {
            if generation != state.dsh.open_generation {
                return Vec::new();
            }
            match response {
                DshOpenResponse {
                    status: DshOpenStatus::Opened,
                    url: Some(url),
                    ..
                } => open_succeeded(state, url),
                DshOpenResponse {
                    status: DshOpenStatus::Opened,
                    url: None,
                    ..
                } => {
                    state.dsh.opening = false;
                    let message = i18n::t(state.language, "dsh.openFailed").to_string();
                    state.dsh.error = Some(message.clone());
                    toast(state, ToastKind::Warning, message);
                    Vec::new()
                }
                DshOpenResponse {
                    status: DshOpenStatus::PortOccupied,
                    occupant: Some(info),
                    ..
                } => {
                    if info.processes.is_empty() {
                        state.dsh.opening = false;
                        state.dsh.port_occupant = None;
                        let message =
                            i18n::t(state.language, "dsh.portConflictUnidentified").to_string();
                        state.dsh.error = Some(message.clone());
                        toast(state, ToastKind::Warning, message);
                    } else {
                        state.dsh.port_occupant = Some(info);
                        state.dsh.opening = true;
                    }
                    Vec::new()
                }
                DshOpenResponse {
                    status: DshOpenStatus::PortOccupied,
                    occupant: None,
                    ..
                } => {
                    state.dsh.opening = false;
                    let message =
                        i18n::t(state.language, "dsh.portConflictUnidentified").to_string();
                    state.dsh.error = Some(message.clone());
                    toast(state, ToastKind::Warning, message);
                    Vec::new()
                }
            }
        }
        Action::DshOpenFailed {
            generation,
            message,
        } => {
            if generation != state.dsh.open_generation {
                return Vec::new();
            }
            state.dsh.opening = false;
            let (kind, text) = localized_open_error(state.language, &message);
            state.dsh.error = Some(text.clone());
            toast(state, kind, text);
            state.dsh.next_poll_at = None;
            Vec::new()
        }
        Action::DshPortConflictConfirm => {
            if state.dsh.port_occupant.take().is_none() {
                return Vec::new();
            }
            begin_open(state, true)
        }
        Action::DshPortConflictCancel => {
            state.dsh.port_occupant = None;
            state.dsh.opening = false;
            Vec::new()
        }
        Action::DshRestartRequested { from_launcher } => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "harness.offline").to_string();
                state.dsh.error = Some(message.clone());
                toast(state, ToastKind::Warning, message);
                return Vec::new();
            }
            if dsh_busy(state) {
                toast(
                    state,
                    ToastKind::Warning,
                    i18n::t(state.language, "dsh.versionBusyRetry"),
                );
                return Vec::new();
            }
            if from_launcher && dsh_known_unavailable(state) {
                let message = i18n::t(state.language, "dsh.openNoVersion").to_string();
                state.dsh.error = Some(message.clone());
                toast(state, ToastKind::Warning, message);
                return Vec::new();
            }
            state.dsh.restart_confirm_open = true;
            state.dsh.error = None;
            Vec::new()
        }
        Action::DshRestartConfirm => {
            if state.dsh.restarting || !state.dsh.restart_confirm_open {
                return Vec::new();
            }
            state.dsh.restarting = true;
            state.dsh.error = None;
            state.dsh.restart_generation = state.dsh.restart_generation.wrapping_add(1);
            vec![Effect::DshRestart {
                force: false,
                generation: state.dsh.restart_generation,
            }]
        }
        Action::DshRestartCancel => {
            if state.dsh.restarting {
                return Vec::new();
            }
            state.dsh.restart_confirm_open = false;
            Vec::new()
        }
        Action::DshRestartLoaded {
            generation,
            response,
        } => {
            if generation != state.dsh.restart_generation {
                return Vec::new();
            }
            state.dsh.restarting = false;
            state.dsh.restart_confirm_open = false;
            state.dsh.next_poll_at = None;
            if !response.restarted {
                let message = i18n::t(state.language, "dsh.openNoVersion").to_string();
                state.dsh.error = Some(message.clone());
                toast(state, ToastKind::Warning, message);
                return Vec::new();
            }
            let mut effects = Vec::new();
            if let Some(url) = response.url.as_deref() {
                restart_navigates_existing_tabs(state, url, &mut effects);
                state.dsh.last_url = Some(url.to_string());
                state.dsh.running = Some(running_from_url(url));
                state.dsh.starting = false;
                sync_runtime_into_harness(state);
            }
            state.dsh.error = None;
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "dsh.restartSuccess"),
            );
            effects
        }
        Action::DshRestartFailed {
            generation,
            message,
        } => {
            if generation != state.dsh.restart_generation {
                return Vec::new();
            }
            state.dsh.restarting = false;
            state.dsh.restart_confirm_open = false;
            let detail = message.trim();
            let text = if detail.is_empty() {
                i18n::t(state.language, "dsh.restartManualFailed").to_string()
            } else {
                format!(
                    "{}: {detail}",
                    i18n::t(state.language, "dsh.restartManualFailed")
                )
            };
            state.dsh.error = Some(text.clone());
            toast(state, ToastKind::Error, text);
            state.dsh.next_poll_at = None;
            Vec::new()
        }
        Action::DshPoll => {
            if state.base_url.is_none() || state.dsh.loading {
                return Vec::new();
            }
            state.dsh.loading = true;
            state.dsh.poll_generation = state.dsh.poll_generation.wrapping_add(1);
            vec![Effect::FetchDshRunning {
                generation: state.dsh.poll_generation,
            }]
        }
        Action::DshRunningLoaded {
            generation,
            response,
        } => {
            if generation != state.dsh.poll_generation {
                return Vec::new();
            }
            let DshRunningResponse {
                running,
                starting,
                url,
            } = response;
            state.dsh.loading = false;
            state.dsh.loaded = true;
            state.dsh.running = running;
            state.dsh.starting = starting;
            if let Some(url) = url {
                state.dsh.last_url = Some(url);
            } else if let Some(info) = state.dsh.running.as_ref() {
                state.dsh.last_url = Some(info.url.clone());
            }
            sync_runtime_into_harness(state);
            Vec::new()
        }
        Action::DshRunningFailed { generation } => {
            if generation == state.dsh.poll_generation {
                state.dsh.loading = false;
            }
            Vec::new()
        }
        _ => unreachable!("dsh received an action outside its domain"),
    }
}
