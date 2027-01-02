use super::support::*;
use crate::app::scenes;
use crate::app::state::{AppState, CenterTabKind, SettingsGroup, ToastKind, ToolId};
use crate::app::update::{Action, Effect, update};
use crate::features::harness::{HarnessKind, HarnessPendingAction};
use adlo_protocol::{
    DownloadSourceConfig, DshOpenResponse, DshOpenStatus, DshPortOccupant, DshPortOccupiedInfo,
    DshRestartResponse, DshRunningResponse, HarnessEffectiveSource, HarnessResolvedSources,
    HarnessRunningInfo, HarnessSettingsSnapshot, HarnessSourceMode, HarnessSourceStatus,
    HarnessVersionCatalog, HarnessVersionInfo, HarnessVersionSourceInfo, HarnessVersionStatus,
};

const BASE: &str = "http://127.0.0.1:9";

fn shell_state(base: Option<&str>) -> AppState {
    let mut state = AppState::new(base.map(str::to_string), None);
    scenes::scene_shell(&mut state);
    state
}

fn extract_state(rt: &mut rune::Runtime<AppState>) -> AppState {
    std::mem::replace(&mut rt.state, AppState::new(None, None))
}

fn source_status(
    effective: HarnessEffectiveSource,
    mode: HarnessSourceMode,
) -> HarnessSourceStatus {
    let config = DownloadSourceConfig {
        version_source: mode,
        ..Default::default()
    };
    HarnessSourceStatus {
        system: None,
        running: None,
        starting: false,
        version_source: HarnessVersionSourceInfo {
            mode,
            effective,
            resolved_by_mode: HarnessResolvedSources {
                auto: effective,
                system: HarnessEffectiveSource::None,
                host: HarnessEffectiveSource::None,
            },
            host_version: Some("0.2.0".into()),
        },
        config,
        proxy_effective: None,
        isolated_session_db: None,
    }
}

fn running_info(url: &str) -> HarnessRunningInfo {
    HarnessRunningInfo {
        url: url.to_string(),
        port: 3080,
        managed: true,
        version: Some("0.2.0".into()),
        source: "host".into(),
    }
}

fn occupant(pid: u32, name: &str, cmdline: &str, is_dsh: bool) -> DshPortOccupant {
    DshPortOccupant {
        pid,
        name: name.into(),
        cmdline: cmdline.into(),
        is_dsh,
    }
}

fn loaded_dsh_state() -> AppState {
    let mut state = AppState::new(Some(BASE.into()), None);
    state.shell.active_tool = ToolId::Settings;
    state.shell.settings_group = SettingsGroup::Dsh;
    let page = state.harness.page_mut(HarnessKind::Dsh);
    page.source_status = Some(source_status(
        HarnessEffectiveSource::Host,
        HarnessSourceMode::Auto,
    ));
    page.version.loaded = true;
    page.version.version_status = Some(HarnessVersionStatus {
        current_selected: Some("0.2.0".into()),
        installed: vec!["0.2.0".into()],
        latest_available: Some("0.2.0".into()),
        has_update: false,
        prerelease_available: None,
        has_prerelease_update: false,
        prerelease_unknown: false,
    });
    page.version.catalog = Some(HarnessVersionCatalog {
        stable: vec![HarnessVersionInfo {
            version: "0.2.0".into(),
            published_at: None,
        }],
        prerelease: Vec::new(),
        latest_stable: Some("0.2.0".into()),
        latest_prerelease: None,
    });
    state
}

