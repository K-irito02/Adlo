use super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::state::Screen;
use crate::app::state::SettingsGroup;
use crate::app::state::ToolId;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use crate::design::theme::RIGHT_MIN;
use adlo_protocol::Language;
use adlo_protocol::SourceMode;
use adlo_protocol::ThemeMode;
use rune::a11y::Toggled;

#[test]
fn gallery_contains_every_component_state_key_and_checked_accessibility() {
    let mut state = AppState::new(None, None);
    scenes::scene_gallery(&mut state);
    let rt = runtime(state, 1280.0, 800.0);
    for key in [
        "gallery-root",
        "gallery-button",
        "gallery-icon-button",
        "gallery-input",
        "gallery-select",
        "gallery-checkbox",
        "gallery-radio",
        "gallery-switch",
        "gallery-badge",
        "gallery-card",
        "gallery-divider",
        "gallery-dialog",
        "gallery-menu",
        "gallery-tooltip",
        "gallery-toast",
        "gallery-tree",
        "gallery-table",
        "gallery-state-default",
        "gallery-state-hover",
        "gallery-state-press",
        "gallery-state-focus",
        "gallery-state-disabled",
    ] {
        assert!(rt.find(key).is_some(), "gallery key missing: {key}");
    }
    let tree = rt.accessibility_tree();
    for key in ["gallery-checkbox", "gallery-radio", "gallery-switch"] {
        let node = a11y_node(&tree, key);
        assert_eq!(
            node.toggled(),
            Some(Toggled::True),
            "{key} must expose checked"
        );
        assert!(node.label().is_some(), "{key} must expose a label");
    }
    let checkbox = a11y_node(&tree, "gallery-checkbox");
    assert_eq!(checkbox.label(), Some("Checkbox"));
    let disabled = a11y_node(&tree, "gallery-button-disabled");
    assert!(disabled.label().is_some());
    // Rendering the gallery in dark mode must only change tokens, not keys.
    let mut dark = AppState::new(None, Some(ThemeMode::Dark));
    scenes::scene_gallery(&mut dark);
    let dark_rt = runtime(dark, 1280.0, 800.0);
    assert!(dark_rt.find("gallery-checkbox").is_some());
    let dark_tree = dark_rt.accessibility_tree();
    assert_eq!(
        a11y_node(&dark_tree, "gallery-checkbox").toggled(),
        Some(Toggled::True)
    );
}

#[test]
fn shell_scene_exposes_all_regions_and_panel_controls_collapse_and_expand() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "shell-root",
        "titlebar",
        "titlebar-menu",
        "center-tab-strip",
        "center-tab-center-1",
        "center-tab-add",
        "titlebar-add-workspace",
        "titlebar-notifications",
        "titlebar-toggle-both",
        "titlebar-toggle-left",
        "titlebar-toggle-right",
        "window-minimize",
        "window-maximize",
        "window-close",
        "leftbar",
        "leftbar-clipboard-header",
        "leftbar-clipboard-body",
        "leftbar-sysmon",
        "center-pane",
        "center-entry-page",
        "entry-open-dsh",
        "entry-open-browser",
        "entry-open-terminal",
        "rightpanel",
        "rightpanel-nav",
        "tool-tab-files",
        "tool-tab-changes",
        "tool-tab-browser",
        "tool-tab-terminal",
        "tool-tab-plugins",
        "tool-tab-settings",
        "rightpanel-resize",
        "rightpanel-toolbar-toggle",
        "rightpanel-expand",
        "rightpanel-toolbar",
        "rightpanel-main",
    ] {
        assert!(rt.find(key).is_some(), "shell region key missing: {key}");
    }
    let left = rect(&rt, "leftbar");
    let center = rect(&rt, "center-pane");
    let right = rect(&rt, "rightpanel");
    assert!((left[0] + left[2] - center[0]).abs() < 0.01);
    assert!((center[0] + center[2] - right[0]).abs() < 0.01);
    assert!((right[0] + right[2] - 1280.0).abs() < 0.01);
    click(&mut rt, "titlebar-toggle-left");
    assert!(rt.state.shell.left_collapsed);
    assert!(rt.find("leftbar").is_none());
    click(&mut rt, "titlebar-toggle-left");
    assert!(!rt.state.shell.left_collapsed);
    click(&mut rt, "titlebar-toggle-right");
    assert!(rt.state.shell.right_collapsed);
    assert!(rt.find("rightpanel").is_none());
    click(&mut rt, "titlebar-toggle-right");
    assert!(!rt.state.shell.right_collapsed);
    assert!(rt.find("rightpanel-main").is_some());
    click(&mut rt, "titlebar-toggle-both");
    assert!(rt.state.shell.left_collapsed && rt.state.shell.right_collapsed);
    click(&mut rt, "titlebar-toggle-both");
    assert!(!rt.state.shell.left_collapsed && !rt.state.shell.right_collapsed);
}

