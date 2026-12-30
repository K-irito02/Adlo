//! Environment presentation helpers over the shared protocol model.

use adlo_protocol::{EnvStatusKind, SourceMode, TaskStatus};

use crate::kit::widgets::Tone;

pub use crate::app::state::{DEP_ORDER, dep_label};

pub fn status_label_key(status: EnvStatusKind) -> &'static str {
    match status {
        EnvStatusKind::Ready => "env.status.ready",
        EnvStatusKind::Outdated => "env.status.outdated",
        EnvStatusKind::Missing => "env.status.missing",
        EnvStatusKind::Invalid => "env.status.invalid",
    }
}

pub fn status_tone(status: EnvStatusKind) -> Tone {
    match status {
        EnvStatusKind::Ready => Tone::Success,
        EnvStatusKind::Outdated => Tone::Warning,
        EnvStatusKind::Missing => Tone::Neutral,
        EnvStatusKind::Invalid => Tone::Danger,
    }
}

pub fn task_status_label_key(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Idle => "env.task.idle",
        TaskStatus::Running => "env.task.running",
        TaskStatus::Succeeded => "env.task.succeeded",
        TaskStatus::Failed => "env.task.failed",
        TaskStatus::Cancelled => "env.task.cancelled",
    }
}

pub fn source_modes() -> [SourceMode; 4] {
    [
        SourceMode::Auto,
        SourceMode::System,
        SourceMode::Host,
        SourceMode::Custom,
    ]
}

pub fn mode_label_key(mode: SourceMode) -> &'static str {
    match mode {
        SourceMode::Auto => "env.mode.auto",
        SourceMode::System => "env.mode.system",
        SourceMode::Host => "env.mode.host",
        SourceMode::Custom => "env.mode.custom",
    }
}
