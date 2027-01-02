use super::support::*;
use crate::app::scenes;
use crate::app::state::{AppState, SettingsGroup, ToastKind, ToolId};
use crate::app::update::{Action, Effect, update};
use crate::features::settings::browser::{SuspendUnit, default_browser_summary};
use crate::features::settings::model::{self, SettingsRow};
use adlo_protocol::{
    BrowserDefaultOpenLocation, BrowserDownloadMode, DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS,
    DefaultBrowserStatus, Preferences, PreferencesPatch, StorageCategoryStatus, StorageMode,
    StorageOmittedCategory, StorageStatus, StorageToolPath, WizardState,
};

fn online_settings_state(group: SettingsGroup) -> AppState {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    scenes::scene_settings_general(&mut state);
    state.shell.right_width = 620.0;
    state.shell.settings_group = group;
    state
}

fn offline_settings_state(group: SettingsGroup) -> AppState {
    let mut state = AppState::new(None, None);
    scenes::scene_settings_general(&mut state);
    state.shell.right_width = 620.0;
    state.shell.settings_group = group;
    state
}

fn storage_fixture() -> StorageStatus {
    StorageStatus {
        mode: StorageMode::Unified,
        root: "E:/adlo-data".into(),
        default_root: "E:/adlo-data".into(),
        data_dir: "E:/adlo-data".into(),
        log_dir: "E:/adlo-data/logs".into(),
        read_only: true,
        categories: vec![
            StorageCategoryStatus {
                key: "preferences".into(),
                path: "E:/adlo-data/preferences.json".into(),
                exists: true,
                bytes: 1024,
                file_count: 1,
                foreign_files: Vec::new(),
                immutable: false,
            },
            StorageCategoryStatus {
                key: "clipboard".into(),
                path: "E:/adlo-data/clipboard".into(),
                exists: true,
                bytes: 2048,
                file_count: 3,
                foreign_files: vec!["user.txt".into()],
                immutable: false,
            },
            StorageCategoryStatus {
                key: "plugins".into(),
                path: "E:/adlo-data/plugins".into(),
                exists: false,
                bytes: 0,
                file_count: 0,
                foreign_files: Vec::new(),
                immutable: true,
            },
        ],
        omitted_categories: vec![StorageOmittedCategory {
            key: "database".into(),
            reason: "no sqlite database".into(),
        }],
        tool_paths: vec![
            StorageToolPath {
                key: "node".into(),
                path: Some("C:/Adlo/env-hosted/node/24.22.1/node.exe".into()),
                version: Some("24.22.1".into()),
                source: Some("host".into()),
                detected: true,
            },
            StorageToolPath {
                key: "dsh".into(),
                path: None,
                version: None,
                source: Some("none".into()),
                detected: false,
            },
        ],
    }
}

fn patch_of(effects: &[Effect]) -> PreferencesPatch {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PatchPreferences { patch, .. } => Some(patch.clone()),
            _ => None,
        })
        .expect("expected PatchPreferences effect")
}

#[test]
fn storage_page_renders_real_status_copies_paths_and_navigates() {
    let mut state = offline_settings_state(SettingsGroup::Storage);
    state.language = adlo_protocol::Language::EnUs;
    state.storage.loaded = true;
    state.storage.status = Some(storage_fixture());
    let mut rt = runtime(state, 1280.0, 2400.0);
    for key in [
        "settings-storage",
        "settings-storage-title",
        "settings-storage-refresh",
        "settings-storage-reset-group",
        "settings-storage-readonly",
        "settings-storage-mode",
        "settings-storage-root",
        "settings-storage-copy-root",
        "settings-storage-copy-data",
        "settings-storage-copy-logs",
        "settings-storage-categories",
        "settings-storage-category-preferences",
        "settings-storage-usage-preferences",
        "settings-storage-category-clipboard",
        "settings-storage-foreign-clipboard",
        "settings-storage-category-plugins",
        "settings-storage-immutable-plugins",
        "settings-storage-omitted",
        "settings-storage-omitted-database",
        "settings-storage-tool-paths",
        "settings-storage-tool-node",
        "settings-storage-tool-dsh",
        "settings-storage-tool-goto-dsh",
        "settings-storage-tool-goto-node",
    ] {
        assert!(rt.find(key).is_some(), "missing storage key {key}");
    }
    click(&mut rt, "settings-storage-copy-root");
    assert_eq!(
        rt.state.storage.last_copied.as_deref(),
        Some("E:/adlo-data")
    );
    assert!(
        rt.state
            .toasts
            .iter()
            .any(|toast| toast.text == "Path copied")
    );
    click(&mut rt, "settings-storage-tool-goto-dsh");
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::Dsh);
    assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
}

