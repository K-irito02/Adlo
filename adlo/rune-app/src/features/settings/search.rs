//! Cross-group settings search index, result filtering and history helpers.

use adlo_protocol::{Language, Preferences};

use crate::i18n::t;

use super::model::{SEARCH_HISTORY_LIMIT, SettingsGroup};
use super::shortcuts::{DEFAULT_COMMANDS, display_shortcut, effective_binding};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchEntry {
    pub group: SettingsGroup,
    /// Row/block/command anchor, or `"group"` for the group entry itself.
    pub anchor: String,
    pub label: String,
    pub detail: Option<String>,
    pub keywords: Vec<String>,
    pub is_group: bool,
}

impl SearchEntry {
    pub fn result_key(&self) -> String {
        if self.is_group {
            format!("settings-search-result-{}", self.group.key())
        } else {
            format!(
                "settings-search-result-{}-{}",
                self.group.key(),
                self.anchor
            )
        }
    }

    pub fn anchor_element_key(&self) -> String {
        format!("settings-anchor-{}-{}", self.group.key(), self.anchor)
    }
}

fn row(
    group: SettingsGroup,
    anchor: &str,
    label_key: &'static str,
    detail_key: Option<&'static str>,
    extra_keywords: &[&str],
    lang: Language,
) -> SearchEntry {
    let mut keywords = vec![anchor.to_string()];
    if let Some(detail) = detail_key {
        keywords.push(detail.to_string());
    }
    keywords.extend(extra_keywords.iter().map(|value| (*value).to_string()));
    SearchEntry {
        group,
        anchor: anchor.to_string(),
        label: t(lang, label_key).to_string(),
        detail: detail_key.map(|key| t(lang, key).to_string()),
        keywords,
        is_group: false,
    }
}

pub fn build_index(lang: Language, prefs: &Preferences) -> Vec<SearchEntry> {
    let mut entries = Vec::new();
    for group in SettingsGroup::ALL {
        entries.push(SearchEntry {
            group,
            anchor: "group".to_string(),
            label: t(lang, group.label_key()).to_string(),
            detail: None,
            keywords: vec![group.key().to_string()],
            is_group: true,
        });
    }

    for entry in [
        row(
            SettingsGroup::General,
            "language",
            "settingsLanguage",
            Some("settingsLanguageDesc"),
            &["locale", "language"],
            lang,
        ),
        row(
            SettingsGroup::General,
            "theme",
            "settingsTheme",
            Some("settingsThemeDesc"),
            &["appearance", "dark", "light"],
            lang,
        ),
        row(
            SettingsGroup::General,
            "logLevel",
            "settingsLogLevel",
            Some("settingsLogLevelDesc"),
            &["logging"],
            lang,
        ),
        row(
            SettingsGroup::General,
            "terminalLogMode",
            "settingsTerminalLogMode",
            Some("settingsTerminalLogModeDesc"),
            &["logging"],
            lang,
        ),
        row(
            SettingsGroup::General,
            "debugLogMode",
            "settingsDebugLogMode",
            Some("settingsDebugLogModeDesc"),
            &["logging"],
            lang,
        ),
        row(
            SettingsGroup::General,
            "fontUi",
            "settingsFontUi",
            Some("settingsFontUiDesc"),
            &["font"],
            lang,
        ),
        row(
            SettingsGroup::General,
            "fontCode",
            "settingsFontCode",
            Some("settingsFontCodeDesc"),
            &["font"],
            lang,
        ),
        row(
            SettingsGroup::General,
            "fontTerminal",
            "settingsFontTerminal",
            Some("settingsFontTerminalDesc"),
            &["font"],
            lang,
        ),
        row(
            SettingsGroup::Workspace,
            "maxConcurrentWorkspaces",
            "maxConcurrentWorkspaces",
            Some("maxConcurrentWorkspacesDesc"),
            &["concurrent", "workspace"],
            lang,
        ),
        row(
            SettingsGroup::Workspace,
            "priorityList",
            "priorityList",
            Some("priorityListDesc"),
            &["workspace", "loading"],
            lang,
        ),
        row(
            SettingsGroup::Workspace,
            "deferredList",
            "deferredList",
            Some("deferredListDesc"),
            &["workspace", "loading"],
            lang,
        ),
        row(
            SettingsGroup::Workspace,
            "naturalList",
            "workspaceTagList",
            Some("workspaceTagListDesc"),
            &["workspace", "loading", "order"],
            lang,
        ),
        row(
            SettingsGroup::Terminal,
            "wsl",
            "terminalWslTitle",
            Some("terminalWslDetectDesc"),
            &["wsl", "shell"],
            lang,
        ),
        row(
            SettingsGroup::Storage,
            "toolPaths",
            "storageToolPathsTitle",
            Some("storageToolPathsHint"),
            &[
                "storage", "tool", "path", "node", "git", "cef", "dsh", "opencode",
            ],
            lang,
        ),
        row(
            SettingsGroup::Browser,
            "defaultBrowser",
            "browserDefaultBrowserTitle",
            Some("browserDefaultBrowserToggleDesc"),
            &["browser", "default", "http", "https", "html"],
            lang,
        ),
        row(
            SettingsGroup::Browser,
            "profile",
            "browserShareProfileTitle",
            Some("browserShareProfileDesc"),
            &["browser", "profile", "share"],
            lang,
        ),
        row(
            SettingsGroup::Browser,
            "performance",
            "browserSettingsSuspendTitle",
            Some("browserSettingsSuspendDesc"),
            &["browser", "suspend", "tab", "whitelist"],
            lang,
        ),
        row(
            SettingsGroup::Browser,
            "download",
            "browserDownloadSettingsTitle",
            Some("browserDownloadSettingsModeHint"),
            &["browser", "download", "save", "ask"],
            lang,
        ),
        row(
            SettingsGroup::OpenMethod,
            "linkOpenMethod",
            "settingsLinkOpenMethod",
            Some("settingsLinkOpenMethodDesc"),
            &["link", "open", "center", "panel"],
            lang,
        ),
        row(
            SettingsGroup::OpenMethod,
            "agentLinkIntercept",
            "settingsAgentIntercept",
            Some("settingsAgentInterceptDesc"),
            &["agent", "intercept", "link"],
            lang,
        ),
        row(
            SettingsGroup::Environment,
            "deps",
            "environmentTitle",
            Some("environmentDesc"),
            &["environment", "node", "git", "cef"],
            lang,
        ),
        row(
            SettingsGroup::About,
            "version",
            "aboutVersionShort",
            Some("aboutTagline"),
            &["version", "app"],
            lang,
        ),
        row(
            SettingsGroup::About,
            "license",
            "aboutLicense",
            Some("aboutLicenseSubtitle"),
            &["mit", "license"],
            lang,
        ),
        row(
            SettingsGroup::About,
            "credits",
            "aboutCredits",
            None,
            &["credits", "thanks"],
            lang,
        ),
        row(
            SettingsGroup::About,
            "notices",
            "aboutThirdPartyNotices",
            Some("aboutThirdPartyNoticesSubtitle"),
            &["third-party", "notices", "dependencies"],
            lang,
        ),
        row(
            SettingsGroup::About,
            "logs",
            "aboutOpenLogsDir",
            None,
            &["log", "logs", "folder"],
            lang,
        ),
        row(
            SettingsGroup::About,
            "links",
            "aboutRepository",
            Some("aboutIssues"),
            &["github", "gitee", "issue"],
            lang,
        ),
    ] {
        entries.push(entry);
    }

    for command in DEFAULT_COMMANDS {
        let title = t(lang, command.title_key).to_string();
        let binding = effective_binding(prefs, command.id);
        let formatted = display_shortcut(prefs, command.id).unwrap_or_default();
        let detail = if binding == "none" || formatted.is_empty() {
            Some(t(lang, "settingsShortcutsUnassigned").to_string())
        } else {
            Some(formatted.clone())
        };
        entries.push(SearchEntry {
            group: SettingsGroup::Shortcuts,
            anchor: command.id.to_string(),
            label: title,
            detail,
            keywords: vec![
                command.id.to_string(),
                binding.clone(),
                formatted,
                command.group.key().to_string(),
            ],
            is_group: false,
        });
    }
    entries
}

