use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use crate::features::terminal::InjectedWslProfile;
use crate::features::terminal::TerminalPreferences;
use crate::features::terminal::WslProbeContext;
use crate::features::terminal::WslProbeIntent;
use crate::features::terminal::WslProfileStatus;
use adlo_protocol::WslDetectionResult;
use rune::a11y::Toggled;

#[test]
fn r4b_terminal_wsl_profiles_require_manual_injection_and_probe_before_create() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    update(
        &mut state,
        Action::TerminalProfilesLoaded(vec![
            "powershell".into(),
            "wsl:Ubuntu-26.04".into(),
            "bogus".into(),
        ]),
    );
    assert!(state.terminal.profiles_loaded);
    assert_eq!(
        state.terminal.profile_choices(),
        vec![("powershell".to_string(), "PowerShell".to_string())]
    );
    assert!(!state.terminal.profile_available("wsl:Ubuntu-26.04"));

    let effects = update(
        &mut state,
        Action::TerminalWslToggleInjected {
            name: "Ubuntu-26.04".into(),
            version: Some(2),
        },
    );
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert_eq!(
        state.terminal.wsl_entry("Ubuntu-26.04"),
        Some(&InjectedWslProfile {
            name: "Ubuntu-26.04".into(),
            version: Some(2),
            status: WslProfileStatus::Active,
            in_menus: true,
        })
    );
    assert_eq!(
        state.terminal.profile_choices(),
        vec![
            ("powershell".to_string(), "PowerShell".to_string()),
            ("wsl:Ubuntu-26.04".to_string(), "Ubuntu-26.04".to_string()),
        ]
    );

    let effects = update(
        &mut state,
        Action::TerminalSelectPreferredShell("wsl:Ubuntu-26.04".into()),
    );
    let request_id = match effects.as_slice() {
        [Effect::TerminalWslProbe { request_id, name }] if name == "Ubuntu-26.04" => *request_id,
        other => panic!("expected WSL probe, got {other:?}"),
    };
    assert!(state.terminal.preferred_shell.is_none());
    let pending = state.terminal.wsl_probe.as_ref().expect("pending probe");
    assert_eq!(pending.context, WslProbeContext::Select);
    assert_eq!(
        pending.intent,
        WslProbeIntent::SelectPreferred {
            shell: "wsl:Ubuntu-26.04".into()
        }
    );
    let detected = WslDetectionResult {
        supported: true,
        distros: vec![wsl_distro("Ubuntu-26.04", 2, true, 1)],
    };
    let effects = update(
        &mut state,
        Action::TerminalWslProbeLoaded {
            request_id,
            name: "Ubuntu-26.04".into(),
            result: detected.clone(),
        },
    );
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert_eq!(
        state.terminal.preferred_shell.as_deref(),
        Some("wsl:Ubuntu-26.04")
    );
    assert!(state.terminal.wsl_probe.is_none());
    assert!(state.toasts.is_empty());

    let effects = update(&mut state, Action::TerminalNewSession);
    let request_id = match effects.as_slice() {
        [Effect::TerminalWslProbe { request_id, name }] if name == "Ubuntu-26.04" => *request_id,
        other => panic!("expected WSL probe before create, got {other:?}"),
    };
    assert!(!state.terminal.creating);
    assert!(matches!(
        state
            .terminal
            .wsl_probe
            .as_ref()
            .map(|pending| &pending.intent),
        Some(WslProbeIntent::Create { .. })
    ));
    let effects = update(
        &mut state,
        Action::TerminalWslProbeLoaded {
            request_id,
            name: "Ubuntu-26.04".into(),
            result: detected,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate { shell: Some(shell), .. }]
            if shell == "wsl:Ubuntu-26.04"
    ));
    assert!(state.terminal.creating);

    let mut restored = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut restored);
    restored.terminal.restore_preferences(TerminalPreferences {
        preferred_shell: Some("wsl:Ubuntu-26.04".into()),
        injected_wsl_profiles: vec![InjectedWslProfile {
            name: "Ubuntu-26.04".into(),
            version: Some(2),
            status: WslProfileStatus::Active,
            in_menus: true,
        }],
        ..Default::default()
    });
    assert_eq!(
        restored.terminal.preferred_shell.as_deref(),
        Some("wsl:Ubuntu-26.04")
    );
    let effects = update(&mut restored, Action::TerminalNewSession);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalWslProbe { name, .. }] if name == "Ubuntu-26.04"
    ));
    assert!(!restored.terminal.creating);

    let effects = update(
        &mut state,
        Action::TerminalProfilesLoaded(vec!["powershell".into()]),
    );
    assert!(effects.is_empty());
    assert_eq!(
        state.terminal.preferred_shell.as_deref(),
        Some("wsl:Ubuntu-26.04")
    );
    assert!(state.terminal.profile_available("wsl:Ubuntu-26.04"));

    update(
        &mut state,
        Action::TerminalWslToggleInjected {
            name: "Ubuntu-26.04".into(),
            version: Some(2),
        },
    );
    assert!(state.terminal.preferred_shell.is_none());
    assert!(!state.terminal.profile_available("wsl:Ubuntu-26.04"));
    assert_eq!(
        crate::features::terminal::shell_display_name("wsl:Ubuntu-26.04"),
        "Ubuntu-26.04"
    );
}