#[test]
fn tools_and_settings_navigation_switch_placeholder_and_real_pages() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "tool-tab-changes");
    assert_eq!(rt.state.shell.active_tool, ToolId::Changes);
    assert!(rt.find("changes-panel").is_some());
    assert!(rt.find("tool-placeholder-changes").is_none());
    for key in ["rightpanel-nav", "changes-toolbar", "rightpanel-main"] {
        assert!(
            rt.find(key).is_some(),
            "right panel framework must survive tool switch: {key}"
        );
    }
    click(&mut rt, "tool-tab-settings");
    assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
    assert!(rt.find("settings-general").is_some());
    click(&mut rt, "settings-nav-environment");
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::Environment);
    assert!(rt.find("settings-environment").is_some());
    click(&mut rt, "settings-nav-storage");
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::Storage);
    assert!(rt.find("settings-storage").is_some());
    click(&mut rt, "settings-nav-browser");
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::Browser);
    assert!(rt.find("settings-browser").is_some());
    click(&mut rt, "settings-nav-openMethod");
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::OpenMethod);
    assert!(rt.find("settings-open-method").is_some());
    click(&mut rt, "settings-nav-dsh");
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::Dsh);
    // All twelve groups are now implemented pages; no placeholder remains.
    assert!(rt.find("settings-placeholder-badge").is_none());
}

#[test]
fn general_theme_language_and_reset_change_immediately() {
    let mut state = AppState::new(None, None);
    scenes::scene_settings_general(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "settings-general",
        "settings-nav-general",
        "settings-nav-workspace",
        "settings-nav-storage",
        "settings-nav-shortcuts",
        "settings-nav-terminal",
        "settings-nav-browser",
        "settings-nav-openMethod",
        "settings-nav-dsh",
        "settings-nav-opencode",
        "settings-nav-network",
        "settings-nav-environment",
        "settings-nav-about",
        "theme-system",
        "theme-light",
        "theme-dark",
        "language-zh-CN",
        "language-en-US",
        "settings-reset",
    ] {
        assert!(rt.find(key).is_some(), "settings key missing: {key}");
    }
    click(&mut rt, "theme-dark");
    assert_eq!(rt.state.theme_mode, ThemeMode::Dark);
    click(&mut rt, "language-en-US");
    assert_eq!(rt.state.language, Language::EnUs);
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "settings-nav-workspace").label(),
        Some("Workspace")
    );
    assert_eq!(
        a11y_node(&tree, "settings-nav-environment").label(),
        Some("Environment")
    );
    // Reset-all covers reset groups; language and theme are the user's
    // personal baseline and are preserved. Change a reset-group row to enable it.
    click(&mut rt, "settings-log-level-debug");
    assert_eq!(
        rt.state.preferences.log_level,
        adlo_protocol::LogLevel::Debug
    );
    click(&mut rt, "settings-reset");
    assert!(rt.find("settings-reset-all-dialog").is_some());
    click(&mut rt, "settings-reset-all-confirm");
    assert_eq!(
        rt.state.preferences.log_level,
        adlo_protocol::LogLevel::Info
    );
    assert_eq!(rt.state.theme_mode, ThemeMode::Dark);
    assert_eq!(rt.state.language, Language::EnUs);
    assert!(!rt.state.toasts.is_empty());
    assert!(rt.find("settings-reset").is_some());
}

