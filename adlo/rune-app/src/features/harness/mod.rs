//! Shared harness version management state and pure view-model helpers for
//! the DSH and OpenCode settings groups (R6b/R8).

pub mod view;

use std::collections::BTreeMap;

use crate::i18n::{format_t, t};
use adlo_protocol::{
    HarnessEffectiveSource, HarnessSettingsSnapshot, HarnessSourceMode, HarnessSourceStatus,
    HarnessTaskPhase, HarnessVersionCatalog, HarnessVersionInfo, HarnessVersionStatus,
    HarnessVersionTask, Language,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HarnessKind {
    Dsh,
    Opencode,
}

impl HarnessKind {
    pub const ALL: [HarnessKind; 2] = [HarnessKind::Dsh, HarnessKind::Opencode];

    pub fn key(self) -> &'static str {
        match self {
            Self::Dsh => "dsh",
            Self::Opencode => "opencode",
        }
    }

    pub fn tool_name_key(self) -> &'static str {
        match self {
            Self::Dsh => "harness.tool.dsh",
            Self::Opencode => "harness.tool.opencode",
        }
    }

    pub fn short_name_key(self) -> &'static str {
        match self {
            Self::Dsh => "harness.short.dsh",
            Self::Opencode => "harness.short.opencode",
        }
    }

    pub fn tool_name(self, language: Language) -> &'static str {
        t(language, self.tool_name_key())
    }

    pub fn official_site_url(self) -> &'static str {
        match self {
            Self::Dsh => "https://www.deepseek.com/harness",
            Self::Opencode => "https://opencode.ai",
        }
    }

    pub fn npm_url(self) -> &'static str {
        match self {
            Self::Dsh => "https://www.npmjs.com/package/@deepseek-ai/dsh",
            Self::Opencode => "https://www.npmjs.com/package/opencode-ai",
        }
    }

    pub fn github_url(self) -> &'static str {
        match self {
            Self::Dsh => "https://github.com/deepseek-ai/deepseek-harness/releases",
            Self::Opencode => "https://github.com/anomalyco/opencode/releases",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HarnessChannel {
    Stable,
    Prerelease,
}

impl HarnessChannel {
    pub fn key(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Prerelease => "prerelease",
        }
    }

    pub fn title_key(self) -> &'static str {
        match self {
            Self::Stable => "harness.stable",
            Self::Prerelease => "harness.prerelease",
        }
    }

    pub fn desc_key(self) -> &'static str {
        match self {
            Self::Stable => "harness.stableDesc",
            Self::Prerelease => "harness.prereleaseDesc",
        }
    }

    pub fn hint_key(self) -> &'static str {
        match self {
            Self::Stable => "harness.stableHint",
            Self::Prerelease => "harness.prereleaseHint",
        }
    }

    pub fn empty_key(self) -> &'static str {
        match self {
            Self::Stable => "harness.stableEmpty",
            Self::Prerelease => "harness.prereleaseEmpty",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HarnessMutationOutcome {
    Install,
    Update,
    Revert,
    Uninstall,
    Reinstall,
}

impl HarnessMutationOutcome {
    pub fn success_key(self) -> &'static str {
        match self {
            Self::Install => "harness.installedVersion",
            Self::Update => "harness.updated",
            Self::Revert => "harness.switched",
            Self::Uninstall => "harness.uninstalled",
            Self::Reinstall => "harness.reinstalled",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HarnessPendingAction {
    Install,
    Update,
    Revert,
    Uninstall,
    Reinstall,
}

#[derive(Clone, Debug, Default)]
pub struct HarnessVersionUi {
    pub loaded: bool,
    pub loading: bool,
    pub load_generation: u64,
    pub error: Option<String>,
    pub version_failed: bool,
    pub catalog_failed: bool,
    pub source_failed: bool,
    pub version_status: Option<HarnessVersionStatus>,
    pub catalog: Option<HarnessVersionCatalog>,
    pub task: Option<HarnessVersionTask>,
    pub pending: Option<HarnessPendingAction>,
    pub source_saving: bool,
    pub group_reset_busy: bool,
    pub row_errors: BTreeMap<String, String>,
    pub open_channel: Option<HarnessChannel>,
    pub stable_choice: Option<String>,
    pub prerelease_choice: Option<String>,
    pub uninstall_armed: Option<String>,
    pub pending_source_mode: Option<HarnessSourceMode>,
    pub group_reset_rollback: Option<GroupResetRollback>,
}

#[derive(Clone, Debug)]
pub struct GroupResetRollback {
    pub source_mode: HarnessSourceMode,
    pub isolated: bool,
}

impl HarnessVersionUi {
    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.source_saving || self.group_reset_busy
    }

    pub fn row_error(&self, row: &str) -> Option<&String> {
        self.row_errors.get(row)
    }
}

#[derive(Clone, Debug, Default)]
pub struct HarnessPageUi {
    pub version: HarnessVersionUi,
    pub source_status: Option<HarnessSourceStatus>,
    pub isolated_pending: Option<bool>,
    pub isolated_rollback: Option<bool>,
}

impl HarnessPageUi {
    pub fn source_mode(&self) -> HarnessSourceMode {
        self.source_status
            .as_ref()
            .map(|status| status.version_source.mode)
            .unwrap_or_default()
    }

    pub fn resolved_for_mode(&self) -> HarnessEffectiveSource {
        let Some(status) = self.source_status.as_ref() else {
            return HarnessEffectiveSource::None;
        };
        match status.version_source.mode {
            HarnessSourceMode::Auto => status.version_source.resolved_by_mode.auto,
            HarnessSourceMode::System => status.version_source.resolved_by_mode.system,
            HarnessSourceMode::Host => status.version_source.resolved_by_mode.host,
        }
    }

    pub fn effective_source(&self) -> HarnessEffectiveSource {
        self.source_status
            .as_ref()
            .map(|status| status.version_source.effective)
            .unwrap_or(HarnessEffectiveSource::None)
    }

    /// Preference pinned to system install (hides management rows).
    pub fn system_pinned(&self) -> bool {
        self.source_mode() == HarnessSourceMode::System
            || self.resolved_for_mode() == HarnessEffectiveSource::System
    }

    /// System install is actually in effect (hides the current-version row
    /// and the OpenCode isolated-session-db toggle).
    pub fn system_managed(&self) -> bool {
        self.resolved_for_mode() == HarnessEffectiveSource::System
    }

    pub fn manage_visible(&self) -> bool {
        !self.system_pinned()
    }

    pub fn current_selected(&self) -> Option<&str> {
        self.version
            .version_status
            .as_ref()
            .and_then(|status| status.current_selected.as_deref())
    }

    pub fn installed(&self) -> &[String] {
        self.version
            .version_status
            .as_ref()
            .map(|status| status.installed.as_slice())
            .unwrap_or(&[])
    }

    pub fn isolated_enabled(&self) -> bool {
        if let Some(pending) = self.isolated_pending {
            return pending;
        }
        if let Some(status) = &self.source_status {
            return status.isolated_session_db.unwrap_or(false);
        }
        false
    }

    pub fn channel_infos(&self, channel: HarnessChannel) -> Vec<HarnessVersionInfo> {
        let catalog = self.version.catalog.as_ref();
        let mut base: Vec<HarnessVersionInfo> = match channel {
            HarnessChannel::Stable => catalog
                .map(|catalog| catalog.stable.clone())
                .unwrap_or_default(),
            HarnessChannel::Prerelease => catalog
                .map(|catalog| catalog.prerelease.clone())
                .unwrap_or_default(),
        };
        if channel == HarnessChannel::Stable
            && base.is_empty()
            && let Some(latest) = catalog.and_then(|catalog| catalog.latest_stable.clone())
        {
            base.push(HarnessVersionInfo {
                version: latest,
                published_at: None,
            });
        }
        base.truncate(25);
        let mut seen: std::collections::BTreeSet<String> =
            base.iter().map(|info| info.version.clone()).collect();
        for installed in self.installed() {
            if seen.contains(installed) {
                continue;
            }
            let prerelease = is_prerelease_version(installed);
            if prerelease != (channel == HarnessChannel::Prerelease) {
                continue;
            }
            let info = catalog
                .and_then(|catalog| {
                    catalog
                        .stable
                        .iter()
                        .chain(catalog.prerelease.iter())
                        .find(|info| info.version == *installed)
                        .cloned()
                })
                .unwrap_or_else(|| HarnessVersionInfo {
                    version: installed.clone(),
                    published_at: None,
                });
            seen.insert(installed.clone());
            base.push(info);
        }
        base
    }

    pub fn effective_channel_version(&self, channel: HarnessChannel) -> Option<String> {
        let infos = self.channel_infos(channel);
        let choice = match channel {
            HarnessChannel::Stable => self.version.stable_choice.as_deref(),
            HarnessChannel::Prerelease => self.version.prerelease_choice.as_deref(),
        };
        if let Some(choice) = choice
            && infos.iter().any(|info| info.version == choice)
        {
            return Some(choice.to_string());
        }
        if let Some(current) = self.current_selected()
            && infos.iter().any(|info| info.version == current)
        {
            return Some(current.to_string());
        }
        infos.first().map(|info| info.version.clone())
    }

    pub fn channel_unknown(&self, channel: HarnessChannel) -> bool {
        let status_unknown = self
            .version
            .version_status
            .as_ref()
            .is_some_and(|status| status.prerelease_unknown);
        self.version.catalog.is_none()
            || self.version.catalog_failed
            || (channel == HarnessChannel::Prerelease && status_unknown)
    }

    pub fn apply_snapshot(&mut self, snapshot: HarnessSettingsSnapshot) {
        let had_version = self.version.version_status.is_some();
        let had_source = self.source_status.is_some();
        match snapshot.source_status {
            Some(status) => {
                self.source_status = Some(status);
                self.version.source_failed = false;
            }
            None => {
                if !had_source {
                    self.version.source_failed = true;
                }
            }
        }
        match snapshot.version_status {
            Some(status) => {
                self.version.version_status = Some(status);
                self.version.version_failed = false;
            }
            None => {
                if !had_version {
                    self.version.version_failed = true;
                }
            }
        }
        match snapshot.catalog {
            Some(catalog) => {
                self.version.catalog = Some(catalog);
                self.version.catalog_failed = false;
            }
            None => {
                self.version.catalog_failed = true;
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct HarnessUiState {
    pub dsh: HarnessPageUi,
    pub opencode: HarnessPageUi,
    /// Pending DSH version-source mode applied on the next launch/restart.
    pub pending_dsh_source: Option<HarnessSourceMode>,
}

impl HarnessUiState {
    pub fn page(&self, kind: HarnessKind) -> &HarnessPageUi {
        match kind {
            HarnessKind::Dsh => &self.dsh,
            HarnessKind::Opencode => &self.opencode,
        }
    }

    pub fn page_mut(&mut self, kind: HarnessKind) -> &mut HarnessPageUi {
        match kind {
            HarnessKind::Dsh => &mut self.dsh,
            HarnessKind::Opencode => &mut self.opencode,
        }
    }
}

pub fn is_prerelease_version(version: &str) -> bool {
    let core = version.split('+').next().unwrap_or(version);
    core.contains('-')
}

pub fn task_phase_label_key(phase: HarnessTaskPhase) -> &'static str {
    match phase {
        HarnessTaskPhase::Preparing => "harness.phasePreparing",
        HarnessTaskPhase::Installing => "harness.phaseInstalling",
        HarnessTaskPhase::Removing => "harness.phaseRemoving",
        HarnessTaskPhase::Finalizing => "harness.phaseFinalizing",
    }
}

pub fn task_cancel_label_key(kind: &str) -> &'static str {
    if kind.contains("uninstall") {
        "harness.cancelUninstall"
    } else if kind.contains("reinstall") {
        "harness.cancelReinstall"
    } else {
        "harness.cancelInstall"
    }
}

pub fn is_cancelled_message(message: &str) -> bool {
    message.to_ascii_lowercase().contains("cancel")
}

pub fn describe_harness_error(language: Language, message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("another version task") || lower.contains("task_conflict") {
        return t(language, "harness.errorBusy").to_string();
    }
    if lower.contains("cancel") {
        return t(language, "harness.cancelled").to_string();
    }
    if lower.contains("not found")
        || lower.contains("not installed")
        || lower.contains("no selected version")
        || lower.contains("no release published")
        || lower.contains("not_found")
    {
        return t(language, "harness.errorNotFound").to_string();
    }
    if lower.contains("network")
        || lower.contains("timeout")
        || lower.contains("unavailable")
        || lower.contains("econn")
        || lower.contains("enotfound")
        || lower.contains("proxy")
    {
        return t(language, "harness.errorNetwork").to_string();
    }
    if lower.contains("io error") || lower.contains("i/o") || lower.contains("permission") {
        return t(language, "harness.errorIo").to_string();
    }
    if lower.contains("invalid") {
        return t(language, "harness.errorInvalid").to_string();
    }
    let trimmed = message.trim();
    if trimmed.is_empty() {
        t(language, "harness.opFailed").to_string()
    } else if trimmed.chars().count() > 200 {
        let shortened: String = trimmed.chars().take(200).collect();
        format!("{shortened}…")
    } else {
        trimmed.to_string()
    }
}

pub fn source_summary(language: Language, page: &HarnessPageUi) -> Option<String> {
    let status = page.source_status.as_ref()?;
    let config = &status.config;
    let registry = crate::features::network::registry_label(language, &config.npm_registry);
    let title = t(language, "harness.sourceSummaryTitle");
    let mode = match config.source_mode {
        adlo_protocol::DownloadSourceMode::Auto => t(language, "harness.sourceSummaryAuto"),
        adlo_protocol::DownloadSourceMode::Manual => t(language, "harness.sourceSummaryManual"),
    };
    Some(format!(
        "{} · {}",
        format_t(
            language,
            "harness.sourceSummary",
            &[("title", title), ("registry", &registry)],
        ),
        format_t(language, "harness.sourceSummaryMode", &[("mode", mode)]),
    ))
}

pub fn resolved_source_label(
    language: Language,
    source: HarnessEffectiveSource,
) -> Option<&'static str> {
    match source {
        HarnessEffectiveSource::System => Some(t(language, "harness.sourceSystem")),
        HarnessEffectiveSource::Host => Some(t(language, "harness.sourceHost")),
        HarnessEffectiveSource::Running => Some(t(language, "harness.sourceRunning")),
        HarnessEffectiveSource::None => None,
    }
}
