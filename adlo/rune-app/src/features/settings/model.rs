//! Settings vocabulary and pure preference/reset/workspace helpers.

use std::collections::BTreeMap;

use adlo_protocol::{
    BrowserDefaultOpenLocation, BrowserDownloadMode, DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS,
    DEFAULT_BROWSER_SHARE_PROFILE, DEFAULT_BROWSER_SUSPEND_WHITELIST_ENABLED, ENV_DEP_KEYS,
    FontPreferences, LanguagePreference, LinkOpenMethod, LogLevel, LogMode, MAX_BROWSER_SUSPEND_MS,
    MAX_BROWSER_SUSPEND_WHITELIST, MAX_CONCURRENT_WORKSPACES, MIN_BROWSER_SUSPEND_MS,
    MIN_CONCURRENT_WORKSPACES, Preferences, PreferencesPatch, SourceMode, ThemeMode,
    normalize_download_dir, normalize_origin,
};
use rune::TextEdit;

pub use crate::app::state::SettingsGroup;

/// Groups that expose a reset affordance in the navigation (the About group
/// has no default state to reset).
pub const RESETTABLE_GROUPS: [SettingsGroup; 11] = [
    SettingsGroup::General,
    SettingsGroup::Workspace,
    SettingsGroup::Storage,
    SettingsGroup::Shortcuts,
    SettingsGroup::Terminal,
    SettingsGroup::Browser,
    SettingsGroup::OpenMethod,
    SettingsGroup::Dsh,
    SettingsGroup::Opencode,
    SettingsGroup::Network,
    SettingsGroup::Environment,
];

/// Whether a settings group is implemented in M1 (General and Environment) or
/// is a truthful placeholder page in the current slice.
pub fn is_placeholder(group: SettingsGroup) -> bool {
    !matches!(
        group,
        SettingsGroup::General
            | SettingsGroup::Workspace
            | SettingsGroup::Storage
            | SettingsGroup::Shortcuts
            | SettingsGroup::About
            | SettingsGroup::Terminal
            | SettingsGroup::Browser
            | SettingsGroup::OpenMethod
            | SettingsGroup::Environment
            | SettingsGroup::Dsh
            | SettingsGroup::Opencode
            | SettingsGroup::Network
    )
}

/// Row identifiers used by per-row reset buttons and search anchors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsRow {
    Language,
    Theme,
    LogLevel,
    TerminalLogMode,
    DebugLogMode,
    FontUi,
    FontCode,
    FontTerminal,
    MaxConcurrent,
    PriorityList,
    DeferredList,
    NaturalOrder,
    LinkOpenMethod,
    AgentLinkIntercept,
    BrowserDefaultOpenLocation,
    BrowserShareProfile,
    BrowserSuspend,
    BrowserDownloadMode,
    BrowserDownloadDir,
    StorageDownloadDir,
}

