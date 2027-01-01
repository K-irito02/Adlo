#![allow(clippy::field_reassign_with_default)]

use super::support::*;
use crate::app::scenes;
use crate::app::state::{AppState, SettingsGroup, TitleMenu, ToolId};
use crate::app::update::{Action, Effect, update};
use crate::features::files::FileEditor;
use crate::features::settings::about;
use crate::features::settings::model::{
    self, AboutDialogKind, LogModeKind, ResetAllPhase, ResetTarget, SettingsRow, WorkspaceListKind,
};
use crate::features::settings::search;
use crate::features::settings::shortcuts::{self, CommandGroup};
use crate::poll_state;
use adlo_protocol::{
    AppInfo, AppRuntimeInfo, FontPreferences, Language, LanguagePreference, LinkOpenMethod,
    LogLevel, LogMode, Preferences, PreferencesPatch, ThemeMode, WorkspaceFileDocument,
    WorkspaceMeta,
};

fn settings_state(online: bool) -> AppState {
    let mut state = AppState::new(
        if online {
            Some("http://127.0.0.1:9".into())
        } else {
            None
        },
        None,
    );
    scenes::scene_settings_general(&mut state);
    state
}

fn workspace_meta(id: &str, name: &str) -> WorkspaceMeta {
    WorkspaceMeta {
        id: id.into(),
        path: format!("E:/workspaces/{name}"),
        root_path: format!("E:/workspaces/{name}"),
        name: name.into(),
        created_at: 1,
        updated_at: 1,
        last_opened_at: 1,
    }
}

fn app_info_fixture() -> AppInfo {
    AppInfo {
        app_name: "Adlo".into(),
        version: "0.1.0".into(),
        runtime: AppRuntimeInfo {
            shell: "native-wasm".into(),
            os: "windows".into(),
            arch: "x86_64".into(),
            log_dir: "E:/adlo-data/logs".into(),
        },
        data_dir: "E:/adlo-data".into(),
        current_workspace: Some(workspace_meta("ws-a", "alpha")),
        preferences: Preferences::default(),
    }
}

fn patched_effect_prefs(effects: &[Effect]) -> Option<&PreferencesPatch> {
    effects.iter().find_map(|effect| match effect {
        Effect::PatchPreferences { patch, .. } => Some(patch),
        _ => None,
    })
}

