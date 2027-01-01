//! Storage settings page: read-only real data-layout status and tool paths.

use adlo_protocol::{Language, StorageCategoryStatus, StorageStatus};
use rune::{El, col, row};

use crate::app::state::{AppState, SettingsGroup};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::{format_t, t};
use crate::kit::widgets::{Tone, badge, button_sm, card, hint, section_title, txt};

use super::model;

#[derive(Default)]
pub struct StorageUiState {
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub status: Option<StorageStatus>,
    pub generation: u64,
    /// Last path copied from this page; test-observable.
    pub last_copied: Option<String>,
}

impl StorageUiState {
    pub fn begin_refresh(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.loading = true;
        self.error = None;
        self.generation
    }
}

/// Human-readable storage size (1024-based, one decimal above bytes).
pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let units = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < units.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", units[unit])
}

pub fn category_label_key(key: &str) -> Option<&'static str> {
    match key {
        "config" => Some("storageCategoryConfig"),
        "preferences" => Some("storageCategoryPreferences"),
        "env_config" => Some("storageCategoryEnvConfig"),
        "wizard" => Some("storageCategoryWizard"),
        "ui_state" => Some("storageCategoryUiState"),
        "workspaces" => Some("storageCategoryWorkspaces"),
        "clipboard" => Some("storageCategoryClipboard"),
        "logs" => Some("storageCategoryLogs"),
        "plugins" => Some("storageCategoryPlugins"),
        "browser" => Some("storageCategoryBrowser"),
        "harnesses" => Some("storageCategoryHarnesses"),
        "env_hosted" => Some("storageCategoryEnvHosted"),
        "database" => Some("storageCategoryDatabase"),
        "downloads_db" => Some("storageCategoryDownloadsDb"),
        "site_meta_db" => Some("storageCategorySiteMetaDb"),
        "tree_cache" => Some("storageCategoryTreeCache"),
        "snapshot" => Some("storageCategorySnapshot"),
        "credentials_fallback" => Some("storageCategoryCredentialsFallback"),
        "downloads_default" => Some("storageCategoryDownloadsDefault"),
        _ => None,
    }
}

pub fn category_desc_key(key: &str) -> Option<&'static str> {
    match key {
        "config" => Some("storageCategoryConfigDesc"),
        "preferences" => Some("storageCategoryPreferencesDesc"),
        "env_config" => Some("storageCategoryEnvConfigDesc"),
        "wizard" => Some("storageCategoryWizardDesc"),
        "ui_state" => Some("storageCategoryUiStateDesc"),
        "workspaces" => Some("storageCategoryWorkspacesDesc"),
        "clipboard" => Some("storageCategoryClipboardDesc"),
        "logs" => Some("storageCategoryLogsDesc"),
        "plugins" => Some("storageCategoryPluginsDesc"),
        "browser" => Some("storageCategoryBrowserDesc"),
        "harnesses" => Some("storageCategoryHarnessesDesc"),
        "env_hosted" => Some("storageCategoryEnvHostedDesc"),
        _ => None,
    }
}

fn category_name(language: Language, key: &str) -> String {
    category_label_key(key)
        .map(|label_key| t(language, label_key).to_string())
        .unwrap_or_else(|| key.to_string())
}

fn copy_path_button(tokens: AdloTokens, state: &AppState, key: String, path: String) -> El {
    let language = state.language;
    let enabled = !path.trim().is_empty();
    let label = t(language, "storageCopyPath").to_string();
    let button = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(enabled)
        .disabled(!enabled)
        .h(22.0)
        .px(6.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .layer_opacity(if enabled { 1.0 } else { 0.5 })
        .child(txt(
            label,
            if enabled {
                tokens.text_secondary
            } else {
                tokens.text_muted
            },
            10.0,
            500.0,
        ));
    if enabled {
        button.on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
            let path = path.clone();
            tx.copy(path.clone());
            s.storage.last_copied = Some(path);
            let text = t(s.language, "storagePathCopied").to_string();
            s.push_toast(crate::app::state::ToastKind::Info, text);
        })
    } else {
        button
    }
}

