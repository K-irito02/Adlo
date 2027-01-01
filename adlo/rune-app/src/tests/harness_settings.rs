use super::support::*;
use crate::app::state::{AppState, SettingsGroup, ToastKind, ToolId};
use crate::app::update::{Action, Effect, update};
use crate::features::harness::{
    HarnessChannel, HarnessKind, HarnessMutationOutcome, HarnessPageUi, describe_harness_error,
};
use crate::features::network::{NPMJS_URL, NPMMIRROR_URL, NetworkResetKind, NetworkSourceChoice};
use adlo_protocol::{
    DownloadSourceConfig, DownloadSourceMode, DownloadSourceProxyHealth, DownloadSourceStatus,
    HarnessEffectiveSource, HarnessResolvedSources, HarnessSettingsSnapshot, HarnessSourceMode,
    HarnessSourceStatus, HarnessTaskPhase, HarnessVersionCatalog, HarnessVersionInfo,
    HarnessVersionSourceInfo, HarnessVersionStatus, HarnessVersionTask, ProxyMode,
    SourceProbeErrorKind, SourceTestResult,
};
use rune::TextEdit;

fn extract_state(rt: &mut rune::Runtime<AppState>) -> AppState {
    std::mem::replace(&mut rt.state, AppState::new(None, None))
}

fn network_status(config: DownloadSourceConfig) -> DownloadSourceStatus {
    DownloadSourceStatus {
        config,
        proxy_effective: DownloadSourceProxyHealth {
            endpoint: None,
            auto_fallback: false,
        },
    }
}

fn network_state(config: DownloadSourceConfig) -> AppState {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::Network;
    state.network.loaded = true;
    state.network.status = Some(network_status(config));
    state.network.seed_from_status();
    state
}

fn harness_source_status(kind: HarnessKind, mode: HarnessSourceMode) -> HarnessSourceStatus {
    let resolved = match mode {
        HarnessSourceMode::Auto => HarnessEffectiveSource::Host,
        HarnessSourceMode::System => HarnessEffectiveSource::System,
        HarnessSourceMode::Host => HarnessEffectiveSource::Host,
    };
    let mut config = DownloadSourceConfig {
        source_mode: DownloadSourceMode::Manual,
        npm_registry: NPMMIRROR_URL.to_string(),
        ..Default::default()
    };
    match kind {
        HarnessKind::Dsh => config.version_source = mode,
        HarnessKind::Opencode => {
            config.opencode_version_source = mode;
            config.opencode_isolated_session_db = false;
        }
    }
    HarnessSourceStatus {
        system: None,
        running: None,
        starting: false,
        version_source: HarnessVersionSourceInfo {
            mode,
            effective: resolved,
            resolved_by_mode: HarnessResolvedSources {
                auto: HarnessEffectiveSource::Host,
                system: HarnessEffectiveSource::System,
                host: HarnessEffectiveSource::Host,
            },
            host_version: Some("0.2.0".into()),
        },
        config,
        proxy_effective: match kind {
            HarnessKind::Dsh => Some(DownloadSourceProxyHealth {
                endpoint: None,
                auto_fallback: false,
            }),
            HarnessKind::Opencode => None,
        },
        isolated_session_db: match kind {
            HarnessKind::Opencode => Some(false),
            HarnessKind::Dsh => None,
        },
    }
}

fn version_status() -> HarnessVersionStatus {
    HarnessVersionStatus {
        current_selected: Some("0.2.0".into()),
        installed: vec!["0.2.0".into()],
        latest_available: Some("0.2.1".into()),
        has_update: true,
        prerelease_available: Some("0.2.2-rc.1".into()),
        has_prerelease_update: true,
        prerelease_unknown: false,
    }
}

fn version_catalog() -> HarnessVersionCatalog {
    HarnessVersionCatalog {
        stable: vec![
            HarnessVersionInfo {
                version: "0.2.1".into(),
                published_at: Some("2026-09-29T09:56:27.000Z".into()),
            },
            HarnessVersionInfo {
                version: "0.2.0".into(),
                published_at: Some("2026-08-01T00:00:00.000Z".into()),
            },
        ],
        prerelease: vec![HarnessVersionInfo {
            version: "0.2.2-rc.1".into(),
            published_at: None,
        }],
        latest_stable: Some("0.2.1".into()),
        latest_prerelease: Some("0.2.2-rc.1".into()),
    }
}

fn snapshot(kind: HarnessKind) -> HarnessSettingsSnapshot {
    HarnessSettingsSnapshot {
        source_status: Some(harness_source_status(kind, HarnessSourceMode::Auto)),
        version_status: Some(version_status()),
        catalog: Some(version_catalog()),
    }
}