#[test]
fn settings_search_results_keyboard_jump_and_history_persist() {
    // Pure index search across groups, rows and commands.
    let index = search::build_index(Language::ZhCn, &Preferences::default());
    assert!(
        search::filter_index(&index, "网络")
            .iter()
            .any(|entry| entry.result_key() == "settings-search-result-network")
    );
    let command_hits = search::filter_index(&index, "mod+n");
    assert!(
        command_hits
            .iter()
            .any(|entry| entry.anchor == "workspace.new")
    );
    assert!(search::filter_index(&index, "zzzz-no-match").is_empty());

    // UI: open search, type a row query, navigate with arrows and Enter.
    let mut state = settings_state(false);
    state.settings_search_open = true;
    let mut rt = runtime(state, 1280.0, 800.0);
    press(&mut rt, rune::Key::Text("日志".to_string()));
    assert_eq!(rt.state.settings_search.text, "日志");
    assert!(rt.find("settings-search-result-general-logLevel").is_some());
    assert!(
        rt.find("settings-search-result-general-terminalLogMode")
            .is_some()
    );
    assert_eq!(rt.state.settings_ui.search_index, 0);
    press(&mut rt, rune::Key::Down);
    assert_eq!(rt.state.settings_ui.search_index, 1);
    press(&mut rt, rune::Key::Up);
    assert_eq!(rt.state.settings_ui.search_index, 0);
    press(&mut rt, rune::Key::Enter);
    assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::General);
    assert!(!rt.state.settings_search_open);
    assert!(rt.state.settings_search.text.is_empty());
    assert_eq!(
        rt.state
            .settings_ui
            .jump
            .as_ref()
            .map(|jump| jump.anchor.as_str()),
        Some("logLevel")
    );
    assert_eq!(rt.state.settings_ui.history, vec!["日志".to_string()]);
    assert!(rt.find("settings-anchor-general-logLevel").is_some());
    rt.update(|s, tx| {
        poll_state(s, 0.0, tx);
    });
    rt.frame(0.0);
    assert!(rt.state.settings_ui.jump.is_none());
    assert_eq!(
        rt.state.settings_ui.revealed_anchor.as_deref(),
        Some("settings-anchor-general-logLevel")
    );

    // No-results state.
    let mut state = settings_state(false);
    state.settings_search_open = true;
    let mut rt = runtime(state, 1280.0, 800.0);
    press(&mut rt, rune::Key::Text("zzzz-no-match".to_string()));
    assert!(rt.find("settings-search-empty").is_some());

    // History card pick/remove/clear and persistence effects.
    let mut state = settings_state(true);
    state.settings_ui.history = vec!["日志".into(), "主题".into()];
    state.settings_search_open = true;
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("settings-search-history").is_some());
    click(&mut rt, "settings-search-history-remove-1");
    assert!(!rt.state.settings_ui.history.contains(&"主题".to_string()));
    click(&mut rt, "settings-search-history-item-0");
    assert_eq!(rt.state.settings_search.text, "日志");
    let mut state = settings_state(true);
    state.settings_ui.history = vec!["日志".into(), "主题".into()];
    state.settings_search_open = true;
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "settings-search-history-clear");
    assert!(rt.state.settings_ui.history.is_empty());
    assert!(rt.find("settings-search-history").is_none());

    let mut state = settings_state(true);
    state.settings_search = rune::TextEdit::new("log");
    let effects = update(
        &mut state,
        Action::SettingsSearchActivate {
            group: SettingsGroup::General,
            anchor: "logLevel".into(),
            is_group: false,
        },
    );
    assert_eq!(state.settings_ui.history, vec!["log".to_string()]);
    let persisted = effects.iter().find_map(|effect| match effect {
        Effect::PersistUiState(ui) => Some(ui),
        _ => None,
    });
    let persisted = persisted.expect("history change persists UI state");
    assert_eq!(
        persisted.shell.as_ref().unwrap()["settingsSearchHistory"][0],
        "log"
    );
    update(&mut state, Action::SettingsSearchHistoryPick("主题".into()));
    assert_eq!(state.settings_search.text, "主题");
    let effects = update(
        &mut state,
        Action::SettingsSearchHistoryRemove("log".into()),
    );
    assert!(state.settings_ui.history.is_empty());
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));

    // Restore history from the persisted UI state snapshot.
    let mut restored = settings_state(true);
    update(
        &mut restored,
        Action::BootstrapLoaded(crate::app::state::BootstrapData {
            health: adlo_protocol::HealthResponse {
                ok: true,
                protocol_version: adlo_protocol::PROTOCOL_VERSION,
                version: "test".into(),
                port: 1,
                data_dir: "fixture".into(),
            },
            preferences: Preferences::default(),
            env: adlo_protocol::EnvStatusResponse {
                deps: Vec::new(),
                tasks: Vec::new(),
                wizard: adlo_protocol::WizardState::default(),
            },
            ui_state: adlo_protocol::UiState {
                revision: 2,
                shell: Some(serde_json::json!({
                    "settingsSearchHistory": ["日志", "主题"]
                })),
                browser: Default::default(),
                plugins: None,
            },
        }),
    );
    assert_eq!(restored.settings_ui.history, vec!["日志", "主题"]);
}