impl SettingsRow {
    pub fn anchor(self) -> &'static str {
        match self {
            Self::Language => "language",
            Self::Theme => "theme",
            Self::LogLevel => "logLevel",
            Self::TerminalLogMode => "terminalLogMode",
            Self::DebugLogMode => "debugLogMode",
            Self::FontUi => "fontUi",
            Self::FontCode => "fontCode",
            Self::FontTerminal => "fontTerminal",
            Self::MaxConcurrent => "maxConcurrentWorkspaces",
            Self::PriorityList => "priorityList",
            Self::DeferredList => "deferredList",
            Self::NaturalOrder => "naturalList",
            Self::LinkOpenMethod => "linkOpenMethod",
            Self::AgentLinkIntercept => "agentLinkIntercept",
            Self::BrowserDefaultOpenLocation => "browserDefaultOpenLocation",
            Self::BrowserShareProfile => "profile",
            Self::BrowserSuspend => "performance",
            Self::BrowserDownloadMode => "downloadMode",
            Self::BrowserDownloadDir => "downloadPath",
            Self::StorageDownloadDir => "downloadPath",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LogModeKind {
    Terminal,
    Debug,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkspaceListKind {
    Priority,
    Deferred,
    Natural,
}

impl WorkspaceListKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Priority => "priority",
            Self::Deferred => "deferred",
            Self::Natural => "natural",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct WorkspaceValues {
    pub max: u32,
    pub priority: Vec<String>,
    pub deferred: Vec<String>,
    pub natural: Vec<String>,
}

impl WorkspaceValues {
    pub fn from_preferences(prefs: &Preferences) -> Self {
        Self {
            max: prefs.max_concurrent_workspaces,
            priority: prefs.workspace_priority_ids.clone(),
            deferred: prefs.workspace_deferred_ids.clone(),
            natural: prefs.workspace_natural_order.clone(),
        }
    }

    pub fn apply_to(&self, prefs: &mut Preferences) {
        prefs.max_concurrent_workspaces = self.max;
        prefs.workspace_priority_ids = self.priority.clone();
        prefs.workspace_deferred_ids = self.deferred.clone();
        prefs.workspace_natural_order = self.natural.clone();
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct WorkspacePending {
    pub previous: WorkspaceValues,
    pub due: f64,
}

pub fn workspace_patch(values: &WorkspaceValues) -> PreferencesPatch {
    PreferencesPatch {
        max_concurrent_workspaces: Some(values.max),
        workspace_priority_ids: Some(values.priority.clone()),
        workspace_deferred_ids: Some(values.deferred.clone()),
        workspace_natural_order: Some(values.natural.clone()),
        ..PreferencesPatch::default()
    }
}

/// Sync the natural loading order with the visible workspace ids: configured
/// entries stay in order when still visible and not assigned to priority or
/// deferred lists; remaining visible workspaces are appended in stable order.
pub fn sync_natural_order(
    visible_ids: &[String],
    priority: &[String],
    deferred: &[String],
    current: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    for id in current {
        if visible_ids.contains(id)
            && !priority.contains(id)
            && !deferred.contains(id)
            && !out.contains(id)
        {
            out.push(id.clone());
        }
    }
    for id in visible_ids {
        if !priority.contains(id) && !deferred.contains(id) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

fn swap_in(list: &mut [String], index: usize, up: bool) -> bool {
    if list.is_empty() {
        return false;
    }
    let target = if up {
        if index == 0 {
            return false;
        }
        index - 1
    } else {
        if index + 1 >= list.len() {
            return false;
        }
        index + 1
    };
    list.swap(index, target);
    true
}

/// Edit workspace list state purely; returns true when something changed.
pub fn workspace_move(
    values: &mut WorkspaceValues,
    visible_ids: &[String],
    list: WorkspaceListKind,
    id: &str,
    up: bool,
) -> bool {
    match list {
        WorkspaceListKind::Priority => {
            let Some(index) = values.priority.iter().position(|item| item == id) else {
                return false;
            };
            swap_in(&mut values.priority, index, up)
        }
        WorkspaceListKind::Deferred => {
            let Some(index) = values.deferred.iter().position(|item| item == id) else {
                return false;
            };
            swap_in(&mut values.deferred, index, up)
        }
        WorkspaceListKind::Natural => {
            let mut natural = sync_natural_order(
                visible_ids,
                &values.priority,
                &values.deferred,
                &values.natural,
            );
            let Some(index) = natural.iter().position(|item| item == id) else {
                return false;
            };
            let changed = swap_in(&mut natural, index, up);
            if changed {
                values.natural = natural;
            }
            changed
        }
    }
}

/// Remove a workspace from priority/deferred; it returns to the head of the
/// regular (natural) list. Removing from priority/deferred matches the legacy
/// drag-out behaviour.
pub fn workspace_remove(
    values: &mut WorkspaceValues,
    visible_ids: &[String],
    list: WorkspaceListKind,
    id: &str,
) -> bool {
    match list {
        WorkspaceListKind::Priority => {
            let before = values.priority.len();
            values.priority.retain(|item| item != id);
            if values.priority.len() == before {
                return false;
            }
            values.natural.retain(|item| item != id);
            values.natural.insert(0, id.to_string());
            values.natural = sync_natural_order(
                visible_ids,
                &values.priority,
                &values.deferred,
                &values.natural,
            );
            true
        }
        WorkspaceListKind::Deferred => {
            let before = values.deferred.len();
            values.deferred.retain(|item| item != id);
            if values.deferred.len() == before {
                return false;
            }
            values.natural.retain(|item| item != id);
            values.natural.insert(0, id.to_string());
            values.natural = sync_natural_order(
                visible_ids,
                &values.priority,
                &values.deferred,
                &values.natural,
            );
            true
        }
        WorkspaceListKind::Natural => false,
    }
}

/// Assign a visible workspace to priority/deferred/natural. Priority and
/// deferred are disjoint; natural means "not in either special list" and is
/// moved to the head of the regular order.
pub fn workspace_assign(
    values: &mut WorkspaceValues,
    visible_ids: &[String],
    id: &str,
    list: WorkspaceListKind,
) -> bool {
    if !visible_ids.iter().any(|visible| visible == id) {
        return false;
    }
    let before = values.clone();
    values.priority.retain(|item| item != id);
    values.deferred.retain(|item| item != id);
    values.natural.retain(|item| item != id);
    match list {
        WorkspaceListKind::Priority => values.priority.push(id.to_string()),
        WorkspaceListKind::Deferred => values.deferred.push(id.to_string()),
        WorkspaceListKind::Natural => values.natural.insert(0, id.to_string()),
    }
    values.natural = sync_natural_order(
        visible_ids,
        &values.priority,
        &values.deferred,
        &values.natural,
    );
    *values != before
}

pub fn clamp_max_concurrent(value: i64) -> u32 {
    value.clamp(
        MIN_CONCURRENT_WORKSPACES as i64,
        MAX_CONCURRENT_WORKSPACES as i64,
    ) as u32
}

/// Local mirror of the server preference patch rules used for optimistic UI
/// updates. The server remains the source of truth and rejects invalid input.
pub fn apply_preferences_patch(
    current: &Preferences,
    patch: &PreferencesPatch,
) -> Result<Preferences, String> {
    if patch.reset == Some(true) {
        return Ok(Preferences::default());
    }
    if patch.is_empty() {
        return Err("preference patch must change at least one field".into());
    }
    let mut next = current.clone();
    if let Some(theme) = patch.theme_mode {
        next.theme_mode = theme;
    }
    if let Some(language) = patch.language {
        next.language = language;
    }
    if let Some(env_sources) = &patch.env_sources {
        for key in env_sources.keys() {
            if !ENV_DEP_KEYS.contains(&key.as_str()) {
                return Err(format!("unknown environment dependency: {key}"));
            }
        }
        next.env_sources = env_sources.clone();
        for key in ENV_DEP_KEYS {
            next.env_sources
                .entry(key.to_string())
                .or_insert(SourceMode::Auto);
        }
    }
    if let Some(level) = patch.log_level {
        next.log_level = level;
    }
    if let Some(mode) = patch.terminal_log_mode {
        next.terminal_log_mode = mode;
    }
    if let Some(mode) = patch.debug_log_mode {
        next.debug_log_mode = mode;
    }
    if let Some(keybinds) = &patch.keybinds {
        let mut clean = BTreeMap::new();
        for (command, binding) in keybinds {
            let command = command.trim();
            let binding = binding.trim();
            if command.is_empty() || binding.is_empty() || binding.len() > 80 {
                return Err("invalid keybind".into());
            }
            clean.insert(command.to_string(), binding.to_string());
        }
        next.keybinds = clean;
    }
    if let Some(fonts) = &patch.fonts {
        next.fonts = FontPreferences {
            ui_font: fonts.ui_font.trim().to_string(),
            code_font: fonts.code_font.trim().to_string(),
            terminal_font: fonts.terminal_font.trim().to_string(),
        };
    }
    if let Some(max) = patch.max_concurrent_workspaces {
        if !(MIN_CONCURRENT_WORKSPACES..=MAX_CONCURRENT_WORKSPACES).contains(&max) {
            return Err("maxConcurrentWorkspaces must be between 1 and 20".into());
        }
        next.max_concurrent_workspaces = max;
    }
    if let Some(priority) = &patch.workspace_priority_ids {
        next.workspace_priority_ids = priority.iter().map(|id| id.trim().to_string()).collect();
    }
    if let Some(deferred) = &patch.workspace_deferred_ids {
        next.workspace_deferred_ids = deferred.iter().map(|id| id.trim().to_string()).collect();
    }
    if let Some(order) = &patch.workspace_natural_order {
        next.workspace_natural_order = order.iter().map(|id| id.trim().to_string()).collect();
    }
    for id in &next.workspace_priority_ids {
        if next.workspace_deferred_ids.contains(id) {
            return Err("workspace cannot be in both priority and deferred lists".into());
        }
    }
    if let Some(method) = patch.link_open_method {
        next.link_open_method = method;
    }
    if let Some(intercept) = patch.agent_link_intercept {
        next.agent_link_intercept = intercept;
    }
    if let Some(suspend) = patch.browser_inactive_tab_suspend_ms {
        if suspend != 0 && !(MIN_BROWSER_SUSPEND_MS..=MAX_BROWSER_SUSPEND_MS).contains(&suspend) {
            return Err("browserInactiveTabSuspendMs is out of range".into());
        }
        next.browser_inactive_tab_suspend_ms = suspend;
    }
    if let Some(share) = patch.browser_share_profile {
        next.browser_share_profile = share;
    }
    if let Some(location) = patch.browser_default_open_location {
        next.browser_default_open_location = location;
    }
    if let Some(enabled) = patch.browser_suspend_whitelist_enabled {
        next.browser_suspend_whitelist_enabled = enabled;
    }
    if let Some(entries) = &patch.browser_suspend_whitelist {
        if entries.len() > MAX_BROWSER_SUSPEND_WHITELIST {
            return Err("browserSuspendWhitelist has too many origins".into());
        }
        let mut clean = Vec::new();
        for raw in entries {
            let Some(origin) = normalize_origin(raw) else {
                return Err(format!("invalid browser origin: {raw}"));
            };
            if !clean.contains(&origin) {
                clean.push(origin);
            }
        }
        next.browser_suspend_whitelist = clean;
    }
    if let Some(mode) = patch.download_mode {
        next.download_mode = mode;
    }
    if let Some(raw) = &patch.download_default_dir {
        next.download_default_dir =
            normalize_download_dir(raw).map_err(|error| error.to_string())?;
    }
    if let Some(migrate) = patch.migrate_tracked_on_change {
        next.migrate_tracked_on_change = migrate;
    }
    if let Some(version) = &patch.skipped_update_version {
        let trimmed = version.trim().trim_start_matches(['v', 'V']);
        if trimmed.is_empty()
            || trimmed.len() > 64
            || trimmed
                .chars()
                .any(|ch| ch.is_control() || ch.is_whitespace())
            || !trimmed
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '+'))
        {
            return Err("invalid update version".into());
        }
        next.skipped_update_version = Some(trimmed.to_string());
    }
    if let Some(checked_at) = patch.update_last_checked_at {
        next.update_last_checked_at = Some(checked_at);
    }
    Ok(next)
}

pub fn general_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        log_level: Some(LogLevel::Info),
        terminal_log_mode: Some(LogMode::Overwrite),
        debug_log_mode: Some(LogMode::Overwrite),
        fonts: Some(FontPreferences::default()),
        ..PreferencesPatch::default()
    }
}

pub fn workspace_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        max_concurrent_workspaces: Some(adlo_protocol::DEFAULT_MAX_CONCURRENT_WORKSPACES),
        workspace_priority_ids: Some(Vec::new()),
        workspace_deferred_ids: Some(Vec::new()),
        ..PreferencesPatch::default()
    }
}

pub fn shortcuts_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        keybinds: Some(BTreeMap::new()),
        ..PreferencesPatch::default()
    }
}

