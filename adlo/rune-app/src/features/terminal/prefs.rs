//! Terminal display and persisted preference shapes.

use std::collections::BTreeMap;

use adlo_protocol::WslDetectionResult;
use serde::{Deserialize, Serialize};

use super::saved::{SavedPaneLayout, SavedTerminalTab};
use super::wsl::InjectedWslProfile;
use super::{TERMINAL_FONT_SIZE_DEFAULT, TERMINAL_FONT_SIZE_MAX, TERMINAL_FONT_SIZE_MIN};

fn default_terminal_font_size() -> u16 {
    TERMINAL_FONT_SIZE_DEFAULT
}

fn default_pane_borders() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalDisplayPreferences {
    #[serde(default = "default_terminal_font_size")]
    pub font_size: u16,
    #[serde(default = "default_pane_borders")]
    pub show_pane_borders: bool,
    #[serde(default)]
    pub show_active_highlight: bool,
}

impl Default for TerminalDisplayPreferences {
    fn default() -> Self {
        Self {
            font_size: TERMINAL_FONT_SIZE_DEFAULT,
            show_pane_borders: true,
            show_active_highlight: false,
        }
    }
}

impl TerminalDisplayPreferences {
    pub fn normalized(mut self) -> Self {
        self.font_size = self
            .font_size
            .clamp(TERMINAL_FONT_SIZE_MIN, TERMINAL_FONT_SIZE_MAX);
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalPreferences {
    #[serde(default)]
    pub preferred_shell: Option<String>,
    #[serde(default)]
    pub preferred_workspace: Option<String>,
    /// Shell and workspace selected by the center terminal chooser. They are
    /// independent from the right panel's shell/workspace preferences.
    #[serde(default)]
    pub center_terminal_profile: Option<String>,
    #[serde(default)]
    pub center_workspace_id: Option<String>,
    /// Legacy default profile for the independent terminal group.
    #[serde(default)]
    pub default_terminal_profile: Option<String>,
    /// Legacy per-workspace default profiles; workspace ids not present here
    /// inherit `default_terminal_profile`.
    #[serde(default)]
    pub workspace_default_profiles: BTreeMap<String, String>,
    #[serde(default)]
    pub navigator_collapsed: bool,
    /// Legacy `adl:terminal.activeWorkspace`: the directory group the user
    /// clicked to mark as the current folder. Kept even when the id is no
    /// longer selectable; the navigator only paints a selectable indicator.
    #[serde(default)]
    pub navigator_active_workspace: Option<String>,
    #[serde(default)]
    pub collapsed_groups: Vec<String>,
    #[serde(flatten)]
    pub display: TerminalDisplayPreferences,
    /// WSL profiles are explicit user choices; a default preferences file has
    /// no injected WSL entries.
    #[serde(default)]
    pub injected_wsl_profiles: Vec<InjectedWslProfile>,
    /// Last explicit detection snapshot, retained so stale saved entries remain
    /// visible in Terminal settings after a restart.
    #[serde(default)]
    pub wsl_detection_result: Option<WslDetectionResult>,
    /// Per-tab split layout archive, keyed by the tab's root pane session id.
    /// Legacy persisted this in its own localStorage registry entry; Rune stores
    /// the same normalized shape inside the server-owned UI-state snapshot.
    #[serde(
        default,
        deserialize_with = "crate::features::terminal::saved::deserialize_saved_pane_layouts"
    )]
    pub pane_layouts: BTreeMap<String, SavedPaneLayout>,
    /// Live terminal tab descriptors. Rune stores these in the same server-owned
    /// UI-state snapshot as the layouts, then creates fresh PTY sessions for them
    /// after a complete restart (the legacy app also never reattached sessions).
    #[serde(
        default,
        deserialize_with = "crate::features::terminal::saved::deserialize_saved_terminal_tabs"
    )]
    pub saved_tabs: Vec<SavedTerminalTab>,
    #[serde(default)]
    pub active_panel_root: Option<String>,
    #[serde(default)]
    pub active_center_root: Option<String>,
}
