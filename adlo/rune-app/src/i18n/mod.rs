//! Small keyed message catalog for `zh-CN` and `en-US`.

use adlo_protocol::Language;

mod catalog;

use catalog::CATALOGS;

/// Translate a static key. Unknown keys return the key, which makes missing
/// catalog entries visible in tree/screenshot assertions.
pub fn t(lang: Language, key: &'static str) -> &'static str {
    for catalog in CATALOGS {
        for (entry_key, zh, en) in *catalog {
            if *entry_key == key {
                return match lang {
                    Language::ZhCn => zh,
                    Language::EnUs => en,
                };
            }
        }
    }
    key
}

/// Translate a key containing `{name}`-style placeholders.
pub fn format_t(lang: Language, key: &'static str, args: &[(&str, &str)]) -> String {
    let mut text = t(lang, key).to_string();
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// Detect the UI language from `ADLO_LANG`, `LC_ALL` / `LANG`, then default
/// to Simplified Chinese. Both supported locales are explicit.
pub fn detect_system_language() -> Language {
    for key in ["ADLO_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            let lower = value.trim().to_ascii_lowercase();
            if lower.starts_with("zh") {
                return Language::ZhCn;
            }
            if lower.starts_with("en") {
                return Language::EnUs;
            }
        }
    }
    Language::ZhCn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_have_distinct_translations_for_key_navigation() {
        assert_eq!(t(Language::ZhCn, "settings.group.environment"), "环境");
        assert_eq!(
            t(Language::EnUs, "settings.group.environment"),
            "Environment"
        );
        assert_eq!(t(Language::EnUs, "wizard.title"), "Set up your environment");
        assert_eq!(t(Language::ZhCn, "wizard.title"), "准备运行环境");
        assert_eq!(t(Language::EnUs, "env.status.missing"), "Not installed");
        assert_eq!(t(Language::EnUs, "missing.key"), "missing.key");
    }
}
