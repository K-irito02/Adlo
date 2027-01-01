use super::*;

/// Serializable shell state snapshot. Persistence adapters own reading and
/// writing this DTO; the shell only owns the pure snapshot/restore contract.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellSnapshot {
    #[serde(default)]
    pub left_collapsed: bool,
    #[serde(default)]
    pub right_collapsed: bool,
    #[serde(default)]
    pub left_width: f32,
    #[serde(default)]
    pub right_width: f32,
    #[serde(default)]
    pub active_tool: String,
    #[serde(default)]
    pub settings_group: String,
    #[serde(default)]
    pub center_tabs: Vec<CenterTab>,
    #[serde(default)]
    pub center_active_tab_id: Option<String>,
    #[serde(default)]
    pub next_center_tab: u64,
    #[serde(default)]
    pub toolbar_collapsed: BTreeMap<String, bool>,
    #[serde(default)]
    pub right_maximized: bool,
    #[serde(default)]
    pub settings_nav_collapsed: bool,
    #[serde(default = "default_sysmon_collapsed")]
    pub sysmon_collapsed: bool,
    #[serde(default)]
    pub clipboard_scroll_y: f32,
    #[serde(default)]
    pub terminal: TerminalPreferences,
    /// Settings search history from the persisted shell snapshot.
    #[serde(default)]
    pub browser_navigator_collapsed: bool,
    #[serde(default = "default_browser_navigator_mode")]
    pub browser_navigator_mode: String,
    #[serde(default)]
    pub browser_selected_folder_id: Option<String>,
    #[serde(default)]
    pub settings_search_history: Vec<String>,
    /// Browser tabs to recreate against the CEF engine on startup.
    #[serde(default)]
    pub browser_saved_tabs: Vec<SavedBrowserTab>,
    /// DSH version source deferred to the next launch/restart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_dsh_source: Option<String>,
}

pub(super) fn default_sysmon_collapsed() -> bool {
    true
}

pub(super) fn default_browser_navigator_mode() -> String {
    "tabs".to_string()
}

/// Shell-region state.
#[derive(Clone, Debug, PartialEq)]
pub struct ShellState {
    pub left_collapsed: bool,
    pub right_collapsed: bool,
    pub left_width: f32,
    pub right_width: f32,
    pub active_tool: ToolId,
    pub settings_group: SettingsGroup,
    pub center_has_workspace: bool,
    pub center_tabs: Vec<CenterTab>,
    pub center_active_tab_id: Option<String>,
    pub next_center_tab: u64,
    pub title_menu: Option<TitleMenu>,
    pub toolbar_collapsed: BTreeMap<ToolId, bool>,
    pub tool_badges: BTreeMap<ToolId, usize>,
    pub right_maximized: bool,
    pub settings_nav_collapsed: bool,
    pub sysmon_collapsed: bool,
    pub browser_navigator_collapsed: bool,
    pub browser_navigator_mode: BrowserNavMode,
    pub browser_selected_folder_id: Option<String>,
}

impl Default for ShellState {
    fn default() -> Self {
        let first = CenterTab::launcher("center-1");
        Self {
            left_collapsed: false,
            right_collapsed: false,
            left_width: crate::design::LEFT_WIDTH,
            right_width: crate::design::RIGHT_WIDTH,
            active_tool: ToolId::Files,
            settings_group: SettingsGroup::General,
            center_has_workspace: false,
            center_tabs: vec![first],
            center_active_tab_id: Some("center-1".to_string()),
            next_center_tab: 2,
            title_menu: None,
            toolbar_collapsed: BTreeMap::new(),
            tool_badges: BTreeMap::new(),
            right_maximized: false,
            settings_nav_collapsed: false,
            sysmon_collapsed: true,
            browser_navigator_collapsed: false,
            browser_navigator_mode: BrowserNavMode::Tabs,
            browser_selected_folder_id: None,
        }
    }
}

impl ShellState {
    pub fn active_center_tab(&self) -> Option<&CenterTab> {
        let id = self.center_active_tab_id.as_deref()?;
        self.center_tabs.iter().find(|tab| tab.id == id)
    }

    pub fn toolbar_is_collapsed(&self, tool: ToolId) -> bool {
        self.toolbar_collapsed.get(&tool).copied().unwrap_or(false)
    }