pub fn open_method_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        link_open_method: Some(LinkOpenMethod::Middle),
        agent_link_intercept: Some(false),
        ..PreferencesPatch::default()
    }
}

pub fn browser_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        browser_inactive_tab_suspend_ms: Some(DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS),
        browser_share_profile: Some(DEFAULT_BROWSER_SHARE_PROFILE),
        browser_default_open_location: Some(BrowserDefaultOpenLocation::Center),
        browser_suspend_whitelist_enabled: Some(DEFAULT_BROWSER_SUSPEND_WHITELIST_ENABLED),
        browser_suspend_whitelist: Some(Vec::new()),
        download_mode: Some(BrowserDownloadMode::Auto),
        download_default_dir: Some(String::new()),
        migrate_tracked_on_change: Some(false),
        ..PreferencesPatch::default()
    }
}

pub fn storage_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        download_default_dir: Some(String::new()),
        migrate_tracked_on_change: Some(false),
        ..PreferencesPatch::default()
    }
}

pub fn environment_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        env_sources: Some(
            ENV_DEP_KEYS
                .iter()
                .map(|key| ((*key).to_string(), SourceMode::Auto))
                .collect(),
        ),
        ..PreferencesPatch::default()
    }
}

pub fn reset_all_patch() -> PreferencesPatch {
    PreferencesPatch {
        log_level: Some(LogLevel::Info),
        terminal_log_mode: Some(LogMode::Overwrite),
        debug_log_mode: Some(LogMode::Overwrite),
        fonts: Some(FontPreferences::default()),
        max_concurrent_workspaces: Some(adlo_protocol::DEFAULT_MAX_CONCURRENT_WORKSPACES),
        workspace_priority_ids: Some(Vec::new()),
        workspace_deferred_ids: Some(Vec::new()),
        workspace_natural_order: Some(Vec::new()),
        keybinds: Some(BTreeMap::new()),
        link_open_method: Some(LinkOpenMethod::Middle),
        agent_link_intercept: Some(false),
        ..PreferencesPatch::default()
    }
}