#[test]
fn group_reset_defaults_confirmation_and_reset_all_plan_failure_rollback() {
    let state = settings_state(false);
    let mut rt = runtime(state, 1280.0, 800.0);
    // All groups at default: nav reset buttons for resettable groups are
    // present and disabled (no dialog opens), About has no reset button.
    for group in model::RESETTABLE_GROUPS {
        assert!(
            rt.find(&format!("settings-reset-group-{}", group.key()))
                .is_some(),
            "missing reset affordance for {}",
            group.key()
        );
    }
    assert!(rt.find("settings-reset-group-about").is_none());
    click(&mut rt, "settings-reset-group-general");
    assert!(rt.state.settings_ui.reset_group_pending.is_none());

    // Change a general row; reset becomes available.
    click(&mut rt, "settings-log-level-debug");
    assert_eq!(rt.state.preferences.log_level, LogLevel::Debug);
    click(&mut rt, "settings-reset-group-general");
    assert_eq!(
        rt.state.settings_ui.reset_group_pending,
        Some(SettingsGroup::General)
    );
    assert!(rt.find("settings-reset-group-dialog").is_some());
    click(&mut rt, "settings-reset-group-cancel");
    assert!(rt.state.settings_ui.reset_group_pending.is_none());
    click(&mut rt, "settings-reset-group-general");
    click(&mut rt, "settings-reset-group-confirm");
    assert_eq!(rt.state.preferences.log_level, LogLevel::Info);
    assert!(rt.state.settings_ui.reset_group_pending.is_none());
    assert!(
        rt.state
            .toasts
            .iter()
            .any(|toast| toast.text == "已恢复默认设置")
    );

    // General reset excludes language/theme personal baseline.
    let mut state = settings_state(true);
    state.preferences.theme_mode = ThemeMode::Dark;
    state.preferences.language = LanguagePreference::EnUs;
    state.theme_mode = ThemeMode::Dark;
    state.language = Language::EnUs;
    state.preferences.log_level = LogLevel::Trace;
    let effects = update(
        &mut state,
        Action::SettingsResetGroupRequested(SettingsGroup::General),
    );
    assert!(effects.is_empty());
    let effects = update(&mut state, Action::SettingsResetGroupConfirmed);
    let patch = patched_effect_prefs(&effects).expect("group reset patch effect");
    assert_eq!(patch.log_level, Some(LogLevel::Info));
    assert_eq!(patch.theme_mode, None);
    assert_eq!(patch.language, None);
    assert_eq!(state.preferences.theme_mode, ThemeMode::Dark);
    assert_eq!(state.preferences.language, LanguagePreference::EnUs);
    assert_eq!(state.language, Language::EnUs);
    assert_eq!(state.preferences.log_level, LogLevel::Info);

    // Reset-all plan order and partial failure summary + rollback.
    let mut state = settings_state(true);
    state.preferences.theme_mode = ThemeMode::Dark;
    state.preferences.language = LanguagePreference::EnUs;
    state.language = Language::EnUs;
    state.preferences.log_level = LogLevel::Debug;
    state.preferences.max_concurrent_workspaces = 9;
    state.preferences.link_open_method = LinkOpenMethod::Panel;
    state
        .preferences
        .keybinds
        .insert("settings.open".into(), "mod+k".into());
    let original = state.preferences.clone();
    let effects = update(&mut state, Action::SettingsResetAllOpen);
    assert!(effects.is_empty());
    assert!(state.settings_ui.reset_all_open);
    let effects = update(&mut state, Action::SettingsResetAllConfirm);
    let patch = patched_effect_prefs(&effects).expect("reset all patch effect");
    assert_eq!(patch.log_level, Some(LogLevel::Info));
    assert_eq!(patch.theme_mode, None);
    assert_eq!(patch.language, None);
    assert_eq!(patch.workspace_natural_order, Some(Vec::<String>::new()));
    assert!(matches!(
        state.settings_ui.reset_all_phase,
        ResetAllPhase::Running {
            target: ResetTarget::Preferences
        }
    ));
    assert_eq!(state.preferences.log_level, LogLevel::Info);
    assert_eq!(state.preferences.theme_mode, ThemeMode::Dark);
    assert_eq!(state.preferences.language, LanguagePreference::EnUs);
    // Cancel while busy is ignored.
    update(&mut state, Action::SettingsResetAllClose);
    assert!(state.settings_ui.reset_all_open);

    // Failure summary marks preferences failed, all others skipped, rolls back.
    update(&mut state, Action::PreferencesFailed("network down".into()));
    assert_eq!(state.preferences.log_level, LogLevel::Debug);
    assert_eq!(state.preferences.max_concurrent_workspaces, 9);
    assert_eq!(state.preferences.keybinds["settings.open"], "mod+k");
    match &state.settings_ui.reset_all_phase {
        ResetAllPhase::Finished(summary) => {
            assert_eq!(summary.failed, Some(ResetTarget::Preferences));
            assert_eq!(summary.error.as_deref(), Some("network down"));
            assert!(summary.done.is_empty());
            assert_eq!(
                summary.skipped,
                vec![
                    ResetTarget::Browser,
                    ResetTarget::Dsh,
                    ResetTarget::Network,
                    ResetTarget::Storage
                ]
            );
        }
        other => panic!("expected finished failure summary, got {other:?}"),
    }
    // Close while finished/idle works; completed reset summary lists skipped steps.
    update(&mut state, Action::SettingsResetAllClose);
    assert!(!state.settings_ui.reset_all_open);
    assert!(matches!(
        state.settings_ui.reset_all_phase,
        ResetAllPhase::Idle
    ));

    let _ = original;
    let mut state = settings_state(false);
    state.preferences.log_level = LogLevel::Debug;
    state.settings_ui.reset_all_open = true;
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("settings-reset-all-dialog").is_some());
    for step in model::RESET_ALL_ORDER {
        assert!(
            rt.find(&format!("settings-reset-all-step-{}", step.target.key()))
                .is_some()
        );
    }
    click(&mut rt, "settings-reset-all-cancel");
    assert!(!rt.state.settings_ui.reset_all_open);
    rt.update(|s, _| s.settings_ui.reset_all_open = true);
    rt.frame(0.0);
    click(&mut rt, "settings-reset-all-confirm");
    // Offline fixture finishes immediately (no server patch effect).
    match &rt.state.settings_ui.reset_all_phase {
        ResetAllPhase::Finished(summary) => {
            assert_eq!(summary.done, vec![ResetTarget::Preferences]);
            assert_eq!(summary.skipped.len(), 4);
        }
        other => panic!("expected summary, got {other:?}"),
    }
}

