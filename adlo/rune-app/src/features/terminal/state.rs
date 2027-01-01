//! Terminal UI state model and basic session/tab accessors.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use adlo_protocol::{TerminalSessionInfo, TerminalSnapshot, WslDetectionResult};
use rune::TextEdit;

use super::layout::{PaneLayoutMode, PaneNode, PaneRect};
use super::menus::{TerminalGroupMenu, TerminalTabMenu};
use super::pane_ops::{TerminalFreeDrag, TerminalLayoutCardState, TerminalSplitPending};
use super::prefs::TerminalDisplayPreferences;
use super::saved::{SavedPaneLayout, SavedTerminalTab, TerminalRestoreActive};
use super::wsl::{InjectedWslProfile, WslProbePending};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalResizePending {
    pub session_id: String,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalRestartPending {
    pub old_session_id: String,
    pub title: Option<String>,
    /// The replacement session belongs to an independent center tab.
    pub center: bool,
}

#[derive(Default)]
pub struct TerminalUiState {
    pub sessions: Vec<TerminalSessionInfo>,
    /// Sessions whose owning tab lives in the center strip. The legacy data
    /// model keeps one terminal tab list with a location per tab; the Rune
    /// snapshot keeps the sessions shared and tracks center ownership here.
    pub center_sessions: BTreeSet<String>,
    pub snapshots: BTreeMap<String, TerminalSnapshot>,
    pub active_session_id: Option<String>,
    pub creating: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub input: TextEdit,
    pub sending: bool,
    pub pending_input: Option<String>,
    /// Whether the in-flight input belongs to the center host draft.
    pub pending_input_center: bool,
    /// Center terminal input draft, independent from the right panel draft.
    pub center_input: TextEdit,
    pub auto_started: bool,
    pub next_poll_at: Option<f64>,
    pub preferred_shell: Option<String>,
    pub preferred_workspace: Option<String>,
    pub center_terminal_profile: Option<String>,
    pub center_workspace_id: Option<String>,
    pub default_terminal_profile: Option<String>,
    pub workspace_default_profiles: BTreeMap<String, String>,
    pub selector_menu_open: bool,
    pub more_menu_open: bool,
    pub more_menu_host: Option<String>,
    /// Keyboard-invoked four-direction split menu (host prefix).
    pub add_pane_menu_host: Option<String>,
    /// Pointer-hovered split direction for the add-pane tooltip (prefix, direction).
    pub add_pane_hover: Option<(String, String, [f32; 4])>,
    /// Host whose add-pane button should regain focus once the split's new
    /// pane mounts (the button is disabled while the PTY is being created).
    pub add_pane_focus_pending: Option<String>,
    /// Legacy tab context menu anchored at the secondary-click position.
    pub tab_menu: Option<TerminalTabMenu>,
    pub group_menu: Option<TerminalGroupMenu>,
    pub navigator_collapsed: bool,
    pub navigator_active_workspace: Option<String>,
    pub collapsed_groups: BTreeSet<String>,
    pub center_chooser_open: bool,
    /// The in-flight create belongs to the center terminal chooser.
    pub center_create_pending: bool,
    /// Center tab selected when the in-flight create was submitted, so a later
    /// tab switch while the PTY is starting cannot redirect the new session.
    pub center_create_tab_id: Option<String>,
    /// Split tabs only: tab root session id -> all pane session ids. A plain
    /// single-pane tab has no entry and behaves as a one-pane group.
    pub tab_panes: BTreeMap<String, Vec<String>>,
    /// Focused pane for each split tab.
    pub pane_active: BTreeMap<String, String>,
    /// Equal-mode split tree for each split tab.
    pub tab_layouts: BTreeMap<String, PaneNode>,
    /// Equal (automatic tree) vs free (arbitrary rects) layout per tab.
    pub tab_layout_modes: BTreeMap<String, PaneLayoutMode>,
    /// Free-mode normalized rectangles per tab. Missing entries fall back to
    /// rectangles derived from the equal-mode tree.
    pub free_pane_rects: BTreeMap<String, BTreeMap<String, PaneRect>>,
    /// Restored per-tab layouts waiting for their live pane identities to be
    /// available again. Active tabs override these on the next UI-state write.
    pub saved_pane_layouts: BTreeMap<String, SavedPaneLayout>,
    /// Saved tab descriptors from the last complete session, plus the queue that
    /// is recreated with fresh PTY identities after bootstrap.
    pub saved_tabs: Vec<SavedTerminalTab>,
    pub saved_active_panel_root: Option<String>,
    pub saved_active_center_root: Option<String>,
    pub restore_queue: VecDeque<SavedTerminalTab>,
    pub restore_active: Option<TerminalRestoreActive>,
    pub restore_target_panel: Option<String>,
    pub restore_target_center: Option<String>,
    /// Last measured host rect for each split tab (w/h drive divider drags).
    pub split_rects: BTreeMap<String, [f32; 4]>,
    /// In-flight free pane move/resize gesture.
    pub free_drag: Option<TerminalFreeDrag>,
    /// Pane display labels and identity colors used by the layout card.
    pub pane_labels: BTreeMap<String, String>,
    pub pane_colors: BTreeMap<String, usize>,
    pub layout_card: TerminalLayoutCardState,
    /// In-flight split/tab-create panes. `TerminalSessionCreated` appends the
    /// new PTY to this tab instead of creating a new tab.
    pub split_pending: Option<TerminalSplitPending>,
    /// Per-pane measured rects and grid sizes for independent PTY resizing.
    pub pane_rects: BTreeMap<String, [f32; 4]>,
    pub pane_viewports: BTreeMap<String, (u16, u16)>,
    pub pane_resize_pending: BTreeMap<String, TerminalResizePending>,
    /// The pane temporarily maximized inside its host, if any.
    pub maximized_pane: Option<String>,
    pub available_profiles: Vec<String>,
    pub profiles_loaded: bool,
    pub profiles_loading: bool,
    pub profiles_error: Option<String>,
    pub wsl_injected_profiles: Vec<InjectedWslProfile>,
    pub wsl_detection_result: Option<WslDetectionResult>,
    pub wsl_detecting: bool,
    pub wsl_detection_failed: bool,
    pub wsl_detection_error: Option<String>,
    pub wsl_detection_generation: u64,
    /// In-flight stale-WSL guard. Its request id invalidates detached results.
    pub wsl_probe: Option<WslProbePending>,
    pub wsl_probe_serial: u64,
    pub session_titles: BTreeMap<String, String>,
    pub renaming_session_id: Option<String>,
    pub rename_input: TextEdit,
    /// Last viewport measured by the active Rune terminal host, in columns/rows.
    pub viewport: Option<(u16, u16)>,
    /// The in-flight resize request; its result is matched by session and size.
    pub resize_pending: Option<TerminalResizePending>,
    /// Display preferences shared by the right panel and center terminal.
    pub display: TerminalDisplayPreferences,
    /// Populated only when an in-flight create replaces an existing session.
    pub restarting: Option<TerminalRestartPending>,
    /// A replaced tab was closed while its new PTY was still being created.
    pub discard_next_create: bool,
    /// The last screen rect measured by the controlling host, used to reflow
    /// the PTY grid immediately when the font size changes.
    pub viewport_rect: Option<[f32; 4]>,
    /// Renderer-side search over the cached snapshot (scrollback + screen).
    pub search_open: bool,
    pub search_host: Option<String>,
    pub search_input: TextEdit,
    /// Zero-based index into `search_snapshot` matches.
    pub search_current: usize,
    /// Query that `search_current` was computed against.
    pub search_index_query: String,
    /// Key of the terminal screen that currently owns keyboard focus.
    pub cursor_focus: Option<String>,
    /// Reference clock for the legacy 600ms cursor blink interval.
    pub cursor_blink_epoch: f64,
    /// Current blink-off phase for focused blinking cursors.
    pub cursor_blink_hidden: bool,
}

impl TerminalUiState {
    pub fn panel_sessions(&self) -> impl Iterator<Item = &TerminalSessionInfo> {
        self.sessions.iter().filter(|session| {
            self.is_tab_root(&session.session_id)
                && !self.center_sessions.contains(&session.session_id)
        })
    }

    pub fn has_panel_sessions(&self) -> bool {
        self.panel_sessions().next().is_some()
    }

    pub fn is_center_session(&self, session_id: &str) -> bool {
        self.center_sessions.contains(session_id)
    }

    /// The tab root that owns `session_id`. Plain tabs are their own root.
    pub fn tab_id_for_session(&self, session_id: &str) -> String {
        self.tab_panes
            .iter()
            .find(|(_, panes)| panes.iter().any(|pane| pane == session_id))
            .map(|(tab, _)| tab.clone())
            .unwrap_or_else(|| session_id.to_string())
    }

    pub fn split_tab_root(&self, session_id: &str) -> Option<String> {
        self.tab_panes
            .iter()
            .find(|(_, panes)| panes.iter().any(|pane| pane == session_id))
            .map(|(tab, _)| tab.clone())
    }

    pub fn pane_ids(&self, tab_id: &str) -> Vec<String> {
        self.tab_panes
            .get(tab_id)
            .cloned()
            .unwrap_or_else(|| vec![tab_id.to_string()])
    }

    pub fn is_tab_root(&self, session_id: &str) -> bool {
        !self
            .tab_panes
            .iter()
            .any(|(tab, panes)| tab != session_id && panes.iter().any(|pane| pane == session_id))
    }

    pub fn active_pane_for_tab(&self, tab_id: &str) -> String {
        self.pane_active
            .get(tab_id)
            .filter(|pane| {
                self.tab_panes
                    .get(tab_id)
                    .map(|panes| panes.contains(*pane))
                    .unwrap_or(true)
            })
            .cloned()
            .unwrap_or_else(|| tab_id.to_string())
    }
}
