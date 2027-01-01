//! Sync R8 download preferences with the browser download runtime so edits in
//! either settings surface take effect immediately and survive restart.

use adlo_adapters::browser::BrowserRuntime;
use adlo_adapters::logging::LogLevel;
use adlo_protocol::{
    BrowserDownloadMode, BrowserDownloadSettingsRequest, Preferences, PreferencesPatch,
};

use crate::ServerState;

/// Apply persisted download preferences when the server starts.
pub(crate) fn apply_loaded(browser: &BrowserRuntime, preferences: &Preferences) {
    if preferences.download_mode != BrowserDownloadMode::Auto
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

/// Mirror a `PATCH /api/v1/preferences` download change into the runtime.
pub(crate) fn sync_patch(state: &ServerState, patch: &PreferencesPatch) {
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