fn loaded_harness_state(kind: HarnessKind) -> AppState {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = match kind {
        HarnessKind::Dsh => SettingsGroup::Dsh,
        HarnessKind::Opencode => SettingsGroup::Opencode,
    };
    let page = state.harness.page_mut(kind);
    page.source_status = Some(harness_source_status(kind, HarnessSourceMode::Auto));
    page.version.loaded = true;
    page.version.version_status = Some(version_status());
    page.version.catalog = Some(version_catalog());
    state
}

#[test]
fn network_page_renders_edits_saves_tests_and_rolls_back() {
    let config = DownloadSourceConfig::default();
    let state = network_state(config.clone());
    let mut rt = runtime(state, 1280.0, 1500.0);
    for key in [
        "settings-network",
        "settings-network-source-card",
        "settings-network-source-auto",
        "settings-network-source-npmjs",
        "settings-network-source-npmmirror",
        "settings-network-source-custom",
        "settings-network-proxy-card",
        "settings-network-proxy-auto",
        "settings-network-proxy-manual",
        "settings-network-proxy-none",
        "settings-network-test",
        "settings-network-save",
        "settings-network-reset",
        "settings-network-source-note",
        "settings-network-proxy-note",
    ] {
        assert!(rt.find(key).is_some(), "missing network key: {key}");
    }
    assert!(rt.find("settings-network-custom-url").is_none());
    click(&mut rt, "settings-network-source-custom");
    assert_eq!(rt.state.network.source_choice, NetworkSourceChoice::Custom);
    assert!(rt.find("settings-network-custom-url").is_some());
    click(&mut rt, "settings-network-proxy-manual");
    assert_eq!(rt.state.network.proxy_mode, ProxyMode::Manual);
    for key in [
        "settings-network-http-proxy",
        "settings-network-https-proxy",
        "settings-network-no-proxy",
    ] {
        assert!(rt.find(key).is_some(), "missing proxy field: {key}");
    }

    // Custom URL validation blocks save and surfaces an inline error.
    let mut state = network_state(config.clone());
    state.network.source_choice = NetworkSourceChoice::Custom;
    state.network.custom_url = TextEdit::new("ftp://bad");
    let effects = update(&mut state, Action::NetworkSave);
    assert!(effects.is_empty());
    assert!(state.network.save_error.is_some());
    assert!(!state.network.saving);

    // Valid edit produces a dirty save with the full transformed config.
    let mut state = network_state(config.clone());
    state.network.source_choice = NetworkSourceChoice::Custom;
    state.network.custom_url = TextEdit::new("https://registry.example.test");
    state.network.proxy_mode = ProxyMode::Manual;
    state.network.http_proxy = TextEdit::new("http://127.0.0.1:7890");
    state.network.https_proxy = TextEdit::new("http://127.0.0.1:7891");
    state.network.no_proxy = TextEdit::new("localhost\n.internal");
    assert!(state.network.is_dirty());
    let effects = update(&mut state, Action::NetworkSave);
    let config = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::SaveDownloadSourceConfig(config) => Some(config.clone()),
            _ => None,
        })
        .expect("save must dispatch real effect");
    assert_eq!(config.source_mode, DownloadSourceMode::Manual);
    assert_eq!(config.npm_registry, "https://registry.example.test");
    assert_eq!(config.proxy.mode, ProxyMode::Manual);
    assert_eq!(
        config.proxy.http_proxy.as_deref(),
        Some("http://127.0.0.1:7890")
    );
    assert_eq!(
        config.proxy.https_proxy.as_deref(),
        Some("http://127.0.0.1:7891")
    );
    assert_eq!(
        config.proxy.no_proxy.as_deref(),
        Some("localhost\n.internal")
    );
    assert_eq!(config.version_source, HarnessSourceMode::Auto);
    assert!(state.network.saving);
    assert!(state.network.save_error.is_none());

    // Failure rolls the draft back to the last saved config and clears busy.
    update(&mut state, Action::NetworkSaveFailed("save failed".into()));
    assert!(!state.network.saving);
    assert_eq!(state.network.source_choice, NetworkSourceChoice::Auto);
    assert_eq!(state.network.proxy_mode, ProxyMode::Auto);
    assert_eq!(state.network.save_error.as_deref(), Some("save failed"));
    assert!(
        state
            .toasts
            .iter()
            .any(|toast| toast.kind == ToastKind::Error)
    );

    // Save success replaces the authoritative status and draft.
    state.network.source_choice = NetworkSourceChoice::Npmmirror;
    assert!(
        update(&mut state, Action::NetworkSave)
            .iter()
            .any(|effect| matches!(effect, Effect::SaveDownloadSourceConfig(_)))
    );
    let saved = DownloadSourceConfig {
        source_mode: DownloadSourceMode::Manual,
        npm_registry: NPMMIRROR_URL.into(),
        ..Default::default()
    };
    update(
        &mut state,
        Action::NetworkConfigSaved(network_status(saved)),
    );
    assert!(!state.network.saving);
    assert!(state.network.pending_save.is_none());
    assert!(!state.network.is_dirty());
    assert_eq!(state.network.source_choice, NetworkSourceChoice::Npmmirror);

    // Connection test dispatches the derived URL and reports latency/errors.
    state.network.source_choice = NetworkSourceChoice::Custom;
    state.network.custom_url = TextEdit::new("http://127.0.0.1:1234/");
    let effects = update(&mut state, Action::NetworkTestConnection);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TestDownloadSource { url }] if url == "http://127.0.0.1:1234/"
    ));
    assert!(state.network.testing);
    update(
        &mut state,
        Action::NetworkTestLoaded(SourceTestResult {
            reachable: true,
            latency_ms: Some(37),
            ..Default::default()
        }),
    );
    assert!(!state.network.testing);
    let result = state.network.test_result.as_ref().unwrap();
    assert!(result.reachable);
    assert_eq!(result.latency_ms, Some(37));
    update(
        &mut state,
        Action::NetworkTestLoaded(SourceTestResult {
            reachable: false,
            error_kind: Some(SourceProbeErrorKind::ProxyUnreachable),
            proxy: Some("http://127.0.0.1:9".into()),
            ..Default::default()
        }),
    );
    let rendered = crate::features::network::describe_test_result(
        state.language,
        state.network.test_result.as_ref().unwrap(),
    );
    assert!(rendered.contains("http://127.0.0.1:9"));
    update(
        &mut state,
        Action::NetworkTestFailed("request failed".into()),
    );
    assert_eq!(state.network.test_error.as_deref(), Some("request failed"));
    assert!(state.network.test_result.is_none());

    // Reset block dispatches defaults and failure rolls back previous draft.
    let manual = DownloadSourceConfig {
        source_mode: DownloadSourceMode::Manual,
        npm_registry: "https://custom.example".into(),
        ..Default::default()
    };
    let mut state = network_state(manual);
    state.network.source_choice = NetworkSourceChoice::Custom;
    state.network.custom_url = TextEdit::new("https://custom.example");
    let effects = update(&mut state, Action::NetworkReset(NetworkResetKind::All));
    let config = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::SaveDownloadSourceConfig(config) => Some(config.clone()),
            _ => None,
        })
        .expect("reset must save defaults");
    assert_eq!(config.source_mode, DownloadSourceMode::Auto);
    assert_eq!(config.npm_registry, NPMJS_URL);
    assert_eq!(config.proxy.mode, ProxyMode::Auto);
    assert_eq!(state.network.source_choice, NetworkSourceChoice::Auto);
    update(&mut state, Action::NetworkSaveFailed("reset failed".into()));
    assert_eq!(state.network.source_choice, NetworkSourceChoice::Custom);
    assert_eq!(state.network.custom_url.text, "https://custom.example");
}