#[test]
fn storage_refresh_statuses_guard_generations_and_errors() {
    let mut state = online_settings_state(SettingsGroup::Storage);
    let effects = update(&mut state, Action::StorageRefresh);
    let generation = match effects.as_slice() {
        [Effect::FetchStorageStatus { generation }] => *generation,
        other => panic!("unexpected effects: {other:?}"),
    };
    assert!(state.storage.loading);
    // Stale generation is ignored.
    update(
        &mut state,
        Action::StorageStatusLoaded {
            status: storage_fixture(),
            generation: generation.wrapping_sub(1),
        },
    );
    assert!(state.storage.status.is_none());
    update(
        &mut state,
        Action::StorageStatusLoaded {
            status: storage_fixture(),
            generation,
        },
    );
    assert!(!state.storage.loading);
    assert!(state.storage.loaded);
    assert_eq!(state.storage.status.as_ref().unwrap().categories.len(), 3);
    let effects = update(&mut state, Action::StorageRefresh);
    assert!(matches!(
        effects.as_slice(),
        [Effect::FetchStorageStatus { .. }]
    ));
    let generation = state.storage.generation;
    update(
        &mut state,
        Action::StorageStatusFailed {
            message: "permission denied".into(),
            generation,
        },
    );
    assert_eq!(state.storage.error.as_deref(), Some("permission denied"));
    assert!(!state.storage.loading);

    let mut offline = offline_settings_state(SettingsGroup::Storage);
    let effects = update(&mut offline, Action::StorageRefresh);
    assert!(effects.is_empty());
    assert!(offline.storage.loaded);
    assert!(offline.storage.error.is_some());
}

#[test]
fn storage_group_reset_defaults_download_preferences() {
    let mut state = offline_settings_state(SettingsGroup::Storage);
    state.preferences.download_default_dir = Some("E:/downloads".into());
    state.preferences.migrate_tracked_on_change = true;
    let _ = update(
        &mut state,
        Action::SettingsResetGroupRequested(SettingsGroup::Storage),
    );
    assert_eq!(
        state.settings_ui.reset_group_pending,
        Some(SettingsGroup::Storage)
    );
    let effects = update(&mut state, Action::SettingsResetGroupConfirmed);
    assert!(effects.is_empty()); // offline optimistic only
    assert_eq!(state.preferences.download_default_dir, None);
    assert!(!state.preferences.migrate_tracked_on_change);
    assert!(model::storage_at_default(&state.preferences));
}

fn browser_fixture_status(is_default: bool, supported: bool) -> DefaultBrowserStatus {
    DefaultBrowserStatus {
        supported,
        is_default,
        http_default: supported && is_default,
        https_default: supported && is_default,
        html_default: supported && is_default,
    }
}

