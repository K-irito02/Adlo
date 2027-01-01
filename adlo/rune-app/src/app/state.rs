//! Single root state and the wire/UI model types it owns.

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender};

use adlo_protocol::{
    AppInfo, ENV_DEP_KEYS, EnvDepStatus, EnvStatusResponse, EnvTask, HealthResponse, Language,
    LanguagePreference, Preferences, TaskStatus, ThemeMode, UiState, WizardState,
};
use rune::{TextEdit, Waker};
use serde::{Deserialize, Serialize};

use crate::app::terminal_runtime::TerminalRuntimeState;
use crate::app::update::Action;
use crate::features::browser::{BrowserNavMode, BrowserUiState};
use crate::features::changes::ChangesUiState;
use crate::features::clipboard::ClipboardUiState;
use crate::features::dsh::DshUiState;
use crate::features::files::FilesUiState;
use crate::features::harness::HarnessUiState;
use crate::features::network::NetworkUiState;
use crate::features::notifications::{NotificationsState, UpdateUiState};
use crate::features::plugins::PluginsUiState;
use crate::features::settings::browser::BrowserSettingsUiState;
use crate::features::settings::model::SettingsUiState;
use crate::features::settings::storage::StorageUiState;
use crate::features::sysmon::SysmonUiState;
use crate::features::terminal::{TerminalPreferences, TerminalUiState};
use crate::i18n;

/// Top-level screen selected by a scene (or normal desktop startup).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Shell,
    Base,
    Gallery,
}

/// Right-panel tool placeholder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToolId {
    #[default]
    Files,
    Changes,
    Browser,
    Terminal,
    Plugins,
    Settings,
}

/// Kinds of center tabs in the legacy slot-2 model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CenterTabKind {
    #[default]
    Launcher,
    Browser,
    Terminal,
}

/// A center tab owns a stable id and optionally references a browser/terminal
/// resource held by the shared application runtime.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CenterTab {
    pub id: String,
    #[serde(default)]
    pub kind: CenterTabKind,
    #[serde(default)]
    pub ref_id: Option<String>,
}

impl CenterTab {
    pub fn launcher(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: CenterTabKind::Launcher,
            ref_id: None,
        }
    }
}

/// Legacy titlebar hamburger menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleMenu {
    /// Hamburger root dropdown; no category submenu is open yet.
    Root,
    File,
    View,
    Help,
}

impl ToolId {
    pub fn all() -> [ToolId; 6] {
        [
            Self::Files,
            Self::Changes,
            Self::Browser,
            Self::Terminal,
            Self::Plugins,
            Self::Settings,
        ]
    }

    pub fn key(self) -> &'static str {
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
            Self::Files => "tool.files",
            Self::Changes => "tool.changes",
            Self::Browser => "tool.browser",
            Self::Terminal => "tool.terminal",
            Self::Plugins => "tool.plugins",
            Self::Settings => "tool.settings",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::all().into_iter().find(|tool| tool.key() == key)
    }

    /// Short glyph used in the 30x30 navigation buttons.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Files => "F",
            Self::Changes => "D",
            Self::Browser => "B",
            Self::Terminal => ">",
            Self::Plugins => "+",
            Self::Settings => "*",
        }
    }
}

/// The twelve settings navigation groups.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SettingsGroup {
    #[default]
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

    pub fn key(self) -> &'static str {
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
            Self::General => "settings.group.general",
            Self::Workspace => "settings.group.workspace",
            Self::Storage => "settings.group.storage",
            Self::Shortcuts => "settings.group.shortcuts",
            Self::Terminal => "settings.group.terminal",
            Self::Browser => "settings.group.browser",
            Self::OpenMethod => "settings.group.openMethod",
            Self::Dsh => "settings.group.dsh",
            Self::Opencode => "settings.group.opencode",
            Self::Network => "settings.group.network",
            Self::Environment => "settings.group.environment",
            Self::About => "settings.group.about",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|group| group.key() == key)
    }
}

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
}

fn default_sysmon_collapsed() -> bool {
    true
}

fn default_browser_navigator_mode() -> String {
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

/// Health information kept while the server connection is live.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthInfo {
    pub port: u16,
    pub data_dir: String,
    pub version: String,
}

/// Connection state for the local server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected(HealthInfo),
    Error(String),
}

/// Data loaded by the bootstrap Effect.
#[derive(Clone, Debug, PartialEq)]
pub struct BootstrapData {
    pub health: HealthResponse,
    pub preferences: Preferences,
    pub env: EnvStatusResponse,
    pub ui_state: UiState,
}