#[test]
fn network_status_lazy_loads_with_generation_and_preserves_dirty_draft() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::General;
    let effects = update(&mut state, Action::SelectGroup(SettingsGroup::Network));
    let generation = state.network.load_generation;
    assert!(state.network.loading);
    assert!(effects.iter().any(
        |effect| matches!(effect, Effect::FetchDownloadSourceStatus { generation: g } if *g == generation)
    ));
    // Stale load is ignored.
    update(
        &mut state,
        Action::NetworkStatusLoaded {
            status: network_status(DownloadSourceConfig::default()),
            generation: generation.wrapping_sub(1),
        },
    );
    assert!(state.network.status.is_none());
    let config = DownloadSourceConfig {
        source_mode: DownloadSourceMode::Manual,
        npm_registry: NPMMIRROR_URL.into(),
        ..Default::default()
    };
    update(
        &mut state,
        Action::NetworkStatusLoaded {
            status: network_status(config.clone()),
            generation,
        },
    );
    assert!(state.network.loaded && !state.network.loading);
    assert_eq!(state.network.source_choice, NetworkSourceChoice::Npmmirror);
    // A manual edit survives a background refresh.
    state.network.source_choice = NetworkSourceChoice::Custom;
    state.network.custom_url = TextEdit::new("https://keep.example");
    state.network.loaded = false;
    let effects = update(&mut state, Action::NetworkRefresh);
    let generation = state.network.load_generation;
    assert!(matches!(
        effects.as_slice(),
        [Effect::FetchDownloadSourceStatus { generation: g }] if *g == generation
    ));
    update(
        &mut state,
        Action::NetworkStatusLoaded {
            status: network_status(config),
            generation,
        },
    );
    assert_eq!(state.network.source_choice, NetworkSourceChoice::Custom);
    assert_eq!(state.network.custom_url.text, "https://keep.example");
}