#[test]
fn browser_page_renders_default_profile_suspend_download_and_open_method() {
    let mut state = offline_settings_state(SettingsGroup::Browser);
    state.browser_settings.default_status = Some(DefaultBrowserStatus {
        supported: true,
        is_default: false,
        http_default: true,
        https_default: false,
        html_default: false,
    });
    let mut rt = runtime(state, 1280.0, 2000.0);
    for key in [
        "settings-browser",
        "settings-browser-title",
        "settings-browser-reset-group",
        "settings-browser-default",
        "settings-browser-default-overall",
        "settings-browser-default-http",
        "settings-browser-default-https",
        "settings-browser-default-html",
        "settings-browser-default-refresh",
        "settings-browser-default-register",
        "settings-browser-open-center",
        "settings-browser-open-panel",
        "settings-browser-reset-open-target",
        "settings-browser-profile",
        "settings-browser-share-profile",
        "settings-browser-reset-profile",
        "settings-browser-performance",
        "settings-browser-suspend-off",
        "settings-browser-suspend-15m",
        "settings-browser-suspend-custom",
        "settings-browser-whitelist-toggle",
        "settings-browser-reset-suspend",
        "settings-browser-download",
        "settings-browser-download-auto",
        "settings-browser-download-ask",
        "settings-browser-download-dir-input",
        "settings-browser-download-dir-apply",
        "settings-browser-download-dir-clear",
        "settings-browser-download-dir-pick",
        "settings-browser-download-migrate",
        "settings-browser-reset-download-mode",
        "settings-browser-reset-download-path",
    ] {
        assert!(rt.find(key).is_some(), "missing browser key {key}");
    }
    click(&mut rt, "settings-browser-open-panel");
    assert_eq!(
        rt.state.preferences.browser_default_open_location,
        BrowserDefaultOpenLocation::Panel
    );
    click(&mut rt, "settings-browser-share-profile");
    assert!(
        rt.state.preferences.browser_share_profile,
        "shared/isolated profile toggle is disabled while the CEF engine has one shared profile"
    );
    let tree = rt.accessibility_tree();
    assert!(
        a11y_node(&tree, "settings-browser-share-profile").is_disabled(),
        "shared profile toggle must advertise disabled state"
    );
    click(&mut rt, "settings-browser-suspend-30m");
    assert_eq!(
        rt.state.preferences.browser_inactive_tab_suspend_ms,
        1_800_000
    );
    click(&mut rt, "settings-browser-suspend-off");
    assert_eq!(rt.state.preferences.browser_inactive_tab_suspend_ms, 0);
    click(&mut rt, "settings-browser-whitelist-toggle");
    assert!(rt.state.preferences.browser_suspend_whitelist_enabled);
    assert!(rt.find("settings-browser-whitelist-input").is_some());
    assert!(rt.find("settings-browser-whitelist-add").is_some());
    click(&mut rt, "settings-browser-download-ask");
    assert_eq!(rt.state.preferences.download_mode, BrowserDownloadMode::Ask);
    click(&mut rt, "settings-browser-download-migrate");
    assert!(rt.state.preferences.migrate_tracked_on_change);
    click(&mut rt, "settings-browser-reset-profile");
    assert!(rt.state.preferences.browser_share_profile);
    click(&mut rt, "settings-browser-reset-open-target");
    assert_eq!(
        rt.state.preferences.browser_default_open_location,
        BrowserDefaultOpenLocation::Center
    );
    click(&mut rt, "settings-browser-reset-download-mode");
    assert_eq!(
        rt.state.preferences.download_mode,
        BrowserDownloadMode::Auto
    );
    click(&mut rt, "settings-browser-reset-download-path");
    assert!(!rt.state.preferences.migrate_tracked_on_change);

    // Unsupported platform disables default-browser registration truthfully.
    let mut state = offline_settings_state(SettingsGroup::Browser);
    state.browser_settings.default_status = Some(DefaultBrowserStatus::unsupported());
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("settings-browser-default-unsupported").is_some());
    assert_eq!(
        default_browser_summary(&DefaultBrowserStatus::unsupported()).1,
        crate::kit::widgets::Tone::Neutral
    );

    // Open-method page.
    let state = offline_settings_state(SettingsGroup::OpenMethod);
    let mut rt = runtime(state, 1280.0, 2000.0);
    for key in [
        "settings-open-method",
        "settings-open-method-middle",
        "settings-open-method-panel",
        "settings-open-method-agent-intercept",
        "settings-open-method-reset-link",
        "settings-open-method-reset-intercept",
        "settings-open-method-reset-group",
    ] {
        assert!(rt.find(key).is_some(), "missing open method key {key}");
    }
    click(&mut rt, "settings-open-method-panel");
    assert_eq!(
        rt.state.preferences.link_open_method,
        adlo_protocol::LinkOpenMethod::Panel
    );
    click(&mut rt, "settings-open-method-agent-intercept");
    assert!(
        !rt.state.preferences.agent_link_intercept,
        "agent link interception is disabled while no CEF hook exists"
    );
    let tree = rt.accessibility_tree();
    assert!(
        a11y_node(&tree, "settings-open-method-agent-intercept").is_disabled(),
        "agent intercept toggle must advertise disabled state"
    );
    rt.update(|state, _| state.preferences.agent_link_intercept = true);
    rt.frame(0.0);
    click(&mut rt, "settings-open-method-reset-intercept");
    assert!(!rt.state.preferences.agent_link_intercept);
    click(&mut rt, "settings-open-method-reset-link");
    assert_eq!(
        rt.state.preferences.link_open_method,
        adlo_protocol::LinkOpenMethod::Middle
    );
}

