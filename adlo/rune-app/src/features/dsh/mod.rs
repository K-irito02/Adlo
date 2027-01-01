//! DSH runtime UI state, open/restart confirmation dialogs and view helpers.

pub mod view;

use adlo_protocol::{DshPortOccupiedInfo, HarnessRunningInfo};

/// Runtime state for DSH launch/restart/port-conflict flows (R6c).
#[derive(Clone, Debug, Default)]
pub struct DshUiState {
    /// A `/dsh/running` poll has returned at least once.
    pub loaded: bool,
    /// A running-state poll is in flight.
    pub loading: bool,
    pub poll_generation: u64,
    pub running: Option<HarnessRunningInfo>,
    pub starting: bool,
    /// Last captured authenticated entry URL (may contain `?token=`).
    pub last_url: Option<String>,
    /// `/dsh/open` request in flight.
    pub opening: bool,
    pub open_generation: u64,
    /// `/dsh/restart` request in flight.
    pub restarting: bool,
    pub restart_generation: u64,
    /// Port-conflict confirmation dialog payload (set when open returns
    /// `port_occupied` and the user has not decided yet).
    pub port_occupant: Option<DshPortOccupiedInfo>,
    /// Restart confirmation dialog open flag.
    pub restart_confirm_open: bool,
    /// Last localized runtime/open/restart error.
    pub error: Option<String>,
    /// Next polling deadline (seconds on the Rune clock).
    pub next_poll_at: Option<f64>,
}

impl DshUiState {
    pub fn busy(&self) -> bool {
        self.opening || self.restarting
    }

    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    pub fn active(&self) -> bool {
        self.starting || self.opening || self.restarting
    }
}