fn path_row(
    tokens: AdloTokens,
    state: &AppState,
    key: &str,
    label_key: &'static str,
    path: &str,
) -> El {
    let language = state.language;
    row()
        .key(format!("settings-storage-{key}"))
        .w_full()
        .gap(6.0)
        .items_center()
        .child(txt(t(language, label_key), tokens.text_secondary, 11.0, 500.0).w(96.0))
        .child(
            txt(path.to_string(), tokens.text, 11.0, 400.0)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(copy_path_button(
            tokens,
            state,
            format!("settings-storage-copy-{key}"),
            path.to_string(),
        ))
}

fn category_card(tokens: AdloTokens, language: Language, category: &StorageCategoryStatus) -> El {
    let name = category_name(language, &category.key);
    let mut body = col()
        .key(format!("settings-storage-category-{}", category.key))
        .w_full()
        .gap(2.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    txt(name, tokens.text, 12.0, 600.0)
                        .key(format!("settings-storage-name-{}", category.key))
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    badge(
                        tokens,
                        format!("settings-storage-usage-badge-{}", category.key),
                        if category.exists {
                            format_t(
                                language,
                                "storageUsed",
                                &[
                                    ("size", &format_bytes(category.bytes)),
                                    ("files", &category.file_count.to_string()),
                                ],
                            )
                        } else {
                            t(language, "storageNotCreated").to_string()
                        },
                        if category.exists {
                            Tone::Neutral
                        } else {
                            Tone::Warning
                        },
                    )
                    .key(format!("settings-storage-usage-{}", category.key)),
                ),
        )
        .child(
            txt(category.path.clone(), tokens.text_muted, 10.0, 400.0)
                .key(format!("settings-storage-path-{}", category.key))
                .min_w(0.0)
                .truncate(),
        );
    if let Some(desc_key) = category_desc_key(&category.key) {
        body = body.child(
            hint(tokens, t(language, desc_key))
                .key(format!("settings-storage-desc-{}", category.key)),
        );
    }
    if !category.foreign_files.is_empty() {
        body = body.child(
            txt(
                format_t(
                    language,
                    "storageForeignFiles",
                    &[("count", &category.foreign_files.len().to_string())],
                ),
                tokens.warning,
                11.0,
                500.0,
            )
            .key(format!("settings-storage-foreign-{}", category.key))
            .wrap(),
        );
    }
    if category.immutable {
        body = body.child(
            txt(
                t(language, "storageImmutableNote"),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key(format!("settings-storage-immutable-{}", category.key)),
        );
    }
    body
}

fn tool_row(tokens: AdloTokens, language: Language, tool: &adlo_protocol::StorageToolPath) -> El {
    let go_to = match tool.key.as_str() {
        "dsh" => Some(SettingsGroup::Dsh),
        "opencode" => Some(SettingsGroup::Opencode),
        _ => Some(SettingsGroup::Environment),
    };
    let value = if tool.detected {
        match (&tool.path, &tool.version) {
            (Some(path), Some(version)) => format!("{path} · v{version}"),
            (Some(path), None) => path.clone(),
            (None, Some(version)) => format!("v{version}"),
            (None, None) => t(language, "storageToolPathsNoVersion").to_string(),
        }
    } else {
        t(language, "storageToolPathsUnknown").to_string()
    };
    let mut row_el = row()
        .key(format!("settings-storage-tool-{}", tool.key))
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            txt(
                t(
                    language,
                    match tool.key.as_str() {
                        "node" => "env.key.node",
                        "git" => "env.key.git",
                        "bash" => "env.key.bash",
                        "cef" => "env.key.cef",
                        "dsh" => "env.key.dsh",
                        "opencode" => "env.key.opencode",
                        _ => "storageToolPathsTitle",
                    },
                ),
                tokens.text,
                12.0,
                500.0,
            )
            .w(72.0),
        )
        .child(
            txt(value, tokens.text_secondary, 11.0, 400.0)
                .key(format!("settings-storage-tool-value-{}", tool.key))
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if let Some(group) = go_to {
        row_el = row_el.child(button_sm::<AppState>(
            tokens,
            &format!("settings-storage-tool-goto-{}", tool.key),
            t(language, "storageToolPathsGoTo"),
            false,
            true,
            move |s| dispatch(s, Action::OpenSettingsGroup(group)),
        ));
    }
    row_el
}

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let storage = &state.storage;
    let at_default = model::storage_at_default(&state.preferences);
    let mut page = col()
        .key("settings-storage")
        .role("region")
        .label(t(language, "settings.group.storage").to_string())
        .w_full()
        .gap(10.0)
        .padding(12.0);

    page = page.child(
        col()
            .key("settings-anchor-storage-title")
            .w_full()
            .gap(4.0)
            .child(
                row().w_full().gap(6.0).items_center().child(
                    txt(
                        t(language, "storageCorePathsTitle"),
                        tokens.text,
                        13.0,
                        600.0,
                    )
                    .key("settings-storage-title")
                    .grow(1.0)
                    .min_w(0.0),
                ),
            )
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .child(
                        button_sm::<AppState>(
                            tokens,
                            "settings-storage-refresh",
                            t(language, "storageRefresh"),
                            false,
                            !storage.loading,
                            |s| dispatch(s, Action::StorageRefresh),
                        )
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(
                        button_sm::<AppState>(
                            tokens,
                            "settings-storage-reset-group",
                            t(language, "storageResetGroup"),
                            false,
                            !at_default,
                            |s| {
                                dispatch(
                                    s,
                                    Action::SettingsResetGroupRequested(SettingsGroup::Storage),
                                )
                            },
                        )
                        .grow(1.0)
                        .min_w(0.0),
                    ),
            )
            .child(
                hint(tokens, t(language, "storageReadOnlyNotice")).key("settings-storage-readonly"),
            ),
    );

    if storage.loading && storage.status.is_none() {
        page = page.child(
            col()
                .key("settings-storage-loading")
                .role("status")
                .label(t(language, "storageLoading").to_string())
                .w_full()
                .child(hint(tokens, t(language, "storageLoading"))),
        );
    }
    if let Some(error) = &storage.error {
        page = page.child(
            card(tokens, "settings-storage-error")
                .child(txt(
                    format_t(language, "storageLoadFailed", &[("error", error)]),
                    tokens.danger,
                    12.0,
                    500.0,
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "settings-storage-retry",
                    t(language, "common.retry"),
                    false,
                    true,
                    |s| dispatch(s, Action::StorageRefresh),
                )),
        );
    }

    if let Some(status) = &storage.status {
        let mut paths_card = card(tokens, "settings-storage-paths-card")
            .child(section_title(tokens, t(language, "storageCorePathsTitle")))
            .child(
                txt(
                    format!(
                        "{}: {}",
                        t(language, "storageModeLabel"),
                        match status.mode {
                            adlo_protocol::StorageMode::Unified => {
                                t(language, "storageModeUnified")
                            }
                            adlo_protocol::StorageMode::PerCategory => {
                                t(language, "storageModePerCategory")
                            }
                        }
                    ),
                    tokens.text_secondary,
                    11.0,
                    500.0,
                )
                .key("settings-storage-mode"),
            )
            .child(path_row(
                tokens,
                state,
                "root",
                "storageRootLabel",
                &status.root,
            ))
            .child(path_row(
                tokens,
                state,
                "default-root",
                "storageDefaultRootLabel",
                &status.default_root,
            ))
            .child(path_row(
                tokens,
                state,
                "data",
                "storageDataDirLabel",
                &status.data_dir,
            ))
            .child(path_row(
                tokens,
                state,
                "logs",
                "storageLogDirLabel",
                &status.log_dir,
            ));
        paths_card = paths_card.child(
            hint(tokens, t(language, "storageReadOnlyNotice")).key("settings-storage-paths-note"),
        );
        page = page.child(paths_card);

        // Category list.
        let mut categories = card(tokens, "settings-storage-categories")
            .child(section_title(tokens, t(language, "storageClassifyTitle")));
        if status.categories.is_empty() {
            categories = categories.child(
                hint(tokens, t(language, "storageNoCategories"))
                    .key("settings-storage-categories-empty"),
            );
        }
        for category in &status.categories {
            categories = categories.child(category_card(tokens, language, category));
        }
        page = page.child(categories);

        // Omitted legacy categories (truthful notice, no fake data).
        if !status.omitted_categories.is_empty() {
            let mut omitted = card(tokens, "settings-storage-omitted")
                .child(section_title(tokens, t(language, "storageOmittedTitle")))
                .child(
                    hint(tokens, t(language, "storageOmittedNote"))
                        .key("settings-storage-omitted-note"),
                );
            for entry in &status.omitted_categories {
                let name = category_name(language, &entry.key);
                omitted = omitted.child(
                    col()
                        .key(format!("settings-storage-omitted-{}", entry.key))
                        .w_full()
                        .gap(1.0)
                        .child(txt(name, tokens.text_secondary, 11.0, 600.0))
                        .child(txt(entry.reason.clone(), tokens.text_muted, 10.0, 400.0).wrap()),
                );
            }
            page = page.child(omitted);
        }

        // External tool paths.
        let mut tools = card(tokens, "settings-storage-tool-paths")
            .child(section_title(tokens, t(language, "storageToolPathsTitle")))
            .child(
                hint(tokens, t(language, "storageToolPathsHint"))
                    .key("settings-storage-tool-paths-hint"),
            );
        if status.tool_paths.is_empty() {
            tools = tools.child(
                hint(tokens, t(language, "storageToolPathsUnknown"))
                    .key("settings-storage-tool-paths-empty"),
            );
        }
        for tool in &status.tool_paths {
            tools = tools.child(tool_row(tokens, language, tool));
        }
        page = page.child(
            col()
                .key("settings-anchor-storage-toolPaths")
                .w_full()
                .child(tools),
        );
    }

    if storage.status.is_none() && !storage.loading && storage.error.is_none() {
        page = page
            .child(hint(tokens, t(language, "storageNoCategories")).key("settings-storage-empty"));
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_formatting_is_stable() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(1024 * 1024 * 3), "3.0 MB");
    }

    #[test]
    fn category_keys_map_to_copy_keys() {
        assert_eq!(
            category_label_key("plugins"),
            Some("storageCategoryPlugins")
        );
        assert_eq!(
            category_desc_key("clipboard"),
            Some("storageCategoryClipboardDesc")
        );
        assert_eq!(category_label_key("unknown"), None);
    }
}
