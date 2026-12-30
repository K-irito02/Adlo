//! Preferences rules: defaults, reset and partial updates.

use adlo_protocol::{ENV_DEP_KEYS, Language, Preferences, PreferencesPatch};
use thiserror::Error;

/// Validation error for a preference patch.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum SettingsError {
    #[error("preference patch must change at least one field")]
    EmptyPatch,
    #[error("environment source map may not contain unknown dependencies: {0}")]
    UnknownDependency(String),
}

/// Fresh-install defaults: System theme, detected language (zh-CN default) and
/// every environment source set to `auto`.
pub fn default_preferences() -> Preferences {
    Preferences::default()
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
    if patch.theme_mode.is_none() && patch.language.is_none() && patch.reset.is_none() {
        return Err(SettingsError::EmptyPatch);
    }
    let mut next = current.clone();
    if let Some(theme) = patch.theme_mode {
        next.theme_mode = theme;
    }
    if let Some(language) = patch.language {
        next.language = language;
    }
    for key in next.env_sources.keys() {
        if !ENV_DEP_KEYS.contains(&key.as_str()) {
            return Err(SettingsError::UnknownDependency(key.clone()));
        }
    }
    Ok(next)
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
mod tests {
    use super::*;
    use adlo_protocol::{SourceMode, ThemeMode};

    #[test]
    fn defaults_match_the_product_baseline() {
        let prefs = default_preferences();
        assert_eq!(prefs.theme_mode, ThemeMode::System);
        assert_eq!(prefs.language, Language::ZhCn);
        assert_eq!(prefs.env_sources.len(), 6);
        for key in ENV_DEP_KEYS {
            assert_eq!(prefs.env_sources[key], SourceMode::Auto);
        }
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
        assert_eq!(next.language, Language::ZhCn);
        assert_eq!(next.env_sources, current.env_sources);
    }

    #[test]
    fn reset_restores_every_default() {
        let mut current = default_preferences();
        current.theme_mode = ThemeMode::Light;
        current.language = Language::EnUs;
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
