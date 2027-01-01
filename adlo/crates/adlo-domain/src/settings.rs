//! Preferences rules: defaults, reset patches and validated partial updates.

use std::collections::BTreeMap;

use adlo_protocol::{
    ENV_DEP_KEYS, FontPreferences, Language, LinkOpenMethod, LogLevel, LogMode,
    MAX_CONCURRENT_WORKSPACES, MIN_CONCURRENT_WORKSPACES, Preferences, PreferencesPatch,
};
use thiserror::Error;

/// Validation error for a preference patch.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum SettingsError {
    #[error("preference patch must change at least one field")]
    EmptyPatch,
    #[error("environment source map may not contain unknown dependencies: {0}")]
    UnknownDependency(String),
    #[error("maxConcurrentWorkspaces must be between 1 and 20")]
    InvalidMaxConcurrent,
    #[error("invalid keybind: {0}")]
    InvalidKeybind(String),
    #[error("invalid font preference: {0}")]
    InvalidFont(String),
    #[error("invalid workspace list: {0}")]
    InvalidWorkspaceList(String),
    #[error("browserInactiveTabSuspendMs is out of range")]
    InvalidSuspendMs,
    #[error("invalid update version: {0}")]
    InvalidUpdateVersion(String),
}

/// Fresh-install defaults: System theme, system-following language and every
/// environment source set to `auto`.
pub fn default_preferences() -> Preferences {
    Preferences::default()
}

fn validate_workspace_ids(field: &str, ids: &[String]) -> Result<(), SettingsError> {
    let mut seen = std::collections::BTreeSet::new();
    for raw in ids {
        let id = raw.trim();
        if id.is_empty() {
            return Err(SettingsError::InvalidWorkspaceList(format!(
                "{field} contains an empty workspace id"
            )));
        }
        if id.len() > 200 || id.chars().any(char::is_control) {
            return Err(SettingsError::InvalidWorkspaceList(format!(
                "{field} contains an invalid workspace id"
            )));
        }
        if !seen.insert(id.to_string()) {
            return Err(SettingsError::InvalidWorkspaceList(format!(
                "{field} contains duplicate workspace id: {id}"
            )));
        }
    }
    Ok(())
}

fn normalize_workspace_ids(ids: &[String]) -> Vec<String> {
    ids.iter().map(|id| id.trim().to_string()).collect()
}

fn validate_keybinds(keybinds: &BTreeMap<String, String>) -> Result<(), SettingsError> {
    for (command, binding) in keybinds {
        let command = command.trim();
        let binding = binding.trim();
        if command.is_empty() || command.len() > 80 || command.chars().any(char::is_control) {
            return Err(SettingsError::InvalidKeybind(format!(
                "invalid command id: {command}"
            )));
        }
        if binding.is_empty() || binding.len() > 80 || binding.chars().any(char::is_control) {
            return Err(SettingsError::InvalidKeybind(format!(
                "invalid binding for {command}"
            )));
        }
    }
    Ok(())
}

fn validate_font(label: &str, value: &str) -> Result<(), SettingsError> {
    let trimmed = value.trim();
    if trimmed.len() > 120 || trimmed.chars().any(char::is_control) {
        return Err(SettingsError::InvalidFont(format!("{label} is invalid")));
    }
    Ok(())
}

fn validate_fonts(fonts: &FontPreferences) -> Result<(), SettingsError> {
    validate_font("uiFont", &fonts.ui_font)?;
    validate_font("codeFont", &fonts.code_font)?;
    validate_font("terminalFont", &fonts.terminal_font)
}

