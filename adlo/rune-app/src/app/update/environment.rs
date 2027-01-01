//! environment and wizard actions

use super::shared::*;
use super::*;

pub(super) fn apply_env(state: &mut AppState, env: EnvStatusResponse, initial: bool) {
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

pub(super) fn apply_status(
    state: &mut AppState,
    deps: Vec<adlo_protocol::EnvDepStatus>,
    tasks: Vec<EnvTask>,
) {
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
pub(super) fn advance_wizard(state: &mut AppState) -> Vec<Effect> {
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

pub(super) fn start_wizard_run(state: &mut AppState) -> Vec<Effect> {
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

pub(super) fn handle_task_update(state: &mut AppState, task: EnvTask) -> Vec<Effect> {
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

pub(super) fn fail_wizard_dep(state: &mut AppState, dep: &str) -> Vec<Effect> {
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

pub(super) fn source_failure(state: &mut AppState, dep: &str, message: String) -> Vec<Effect> {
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

/// Reduce environment and wizard actions actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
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
        Action::RecheckDeps(deps) => {
            if deps.is_empty() {
                return Vec::new();
            }
            if state.base_url.is_none() {
                let message = i18n::t(state.language, "env.offline").to_string();
                for dep in &deps {
                    state
                        .environment
                        .row_errors
                        .insert(dep.clone(), message.clone());
                }
                return Vec::new();
            }
            for dep in &deps {
                state.environment.row_errors.remove(dep);
            }
            vec![Effect::RecheckDeps { deps }]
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
            if state.environment.wizard_run.failed.is_empty()
                && state.environment.wizard_run.attempted.is_empty()
            {
                state.environment.wizard_run = WizardRunState::default();
            }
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
            state.environment.wizard_run.running = false;
            state.environment.wizard_run.awaiting_dep = None;
            state.environment.wizard_run.awaiting_task_id = None;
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
        Action::WizardStart => {
            state.environment.wizard_run = WizardRunState::default();
            start_wizard_run(state)
        }
        Action::WizardRetryFailed => {
            if state.environment.wizard_run.running {
                return Vec::new();
            }
            let failed = state.environment.wizard_run.failed.clone();
            if failed.is_empty() {
                return Vec::new();
            }
            state
                .environment
                .wizard_run
                .attempted
                .retain(|dep| !failed.contains(dep));
            state.environment.wizard_run.failed.clear();
            state.environment.wizard_run.awaiting_dep = None;
            state.environment.wizard_run.awaiting_task_id = None;
            state.environment.wizard_run.error = None;
            state.environment.wizard_run.running = true;
            advance_wizard(state)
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
        _ => unreachable!("environment received an action outside its domain"),
    }
}