/// Direct preference patch for a group reset, when the group is backed by
/// preference fields. Terminal/environment are handled specially.
pub fn group_reset_patch(group: SettingsGroup) -> Option<PreferencesPatch> {
    match group {
        SettingsGroup::General => Some(general_reset_patch()),
        SettingsGroup::Workspace => Some(workspace_reset_patch()),
        SettingsGroup::Shortcuts => Some(shortcuts_reset_patch()),
        SettingsGroup::OpenMethod => Some(open_method_reset_patch()),
        SettingsGroup::Environment => Some(environment_reset_patch()),
        SettingsGroup::Browser => Some(browser_reset_patch()),
        SettingsGroup::Storage => Some(storage_reset_patch()),
        _ => None,
    }
}

pub fn group_reset_available(group: SettingsGroup) -> bool {
    matches!(
        group,
        SettingsGroup::General
            | SettingsGroup::Workspace
            | SettingsGroup::Shortcuts
            | SettingsGroup::OpenMethod
            | SettingsGroup::Environment
            | SettingsGroup::Terminal
            | SettingsGroup::Browser
            | SettingsGroup::Storage
    )
}

pub fn row_reset_patch(row: SettingsRow) -> PreferencesPatch {
    match row {
        SettingsRow::Language => PreferencesPatch {
            language: Some(LanguagePreference::System),
            ..PreferencesPatch::default()
        },
        SettingsRow::Theme => PreferencesPatch {
            theme_mode: Some(ThemeMode::System),
            ..PreferencesPatch::default()
        },
        SettingsRow::LogLevel => PreferencesPatch {
            log_level: Some(LogLevel::Info),
            ..PreferencesPatch::default()
        },
        SettingsRow::TerminalLogMode => PreferencesPatch {
            terminal_log_mode: Some(LogMode::Overwrite),
            ..PreferencesPatch::default()
        },
        SettingsRow::DebugLogMode => PreferencesPatch {
            debug_log_mode: Some(LogMode::Overwrite),
            ..PreferencesPatch::default()
        },
        SettingsRow::FontUi => PreferencesPatch {
            fonts: Some(FontPreferences {
                ui_font: String::new(),
                ..FontPreferences::default()
            }),
            ..PreferencesPatch::default()
        },
        SettingsRow::FontCode => PreferencesPatch {
            fonts: Some(FontPreferences {
                code_font: String::new(),
                ..FontPreferences::default()
            }),
            ..PreferencesPatch::default()
        },
        SettingsRow::FontTerminal => PreferencesPatch {
            fonts: Some(FontPreferences {
                terminal_font: String::new(),
                ..FontPreferences::default()
            }),
            ..PreferencesPatch::default()
        },
        SettingsRow::MaxConcurrent => PreferencesPatch {
            max_concurrent_workspaces: Some(adlo_protocol::DEFAULT_MAX_CONCURRENT_WORKSPACES),
            ..PreferencesPatch::default()
        },
        SettingsRow::PriorityList => PreferencesPatch {
            workspace_priority_ids: Some(Vec::new()),
            ..PreferencesPatch::default()
        },
        SettingsRow::DeferredList => PreferencesPatch {
            workspace_deferred_ids: Some(Vec::new()),
            ..PreferencesPatch::default()
        },
        SettingsRow::NaturalOrder => PreferencesPatch {
            workspace_natural_order: Some(Vec::new()),
            ..PreferencesPatch::default()
        },
        SettingsRow::LinkOpenMethod => PreferencesPatch {
            link_open_method: Some(LinkOpenMethod::Middle),
            ..PreferencesPatch::default()
        },
        SettingsRow::AgentLinkIntercept => PreferencesPatch {
            agent_link_intercept: Some(false),
            ..PreferencesPatch::default()
        },
        SettingsRow::BrowserDefaultOpenLocation => PreferencesPatch {
            browser_default_open_location: Some(BrowserDefaultOpenLocation::Center),
            ..PreferencesPatch::default()
        },
        SettingsRow::BrowserShareProfile => PreferencesPatch {
            browser_share_profile: Some(DEFAULT_BROWSER_SHARE_PROFILE),
            ..PreferencesPatch::default()
        },
        SettingsRow::BrowserSuspend => PreferencesPatch {
            browser_inactive_tab_suspend_ms: Some(DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS),
            browser_suspend_whitelist_enabled: Some(DEFAULT_BROWSER_SUSPEND_WHITELIST_ENABLED),
            browser_suspend_whitelist: Some(Vec::new()),
            ..PreferencesPatch::default()
        },
        SettingsRow::BrowserDownloadMode => PreferencesPatch {
            download_mode: Some(BrowserDownloadMode::Auto),
            ..PreferencesPatch::default()
        },
        SettingsRow::BrowserDownloadDir | SettingsRow::StorageDownloadDir => PreferencesPatch {
            download_default_dir: Some(String::new()),
            migrate_tracked_on_change: Some(false),
            ..PreferencesPatch::default()
        },
    }
}

