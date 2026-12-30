//! Single root state and the wire/UI model types it owns.

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender};

use adlo_protocol::{
    ENV_DEP_KEYS, EnvDepStatus, EnvStatusResponse, EnvTask, HealthResponse, Language, Preferences,
    TaskStatus, ThemeMode, WizardState,
};
use rune::{TextEdit, Waker};

use crate::app::update::Action;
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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
}

/// Shell-region state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellState {
    pub left_collapsed: bool,
    pub right_collapsed: bool,
    pub active_tool: ToolId,
    pub settings_group: SettingsGroup,
    pub center_has_workspace: bool,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            left_collapsed: false,
            right_collapsed: false,
            active_tool: ToolId::Files,
            settings_group: SettingsGroup::General,
            center_has_workspace: false,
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
}

/// Toast severity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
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
    pub gallery_input: TextEdit,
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
            language,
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
            gallery_input: TextEdit::new(""),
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
}
