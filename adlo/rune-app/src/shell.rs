//! Shell layout state for the Rune app: panels, right-panel tools, center tabs,
//! settings groups, hamburger menu and toasts. Pure state — no Rune rendering.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToolId {
    #[default]
    Files,
    Changes,
    Browser,
    Terminal,
    Plugins,
    Settings,
}

impl ToolId {
    pub const ALL: [ToolId; 6] =
        [Self::Files, Self::Changes, Self::Browser, Self::Terminal, Self::Plugins, Self::Settings];

    pub fn id(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Changes => "changes",
            Self::Browser => "browser",
            Self::Terminal => "terminal",
            Self::Plugins => "plugins",
            Self::Settings => "settings",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Files => "toolFiles",
            Self::Changes => "toolChanges",
            Self::Browser => "toolBrowser",
            Self::Terminal => "toolTerminal",
            Self::Plugins => "toolPlugins",
            Self::Settings => "toolSettings",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CenterTabKind {
    #[default]
    Launcher,
    Terminal,
    Browser,
    File,
    Diff,
}

impl CenterTabKind {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Launcher => "centerNewTab",
            Self::Terminal => "toolTerminal",
            Self::Browser => "toolBrowser",
            Self::File => "toolFiles",
            Self::Diff => "toolChanges",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SettingsGroup {
    General,
    Workspace,
    Storage,
    Shortcuts,
    Terminal,
    Browser,
    OpenMethod,
    Dsh,
    Opencode,
    Network,
    #[default]
    Environment,
    About,
}

impl SettingsGroup {
    pub const ALL: [SettingsGroup; 12] = [
        Self::General,
        Self::Workspace,
        Self::Storage,
        Self::Shortcuts,
        Self::Terminal,
        Self::Browser,
        Self::OpenMethod,
        Self::Dsh,
        Self::Opencode,
        Self::Network,
        Self::Environment,
        Self::About,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Workspace => "workspace",
            Self::Storage => "storage",
            Self::Shortcuts => "shortcuts",
            Self::Terminal => "terminal",
            Self::Browser => "browser",
            Self::OpenMethod => "openMethod",
            Self::Dsh => "dsh",
            Self::Opencode => "opencode",
            Self::Network => "network",
            Self::Environment => "environment",
            Self::About => "about",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::General => "settingsGeneral",
            Self::Workspace => "settingsWorkspace",
            Self::Storage => "storageTitle",
            Self::Shortcuts => "settingsShortcuts",
            Self::Terminal => "settingsTerminal",
            Self::Browser => "settingsBrowser",
            Self::OpenMethod => "settingsOpenMethod",
            Self::Dsh => "settingsDsh",
            Self::Opencode => "settingsOpencode",
            Self::Network => "settingsNetwork",
            Self::Environment => "settingsEnvironment",
            Self::About => "settingsAbout",
        }
    }

    #[cfg(test)]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|group| group.id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub id: u64,
    pub message: String,
    pub kind: ToastKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CenterTab {
    pub id: u64,
    pub kind: CenterTabKind,
}

#[derive(Clone, Debug)]
pub struct ShellState {
    pub left_collapsed: bool,
    pub right_collapsed: bool,
    pub active_tool: ToolId,
    pub center_tabs: Vec<CenterTab>,
    pub center_active: u64,
    pub hamburger_open: bool,
    pub settings_group: SettingsGroup,
    pub toasts: Vec<Toast>,
    pub wizard_open: bool,
    next_tab_id: u64,
    next_toast_id: u64,
}

impl Default for ShellState {
    fn default() -> Self {
        Self::new()
    }
}

impl ShellState {
    pub fn new() -> Self {
        Self {
            left_collapsed: false,
            right_collapsed: false,
            active_tool: ToolId::Files,
            center_tabs: vec![CenterTab { id: 1, kind: CenterTabKind::Launcher }],
            center_active: 1,
            hamburger_open: false,
            settings_group: SettingsGroup::Environment,
            toasts: Vec::new(),
            wizard_open: true,
            next_tab_id: 2,
            next_toast_id: 1,
        }
    }

    pub fn toggle_left(&mut self) {
        self.left_collapsed = !self.left_collapsed;
    }

    pub fn toggle_right(&mut self) {
        self.right_collapsed = !self.right_collapsed;
    }

    /// 1:1 with the React titlebar: both collapsed expands both, otherwise collapses both.
    pub fn toggle_both(&mut self) {
        let next = !(self.left_collapsed && self.right_collapsed);
        self.left_collapsed = next;
        self.right_collapsed = next;
    }

    pub fn open_tool(&mut self, tool: ToolId) {
        self.active_tool = tool;
        self.right_collapsed = false;
    }

    pub fn open_settings_group(&mut self, group: SettingsGroup) {
        self.settings_group = group;
        self.open_tool(ToolId::Settings);
    }

    /// Activate (or create) a center tab of `kind`; returns its id.
    pub fn open_center(&mut self, kind: CenterTabKind) -> u64 {
        if let Some(tab) = self.center_tabs.iter().find(|tab| tab.kind == kind) {
            self.center_active = tab.id;
            return tab.id;
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.center_tabs.push(CenterTab { id, kind });
        self.center_active = id;
        id
    }

    pub fn select_center(&mut self, id: u64) -> bool {
        if self.center_tabs.iter().any(|tab| tab.id == id) {
            self.center_active = id;
            true
        } else {
            false
        }
    }

    pub fn close_center(&mut self, id: u64) {
        let Some(index) = self.center_tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        if self.center_tabs[index].kind == CenterTabKind::Launcher {
            return;
        }
        self.center_tabs.remove(index);
        if self.center_active == id {
            let fallback =
                self.center_tabs.iter().find(|tab| tab.kind == CenterTabKind::Launcher).or_else(
                    || self.center_tabs.get(index.min(self.center_tabs.len().saturating_sub(1))),
                );
            if let Some(tab) = fallback {
                self.center_active = tab.id;
            }
        }
    }

    pub fn active_center(&self) -> Option<&CenterTab> {
        self.center_tabs.iter().find(|tab| tab.id == self.center_active)
    }

    pub fn active_center_kind(&self) -> CenterTabKind {
        self.active_center().map(|tab| tab.kind).unwrap_or_default()
    }

    pub fn toggle_hamburger(&mut self) {
        self.hamburger_open = !self.hamburger_open;
    }

    pub fn close_hamburger(&mut self) {
        self.hamburger_open = false;
    }

    pub fn push_toast(&mut self, message: impl Into<String>, kind: ToastKind) -> u64 {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(Toast { id, message: message.into(), kind });
        id
    }

    pub fn dismiss_toast(&mut self, id: u64) {
        self.toasts.retain(|toast| toast.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_shell_has_launcher_tab_and_files_tool() {
        let shell = ShellState::new();
        assert_eq!(shell.center_tabs.len(), 1);
        assert_eq!(shell.active_center_kind(), CenterTabKind::Launcher);
        assert_eq!(shell.active_tool, ToolId::Files);
        assert!(!shell.left_collapsed);
        assert!(!shell.right_collapsed);
        assert!(shell.wizard_open);
    }

    #[test]
    fn center_tabs_reuse_existing_kind_and_close_falls_back_to_launcher() {
        let mut shell = ShellState::new();
        let first = shell.open_center(CenterTabKind::Terminal);
        assert_eq!(shell.active_center_kind(), CenterTabKind::Terminal);
        shell.open_center(CenterTabKind::Browser);
        let again = shell.open_center(CenterTabKind::Terminal);
        assert_eq!(first, again);
        assert_eq!(shell.center_tabs.len(), 3);
        shell.close_center(shell.center_active);
        assert_eq!(shell.active_center_kind(), CenterTabKind::Launcher);
        assert_eq!(shell.center_tabs.len(), 2);
        let launcher = shell.center_tabs[0].id;
        shell.close_center(launcher);
        assert_eq!(shell.center_tabs.len(), 2);
    }

    #[test]
    fn tool_switching_expands_right_panel_and_toggles_are_symmetric() {
        let mut shell = ShellState::new();
        shell.toggle_right();
        assert!(shell.right_collapsed);
        shell.open_tool(ToolId::Settings);
        assert!(!shell.right_collapsed);
        assert_eq!(shell.active_tool, ToolId::Settings);
        shell.toggle_left();
        assert!(shell.left_collapsed && !shell.right_collapsed);
        shell.toggle_both();
        assert!(shell.left_collapsed && shell.right_collapsed);
        shell.toggle_both();
        assert!(!shell.left_collapsed && !shell.right_collapsed);
    }

    #[test]
    fn settings_group_selection_opens_settings_tool() {
        let mut shell = ShellState::new();
        shell.open_tool(ToolId::Files);
        shell.open_settings_group(SettingsGroup::Browser);
        assert_eq!(shell.active_tool, ToolId::Settings);
        assert_eq!(shell.settings_group, SettingsGroup::Browser);
        assert_eq!(SettingsGroup::ALL.len(), 12);
        assert_eq!(SettingsGroup::from_id("openMethod"), Some(SettingsGroup::OpenMethod));
        assert_eq!(SettingsGroup::from_id("nope"), None);
    }

    #[test]
    fn toasts_are_tracked_and_dismissed_by_id() {
        let mut shell = ShellState::new();
        let first = shell.push_toast("first", ToastKind::Info);
        let second = shell.push_toast("second", ToastKind::Warning);
        assert!(second > first);
        assert_eq!(shell.toasts.len(), 2);
        shell.dismiss_toast(first);
        assert_eq!(shell.toasts.len(), 1);
        assert_eq!(shell.toasts[0].message, "second");
    }
}