pub fn general_at_default(prefs: &Preferences) -> bool {
    prefs.log_level == LogLevel::Info
        && prefs.terminal_log_mode == LogMode::Overwrite
        && prefs.debug_log_mode == LogMode::Overwrite
        && prefs.fonts == FontPreferences::default()
}

pub fn workspace_at_default(prefs: &Preferences) -> bool {
    prefs.max_concurrent_workspaces == adlo_protocol::DEFAULT_MAX_CONCURRENT_WORKSPACES
        && prefs.workspace_priority_ids.is_empty()
        && prefs.workspace_deferred_ids.is_empty()
}

pub fn open_method_at_default(prefs: &Preferences) -> bool {
    prefs.link_open_method == LinkOpenMethod::Middle && !prefs.agent_link_intercept
}

pub fn environment_at_default(prefs: &Preferences) -> bool {
    ENV_DEP_KEYS
        .iter()
        .all(|key| prefs.env_sources.get(*key) == Some(&SourceMode::Auto))
}

pub fn browser_at_default(prefs: &Preferences) -> bool {
    prefs.browser_inactive_tab_suspend_ms == DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS
        && prefs.browser_share_profile == DEFAULT_BROWSER_SHARE_PROFILE
        && prefs.browser_default_open_location == BrowserDefaultOpenLocation::Center
        && prefs.browser_suspend_whitelist_enabled == DEFAULT_BROWSER_SUSPEND_WHITELIST_ENABLED
        && prefs.browser_suspend_whitelist.is_empty()
        && prefs.download_mode == BrowserDownloadMode::Auto
        && prefs.download_default_dir.is_none()
        && !prefs.migrate_tracked_on_change
}

