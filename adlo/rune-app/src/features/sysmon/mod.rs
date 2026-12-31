//! System-monitor UI state plus its shell rendering. Snapshot sampling remains
//! server-owned; polling cadence and visibility pauses live in `poll_state`.

pub mod view;

use adlo_protocol::SystemSnapshot;

pub const EXPANDED_INTERVAL_SECS: f64 = 1.0;
pub const COLLAPSED_INTERVAL_SECS: f64 = 2.0;

pub struct SysmonUiState {
    pub snapshot: Option<SystemSnapshot>,
    pub loading: bool,
    pub error: Option<String>,
    /// Native window focus; edited by `App::on_focus`.
    pub window_focused: bool,
    /// Next logical-clock poll deadline; `None` means poll immediately when active.
    pub next_due: Option<f64>,
    pub was_active: bool,
}

impl Default for SysmonUiState {
    fn default() -> Self {
        Self {
            snapshot: None,
            loading: false,
            error: None,
            window_focused: true,
            next_due: None,
            was_active: false,
        }
    }
}

impl SysmonUiState {
    pub fn interval(&self, collapsed: bool) -> f64 {
        if collapsed {
            COLLAPSED_INTERVAL_SECS
        } else {
            EXPANDED_INTERVAL_SECS
        }
    }
}