#[test]
fn launcher_dsh_open_dispatches_effect_and_opened_opens_center_browser_tab() {
    let state = shell_state(Some(BASE));
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "entry-open-dsh",
        "entry-dsh-restart",
        "center-entry-dsh-status",
    ] {
        assert!(rt.find(key).is_some(), "missing launcher key: {key}");
    }
    let tree = rt.accessibility_tree();
    assert!(!a11y_node(&tree, "entry-open-dsh").is_disabled());
    assert!(!a11y_node(&tree, "entry-dsh-restart").is_disabled());

    click(&mut rt, "entry-open-dsh");
    assert!(rt.state.dsh.opening);
    assert_eq!(rt.state.dsh.open_generation, 1);

    let mut state = extract_state(&mut rt);
    let stale = update(
        &mut state,
        Action::DshOpenLoaded {
            generation: 99,
            response: DshOpenResponse {
                status: DshOpenStatus::Opened,
                url: Some("http://127.0.0.1:3080/?token=stale".into()),
                occupant: None,
            },
        },
    );
    assert!(stale.is_empty());
    assert!(state.dsh.opening);

    let url = "http://127.0.0.1:3080/?token=abc123";
    let effects = update(
        &mut state,
        Action::DshOpenLoaded {
            generation: 1,
            response: DshOpenResponse {
                status: DshOpenStatus::Opened,
                url: Some(url.into()),
                occupant: None,
            },
        },
    );
    assert!(!state.dsh.opening);
    assert_eq!(state.dsh.last_url.as_deref(), Some(url));
    let running = state.dsh.running.as_ref().expect("running after open");
    assert_eq!(running.url, url);
    assert_eq!(running.port, 3080);
    assert!(running.managed);
    // The active launcher tab is converted in place to a center browser tab
    // whose create request carries the authenticated URL.
    assert_eq!(state.shell.center_tabs[0].kind, CenterTabKind::Browser);
    assert_eq!(
        state.shell.center_active_tab_id.as_deref(),
        Some("center-1")
    );
    let create = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserCreateTab {
                request,
                center_tab_id,
            } => Some((request.clone(), center_tab_id.clone())),
            _ => None,
        })
        .expect("opening DSH must create a center browser tab");
    assert_eq!(create.0.url.as_deref(), Some(url));
    assert_eq!(create.1.as_deref(), Some("center-1"));
}

#[test]
fn launcher_open_dispatches_restart_confirm_and_busy_or_unavailable_guards() {
    // Restart button opens the confirmation dialog without spawning an effect.
    let state = shell_state(Some(BASE));
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "entry-dsh-restart");
    assert!(rt.state.dsh.restart_confirm_open);
    let mut state = extract_state(&mut rt);
    let effects = update(
        &mut state,
        Action::DshRestartRequested {
            from_launcher: true,
        },
    );
    assert!(effects.is_empty());
    assert!(state.dsh.restart_confirm_open);

    // Busy (version task pending) blocks open/restart and disables both buttons.
    let mut state = shell_state(Some(BASE));
    state.harness.dsh.version.pending = Some(HarnessPendingAction::Install);
    let effects = update(&mut state, Action::DshOpenRequested);
    assert!(effects.is_empty());
    assert!(!state.dsh.opening);
    assert!(
        state
            .toasts
            .iter()
            .any(|toast| toast.kind == ToastKind::Warning)
    );
    state.dsh.restart_confirm_open = false;
    let effects = update(
        &mut state,
        Action::DshRestartRequested {
            from_launcher: true,
        },
    );
    assert!(effects.is_empty());
    assert!(!state.dsh.restart_confirm_open);
    let mut rt = runtime(state, 1280.0, 800.0);
    let tree = rt.accessibility_tree();
    assert!(a11y_node(&tree, "entry-open-dsh").is_disabled());
    assert!(a11y_node(&tree, "entry-dsh-restart").is_disabled());
    let mut state = extract_state(&mut rt);

    // Restarting also blocks and shows the starting status copy.
    state.harness.dsh.version.pending = None;
    state.dsh.restarting = true;
    let effects = update(&mut state, Action::DshOpenRequested);
    assert!(effects.is_empty());
    let mut rt = runtime(state, 1280.0, 800.0);
    let tree = rt.accessibility_tree();
    assert!(a11y_node(&tree, "entry-open-dsh").is_disabled());
    let mut state = extract_state(&mut rt);

    // Offline is truthful: no effect and a warning toast.
    state.dsh.restarting = false;
    state.base_url = None;
    let effects = update(&mut state, Action::DshOpenRequested);
    assert!(effects.is_empty());
    let toast = state.toasts.last().expect("offline warning toast");
    assert_eq!(toast.kind, ToastKind::Warning);
    assert_eq!(
        toast.text,
        crate::i18n::t(state.language, "harness.offline")
    );

    // Known no-source blocks from the launcher but the settings-card restart
    // still opens confirmation and reports no-version after the backend reply.
    let mut state = shell_state(Some(BASE));
    state.harness.dsh.source_status = Some(source_status(
        HarnessEffectiveSource::None,
        HarnessSourceMode::Auto,
    ));
    let effects = update(&mut state, Action::DshOpenRequested);
    assert!(effects.is_empty());
    assert!(!state.dsh.opening);
    let effects = update(
        &mut state,
        Action::DshRestartRequested {
            from_launcher: true,
        },
    );
    assert!(effects.is_empty());
    assert!(!state.dsh.restart_confirm_open);
    let effects = update(
        &mut state,
        Action::DshRestartRequested {
            from_launcher: false,
        },
    );
    assert!(effects.is_empty());
    assert!(state.dsh.restart_confirm_open);
}