#[test]
fn general_controls_persist_fonts_and_reset_semantics() {
    for key in [
        "settings-general",
        "language-system",
        "language-zh-CN",
        "language-en-US",
        "theme-system",
        "theme-light",
        "theme-dark",
        "settings-log-level-error",
        "settings-log-level-warn",
        "settings-log-level-info",
        "settings-log-level-debug",
        "settings-log-level-trace",
        "settings-terminal-log-mode-overwrite",
        "settings-terminal-log-mode-append",
        "settings-terminal-log-mode-multi",
        "settings-debug-log-mode-overwrite",
        "settings-debug-log-mode-append",
        "settings-debug-log-mode-multi",
        "settings-general-font-ui",
        "settings-general-font-code",
        "settings-general-font-terminal",
        "settings-general-reset-font-ui",
        "settings-general-reset-font-code",
        "settings-general-reset-font-terminal",
        "settings-fonts-inactive-badge",
        "settings-log-apply-note",
        "settings-general-reset-group",
    ] {
        let state = settings_state(false);
        let rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find(key).is_some(), "general key missing: {key}");
    }

    let mut state = settings_state(true);
    update(&mut state, Action::ThemeSelected(ThemeMode::Dark));
    update(
        &mut state,
        Action::LanguagePreferenceSelected(LanguagePreference::EnUs),
    );
    let current = state.preferences.clone();
    update(
        &mut state,
        Action::PreferencesPatched {
            preferences: current,
            refresh_env: false,
        },
    );
    assert_eq!(state.theme_mode, ThemeMode::Dark);
    assert_eq!(state.language, Language::EnUs);

    let effects = update(
        &mut state,
        Action::SettingsLogLevelSelected(LogLevel::Debug),
    );
    let patch = patched_effect_prefs(&effects).expect("log level patch");
    assert_eq!(patch.log_level, Some(LogLevel::Debug));
    assert_eq!(state.preferences.log_level, LogLevel::Debug);
    assert!(state.settings_ui.preferences_rollback.is_some());
    update(&mut state, Action::PreferencesFailed("offline".into()));
    assert_eq!(state.preferences.log_level, LogLevel::Info);
    assert!(state.settings_ui.preferences_rollback.is_none());

    update(
        &mut state,
        Action::SettingsLogLevelSelected(LogLevel::Debug),
    );
    let server_prefs = state.preferences.clone();
    update(
        &mut state,
        Action::PreferencesPatched {
            preferences: server_prefs,
            refresh_env: false,
        },
    );
    assert_eq!(state.preferences.log_level, LogLevel::Debug);
    assert!(state.settings_ui.preferences_rollback.is_none());

    let effects = update(
        &mut state,
        Action::SettingsLogModeSelected {
            kind: LogModeKind::Terminal,
            mode: LogMode::Append,
        },
    );
    assert_eq!(
        patched_effect_prefs(&effects).unwrap().terminal_log_mode,
        Some(LogMode::Append)
    );
    let effects = update(
        &mut state,
        Action::SettingsLogModeSelected {
            kind: LogModeKind::Debug,
            mode: LogMode::Multi,
        },
    );
    assert_eq!(
        patched_effect_prefs(&effects).unwrap().debug_log_mode,
        Some(LogMode::Multi)
    );
    assert_eq!(state.preferences.terminal_log_mode, LogMode::Append);
    assert_eq!(state.preferences.debug_log_mode, LogMode::Multi);

    state.settings_ui.font_drafts[0] = rune::TextEdit::new("Inter");
    let effects = update(&mut state, Action::SettingsFontCommit(0));
    let patch = patched_effect_prefs(&effects).unwrap();
    assert_eq!(
        patch.fonts,
        Some(FontPreferences {
            ui_font: "Inter".into(),
            ..FontPreferences::default()
        })
    );
    assert_eq!(state.preferences.fonts.ui_font, "Inter");
    let effects = update(&mut state, Action::SettingsFontReset(0));
    let patch = patched_effect_prefs(&effects).unwrap();
    assert_eq!(patch.fonts, Some(FontPreferences::default()));
    assert_eq!(state.preferences.fonts.ui_font, "");

    let effects = update(&mut state, Action::SettingsResetRow(SettingsRow::LogLevel));
    assert_eq!(
        patched_effect_prefs(&effects).unwrap().log_level,
        Some(LogLevel::Info)
    );
    assert_eq!(state.preferences.log_level, LogLevel::Info);
    update(&mut state, Action::SettingsResetRow(SettingsRow::Theme));
    assert_eq!(state.preferences.theme_mode, ThemeMode::System);
    update(&mut state, Action::SettingsResetRow(SettingsRow::Language));
    assert_eq!(state.preferences.language, LanguagePreference::System);
    assert_eq!(
        state.language,
        LanguagePreference::System.resolve(crate::i18n::detect_system_language())
    );
}