/// Toast severity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
    Warning,
}

/// One transient operation feedback entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastMessage {
    pub id: u64,
    pub kind: ToastKind,
    pub text: String,
}

/// First-run/wizard runner state. The environment page and wizard both read
/// the same `EnvironmentUiState` source.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WizardRunState {
    pub running: bool,
    pub awaiting_dep: Option<String>,
    pub awaiting_task_id: Option<String>,
    pub attempted: Vec<String>,
    pub failed: Vec<String>,
    pub error: Option<String>,
}

/// UI state for the Environment settings page and first-run wizard.
pub struct EnvironmentUiState {
    pub loading: bool,
    pub deps: Vec<EnvDepStatus>,
    pub tasks: Vec<EnvTask>,
    pub error: Option<String>,
    pub row_errors: BTreeMap<String, String>,
    pub drafts: BTreeMap<String, TextEdit>,
    pub source_menu_open: Option<String>,
    pub wizard: WizardState,
    pub wizard_visible: bool,
    pub wizard_initialized: bool,
    /// Settings/gallery scenes opt out of first-run auto-overlay; the regular
    /// desktop startup and the wizard scene leave this false.
    pub suppress_wizard_autoshow: bool,
    pub wizard_run: WizardRunState,
    /// Last diagnostic report copied for an agent; test-observable.
    pub last_copied: Option<String>,
}

impl Default for EnvironmentUiState {
    fn default() -> Self {
        Self {
            loading: true,
            deps: Vec::new(),
            tasks: Vec::new(),
            error: None,
            row_errors: BTreeMap::new(),
            drafts: BTreeMap::new(),
            source_menu_open: None,
            wizard: WizardState {
                required: true,
                completed: false,
                dismissed: false,
            },
            wizard_visible: false,
            wizard_initialized: false,
            suppress_wizard_autoshow: false,
            wizard_run: WizardRunState::default(),
            last_copied: None,
        }
    }
}

impl EnvironmentUiState {
    pub fn dep(&self, key: &str) -> Option<&EnvDepStatus> {
        self.deps.iter().find(|dep| dep.key == key)
    }

    pub fn dep_mut(&mut self, key: &str) -> Option<&mut EnvDepStatus> {
        self.deps.iter_mut().find(|dep| dep.key == key)
    }

    pub fn task(&self, key: &str) -> Option<&EnvTask> {
        self.tasks.iter().find(|task| task.dep == key)
    }

    pub fn draft_mut(&mut self, key: &str) -> &mut TextEdit {
        self.drafts
            .entry(key.to_string())
            .or_insert_with(|| TextEdit::new(""))
    }

    pub fn draft_text(&self, key: &str) -> String {
        self.drafts
            .get(key)
            .map(|draft| draft.text.clone())
            .unwrap_or_default()
    }

    pub fn is_busy(&self, key: &str) -> bool {
        self.task(key)
            .is_some_and(|task| task.status == TaskStatus::Running)
    }

    pub fn sync_drafts(&mut self) {
        for dep in &self.deps {
            self.drafts
                .entry(dep.key.clone())
                .or_insert_with(|| TextEdit::new(""));
        }
        for dep in &self.deps {
            if let Some(path) = &dep.custom_path
                && !path.trim().is_empty()
            {
                let needs_value = self
                    .drafts
                    .get(&dep.key)
                    .map(|draft| draft.text.trim().is_empty())
                    .unwrap_or(true);
                if needs_value {
                    self.drafts.insert(dep.key.clone(), TextEdit::new(path));
                }
            }
        }
    }

    pub fn set_sources(&mut self, preferences: &Preferences) {
        for dep in &mut self.deps {
            if let Some(mode) = preferences.env_sources.get(&dep.key) {
                dep.mode = *mode;
            }
        }
    }
}

/// Event sent from worker threads back into the pure update loop.
#[derive(Clone, Debug)]
pub enum AppEvent {
    Actions(Vec<Action>),
}

