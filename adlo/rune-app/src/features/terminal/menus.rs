//! Tab and directory-group menu state and open/close helpers.

use super::state::TerminalUiState;

#[derive(Clone, Debug, PartialEq)]
pub struct TerminalTabMenu {
    pub session_id: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerminalGroupMenu {
    /// Displayed group name (workspace name or the localized independent group).
    pub group: String,
    /// `None` for the independent/default directory group.
    pub workspace_id: Option<String>,
    /// Element key of the group's more button, used to anchor the menu.
    pub anchor: String,
    /// Right-click position (window points) when opened from the group name;
    /// the legacy menu sits at x + 4, y instead of beside the more button.
    pub pointer: Option<(f32, f32)>,
    pub default_submenu_open: bool,
    /// Pending 150 ms hide deadline after leaving the default-profile row or
    /// its submenu, matching the legacy delayed close.
    pub default_submenu_hide_at: Option<f64>,
}

impl TerminalUiState {
    pub fn more_menu_open_for(&self, prefix: &str) -> bool {
        self.more_menu_open && self.more_menu_host.as_deref() == Some(prefix)
    }

    pub fn close_more_menu(&mut self) {
        self.more_menu_open = false;
        self.more_menu_host = None;
    }

    pub fn add_pane_menu_open_for(&self, prefix: &str) -> bool {
        self.add_pane_menu_host.as_deref() == Some(prefix)
    }

    pub fn close_add_pane_menu(&mut self) {
        self.add_pane_menu_host = None;
    }

    pub fn close_tab_menu(&mut self) {
        self.tab_menu = None;
    }

    pub fn close_group_menu(&mut self) {
        self.group_menu = None;
    }
}