#[test]
fn r4b_terminal_wsl_guard_blocks_stale_select_open_and_restart_without_fallback() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    update(
        &mut state,
        Action::TerminalProfilesLoaded(vec!["powershell".into()]),
    );
    update(
        &mut state,
        Action::TerminalWslToggleInjected {
            name: "Ubuntu-26.04".into(),
            version: Some(2),
        },
    );
    update(
        &mut state,
        Action::TerminalWslToggleInjected {
            name: "Legacy".into(),
            version: Some(1),
        },
    );
    let effects = update(&mut state, Action::TerminalWslDetectRequested);
    let generation = match effects.as_slice() {
        [Effect::TerminalWslDetect { generation }] => *generation,
        other => panic!("expected detection effect, got {other:?}"),
    };
    assert!(state.terminal.wsl_detecting);
    let effects = update(
        &mut state,
        Action::TerminalWslDetected {
            generation,
            result: WslDetectionResult {
                supported: true,
                distros: vec![wsl_distro("Ubuntu 24.04", 2, true, 1)],
            },
        },
    );
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert!(!state.terminal.wsl_entry_is_active("Ubuntu-26.04"));
    assert!(!state.terminal.wsl_entry_is_active("Legacy"));
    let rows = state.terminal.wsl_settings_rows();
    let legacy = rows
        .iter()
        .find(|row| row.name == "Legacy")
        .expect("stale row remains visible");
    assert_eq!(legacy.stale_status, Some(WslProfileStatus::Deleted));
    assert!(!legacy.injected);
    assert!(state.terminal.profile_available("wsl:Legacy"));

    let effects = update(
        &mut state,
        Action::TerminalSelectPreferredShell("wsl:Legacy".into()),
    );
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert!(state.terminal.preferred_shell.is_none());
    assert!(!state.terminal.wsl_entry_is_active("Legacy"));
    let legacy = state.terminal.wsl_entry("Legacy").expect("stale entry");
    assert!(!legacy.in_menus);
    let language = state.language;
    let reason = crate::i18n::t(language, "terminal.wsl.reasonDeleted");
    let expected_select = crate::i18n::format_t(
        language,
        "terminal.wsl.selectGoneTitle",
        &[("name", "Legacy"), ("reason", reason)],
    );
    let toast = state.toasts.last().expect("guard toast");
    assert_eq!(toast.kind, crate::app::state::ToastKind::Warning);
    assert!(toast.text.starts_with(&expected_select));

    state.terminal.preferred_shell = Some("wsl:Legacy".into());
    let effects = update(&mut state, Action::TerminalNewSession);
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert!(!state.terminal.creating);
    assert!(state.terminal.wsl_probe.is_none());
    let expected_open = crate::i18n::format_t(
        language,
        "terminal.wsl.openGoneTitle",
        &[("name", "Legacy"), ("reason", reason)],
    );
    assert!(
        state
            .toasts
            .last()
            .expect("guard toast")
            .text
            .starts_with(&expected_open)
    );

    let active_id = state.terminal.sessions[0].session_id.clone();
    state.terminal.sessions[0].shell = "wsl:Legacy".into();
    state.terminal.sessions[0].running = true;
    let effects = update(&mut state, Action::TerminalRestartSession);
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert!(state.terminal.restarting.is_none());
    assert_eq!(state.terminal.sessions[0].session_id, active_id);
    assert!(matches!(
        state.terminal.sessions[0].shell.as_str(),
        "wsl:Legacy"
    ));
    assert!(
        state
            .toasts
            .last()
            .expect("guard toast")
            .text
            .starts_with(&expected_open)
    );

    update(
        &mut state,
        Action::TerminalWslRemoveInjected("Legacy".into()),
    );
    assert!(state.terminal.wsl_entry("Legacy").is_none());
    assert!(!state.terminal.profile_available("wsl:Legacy"));
    update(&mut state, Action::TerminalWslReset);
    assert!(state.terminal.wsl_injected_profiles.is_empty());
    assert!(state.terminal.wsl_detection_result.is_none());
    assert!(state.terminal.preferred_shell.is_none());
}

