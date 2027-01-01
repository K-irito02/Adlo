//! R4b terminal hosts aligned to the legacy TerminalPanel baseline. The right
//! panel owns a 180px terminal directory and a 41px context toolbar; the center
//! host has a 31px toolbar and shares the active real PTY session. Split panes,
//! profile detection and full VT rendering remain later terminal slices.

mod add_pane;
mod body;
mod center;
mod controls;
mod geometry;
mod group_menu;
mod input;
mod layout_card;
mod menus;
mod navigator;
mod scroll;
mod split;
mod toolbar;

const TERMINAL_PADDING: f32 = 8.0;
const TERMINAL_CELL_WIDTH: f32 = 6.9;
const TERMINAL_CELL_HEIGHT: f32 = 16.0;

pub use center::{center_view, view};
pub use geometry::active_host;
pub use input::terminal_on_ime;

pub(crate) use add_pane::terminal_add_pane_pointer_move_any;
#[allow(unused_imports)]
pub(crate) use controls::{workspace_by_id, workspace_id_by_name, workspace_name_for_cwd};
#[cfg(test)]
pub(crate) use geometry::grid_for_rect;
#[allow(unused_imports)]
pub(crate) use geometry::{
    clipboard_paste_payload, grid_for_rect_with_font, host_input, host_running,
    host_search_matches, host_session, host_snapshot, paste_target_for_focus, split_direction_at,
    terminal_ansi_color, terminal_line_decorations, terminal_line_text, terminal_preedit_overlay,
    terminal_screen_bg, terminal_screen_fg, terminal_selection_color, terminal_style_spans,
    terminal_style_spans_for,
};
#[allow(unused_imports)]
pub(crate) use input::cursor_from_mouse_shape;