#[test]
fn default_browser_status_and_register_effects_are_guarded() {
    let mut state = online_settings_state(SettingsGroup::Browser);
    state.language = adlo_protocol::Language::EnUs;
    let effects = update(&mut state, Action::BrowserDefaultStatusRefresh);
    let generation = match effects.as_slice() {
        [Effect::FetchDefaultBrowserStatus { generation }] => *generation,
        other => panic!("unexpected {other:?}"),
    };
    update(
        &mut state,
        Action::BrowserDefaultStatusLoaded {
            status: browser_fixture_status(false, true),
            generation: generation.wrapping_sub(1),
        },
    );
    assert!(state.browser_settings.default_status.is_none());
    update(
        &mut state,
        Action::BrowserDefaultStatusLoaded {
            status: browser_fixture_status(false, true),
            generation,
        },
    );
    assert!(state.browser_settings.default_status.is_some());
    let effects = update(&mut state, Action::BrowserDefaultRegister);
    assert!(matches!(
        effects.as_slice(),
        [Effect::RegisterDefaultBrowser]
    ));
    assert!(state.browser_settings.default_busy);
    // Re-entrant register is ignored while busy.
    assert!(update(&mut state, Action::BrowserDefaultRegister).is_empty());
    update(
        &mut state,
        Action::BrowserDefaultRegisterSucceeded {
            status: browser_fixture_status(true, true),
        },
    );
    assert!(!state.browser_settings.default_busy);
    assert!(
        state
            .browser_settings
            .default_status
            .as_ref()
            .unwrap()
            .is_default
    );
    assert!(
        state.toasts.iter().any(|toast| {
            toast.kind == ToastKind::Success && toast.text.contains("default apps")
        })
    );

    // Unsupported platform never dispatches registration.
    let mut state = online_settings_state(SettingsGroup::Browser);
    state.browser_settings.default_status = Some(DefaultBrowserStatus::unsupported());
    let effects = update(&mut state, Action::BrowserDefaultRegister);
    assert!(effects.is_empty());
    assert!(state.browser_settings.default_error.is_some());
    assert!(!state.browser_settings.default_busy);

    // Failure mapping displays error and clears busy.
    update(
        &mut state,
        Action::BrowserDefaultRegisterFailed("denied".into()),
    );
    assert!(!state.browser_settings.default_busy);
    assert_eq!(
        state.browser_settings.default_error.as_deref(),
        Some("denied")
    );
}