#[test]
fn dsh_page_renders_rows_menu_confirm_and_navigates_to_network() {
    let mut state = loaded_harness_state(HarnessKind::Dsh);
    // Set a pending source mode so the confirm row is rendered too.
    state.harness.dsh.version.pending_source_mode = Some(HarnessSourceMode::System);
    let page_key = "settings-dsh";
    let mut rt = runtime(state, 1280.0, 1900.0);
    assert!(rt.find(page_key).is_some());
    for key in [
        "settings-dsh-title",
        "settings-dsh-reset",
        "settings-dsh-refresh",
        "settings-dsh-source-card",
        "settings-dsh-source-auto",
        "settings-dsh-source-system",
        "settings-dsh-source-host",
        "settings-dsh-source-confirm",
        "settings-dsh-source-cancel",
        "settings-dsh-source-confirm-message",
        "settings-dsh-source-resolved",
        "settings-dsh-current-row",
        "settings-dsh-current-version",
        "settings-dsh-update-row",
        "settings-dsh-update-status",
        "settings-dsh-check-update",
        "settings-dsh-update",
        "settings-dsh-stable-row",
        "settings-dsh-stable-picker",
        "settings-dsh-prerelease-row",
        "settings-dsh-prerelease-picker",
        "dsh-runtime-card",
        "dsh-runtime-status",
        "dsh-runtime-restart",
        "settings-dsh-source-summary-card",
        "settings-dsh-source-summary",
        "settings-dsh-source-summary-modify",
        "settings-dsh-official-links",
        "settings-dsh-link-site",
        "settings-dsh-link-npm",
        "settings-dsh-link-github",
    ] {
        assert!(rt.find(key).is_some(), "missing dsh key: {key}");
    }
    // Restart opens the shared confirmation dialog instead of restarting directly.
    click(&mut rt, "dsh-runtime-restart");
    assert!(rt.state.dsh.restart_confirm_open);
    assert!(rt.find("dsh-restart-confirm-dialog").is_some());
    click(&mut rt, "dsh-restart-cancel");
    assert!(!rt.state.dsh.restart_confirm_open);
    assert!(rt.find("dsh-restart-confirm-dialog").is_none());
    // Cancel pending source mode via the visible action.
    click(&mut rt, "settings-dsh-source-cancel");
    assert!(rt.state.harness.dsh.version.pending_source_mode.is_none());
    assert!(rt.find("settings-dsh-source-confirm").is_none());

    // Selecting a source mode only opens the confirm step (no effect yet).
    click(&mut rt, "settings-dsh-source-system");
    assert_eq!(
        rt.state.harness.dsh.version.pending_source_mode,
        Some(HarnessSourceMode::System)
    );
    assert!(rt.find("settings-dsh-source-confirm").is_some());

    // Stable channel defaults to the current installed version.
    assert!(rt.find("settings-dsh-stable-uninstall").is_some());
    assert!(rt.find("settings-dsh-stable-reinstall").is_some());
    assert!(rt.find("settings-dsh-stable-badge-current").is_some());
    // Picker menu lists catalog versions; picking a non-installed one offers install.
    click(&mut rt, "settings-dsh-stable-picker");
    assert_eq!(
        rt.state.harness.dsh.version.open_channel,
        Some(HarnessChannel::Stable)
    );
    assert!(rt.find("settings-dsh-stable-menu").is_some());
    assert!(rt.find("settings-dsh-stable-option-0.2.1").is_some());
    assert!(rt.find("settings-dsh-stable-option-0.2.0").is_some());
    click(&mut rt, "settings-dsh-stable-option-0.2.1");
    assert_eq!(
        rt.state.harness.dsh.version.stable_choice.as_deref(),
        Some("0.2.1")
    );
    assert!(rt.state.harness.dsh.version.open_channel.is_none());
    assert!(rt.find("settings-dsh-stable-install").is_some());
    assert!(rt.find("settings-dsh-stable-uninstall").is_none());
    click(&mut rt, "settings-dsh-stable-picker");
    click(&mut rt, "settings-dsh-stable-option-0.2.0");
    assert!(rt.find("settings-dsh-stable-uninstall").is_some());
    assert!(rt.find("settings-dsh-stable-reinstall").is_some());
    assert!(rt.find("settings-dsh-stable-badge-current").is_some());
    assert!(rt.find("settings-dsh-stable-switch").is_none());

    // Navigation to the Network group via the source summary card.
    click(&mut rt, "settings-dsh-source-summary-modify");
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::Network);
    assert!(rt.find("settings-network").is_some());
}

