//! Notification center and update check actions.

use adlo_protocol::{UpdateCheckResult, UpdateDecision};

use super::shared::*;
use super::*;
use crate::features::notifications::{
    NotificationKind, ensure_update_notification, remove_update_notifications, system_now_ms,
};

fn offline_message(state: &AppState) -> String {
    i18n::t(state.language, "workspace.offline").to_string()
}

pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::NotificationsTogglePanel => {
            state.notifications.panel_open = !state.notifications.panel_open;
            if state.notifications.panel_open {
                state.notifications.now_ms = system_now_ms();
                state.shell.title_menu = None;
            }
            Vec::new()
        }
        Action::NotificationsClosePanel => {
            state.notifications.panel_open = false;
            Vec::new()
        }
        Action::NotificationMarkRead(id) => {
            state.notifications.mark_read(&id);
            Vec::new()
        }
        Action::NotificationsMarkAllRead => {
            state.notifications.mark_all_read();
            Vec::new()
        }
        Action::NotificationClose(id) => {
            state.notifications.remove(&id);
            Vec::new()
        }
        Action::NotificationsClearAll => {
            state.notifications.clear();
            Vec::new()
        }
        Action::NotificationToggleExpand(id) => {
            state.notifications.toggle_expand(&id);
            Vec::new()
        }
        Action::NotificationCopy(id) => {
            let Some(text) = state.notifications.get(&id).map(|item| item.copy_text()) else {
                return Vec::new();
            };
            state.notifications.mark_read(&id);
            toast(
                state,
                ToastKind::Info,
                i18n::t(state.language, "notifCopied").to_string(),
            );
            vec![Effect::BrowserCopyText { text }]
        }
        Action::UpdateCheckRequested { manual } => {
            if state.update_check.checking {
                return Vec::new();
            }
            if state.base_url.is_none() {
                state.update_check.checking = false;
                state.update_check.result = None;
                state.update_check.error = Some(offline_message(state));
                return Vec::new();
            }
            state.update_check.checking = true;
            state.update_check.result = None;
            state.update_check.error = None;
            state.update_check.manual_requested = manual;
            let current_version = state
                .app_info
                .as_ref()
                .map(|info| info.version.clone())
                .or_else(|| match &state.connection {
                    ConnectionState::Connected(health) => Some(health.version.clone()),
                    _ => None,
                })
                .filter(|version| !version.trim().is_empty())
                .unwrap_or_else(|| adlo_protocol::APP_VERSION.to_string());
            let language = match state.language {
                Language::EnUs => "en",
                Language::ZhCn => "zh",
            }
            .to_string();
            vec![Effect::CheckUpdate {
                current_version,
                language,
            }]
        }
        Action::UpdateCheckLoaded(result) => on_update_check_loaded(state, result),
        Action::UpdateCheckFailed(message) => {
            state.update_check.checking = false;
            state.update_check.manual_requested = false;
            state.update_check.result = None;
            state.update_check.error = Some(message);
            Vec::new()
        }
        Action::NotificationSkipVersion => skip_version(state),
        _ => unreachable!("notifications received an action outside its domain"),
    }
}

fn on_update_check_loaded(state: &mut AppState, result: UpdateCheckResult) -> Vec<Effect> {
    state.update_check.checking = false;
    state.update_check.error = None;
    let manual = state.update_check.manual_requested;
    state.update_check.manual_requested = false;
    let checked_at = result.checked_at;
    state.notifications.now_ms = system_now_ms();
    state.update_check.result = Some(result.clone());

    let mut effects = Vec::new();
    if state.preferences.update_last_checked_at != Some(checked_at) {
        state.preferences.update_last_checked_at = Some(checked_at);
        if state.base_url.is_some() {
            effects.push(Effect::PatchPreferences {
                patch: PreferencesPatch {
                    update_last_checked_at: Some(checked_at),
                    ..PreferencesPatch::default()
                },
                refresh_env: false,
            });
        }
    }

    match result.decision {
        UpdateDecision::UpdateAvailable => {
            let Some(version) = result.newest_version.as_deref() else {
                return effects;
            };
            let skipped = state.preferences.skipped_update_version.as_deref() == Some(version);
            if skipped && !manual {
                remove_update_notifications(&mut state.notifications, Some(version));
            } else {
                ensure_update_notification(
                    &mut state.notifications,
                    version,
                    result.notes.as_deref(),
                    result.source.as_deref(),
                    result.download_url.as_deref(),
                    checked_at,
                    state.language,
                );
            }
        }
        UpdateDecision::UpToDate => {
            remove_update_notifications(&mut state.notifications, None);
        }
        UpdateDecision::Unavailable => {
            // Truthful failure: do not create or clear a card from a source
            // failure; the About row and check result expose the error.
        }
    }
    effects
}

fn skip_version(state: &mut AppState) -> Vec<Effect> {
    let version = state
        .update_check
        .available_version()
        .map(str::to_string)
        .or_else(|| {
            state
                .notifications
                .items
                .iter()
                .find(|item| item.kind == NotificationKind::Update)
                .and_then(|item| item.version.clone())
        });
    let Some(version) = version else {
        return Vec::new();
    };
    if let Some(item) = state.notifications.items.iter_mut().find(|item| {
        item.kind == NotificationKind::Update && item.version.as_deref() == Some(&version)
    }) {
        item.skipped = true;
    }
    remove_update_notifications(&mut state.notifications, Some(&version));
    state.update_check.result = None;
    state.update_check.error = None;
    state.preferences.skipped_update_version = Some(version.clone());
    if state.base_url.is_none() {
        return Vec::new();
    }
    vec![Effect::PatchPreferences {
        patch: PreferencesPatch {
            skipped_update_version: Some(version),
            ..PreferencesPatch::default()
        },
        refresh_env: false,
    }]
}