/// Root application state. All domains share this single value; workers never
/// mutate it directly.
pub struct AppState {
    pub base_url: Option<String>,
    pub connection: ConnectionState,
    pub ws_connected: bool,
    pub event_stream_started: bool,
    pub theme_mode: ThemeMode,
    /// `--theme` override used by headless screenshot runs.
    pub theme_override: Option<ThemeMode>,
    pub language: Language,
    pub preferences: Preferences,
    pub preferences_loaded: bool,
    pub preferences_error: Option<String>,
    pub screen: Screen,
    pub shell: ShellState,
    pub environment: EnvironmentUiState,
    pub clipboard: ClipboardUiState,
    pub sysmon: SysmonUiState,
    pub terminal: TerminalUiState,
    /// Per-session event cursor, reported cwd/title/bell/clipboard and errors.
    pub terminal_runtime: TerminalRuntimeState,
    pub browser: BrowserUiState,
    pub changes: ChangesUiState,
    pub files: FilesUiState,
    pub plugins: PluginsUiState,
    pub network: NetworkUiState,
    pub harness: HarnessUiState,
    pub dsh: DshUiState,
    pub harness_task_next_poll: Option<f64>,
    pub gallery_input: TextEdit,
    pub settings_search: TextEdit,
    /// Whether the legacy settings header search field is expanded.
    pub settings_search_open: bool,
    /// Settings page interaction state (history, jump target, dialogs, drafts,
    /// key capture, reset plan and debounced workspace edits).
    pub settings_ui: SettingsUiState,
    /// Storage settings read-only status and copy feedback.
    pub storage: StorageUiState,
    /// Browser/Open-method settings drafts and default-browser status.
    pub browser_settings: BrowserSettingsUiState,
    pub app_info: Option<AppInfo>,
    pub app_info_error: Option<String>,
    pub app_info_loading: bool,
    /// Notification center (conflict/update cards) and panel visibility.
    pub notifications: NotificationsState,
    /// Check-only application update state shown in About and notifications.
    pub update_check: UpdateUiState,
    /// Last center tab whose strip position was revealed by the poll loop.
    pub revealed_center_tab: Option<String>,
    /// Server-owned shell UI state revision; each local change increments it.
    pub ui_state_revision: u64,
    /// Whether the persisted shell snapshot has been applied once at boot.
    pub ui_state_initialized: bool,
    pub toasts: Vec<ToastMessage>,
    next_toast_id: u64,
    pub tx: Sender<AppEvent>,
    pub rx: Receiver<AppEvent>,
    pub waker: Option<Waker>,
}

impl AppState {
    /// Build the initial state for normal desktop startup.
    pub fn new(server_url: Option<String>, theme_override: Option<ThemeMode>) -> Self {
        let language = i18n::detect_system_language();
        let env_theme = std::env::var("ADLO_THEME")
            .ok()
            .and_then(|value| ThemeMode::parse(value.trim()))
            .unwrap_or(ThemeMode::System);
        let theme_mode = theme_override.unwrap_or(env_theme);
        let preferences = Preferences {
            theme_mode,
            language: LanguagePreference::System,
            ..Preferences::default()
        };
        let (tx, rx) = mpsc::channel();
        Self {
            connection: if server_url.is_some() {
                ConnectionState::Connecting
            } else {
                ConnectionState::Disconnected
            },
            base_url: server_url,
            ws_connected: false,
            event_stream_started: false,
            theme_mode,
            theme_override,
            language,
            preferences,
            preferences_loaded: false,
            preferences_error: None,
            screen: Screen::Shell,
            shell: ShellState::default(),
            environment: EnvironmentUiState::default(),
            clipboard: ClipboardUiState::default(),
            sysmon: SysmonUiState::default(),
            terminal: TerminalUiState::default(),
            terminal_runtime: TerminalRuntimeState::default(),
            browser: BrowserUiState::default(),
            changes: ChangesUiState::default(),
            files: FilesUiState::default(),
            plugins: PluginsUiState::default(),
            network: NetworkUiState::default(),
            harness: HarnessUiState::default(),
            dsh: DshUiState::default(),
            harness_task_next_poll: None,
            gallery_input: TextEdit::new(""),
            settings_search: TextEdit::new(""),
            settings_search_open: false,
            settings_ui: SettingsUiState::default(),
            storage: StorageUiState::default(),
            browser_settings: BrowserSettingsUiState::default(),
            app_info: None,
            app_info_error: None,
            app_info_loading: false,
            notifications: NotificationsState::default(),
            update_check: UpdateUiState::default(),
            revealed_center_tab: None,
            ui_state_revision: 0,
            ui_state_initialized: false,
            toasts: Vec::new(),
            next_toast_id: 1,
            tx,
            rx,
            waker: None,
        }
    }