#[test]
fn opencode_page_renders_isolated_toggle_and_handles_reset_and_errors() {
    let mut state = loaded_harness_state(HarnessKind::Opencode);
    let mut rt = runtime(state, 1280.0, 1900.0);
    for key in [
        "settings-opencode",
        "settings-opencode-title",
        "settings-opencode-reset",
        "settings-opencode-refresh",
        "settings-opencode-source-card",
        "settings-opencode-current-row",
        "settings-opencode-update-row",
        "settings-opencode-stable-row",
        "settings-opencode-prerelease-row",
        "settings-opencode-isolated-db",
        "settings-opencode-source-summary-card",
        "settings-opencode-source-summary-modify",
        "settings-opencode-official-links",
        "settings-opencode-link-github",
    ] {
        assert!(rt.find(key).is_some(), "missing opencode key: {key}");
    }
    assert!(rt.find("settings-opencode-runtime-card").is_none());
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "settings-opencode-isolated-db").toggled(),
        Some(rune::a11y::Toggled::False)
    );

    // Isolated session DB toggle dispatches a real effect, optimistic value,
    // and rolls back on failure.
    state = extract_state(&mut rt);
    let effects = update(
        &mut state,
        Action::HarnessSetIsolatedSessionDb { enabled: true },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::SetHarnessIsolatedSessionDb { enabled: true }]
    ));
    assert_eq!(state.harness.opencode.isolated_pending, Some(true));
    assert!(state.harness.opencode.isolated_enabled());
    let mut rt = runtime(state, 1280.0, 1900.0);
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "settings-opencode-isolated-db").toggled(),
        Some(rune::a11y::Toggled::True)
    );
    // Second toggle while pending is ignored.
    state = extract_state(&mut rt);
    assert!(
        update(
            &mut state,
            Action::HarnessSetIsolatedSessionDb { enabled: false }
        )
        .is_empty()
    );
    update(
        &mut state,
        Action::HarnessIsolatedFailed {
            message: "boom".into(),
        },
    );
    assert!(state.harness.opencode.isolated_pending.is_none());
    assert!(!state.harness.opencode.isolated_enabled());
    assert!(
        state
            .harness
            .opencode
            .version
            .row_error("isolated")
            .is_some()
    );
    update(&mut state, Action::HarnessIsolatedSaved { enabled: true });
    assert!(state.harness.opencode.isolated_enabled());
    assert!(state.harness.opencode.isolated_pending.is_none());

    // OpenCode group reset optimistically sets source auto + isolated false
    // and restores both when the server call fails.
    let mut page = HarnessPageUi {
        source_status: Some(harness_source_status(
            HarnessKind::Opencode,
            HarnessSourceMode::Host,
        )),
        ..Default::default()
    };
    page.source_status.as_mut().unwrap().isolated_session_db = Some(true);
    state.harness.opencode = page;
    let effects = update(
        &mut state,
        Action::HarnessGroupReset {
            kind: HarnessKind::Opencode,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::HarnessGroupReset {
            kind: HarnessKind::Opencode
        }]
    ));
    assert!(state.harness.opencode.version.group_reset_busy);
    assert_eq!(
        state.harness.opencode.source_mode(),
        HarnessSourceMode::Auto
    );
    assert!(!state.harness.opencode.isolated_enabled());
    update(
        &mut state,
        Action::HarnessGroupResetFailed {
            kind: HarnessKind::Opencode,
            message: "save failed".into(),
        },
    );
    assert!(!state.harness.opencode.version.group_reset_busy);
    assert_eq!(
        state.harness.opencode.source_mode(),
        HarnessSourceMode::Host
    );
    assert!(state.harness.opencode.isolated_enabled());
    assert!(state.harness.opencode.version.row_error("group").is_some());
    // Success path clears busy and toast.
    update(
        &mut state,
        Action::HarnessGroupReset {
            kind: HarnessKind::Opencode,
        },
    );
    update(
        &mut state,
        Action::HarnessGroupResetDone {
            kind: HarnessKind::Opencode,
        },
    );
    assert!(!state.harness.opencode.version.group_reset_busy);
    assert_eq!(
        state.harness.opencode.source_mode(),
        HarnessSourceMode::Auto
    );
    assert!(
        state
            .toasts
            .iter()
            .any(|toast| toast.kind == ToastKind::Success)
    );
}