#[test]
fn r4b_terminal_wsl_probe_failure_and_midflight_missing_never_fall_back() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    update(
        &mut state,
        Action::TerminalProfilesLoaded(vec!["powershell".into()]),
    );
    update(
        &mut state,
        Action::TerminalWslToggleInjected {
            name: "Ubuntu-26.04".into(),
            version: Some(2),
        },
    );
    let effects = update(
        &mut state,
        Action::TerminalSelectPreferredShell("wsl:Ubuntu-26.04".into()),
    );
    let request_id = match effects.as_slice() {
        [Effect::TerminalWslProbe { request_id, .. }] => *request_id,
        other => panic!("expected probe, got {other:?}"),
    };
    let effects = update(
        &mut state,
        Action::TerminalWslProbeLoaded {
            request_id,
            name: "Ubuntu-26.04".into(),
            result: WslDetectionResult {
                supported: true,
                distros: vec![wsl_distro("Ubuntu 24.04", 2, true, 1)],
            },
        },
    );
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert!(state.terminal.preferred_shell.is_none());
    assert!(!state.terminal.wsl_entry_is_active("Ubuntu-26.04"));
    assert!(!state.terminal.profile_available("wsl:Ubuntu-26.04"));
    let toast = state.toasts.last().expect("missing distro toast");
    assert_eq!(toast.kind, crate::app::state::ToastKind::Warning);
    assert!(toast.text.contains("Ubuntu-26.04"));

    update(
        &mut state,
        Action::TerminalWslToggleInjected {
            name: "Ubuntu-26.04".into(),
            version: Some(2),
        },
    );
    assert!(state.terminal.wsl_entry_is_active("Ubuntu-26.04"));
    let effects = update(
        &mut state,
        Action::TerminalSelectPreferredShell("wsl:Ubuntu-26.04".into()),
    );
    let request_id = match effects.as_slice() {
        [Effect::TerminalWslProbe { request_id, .. }] => *request_id,
        other => panic!("expected probe, got {other:?}"),
    };
    let effects = update(
        &mut state,
        Action::TerminalWslProbeFailed {
            request_id,
            message: "bridge offline".into(),
        },
    );
    assert!(effects.is_empty());
    assert!(state.terminal.preferred_shell.is_none());
    assert!(state.terminal.wsl_entry_is_active("Ubuntu-26.04"));
    assert!(state.terminal.profile_available("wsl:Ubuntu-26.04"));
    assert!(state.terminal.wsl_probe.is_none());
    let toast = state.toasts.last().expect("probe failure toast");
    assert_eq!(toast.kind, crate::app::state::ToastKind::Error);
    assert_eq!(
        toast.text,
        crate::i18n::t(state.language, "terminal.wsl.probeFailed")
    );

    state.terminal.preferred_shell = Some("wsl:Ubuntu-26.04".into());
    let effects = update(&mut state, Action::TerminalNewSession);
    let request_id = match effects.as_slice() {
        [Effect::TerminalWslProbe { request_id, .. }] => *request_id,
        other => panic!("expected probe, got {other:?}"),
    };
    assert!(matches!(
        state
            .terminal
            .wsl_probe
            .as_ref()
            .map(|pending| &pending.intent),
        Some(WslProbeIntent::Create { .. })
    ));
    let effects = update(
        &mut state,
        Action::TerminalWslProbeFailed {
            request_id,
            message: "bridge offline".into(),
        },
    );
    assert!(effects.is_empty());
    assert!(!state.terminal.creating);
    assert_eq!(
        state.terminal.preferred_shell.as_deref(),
        Some("wsl:Ubuntu-26.04")
    );
    assert!(state.terminal.wsl_entry_is_active("Ubuntu-26.04"));
}