#[test]
fn port_conflict_dialog_lists_occupants_and_confirm_retries_with_force() {
    let mut state = shell_state(Some(BASE));
    let effects = update(&mut state, Action::DshOpenRequested);
    assert!(matches!(
        effects.as_slice(),
        [Effect::DshOpen {
            force: false,
            generation: 1
        }]
    ));
    let occupant_info = DshPortOccupiedInfo {
        port: 3080,
        processes: vec![
            occupant(42, "node.exe", "node dsh", true),
            occupant(77, "python.exe", "python -m http.server", false),
        ],
    };
    let effects = update(
        &mut state,
        Action::DshOpenLoaded {
            generation: 1,
            response: DshOpenResponse {
                status: DshOpenStatus::PortOccupied,
                url: None,
                occupant: Some(occupant_info.clone()),
            },
        },
    );
    assert!(effects.is_empty());
    assert_eq!(state.dsh.port_occupant.as_ref(), Some(&occupant_info));
    assert!(state.dsh.opening);
    assert_eq!(state.shell.center_tabs[0].kind, CenterTabKind::Launcher);
    assert!(state.browser.tabs.is_empty());

    let rt = runtime(state, 1280.0, 800.0);
    for key in [
        "dsh-port-conflict-dialog",
        "dsh-port-conflict-title",
        "dsh-port-conflict-message",
        "dsh-port-conflict-question",
        "dsh-port-conflict-cancel",
        "dsh-port-conflict-confirm",
    ] {
        assert!(rt.find(key).is_some(), "missing port conflict key: {key}");
    }
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "dsh-port-conflict-dialog").label(),
        Some(crate::i18n::t(rt.state.language, "dsh.portConflictTitle"))
    );
    // Non-DSH warning and question copy render for mixed occupants.
    assert!(rt.find("dsh-port-conflict-question").is_some());
    assert!(rt.find("dsh-port-conflict-message").is_some());
    let mut state = extract_state(&mut { rt });

    // Confirm retries with force=true and a fresh generation.
    let effects = update(&mut state, Action::DshPortConflictConfirm);
    assert!(matches!(
        effects.as_slice(),
        [Effect::DshOpen {
            force: true,
            generation: 2
        }]
    ));
    assert!(state.dsh.port_occupant.is_none());
    assert!(state.dsh.opening);
    let effects = update(
        &mut state,
        Action::DshOpenLoaded {
            generation: 2,
            response: DshOpenResponse {
                status: DshOpenStatus::Opened,
                url: Some("http://127.0.0.1:3080/?token=forced".into()),
                occupant: None,
            },
        },
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::BrowserCreateTab { .. }))
    );
    assert!(!state.dsh.opening);

    // Cancel clears the dialog and re-enables the launcher.
    let mut state = shell_state(Some(BASE));
    update(&mut state, Action::DshOpenRequested);
    update(
        &mut state,
        Action::DshOpenLoaded {
            generation: 1,
            response: DshOpenResponse {
                status: DshOpenStatus::PortOccupied,
                url: None,
                occupant: Some(occupant_info),
            },
        },
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "dsh-port-conflict-cancel");
    assert!(rt.state.dsh.port_occupant.is_none());
    assert!(!rt.state.dsh.opening);
    assert!(rt.find("dsh-port-conflict-dialog").is_none());
    assert!(rt.find("entry-open-dsh").is_some());

    // Clicking confirm from the rendered dialog drives the reducer.
    let mut state = shell_state(Some(BASE));
    update(&mut state, Action::DshOpenRequested);
    update(
        &mut state,
        Action::DshOpenLoaded {
            generation: 1,
            response: DshOpenResponse {
                status: DshOpenStatus::PortOccupied,
                url: None,
                occupant: Some(DshPortOccupiedInfo {
                    port: 3080,
                    processes: vec![occupant(42, "node.exe", "node dsh", true)],
                }),
            },
        },
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "dsh-port-conflict-confirm");
    assert!(rt.state.dsh.port_occupant.is_none());
    assert_eq!(rt.state.dsh.open_generation, 2);
    assert!(rt.state.dsh.opening);
}

