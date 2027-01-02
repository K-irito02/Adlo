//! bootstrap, preferences and server-event actions

use super::environment::{apply_env, apply_status, handle_task_update};
use super::shared::*;
use super::terminal::restore::begin_saved_terminal_restore;
use super::*;

pub(super) fn update_server_event(state: &mut AppState, event: EventEnvelope) -> Vec<Effect> {
    match event.event_type.as_str() {
        "preferences.changed" => {
            if let Ok(preferences) = serde_json::from_value::<Preferences>(event.payload) {
                super::settings::on_preferences_patched(state, preferences);
            }
        }
        "env.status.changed" => {
            if let Ok(status) = serde_json::from_value::<EnvStatusChanged>(event.payload) {
                apply_status(state, status.deps, status.tasks);
            }
        }
        "env.task.progress" => {
            if let Some(task) = event.payload.get("task").cloned()
                && let Ok(task) = serde_json::from_value::<EnvTask>(task)
            {
                return handle_task_update(state, task);
            }
        }
        "clipboard.changed" => {
            if state.base_url.is_some() {
                return vec![Effect::FetchClipboard { silent: true }];
            }
        }
        "plugins.changed" => {
            if state.base_url.is_some() && state.shell.active_tool == ToolId::Plugins {
                return super::plugins::request_refresh(state);
            }
        }
        "workspace.file.changed" => {
            if state.base_url.is_some() && state.files.current.is_some() {
                if event
                    .payload
                    .get("operation")
                    .and_then(serde_json::Value::as_str)
                    == Some("external")
                    && let Some(path) = event
                        .payload
                        .get("path")
                        .and_then(serde_json::Value::as_str)
                    && let Some(editor) = state.files.editor.as_mut()
                    && editor.path == path
                {
                    editor.external_change = true;
                }
                state.files.tree_loading = true;
                let mut effects = vec![Effect::WorkspaceTree {
                    relative_path: None,
                }];
                effects.extend(state.files.expanded.iter().cloned().map(|relative_path| {
                    Effect::WorkspaceTree {
                        relative_path: Some(relative_path),
                    }
                }));
                if let Some(effect) = begin_changes_refresh(state) {
                    effects.push(effect);
                }
                return effects;
            }
        }
        "server.status" => {
            if let Ok(status) = serde_json::from_value::<ServerStatusPayload>(event.payload)
                && !matches!(state.connection, ConnectionState::Connected(_))
            {
                state.connection = ConnectionState::Connected(HealthInfo {
                    port: status.port,
                    data_dir: status.data_dir,
                    version: "?".to_string(),
                });
            }
        }
        "browser.state.changed" => {
            if let Ok(browser_state) = serde_json::from_value::<BrowserState>(event.payload) {
                return update(state, Action::BrowserStateChanged(browser_state));
            }
        }
        "browser.tab.updated" => {
            if let Ok(tab) = serde_json::from_value::<BrowserTab>(event.payload) {
                return update(state, Action::BrowserTabUpdated(tab));
            }
        }
        "browser.tab.closed" => {
            if let Some(tab_id) = event
                .payload
                .get("tabId")
                .and_then(serde_json::Value::as_str)
            {
                return update(
                    state,
                    Action::BrowserTabClosed {
                        tab_id: tab_id.to_string(),
                    },
                );
            }
        }
        "browser.frame.updated" => {
            if let Ok(meta) = serde_json::from_value::<BrowserFrameMeta>(event.payload) {
                return update(state, Action::BrowserFrameUpdated(meta));
            }
        }
        "browser.download.updated" => {
            if let Ok(record) = serde_json::from_value::<BrowserDownloadRecord>(event.payload) {
                return update(
                    state,
                    Action::BrowserDownloadUpdated {
                        record,
                        at: crate::features::browser::downloads::now_unix_secs_f64(),
                    },
                );
            }
        }
        "browser.downloads.changed" => {
            if let Ok(changed) = serde_json::from_value::<BrowserDownloadsChanged>(event.payload) {
                return update(
                    state,
                    Action::BrowserDownloadsSnapshot {
                        downloads: changed.downloads,
                    },
                );
            }
        }
        "browser.clipboard.copied" => {
            if let Ok(copied) =
                serde_json::from_value::<adlo_protocol::BrowserClipboardCopied>(event.payload)
            {
                let _ = copied.tab_id;
                return update(state, Action::BrowserClipboardCopied(copied.text));
            }
        }
        _ => {}
    }
    Vec::new()
}