pub fn storage_at_default(prefs: &Preferences) -> bool {
    prefs.download_default_dir.is_none() && !prefs.migrate_tracked_on_change
}

pub fn settings_group_at_default(
    prefs: &Preferences,
    group: SettingsGroup,
    terminal_at_default: bool,
) -> bool {
    match group {
        SettingsGroup::General => general_at_default(prefs),
        SettingsGroup::Workspace => workspace_at_default(prefs),
        SettingsGroup::Shortcuts => {
            crate::features::settings::shortcuts::keybinds_at_default(prefs)
        }
        SettingsGroup::OpenMethod => open_method_at_default(prefs),
        SettingsGroup::Environment => environment_at_default(prefs),
        SettingsGroup::Terminal => terminal_at_default,
        SettingsGroup::Browser => browser_at_default(prefs),
        SettingsGroup::Storage => storage_at_default(prefs),
        SettingsGroup::Dsh
        | SettingsGroup::Opencode
        | SettingsGroup::Network
        | SettingsGroup::About => true,
    }
}

/// Ordered reset-all plan. Mirrors the legacy group order: preferences
/// (general/workspace/shortcuts/open method) -> browser -> dsh -> network ->
/// storage. Steps without a persisted backend in this slice are marked
/// unavailable and reported as skipped, never faked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResetTarget {
    Preferences,
    Browser,
    Dsh,
    Network,
    Storage,
}

