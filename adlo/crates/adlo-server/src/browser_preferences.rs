//! Sync R8 download preferences with the browser download runtime so edits in
//! either settings surface take effect immediately and survive restart.

use adlo_adapters::browser::BrowserRuntime;
use adlo_adapters::logging::LogLevel;
use adlo_protocol::{BrowserDownloadSettingsRequest, Preferences, PreferencesPatch};

use crate::ServerState;

/// Apply persisted browser runtime preferences when the server starts.
pub(crate) fn apply_loaded(browser: &BrowserRuntime, preferences: &Preferences) {
    browser.set_suspend_policy(
        preferences.browser_inactive_tab_suspend_ms,
        preferences.browser_suspend_whitelist_enabled,
        preferences.browser_suspend_whitelist.clone(),
    );
    if preferences.download_mode != adlo_protocol::BrowserDownloadMode::Auto
        || preferences.download_default_dir.is_some()
        || preferences.migrate_tracked_on_change
    {
        let request = BrowserDownloadSettingsRequest {
            mode: Some(preferences.download_mode),
            default_dir: preferences.download_default_dir.clone(),
            migrate_tracked_on_change: Some(preferences.migrate_tracked_on_change),
        };
        let _ = browser.update_download_settings(&request);
    }
}

/// Apply reset preferences back to the browser runtime (suspend default + Auto
/// download mode + platform default download directory).
pub(crate) fn reset_runtime(browser: &BrowserRuntime, preferences: &Preferences) {
    browser.set_suspend_policy(
        preferences.browser_inactive_tab_suspend_ms,
        preferences.browser_suspend_whitelist_enabled,
        preferences.browser_suspend_whitelist.clone(),
    );
    let request = BrowserDownloadSettingsRequest {
        mode: Some(preferences.download_mode),
        default_dir: Some(
            adlo_adapters::browser::system_download_dir()
                .to_string_lossy()
                .into_owned(),
        ),
        migrate_tracked_on_change: Some(preferences.migrate_tracked_on_change),
    };
    let _ = browser.update_download_settings(&request);
}

/// Mirror a `PATCH /api/v1/preferences` browser runtime change into the runtime.
pub(crate) fn sync_patch(state: &ServerState, patch: &PreferencesPatch) {
    if patch.browser_inactive_tab_suspend_ms.is_some()
        || patch.browser_suspend_whitelist_enabled.is_some()
        || patch.browser_suspend_whitelist.is_some()
    {
        if let Ok(prefs) = state.preferences.lock() {
            state.browser.set_suspend_policy(
                prefs.browser_inactive_tab_suspend_ms,
                prefs.browser_suspend_whitelist_enabled,
                prefs.browser_suspend_whitelist.clone(),
            );
        }
    }
    if patch.download_mode.is_none()
        && patch.download_default_dir.is_none()
        && patch.migrate_tracked_on_change.is_none()
    {
        return;
    }
    let request = BrowserDownloadSettingsRequest {
        mode: patch.download_mode,
        default_dir: patch.download_default_dir.clone(),
        migrate_tracked_on_change: patch.migrate_tracked_on_change,
    };
    if let Err(error) = state.browser.update_download_settings(&request) {
        state.log.log(
            LogLevel::Warn,
            "browser",
            &format!("download preference sync failed: {}", error.message),
        );
    }
}
