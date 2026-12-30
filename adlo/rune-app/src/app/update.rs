//! Pure root reducer and the Effect descriptions it returns.

use adlo_protocol::{
    EnvStatusChanged, EnvStatusKind, EnvStatusResponse, EnvTask, EventEnvelope, Language,
    Preferences, PreferencesPatch, ServerStatusPayload, SourceMode, TaskStatus, ThemeMode,
    WizardDoneAction, WizardState,
};

use crate::app::ops;
use crate::app::state::{
    AppState, BootstrapData, ConnectionState, DEP_ORDER, EnvironmentUiState, HealthInfo,
    SettingsGroup, ShellState, ToastKind, ToolId, WizardRunState,
};
use crate::i18n;

/// Every user/system input is reduced through this enum.
#[derive(Clone, Debug)]
pub enum Action {
    ThemeSelected(ThemeMode),
    LanguageSelected(Language),
    ResetPreferences,
    ToggleLeft,
    ToggleRight,
    SelectTool(ToolId),
    SelectGroup(SettingsGroup),
    ToggleSourceMenu(String),
    SelectSource {
        dep: String,
        mode: SourceMode,
    },
    SaveCustomPath {
        dep: String,
    },
    ResetSource(String),
    Recheck(Option<String>),
    Install(String),
    Uninstall(String),
    Cancel(String),
    RetryDep(String),
    OpenWizard,
    CloseWizard,
    CompleteWizard,
    WizardStart,
    ClearToast(u64),
    BootstrapLoaded(BootstrapData),
    BootstrapFailed(String),
    RetryBootstrap,
    PreferencesPatched {
        preferences: Preferences,
        refresh_env: bool,
    },
    PreferencesFailed(String),
    EnvLoaded(EnvStatusResponse),
    EnvFailed(String),
    EnvStatusChanged {
        deps: Vec<adlo_protocol::EnvDepStatus>,
        tasks: Vec<EnvTask>,
    },
    EnvTaskUpdated(EnvTask),
    WizardDoneResult(WizardState),
    WizardFailed(String),
    RequestFailed {
        dep: Option<String>,
        message: String,
    },
    ServerEvent(EventEnvelope),
    WsConnected(bool),
}

/// Side effects returned by the pure reducer and executed outside `view`.
#[derive(Clone, Debug)]
pub enum Effect {
    Bootstrap,
    FetchEnv,
    PatchPreferences {
        patch: PreferencesPatch,
        refresh_env: bool,
    },
    SelectSource {
        dep: String,
        mode: SourceMode,
    },
    SetCustomPath {
        dep: String,
        path: String,
    },
    Recheck {
        dep: Option<String>,
    },
    Install(String),
    Uninstall(String),
    Cancel(String),
    WizardDone(WizardDoneAction),
}

fn toast(state: &mut AppState, kind: ToastKind, text: impl Into<String>) {
    state.push_toast(kind, text);
}

fn preferences_patch(
    state: &mut AppState,
    patch: PreferencesPatch,
    refresh_env: bool,
) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    vec![Effect::PatchPreferences { patch, refresh_env }]
}

fn apply_env(state: &mut AppState, env: EnvStatusResponse, initial: bool) {
    state.environment.deps = env.deps;
    state.environment.tasks = env.tasks;
    state.environment.loading = false;
    state.environment.error = None;
    state.environment.row_errors.clear();
    let wizard = env.wizard.clone();
    state.environment.wizard = env.wizard;
    if !state.environment.wizard_initialized {
        state.environment.wizard_visible =
            wizard.required && !state.environment.suppress_wizard_autoshow;
        state.environment.wizard_initialized = true;
    } else if initial {
        state.environment.wizard_visible = (wizard.required
            && !state.environment.suppress_wizard_autoshow)
            || state.environment.wizard_visible;
    }
    state.environment.sync_drafts();
    let ready: Vec<String> = state
        .environment
        .deps
        .iter()
        .filter(|dep| dep.status == EnvStatusKind::Ready)
        .map(|dep| dep.key.clone())
        .collect();
    state
        .environment
        .wizard_run
        .failed
        .retain(|dep| !ready.contains(dep));
}

fn apply_status(state: &mut AppState, deps: Vec<adlo_protocol::EnvDepStatus>, tasks: Vec<EnvTask>) {
    state.environment.deps = deps;
    state.environment.tasks = tasks;
    state.environment.error = None;
    state.environment.row_errors.clear();
    state.environment.sync_drafts();
    let ready: Vec<String> = state
        .environment
        .deps
        .iter()
        .filter(|dep| dep.status == EnvStatusKind::Ready)
        .map(|dep| dep.key.clone())
        .collect();
    state
        .environment
        .wizard_run
        .failed
        .retain(|dep| !ready.contains(dep));
}