#[test]
fn browser_suspend_custom_whitelist_and_download_path_validate_and_persist() {
    let mut state = offline_settings_state(SettingsGroup::Browser);
    // Custom suspension: 7 minutes.
    update(&mut state, Action::BrowserSettingsSuspendCustomMode);
    state.browser_settings.suspend_value = rune::TextEdit::new("7");
    state.browser_settings.suspend_unit = SuspendUnit::Minute;
    update(&mut state, Action::BrowserSettingsSuspendApply);
    assert_eq!(state.preferences.browser_inactive_tab_suspend_ms, 420_000);
    assert!(state.browser_settings.suspend_error.is_none());
    // Convert unit to hours: 7 minutes -> 0.1167 hours.
    update(&mut state, Action::BrowserSettingsSuspendCustomMode);
    state.browser_settings.suspend_value = rune::TextEdit::new("7");
    state.browser_settings.suspend_unit = SuspendUnit::Minute;
    update(
        &mut state,
        Action::BrowserSettingsSuspendUnit(SuspendUnit::Hour),
    );
    assert_eq!(state.browser_settings.suspend_unit, SuspendUnit::Hour);
    assert_eq!(state.browser_settings.suspend_value.text, "0.1167");
    // Invalid values are rejected with a truthful error.
    state.browser_settings.suspend_value = rune::TextEdit::new("0");
    update(&mut state, Action::BrowserSettingsSuspendApply);
    assert!(state.browser_settings.suspend_error.is_some());
    assert_eq!(state.preferences.browser_inactive_tab_suspend_ms, 420_000);
    state.browser_settings.suspend_value = rune::TextEdit::new("9999");
    state.browser_settings.suspend_unit = SuspendUnit::Day;
    update(&mut state, Action::BrowserSettingsSuspendApply);
    assert!(state.browser_settings.suspend_error.is_none());
    assert_eq!(
        state.preferences.browser_inactive_tab_suspend_ms,
        adlo_protocol::MAX_BROWSER_SUSPEND_MS
    );

    // Whitelist add / invalid / duplicate / remove.
    update(&mut state, Action::BrowserSettingsWhitelistToggle);
    assert!(state.preferences.browser_suspend_whitelist_enabled);
    state.browser_settings.whitelist_draft = rune::TextEdit::new("ftp://example.com");
    update(&mut state, Action::BrowserSettingsWhitelistAdd);
    assert!(state.browser_settings.whitelist_error.is_some());
    assert!(state.preferences.browser_suspend_whitelist.is_empty());
    state.browser_settings.whitelist_draft = rune::TextEdit::new("https://Docs.Example.com/path");
    update(&mut state, Action::BrowserSettingsWhitelistAdd);
    assert_eq!(
        state.preferences.browser_suspend_whitelist,
        vec!["https://docs.example.com".to_string()]
    );
    assert!(state.browser_settings.whitelist_draft.text.is_empty());
    state.browser_settings.whitelist_draft = rune::TextEdit::new("https://docs.example.com/other");
    update(&mut state, Action::BrowserSettingsWhitelistAdd);
    assert!(state.browser_settings.whitelist_error.is_some());
    update(
        &mut state,
        Action::BrowserSettingsWhitelistRemove("https://docs.example.com".into()),
    );
    assert!(state.preferences.browser_suspend_whitelist.is_empty());

    // Download path apply / invalid / picked / clear.
    let dir = std::env::temp_dir().join("adlo-download-dir");
    let dir_text = dir.to_string_lossy().into_owned();
    state.browser_settings.download_dir_draft = rune::TextEdit::new(&dir_text);
    update(&mut state, Action::BrowserSettingsDownloadDirApply);
    assert!(state.browser_settings.download_dir_error.is_none());
    assert_eq!(
        state.preferences.download_default_dir.as_deref(),
        Some(dir_text.as_str())
    );
    state.browser_settings.download_dir_draft = rune::TextEdit::new("relative/path");
    update(&mut state, Action::BrowserSettingsDownloadDirApply);
    assert!(state.browser_settings.download_dir_error.is_some());
    assert_eq!(
        state.preferences.download_default_dir.as_deref(),
        Some(dir_text.as_str())
    );
    // A platform picker callback sets draft then persists it.
    let picked = std::env::temp_dir().join("adlo-picked-dir");
    let picked_text = picked.to_string_lossy().into_owned();
    update(
        &mut state,
        Action::BrowserSettingsDownloadDirPicked(picked_text.clone()),
    );
    assert_eq!(
        state.preferences.download_default_dir.as_deref(),
        Some(picked_text.as_str())
    );
    update(&mut state, Action::BrowserSettingsDownloadDirClear);
    assert_eq!(state.preferences.download_default_dir, None);
    assert!(state.browser_settings.download_dir_draft.text.is_empty());
}