pub fn filter_index(entries: &[SearchEntry], query: &str) -> Vec<SearchEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return entries.to_vec();
    }
    entries
        .iter()
        .filter(|entry| {
            entry.label.to_lowercase().contains(&q)
                || entry
                    .detail
                    .as_deref()
                    .is_some_and(|detail| detail.to_lowercase().contains(&q))
                || entry
                    .keywords
                    .iter()
                    .any(|keyword| keyword.to_lowercase().contains(&q))
        })
        .cloned()
        .collect()
}

/// First detail text that matched the query when the title itself did not.
pub fn matched_detail(entry: &SearchEntry, query: &str) -> Option<String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() || entry.label.to_lowercase().contains(&q) {
        return None;
    }
    if let Some(detail) = &entry.detail
        && detail.to_lowercase().contains(&q)
    {
        return Some(detail.clone());
    }
    entry
        .keywords
        .iter()
        .find(|keyword| keyword.to_lowercase().contains(&q))
        .cloned()
}

/// Record a non-empty search query at the front of the history and dedupe it.
pub fn record_history(history: &mut Vec<String>, query: &str) {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return;
    }
    history.retain(|item| item != trimmed);
    history.insert(0, trimmed.to_string());
    history.truncate(SEARCH_HISTORY_LIMIT);
}

pub fn remove_history(history: &mut Vec<String>, query: &str) {
    history.retain(|item| item != query);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_searches_rows_blocks_commands_and_groups() {
        let prefs = Preferences::default();
        let index = build_index(Language::ZhCn, &prefs);
        assert!(index.iter().any(|entry| entry.is_group));
        assert_eq!(
            index
                .iter()
                .filter(|entry| entry.group == SettingsGroup::Shortcuts && !entry.is_group)
                .count(),
            DEFAULT_COMMANDS.len()
        );
        let network = filter_index(&index, "网络");
        assert!(
            network
                .iter()
                .any(|entry| entry.result_key() == "settings-search-result-network")
        );
        let log = filter_index(&index, "日志");
        assert!(log.iter().any(|entry| entry.anchor == "logLevel"));
        let command = filter_index(&index, "mod+n");
        assert!(command.iter().any(
            |entry| entry.group == SettingsGroup::Shortcuts && entry.anchor == "workspace.new"
        ));
        assert!(filter_index(&index, "zzzz-not-found").is_empty());
    }

    #[test]
    fn history_dedupes_keeps_recent_and_bounds_length() {
        let mut history = Vec::new();
        for index in 0..12 {
            record_history(&mut history, &format!("q{index}"));
        }
        assert_eq!(history.len(), SEARCH_HISTORY_LIMIT);
        assert_eq!(history[0], "q11");
        record_history(&mut history, "q5");
        assert_eq!(history[0], "q5");
        assert_eq!(history.iter().filter(|item| *item == "q5").count(), 1);
        record_history(&mut history, "   ");
        assert_eq!(history[0], "q5");
        remove_history(&mut history, "q5");
        assert!(!history.contains(&"q5".to_string()));
    }
}
