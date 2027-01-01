//! Storage and browser settings reducers (read-only storage status, default
//! browser status/registration and persisted browser preferences).

use super::settings::optimistic_patch;
use super::shared::*;
use super::*;
use crate::features::settings::browser::{
    format_ms_for_unit, seed_suspend_unit, suspend_ms_from_custom,
};
use adlo_protocol::{
    DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS, MAX_BROWSER_SUSPEND_MS, MAX_BROWSER_SUSPEND_WHITELIST,
    normalize_download_dir, normalize_origin,
};

fn offline_message(state: &AppState) -> String {
    i18n::t(state.language, "browserSettingsOffline").to_string()
}

pub(super) fn ensure_storage_loaded(state: &mut AppState) -> Vec<Effect> {
    if state.storage.loading || state.storage.loaded {
        return Vec::new();
    }
    if state.base_url.is_none() {
        state.storage.loaded = true;
        state.storage.loading = false;
        state.storage.error = Some(i18n::t(state.language, "common.unavailable").to_string());
        return Vec::new();
    }
    let generation = state.storage.begin_refresh();
    vec![Effect::FetchStorageStatus { generation }]
}

pub(super) fn ensure_default_browser_loaded(state: &mut AppState) -> Vec<Effect> {
    if state.browser_settings.default_loading
        || state.browser_settings.default_status.is_some()
        || state.browser_settings.default_error.is_some()
    {
        return Vec::new();
    }
    if state.base_url.is_none() {
        state.browser_settings.default_error =
            Some(i18n::t(state.language, "common.unavailable").to_string());
        return Vec::new();
    }
    let generation = state.browser_settings.begin_default_status_refresh();
    vec![Effect::FetchDefaultBrowserStatus { generation }]
}

fn apply_download_dir(state: &mut AppState) -> Vec<Effect> {
    let raw = state.browser_settings.download_dir_draft.text.clone();
    let dir = match normalize_download_dir(&raw) {
        Ok(dir) => dir,
        Err(_) => {
            state.browser_settings.download_dir_error =
                Some(i18n::t(state.language, "browserDownloadDirInvalid").to_string());
            return Vec::new();
        }
    };
    state.browser_settings.download_dir_error = None;
    let mut effects = optimistic_patch(
        state,
        PreferencesPatch {
            download_default_dir: Some(dir.unwrap_or_default()),
            ..PreferencesPatch::default()
        },
        false,
        true,
    );
    if state.base_url.is_some()
        && let Some(path) = state.preferences.download_default_dir.clone()
    {
        effects.extend(super::update(
            state,
            Action::BrowserDownloadSettingsDefaultDirPicked { path },
        ));
    }
    effects
}

pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::StorageRefresh => {
            if state.base_url.is_none() {
                state.storage.loading = false;
                state.storage.loaded = true;
                state.storage.error =
                    Some(i18n::t(state.language, "common.unavailable").to_string());
                return Vec::new();
            }
            let generation = state.storage.begin_refresh();
            vec![Effect::FetchStorageStatus { generation }]
        }
        Action::StorageStatusLoaded { status, generation } => {
            if generation != state.storage.generation {
                return Vec::new();
            }
            state.storage.status = Some(status);
            state.storage.loaded = true;
            state.storage.loading = false;
            state.storage.error = None;
            Vec::new()
        }
        Action::StorageStatusFailed {
            message,
            generation,
        } => {
            if generation != state.storage.generation {
                return Vec::new();
            }
            state.storage.loaded = true;
            state.storage.loading = false;
            state.storage.error = Some(message);
            Vec::new()
        }
        Action::BrowserDefaultStatusRefresh => {
            if state.base_url.is_none() {
                state.browser_settings.default_loading = false;
                state.browser_settings.default_error =
                    Some(i18n::t(state.language, "common.unavailable").to_string());
                return Vec::new();
            }
            let generation = state.browser_settings.begin_default_status_refresh();
            vec![Effect::FetchDefaultBrowserStatus { generation }]
        }
        Action::BrowserDefaultStatusLoaded { status, generation } => {
            if generation != state.browser_settings.default_generation {
                return Vec::new();
            }
            state.browser_settings.default_status = Some(status);
            state.browser_settings.default_loading = false;
            state.browser_settings.default_error = None;
            Vec::new()
        }
        Action::BrowserDefaultStatusFailed {
            message,
            generation,
        } => {
            if generation != state.browser_settings.default_generation {
                return Vec::new();
            }
            state.browser_settings.default_loading = false;
            state.browser_settings.default_error = Some(message);
            Vec::new()
        }
        Action::BrowserDefaultRegister => {
            if state.browser_settings.default_busy {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.browser_settings.default_error = Some(offline_message(state));
                return Vec::new();
            }
            if state
                .browser_settings
                .default_status
                .as_ref()
                .is_some_and(|status| !status.supported)
            {
                state.browser_settings.default_error =
                    Some(i18n::t(state.language, "browserDefaultBrowserWindowsOnly").to_string());
                return Vec::new();
            }
            state.browser_settings.default_busy = true;
            state.browser_settings.default_error = None;
            vec![Effect::RegisterDefaultBrowser]
        }
        Action::BrowserDefaultRegisterSucceeded { status } => {
            state.browser_settings.default_busy = false;
            state.browser_settings.default_loading = false;
            state.browser_settings.default_status = Some(status);
            state.browser_settings.default_error = None;
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "browserDefaultBrowserSettingsOpened"),
            );
            Vec::new()
        }
        Action::BrowserDefaultRegisterFailed(message) => {
            state.browser_settings.default_busy = false;
            state.browser_settings.default_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::BrowserSettingsDefaultOpenLocation(location) => optimistic_patch(
            state,
            PreferencesPatch {
                browser_default_open_location: Some(location),
                ..PreferencesPatch::default()
            },
            false,
            true,
        ),
        Action::BrowserSettingsShareProfileToggle => {
            let next = !state.preferences.browser_share_profile;
            optimistic_patch(
                state,
                PreferencesPatch {
                    browser_share_profile: Some(next),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::BrowserSettingsSuspendPreset(ms) => {
            if ms != 0
                && !(adlo_protocol::MIN_BROWSER_SUSPEND_MS..=MAX_BROWSER_SUSPEND_MS).contains(&ms)
            {
                state.browser_settings.suspend_error =
                    Some(i18n::t(state.language, "browserSettingsSuspendInvalid").to_string());
                return Vec::new();
            }
            state.browser_settings.suspend_custom = false;
            state.browser_settings.suspend_error = None;
            optimistic_patch(
                state,
                PreferencesPatch {
                    browser_inactive_tab_suspend_ms: Some(ms),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::BrowserSettingsSuspendCustomMode => {
            let current = state.preferences.browser_inactive_tab_suspend_ms;
            let seed_ms = if current > 0 {
                current
            } else {
                DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS
            };
            let unit = seed_suspend_unit(seed_ms);
            state.browser_settings.suspend_custom = true;
            state.browser_settings.suspend_unit = unit;
            state.browser_settings.suspend_value =
                rune::TextEdit::new(format_ms_for_unit(seed_ms, unit));
            state.browser_settings.suspend_error = None;
            Vec::new()
        }
        Action::BrowserSettingsSuspendUnit(unit) => {
            let raw = state.browser_settings.suspend_value.text.trim().to_string();
            if let Ok(value) = raw.parse::<f64>()
                && let Some(ms) = suspend_ms_from_custom(value, state.browser_settings.suspend_unit)
            {
                state.browser_settings.suspend_value =
                    rune::TextEdit::new(format_ms_for_unit(ms, unit));
            }
            state.browser_settings.suspend_unit = unit;
            state.browser_settings.suspend_error = None;
            Vec::new()
        }
        Action::BrowserSettingsSuspendApply => {
            let raw = state.browser_settings.suspend_value.text.trim().to_string();
            let Some(ms) = raw.parse::<f64>().ok().and_then(|value| {
                suspend_ms_from_custom(value, state.browser_settings.suspend_unit)
            }) else {
                state.browser_settings.suspend_error =
                    Some(i18n::t(state.language, "browserSettingsSuspendInvalid").to_string());
                return Vec::new();
            };
            state.browser_settings.suspend_error = None;
            optimistic_patch(
                state,
                PreferencesPatch {
                    browser_inactive_tab_suspend_ms: Some(ms),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::BrowserSettingsWhitelistToggle => {
            let next = !state.preferences.browser_suspend_whitelist_enabled;
            optimistic_patch(
                state,
                PreferencesPatch {
                    browser_suspend_whitelist_enabled: Some(next),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::BrowserSettingsWhitelistAdd => {
            let raw = state.browser_settings.whitelist_draft.text.clone();
            let Some(origin) = normalize_origin(&raw) else {
                state.browser_settings.whitelist_error =
                    Some(i18n::t(state.language, "browserSuspendWhitelistInvalid").to_string());
                return Vec::new();
            };
            if state
                .preferences
                .browser_suspend_whitelist
                .contains(&origin)
            {
                state.browser_settings.whitelist_error =
                    Some(i18n::t(state.language, "browserSuspendWhitelistDuplicate").to_string());
                return Vec::new();
            }
            if state.preferences.browser_suspend_whitelist.len() >= MAX_BROWSER_SUSPEND_WHITELIST {
                state.browser_settings.whitelist_error =
                    Some(i18n::t(state.language, "browserSuspendWhitelistInvalid").to_string());
                return Vec::new();
            }
            let mut list = state.preferences.browser_suspend_whitelist.clone();
            list.push(origin);
            state.browser_settings.whitelist_error = None;
            state.browser_settings.whitelist_draft = rune::TextEdit::new("");
            optimistic_patch(
                state,
                PreferencesPatch {
                    browser_suspend_whitelist: Some(list),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::BrowserSettingsWhitelistRemove(origin) => {
            let mut list = state.preferences.browser_suspend_whitelist.clone();
            list.retain(|item| item != &origin);
            state.browser_settings.whitelist_error = None;
            optimistic_patch(
                state,
                PreferencesPatch {
                    browser_suspend_whitelist: Some(list),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::BrowserSettingsDownloadMode(mode) => {
            let mut effects = optimistic_patch(
                state,
                PreferencesPatch {
                    download_mode: Some(mode),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            );
            // R5e owns the live download runtime settings; mirror the choice
            // when the server is available. Offline keeps the local preference.
            if state.base_url.is_some() {
                effects.extend(super::update(
                    state,
                    Action::BrowserDownloadSettingsModeSelected(mode),
                ));
            }
            effects
        }
        Action::BrowserSettingsDownloadDirApply => apply_download_dir(state),
        Action::BrowserSettingsDownloadDirPicked(path) => {
            state.browser_settings.download_dir_draft = rune::TextEdit::new(path);
            apply_download_dir(state)
        }
        Action::BrowserSettingsDownloadDirClear => {
            state.browser_settings.download_dir_draft = rune::TextEdit::new("");
            state.browser_settings.download_dir_error = None;
            optimistic_patch(
                state,
                PreferencesPatch {
                    download_default_dir: Some(String::new()),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            )
        }
        Action::BrowserSettingsMigrateToggle => {
            let next = !state.preferences.migrate_tracked_on_change;
            let mut effects = optimistic_patch(
                state,
                PreferencesPatch {
                    migrate_tracked_on_change: Some(next),
                    ..PreferencesPatch::default()
                },
                false,
                true,
            );
            if state.base_url.is_some() {
                effects.extend(super::update(
                    state,
                    Action::BrowserDownloadSettingsMigrateToggle,
                ));
            }
            effects
        }
        _ => unreachable!("settings pages received an action outside their domain"),
    }
}