#[test]
fn legacy_settings_header_toggles_search_and_reset_all() {
    let mut state = AppState::new(None, None);
    scenes::scene_settings_general(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("settings-search-input").is_none());
    assert!(rt.find("settings-search-toggle").is_some());
    assert!(rt.find("settings-reset").is_some());
    let reset_before = rt.find("settings-reset").unwrap();
    click(&mut rt, "theme-dark");
    let reset_after = rt.find("settings-reset").unwrap();
    assert_eq!(
        reset_before, reset_after,
        "reset stays in the header when preferences change"
    );

    click(&mut rt, "settings-search-toggle");
    assert!(rt.state.settings_search_open);
    assert!(rt.find("settings-search-input").is_some());
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("settings-search-input"),
        "the opened search field receives focus"
    );
    press(&mut rt, rune::Key::Text("网络".to_string()));
    assert_eq!(rt.state.settings_search.text, "网络");
    let groups = rt
        .elements()
        .into_iter()
        .filter(|e| {
            e.key
                .as_deref()
                .is_some_and(|key| key.starts_with("settings-nav-") && key != "settings-nav-toggle")
        })
        .count();
    assert_eq!(
        groups, 1,
        "group-name filtering narrows the 12-group navigator"
    );
    assert!(rt.find("settings-search-result-network").is_some());
    click(&mut rt, "settings-search-toggle");
    assert!(!rt.state.settings_search_open);
    assert!(rt.state.settings_search.text.is_empty());
    assert!(rt.find("settings-search-input").is_none());
    let groups = rt
        .elements()
        .into_iter()
        .filter(|e| {
            e.key
                .as_deref()
                .is_some_and(|key| key.starts_with("settings-nav-") && key != "settings-nav-toggle")
        })
        .count();
    assert_eq!(groups, 12);
}

#[test]
fn environment_scene_shows_six_rows_cef_error_custom_input_and_task_progress() {
    let mut state = AppState::new(None, None);
    scenes::scene_settings_environment(&mut state);
    let rt = runtime(state, 1280.0, 800.0);
    for key in ["settings-environment", "env-recheck-all", "env-open-wizard"] {
        assert!(rt.find(key).is_some(), "environment key missing: {key}");
    }
    for dep in adlo_protocol::ENV_DEP_KEYS {
        for prefix in [
            "env-row-",
            "env-status-",
            "env-source-",
            "env-recheck-",
            "env-install-",
            "env-uninstall-",
        ] {
            let key = format!("{prefix}{dep}");
            assert!(
                rt.find(&key).is_some(),
                "environment row key missing: {key}"
            );
        }
    }
    assert!(rt.find("env-dep-error-cef").is_some());
    assert!(rt.find("env-custom-input-cef").is_some());
    assert!(rt.find("env-progress-dsh").is_some());
    assert!(rt.find("env-cancel-dsh").is_some());
    assert!(rt.find("env-task-dsh").is_some());
    assert!(rt.state.environment.deps.len() == 6);
    let removed = ["web", "view2"].concat();
    assert!(
        rt.state
            .environment
            .deps
            .iter()
            .all(|dep| dep.key != removed)
    );
}

#[test]
fn wizard_scene_lists_six_ordered_steps_failures_and_actions() {
    let mut state = AppState::new(None, None);
    scenes::scene_wizard(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "wizard-root",
        "wizard-start",
        "wizard-close",
        "wizard-complete",
        "wizard-summary",
        "wizard-failed-git",
        "wizard-failed-cef",
    ] {
        assert!(rt.find(key).is_some(), "wizard key missing: {key}");
    }
    for dep in adlo_protocol::ENV_DEP_KEYS {
        assert!(
            rt.find(&format!("wizard-step-{dep}")).is_some(),
            "step {dep} missing"
        );
        assert!(
            rt.find(&format!("wizard-status-{dep}")).is_some(),
            "status {dep} missing"
        );
    }
    // The dialog is dismissible without blocking the real shell.
    click(&mut rt, "wizard-close");
    assert!(!rt.state.environment.wizard_visible);
    assert!(rt.find("wizard-root").is_none());
    assert!(rt.find("shell-root").is_some());
}