    /// Capture the user-visible shell state for a persistence adapter.
    pub fn snapshot(&self) -> ShellSnapshot {
        ShellSnapshot {
            left_collapsed: self.left_collapsed,
            right_collapsed: self.right_collapsed,
            left_width: self.left_width,
            right_width: self.right_width,
            active_tool: self.active_tool.key().to_string(),
            settings_group: self.settings_group.key().to_string(),
            center_tabs: self.center_tabs.clone(),
            center_active_tab_id: self.center_active_tab_id.clone(),
            next_center_tab: self.next_center_tab,
            toolbar_collapsed: self
                .toolbar_collapsed
                .iter()
                .map(|(tool, collapsed)| (tool.key().to_string(), *collapsed))
                .collect(),
            right_maximized: self.right_maximized,
            settings_nav_collapsed: self.settings_nav_collapsed,
            sysmon_collapsed: self.sysmon_collapsed,
            clipboard_scroll_y: 0.0,
            terminal: TerminalPreferences::default(),
            browser_navigator_collapsed: self.browser_navigator_collapsed,
            browser_navigator_mode: self.browser_navigator_mode.as_str().to_string(),
            browser_selected_folder_id: self.browser_selected_folder_id.clone(),
            settings_search_history: Vec::new(),
            browser_saved_tabs: Vec::new(),
            pending_dsh_source: None,
        }
    }

    /// Restore a snapshot, dropping dangling browser/terminal references while
    /// keeping at least one launcher. `resource_exists` is supplied by the
    /// shared PTY/CEF runtime so the shell does not own those resources.
    pub fn restore(snapshot: ShellSnapshot, resource_exists: impl Fn(&str) -> bool) -> Self {
        let mut seen = std::collections::BTreeSet::new();
        let mut tabs = Vec::new();
        for mut tab in snapshot.center_tabs {
            if tab.id.trim().is_empty() || !seen.insert(tab.id.clone()) {
                continue;
            }
            let valid = match tab.kind {
                CenterTabKind::Launcher => {
                    tab.ref_id = None;
                    true
                }
                CenterTabKind::Browser | CenterTabKind::Terminal => {
                    tab.ref_id.as_deref().is_some_and(&resource_exists)
                }
            };
            if valid {
                tabs.push(tab);
            }
        }
        if tabs.is_empty() {
            tabs.push(CenterTab::launcher("center-1"));
        }
        let active = snapshot
            .center_active_tab_id
            .filter(|id| tabs.iter().any(|tab| tab.id == *id))
            .or_else(|| tabs.first().map(|tab| tab.id.clone()));
        let highest_numeric = tabs
            .iter()
            .filter_map(|tab| tab.id.strip_prefix("center-")?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        let next = snapshot.next_center_tab.max(highest_numeric + 1).max(2);
        Self {
            left_collapsed: snapshot.left_collapsed,
            right_collapsed: snapshot.right_collapsed,
            left_width: if snapshot.left_width.is_finite() && snapshot.left_width > 0.0 {
                snapshot
                    .left_width
                    .clamp(crate::design::LEFT_MIN, crate::design::LEFT_MAX)
            } else {
                crate::design::LEFT_WIDTH
            },
            right_width: if snapshot.right_width.is_finite() && snapshot.right_width > 0.0 {
                snapshot
                    .right_width
                    .clamp(crate::design::RIGHT_MIN, crate::design::RIGHT_MAX)
            } else {
                crate::design::RIGHT_WIDTH
            },
            active_tool: ToolId::from_key(&snapshot.active_tool).unwrap_or_default(),
            settings_group: SettingsGroup::from_key(&snapshot.settings_group).unwrap_or_default(),
            center_has_workspace: false,
            center_tabs: tabs,
            center_active_tab_id: active,
            next_center_tab: next,
            title_menu: None,
            toolbar_collapsed: snapshot
                .toolbar_collapsed
                .into_iter()
                .filter_map(|(key, collapsed)| ToolId::from_key(&key).map(|tool| (tool, collapsed)))
                .collect(),
            tool_badges: BTreeMap::new(),
            right_maximized: snapshot.right_maximized,
            settings_nav_collapsed: snapshot.settings_nav_collapsed,
            sysmon_collapsed: snapshot.sysmon_collapsed,
            browser_navigator_collapsed: snapshot.browser_navigator_collapsed,
            browser_navigator_mode: BrowserNavMode::parse(&snapshot.browser_navigator_mode)
                .unwrap_or_default(),
            browser_selected_folder_id: snapshot.browser_selected_folder_id,
        }
    }
}
