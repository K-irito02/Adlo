#![allow(clippy::redundant_closure_call, unreachable_patterns)]
use super::*;

// Mechanical partition of reduce() match arms; behavior is unchanged.
pub(super) fn reduce_part5(
    state: &mut AppState,
    action: Option<Action>,
) -> (Vec<Effect>, Option<Action>) {
    let Some(action) = action else {
        return (Vec::new(), None);
    };
    match action {
        Action::BrowserPortRenameSubmit => (
            (|| -> Vec<Effect> {
                let Some(rename) = state.browser.port_rename.take() else {
                    return Vec::new();
                };
                if landing::rename_local_port(
                    &mut state.browser.landing,
                    &rename.id,
                    &rename.label.text,
                ) {
                    persist_ui(state)
                } else {
                    Vec::new()
                }
            })(),
            None,
        ),
        Action::BrowserPortDetailsOpen(port) => (
            (|| -> Vec<Effect> {
                state.browser.port_details_open = Some(port);
                begin_port_details_request(state, port, false)
            })(),
            None,
        ),
        Action::BrowserPortDetailsClose => (
            (|| -> Vec<Effect> {
                state.browser.port_details_open = None;
                state.browser.port_details_pending = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserPortDetailsLoaded {
            port,
            generation,
            details,
        } => (
            (|| -> Vec<Effect> {
                let Some(pending) = state.browser.port_details_pending.clone() else {
                    return Vec::new();
                };
                if pending.port != port || pending.generation != generation {
                    return Vec::new();
                }
                state.browser.port_details_pending = None;
                state.browser.port_details.insert(port, details);
                state.browser.port_details_errors.remove(&port);
                if pending.copy_pid {
                    return copy_pid_effect(state, port);
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserPortDetailsFailed {
            port,
            generation,
            message,
        } => (
            (|| -> Vec<Effect> {
                let Some(pending) = state.browser.port_details_pending.clone() else {
                    return Vec::new();
                };
                if pending.port != port || pending.generation != generation {
                    return Vec::new();
                }
                state.browser.port_details_pending = None;
                state
                    .browser
                    .port_details_errors
                    .insert(port, message.clone());
                if pending.copy_pid {
                    state.browser.copy_notice = Some(message.clone());
                    toast(state, ToastKind::Warning, message);
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserCopyPortPid(port) => {
            ((|| -> Vec<Effect> { copy_pid_effect(state, port) })(), None)
        }
        Action::BrowserCopyFailed(message) => (
            (|| -> Vec<Effect> {
                state.browser.copy_notice = Some(message.clone());
                toast(state, ToastKind::Warning, message);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserPortConfigOpen => (
            (|| -> Vec<Effect> {
                state
                    .browser
                    .port_config_dialog
                    .open(&state.browser.landing.configured_ports);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserPortConfigClose => (
            (|| -> Vec<Effect> {
                state.browser.port_config_dialog.close();
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserPortConfigAdd => (
            (|| -> Vec<Effect> {
                state.browser.port_config_dialog.add_input();
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserPortConfigRemove(port) => (
            (|| -> Vec<Effect> {
                state.browser.port_config_dialog.remove(port);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserPortConfigReset => (
            (|| -> Vec<Effect> {
                state
                    .browser
                    .port_config_dialog
                    .reset(&adlo_protocol::default_browser_configured_ports());
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserPortConfigApply => (
            (|| -> Vec<Effect> {
                let draft = state.browser.port_config_dialog.draft.clone();
                state.browser.landing.configured_ports = draft;
                state.browser.port_config_dialog.close();
                persist_ui(state)
            })(),
            None,
        ),
        Action::BrowserBackgroundDialogOpen => (
            (|| -> Vec<Effect> {
                state.browser.background_dialog_open = true;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBackgroundDialogClose => (
            (|| -> Vec<Effect> {
                state.browser.background_dialog_open = false;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBackgroundPicked { path } => (
            (|| -> Vec<Effect> {
                let Some(path) = landing::pick_background(&mut state.browser.landing, &path) else {
                    state.browser.background_error =
                        Some(i18n::t(state.language, "browser.bgPickFailed").to_string());
                    return Vec::new();
                };
                state.browser.background_pixels = None;
                state.browser.background_loaded_path = None;
                state.browser.background_error = None;
                state.browser.background_loading = false;
                let _ = path;
                let mut effects = persist_ui(state);
                effects.extend(request_background_load_if_needed(state, true));
                effects
            })(),
            None,
        ),
        Action::BrowserBackgroundLoaded {
            path,
            generation,
            bytes,
        } => (
            (|| -> Vec<Effect> {
                if generation != state.browser.background_generation
                    || state.browser.landing.background.mode
                        != adlo_protocol::BrowserBackgroundMode::Image
                    || state.browser.landing.background.asset_path.as_deref() != Some(path.as_str())
                {
                    return Vec::new();
                }
                state.browser.background_loading = false;
                match decode_pixels(&bytes) {
                    Some(pixels) => {
                        state.browser.background_pixels = Some(pixels);
                        state.browser.background_loaded_path = Some(path);
                        state.browser.background_error = None;
                    }
                    None => {
                        state.browser.background_pixels = None;
                        state.browser.background_loaded_path = None;
                        state.browser.background_error =
                            Some(i18n::t(state.language, "browser.bgDecodeFailed").to_string());
                    }
                }
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBackgroundFailed {
            path,
            generation,
            message,
        } => (
            (|| -> Vec<Effect> {
                if generation != state.browser.background_generation
                    || state.browser.landing.background.asset_path.as_deref() != Some(path.as_str())
                {
                    return Vec::new();
                }
                state.browser.background_loading = false;
                state.browser.background_pixels = None;
                state.browser.background_loaded_path = None;
                state.browser.background_error = Some(message);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserBackgroundSetFit(fit) => (
            (|| -> Vec<Effect> {
                landing::set_background_fit(&mut state.browser.landing, fit);
                persist_ui(state)
            })(),
            None,
        ),
        Action::BrowserBackgroundScale { delta } => (
            (|| -> Vec<Effect> {
                landing::adjust_background_scale(&mut state.browser.landing, delta);
                persist_ui(state)
            })(),
            None,
        ),
        Action::BrowserBackgroundOffset { dx, dy } => (
            (|| -> Vec<Effect> {
                landing::adjust_background_offset(&mut state.browser.landing, dx, dy);
                persist_ui(state)
            })(),
            None,
        ),
        Action::BrowserBackgroundResetAdjust => (
            (|| -> Vec<Effect> {
                landing::reset_background_adjust(&mut state.browser.landing);
                persist_ui(state)
            })(),
            None,
        ),
        Action::BrowserBackgroundClear => (
            (|| -> Vec<Effect> {
                landing::clear_background(&mut state.browser.landing);
                state.browser.clear_background_runtime();
                persist_ui(state)
            })(),
            None,
        ),
        Action::BrowserDownloadsToggle => (
            (|| -> Vec<Effect> {
                let open = !state.browser.downloads.open;
                state.browser.downloads.open = open;
                if !open {
                    state.browser.downloads.pause_confirm = None;
                    return Vec::new();
                }
                state.browser.downloads.action_error = None;
                state.browser.downloads.notice = None;
                let mut effects = begin_downloads_fetch(state);
                effects.extend(begin_download_settings_fetch(state));
                effects
            })(),
            None,
        ),
        Action::BrowserDownloadsClose => (
            (|| -> Vec<Effect> {
                state.browser.downloads.open = false;
                state.browser.downloads.pause_confirm = None;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadsFetch { .. } => {
            ((|| -> Vec<Effect> { begin_downloads_fetch(state) })(), None)
        }
        Action::BrowserDownloadsLoaded {
            generation,
            downloads,
        } => (
            (|| -> Vec<Effect> {
                if state.browser.downloads.pending_list != Some(generation) {
                    return Vec::new();
                }
                state.browser.downloads.apply_snapshot(downloads);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadsFailed {
            generation,
            message,
        } => (
            (|| -> Vec<Effect> {
                if state.browser.downloads.pending_list != Some(generation) {
                    return Vec::new();
                }
                state.browser.downloads.pending_list = None;
                state.browser.downloads.loading = false;
                state.browser.downloads.loaded = true;
                state.browser.downloads.error = Some(message);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadsSnapshot { downloads } => (
            (|| -> Vec<Effect> {
                state.browser.downloads.apply_snapshot(downloads);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadSettingsFetch { .. } => (
            (|| -> Vec<Effect> { begin_download_settings_fetch(state) })(),
            None,
        ),
        Action::BrowserDownloadSettingsLoaded {
            generation,
            settings,
        } => (
            (|| -> Vec<Effect> {
                if state.browser.downloads.pending_settings != Some(generation) {
                    return Vec::new();
                }
                state.browser.downloads.apply_settings(settings);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadSettingsFailed {
            generation,
            message,
        } => (
            (|| -> Vec<Effect> {
                if state.browser.downloads.pending_settings != Some(generation) {
                    return Vec::new();
                }
                state.browser.downloads.pending_settings = None;
                state.browser.downloads.settings_loading = false;
                state.browser.downloads.settings_loaded = true;
                state.browser.downloads.settings_error = Some(message);
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadSettingsDialogOpen => (
            (|| -> Vec<Effect> {
                state.browser.downloads.settings_dialog_open = true;
                state.browser.downloads.settings_error = None;
                if state.base_url.is_none() {
                    state.browser.downloads.settings_error =
                        Some(i18n::t(state.language, "browser.offline").to_string());
                    return Vec::new();
                }
                if !state.browser.downloads.settings_loading {
                    begin_download_settings_fetch(state)
                } else {
                    Vec::new()
                }
            })(),
            None,
        ),
        Action::BrowserDownloadSettingsDialogClose => (
            (|| -> Vec<Effect> {
                state.browser.downloads.settings_dialog_open = false;
                Vec::new()
            })(),
            None,
        ),
        Action::BrowserDownloadSettingsModeSelected(mode) => (
            (|| -> Vec<Effect> {
                if state.browser.downloads.settings_loading {
                    return Vec::new();
                }
                begin_download_settings_update(
                    state,
                    BrowserDownloadSettingsRequest {
                        mode: Some(mode),
                        ..BrowserDownloadSettingsRequest::default()
                    },
                )
            })(),
            None,
        ),
        other => (Vec::new(), Some(other)),
    }
}