#[test]
fn port_conflict_with_no_identified_processes_warns_without_dialog() {
    let mut state = shell_state(Some(BASE));
    update(&mut state, Action::DshOpenRequested);
    let effects = update(
        &mut state,
        Action::DshOpenLoaded {
            generation: 1,
            response: DshOpenResponse {
                status: DshOpenStatus::PortOccupied,
                url: None,
                occupant: Some(DshPortOccupiedInfo {
                    port: 3080,
                    processes: Vec::new(),
                }),
            },
        },
    );
    assert!(effects.is_empty());
    assert!(state.dsh.port_occupant.is_none());
    assert!(!state.dsh.opening);
    let toast = state.toasts.last().expect("warning toast");
    assert_eq!(toast.kind, ToastKind::Warning);
    assert_eq!(
        toast.text,
        crate::i18n::t(state.language, "dsh.portConflictUnidentified")
    );
    assert!(state.dsh.error.is_some());
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("dsh-port-conflict-dialog").is_none());
}

#[test]
fn restart_confirm_dialog_dispatches_cancel_and_result_toasts() {
    let mut state = loaded_dsh_state();
    let effects = update(
        &mut state,
        Action::DshRestartRequested {
            from_launcher: false,
        },
    );
    assert!(effects.is_empty());
    assert!(state.dsh.restart_confirm_open);
    let rt = runtime(state, 1280.0, 800.0);
    for key in [
        "dsh-restart-confirm-dialog",
        "dsh-restart-confirm-title",
        "dsh-restart-confirm-message",
        "dsh-restart-confirm",
        "dsh-restart-cancel",
    ] {
        assert!(rt.find(key).is_some(), "missing restart dialog key: {key}");
    }
    let mut state = extract_state(&mut { rt });
    let effects = update(&mut state, Action::DshRestartConfirm);
    assert!(matches!(
        effects.as_slice(),
        [Effect::DshRestart {
            force: false,
            generation: 1
        }]
    ));
    assert!(state.dsh.restarting);
    assert!(state.dsh.restart_confirm_open);
    // While restarting the dialog buttons are disabled and cancel is ignored.
    let mut rt = runtime(state, 1280.0, 800.0);
    let tree = rt.accessibility_tree();
    assert!(a11y_node(&tree, "dsh-restart-confirm").is_disabled());
    assert!(a11y_node(&tree, "dsh-restart-cancel").is_disabled());
    click(&mut rt, "dsh-restart-cancel");
    assert!(rt.state.dsh.restart_confirm_open);
    let mut state = extract_state(&mut rt);

    let url = "http://127.0.0.1:3080/?token=restarted";
    let effects = update(
        &mut state,
        Action::DshRestartLoaded {
            generation: 1,
            response: DshRestartResponse {
                restarted: true,
                url: Some(url.into()),
            },
        },
    );
    assert!(effects.is_empty());
    assert!(!state.dsh.restarting);
    assert!(!state.dsh.restart_confirm_open);
    assert_eq!(state.dsh.last_url.as_deref(), Some(url));
    assert_eq!(
        state.dsh.running.as_ref().map(|r| r.url.as_str()),
        Some(url)
    );
    let toast = state.toasts.last().expect("success toast");
    assert_eq!(toast.kind, ToastKind::Success);
    assert_eq!(
        toast.text,
        crate::i18n::t(state.language, "dsh.restartSuccess")
    );
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("dsh-restart-confirm-dialog").is_none());
    let mut state = extract_state(&mut { rt });

    // Restart with no usable version reports warning and closes the dialog.
    update(
        &mut state,
        Action::DshRestartRequested {
            from_launcher: false,
        },
    );
    update(&mut state, Action::DshRestartConfirm);
    let effects = update(
        &mut state,
        Action::DshRestartLoaded {
            generation: 2,
            response: DshRestartResponse {
                restarted: false,
                url: None,
            },
        },
    );
    assert!(effects.is_empty());
    assert!(!state.dsh.restart_confirm_open);
    assert!(!state.dsh.restarting);
    let toast = state.toasts.last().expect("warning toast");
    assert_eq!(toast.kind, ToastKind::Warning);
    assert_eq!(
        toast.text,
        crate::i18n::t(state.language, "dsh.openNoVersion")
    );

    // Failure closes the dialog and reports an error toast.
    update(
        &mut state,
        Action::DshRestartRequested {
            from_launcher: false,
        },
    );
    update(&mut state, Action::DshRestartConfirm);
    let effects = update(
        &mut state,
        Action::DshRestartFailed {
            generation: 3,
            message: "port still in use".into(),
        },
    );
    assert!(effects.is_empty());
    assert!(!state.dsh.restarting);
    assert!(!state.dsh.restart_confirm_open);
    let toast = state.toasts.last().expect("error toast");
    assert_eq!(toast.kind, ToastKind::Error);
    assert!(toast.text.contains("port still in use"));

    // Cancel closes without any effect.
    update(
        &mut state,
        Action::DshRestartRequested {
            from_launcher: false,
        },
    );
    assert!(state.dsh.restart_confirm_open);
    assert!(update(&mut state, Action::DshRestartCancel).is_empty());
    assert!(!state.dsh.restart_confirm_open);
}