#[test]
fn browser_group_reset_and_row_reset_patches_are_complete() {
    let mut state = online_settings_state(SettingsGroup::Browser);
    state.preferences.browser_inactive_tab_suspend_ms = 0;
    state.preferences.browser_share_profile = false;
    state.preferences.browser_default_open_location = BrowserDefaultOpenLocation::Panel;
    state.preferences.browser_suspend_whitelist_enabled = true;
    state.preferences.browser_suspend_whitelist = vec!["https://example.com".into()];
    state.preferences.download_mode = BrowserDownloadMode::Ask;
    state.preferences.download_default_dir = Some("E:/downloads".into());
    state.preferences.migrate_tracked_on_change = true;
    assert!(!model::browser_at_default(&state.preferences));
    let _ = update(
        &mut state,
        Action::SettingsResetGroupRequested(SettingsGroup::Browser),
    );
    let effects = update(&mut state, Action::SettingsResetGroupConfirmed);
    let patch = patch_of(&effects);
    assert_eq!(
        patch.browser_inactive_tab_suspend_ms,
        Some(DEFAULT_BROWSER_INACTIVE_TAB_SUSPEND_MS)
    );
    assert_eq!(patch.browser_share_profile, Some(true));
    assert_eq!(
        patch.browser_default_open_location,
        Some(BrowserDefaultOpenLocation::Center)
    );
    assert_eq!(patch.browser_suspend_whitelist_enabled, Some(false));
    assert_eq!(patch.browser_suspend_whitelist, Some(Vec::new()));
    assert_eq!(patch.download_mode, Some(BrowserDownloadMode::Auto));
    assert_eq!(patch.download_default_dir, Some(String::new()));
    assert_eq!(patch.migrate_tracked_on_change, Some(false));
    assert_eq!(state.preferences, Preferences::default());

    for (row, check) in [
        (SettingsRow::LinkOpenMethod, "link"),
        (SettingsRow::AgentLinkIntercept, "intercept"),
        (SettingsRow::BrowserDefaultOpenLocation, "location"),
        (SettingsRow::BrowserShareProfile, "profile"),
        (SettingsRow::BrowserSuspend, "suspend"),
        (SettingsRow::BrowserDownloadMode, "mode"),
        (SettingsRow::BrowserDownloadDir, "dir"),
        (SettingsRow::StorageDownloadDir, "storage-dir"),
    ] {
        let patch = model::row_reset_patch(row);
        assert!(!patch.is_empty(), "empty reset patch for {check}");
    }
    assert!(model::group_reset_available(SettingsGroup::Browser));
    assert!(model::group_reset_available(SettingsGroup::Storage));

    // Local preference mirror validates the same fields as the server.
    let current = Preferences::default();
    assert!(
        model::apply_preferences_patch(
            &current,
            &PreferencesPatch {
                browser_suspend_whitelist: Some(vec!["ftp://bad".into()]),
                ..PreferencesPatch::default()
            }
        )
        .is_err()
    );
    assert!(
        model::apply_preferences_patch(
            &current,
            &PreferencesPatch {
                download_default_dir: Some("relative".into()),
                ..PreferencesPatch::default()
            }
        )
        .is_err()
    );
    assert!(
        model::apply_preferences_patch(
            &current,
            &PreferencesPatch {
                browser_inactive_tab_suspend_ms: Some(500),
                ..PreferencesPatch::default()
            }
        )
        .is_err()
    );
    let next = model::apply_preferences_patch(
        &current,
        &PreferencesPatch {
            browser_suspend_whitelist: Some(vec![
                "https://A.example.com:443/x".into(),
                "https://a.example.com".into(),
            ]),
            ..PreferencesPatch::default()
        },
    )
    .unwrap();
    assert_eq!(
        next.browser_suspend_whitelist,
        vec!["https://a.example.com"]
    );
}

