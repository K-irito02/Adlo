//! R4a terminal panel state: one real PTY session with polled screen snapshots.
//! Multi-tab/split panes, center-terminal hosting and dynamic resize are later
//! terminal slices; this module never fabricates terminal output.

mod graphics;
mod layout;
mod menus;
mod pane_ops;
mod prefs;
mod saved;
mod search;
mod session;
mod state;
mod wsl;

pub mod view;

pub const TERMINAL_FONT_SIZE_DEFAULT: u16 = 13;
pub const TERMINAL_FONT_SIZE_MIN: u16 = 10;
pub const TERMINAL_FONT_SIZE_MAX: u16 = 24;
/// Legacy navigator id for the synthetic "default terminal directory" group.
pub const TERMINAL_INDEPENDENT_GROUP_ID: &str = "__independent__";

pub use graphics::{TerminalGraphicEntry, decode_terminal_graphics};
pub use layout::{PaneDivider, PaneLayoutMode, PaneNode, PaneOrientation, PaneRect};
pub use menus::{TerminalGroupMenu, TerminalTabMenu};
pub use pane_ops::{
    TerminalFreeDrag, TerminalLayoutCardDrag, TerminalLayoutCardState, TerminalSplitPending,
};
pub use prefs::{TerminalDisplayPreferences, TerminalPreferences};
pub use saved::{
    SavedPaneLayout, SavedTerminalLocation, SavedTerminalPane, SavedTerminalTab,
    TerminalRestoreActive,
};
pub use search::{TerminalSearchMatch, find_line_matches, search_snapshot};
pub use session::{
    center_session_id, is_supported_profile, shell_display_name, shell_profiles,
    supported_shell_ids, wsl_distro_name,
};
#[cfg(test)]
pub use state::TerminalTestTrace;
pub use state::{
    TerminalImePreedit, TerminalResizePending, TerminalRestartPending, TerminalScrollMetrics,
    TerminalUiState,
};
pub use wsl::{
    InjectedWslProfile, WslProbeContext, WslProbeIntent, WslProbePending, WslProfileStatus,
    WslSettingsRow,
};

pub(crate) use layout::{auto_grid_tree, auto_rect_for_index};
pub(crate) use search::terminal_row_links;
#[cfg(test)]
pub(crate) use search::terminal_url_links;