/// Apply a partial update (or a reset) to preferences, returning the complete
/// updated value. Pure: persistence belongs to the adapter.
pub fn apply_patch(
    current: &Preferences,
    patch: &PreferencesPatch,
) -> Result<Preferences, SettingsError> {
    if patch.reset == Some(true) {
        return Ok(default_preferences());
    }
    if patch.is_empty() {
        return Err(SettingsError::EmptyPatch);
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
                return Err(SettingsError::UnknownDependency(key.clone()));
            }
        }
        next.env_sources = env_sources.clone();
    }
    for key in next.env_sources.keys() {
        if !ENV_DEP_KEYS.contains(&key.as_str()) {
            return Err(SettingsError::UnknownDependency(key.clone()));
        }
    }
    for key in ENV_DEP_KEYS {
        next.env_sources
            .entry(key.to_string())
            .or_insert(adlo_protocol::SourceMode::Auto);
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
        validate_keybinds(keybinds)?;
        next.keybinds = keybinds
            .iter()
            .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
            .collect();
    }
    if let Some(fonts) = &patch.fonts {
        validate_fonts(fonts)?;
        next.fonts = FontPreferences {
            ui_font: fonts.ui_font.trim().to_string(),
            code_font: fonts.code_font.trim().to_string(),
            terminal_font: fonts.terminal_font.trim().to_string(),
        };
    }
    if let Some(max) = patch.max_concurrent_workspaces {
        if !(MIN_CONCURRENT_WORKSPACES..=MAX_CONCURRENT_WORKSPACES).contains(&max) {
            return Err(SettingsError::InvalidMaxConcurrent);
        }
        next.max_concurrent_workspaces = max;
    }
    if let Some(priority) = &patch.workspace_priority_ids {
        validate_workspace_ids("workspacePriorityIds", priority)?;
        next.workspace_priority_ids = normalize_workspace_ids(priority);
    }
    if let Some(deferred) = &patch.workspace_deferred_ids {
        validate_workspace_ids("workspaceDeferredIds", deferred)?;
        next.workspace_deferred_ids = normalize_workspace_ids(deferred);
    }
    if let Some(order) = &patch.workspace_natural_order {
        validate_workspace_ids("workspaceNaturalOrder", order)?;
        next.workspace_natural_order = normalize_workspace_ids(order);
    }
    for id in &next.workspace_priority_ids {
        if next.workspace_deferred_ids.contains(id) {
            return Err(SettingsError::InvalidWorkspaceList(format!(
                "workspace {id} cannot be in both priority and deferred lists"
            )));
        }
    }
    if let Some(method) = patch.link_open_method {
        next.link_open_method = method;
    }
    if let Some(intercept) = patch.agent_link_intercept {
        next.agent_link_intercept = intercept;
    }
    if let Some(suspend) = patch.browser_inactive_tab_suspend_ms {
        if suspend > 86_400_000 {
            return Err(SettingsError::InvalidSuspendMs);
        }
        next.browser_inactive_tab_suspend_ms = suspend;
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
            return Err(SettingsError::InvalidUpdateVersion(version.clone()));
        }
        next.skipped_update_version = Some(trimmed.to_string());
    }
    if let Some(checked_at) = patch.update_last_checked_at {
        next.update_last_checked_at = Some(checked_at);
    }
    Ok(next)
}

/// General group reset patch. Deliberately excludes language/theme: both are
/// the user's personal baseline (product decision 2026-09-27).
pub fn general_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        log_level: Some(LogLevel::Info),
        terminal_log_mode: Some(LogMode::Overwrite),
        debug_log_mode: Some(LogMode::Overwrite),
        fonts: Some(FontPreferences::default()),
        ..PreferencesPatch::default()
    }
}

/// Workspace reset patch. Deliberately excludes `workspaceNaturalOrder`: the
/// load order is maintained by list edits and auto-sync (item 12b).
pub fn workspace_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        max_concurrent_workspaces: Some(adlo_protocol::DEFAULT_MAX_CONCURRENT_WORKSPACES),
        workspace_priority_ids: Some(Vec::new()),
        workspace_deferred_ids: Some(Vec::new()),
        ..PreferencesPatch::default()
    }
}

/// Shortcuts reset patch: clearing overrides restores catalog defaults.
pub fn shortcuts_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        keybinds: Some(BTreeMap::new()),
        ..PreferencesPatch::default()
    }
}