/// Reduce bootstrap, preferences and server-event actions actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::BootstrapLoaded(data) => {
            let BootstrapData {
                health,
                preferences,
                env,
                ui_state,
            } = data;
            state.connection = ConnectionState::Connected(HealthInfo {
                port: health.port,
                data_dir: health.data_dir,
                version: health.version,
            });
            state.theme_mode = preferences.theme_mode;
            state.language = preferences.language.resolve(i18n::detect_system_language());
            state.preferences = preferences;
            state.preferences_loaded = true;
            state.preferences_error = None;
            state.environment.set_sources(&state.preferences);
            state
                .settings_ui
                .sync_inputs_from_preferences(&state.preferences);
            state
                .browser_settings
                .sync_from_preferences(&state.preferences);
            apply_env(state, env, true);
            let mut effects = Vec::new();
            if !state.ui_state_initialized {
                if let Some(shell) = ui_state.shell.as_ref()
                    && let Ok(snapshot) = serde_json::from_value::<ShellSnapshot>(shell.clone())
                {
                    // Dangling browser/terminal references are pruned until the
                    // shared PTY/CEF runtime can resolve them.
                    state.clipboard.scroll_y = snapshot.clipboard_scroll_y;
                    state.clipboard.scroll_restored = false;
                    let terminal_preferences = snapshot.terminal.clone();
                    let history = snapshot.settings_search_history.clone();
                    let saved_browser_tabs = snapshot.browser_saved_tabs.clone();
                    let pending_dsh_source = snapshot
                        .pending_dsh_source
                        .as_deref()
                        .and_then(adlo_protocol::HarnessSourceMode::parse);
                    state.shell = ShellState::restore(snapshot, |id| {
                        saved_browser_tabs.iter().any(|tab| tab.id == id)
                    });
                    state.terminal.restore_preferences(terminal_preferences);
                    state.browser.restore_saved_tabs(saved_browser_tabs);
                    state.harness.pending_dsh_source = pending_dsh_source;
                    state.settings_ui.history = history;
                    effects.extend(begin_saved_terminal_restore(state));
                    effects.extend(super::browser::begin_saved_browser_restore(state));
                    if state.base_url.is_some()
                        && let Some(mode) = pending_dsh_source
                    {
                        effects.push(Effect::SetHarnessVersionSource {
                            kind: crate::features::harness::HarnessKind::Dsh,
                            mode,
                        });
                    }
                }
                state
                    .browser
                    .apply_landing_settings(ui_state.browser.clone());
                effects.extend(super::browser::request_background_load_if_needed(
                    state, false,
                ));
                if let Some(plugins) = ui_state.plugins.as_ref() {
                    let preferences =
                        crate::features::plugins::PluginUiPreferences::from_value(plugins);
                    state.plugins.restore_preferences(preferences);
                }
                state.ui_state_revision = ui_state.revision;
                state.ui_state_initialized = true;
            }
            effects.extend(super::plugins::fetch_if_needed(state));
            if state.shell.active_tool == ToolId::Settings {
                effects.extend(super::shell::ensure_settings_group_loaded(state));
            }
            if let Some(url) = state.pending_external_open.take() {
                let mode = match state.preferences.browser_default_open_location {
                    adlo_protocol::BrowserDefaultOpenLocation::Center => BrowserOpenMode::Center,
                    adlo_protocol::BrowserDefaultOpenLocation::Panel => BrowserOpenMode::NewTab,
                };
                effects.extend(super::browser::open_url_effects(state, &url, mode));
            }
            effects
        }
        Action::BootstrapFailed(message) => {
            state.connection = ConnectionState::Error(message.clone());
            state.ws_connected = false;
            state.preferences_error = Some(message.clone());
            state.environment.loading = false;
            state.environment.error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::RetryBootstrap => {
            if state.base_url.is_none() {
                return Vec::new();
            }
            state.connection = ConnectionState::Connecting;
            state.environment.loading = true;
            state.preferences_error = None;
            vec![Effect::Bootstrap]
        }
        Action::PreferencesPatched {
            preferences,
            refresh_env,
        } => {
            super::settings::on_preferences_patched(state, preferences);
            if refresh_env {
                state.environment.loading = true;
                vec![Effect::FetchEnv]
            } else {
                Vec::new()
            }
        }
        Action::PreferencesFailed(message) => {
            super::settings::on_preferences_failed(state, message.clone());
            state.preferences_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::UiStateFailed(_message) => Vec::new(),
        Action::ServerEvent(event) => update_server_event(state, event),
        Action::WsConnected(connected) => {
            state.ws_connected = connected;
            let mut effects = Vec::new();
            if connected
                && state.base_url.is_some()
                && state.browser.loaded
                && !state.browser.loading
            {
                state.browser.loading = true;
                effects.push(Effect::BrowserFetchState);
            }
            if connected {
                effects.extend(super::plugins::fetch_if_needed(state));
                if state.shell.active_tool == ToolId::Settings {
                    effects.extend(super::shell::ensure_settings_group_loaded(state));
                }
            }
            effects
        }
        _ => unreachable!("bootstrap received an action outside its domain"),
    }
}