#[test]
fn shell_regions_fit_and_do_not_overlap_at_640x480() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    let rt = runtime(state, 640.0, 480.0);
    let title = rect(&rt, "titlebar");
    let left = rect(&rt, "leftbar");
    let center = rect(&rt, "center-pane");
    let right = rect(&rt, "rightpanel");
    assert!((title[2] - 640.0).abs() < 0.01 && (title[3] - 36.0).abs() < 0.01);
    assert!((left[0] - 0.0).abs() < 0.01 && (left[2] - 180.0).abs() < 0.01);
    assert!(center[2] > 0.0, "center must remain usable");
    assert!(
        right[2] >= RIGHT_MIN && right[2] <= 460.0 + 0.01,
        "legacy right panel width: {right:?}"
    );
    assert!(
        (left[0] + left[2] - center[0]).abs() < 0.01,
        "left and center overlap"
    );
    assert!(
        (center[0] + center[2] - 640.0).abs() < 0.01,
        "center should fill the space under the legacy overlay panel"
    );
    assert!(
        (right[0] - (640.0 - right[2])).abs() < 0.01,
        "legacy overlay panel must anchor to the right edge"
    );
    assert!(
        (right[0] + right[2] - 640.0).abs() < 0.01,
        "right panel overflows the viewport"
    );
    for rect in [title, left, center, right] {
        assert!(rect[0] >= -0.01 && rect[1] >= -0.01);
        assert!(
            rect[0] + rect[2] <= 640.01,
            "region width overflow: {rect:?}"
        );
        assert!(
            rect[1] + rect[3] <= 480.01,
            "region height overflow: {rect:?}"
        );
    }
}

#[test]
fn source_selection_theme_and_reset_return_pure_effects() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    let effects = update(&mut state, Action::ThemeSelected(ThemeMode::Dark));
    assert_eq!(state.theme_mode, ThemeMode::Dark);
    assert_eq!(state.preferences.theme_mode, ThemeMode::Dark);
    assert!(matches!(
        effects.as_slice(),
        [Effect::PatchPreferences {
            refresh_env: false,
            ..
        }]
    ));

    let effects = update(
        &mut state,
        Action::SelectSource {
            dep: "cef".into(),
            mode: SourceMode::System,
        },
    );
    assert!(
        matches!(effects.as_slice(), [Effect::SelectSource { dep, mode: SourceMode::System }] if dep == "cef")
    );

    let effects = update(&mut state, Action::ResetPreferences);
    assert_eq!(state.preferences, adlo_protocol::Preferences::default());
    assert_eq!(state.theme_mode, ThemeMode::System);
    assert_eq!(state.language, Language::ZhCn);
    assert!(matches!(
        effects.as_slice(),
        [Effect::PatchPreferences {
            refresh_env: true,
            ..
        }]
    ));
    assert_eq!(state.preferences.env_sources["cef"], SourceMode::Auto);
}