/// Open-method reset patch (link opening + agent link interception).
pub fn open_method_reset_patch() -> PreferencesPatch {
    PreferencesPatch {
        link_open_method: Some(LinkOpenMethod::Middle),
        agent_link_intercept: Some(false),
        ..PreferencesPatch::default()
    }
}

/// Reset-all preference patch (`preferences` scope in the legacy ordered plan):
/// general + workspace + shortcuts + open method, including natural order.
/// Language/theme remain the user's personal baseline, and environment sources
/// are not part of the reset-all sequence.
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

/// Detect `zh-CN` / `en-US` from an explicit override, locale environment
/// variables, and optionally a platform locale, in that order.
pub fn detect_language(
    override_lang: Option<&str>,
    lc_all: Option<&str>,
    lang: Option<&str>,
    system_locale: Option<&str>,
) -> Language {
    for value in [override_lang, lc_all, lang, system_locale]
        .into_iter()
        .flatten()
    {
        let lower = value.trim().to_ascii_lowercase();
        if lower.starts_with("zh") {
            return Language::ZhCn;
        }
        if lower.starts_with("en") {
            return Language::EnUs;
        }
    }
    Language::ZhCn
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use adlo_protocol::{LanguagePreference, SourceMode, ThemeMode};

    #[test]
    fn defaults_match_the_product_baseline() {
        let prefs = default_preferences();
        assert_eq!(prefs.theme_mode, ThemeMode::System);
        assert_eq!(prefs.language, LanguagePreference::System);
        assert_eq!(prefs.env_sources.len(), 6);
        for key in ENV_DEP_KEYS {
            assert_eq!(prefs.env_sources[key], SourceMode::Auto);
        }
        assert_eq!(prefs.log_level, LogLevel::Info);
        assert_eq!(prefs.max_concurrent_workspaces, 6);
    }

    #[test]
    fn partial_patch_only_changes_given_fields() {
        let current = Preferences::default();
        let next = apply_patch(
            &current,
            &PreferencesPatch {
                theme_mode: Some(ThemeMode::Dark),
                ..PreferencesPatch::default()
            },
        )
        .unwrap();
        assert_eq!(next.theme_mode, ThemeMode::Dark);
        assert_eq!(next.language, current.language);
        assert_eq!(next.env_sources, current.env_sources);
    }

    #[test]
    fn reset_restores_every_factory_default() {
        let mut current = default_preferences();
        current.theme_mode = ThemeMode::Light;
        current.language = LanguagePreference::EnUs;
        current.log_level = LogLevel::Trace;
        current.max_concurrent_workspaces = 12;
        current
            .env_sources
            .insert("node".into(), SourceMode::Custom);
        let next = apply_patch(
            &current,
            &PreferencesPatch {
                theme_mode: Some(ThemeMode::Dark),
                reset: Some(true),
                ..PreferencesPatch::default()
            },
        )
        .unwrap();
        assert_eq!(next, Preferences::default());
    }

    #[test]
    fn empty_patch_is_rejected() {
        let err = apply_patch(&Preferences::default(), &PreferencesPatch::default()).unwrap_err();
        assert_eq!(err, SettingsError::EmptyPatch);
    }

    #[test]
    fn patch_updates_new_settings_fields() {
        let current = Preferences::default();
        let mut fonts = FontPreferences::default();
        fonts.code_font = "JetBrains Mono".into();
        let mut keybinds = BTreeMap::new();
        keybinds.insert("settings.open".into(), "mod+shift+comma".into());
        let next = apply_patch(
            &current,
            &PreferencesPatch {
                log_level: Some(LogLevel::Debug),
                terminal_log_mode: Some(LogMode::Append),
                debug_log_mode: Some(LogMode::Multi),
                fonts: Some(fonts.clone()),
                keybinds: Some(keybinds.clone()),
                max_concurrent_workspaces: Some(8),
                workspace_priority_ids: Some(vec!["a".into()]),
                workspace_deferred_ids: Some(vec!["b".into()]),
                workspace_natural_order: Some(vec!["c".into(), "a".into()]),
                link_open_method: Some(LinkOpenMethod::Panel),
                agent_link_intercept: Some(true),
                skipped_update_version: Some("v0.3.0".into()),
                update_last_checked_at: Some(1_700_000_000_000),
                ..PreferencesPatch::default()
            },
        )
        .unwrap();
        assert_eq!(next.log_level, LogLevel::Debug);
        assert_eq!(next.terminal_log_mode, LogMode::Append);
        assert_eq!(next.debug_log_mode, LogMode::Multi);
        assert_eq!(next.fonts, fonts);
        assert_eq!(next.keybinds, keybinds);
        assert_eq!(next.max_concurrent_workspaces, 8);
        assert_eq!(next.workspace_priority_ids, vec!["a"]);
        assert_eq!(next.workspace_deferred_ids, vec!["b"]);
        assert_eq!(next.workspace_natural_order, vec!["c", "a"]);
        assert_eq!(next.link_open_method, LinkOpenMethod::Panel);
        assert!(next.agent_link_intercept);
        assert_eq!(next.skipped_update_version.as_deref(), Some("0.3.0"));
        assert_eq!(next.update_last_checked_at, Some(1_700_000_000_000));
        // Theme and language are untouched by these fields.
        assert_eq!(next.theme_mode, ThemeMode::System);
        assert_eq!(next.language, LanguagePreference::System);
    }

    #[test]
    fn validation_bounds_and_invariants_are_enforced() {
        let current = Preferences::default();
        for bad in [0, 21, 99] {
            let err = apply_patch(
                &current,
                &PreferencesPatch {
                    max_concurrent_workspaces: Some(bad),
                    ..PreferencesPatch::default()
                },
            )
            .unwrap_err();
            assert_eq!(err, SettingsError::InvalidMaxConcurrent);
        }
        let overlap = apply_patch(
            &current,
            &PreferencesPatch {
                workspace_priority_ids: Some(vec!["a".into()]),
                workspace_deferred_ids: Some(vec!["a".into()]),
                ..PreferencesPatch::default()
            },
        )
        .unwrap_err();
        assert!(matches!(overlap, SettingsError::InvalidWorkspaceList(_)));
        let duplicate = apply_patch(
            &current,
            &PreferencesPatch {
                workspace_priority_ids: Some(vec!["a".into(), "a".into()]),
                ..PreferencesPatch::default()
            },
        )
        .unwrap_err();
        assert!(matches!(duplicate, SettingsError::InvalidWorkspaceList(_)));
        let empty_keybind = apply_patch(
            &current,
            &PreferencesPatch {
                keybinds: Some(BTreeMap::from([("settings.open".into(), " ".into())])),
                ..PreferencesPatch::default()
            },
        )
        .unwrap_err();
        assert!(matches!(empty_keybind, SettingsError::InvalidKeybind(_)));
        let bad_font = apply_patch(
            &current,
            &PreferencesPatch {
                fonts: Some(FontPreferences {
                    ui_font: "bad\nfont".into(),
                    ..FontPreferences::default()
                }),
                ..PreferencesPatch::default()
            },
        )
        .unwrap_err();
        assert!(matches!(bad_font, SettingsError::InvalidFont(_)));
        let unknown = apply_patch(
            &current,
            &PreferencesPatch {
                env_sources: Some(BTreeMap::from([("nope".into(), SourceMode::Auto)])),
                ..PreferencesPatch::default()
            },
        )
        .unwrap_err();
        assert_eq!(unknown, SettingsError::UnknownDependency("nope".into()));
        for bad in ["", "  ", "1.0 bad", "1.0\n2.0"] {
            let err = apply_patch(
                &current,
                &PreferencesPatch {
                    skipped_update_version: Some(bad.into()),
                    ..PreferencesPatch::default()
                },
            )
            .unwrap_err();
            assert!(matches!(err, SettingsError::InvalidUpdateVersion(_)));
        }
    }

    #[test]
    fn general_reset_preserves_language_and_theme_baseline() {
        let mut current = Preferences::default();
        current.theme_mode = ThemeMode::Dark;
        current.language = LanguagePreference::EnUs;
        current.log_level = LogLevel::Trace;
        current.terminal_log_mode = LogMode::Multi;
        current.debug_log_mode = LogMode::Append;
        current.fonts.ui_font = "Inter".into();
        let next = apply_patch(&current, &general_reset_patch()).unwrap();
        assert_eq!(next.theme_mode, ThemeMode::Dark);
        assert_eq!(next.language, LanguagePreference::EnUs);
        assert_eq!(next.log_level, LogLevel::Info);
        assert_eq!(next.terminal_log_mode, LogMode::Overwrite);
        assert_eq!(next.debug_log_mode, LogMode::Overwrite);
        assert_eq!(next.fonts, FontPreferences::default());
    }

    #[test]
    fn workspace_reset_preserves_natural_order() {
        let mut current = Preferences::default();
        current.max_concurrent_workspaces = 12;
        current.workspace_priority_ids = vec!["a".into()];
        current.workspace_deferred_ids = vec!["b".into()];
        current.workspace_natural_order = vec!["c".into(), "d".into()];
        let next = apply_patch(&current, &workspace_reset_patch()).unwrap();
        assert_eq!(next.max_concurrent_workspaces, 6);
        assert!(next.workspace_priority_ids.is_empty());
        assert!(next.workspace_deferred_ids.is_empty());
        assert_eq!(next.workspace_natural_order, vec!["c", "d"]);
    }

    #[test]
    fn reset_all_patch_resets_workspace_shortcuts_and_general_but_keeps_personal_baseline() {
        let mut current = Preferences::default();
        current.theme_mode = ThemeMode::Light;
        current.language = LanguagePreference::EnUs;
        current.log_level = LogLevel::Trace;
        current
            .keybinds
            .insert("settings.open".into(), "mod+k".into());
        current.max_concurrent_workspaces = 15;
        current.workspace_priority_ids = vec!["a".into()];
        current.workspace_deferred_ids = vec!["b".into()];
        current.workspace_natural_order = vec!["c".into()];
        current.link_open_method = LinkOpenMethod::Panel;
        current.agent_link_intercept = true;
        current
            .env_sources
            .insert("node".into(), SourceMode::System);
        let next = apply_patch(&current, &reset_all_patch()).unwrap();
        assert_eq!(next.theme_mode, ThemeMode::Light);
        assert_eq!(next.language, LanguagePreference::EnUs);
        assert_eq!(next.env_sources["node"], SourceMode::System);
        assert_eq!(next.log_level, LogLevel::Info);
        assert!(next.keybinds.is_empty());
        assert_eq!(next.max_concurrent_workspaces, 6);
        assert!(next.workspace_priority_ids.is_empty());
        assert!(next.workspace_deferred_ids.is_empty());
        assert!(next.workspace_natural_order.is_empty());
        assert_eq!(next.link_open_method, LinkOpenMethod::Middle);
        assert!(!next.agent_link_intercept);
    }

    #[test]
    fn language_detection_uses_priority_and_understands_posix_locales() {
        assert_eq!(
            detect_language(Some("en-US"), Some("zh_CN.UTF-8"), None, None),
            Language::EnUs
        );
        assert_eq!(
            detect_language(None, Some("zh_CN.UTF-8"), Some("en_US.UTF-8"), None),
            Language::ZhCn
        );
        assert_eq!(
            detect_language(None, None, Some("en_US.UTF-8"), Some("zh-CN")),
            Language::EnUs
        );
        assert_eq!(
            detect_language(None, None, None, Some("zh-CN")),
            Language::ZhCn
        );
        assert_eq!(detect_language(None, None, None, None), Language::ZhCn);
    }
}
