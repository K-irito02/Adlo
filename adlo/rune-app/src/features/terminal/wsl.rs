//! WSL profile state, probe intents and detected/injected profile reconciliation.

use std::collections::BTreeSet;

use adlo_protocol::WslDistroInfo;
use serde::{Deserialize, Serialize};

use super::state::TerminalUiState;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WslProfileStatus {
    #[default]
    Active,
    Deleted,
    Invalid,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InjectedWslProfile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: Option<u32>,
    #[serde(default)]
    pub status: WslProfileStatus,
    #[serde(default)]
    pub in_menus: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WslSettingsRow {
    pub name: String,
    pub version: Option<u32>,
    pub is_default: bool,
    pub duplicate_count: u32,
    pub injected: bool,
    pub stale_status: Option<WslProfileStatus>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WslProbeContext {
    Select,
    Open,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WslProbeIntent {
    SelectPreferred {
        shell: String,
    },
    SelectCenterPreferred {
        shell: String,
    },
    SetDefaultProfile {
        workspace_id: Option<String>,
        shell: String,
    },
    Create {
        workspace_id: Option<String>,
        fallback_current: bool,
        shell: Option<String>,
        center: bool,
    },
    Restart {
        session_id: String,
        center: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WslProbePending {
    pub request_id: u64,
    pub profile: String,
    pub name: String,
    pub context: WslProbeContext,
    pub intent: WslProbeIntent,
}

impl TerminalUiState {
    pub fn wsl_entry(&self, name: &str) -> Option<&InjectedWslProfile> {
        self.wsl_injected_profiles
            .iter()
            .find(|entry| entry.name == name)
    }

    pub fn wsl_entry_is_active(&self, name: &str) -> bool {
        self.wsl_entry(name)
            .is_some_and(|entry| entry.status == WslProfileStatus::Active)
    }

    fn clear_wsl_profile_reference(&mut self, name: &str) {
        let profile = format!("wsl:{name}");
        if self.preferred_shell.as_deref() == Some(profile.as_str()) {
            self.preferred_shell = None;
        }
        if self.center_terminal_profile.as_deref() == Some(profile.as_str()) {
            self.center_terminal_profile = None;
        }
        if self.default_terminal_profile.as_deref() == Some(profile.as_str()) {
            self.default_terminal_profile = None;
        }
        self.workspace_default_profiles
            .retain(|_, shell| shell != &profile);
    }

    pub fn set_wsl_profile_injected(&mut self, name: &str, version: Option<u32>, injected: bool) {
        if injected {
            if let Some(entry) = self
                .wsl_injected_profiles
                .iter_mut()
                .find(|entry| entry.name == name)
            {
                entry.version = version.or(entry.version);
                entry.status = WslProfileStatus::Active;
                entry.in_menus = true;
            } else if !name.trim().is_empty() {
                self.wsl_injected_profiles.push(InjectedWslProfile {
                    name: name.to_string(),
                    version,
                    status: WslProfileStatus::Active,
                    in_menus: true,
                });
            }
        } else {
            self.wsl_injected_profiles
                .retain(|entry| entry.name != name);
            self.clear_wsl_profile_reference(name);
        }
    }

    /// Reconcile saved WSL entries with a successful supported detection.
    /// Deliberately leaves `in_menus` untouched: stale profiles stay in menus
    /// until selected/opened and caught by the guard, matching the legacy UX.
    pub fn reconcile_wsl_after_detection(&mut self, detected: &[WslDistroInfo]) {
        for entry in &mut self.wsl_injected_profiles {
            if let Some(hit) = detected.iter().find(|distro| distro.name == entry.name) {
                entry.version = Some(hit.version);
                entry.status = WslProfileStatus::Active;
            } else if entry.status == WslProfileStatus::Active {
                entry.status = WslProfileStatus::Deleted;
            }
        }
    }

    pub fn mark_wsl_profile_unavailable(&mut self, name: &str, status: WslProfileStatus) {
        if status == WslProfileStatus::Active {
            return;
        }
        if let Some(entry) = self
            .wsl_injected_profiles
            .iter_mut()
            .find(|entry| entry.name == name)
        {
            entry.status = status;
            entry.in_menus = false;
        } else {
            self.wsl_injected_profiles.push(InjectedWslProfile {
                name: name.to_string(),
                version: None,
                status,
                in_menus: false,
            });
        }
        self.clear_wsl_profile_reference(name);
    }

    pub fn remove_wsl_profile(&mut self, name: &str) {
        self.wsl_injected_profiles
            .retain(|entry| entry.name != name);
        self.clear_wsl_profile_reference(name);
    }

    pub fn reset_wsl_group(&mut self) {
        let was_wsl = self
            .preferred_shell
            .as_deref()
            .is_some_and(|shell| shell.starts_with("wsl:"));
        self.wsl_injected_profiles.clear();
        self.wsl_detection_result = None;
        self.wsl_detecting = false;
        self.wsl_detection_failed = false;
        self.wsl_detection_error = None;
        self.wsl_detection_generation = self.wsl_detection_generation.wrapping_add(1);
        self.wsl_probe = None;
        self.wsl_probe_serial = self.wsl_probe_serial.wrapping_add(1);
        if was_wsl {
            self.preferred_shell = None;
        }
        if self
            .center_terminal_profile
            .as_deref()
            .is_some_and(|shell| shell.starts_with("wsl:"))
        {
            self.center_terminal_profile = None;
        }
        if self
            .default_terminal_profile
            .as_deref()
            .is_some_and(|shell| shell.starts_with("wsl:"))
        {
            self.default_terminal_profile = None;
        }
        self.workspace_default_profiles
            .retain(|_, shell| !shell.starts_with("wsl:"));
    }

    pub fn wsl_settings_rows(&self) -> Vec<WslSettingsRow> {
        let mut seen = BTreeSet::new();
        let mut rows = Vec::new();
        let mut add = |name: String, detected: Option<&WslDistroInfo>| {
            if name.trim().is_empty() || !seen.insert(name.clone()) {
                return;
            }
            let saved = self.wsl_entry(&name);
            if let Some(saved) = saved.filter(|entry| entry.status != WslProfileStatus::Active) {
                rows.push(WslSettingsRow {
                    name,
                    version: saved
                        .version
                        .or_else(|| detected.map(|distro| distro.version)),
                    is_default: false,
                    duplicate_count: detected.map_or(1, |distro| distro.duplicate_count.max(1)),
                    injected: false,
                    stale_status: Some(saved.status),
                });
                return;
            }
            rows.push(WslSettingsRow {
                name,
                version: detected
                    .map(|distro| distro.version)
                    .or_else(|| saved.and_then(|entry| entry.version)),
                is_default: detected.is_some_and(|distro| distro.is_default),
                duplicate_count: detected.map_or(1, |distro| distro.duplicate_count.max(1)),
                injected: saved.is_some_and(|entry| {
                    entry.status == WslProfileStatus::Active && entry.in_menus
                }),
                stale_status: None,
            });
        };
        if let Some(result) = self
            .wsl_detection_result
            .as_ref()
            .filter(|result| result.supported)
        {
            for distro in &result.distros {
                add(distro.name.clone(), Some(distro));
            }
        }
        for entry in &self.wsl_injected_profiles {
            add(entry.name.clone(), None);
        }
        rows
    }
}