impl ResetTarget {
    pub fn key(self) -> &'static str {
        match self {
            Self::Preferences => "preferences",
            Self::Browser => "browser",
            Self::Dsh => "dsh",
            Self::Network => "network",
            Self::Storage => "storage",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Preferences => "settingsResetAllScopePreferences",
            Self::Browser => "settingsBrowser",
            Self::Dsh => "settingsDsh",
            Self::Network => "settingsNetwork",
            Self::Storage => "storageTitle",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResetPlanStep {
    pub target: ResetTarget,
    pub available: bool,
}

pub const RESET_ALL_ORDER: [ResetPlanStep; 5] = [
    ResetPlanStep {
        target: ResetTarget::Preferences,
        available: true,
    },
    ResetPlanStep {
        target: ResetTarget::Browser,
        available: false,
    },
    ResetPlanStep {
        target: ResetTarget::Dsh,
        available: false,
    },
    ResetPlanStep {
        target: ResetTarget::Network,
        available: false,
    },
    ResetPlanStep {
        target: ResetTarget::Storage,
        available: false,
    },
];

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ResetAllSummary {
    pub done: Vec<ResetTarget>,
    pub failed: Option<ResetTarget>,
    pub error: Option<String>,
    pub skipped: Vec<ResetTarget>,
    pub restart_required: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum ResetAllPhase {
    #[default]
    Idle,
    Running {
        target: ResetTarget,
    },
    Finished(ResetAllSummary),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutDialogKind {
    License,
    Credits,
    Notices,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShortcutCaptureTarget {
    Command(String),
    Search,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutCapture {
    pub target: ShortcutCaptureTarget,
    pub preview: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpKind {
    Group,
    Row,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsJump {
    pub group: SettingsGroup,
    pub anchor: String,
    pub kind: JumpKind,
}

pub const SEARCH_HISTORY_LIMIT: usize = 10;

/// Shell/settings interaction state owned by the root app state.
pub struct SettingsUiState {
    pub history: Vec<String>,
    pub search_index: usize,
    pub jump: Option<SettingsJump>,
    pub reset_group_pending: Option<SettingsGroup>,
    pub reset_all_open: bool,
    pub reset_all_phase: ResetAllPhase,
    pub workspace_pending: Option<WorkspacePending>,
    pub workspace_inflight: Option<WorkspaceValues>,
    pub workspace_max_input: TextEdit,
    pub font_drafts: [TextEdit; 3],
    pub shortcut_search: TextEdit,
    pub shortcut_capture: Option<ShortcutCapture>,
    pub shortcut_capture_previous_search: String,
    pub shortcut_warning: Option<String>,
    pub last_unimplemented_shortcut: Option<String>,
    pub about_dialog: Option<AboutDialogKind>,
    pub last_opened_url: Option<String>,
    /// Preferences snapshot taken before an optimistic change; restored when
    /// the server rejects the patch.
    pub preferences_rollback: Option<Preferences>,
    /// Last clock value observed by the poll loop, used to debounce workspace
    /// persistence.
    pub clock: f64,
    pub revealed_anchor: Option<String>,
}

impl Default for SettingsUiState {
    fn default() -> Self {
        Self {
            history: Vec::new(),
            search_index: 0,
            jump: None,
            reset_group_pending: None,
            reset_all_open: false,
            reset_all_phase: ResetAllPhase::Idle,
            workspace_pending: None,
            workspace_inflight: None,
            workspace_max_input: TextEdit::new(
                adlo_protocol::DEFAULT_MAX_CONCURRENT_WORKSPACES.to_string(),
            ),
            font_drafts: std::array::from_fn(|_| TextEdit::new("")),
            shortcut_search: TextEdit::new(""),
            shortcut_capture: None,
            shortcut_capture_previous_search: String::new(),
            shortcut_warning: None,
            last_unimplemented_shortcut: None,
            about_dialog: None,
            last_opened_url: None,
            preferences_rollback: None,
            clock: 0.0,
            revealed_anchor: None,
        }
    }
}

impl SettingsUiState {
    pub fn sync_inputs_from_preferences(&mut self, prefs: &Preferences) {
        self.workspace_max_input = TextEdit::new(prefs.max_concurrent_workspaces.to_string());
        self.font_drafts = [
            TextEdit::new(prefs.fonts.ui_font.clone()),
            TextEdit::new(prefs.fonts.code_font.clone()),
            TextEdit::new(prefs.fonts.terminal_font.clone()),
        ];
    }
}

/// Inspect which input field of [`Preferences`] is behind a general row reset.
pub fn baseline_theme_or_language(previous: &Preferences, next: &Preferences) -> bool {
    previous.theme_mode != next.theme_mode || previous.language != next.language
}
