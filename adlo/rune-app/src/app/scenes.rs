//! Deterministic scene fixtures for the M0/M1 screens. Live scenes leave
//! `base_url` untouched: when `ADLO_SERVER_URL` / `ADLO_SERVER_PORT` is set
//! (`ADLO_SERVER_PORT`), setup replaces fixture data with real server data.

use std::collections::BTreeMap;

use adlo_protocol::{
    ENV_DEP_KEYS, EnvDepStatus, EnvStatusKind, EnvTask, SourceMode, TaskAction, TaskStatus,
    WizardState,
};

use crate::app::state::{
    AppState, ConnectionState, EnvironmentUiState, HealthInfo, Screen, SettingsGroup, ToolId,
    WizardRunState,
};

fn fixture_connected(state: &mut AppState) {
    state.connection = ConnectionState::Connected(HealthInfo {
        port: 0,
        data_dir: "fixture-adlo-data".to_string(),
        version: adlo_protocol::APP_VERSION.to_string(),
    });
    state.ws_connected = true;
    state.preferences_loaded = true;
}

fn modes() -> Vec<SourceMode> {
    vec![
        SourceMode::Auto,
        SourceMode::System,
        SourceMode::Host,
        SourceMode::Custom,
    ]
}

#[allow(clippy::too_many_arguments)]
fn dep(
    key: &str,
    version: Option<&str>,
    baseline: &str,
    status: EnvStatusKind,
    effective: Option<SourceMode>,
    mode: SourceMode,
    path: Option<&str>,
    error: Option<&str>,
    custom_path: Option<&str>,
) -> EnvDepStatus {
    EnvDepStatus {
        key: key.to_string(),
        version: version.map(str::to_string),
        baseline: baseline.to_string(),
        status,
        effective,
        mode,
        supported_modes: modes(),
        path: path.map(str::to_string),
        error: error.map(str::to_string),
        custom_path: custom_path.map(str::to_string),
    }
}

fn fixture_deps(with_task: bool) -> (Vec<EnvDepStatus>, Vec<EnvTask>) {
    let deps = vec![
        dep(
            "node",
            Some("24.22.1"),
            "24.22.1",
            EnvStatusKind::Ready,
            Some(SourceMode::Host),
            SourceMode::Auto,
            Some("C:/Adlo/data/env-hosted/node/24.22.1/node.exe"),
            None,
            None,
        ),
        dep(
            "git",
            Some("2.56.0"),
            "2.56.0",
            EnvStatusKind::Ready,
            Some(SourceMode::System),
            SourceMode::System,
            Some("C:/Program Files/Git/cmd/git.exe"),
            None,
            None,
        ),
        dep(
            "bash",
            Some("5.2.37"),
            "",
            EnvStatusKind::Ready,
            Some(SourceMode::System),
            SourceMode::Auto,
            Some("C:/Program Files/Git/bin/bash.exe"),
            None,
            None,
        ),
        dep(
            "cef",
            None,
            "158.1.0",
            EnvStatusKind::Invalid,
            None,
            SourceMode::Custom,
            None,
            Some("missing required CEF file: Adlo Browser Engine/libcef.dll"),
            Some("D:/tools/cef-158.1.0"),
        ),
        dep(
            "dsh",
            None,
            "",
            EnvStatusKind::Missing,
            None,
            SourceMode::Host,
            None,
            Some("dsh is not installed from the host source"),
            None,
        ),
        dep(
            "opencode",
            Some("1.4.0"),
            "",
            EnvStatusKind::Ready,
            Some(SourceMode::System),
            SourceMode::Auto,
            Some("C:/Users/demo/.local/bin/opencode.exe"),
            None,
            None,
        ),
    ];
    let tasks = if with_task {
        vec![EnvTask {
            id: "fixture-dsh-task".to_string(),
            dep: "dsh".to_string(),
            action: TaskAction::Install,
            status: TaskStatus::Running,
            progress: 0.62,
            error: None,
            attempt: 1,
        }]
    } else {
        Vec::new()
    };
    (deps, tasks)
}

fn fixture_environment(state: &mut AppState, with_task: bool) {
    let (deps, tasks) = fixture_deps(with_task);
    state.environment = EnvironmentUiState {
        loading: false,
        deps,
        tasks,
        error: None,
        row_errors: BTreeMap::new(),
        drafts: BTreeMap::new(),
        source_menu_open: None,
        wizard: WizardState {
            required: false,
            completed: true,
            dismissed: false,
        },
        wizard_visible: false,
        wizard_initialized: true,
        suppress_wizard_autoshow: true,
        wizard_run: WizardRunState::default(),
    };
    state.environment.sync_drafts();
}