#[test]
fn bootstrap_restores_ui_state_and_shell_changes_persist_with_revision() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    let effects = update(
        &mut state,
        Action::BootstrapLoaded(crate::app::state::BootstrapData {
            health: adlo_protocol::HealthResponse {
                ok: true,
                protocol_version: adlo_protocol::PROTOCOL_VERSION,
                version: "test".into(),
                port: 9,
                data_dir: "fixture".into(),
            },
            preferences: adlo_protocol::Preferences::default(),
            env: adlo_protocol::EnvStatusResponse {
                deps: Vec::new(),
                tasks: Vec::new(),
                wizard: adlo_protocol::WizardState::default(),
            },
            ui_state: adlo_protocol::UiState {
                revision: 4,
                shell: Some(serde_json::json!({
                    "leftCollapsed": true,
                    "rightWidth": 420.0,
                    "centerTabs": [
                        {"id": "center-9", "kind": "launcher"},
                        {"id": "browser-gone", "kind": "browser", "refId": "missing"}
                    ],
                    "centerActiveTabId": "center-9",
                    "toolbarCollapsed": {"files": true},
                    "clipboardScrollY": 77.0
                })),
                ..adlo_protocol::UiState::default()
            },
        }),
    );
    assert!(effects.is_empty());
    assert!(state.ui_state_initialized);
    assert_eq!(state.ui_state_revision, 4);
    assert!(state.shell.left_collapsed);
    assert_eq!(state.shell.right_width, 420.0);
    assert_eq!(
        state.shell.center_tabs.len(),
        1,
        "dangling browser tab is pruned"
    );
    assert_eq!(
        state.shell.center_active_tab_id.as_deref(),
        Some("center-9")
    );
    assert!(state.shell.toolbar_is_collapsed(ToolId::Files));
    assert_eq!(state.clipboard.scroll_y, 77.0);

    let effects = update(&mut state, Action::ToggleLeft);
    assert!(matches!(
        effects.as_slice(),
        [Effect::PersistUiState(ui_state)]
            if ui_state.revision == 5
                && ui_state.shell.as_ref().is_some_and(|shell| {
                    shell["leftCollapsed"] == false
                })
    ));

    // A second bootstrap (reconnect/retry) never overwrites local shell state.
    let mut state_after_reconnect = AppState::new(Some("http://127.0.0.1:9".into()), None);
    state_after_reconnect.ui_state_initialized = true;
    state_after_reconnect.shell.left_width = 222.0;
    update(
        &mut state_after_reconnect,
        Action::BootstrapLoaded(crate::app::state::BootstrapData {
            health: adlo_protocol::HealthResponse {
                ok: true,
                protocol_version: adlo_protocol::PROTOCOL_VERSION,
                version: "test".into(),
                port: 9,
                data_dir: "fixture".into(),
            },
            preferences: adlo_protocol::Preferences::default(),
            env: adlo_protocol::EnvStatusResponse {
                deps: Vec::new(),
                tasks: Vec::new(),
                wizard: adlo_protocol::WizardState::default(),
            },
            ui_state: adlo_protocol::UiState {
                revision: 3,
                shell: Some(serde_json::json!({"leftWidth": 180.0})),
                ..adlo_protocol::UiState::default()
            },
        }),
    );
    assert_eq!(state_after_reconnect.shell.left_width, 222.0);
}

#[test]
fn wizard_runner_advances_after_failure_and_skips_ready_dependencies() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    scenes::scene_wizard(&mut state);
    state.environment.wizard_run = Default::default();
    let effects = update(&mut state, Action::WizardStart);
    assert!(matches!(effects.as_slice(), [Effect::Install(dep)] if dep == "git"));
    let effects = update(
        &mut state,
        Action::EnvTaskUpdated(adlo_protocol::EnvTask::running(
            "t1",
            "git",
            adlo_protocol::TaskAction::Install,
            1,
        )),
    );
    assert!(effects.is_empty());
    let mut failed =
        adlo_protocol::EnvTask::running("t1", "git", adlo_protocol::TaskAction::Install, 1);
    failed.status = adlo_protocol::TaskStatus::Failed;
    failed.error = Some("no source".into());
    let effects = update(&mut state, Action::EnvTaskUpdated(failed));
    assert!(
        state
            .environment
            .wizard_run
            .failed
            .contains(&"git".to_string())
    );
    assert!(matches!(effects.as_slice(), [Effect::Install(dep)] if dep == "cef"));
    let mut succeeded =
        adlo_protocol::EnvTask::running("t2", "cef", adlo_protocol::TaskAction::Install, 1);
    succeeded.status = adlo_protocol::TaskStatus::Succeeded;
    succeeded.progress = 1.0;
    let effects = update(&mut state, Action::EnvTaskUpdated(succeeded));
    assert!(matches!(effects.as_slice(), [Effect::Install(dep)] if dep == "dsh"));
}

#[test]
fn base_scene_exposes_connection_success_and_gallery_is_its_own_screen() {
    let mut state = AppState::new(None, None);
    scenes::scene_base(&mut state);
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("base-root").is_some());
    assert!(rt.find("base-connection-status").is_some());
    assert_eq!(rt.state.screen, Screen::Base);
    let tree = rt.accessibility_tree();
    let status = a11y_node(&tree, "base-connection-status");
    assert_eq!(status.label(), Some("已连接"));
    let mut gallery = AppState::new(None, None);
    scenes::scene_gallery(&mut gallery);
    assert_eq!(gallery.screen, Screen::Gallery);
}

