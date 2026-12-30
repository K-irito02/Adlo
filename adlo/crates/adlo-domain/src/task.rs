//! Pure environment task state machine.

use adlo_protocol::{EnvTask, TaskAction, TaskStatus};
use thiserror::Error;

/// Invalid task transition or conflicting active task.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum TaskError {
    #[error("a {action:?} task is already running for {dep}")]
    Conflict { dep: String, action: TaskAction },
    #[error("task is not running")]
    NotRunning,
    #[error("progress must be within 0..=1")]
    InvalidProgress,
}

/// Start a task unless the same dependency already has a running task.
pub fn start_task(
    existing: Option<&EnvTask>,
    dep: &str,
    action: TaskAction,
    id: impl Into<String>,
    attempt: u32,
) -> Result<EnvTask, TaskError> {
    if let Some(task) = existing.filter(|task| task.is_running() && task.dep == dep) {
        return Err(TaskError::Conflict {
            dep: dep.into(),
            action: task.action,
        });
    }
    Ok(EnvTask::running(id, dep, action, attempt))
}

pub fn task_progress(task: &mut EnvTask, progress: f32) -> Result<(), TaskError> {
    if !task.is_running() {
        return Err(TaskError::NotRunning);
    }
    if !(0.0..=1.0).contains(&progress) {
        return Err(TaskError::InvalidProgress);
    }
    task.progress = task.progress.max(progress);
    Ok(())
}

pub fn task_succeed(task: &mut EnvTask) -> Result<(), TaskError> {
    if !task.is_running() {
        return Err(TaskError::NotRunning);
    }
    task.status = TaskStatus::Succeeded;
    task.progress = 1.0;
    task.error = None;
    Ok(())
}

pub fn task_fail(task: &mut EnvTask, error: impl Into<String>) -> Result<(), TaskError> {
    if !task.is_running() {
        return Err(TaskError::NotRunning);
    }
    task.status = TaskStatus::Failed;
    task.error = Some(error.into());
    Ok(())
}

pub fn task_cancel(task: &mut EnvTask) -> Result<(), TaskError> {
    if !task.is_running() {
        return Err(TaskError::NotRunning);
    }
    task.status = TaskStatus::Cancelled;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_runs_progress_succeeds() {
        let mut task = start_task(None, "node", TaskAction::Install, "t1", 1).unwrap();
        assert_eq!(task.status, TaskStatus::Running);
        task_progress(&mut task, 0.4).unwrap();
        assert_eq!(task.progress, 0.4);
        task_progress(&mut task, 0.2).unwrap();
        assert_eq!(task.progress, 0.4, "progress never moves backwards");
        task_succeed(&mut task).unwrap();
        assert_eq!(task.status, TaskStatus::Succeeded);
        assert_eq!(task.progress, 1.0);
        assert!(task_succeed(&mut task).is_err());
        assert!(task_cancel(&mut task).is_err());
    }

    #[test]
    fn running_task_blocks_same_dependency() {
        let task = EnvTask::running("t1", "node", TaskAction::Install, 1);
        let err = start_task(Some(&task), "node", TaskAction::Uninstall, "t2", 2).unwrap_err();
        assert!(matches!(err, TaskError::Conflict { .. }));
        let other = start_task(Some(&task), "git", TaskAction::Install, "t2", 1).unwrap();
        assert_eq!(other.dep, "git");
    }

    #[test]
    fn failure_records_error_and_cancel_is_terminal() {
        let mut task = EnvTask::running("t1", "cef", TaskAction::Install, 1);
        task_fail(&mut task, "download unavailable").unwrap();
        assert_eq!(task.status, TaskStatus::Failed);
        assert_eq!(task.error.as_deref(), Some("download unavailable"));
        assert!(task_progress(&mut task, 0.5).is_err());

        let mut second = EnvTask::running("t2", "node", TaskAction::Install, 1);
        task_cancel(&mut second).unwrap();
        assert_eq!(second.status, TaskStatus::Cancelled);
        assert!(task_fail(&mut second, "late").is_err());
    }

    #[test]
    fn invalid_progress_is_rejected() {
        let mut task = EnvTask::running("t1", "node", TaskAction::Install, 1);
        assert_eq!(
            task_progress(&mut task, 1.2),
            Err(TaskError::InvalidProgress)
        );
        assert!(task_progress(&mut task, f32::NAN).is_err());
    }
}
