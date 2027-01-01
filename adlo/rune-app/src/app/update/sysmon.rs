//! system monitor actions

use super::shared::*;
use super::*;

/// Reduce system monitor actions actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::SysmonCollapsedToggle => {
            state.shell.sysmon_collapsed = !state.shell.sysmon_collapsed;
            state.sysmon.next_due = None;
            persist_ui(state)
        }
        Action::SysmonPoll => {
            if state.base_url.is_none() {
                return Vec::new();
            }
            if state.sysmon.snapshot.is_none() {
                state.sysmon.loading = true;
            }
            vec![Effect::FetchSysmon]
        }
        Action::SysmonLoaded(snapshot) => {
            state.sysmon.snapshot = Some(snapshot);
            state.sysmon.loading = false;
            state.sysmon.error = None;
            Vec::new()
        }
        Action::SysmonFailed(message) => {
            state.sysmon.loading = false;
            state.sysmon.error = Some(message);
            Vec::new()
        }
        _ => unreachable!("sysmon received an action outside its domain"),
    }
}