#[test]
fn workspace_lists_validation_debounce_rollback_and_reset() {
    let mut state = settings_state(true);
    let effects = update(
        &mut state,
        Action::WorkspaceListLoaded(vec![
            workspace_meta("ws-a", "alpha"),
            workspace_meta("ws-b", "beta"),
            workspace_meta("ws-c", "gamma"),
        ]),
    );
    assert!(effects.is_empty());

    let effects = update(&mut state, Action::SettingsWorkspaceMaxChanged(99));
    assert!(effects.is_empty(), "workspace edits are debounced");
    assert_eq!(state.preferences.max_concurrent_workspaces, 20);
    assert!(state.settings_ui.workspace_pending.is_some());
    update(&mut state, Action::SettingsWorkspaceMaxChanged(0));
    assert_eq!(state.preferences.max_concurrent_workspaces, 1);
    update(&mut state, Action::SettingsWorkspaceMaxChanged(8));

    update(
        &mut state,
        Action::SettingsWorkspaceAssign {
            list: WorkspaceListKind::Priority,
            id: "ws-b".into(),
        },
    );
    update(
        &mut state,
        Action::SettingsWorkspaceAssign {
            list: WorkspaceListKind::Deferred,
            id: "ws-c".into(),
        },
    );
    update(
        &mut state,
        Action::SettingsWorkspaceAssign {
            list: WorkspaceListKind::Priority,
            id: "ws-a".into(),
        },
    );
    assert_eq!(
        state.preferences.workspace_priority_ids,
        vec!["ws-b", "ws-a"]
    );
    assert_eq!(state.preferences.workspace_deferred_ids, vec!["ws-c"]);
    update(
        &mut state,
        Action::SettingsWorkspaceMove {
            list: WorkspaceListKind::Priority,
            id: "ws-a".into(),
            up: true,
        },
    );
    assert_eq!(
        state.preferences.workspace_priority_ids,
        vec!["ws-a", "ws-b"]
    );
    update(
        &mut state,
        Action::SettingsWorkspaceRemove {
            list: WorkspaceListKind::Priority,
            id: "ws-b".into(),
        },
    );
    assert_eq!(state.preferences.workspace_priority_ids, vec!["ws-a"]);
    assert_eq!(state.preferences.workspace_natural_order, vec!["ws-b"]);

    // Flush emits the debounced patch; failure rolls back to pre-edit values.
    let effects = update(&mut state, Action::SettingsWorkspaceFlush);
    let patch = patched_effect_prefs(&effects).expect("workspace patch");
    assert_eq!(patch.max_concurrent_workspaces, Some(8));
    assert_eq!(patch.workspace_priority_ids, Some(vec!["ws-a".to_string()]));
    assert!(state.settings_ui.workspace_pending.is_none());
    assert!(state.settings_ui.workspace_inflight.is_some());
    update(&mut state, Action::PreferencesFailed("db down".into()));
    assert_eq!(state.preferences.max_concurrent_workspaces, 6);
    assert!(state.preferences.workspace_priority_ids.is_empty());
    assert!(state.preferences.workspace_deferred_ids.is_empty());
    assert!(state.preferences.workspace_natural_order.is_empty());
    assert!(state.settings_ui.workspace_inflight.is_none());
    assert!(state.settings_ui.preferences_rollback.is_none());

    // Retry success updates server-authoritative prefs.
    update(&mut state, Action::SettingsWorkspaceMaxStep(2));
    assert_eq!(state.preferences.max_concurrent_workspaces, 8);
    let effects = update(&mut state, Action::SettingsWorkspaceFlush);
    assert!(patched_effect_prefs(&effects).is_some());
    let server_prefs = state.preferences.clone();
    update(
        &mut state,
        Action::PreferencesPatched {
            preferences: server_prefs,
            refresh_env: false,
        },
    );
    assert_eq!(state.preferences.max_concurrent_workspaces, 8);
    assert!(state.settings_ui.preferences_rollback.is_none());

    // Workspace group reset restores max/priority/deferred but preserves natural order.
    state.preferences.workspace_natural_order = vec!["ws-c".into()];
    update(&mut state, Action::SettingsWorkspaceMaxChanged(12));
    update(
        &mut state,
        Action::SettingsWorkspaceAssign {
            list: WorkspaceListKind::Priority,
            id: "ws-a".into(),
        },
    );
    let natural_before_reset = state.preferences.workspace_natural_order.clone();
    update(
        &mut state,
        Action::SettingsResetGroupRequested(SettingsGroup::Workspace),
    );
    let effects = update(&mut state, Action::SettingsResetGroupConfirmed);
    let patch = patched_effect_prefs(&effects).expect("workspace reset patch");
    assert_eq!(patch.max_concurrent_workspaces, Some(6));
    assert_eq!(patch.workspace_priority_ids, Some(Vec::new()));
    assert_eq!(patch.workspace_deferred_ids, Some(Vec::new()));
    assert_eq!(patch.workspace_natural_order, None);
    assert_eq!(state.preferences.max_concurrent_workspaces, 6);
    assert!(state.preferences.workspace_priority_ids.is_empty());
    assert_eq!(
        state.preferences.workspace_natural_order,
        natural_before_reset
    );

    // UI keys and real clicks on the workspace page.
    let mut state = settings_state(false);
    update(
        &mut state,
        Action::WorkspaceListLoaded(vec![
            workspace_meta("ws-a", "alpha"),
            workspace_meta("ws-b", "beta"),
        ]),
    );
    update(
        &mut state,
        Action::OpenSettingsGroup(SettingsGroup::Workspace),
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "settings-workspace",
        "settings-workspace-reset-group",
        "settings-workspace-max-input",
        "settings-workspace-max-decrease",
        "settings-workspace-max-increase",
        "settings-workspace-priority-card",
        "settings-workspace-deferred-card",
        "settings-workspace-natural-card",
        "settings-workspace-natural-ws-a",
        "settings-workspace-natural-ws-b",
        "settings-workspace-natural-prioritize-ws-a",
        "settings-workspace-natural-defer-ws-b",
    ] {
        assert!(rt.find(key).is_some(), "workspace key missing: {key}");
    }
    click(&mut rt, "settings-workspace-max-increase");
    assert_eq!(rt.state.preferences.max_concurrent_workspaces, 7);
    assert!(rt.state.settings_ui.workspace_pending.is_some());
    click(&mut rt, "settings-workspace-natural-prioritize-ws-a");
    assert_eq!(rt.state.preferences.workspace_priority_ids, vec!["ws-a"]);
    assert!(rt.find("settings-workspace-priority-ws-a").is_some());
    // Debounced poll flushes once due.
    rt.update(|s, _| {
        if let Some(pending) = s.settings_ui.workspace_pending.as_mut() {
            pending.due = 0.0;
        }
    });
    rt.update(|s, tx| {
        poll_state(s, 0.0, tx);
    });
    rt.frame(0.0);
    assert!(rt.state.settings_ui.workspace_pending.is_none());
}

