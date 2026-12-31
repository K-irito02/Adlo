//! R4a terminal panel state: one real PTY session with polled screen snapshots.
//! Multi-tab/split panes, center-terminal hosting and dynamic resize are later
//! terminal slices; this module never fabricates terminal output.

pub mod view;

use std::collections::{BTreeMap, BTreeSet};

use adlo_protocol::{TerminalSessionInfo, TerminalSnapshot};
use rune::TextEdit;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalPreferences {
    #[serde(default)]
    pub preferred_shell: Option<String>,
    #[serde(default)]
    pub preferred_workspace: Option<String>,
    #[serde(default)]
    pub navigator_collapsed: bool,
    #[serde(default)]
    pub collapsed_groups: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalResizePending {
    pub session_id: String,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Default)]
pub struct TerminalUiState {
    pub sessions: Vec<TerminalSessionInfo>,
    pub snapshots: BTreeMap<String, TerminalSnapshot>,
    pub active_session_id: Option<String>,
    pub creating: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub input: TextEdit,
    pub sending: bool,
    pub pending_input: Option<String>,
    pub auto_started: bool,
    pub next_poll_at: Option<f64>,
    pub preferred_shell: Option<String>,
    pub preferred_workspace: Option<String>,
    pub selector_menu_open: bool,
    pub navigator_collapsed: bool,
    pub collapsed_groups: BTreeSet<String>,
    pub center_chooser_open: bool,
    pub available_profiles: Vec<String>,
    pub profiles_loaded: bool,
    pub profiles_loading: bool,
    pub profiles_error: Option<String>,
    pub session_titles: BTreeMap<String, String>,
    pub renaming_session_id: Option<String>,
    pub rename_input: TextEdit,
    /// Last viewport measured by the active Rune terminal host, in columns/rows.
    pub viewport: Option<(u16, u16)>,
    /// The in-flight resize request; its result is matched by session and size.
    pub resize_pending: Option<TerminalResizePending>,
}

pub fn shell_display_name(shell: &str) -> String {
    if let Some(distro) = wsl_distro_name(shell) {
        return distro.to_string();
    }
    match shell.to_ascii_lowercase().as_str() {
        "powershell" | "powershell.exe" => "PowerShell".to_string(),
        "pwsh" | "pwsh.exe" => "pwsh".to_string(),
        "cmd" | "cmd.exe" => "cmd".to_string(),
        "bash" => "bash".to_string(),
        "sh" => "sh".to_string(),
        other => other.to_string(),
    }
}

pub fn shell_profiles() -> &'static [(&'static str, &'static str)] {
    if cfg!(windows) {
        &[("powershell", "PowerShell"), ("cmd", "cmd")]
    } else {
        &[("bash", "bash"), ("sh", "sh")]
    }
}

pub fn supported_shell_ids() -> &'static [&'static str] {
    &["powershell", "pwsh", "cmd", "bash", "sh"]
}

pub fn wsl_distro_name(profile: &str) -> Option<&str> {
    profile
        .strip_prefix("wsl:")
        .map(str::trim)
        .filter(|distro| !distro.is_empty())
}

pub fn is_supported_profile(profile: &str) -> bool {
    supported_shell_ids().contains(&profile) || wsl_distro_name(profile).is_some()
}

impl TerminalUiState {
    pub fn active_session(&self) -> Option<&TerminalSessionInfo> {
        self.active_session_id
            .as_deref()
            .and_then(|id| {
                self.sessions
                    .iter()
                    .find(|session| session.session_id == id)
            })
            .or_else(|| self.sessions.first())
    }

    pub fn active_snapshot(&self) -> Option<&TerminalSnapshot> {
        self.active_session_id
            .as_deref()
            .and_then(|id| self.snapshots.get(id))
            .or_else(|| {
                self.active_session()
                    .and_then(|session| self.snapshots.get(&session.session_id))
            })
    }