fn hide_wizard(state: &mut AppState) {
    state.environment.wizard_visible = false;
    state.environment.wizard_initialized = true;
    state.environment.suppress_wizard_autoshow = true;
}

/// M0 connection scene. With no server it shows a deterministic connected
/// fixture; with `ADLO_SERVER_URL` set, setup replaces it with real health.
pub fn scene_base(state: &mut AppState) {
    fixture_connected(state);
    state.screen = Screen::Base;
    hide_wizard(state);
    state.environment.loading = false;
}

/// Component gallery in either `--theme light|dark`.
pub fn scene_gallery(state: &mut AppState) {
    state.screen = Screen::Gallery;
    fixture_connected(state);
}

/// M1 shell skeleton.
pub fn scene_shell(state: &mut AppState) {
    state.screen = Screen::Shell;
    fixture_connected(state);
    hide_wizard(state);
    state.environment.loading = false;
    state.shell = Default::default();
}

/// Settings General scene.
pub fn scene_settings_general(state: &mut AppState) {
    state.screen = Screen::Shell;
    fixture_connected(state);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::General;
    fixture_environment(state, false);
}

/// Settings Environment scene with six rows, CEF error, custom input and a
/// running task.
pub fn scene_settings_environment(state: &mut AppState) {
    state.screen = Screen::Shell;
    fixture_connected(state);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::Environment;
    fixture_environment(state, true);
    if let Some(draft) = state.environment.drafts.get_mut("cef") {
        draft.text = "D:/tools/cef-158.1.0".to_string();
    }
}

/// First-run wizard scene (fresh data root semantics, mixed statuses and
/// failed summary).
pub fn scene_wizard(state: &mut AppState) {
    state.screen = Screen::Shell;
    fixture_connected(state);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::Environment;
    fixture_environment(state, false);
    let (mut deps, _) = fixture_deps(false);
    for dep in &mut deps {
        dep.mode = SourceMode::Auto;
        if dep.key == "git" {
            dep.status = EnvStatusKind::Missing;
            dep.version = None;
        }
        dep.effective = match dep.status {
            EnvStatusKind::Ready => Some(SourceMode::System),
            _ => None,
        };
        if dep.status != EnvStatusKind::Ready {
            dep.path = None;
            dep.error = Some(format!(
                "{} is not installed; the host install source is unavailable",
                dep.key
            ));
        }
    }
    let tasks = vec![
        EnvTask {
            id: "fixture-git-task".to_string(),
            dep: "git".to_string(),
            action: TaskAction::Install,
            status: TaskStatus::Failed,
            progress: 0.25,
            error: Some("host install source unavailable for git".to_string()),
            attempt: 1,
        },
        EnvTask {
            id: "fixture-cef-task".to_string(),
            dep: "cef".to_string(),
            action: TaskAction::Install,
            status: TaskStatus::Cancelled,
            progress: 0.1,
            error: None,
            attempt: 1,
        },
    ];
    state.environment = EnvironmentUiState {
        loading: false,
        deps,
        tasks,
        error: None,
        row_errors: BTreeMap::new(),
        drafts: BTreeMap::new(),
        source_menu_open: None,
        wizard: WizardState {
            required: true,
            completed: false,
            dismissed: false,
        },
        wizard_visible: true,
        wizard_initialized: true,
        suppress_wizard_autoshow: false,
        wizard_run: WizardRunState {
            running: false,
            awaiting_dep: None,
            awaiting_task_id: None,
            attempted: vec!["git".into(), "cef".into()],
            failed: vec!["git".into(), "cef".into()],
            error: None,
        },
    };
    state.environment.sync_drafts();
}

/// A wizard scene where some dependencies are already ready (used by tests).
pub fn fixture_all_ready(state: &mut AppState) {
    let (mut deps, _) = fixture_deps(false);
    for dep in &mut deps {
        dep.status = EnvStatusKind::Ready;
        dep.error = None;
        dep.effective = Some(SourceMode::System);
    }
    state.environment.deps = deps;
    state.environment.tasks.clear();
    state.environment.sync_drafts();
}

#[allow(dead_code)]
fn _six_keys() -> [&'static str; 6] {
    ENV_DEP_KEYS
}