#[test]
fn harness_version_actions_dispatch_effects_and_handle_tasks_and_errors() {
    let mut state = loaded_harness_state(HarnessKind::Dsh);
    // Install latest candidate.
    let effects = update(
        &mut state,
        Action::HarnessInstallVersion {
            kind: HarnessKind::Dsh,
            version: "0.2.1".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::HarnessInstallVersion { kind: HarnessKind::Dsh, version, select: true }] if version == "0.2.1"
    ));
    assert!(state.harness.dsh.version.busy());
    assert_eq!(
        state.harness.dsh.version.pending,
        Some(crate::features::harness::HarnessPendingAction::Install)
    );
    // Busy blocks duplicate mutations.
    assert!(
        update(
            &mut state,
            Action::HarnessInstallVersion {
                kind: HarnessKind::Dsh,
                version: "0.2.0".into(),
            }
        )
        .is_empty()
    );
    assert!(
        update(
            &mut state,
            Action::HarnessUpdate {
                kind: HarnessKind::Dsh
            }
        )
        .is_empty()
    );
    // Task polling + phases/percent/cancel.
    update(
        &mut state,
        Action::HarnessTaskLoaded {
            kind: HarnessKind::Dsh,
            task: Some(HarnessVersionTask {
                kind: "dsh-install".into(),
                version: "0.2.1".into(),
                phase: HarnessTaskPhase::Installing,
                percent: Some(40),
                done: 2,
                total: 5,
                cancellable: true,
                error: None,
            }),
        },
    );
    let effects = update(
        &mut state,
        Action::HarnessTaskPoll {
            kind: HarnessKind::Dsh,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::FetchHarnessVersionTask {
            kind: HarnessKind::Dsh
        }]
    ));
    let effects = update(
        &mut state,
        Action::HarnessCancelTask {
            kind: HarnessKind::Dsh,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::HarnessCancelTask {
            kind: HarnessKind::Dsh
        }]
    ));
    update(
        &mut state,
        Action::HarnessCancelAcknowledged {
            kind: HarnessKind::Dsh,
        },
    );
    // Render task progress block while task + pending are active.
    let rt_state = state;
    let mut rt = runtime(rt_state, 1280.0, 1900.0);
    for key in [
        "settings-dsh-task",
        "settings-dsh-task-phase",
        "settings-dsh-task-percent",
        "settings-dsh-task-count",
        "settings-dsh-cancel-task",
    ] {
        assert!(rt.find(key).is_some(), "missing task key: {key}");
    }
    state = extract_state(&mut rt);

    // Failure maps to inline row error and clears busy/task.
    update(
        &mut state,
        Action::HarnessMutationFailed {
            kind: HarnessKind::Dsh,
            outcome: HarnessMutationOutcome::Install,
            row: "0.2.1".into(),
            message: "network error: unreachable".into(),
        },
    );
    assert!(!state.harness.dsh.version.busy());
    assert!(state.harness.dsh.version.task.is_none());
    let row_error = state
        .harness
        .dsh
        .version
        .row_error("0.2.1")
        .cloned()
        .expect("row error");
    assert_eq!(
        row_error,
        describe_harness_error(state.language, "network error: unreachable")
    );
    assert!(describe_harness_error(state.language, "network error").contains("网络"));

    // Success triggers a refresh and clears pending.
    update(
        &mut state,
        Action::HarnessInstallVersion {
            kind: HarnessKind::Dsh,
            version: "0.2.1".into(),
        },
    );
    let effects = update(
        &mut state,
        Action::HarnessMutationSucceeded {
            kind: HarnessKind::Dsh,
            outcome: HarnessMutationOutcome::Install,
            version: Some("0.2.1".into()),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::FetchHarnessSnapshot { kind: HarnessKind::Dsh, generation }] if *generation == state.harness.dsh.version.load_generation
    ));
    assert!(!state.harness.dsh.version.busy());

    // Update / revert / uninstall / reinstall effects.
    let effects = update(
        &mut state,
        Action::HarnessUpdate {
            kind: HarnessKind::Dsh,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::HarnessUpdate {
            kind: HarnessKind::Dsh
        }]
    ));
    update(
        &mut state,
        Action::HarnessMutationSucceeded {
            kind: HarnessKind::Dsh,
            outcome: HarnessMutationOutcome::Update,
            version: Some("0.2.1".into()),
        },
    );
    let effects = update(
        &mut state,
        Action::HarnessSwitchVersion {
            kind: HarnessKind::Dsh,
            version: "0.2.0".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::HarnessRevertVersion { kind: HarnessKind::Dsh, version }] if version == "0.2.0"
    ));
    update(
        &mut state,
        Action::HarnessMutationFailed {
            kind: HarnessKind::Dsh,
            outcome: HarnessMutationOutcome::Revert,
            row: "0.2.0".into(),
            message: "not found".into(),
        },
    );
    // Current version uninstall requires a second click.
    assert!(
        update(
            &mut state,
            Action::HarnessUninstallVersion {
                kind: HarnessKind::Dsh,
                version: "0.2.0".into(),
            }
        )
        .is_empty()
    );
    assert_eq!(
        state.harness.dsh.version.uninstall_armed.as_deref(),
        Some("0.2.0")
    );
    let effects = update(
        &mut state,
        Action::HarnessUninstallVersion {
            kind: HarnessKind::Dsh,
            version: "0.2.0".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::HarnessUninstallVersion { kind: HarnessKind::Dsh, version }] if version == "0.2.0"
    ));
    update(
        &mut state,
        Action::HarnessMutationSucceeded {
            kind: HarnessKind::Dsh,
            outcome: HarnessMutationOutcome::Uninstall,
            version: Some("0.2.0".into()),
        },
    );
    // Non-current uninstall is immediate.
    let effects = update(
        &mut state,
        Action::HarnessUninstallVersion {
            kind: HarnessKind::Dsh,
            version: "0.2.1".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::HarnessUninstallVersion { version, .. }] if version == "0.2.1"
    ));
    update(
        &mut state,
        Action::HarnessMutationSucceeded {
            kind: HarnessKind::Dsh,
            outcome: HarnessMutationOutcome::Uninstall,
            version: Some("0.2.1".into()),
        },
    );
    // Reinstall current -> /reinstall; non-current -> install select=false.
    let effects = update(
        &mut state,
        Action::HarnessReinstallVersion {
            kind: HarnessKind::Dsh,
            version: "0.2.0".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::HarnessReinstallVersion { kind: HarnessKind::Dsh, version }] if version == "0.2.0"
    ));
    update(
        &mut state,
        Action::HarnessMutationSucceeded {
            kind: HarnessKind::Dsh,
            outcome: HarnessMutationOutcome::Reinstall,
            version: Some("0.2.0".into()),
        },
    );
    let effects = update(
        &mut state,
        Action::HarnessReinstallVersion {
            kind: HarnessKind::Dsh,
            version: "0.2.1".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::HarnessInstallVersion { kind: HarnessKind::Dsh, version, select: false }] if version == "0.2.1"
    ));
    update(
        &mut state,
        Action::HarnessMutationFailed {
            kind: HarnessKind::Dsh,
            outcome: HarnessMutationOutcome::Reinstall,
            row: "0.2.1".into(),
            message: "Cancelled: user".into(),
        },
    );
    assert!(
        state
            .toasts
            .iter()
            .any(|toast| toast.kind == ToastKind::Warning)
    );

    // DSH group reset: optimistically auto, rollback on failure, refresh.
    let mut page = state.harness.dsh.clone();
    page.version.row_errors.clear();
    page.source_status = Some(harness_source_status(
        HarnessKind::Dsh,
        HarnessSourceMode::Host,
    ));
    state.harness.dsh = page;
    let effects = update(
        &mut state,
        Action::HarnessGroupReset {
            kind: HarnessKind::Dsh,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::HarnessGroupReset {
            kind: HarnessKind::Dsh
        }]
    ));
    assert_eq!(state.harness.dsh.source_mode(), HarnessSourceMode::Auto);
    update(
        &mut state,
        Action::HarnessGroupResetFailed {
            kind: HarnessKind::Dsh,
            message: "io error".into(),
        },
    );
    assert_eq!(state.harness.dsh.source_mode(), HarnessSourceMode::Host);
    assert!(state.harness.dsh.version.row_error("group").is_some());
}