    pub fn running(&self) -> bool {
        self.active_snapshot()
            .map(|snapshot| snapshot.running)
            .or_else(|| self.active_session().map(|session| session.running))
            .unwrap_or(false)
    }

    pub fn any_running(&self) -> bool {
        self.sessions.iter().any(|session| {
            self.snapshots
                .get(&session.session_id)
                .map(|snapshot| snapshot.running)
                .unwrap_or(session.running)
        })
    }

    pub fn session_id(&self) -> Option<&str> {
        self.active_session()
            .map(|session| session.session_id.as_str())
    }

    pub fn preferred_shell_label(&self) -> String {
        self.preferred_shell
            .as_deref()
            .map(shell_display_name)
            .unwrap_or_else(|| {
                if cfg!(windows) {
                    "PowerShell".to_string()
                } else {
                    "sh".to_string()
                }
            })
    }

    pub fn profile_ids(&self) -> Vec<String> {
        if self.profiles_loaded {
            self.available_profiles.clone()
        } else {
            shell_profiles()
                .iter()
                .map(|(profile, _)| (*profile).to_string())
                .collect()
        }
    }

    pub fn profile_choices(&self) -> Vec<(String, String)> {
        self.profile_ids()
            .into_iter()
            .map(|profile| {
                let label = shell_display_name(&profile);
                (profile, label)
            })
            .collect()
    }

    pub fn profile_available(&self, profile: &str) -> bool {
        self.profile_ids()
            .iter()
            .any(|available| available == profile)
    }

    pub fn apply_detected_profiles(&mut self, profiles: Vec<String>) -> bool {
        self.available_profiles = profiles;
        self.profiles_loaded = true;
        self.profiles_loading = false;
        self.profiles_error = None;
        let reset = self
            .preferred_shell
            .as_deref()
            .is_some_and(|shell| !self.profile_available(shell));
        if reset {
            self.preferred_shell = None;
        }
        reset
    }

    pub fn session_label(&self, session_id: &str) -> Option<String> {
        if let Some(title) = self.session_titles.get(session_id) {
            return Some(title.clone());
        }
        let index = self
            .sessions
            .iter()
            .position(|session| session.session_id == session_id)?;
        let shell = self.sessions[index].shell.as_str();
        let ordinal = self.sessions[..=index]
            .iter()
            .filter(|session| session.shell.eq_ignore_ascii_case(shell))
            .count();
        let label = shell_display_name(shell);
        Some(if ordinal > 1 {
            format!("{label} {ordinal}")
        } else {
            label
        })
    }

    pub fn active_session_label(&self) -> Option<String> {
        self.session_id().and_then(|id| self.session_label(id))
    }

    pub fn preferences(&self) -> TerminalPreferences {
        TerminalPreferences {
            preferred_shell: self.preferred_shell.clone(),
            preferred_workspace: self.preferred_workspace.clone(),
            navigator_collapsed: self.navigator_collapsed,
            collapsed_groups: self.collapsed_groups.iter().cloned().collect(),
        }
    }

    pub fn restore_preferences(&mut self, preferences: TerminalPreferences) {
        self.preferred_shell = preferences
            .preferred_shell
            .filter(|shell| is_supported_profile(shell));
        self.preferred_workspace = preferences.preferred_workspace;
        self.navigator_collapsed = preferences.navigator_collapsed;
        self.collapsed_groups = preferences.collapsed_groups.into_iter().collect();
    }

    pub fn clear_session(&mut self) {
        self.sessions.clear();
        self.snapshots.clear();
        self.session_titles.clear();
        self.active_session_id = None;
        self.loading = false;
        self.error = None;
        self.pending_input = None;
        self.sending = false;
        self.input = TextEdit::default();
        self.renaming_session_id = None;
        self.rename_input = TextEdit::default();
        self.viewport = None;
        self.resize_pending = None;
        self.next_poll_at = None;
    }
}