#[test]
fn open_failures_map_to_localized_warning_toasts() {
    let mut state = shell_state(Some(BASE));
    update(&mut state, Action::DshOpenRequested);
    let effects = update(
        &mut state,
        Action::DshOpenFailed {
            generation: 1,
            message: "not_found: no dsh source available; install a version in settings".into(),
        },
    );
    assert!(effects.is_empty());
    assert!(!state.dsh.opening);
    let toast = state.toasts.last().expect("warning toast");
    assert_eq!(toast.kind, ToastKind::Warning);
    assert_eq!(
        toast.text,
        crate::i18n::t(state.language, "dsh.openNoVersion")
    );
    assert_eq!(state.dsh.error.as_deref(), Some(toast.text.as_str()));

    let mut state = shell_state(Some(BASE));
    update(&mut state, Action::DshOpenRequested);
    let effects = update(
        &mut state,
        Action::DshOpenFailed {
            generation: 1,
            message: "timed out waiting for dsh".into(),
        },
    );
    assert!(effects.is_empty());
    assert!(!state.dsh.opening);
    let toast = state.toasts.last().expect("warning toast");
    assert_eq!(toast.kind, ToastKind::Warning);
    assert!(
        toast
            .text
            .contains(crate::i18n::t(state.language, "dsh.openFailed"))
    );
    assert!(toast.text.contains("timed out"));

    // Stale failure generations are ignored.
    let mut state = shell_state(Some(BASE));
    update(&mut state, Action::DshOpenRequested);
    let stale = update(
        &mut state,
        Action::DshOpenFailed {
            generation: 7,
            message: "stale".into(),
        },
    );
    assert!(stale.is_empty());
    assert!(state.dsh.opening);
    assert!(state.toasts.is_empty());
}