#[test]
fn harness_snapshot_lazy_load_generation_and_source_mode_confirm() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    state.shell.active_tool = ToolId::Settings;
    let effects = update(&mut state, Action::SelectGroup(SettingsGroup::Dsh));
    let generation = state.harness.dsh.version.load_generation;
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::FetchHarnessSnapshot { kind: HarnessKind::Dsh, generation: g } if *g == generation
    )));
    // Stale snapshot is ignored.
    update(
        &mut state,
        Action::HarnessSnapshotLoaded {
            kind: HarnessKind::Dsh,
            generation: generation.wrapping_sub(1),
            snapshot: snapshot(HarnessKind::Dsh),
        },
    );
    assert!(state.harness.dsh.version.version_status.is_none());
    update(
        &mut state,
        Action::HarnessSnapshotLoaded {
            kind: HarnessKind::Dsh,
            generation,
            snapshot: snapshot(HarnessKind::Dsh),
        },
    );
    assert!(!state.harness.dsh.version.loading);
    assert!(state.harness.dsh.version.loaded);
    assert!(state.harness.dsh.source_status.is_some());

    // Source mode confirm dispatches the version-source route effect.
    update(
        &mut state,
        Action::HarnessSourceModeRequested {
            kind: HarnessKind::Dsh,
            mode: HarnessSourceMode::System,
        },
    );
    assert_eq!(
        state.harness.dsh.version.pending_source_mode,
        Some(HarnessSourceMode::System)
    );
    let effects = update(
        &mut state,
        Action::HarnessSourceModeConfirm {
            kind: HarnessKind::Dsh,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::SetHarnessVersionSource {
            kind: HarnessKind::Dsh,
            mode: HarnessSourceMode::System
        }]
    ));
    assert!(state.harness.dsh.version.source_saving);
    update(
        &mut state,
        Action::HarnessSourceModeSaved {
            kind: HarnessKind::Dsh,
            mode: HarnessSourceMode::System,
        },
    );
    assert!(!state.harness.dsh.version.source_saving);
    assert_eq!(state.harness.dsh.source_mode(), HarnessSourceMode::System);
    assert_eq!(
        state.harness.dsh.effective_source(),
        HarnessEffectiveSource::System
    );

    // Failure localizes and stores an inline error; offline is truthful.
    update(
        &mut state,
        Action::HarnessSourceModeFailed {
            kind: HarnessKind::Dsh,
            message: "unavailable".into(),
        },
    );
    assert!(state.harness.dsh.version.row_error("source").is_some());
    let mut offline = AppState::new(None, None);
    offline.harness = state.harness.clone();
    let effects = update(
        &mut offline,
        Action::HarnessInstallVersion {
            kind: HarnessKind::Dsh,
            version: "0.2.1".into(),
        },
    );
    assert!(effects.is_empty());
    assert!(offline.harness.dsh.version.row_error("0.2.1").is_some());
    assert!(
        offline
            .toasts
            .iter()
            .any(|toast| toast.kind == ToastKind::Error)
    );
    let effects = update(
        &mut offline,
        Action::HarnessRefresh {
            kind: HarnessKind::Dsh,
        },
    );
    assert!(effects.is_empty());
    assert!(offline.harness.dsh.version.error.is_some());
}

