//! R7a plugins panel actions, refreshes and icon loading.

use super::shared::*;
use super::*;

fn offline_message(state: &AppState) -> String {
    i18n::t(state.language, "plugins.offline").to_string()
}

fn reject_offline(state: &mut AppState) -> Vec<Effect> {
    let message = offline_message(state);
    state.plugins.action_error = Some(message.clone());
    toast(state, ToastKind::Error, message);
    Vec::new()
}

fn begin_fetch(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.plugins.loading = false;
        state.plugins.error = None;
        state.plugins.unavailable = Some(offline_message(state));
        return Vec::new();
    }
    state.plugins.list_generation = state.plugins.list_generation.wrapping_add(1);
    state.plugins.loading = true;
    state.plugins.error = None;
    state.plugins.unavailable = None;
    vec![Effect::FetchPlugins {
        generation: state.plugins.list_generation,
    }]
}

/// Force a fresh list/builtin request (used by server change events/refresh).
pub(crate) fn request_refresh(state: &mut AppState) -> Vec<Effect> {
    begin_fetch(state)
}

/// Fetch plugins when the Plugins tool becomes visible and no fresh list exists.
pub(crate) fn fetch_if_needed(state: &mut AppState) -> Vec<Effect> {
    if state.shell.active_tool != ToolId::Plugins {
        return Vec::new();
    }
    if state.base_url.is_none() {
        state.plugins.loading = false;
        state.plugins.unavailable = Some(offline_message(state));
        return Vec::new();
    }
    if state.plugins.loading {
        return Vec::new();
    }
    if state.plugins.loaded && state.plugins.error.is_none() && state.plugins.unavailable.is_none()
    {
        return Vec::new();
    }
    begin_fetch(state)
}

fn icon_effect(state: &mut AppState, id: &str) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    let Some(path) = state
        .plugins
        .plugin(id)
        .and_then(|plugin| plugin.icon.clone())
    else {
        return Vec::new();
    };
    if state.plugins.icons.contains_key(id)
        || state.plugins.icon_requested.contains(id)
        || state.plugins.icon_failed.contains(id)
    {
        return Vec::new();
    }
    state.plugins.icon_requested.insert(id.to_string());
    vec![Effect::FetchPluginIcon {
        id: id.to_string(),
        path,
    }]
}

fn clear_confirmations(state: &mut AppState) {
    state.plugins.confirm_clear = None;
    state.plugins.confirm_uninstall = None;
}

pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::PluginSelect(id) => {
            state.plugins.selected = Some(id.clone());
            state.plugins.action_error = None;
            clear_confirmations(state);
            icon_effect(state, &id)
        }
        Action::PluginNavigatorToggle => {
            state.plugins.navigator_collapsed = !state.plugins.navigator_collapsed;
            Vec::new()
        }
        Action::PluginRefresh => begin_fetch(state),
        Action::PluginListLoaded {
            mut plugins,
            builtins,
            generation,
        } => {
            if generation != state.plugins.list_generation {
                return Vec::new();
            }
            plugins.sort_by(|left, right| left.id.cmp(&right.id));
            state.plugins.plugins = plugins;
            state.plugins.builtins = builtins;
            state.plugins.loaded = true;
            state.plugins.loading = false;
            state.plugins.error = None;
            state.plugins.unavailable = None;
            let ids: BTreeSet<String> = state
                .plugins
                .plugins
                .iter()
                .map(|plugin| plugin.id.clone())
                .collect();
            state.plugins.icons.retain(|id, _| ids.contains(id));
            state.plugins.icon_requested.retain(|id| ids.contains(id));
            state.plugins.icon_failed.retain(|id| ids.contains(id));
            let selection_valid = state.plugins.selected.as_deref().is_some_and(|id| {
                state.plugins.plugin(id).is_some()
                    || state
                        .plugins
                        .builtins
                        .iter()
                        .any(|entry| entry.id == id && entry.dismissed && !entry.installed)
            });
            if !selection_valid {
                state.plugins.selected = None;
                clear_confirmations(state);
            }
            if let Some(id) = state.plugins.selected.clone() {
                icon_effect(state, &id)
            } else {
                Vec::new()
            }
        }
        Action::PluginListFailed {
            message,
            generation,
        } => {
            if generation != state.plugins.list_generation {
                return Vec::new();
            }
            state.plugins.loading = false;
            state.plugins.loaded = true;
            let unavailable =
                message.contains("server is not configured") || message.starts_with("unavailable:");
            if unavailable {
                state.plugins.unavailable = Some(message);
                state.plugins.error = None;
            } else {
                state.plugins.error = Some(message);
                state.plugins.unavailable = None;
            }
            Vec::new()
        }
        Action::PluginImport(source_path) => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.import_pending {
                return Vec::new();
            }
            state.plugins.import_pending = true;
            state.plugins.action_error = None;
            vec![Effect::PluginImport { source_path }]
        }
        Action::PluginImportFailed(message) => {
            state.plugins.import_pending = false;
            state.plugins.action_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::PluginImported(plugin) => {
            state.plugins.import_pending = false;
            state.plugins.action_error = None;
            clear_confirmations(state);
            let id = plugin.id.clone();
            let name = plugin.name.clone();
            state.plugins.upsert(plugin);
            state.plugins.selected = Some(id.clone());
            toast(
                state,
                ToastKind::Success,
                i18n::format_t(state.language, "plugins.imported", &[("name", &name)]),
            );
            icon_effect(state, &id)
        }
        Action::PluginSetStatus { id, status } => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() || state.plugins.plugin(&id).is_none() {
                return Vec::new();
            }
            state.plugins.action_error = None;
            state.plugins.detail_pending = Some("status".to_string());
            vec![Effect::PluginSetStatus { id, status }]
        }
        Action::PluginStatusChanged(plugin) => {
            let id = plugin.id.clone();
            let name = plugin.name.clone();
            let status_label = i18n::t(
                state.language,
                crate::features::plugins::status_label_key(plugin.status),
            );
            state.plugins.detail_pending = None;
            state.plugins.action_error = None;
            state.plugins.upsert(plugin);
            toast(
                state,
                ToastKind::Success,
                i18n::format_t(
                    state.language,
                    "plugins.statusChanged",
                    &[("name", &name), ("status", status_label)],
                ),
            );
            icon_effect(state, &id)
        }
        Action::PluginSetGrants { id, grants } => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() || state.plugins.plugin(&id).is_none() {
                return Vec::new();
            }
            state.plugins.action_error = None;
            state.plugins.detail_pending = Some("grants".to_string());
            vec![Effect::PluginSetGrants { id, grants }]
        }
        Action::PluginGrantsChanged(plugin) => {
            let id = plugin.id.clone();
            state.plugins.detail_pending = None;
            state.plugins.action_error = None;
            state.plugins.upsert(plugin);
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "plugins.grantsUpdated"),
            );
            icon_effect(state, &id)
        }
        Action::PluginClearDataRequested(id) => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.plugin(&id).is_none() {
                return Vec::new();
            }
            state.plugins.confirm_clear = Some(id);
            state.plugins.confirm_uninstall = None;
            state.plugins.action_error = None;
            Vec::new()
        }
        Action::PluginClearDataCancelled => {
            state.plugins.confirm_clear = None;
            Vec::new()
        }
        Action::PluginClearDataConfirmed => {
            let Some(id) = state.plugins.confirm_clear.take() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() {
                return Vec::new();
            }
            state.plugins.detail_pending = Some("storage-clear".to_string());
            state.plugins.action_error = None;
            vec![Effect::PluginStorageClear { id }]
        }
        Action::PluginStorageCleared { id, removed } => {
            if state.plugins.confirm_clear.as_deref() == Some(id.as_str()) {
                state.plugins.confirm_clear = None;
            }
            state.plugins.detail_pending = None;
            state.plugins.action_error = None;
            let count = removed.to_string();
            toast(
                state,
                ToastKind::Success,
                i18n::format_t(state.language, "plugins.dataCleared", &[("count", &count)]),
            );
            Vec::new()
        }
        Action::PluginUninstallRequested(id) => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.plugin(&id).is_none() {
                return Vec::new();
            }
            state.plugins.confirm_uninstall = Some(id);
            state.plugins.confirm_clear = None;
            state.plugins.action_error = None;
            Vec::new()
        }
        Action::PluginUninstallCancelled => {
            state.plugins.confirm_uninstall = None;
            Vec::new()
        }
        Action::PluginUninstallConfirmed => {
            let Some(id) = state.plugins.confirm_uninstall.take() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() {
                return Vec::new();
            }
            state.plugins.detail_pending = Some("uninstall".to_string());
            state.plugins.action_error = None;
            vec![Effect::PluginUninstall { id }]
        }
        Action::PluginUninstalled(id) => {
            state.plugins.remove(&id);
            state.plugins.detail_pending = None;
            if state.plugins.confirm_uninstall.as_deref() == Some(id.as_str()) {
                state.plugins.confirm_uninstall = None;
            }
            if state.plugins.confirm_clear.as_deref() == Some(id.as_str()) {
                state.plugins.confirm_clear = None;
            }
            if state.plugins.selected.as_deref() == Some(id.as_str()) {
                state.plugins.selected = None;
            }
            state.plugins.action_error = None;
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "plugins.uninstalled"),
            );
            Vec::new()
        }
        Action::PluginRestore(id) => {
            if state.base_url.is_none() {
                return reject_offline(state);
            }
            if state.plugins.detail_pending.is_some() {
                return Vec::new();
            }
            state.plugins.action_error = None;
            state.plugins.detail_pending = Some("restore".to_string());
            vec![Effect::PluginRestore { id }]
        }
        Action::PluginRestored(plugin) => {
            let id = plugin.id.clone();
            let name = plugin.name.clone();
            state.plugins.detail_pending = None;
            state.plugins.action_error = None;
            state.plugins.upsert(plugin);
            state.plugins.selected = Some(id.clone());
            for entry in &mut state.plugins.builtins {
                if entry.id == id {
                    entry.installed = true;
                    entry.dismissed = false;
                }
            }
            toast(
                state,
                ToastKind::Success,
                i18n::format_t(state.language, "plugins.restored", &[("name", &name)]),
            );
            icon_effect(state, &id)
        }
        Action::PluginActionFailed {
            id: _,
            operation: _,
            message,
        } => {
            state.plugins.detail_pending = None;
            state.plugins.import_pending = false;
            state.plugins.action_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::PluginIconLoaded { id, bytes } => {
            state.plugins.icon_requested.remove(&id);
            if let Some(pixels) = decode_pixels(&bytes) {
                state.plugins.icon_failed.remove(&id);
                state.plugins.icons.insert(id, pixels);
            } else {
                state.plugins.icon_failed.insert(id);
            }
            Vec::new()
        }
        Action::PluginIconFailed { id } => {
            state.plugins.icon_requested.remove(&id);
            state.plugins.icon_failed.insert(id);
            Vec::new()
        }
        _ => unreachable!("plugins received an action outside its domain"),
    }
}