#[test]
fn running_poll_updates_runtime_state_and_generation_guards() {
    let mut state = loaded_dsh_state();
    state.dsh.loaded = false;
    let effects = update(&mut state, Action::DshPoll);
    assert!(matches!(
        effects.as_slice(),
        [Effect::FetchDshRunning { generation: 1 }]
    ));
    assert!(state.dsh.loading);
    // Duplicate poll while loading is ignored.
    assert!(update(&mut state, Action::DshPoll).is_empty());

    let url = "http://127.0.0.1:3080/?token=poll";
    // Stale generation is ignored.
    update(
        &mut state,
        Action::DshRunningLoaded {
            generation: 99,
            response: DshRunningResponse {
                running: Some(running_info(url)),
                starting: false,
                url: Some(url.into()),
            },
        },
    );
    assert!(state.dsh.running.is_none());
    assert!(state.dsh.loading);

    update(
        &mut state,
        Action::DshRunningLoaded {
            generation: 1,
            response: DshRunningResponse {
                running: Some(running_info(url)),
                starting: false,
                url: Some(url.into()),
            },
        },
    );
    assert!(!state.dsh.loading);
    assert!(state.dsh.loaded);
    assert_eq!(
        state.dsh.running.as_ref().map(|r| r.url.as_str()),
        Some(url)
    );
    assert_eq!(state.dsh.last_url.as_deref(), Some(url));
    let source = state
        .harness
        .dsh
        .source_status
        .as_ref()
        .expect("source status");
    assert!(source.running.is_some());
    assert!(!source.starting);
    assert_eq!(
        source.version_source.effective,
        HarnessEffectiveSource::Running
    );

    // Starting flag propagates to both DSH state and the settings snapshot.
    update(&mut state, Action::DshPoll);
    update(
        &mut state,
        Action::DshRunningLoaded {
            generation: 2,
            response: DshRunningResponse {
                running: None,
                starting: true,
                url: None,
            },
        },
    );
    assert!(state.dsh.running.is_none());
    assert!(state.dsh.starting);
    let source = state.harness.dsh.source_status.as_ref().unwrap();
    assert!(source.starting);
    assert!(source.running.is_none());
    assert_eq!(
        source.version_source.effective,
        HarnessEffectiveSource::Host
    );

    // Poll failures clear the in-flight marker silently.
    update(&mut state, Action::DshPoll);
    update(&mut state, Action::DshRunningFailed { generation: 3 });
    assert!(!state.dsh.loading);

    // Offline poll emits no effect.
    state.base_url = None;
    assert!(update(&mut state, Action::DshPoll).is_empty());
}

#[test]
fn settings_runtime_card_reflects_real_status_and_restart_confirms() {
    // Stopped state.
    let state = loaded_dsh_state();
    let mut rt = runtime(state, 1280.0, 1900.0);
    for key in [
        "dsh-runtime-card",
        "dsh-runtime-status",
        "dsh-runtime-restart",
    ] {
        assert!(rt.find(key).is_some(), "missing runtime card key: {key}");
    }
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "dsh-runtime-status").label(),
        Some(crate::i18n::t(rt.state.language, "harness.runtimeStopped"))
    );
    assert!(!a11y_node(&tree, "dsh-runtime-restart").is_disabled());

    // Clicking restart only opens the confirm dialog.
    click(&mut rt, "dsh-runtime-restart");
    assert!(rt.state.dsh.restart_confirm_open);
    assert!(!rt.state.dsh.restarting);
    assert!(rt.find("dsh-restart-confirm-dialog").is_some());

    // Running state.
    let mut state = extract_state(&mut rt);
    state.dsh.running = Some(running_info("http://127.0.0.1:3080/"));
    let rt = runtime(state, 1280.0, 1900.0);
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "dsh-runtime-status").label(),
        Some(crate::i18n::t(rt.state.language, "harness.runtimeRunning"))
    );
    let mut state = extract_state(&mut { rt });

    // Starting/restarting state shows starting copy.
    state.dsh.starting = true;
    let rt = runtime(state, 1280.0, 1900.0);
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "dsh-runtime-status").label(),
        Some(crate::i18n::t(rt.state.language, "harness.runtimeStarting"))
    );
    let mut state = extract_state(&mut { rt });

    // Busy version task disables the runtime restart button.
    state.dsh.starting = false;
    state.harness.dsh.version.pending = Some(HarnessPendingAction::Update);
    let rt = runtime(state, 1280.0, 1900.0);
    let tree = rt.accessibility_tree();
    assert!(a11y_node(&tree, "dsh-runtime-restart").is_disabled());
}