#[test]
fn shortcuts_capture_conflict_reserved_persist_reset_and_dispatch() {
    assert_eq!(shortcuts::DEFAULT_COMMANDS.len(), 22);
    assert_eq!(
        shortcuts::format_keybind("mod+shift+comma"),
        "Ctrl+Shift+Comma"
    );
    assert_eq!(
        shortcuts::signature("shift+mod+comma"),
        shortcuts::signature("mod+shift+comma")
    );
    assert!(shortcuts::is_reserved_system_keybind("mod+space"));
    assert_eq!(
        shortcuts::is_reserved_system_keybind("meta+x"),
        !cfg!(target_os = "macos")
    );
    assert!(!shortcuts::is_reserved_system_keybind("mod+alt+f"));
    let prefs = Preferences::default();
    let conflicts = shortcuts::conflicting_commands(&prefs, "view.changes", "mod+shift+e");
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].id, "view.files");
    assert!(shortcuts::keybinds_at_default(&prefs));
    assert_eq!(
        shortcuts::effective_binding(&prefs, "settings.open"),
        "mod+shift+comma"
    );

    let mut state = settings_state(true);
    update(
        &mut state,
        Action::SettingsShortcutCaptureStart("settings.open".into()),
    );
    assert!(state.settings_ui.shortcut_capture.is_some());
    update(
        &mut state,
        Action::SettingsShortcutCapturePreview("Ctrl+…".into()),
    );
    assert_eq!(
        state.settings_ui.shortcut_capture.as_ref().unwrap().preview,
        "Ctrl+…"
    );
    update(&mut state, Action::SettingsShortcutCaptureCancel);
    assert!(state.settings_ui.shortcut_capture.is_none());

    // Valid capture persists keybinds.
    update(
        &mut state,
        Action::SettingsShortcutCaptureStart("settings.open".into()),
    );
    let effects = update(
        &mut state,
        Action::SettingsShortcutCaptureKey("mod+k".into()),
    );
    let patch = patched_effect_prefs(&effects).expect("keybind patch");
    assert_eq!(
        patch
            .keybinds
            .as_ref()
            .unwrap()
            .get("settings.open")
            .map(String::as_str),
        Some("mod+k")
    );
    assert_eq!(state.preferences.keybinds["settings.open"], "mod+k");
    assert!(state.settings_ui.shortcut_capture.is_none());
    let server_prefs = state.preferences.clone();
    update(
        &mut state,
        Action::PreferencesPatched {
            preferences: server_prefs,
            refresh_env: false,
        },
    );

    // Conflict warning refuses the binding.
    update(
        &mut state,
        Action::SettingsShortcutCaptureStart("view.changes".into()),
    );
    let effects = update(
        &mut state,
        Action::SettingsShortcutCaptureKey("mod+shift+e".into()),
    );
    assert!(effects.is_empty());
    assert!(state.settings_ui.shortcut_warning.is_some());
    assert_eq!(
        shortcuts::effective_binding(&state.preferences, "view.changes"),
        "mod+shift+g"
    );
    assert_eq!(
        state.toasts.last().map(|toast| toast.kind),
        Some(crate::app::state::ToastKind::Warning)
    );

    // Reserved system/input-method combination refuses the binding.
    update(
        &mut state,
        Action::SettingsShortcutCaptureStart("view.changes".into()),
    );
    let effects = update(
        &mut state,
        Action::SettingsShortcutCaptureKey("mod+space".into()),
    );
    assert!(effects.is_empty());
    assert!(state.settings_ui.shortcut_warning.is_some());
    assert_eq!(
        shortcuts::effective_binding(&state.preferences, "view.changes"),
        "mod+shift+g"
    );

    // Clearing a binding with "none" and per-command reset.
    update(
        &mut state,
        Action::SettingsShortcutCaptureStart("view.changes".into()),
    );
    update(
        &mut state,
        Action::SettingsShortcutCaptureKey("none".into()),
    );
    assert_eq!(
        state
            .preferences
            .keybinds
            .get("view.changes")
            .map(String::as_str),
        Some("none")
    );
    assert_eq!(
        shortcuts::display_shortcut(&state.preferences, "view.changes"),
        None
    );
    update(
        &mut state,
        Action::SettingsShortcutResetOne("view.changes".into()),
    );
    assert_eq!(state.preferences.keybinds["view.changes"], "mod+shift+g");

    // Group reset restores view bindings.
    state
        .preferences
        .keybinds
        .insert("view.files".into(), "mod+alt+l".into());
    update(
        &mut state,
        Action::SettingsShortcutResetGroup(CommandGroup::View),
    );
    assert_eq!(state.preferences.keybinds["view.files"], "mod+shift+e");
    let server_prefs = state.preferences.clone();
    update(
        &mut state,
        Action::PreferencesPatched {
            preferences: server_prefs,
            refresh_env: false,
        },
    );

    // Persistence failure rolls back optimistic keybind changes.
    let before = state.preferences.keybinds.clone();
    update(
        &mut state,
        Action::SettingsShortcutCaptureStart("view.files".into()),
    );
    update(
        &mut state,
        Action::SettingsShortcutCaptureKey("mod+alt+e".into()),
    );
    assert_eq!(state.preferences.keybinds["view.files"], "mod+alt+e");
    update(&mut state, Action::PreferencesFailed("offline".into()));
    assert_eq!(state.preferences.keybinds, before);

    // Real command dispatch through the root key handler / helper.
    let mut state = settings_state(false);
    state.files.editor = Some(FileEditor::from_document(&WorkspaceFileDocument {
        path: "src/main.rs".into(),
        content: "fn main() {}".into(),
        last_modified_at: 1,
    }));
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.update(|s, tx| {
        assert!(shortcuts::dispatch_command(s, "view.changes", tx));
    });
    rt.frame(0.0);
    assert_eq!(rt.state.shell.active_tool, ToolId::Changes);
    rt.update(|s, tx| {
        assert!(shortcuts::dispatch_command(s, "settings.shortcuts", tx));
    });
    rt.frame(0.0);
    assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::Shortcuts);
    assert!(rt.find("settings-shortcuts").is_some());
    rt.update(|s, tx| {
        assert!(shortcuts::dispatch_command(s, "file.toggle-word-wrap", tx));
        assert!(shortcuts::dispatch_command(
            s,
            "file.toggle-line-numbers",
            tx
        ));
    });
    rt.frame(0.0);
    let editor = rt.state.files.editor.as_ref().unwrap();
    assert!(editor.word_wrap);
    assert!(!editor.show_line_numbers);
    rt.update(|s, tx| {
        assert!(shortcuts::dispatch_command(s, "zoom.in", tx));
    });
    rt.frame(0.0);
    assert_eq!(
        rt.state.settings_ui.last_unimplemented_shortcut.as_deref(),
        Some("zoom.in")
    );
    assert!(rt.state.toasts.last().is_some_and(|toast| {
        toast.kind == crate::app::state::ToastKind::Warning && toast.text.contains("放大")
    }));

    // Key capture UI + key event capture via root key preview.
    let mut state = settings_state(true);
    update(
        &mut state,
        Action::OpenSettingsGroup(SettingsGroup::Shortcuts),
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "settings-shortcuts",
        "settings-shortcuts-search",
        "settings-shortcuts-search-capture",
        "settings-shortcuts-group-general",
        "settings-shortcuts-group-terminal",
        "settings-shortcuts-group-navigation",
        "settings-shortcuts-group-view",
        "settings-shortcuts-group-zoom",
        "settings-shortcuts-group-file",
        "settings-shortcuts-row-settings.open",
        "settings-shortcuts-keybind-settings.open",
        "settings-shortcuts-reset-settings.open",
        "settings-shortcuts-row-workspace.new",
        "settings-shortcuts-row-terminal.search",
        "settings-shortcuts-row-terminal.split-up",
    ] {
        assert!(rt.find(key).is_some(), "shortcut key missing: {key}");
    }
    click(&mut rt, "settings-shortcuts-keybind-view.files");
    assert!(rt.state.settings_ui.shortcut_capture.is_some());
    assert!(rt.find("settings-shortcuts-capturing").is_some());
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    rt.frame(0.0);
    assert!(rt.state.settings_ui.shortcut_capture.is_none());
    click(&mut rt, "settings-shortcuts-keybind-view.files");
    rt.key(rune::KeyEvent {
        key: rune::Key::Command('k'),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    assert_eq!(rt.state.preferences.keybinds["view.files"], "mod+k");
    assert!(rt.state.settings_ui.shortcut_capture.is_none());
}

#[test]
fn about_page_renders_info_dialogs_links_and_shell_menu_wiring() {
    let mut state = settings_state(false);
    update(&mut state, Action::AppInfoLoaded(app_info_fixture()));
    update(&mut state, Action::OpenSettingsGroup(SettingsGroup::About));
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "settings-about",
        "settings-about-title",
        "settings-about-version",
        "settings-about-runtime",
        "settings-about-workspace",
        "settings-about-log-dir",
        "settings-about-data-dir",
        "settings-about-link-github",
        "settings-about-link-gitee",
        "settings-about-link-issues",
        "settings-about-license",
        "settings-about-credits",
        "settings-about-notices",
        "settings-about-copy-logs",
        "settings-about-open-logs",
        "settings-about-open-logs-note",
        "settings-about-update-note",
    ] {
        assert!(rt.find(key).is_some(), "about key missing: {key}");
    }
    assert!(rt.state.settings_ui.about_dialog.is_none());
    click(&mut rt, "settings-about-link-github");
    assert_eq!(
        rt.state.settings_ui.last_opened_url.as_deref(),
        Some(about::ABOUT_REPOSITORY_URL)
    );
    click(&mut rt, "settings-about-license");
    assert_eq!(
        rt.state.settings_ui.about_dialog,
        Some(AboutDialogKind::License)
    );
    assert!(rt.find("settings-about-dialog-license").is_some());
    assert!(rt.find("settings-about-license-text").is_some());
    click(&mut rt, "settings-about-dialog-close");
    assert!(rt.state.settings_ui.about_dialog.is_none());
    assert!(rt.find("settings-about-dialog-license").is_none());

    click(&mut rt, "settings-about-credits");
    assert!(rt.find("settings-about-dialog-credits").is_some());
    click(&mut rt, "settings-about-dialog-close");
    click(&mut rt, "settings-about-notices");
    assert!(rt.find("settings-about-dialog-notices").is_some());
    assert!(rt.find("settings-about-notices-total").is_some());
    for index in [0, 1, 2] {
        assert!(rt.find(&format!("settings-about-notice-{index}")).is_some());
    }
    click(&mut rt, "settings-about-dialog-close");
    click(&mut rt, "settings-about-copy-logs");
    assert!(
        rt.state
            .toasts
            .iter()
            .any(|toast| toast.text == "已复制日志路径")
    );

    // App info fetch/error/retry path.
    let mut state = settings_state(true);
    let effects = update(&mut state, Action::FetchAppInfoRequested);
    assert!(matches!(effects.as_slice(), [Effect::FetchAppInfo]));
    update(&mut state, Action::AppInfoFailed("offline".into()));
    assert_eq!(state.app_info_error.as_deref(), Some("offline"));
    update(&mut state, Action::OpenSettingsGroup(SettingsGroup::About));
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("settings-about-info-error").is_some());
    assert!(rt.find("settings-about-info-retry").is_some());

    // Help -> Shortcuts / License and File menu workspace entries.
    let state = settings_state(false);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "titlebar-menu");
    click(&mut rt, "title-menu-category-help");
    assert_eq!(rt.state.shell.title_menu, Some(TitleMenu::Help));
    assert!(rt.find("menu-shortcuts").is_some());
    assert!(rt.find("menu-license").is_some());
    click(&mut rt, "menu-shortcuts");
    assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::Shortcuts);
    assert!(rt.state.shell.title_menu.is_none());
    assert!(rt.find("settings-shortcuts").is_some());

    click(&mut rt, "titlebar-menu");
    click(&mut rt, "title-menu-category-help");
    click(&mut rt, "menu-license");
    assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::About);
    assert_eq!(
        rt.state.settings_ui.about_dialog,
        Some(AboutDialogKind::License)
    );
    assert!(rt.find("settings-about-dialog-license").is_some());

    click(&mut rt, "titlebar-menu");
    click(&mut rt, "title-menu-category-file");
    assert!(rt.find("menu-new-workspace").is_some());
    assert!(rt.find("menu-add-workspace").is_some());
}