/// Find the next not-yet-attempted, not-ready dependency for the wizard runner.
fn advance_wizard(state: &mut AppState) -> Vec<Effect> {
    if !state.environment.wizard_run.running {
        return Vec::new();
    }
    for key in DEP_ORDER {
        if state
            .environment
            .wizard_run
            .attempted
            .iter()
            .any(|dep| dep == key)
        {
            continue;
        }
        let ready = state
            .environment
            .dep(key)
            .is_some_and(|dep| dep.status == EnvStatusKind::Ready);
        if ready {
            continue;
        }
        state.environment.wizard_run.attempted.push(key.to_string());
        state.environment.wizard_run.awaiting_dep = Some(key.to_string());
        state.environment.wizard_run.awaiting_task_id = None;
        state.environment.wizard_run.error = None;
        return vec![Effect::Install(key.to_string())];
    }
    state.environment.wizard_run.running = false;
    state.environment.wizard_run.awaiting_dep = None;
    state.environment.wizard_run.awaiting_task_id = None;
    Vec::new()
}

fn start_wizard_run(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        state.environment.wizard_run.error =
            Some(i18n::t(state.language, "env.offline").to_string());
        return Vec::new();
    }
    if state.environment.deps.is_empty() {
        state.environment.wizard_run.error =
            Some(i18n::t(state.language, "wizard.noData").to_string());
        return Vec::new();
    }
    state.environment.wizard_run = WizardRunState {
        running: true,
        ..WizardRunState::default()
    };
    advance_wizard(state)
}

fn handle_task_update(state: &mut AppState, task: EnvTask) -> Vec<Effect> {
    if let Some(existing) = state
        .environment
        .tasks
        .iter_mut()
        .find(|existing| existing.dep == task.dep)
    {
        *existing = task.clone();
    } else {
        state.environment.tasks.push(task.clone());
    }
    if !state.environment.wizard_run.running {
        return Vec::new();
    }
    if state.environment.wizard_run.awaiting_dep.as_deref() != Some(task.dep.as_str()) {
        return Vec::new();
    }
    if task.status == TaskStatus::Running {
        if state.environment.wizard_run.awaiting_task_id.is_none() {
            state.environment.wizard_run.awaiting_task_id = Some(task.id.clone());
        }
        return Vec::new();
    }
    if let Some(expected) = &state.environment.wizard_run.awaiting_task_id
        && expected != &task.id
    {
        return Vec::new();
    }
    state.environment.wizard_run.awaiting_dep = None;
    state.environment.wizard_run.awaiting_task_id = None;
    if task.status != TaskStatus::Succeeded
        && !state.environment.wizard_run.failed.contains(&task.dep)
    {
        state.environment.wizard_run.failed.push(task.dep.clone());
    }
    advance_wizard(state)
}

fn fail_wizard_dep(state: &mut AppState, dep: &str) -> Vec<Effect> {
    if !state.environment.wizard_run.running
        || state.environment.wizard_run.awaiting_dep.as_deref() != Some(dep)
    {
        return Vec::new();
    }
    if !state
        .environment
        .wizard_run
        .failed
        .iter()
        .any(|failed| failed == dep)
    {
        state.environment.wizard_run.failed.push(dep.to_string());
    }
    state.environment.wizard_run.awaiting_dep = None;
    state.environment.wizard_run.awaiting_task_id = None;
    advance_wizard(state)
}

fn source_failure(state: &mut AppState, dep: &str, message: String) -> Vec<Effect> {
    state
        .environment
        .row_errors
        .insert(dep.to_string(), message.clone());
    let effects = fail_wizard_dep(state, dep);
    if effects.is_empty() && state.environment.wizard_run.running {
        // `fail_wizard_dep` returns an empty effect list when the failed
        // dependency was the last one; still keep the summary visible.
    }
    toast(state, ToastKind::Error, message);
    effects
}