#[test]
fn r4b_terminal_wsl_detection_guards_generations_offline_and_failure() {
    let mut offline = AppState::new(None, None);
    scenes::scene_settings_terminal_wsl(&mut offline);
    let effects = update(&mut offline, Action::TerminalWslDetectRequested);
    assert!(effects.is_empty());
    assert!(offline.terminal.wsl_detection_failed);
    assert!(offline.terminal.wsl_detection_error.is_some());
    assert!(!offline.terminal.wsl_detecting);
    assert_eq!(
        offline.toasts.last().map(|toast| toast.kind),
        Some(crate::app::state::ToastKind::Error)
    );

    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_settings_terminal_wsl(&mut state);
    let effects = update(&mut state, Action::TerminalWslDetectRequested);
    let generation = match effects.as_slice() {
        [Effect::TerminalWslDetect { generation }] => *generation,
        other => panic!("expected detection effect, got {other:?}"),
    };
    assert!(update(&mut state, Action::TerminalWslDetectRequested).is_empty());
    assert!(state.terminal.wsl_detecting);
    let stale = update(
        &mut state,
        Action::TerminalWslDetected {
            generation: generation.wrapping_add(1),
            result: WslDetectionResult {
                supported: true,
                distros: Vec::new(),
            },
        },
    );
    assert!(stale.is_empty());
    assert!(state.terminal.wsl_detecting);
    let effects = update(
        &mut state,
        Action::TerminalWslDetected {
            generation,
            result: WslDetectionResult {
                supported: false,
                distros: Vec::new(),
            },
        },
    );
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert!(!state.terminal.wsl_detecting);
    assert_eq!(
        state.toasts.last().map(|toast| toast.kind),
        Some(crate::app::state::ToastKind::Warning)
    );
    assert_eq!(
        state.toasts.last().map(|toast| toast.text.as_str()),
        Some(crate::i18n::t(
            state.language,
            "terminal.wsl.detectUnsupportedToast"
        ))
    );
    assert_eq!(
        state.terminal.wsl_detection_result.as_ref(),
        Some(&WslDetectionResult {
            supported: false,
            distros: Vec::new()
        })
    );

    let effects = update(&mut state, Action::TerminalWslDetectRequested);
    let generation = match effects.as_slice() {
        [Effect::TerminalWslDetect { generation }] => *generation,
        other => panic!("expected detection effect, got {other:?}"),
    };
    let effects = update(
        &mut state,
        Action::TerminalWslDetectFailed {
            generation,
            message: "bridge offline".into(),
        },
    );
    assert!(effects.is_empty());
    assert!(!state.terminal.wsl_detecting);
    assert!(state.terminal.wsl_detection_failed);
    assert_eq!(
        state.terminal.wsl_detection_error.as_deref(),
        Some("bridge offline")
    );
    assert_eq!(
        state.toasts.last().map(|toast| toast.kind),
        Some(crate::app::state::ToastKind::Error)
    );
}

#[test]
fn r4b_terminal_wsl_settings_scene_renders_rows_and_dispatches_controls() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_settings_terminal_wsl(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "settings-terminal-wsl",
        "terminal-wsl-detect",
        "terminal-wsl-reset",
        "terminal-wsl-table",
        "terminal-wsl-row-Ubuntu 24.04",
        "terminal-wsl-row-Ubuntu-22.04",
        "terminal-wsl-row-Legacy",
        "terminal-wsl-row-Debian",
        "terminal-wsl-toggle-Ubuntu 24.04",
        "terminal-wsl-remove-Debian",
    ] {
        assert!(rt.find(key).is_some(), "missing WSL settings key {key}");
    }
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "terminal-wsl-toggle-Ubuntu 24.04").toggled(),
        Some(Toggled::True)
    );
    assert_eq!(
        a11y_node(&tree, "terminal-wsl-toggle-Ubuntu-22.04").toggled(),
        Some(Toggled::False)
    );
    // The 280px settings content is horizontally scrollable in the 220px host,
    // matching the legacy page; scroll right so the trailing switch is reachable.
    rt.wheel_xy(1120.0, 200.0, -200.0, 0.0);
    rt.frame(0.016);

    click(&mut rt, "terminal-wsl-toggle-Ubuntu 24.04");
    assert!(!rt.state.terminal.wsl_entry_is_active("Ubuntu 24.04"));
    assert!(!rt.state.terminal.profile_available("wsl:Ubuntu 24.04"));
    click(&mut rt, "terminal-wsl-remove-Debian");
    assert!(rt.state.terminal.wsl_entry("Debian").is_none());
    rt.wheel_xy(1120.0, 200.0, 200.0, 0.0);
    rt.frame(0.016);
    click(&mut rt, "terminal-wsl-detect");
    assert!(rt.state.terminal.wsl_detecting);
    click(&mut rt, "terminal-wsl-reset");
    assert!(rt.state.terminal.wsl_injected_profiles.is_empty());
    assert!(rt.state.terminal.wsl_detection_result.is_none());

    let mut empty = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_settings_terminal_wsl_empty(&mut empty);
    let rt = runtime(empty, 1280.0, 800.0);
    for key in [
        "settings-terminal-wsl",
        "terminal-wsl-not-detected",
        "terminal-wsl-detect",
        "terminal-wsl-reset",
    ] {
        assert!(rt.find(key).is_some(), "missing empty WSL key {key}");
    }
    assert!(rt.find("terminal-wsl-table").is_none());
    assert!(rt.find("terminal-wsl-row-Debian").is_none());
}