#[test]
fn harness_error_and_snapshot_unavailable_states_render_truthfully() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::Dsh;
    state.harness.dsh.version.loaded = true;
    state.harness.dsh.version.version_failed = true;
    state.harness.dsh.version.source_failed = true;
    let rt = runtime(state, 1280.0, 1600.0);
    for key in [
        "settings-dsh-version-error",
        "settings-dsh-source-summary-unavailable",
    ] {
        assert!(rt.find(key).is_some(), "missing unavailable key: {key}");
    }
    assert!(rt.find("dsh-runtime-card").is_some());
    assert!(rt.find("dsh-runtime-status").is_some());
    // Snapshot failure surfaces retry/error card.
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::Opencode;
    let effects = update(
        &mut state,
        Action::HarnessRefresh {
            kind: HarnessKind::Opencode,
        },
    );
    let generation = state.harness.opencode.version.load_generation;
    assert!(matches!(
        effects.as_slice(),
        [Effect::FetchHarnessSnapshot { kind: HarnessKind::Opencode, generation: g }] if *g == generation
    ));
    update(
        &mut state,
        Action::HarnessSnapshotFailed {
            kind: HarnessKind::Opencode,
            generation,
            message: "server is not configured".into(),
        },
    );
    let rt = runtime(state, 1280.0, 1000.0);
    assert!(rt.find("settings-opencode-error").is_some());
    assert!(rt.find("settings-opencode-retry").is_some());
}