fn update_server_event(state: &mut AppState, event: EventEnvelope) -> Vec<Effect> {
    match event.event_type.as_str() {
        "preferences.changed" => {
            if let Ok(preferences) = serde_json::from_value::<Preferences>(event.payload) {
                state.theme_mode = preferences.theme_mode;
                state.language = preferences.language;
                state.preferences = preferences;
                state.preferences_loaded = true;
                state.preferences_error = None;
                state.environment.set_sources(&state.preferences);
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
        _ => {}
    }
    Vec::new()
}

/// Pure root update: mutate state and return effects; never perform I/O.
pub fn update(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::ThemeSelected(mode) => {
            state.theme_mode = mode;
            state.preferences.theme_mode = mode;
            let patch = PreferencesPatch {
                theme_mode: Some(mode),
                ..PreferencesPatch::default()
            };
            preferences_patch(state, patch, false)
        }
        Action::LanguageSelected(language) => {
            state.language = language;
            state.preferences.language = language;
            let patch = PreferencesPatch {
                language: Some(language),
                ..PreferencesPatch::default()
            };
            preferences_patch(state, patch, false)
        }
        Action::ResetPreferences => {
            state.preferences = Preferences::default();
            state.theme_mode = ThemeMode::System;
            state.language = Language::ZhCn;
            state.environment.set_sources(&state.preferences);
            toast(
                state,
                ToastKind::Success,
                i18n::t(state.language, "settings.general.resetDone"),
            );
            preferences_patch(
                state,
                PreferencesPatch {
                    reset: Some(true),
                    ..PreferencesPatch::default()
                },
                true,
            )
        }
        Action::ToggleLeft => {
            state.shell.left_collapsed = !state.shell.left_collapsed;
            Vec::new()
        }
        Action::ToggleRight => {
            state.shell.right_collapsed = !state.shell.right_collapsed;
            Vec::new()
        }
        Action::SelectTool(tool) => {
            state.shell.active_tool = tool;
            Vec::new()
        }
        Action::SelectGroup(group) => {
            state.shell.settings_group = group;
            state.shell.active_tool = ToolId::Settings;
            Vec::new()
        }
        Action::ToggleSourceMenu(dep) => {
            state.environment.source_menu_open =
                if state.environment.source_menu_open.as_deref() == Some(dep.as_str()) {
                    None
                } else {
                    Some(dep)
                };
            Vec::new()
        }
        Action::SelectSource { dep, mode } => {
            state.environment.source_menu_open = None;
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            if state.environment.is_busy(&dep) {
                let message = "a task is already running for this dependency".to_string();
                state.environment.row_errors.insert(dep, message.clone());
                toast(state, ToastKind::Error, message);
                return Vec::new();
            }
            state.environment.row_errors.remove(&dep);
            vec![Effect::SelectSource { dep, mode }]
        }
        Action::SaveCustomPath { dep } => {
            let path = state.environment.draft_text(&dep).trim().to_string();
            if path.is_empty() {
                let message = i18n::t(state.language, "env.pathRequired").to_string();
                state.environment.row_errors.insert(dep, message.clone());
                toast(state, ToastKind::Error, message);
                return Vec::new();
            }
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            state.environment.row_errors.remove(&dep);
            vec![Effect::SetCustomPath { dep, path }]
        }
        Action::ResetSource(dep) => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            state.environment.row_errors.remove(&dep);
            vec![Effect::SelectSource {
                dep,
                mode: SourceMode::Auto,
            }]
        }
        Action::Recheck(dep) => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                if let Some(dep) = &dep {
                    state.environment.row_errors.insert(dep.clone(), message);
                } else {
                    state.environment.error = Some(message);
                }
                return Vec::new();
            }
            if let Some(dep) = &dep {
                state.environment.row_errors.remove(dep);
            }
            vec![Effect::Recheck { dep }]
        }
        Action::Install(dep) => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            if state.environment.is_busy(&dep) {
                let message = "a task is already running for this dependency".to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            state.environment.row_errors.remove(&dep);
            toast(
                state,
                ToastKind::Info,
                i18n::t(state.language, "env.installStarted"),
            );
            vec![Effect::Install(dep)]
        }
        Action::Uninstall(dep) => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            if state.environment.is_busy(&dep) {
                let message = "a task is already running for this dependency".to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            state.environment.row_errors.remove(&dep);
            toast(
                state,
                ToastKind::Info,
                i18n::t(state.language, "env.uninstallStarted"),
            );
            vec![Effect::Uninstall(dep)]
        }
        Action::Cancel(dep) => {
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                state.environment.row_errors.insert(dep, message);
                return Vec::new();
            }
            toast(
                state,
                ToastKind::Info,
                i18n::t(state.language, "env.cancelRequested"),
            );
            vec![Effect::Cancel(dep)]
        }
        Action::RetryDep(dep) => update(state, Action::Install(dep)),
        Action::OpenWizard => {
            state.environment.wizard_visible = true;
            state.environment.wizard_run = WizardRunState::default();
            state.environment.wizard = WizardState {
                required: true,
                completed: false,
                dismissed: false,
            };
            if state.base_url.is_some() {
                vec![Effect::WizardDone(WizardDoneAction::Reopen)]
            } else {
                Vec::new()
            }
        }
        Action::CloseWizard => {
            state.environment.wizard_visible = false;
            state.environment.wizard_run = WizardRunState::default();
            state.environment.wizard = WizardState {
                required: false,
                completed: false,
                dismissed: true,
            };
            if state.base_url.is_some() {
                vec![Effect::WizardDone(WizardDoneAction::Dismissed)]
            } else {
                Vec::new()
            }
        }
        Action::CompleteWizard => {
            state.environment.wizard_visible = false;
            state.environment.wizard_run = WizardRunState::default();
            state.environment.wizard = WizardState {
                required: false,
                completed: true,
                dismissed: false,
            };
            if state.base_url.is_some() {
                vec![Effect::WizardDone(WizardDoneAction::Completed)]
            } else {
                Vec::new()
            }
        }
        Action::WizardStart => start_wizard_run(state),
        Action::ClearToast(id) => {
            state.clear_toast(id);
            Vec::new()
        }
        Action::BootstrapLoaded(data) => {
            let BootstrapData {
                health,
                preferences,
                env,
            } = data;
            state.connection = ConnectionState::Connected(HealthInfo {
                port: health.port,
                data_dir: health.data_dir,
                version: health.version,
            });
            state.theme_mode = preferences.theme_mode;
            state.language = preferences.language;
            state.preferences = preferences;
            state.preferences_loaded = true;
            state.preferences_error = None;
            state.environment.set_sources(&state.preferences);
            apply_env(state, env, true);
            Vec::new()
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
            state.theme_mode = preferences.theme_mode;
            state.language = preferences.language;
            state.preferences = preferences;
            state.preferences_loaded = true;
            state.preferences_error = None;
            state.environment.set_sources(&state.preferences);
            if refresh_env {
                state.environment.loading = true;
                vec![Effect::FetchEnv]
            } else {
                Vec::new()
            }
        }
        Action::PreferencesFailed(message) => {
            state.preferences_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::EnvLoaded(env) => {
            apply_env(state, env, false);
            state.environment.row_errors.clear();
            Vec::new()
        }
        Action::EnvFailed(message) => {
            state.environment.loading = false;
            state.environment.error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::EnvStatusChanged { deps, tasks } => {
            apply_status(state, deps, tasks);
            Vec::new()
        }
        Action::EnvTaskUpdated(task) => handle_task_update(state, task),
        Action::WizardDoneResult(wizard) => {
            state.environment.wizard = wizard;
            state.environment.wizard_initialized = true;
            state.environment.wizard_visible = state.environment.wizard.required;
            Vec::new()
        }
        Action::WizardFailed(message) => {
            state.environment.wizard_run.error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::RequestFailed { dep, message } => {
            if let Some(dep) = dep {
                source_failure(state, &dep, message)
            } else {
                state.environment.error = Some(message.clone());
                toast(state, ToastKind::Error, message);
                Vec::new()
            }
        }
        Action::ServerEvent(event) => update_server_event(state, event),
        Action::WsConnected(connected) => {
            state.ws_connected = connected;
            Vec::new()
        }
    }
}

/// Reduce then execute returned Effects off the frame thread.
pub fn dispatch(state: &mut AppState, action: Action) {
    let effects = update(state, action);
    ops::execute_async(state, effects);
}

/// Shared helper for fixtures: apply a list of actions without effects.
pub fn apply_silent(state: &mut AppState, actions: impl IntoIterator<Item = Action>) {
    for action in actions {
        let _ = update(state, action);
    }
}

/// Reduce an incoming worker batch and run any follow-up effects.
pub fn receive_batch(state: &mut AppState, actions: Vec<Action>) {
    let mut effects = Vec::new();
    for action in actions {
        effects.extend(update(state, action));
    }
    ops::execute_async(state, effects);
}

/// Reset only the shell state (used by scenes/tests).
pub fn reset_shell(state: &mut AppState) {
    state.shell = ShellState::default();
}

/// Expose fixture environment data as a plain value for tests.
pub fn fixture_environment() -> EnvironmentUiState {
    EnvironmentUiState::default()
}