#[test]
fn r4b_terminal_group_default_wsl_requires_probe_and_blocks_stale_without_fallback() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let current = state.files.current.clone().expect("workspace fixture");
    state.files.workspaces = vec![current];
    update(
        &mut state,
        Action::TerminalProfilesLoaded(vec!["powershell".into()]),
    );
    update(
        &mut state,
        Action::TerminalWslToggleInjected {
            name: "Ubuntu-26.04".into(),
            version: Some(2),
        },
    );
    let effects = update(
        &mut state,
        Action::TerminalSelectGroupDefaultProfile {
            workspace_id: Some("workspace-demo".into()),
            profile: "wsl:Ubuntu-26.04".into(),
        },
    );
    let request_id = match effects.as_slice() {
        [Effect::TerminalWslProbe { request_id, name }] if name == "Ubuntu-26.04" => *request_id,
        other => panic!("expected a WSL probe before saving the default, got {other:?}"),
    };
    assert!(
        !state
            .terminal
            .workspace_default_profiles
            .contains_key("workspace-demo")
    );
    assert!(state.terminal.group_menu.is_none());
    let effects = update(
        &mut state,
        Action::TerminalWslProbeLoaded {
            request_id,
            name: "Ubuntu-26.04".into(),
            result: WslDetectionResult {
                supported: true,
                distros: vec![wsl_distro("Ubuntu-26.04", 2, false, 1)],
            },
        },
    );
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert_eq!(
        state
            .terminal
            .workspace_default_profiles
            .get("workspace-demo")
            .map(String::as_str),
        Some("wsl:Ubuntu-26.04")
    );

    let effects = update(
        &mut state,
        Action::TerminalNewSessionInGroup(Some("workspace-demo".into())),
    );
    let request_id = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::TerminalWslProbe { request_id, name } if name == "Ubuntu-26.04" => {
                Some(*request_id)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("expected a group-create WSL probe, got {effects:?}"));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::TerminalCreate { .. }))
    );
    let effects = update(
        &mut state,
        Action::TerminalWslProbeLoaded {
            request_id,
            name: "Ubuntu-26.04".into(),
            result: WslDetectionResult {
                supported: true,
                distros: vec![wsl_distro("Ubuntu-26.04", 2, false, 1)],
            },
        },
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::TerminalCreate {
                shell: Some(shell),
                cwd: Some(cwd),
                ..
            } if shell == "wsl:Ubuntu-26.04" && cwd == "E:/workspaces/adlo-demo"
        )),
        "group default WSL session uses the verified distro: {effects:?}"
    );

    state.terminal.creating = false;
    if let Some(entry) = state
        .terminal
        .wsl_injected_profiles
        .iter_mut()
        .find(|entry| entry.name == "Ubuntu-26.04")
    {
        entry.status = crate::features::terminal::WslProfileStatus::Deleted;
        entry.in_menus = true;
    }
    let effects = update(
        &mut state,
        Action::TerminalNewSessionInGroup(Some("workspace-demo".into())),
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::TerminalCreate { .. })),
        "stale group default must not fall back to another shell: {effects:?}"
    );
    assert!(!state.terminal.creating);
    assert_eq!(
        state.toasts.last().map(|toast| toast.kind),
        Some(crate::app::state::ToastKind::Warning)
    );
    assert!(
        state
            .toasts
            .last()
            .expect("missing-distro warning")
            .text
            .contains("Ubuntu-26.04")
    );

    update(
        &mut state,
        Action::TerminalWslRemoveInjected("Ubuntu-26.04".into()),
    );
    assert!(
        !state
            .terminal
            .workspace_default_profiles
            .contains_key("workspace-demo")
    );
}