#[test]
fn snapshot_and_opencode_status_keep_runtime_fields_truthful() {
    let mut state = shell_state(Some(BASE));
    let mut source = source_status(HarnessEffectiveSource::Host, HarnessSourceMode::Auto);
    source.running = Some(running_info("http://127.0.0.1:3080/?token=snap"));
    source.starting = false;
    let effects = update(
        &mut state,
        Action::HarnessRefresh {
            kind: HarnessKind::Dsh,
        },
    );
    let generation = state.harness.dsh.version.load_generation;
    assert!(effects.iter().any(
        |effect| matches!(effect, Effect::FetchHarnessSnapshot { kind: HarnessKind::Dsh, generation: g } if *g == generation)
    ));
    update(
        &mut state,
        Action::HarnessSnapshotLoaded {
            kind: HarnessKind::Dsh,
            generation,
            snapshot: HarnessSettingsSnapshot {
                source_status: Some(source),
                version_status: None,
                catalog: None,
            },
        },
    );
    assert_eq!(
        state.dsh.running.as_ref().map(|info| info.url.as_str()),
        Some("http://127.0.0.1:3080/?token=snap")
    );
    assert_eq!(
        state.dsh.last_url.as_deref(),
        Some("http://127.0.0.1:3080/?token=snap")
    );
}

#[test]
fn r6d_dsh_source_switch_can_defer_to_next_launch_and_close_dsh_tabs_when_empty() {
    let mut state = loaded_dsh_state();
    state.browser.tabs.push(adlo_protocol::BrowserTab {
        id: "browser-1".into(),
        engine_id: Some(1),
        url: "http://127.0.0.1:3080/?token=old".into(),
        title: "DSH".into(),
        loading: false,
        can_go_back: false,
        can_go_forward: false,
        width_pt: 800.0,
        height_pt: 600.0,
        scale: 1.0,
        favicon: None,
    });
    state.browser.active_tab_id = Some("browser-1".into());
    state.dsh.last_url = Some("http://127.0.0.1:3080/?token=old".into());
    state.dsh.running = Some(running_info("http://127.0.0.1:3080/?token=old"));

    update(
        &mut state,
        Action::HarnessSourceModeRequested {
            kind: HarnessKind::Dsh,
            mode: HarnessSourceMode::Host,
        },
    );
    assert_eq!(
        state.harness.dsh.version.pending_source_mode,
        Some(HarnessSourceMode::Host)
    );
    let effects = update(
        &mut state,
        Action::HarnessSourceModeApplyNext {
            kind: HarnessKind::Dsh,
        },
    );
    assert_eq!(
        state.harness.pending_dsh_source,
        Some(HarnessSourceMode::Host)
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::SetHarnessVersionSource { .. }))
    );
    let persisted = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui_state) => ui_state.shell.clone(),
            _ => None,
        })
        .expect("deferred source persists to ui-state");
    assert_eq!(persisted["pendingDshSource"], "host");

    let effects = update(
        &mut state,
        Action::HarnessSourceModeSaved {
            kind: HarnessKind::Dsh,
            mode: HarnessSourceMode::Host,
        },
    );
    assert_eq!(state.harness.pending_dsh_source, None);
    assert!(state.browser.tab("browser-1").is_none());
    assert!(state.dsh.running.is_none());
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserClose { tab_id } if tab_id == "browser-1"
    )));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
}

#[test]
fn r6d_dsh_pending_source_is_applied_on_next_bootstrap() {
    let mut snapshot = AppState::new(None, None).shell.snapshot();
    snapshot.pending_dsh_source = Some("system".into());
    let mut fresh = AppState::new(Some(BASE.to_string()), None);
    let effects = update(
        &mut fresh,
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
                revision: 2,
                shell: Some(serde_json::to_value(snapshot).unwrap()),
                ..adlo_protocol::UiState::default()
            },
        }),
    );
    assert_eq!(
        fresh.harness.pending_dsh_source,
        Some(HarnessSourceMode::System)
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::SetHarnessVersionSource {
            kind: HarnessKind::Dsh,
            mode: HarnessSourceMode::System,
        }
    )));
}