    pub fn push_toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        let message = ToastMessage {
            id: self.next_toast_id,
            kind,
            text: text.into(),
        };
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
        self.toasts.push(message);
        if self.toasts.len() > 3 {
            let drain = self.toasts.len() - 3;
            self.toasts.drain(0..drain);
        }
    }

    pub fn clear_toast(&mut self, id: u64) {
        self.toasts.retain(|toast| toast.id != id);
    }

    /// Effective working directory for a session: the reported cwd (normalized)
    /// when available, otherwise the session's creation cwd.
    pub fn effective_cwd(&self, session_id: &str) -> Option<String> {
        if let Some(cwd) = self.terminal_runtime.effective_cwd(session_id) {
            return Some(cwd.to_string());
        }
        self.terminal
            .sessions
            .iter()
            .find(|session| session.session_id == session_id)
            .map(|session| session.cwd.clone())
            .filter(|cwd| !cwd.is_empty())
    }
}

/// Canonical display order and dependency labels for fixture scenes.
pub const DEP_ORDER: [&str; 6] = ENV_DEP_KEYS;

/// Map the fixed dependency key to a label.
pub fn dep_label(lang: Language, key: &str) -> &'static str {
    match key {
        "node" => i18n::t(lang, "env.key.node"),
        "git" => i18n::t(lang, "env.key.git"),
        "bash" => i18n::t(lang, "env.key.bash"),
        "cef" => i18n::t(lang, "env.key.cef"),
        "dsh" => i18n::t(lang, "env.key.dsh"),
        "opencode" => i18n::t(lang, "env.key.opencode"),
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_settings_groups_are_stable_and_keyed() {
        let keys: Vec<&str> = SettingsGroup::ALL.iter().map(|group| group.key()).collect();
        assert_eq!(
            keys,
            [
                "general",
                "workspace",
                "storage",
                "shortcuts",
                "terminal",
                "browser",
                "openMethod",
                "dsh",
                "opencode",
                "network",
                "environment",
                "about"
            ]
        );
        assert_eq!(SettingsGroup::ALL.len(), 12);
    }

    #[test]
    fn six_dependency_order_matches_the_wizard() {
        assert_eq!(DEP_ORDER, ["node", "git", "bash", "cef", "dsh", "opencode"]);
        let removed = ["web", "view2"].concat();
        assert!(!DEP_ORDER.contains(&removed.as_str()));
        assert!(EnvironmentUiState::default().loading);
    }

    #[test]
    fn toasts_are_bounded_and_removable() {
        let mut state = AppState::new(None, None);
        for index in 0..5 {
            state.push_toast(ToastKind::Info, format!("m{index}"));
        }
        assert_eq!(state.toasts.len(), 3);
        let id = state.toasts[0].id;
        state.clear_toast(id);
        assert!(!state.toasts.iter().any(|toast| toast.id == id));
    }

    #[test]
    fn helper_types_are_sendable_for_worker_boundaries() {
        use adlo_protocol::EventEnvelope;
        fn assert_send<T: Send>() {}
        assert_send::<Action>();
        assert_send::<AppEvent>();
        assert_send::<EventEnvelope>();
        assert_send::<EnvTask>();
    }

    #[test]
    fn shell_snapshot_round_trips_json_and_restores_saved_state() {
        let shell = ShellState {
            left_collapsed: true,
            left_width: 500.0,
            right_width: 5000.0,
            active_tool: ToolId::Settings,
            settings_group: SettingsGroup::Environment,
            center_tabs: vec![
                CenterTab::launcher("center-1"),
                CenterTab {
                    id: "browser-tab".to_string(),
                    kind: CenterTabKind::Browser,
                    ref_id: Some("browser-1".to_string()),
                },
            ],
            center_active_tab_id: Some("browser-tab".to_string()),
            next_center_tab: 8,
            toolbar_collapsed: BTreeMap::from([(ToolId::Files, true), (ToolId::Settings, true)]),
            right_maximized: true,
            settings_nav_collapsed: true,
            ..ShellState::default()
        };

        let json = serde_json::to_string(&shell.snapshot()).unwrap();
        let snapshot: ShellSnapshot = serde_json::from_str(&json).unwrap();
        let restored = ShellState::restore(snapshot, |id| id == "browser-1");
        assert!(restored.left_collapsed);
        assert_eq!(restored.left_width, crate::design::LEFT_MAX);
        assert_eq!(restored.right_width, crate::design::RIGHT_MAX);
        assert_eq!(restored.active_tool, ToolId::Settings);
        assert_eq!(restored.settings_group, SettingsGroup::Environment);
        assert_eq!(restored.center_tabs.len(), 2);
        assert_eq!(
            restored.center_active_tab_id.as_deref(),
            Some("browser-tab")
        );
        assert_eq!(restored.next_center_tab, 8);
        assert!(restored.toolbar_is_collapsed(ToolId::Files));
        assert!(restored.toolbar_is_collapsed(ToolId::Settings));
        assert!(restored.right_maximized);
        assert!(restored.settings_nav_collapsed);
        assert!(restored.title_menu.is_none());
    }

    #[test]
    fn shell_restore_prunes_dangling_and_duplicate_tabs_and_repairs_active_id() {
        let snapshot = ShellSnapshot {
            active_tool: "unknown-tool".to_string(),
            settings_group: "unknown-group".to_string(),
            left_width: f32::NAN,
            right_width: f32::NAN,
            center_tabs: vec![
                CenterTab::launcher(""),
                CenterTab::launcher("launcher-1"),
                CenterTab::launcher("launcher-1"),
                CenterTab {
                    id: "browser-ok".to_string(),
                    kind: CenterTabKind::Browser,
                    ref_id: Some("b1".to_string()),
                },
                CenterTab {
                    id: "browser-gone".to_string(),
                    kind: CenterTabKind::Browser,
                    ref_id: Some("b2".to_string()),
                },
                CenterTab {
                    id: "terminal-no-ref".to_string(),
                    kind: CenterTabKind::Terminal,
                    ref_id: None,
                },
                CenterTab {
                    id: "terminal-ok".to_string(),
                    kind: CenterTabKind::Terminal,
                    ref_id: Some("t1".to_string()),
                },
            ],
            center_active_tab_id: Some("missing".to_string()),
            toolbar_collapsed: BTreeMap::from([
                ("files".to_string(), true),
                ("not-a-tool".to_string(), true),
            ]),
            next_center_tab: 1,
            ..ShellSnapshot {
                left_collapsed: false,
                right_collapsed: false,
                left_width: 0.0,
                right_width: 0.0,
                active_tool: String::new(),
                settings_group: String::new(),
                center_tabs: Vec::new(),
                center_active_tab_id: None,
                next_center_tab: 1,
                toolbar_collapsed: BTreeMap::new(),
                right_maximized: false,
                settings_nav_collapsed: false,
                sysmon_collapsed: true,
                clipboard_scroll_y: 0.0,
                terminal: Default::default(),
                browser_navigator_collapsed: false,
                browser_navigator_mode: "tabs".to_string(),
                browser_selected_folder_id: None,
                settings_search_history: Vec::new(),
            }
        };
        let restored = ShellState::restore(snapshot, |id| id == "b1" || id == "t1");
        let ids: Vec<&str> = restored
            .center_tabs
            .iter()
            .map(|tab| tab.id.as_str())
            .collect();
        assert_eq!(ids, ["launcher-1", "browser-ok", "terminal-ok"]);
        assert_eq!(restored.center_active_tab_id.as_deref(), Some("launcher-1"));
        assert_eq!(restored.active_tool, ToolId::Files);
        assert_eq!(restored.settings_group, SettingsGroup::General);
        assert_eq!(restored.left_width, crate::design::LEFT_WIDTH);
        assert_eq!(restored.right_width, crate::design::RIGHT_WIDTH);
        assert_eq!(restored.toolbar_collapsed.len(), 1);
        assert!(restored.toolbar_is_collapsed(ToolId::Files));

        let empty = ShellState::restore(
            ShellSnapshot {
                center_tabs: Vec::new(),
                center_active_tab_id: None,
                left_width: 0.0,
                right_width: 0.0,
                next_center_tab: 0,
                ..ShellSnapshot {
                    left_collapsed: false,
                    right_collapsed: false,
                    left_width: 0.0,
                    right_width: 0.0,
                    active_tool: String::new(),
                    settings_group: String::new(),
                    center_tabs: Vec::new(),
                    center_active_tab_id: None,
                    next_center_tab: 0,
                    toolbar_collapsed: BTreeMap::new(),
                    right_maximized: false,
                    settings_nav_collapsed: false,
                    sysmon_collapsed: true,
                    clipboard_scroll_y: 0.0,
                    terminal: Default::default(),
                    browser_navigator_collapsed: false,
                    browser_navigator_mode: "tabs".to_string(),
                    browser_selected_folder_id: None,
                    settings_search_history: Vec::new(),
                }
            },
            |_| false,
        );
        assert_eq!(empty.center_tabs.len(), 1);
        assert_eq!(empty.center_tabs[0].kind, CenterTabKind::Launcher);
        assert_eq!(empty.center_active_tab_id.as_deref(), Some("center-1"));
        assert_eq!(empty.next_center_tab, 2);
    }
}