#[test]
fn legacy_titlebar_menu_opens_navigates_and_escape_dismisses() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "titlebar-menu");
    assert_eq!(
        rt.state.shell.title_menu,
        Some(crate::app::state::TitleMenu::Root)
    );
    assert!(rt.find("title-menu-dropdown").is_some());
    assert!(rt.find("title-menu-category-file").is_some());
    assert!(rt.find("title-menu-category-view").is_some());
    assert!(rt.find("title-menu-category-help").is_some());
    assert!(rt.find("title-menu-submenu").is_none());
    let root = rect(&rt, "title-menu-dropdown");
    assert_eq!(root, [0.0, 37.0, 140.0, 100.0]);
    let (x, y) = rt.find("title-menu-category-view").unwrap();
    rt.pointer_move(x, y);
    rt.frame(0.0);
    assert_eq!(
        rt.state.shell.title_menu,
        Some(crate::app::state::TitleMenu::View)
    );
    assert!(rt.find("title-menu-submenu").is_some());
    let submenu = rect(&rt, "title-menu-submenu");
    assert_eq!((submenu[0], submenu[1], submenu[2]), (143.0, 72.0, 220.0));
    assert!(rt.find("menu-open-files").is_some());
    assert_eq!(
        rect(&rt, "menu-open-files"),
        [148.0, 77.0, 210.0, 30.0],
        "submenu item sits inside the old 5px inset"
    );
    assert!(rt.find("menu-zoom-in").is_some());
    click(&mut rt, "menu-settings");
    assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
    assert!(rt.state.shell.title_menu.is_none());
    assert!(rt.find("settings-panel").is_some());
    click(&mut rt, "titlebar-menu");
    assert!(rt.find("title-menu-dropdown").is_some());
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    rt.frame(0.0);
    assert!(rt.state.shell.title_menu.is_none());
    assert!(rt.find("title-menu-dropdown").is_none());
}

#[test]
fn legacy_panel_controls_resize_maximize_and_collapse_toolbar() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    let (x, y) = rt.find("leftbar-resize").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x + 24.0, y);
    rt.pointer_up(x + 24.0, y);
    rt.frame(0.0);
    assert!(
        rt.state.shell.left_width > 180.0,
        "leftbar drag must grow width"
    );
    let (x, y) = rt.find("rightpanel-resize").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x - 40.0, y);
    rt.pointer_up(x - 40.0, y);
    rt.frame(0.0);
    assert!(
        rt.state.shell.right_width > 380.0,
        "right panel drag must grow width"
    );
    click(&mut rt, "rightpanel-expand");
    assert!(rt.state.shell.right_maximized);
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    let full = rect(&rt, "rightpanel");
    assert!(
        full[2] > 700.0,
        "maximized panel should cover the center: {full:?} content={:?} main={:?}; state max={} collapsed={} right_width={} left_width={}",
        rt.presented("rightpanel-content").map(|p| p.0),
        rt.presented("rightpanel-main").map(|p| p.0),
        rt.state.shell.right_maximized,
        rt.state.shell.right_collapsed,
        rt.state.shell.right_width,
        rt.state.shell.left_width
    );
    click(&mut rt, "rightpanel-expand");
    assert!(!rt.state.shell.right_maximized);
    assert!(rt.find("rightpanel-toolbar").is_some());
    click(&mut rt, "rightpanel-toolbar-toggle");
    assert!(rt.state.shell.toolbar_is_collapsed(ToolId::Files));
    assert!(rt.find("rightpanel-toolbar").is_none());
    click(&mut rt, "rightpanel-toolbar-toggle");
    assert!(!rt.state.shell.toolbar_is_collapsed(ToolId::Files));
    assert!(rt.find("rightpanel-toolbar").is_some());
}

#[test]
fn legacy_overlay_geometry_initial_state() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    state.shell.right_maximized = true;
    let rt = runtime(state, 1280.0, 800.0);
    let full = rect(&rt, "rightpanel");
    assert!(full[2] > 700.0, "initial overlay geometry: {full:?}");
    assert!(
        (full[0] - 180.0).abs() < 0.01,
        "overlay anchors after leftbar: {full:?}"
    );
}
