//! Terminal session selection, labels, shell profiles and session clearing.

use adlo_protocol::{TerminalSessionInfo, TerminalSnapshot};
use rune::TextEdit;

use super::state::TerminalUiState;
use crate::app::state::{CenterTabKind, ShellState};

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

/// Session owned by the active center terminal tab. `None` covers the center
/// chooser, a non-terminal center tab, and a detached terminal tab.
pub fn center_session_id(shell: &ShellState) -> Option<&str> {
    let tab = shell.active_center_tab()?;
    (tab.kind == CenterTabKind::Terminal)
        .then_some(tab.ref_id.as_deref())
        .flatten()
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
        let active = self
            .active_session_id
            .as_deref()
            .filter(|id| !self.center_sessions.contains(*id))
            .and_then(|id| {
                self.sessions
                    .iter()
                    .find(|session| session.session_id == id)
            });
        if active.is_some() {
            return active;
        }
        let root = self.panel_sessions().next()?;
        let pane = self.active_pane_for_tab(&root.session_id);
        self.sessions
            .iter()
            .find(|session| session.session_id == pane && !self.center_sessions.contains(&pane))
            .or(Some(root))
    }

    pub fn active_snapshot(&self) -> Option<&TerminalSnapshot> {
        self.active_session()
            .and_then(|session| self.snapshots.get(&session.session_id))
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

    /// Profile used when the legacy navigator creates a terminal in a group.
    /// Unlike `preferred_shell` (the toolbar selector), this follows the old
    /// workspace-specific fallback chain and finally the platform default.
    pub fn effective_group_profile(&self, workspace_id: Option<&str>) -> String {
        workspace_id
            .and_then(|id| self.workspace_default_profiles.get(id).cloned())
            .or_else(|| self.default_terminal_profile.clone())
            .unwrap_or_else(|| shell_profiles()[0].0.to_string())
    }

    /// Profile used by the center terminal chooser. It is independent from the
    /// right panel selector and from per-workspace navigator defaults.
    pub fn center_effective_profile(&self) -> String {
        self.center_terminal_profile
            .clone()
            .or_else(|| self.default_terminal_profile.clone())
            .unwrap_or_else(|| shell_profiles()[0].0.to_string())
    }

    pub(crate) fn saved_profile_available(&self, shell: &str) -> bool {
        if shell.starts_with("wsl:") {
            self.profile_available(shell)
        } else {
            is_supported_profile(shell)
        }
    }

    pub fn profile_ids(&self) -> Vec<String> {
        let base = if self.profiles_loaded {
            self.available_profiles.clone()
        } else {
            shell_profiles()
                .iter()
                .map(|(profile, _)| (*profile).to_string())
                .collect()
        };
        let mut ids: Vec<String> = Vec::new();
        for profile in base {
            if profile.starts_with("wsl:") {
                continue;
            }
            if !ids.iter().any(|known| known == &profile) {
                ids.push(profile);
            }
        }
        for entry in &self.wsl_injected_profiles {
            if !entry.in_menus || entry.name.trim().is_empty() {
                continue;
            }
            let profile = format!("wsl:{}", entry.name);
            if !ids.iter().any(|known| known == &profile) {
                ids.push(profile);
            }
        }
        ids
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
        self.available_profiles = profiles
            .into_iter()
            .filter(|profile| !profile.starts_with("wsl:"))
            .collect();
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

    pub fn clear_session(&mut self) {
        self.sessions.clear();
        self.center_sessions.clear();
        self.saved_tabs.clear();
        self.restore_queue.clear();
        self.restore_active = None;
        self.saved_active_panel_root = None;
        self.saved_active_center_root = None;
        self.restore_target_panel = None;
        self.restore_target_center = None;
        self.tab_panes.clear();
        self.pane_active.clear();
        self.tab_layouts.clear();
        self.tab_layout_modes.clear();
        self.free_pane_rects.clear();
        self.split_rects.clear();
        self.free_drag = None;
        self.pane_labels.clear();
        self.pane_colors.clear();
        self.layout_card.close_all();
        self.split_pending = None;
        self.pane_rects.clear();
        self.pane_viewports.clear();
        self.pane_resize_pending.clear();
        self.maximized_pane = None;
        self.snapshots.clear();
        self.session_titles.clear();
        self.active_session_id = None;
        self.loading = false;
        self.error = None;
        self.pending_input = None;
        self.sending = false;
        self.input = TextEdit::default();
        self.center_input = TextEdit::default();
        self.renaming_session_id = None;
        self.rename_input = TextEdit::default();
        self.viewport = None;
        self.viewport_rect = None;
        self.resize_pending = None;
        self.close_more_menu();
        self.close_add_pane_menu();
        self.add_pane_hover = None;
        self.add_pane_focus_pending = None;
        self.close_tab_menu();
        self.close_group_menu();
        self.close_search();
        self.wsl_probe = None;
        self.wsl_probe_serial = self.wsl_probe_serial.wrapping_add(1);
        self.restarting = None;
        self.discard_next_create = false;
        self.center_create_pending = false;
        self.center_create_tab_id = None;
        self.next_poll_at = None;
    }
}