#[test]
fn environment_blocks_diagnostics_copy_block_refresh_group_reset_and_wizard_resume() {
    let mut state = offline_settings_state(SettingsGroup::Environment);
    state.language = adlo_protocol::Language::EnUs;
    scenes::scene_settings_environment(&mut state);
    let mut rt = runtime(state, 1280.0, 2000.0);
    for key in [
        "settings-environment",
        "env-title",
        "env-block-runtime",
        "env-block-refresh-runtime",
        "env-block-system",
        "env-block-refresh-system",
        "env-block-note-system",
        "env-block-harness",
        "env-block-refresh-harness",
        "env-copy-all",
        "env-copy-all-note",
        "env-copy-node",
        "env-copy-cef",
        "env-reset-group",
    ] {
        assert!(rt.find(key).is_some(), "missing env key {key}");
    }
    assert!(rt.find("env-row-node").is_some());
    assert!(rt.find("env-row-cef").is_some());
    assert!(rt.find("env-row-dsh").is_some());
    // Legacy WebView2/adlserver rows are intentionally not present.
    assert!(rt.find("env-row-webview2").is_none());
    assert!(rt.find("env-row-adlserver").is_none());

    click(&mut rt, "env-copy-all");
    let copied = rt.state.environment.last_copied.clone().unwrap();
    assert!(copied.contains("Adlo environment diagnostic report"));
    assert!(copied.contains("\"dep\": \"all\""));
    assert!(copied.contains("CEF"));
    click(&mut rt, "env-copy-cef");
    let copied = rt.state.environment.last_copied.clone().unwrap();
    assert!(copied.contains("missing required CEF file"));
    assert!(copied.contains("\"dep\": \"cef\""));

    // Online block refresh emits per-dep recheck effect without mutating paths.
    let mut online = online_settings_state(SettingsGroup::Environment);
    let effects = update(
        &mut online,
        Action::RecheckDeps(vec!["node".into(), "git".into(), "bash".into()]),
    );
    match effects.as_slice() {
        [Effect::RecheckDeps { deps }] => {
            assert_eq!(deps, &vec!["node".to_string(), "git".into(), "bash".into()])
        }
        other => panic!("unexpected {other:?}"),
    }
    let mut offline = offline_settings_state(SettingsGroup::Environment);
    let effects = update(&mut offline, Action::RecheckDeps(vec!["cef".into()]));
    assert!(effects.is_empty());
    assert!(offline.environment.row_errors.contains_key("cef"));

    // Environment group reset sends the auto source patch and refreshes env.
    let mut online = online_settings_state(SettingsGroup::Environment);
    online
        .preferences
        .env_sources
        .insert("cef".into(), adlo_protocol::SourceMode::Custom);
    let _ = update(
        &mut online,
        Action::SettingsResetGroupRequested(SettingsGroup::Environment),
    );
    let effects = update(&mut online, Action::SettingsResetGroupConfirmed);
    let effect = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PatchPreferences { patch, refresh_env } => Some((patch, *refresh_env)),
            _ => None,
        })
        .expect("env reset patch");
    assert!(effect.1);
    assert_eq!(
        effect.0.env_sources.as_ref().unwrap()["cef"],
        adlo_protocol::SourceMode::Auto
    );

    // Wizard scene: resume banner, retry failed, copy diagnostic, close keeps run report.
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    scenes::scene_wizard(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "wizard-resume-banner",
        "wizard-resume",
        "wizard-retry-failed",
        "wizard-copy-diagnostic",
        "wizard-report-counts",
    ] {
        assert!(rt.find(key).is_some(), "missing wizard key {key}");
    }
    click(&mut rt, "wizard-copy-diagnostic");
    assert!(
        rt.state
            .environment
            .last_copied
            .as_deref()
            .unwrap()
            .contains("CEF")
    );
    click(&mut rt, "wizard-close");
    assert!(!rt.state.environment.wizard_visible);
    assert_eq!(rt.state.environment.wizard_run.failed, vec!["git", "cef"]);
    // Closed state persists the failed list so reopening shows resume/report.
    update(&mut rt.state, Action::OpenWizard);
    assert!(rt.state.environment.wizard_visible);
    assert_eq!(rt.state.environment.wizard_run.failed, vec!["git", "cef"]);

    let mut state = online_settings_state(SettingsGroup::Environment);
    scenes::scene_wizard(&mut state);
    // WizardRetryFailed only reattempts failed deps; ready deps are skipped.
    state.environment.wizard_run.running = false;
    state.environment.wizard_run.awaiting_dep = None;
    state.environment.wizard_run.awaiting_task_id = None;
    let effects = update(&mut state, Action::WizardRetryFailed);
    assert!(matches!(effects.as_slice(), [Effect::Install(dep)] if dep == "git"));
    assert_eq!(
        state.environment.wizard_run.awaiting_dep.as_deref(),
        Some("git")
    );
    assert!(state.environment.wizard_run.failed.is_empty());
    let effects = update(&mut state, Action::WizardStart);
    assert!(matches!(effects.as_slice(), [Effect::Install(dep)] if dep == "git"));
}

#[test]
fn storage_and_browser_search_entries_and_wizard_state_defaults() {
    let index = crate::features::settings::search::build_index(
        adlo_protocol::Language::EnUs,
        &Preferences::default(),
    );
    assert!(
        index
            .iter()
            .any(|entry| entry.group == SettingsGroup::Storage)
    );
    assert!(
        index
            .iter()
            .any(|entry| entry.group == SettingsGroup::Browser)
    );
    assert!(
        index
            .iter()
            .any(|entry| entry.group == SettingsGroup::OpenMethod)
    );
    assert_eq!(
        WizardState::default(),
        WizardState {
            required: false,
            completed: false,
            dismissed: false
        }
    );
    let default = Preferences::default();
    assert!(model::browser_at_default(&default));
    assert!(model::storage_at_default(&default));
}
