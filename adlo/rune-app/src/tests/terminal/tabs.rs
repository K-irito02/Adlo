use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::state::ToolId;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use adlo_protocol::TerminalSessionInfo;
use adlo_protocol::TerminalSnapshot;

#[test]
fn r4b_terminal_tabs_create_switch_preserve_and_close_sessions() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_shell(&mut state);
    let effects = update(&mut state, Action::TerminalEnsureSession);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate { .. }]
    ));
    let first = TerminalSessionInfo {
        session_id: "term-one".into(),
        shell: "powershell".into(),
        cwd: "E:/workspaces/adlo-demo".into(),
        cols: 48,
        rows: 32,
        running: true,
        exit_code: None,
    };
    update(&mut state, Action::TerminalSessionCreated(first));
    update(
        &mut state,
        Action::TerminalSnapshotLoaded(TerminalSnapshot {
            session_id: "term-one".into(),
            revision: 1,
            running: true,
            exit_code: None,
            cols: 48,
            rows: 32,
            lines: vec!["first session".into()],
            scrollback: Vec::new(),
            cursor_row: 0,
            cursor_col: 13,
            ..Default::default()
        }),
    );

    let effects = update(&mut state, Action::TerminalNewSession);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate { .. }]
    ));
    assert_eq!(state.terminal.sessions.len(), 1);
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-one")
    );
    let second = TerminalSessionInfo {
        session_id: "term-two".into(),
        shell: "cmd".into(),
        cwd: "E:/workspaces/adlo-demo".into(),
        cols: 48,
        rows: 32,
        running: true,
        exit_code: None,
    };
    let effects = update(&mut state, Action::TerminalSessionCreated(second));
    assert!(matches!(
        effects.first(),
        Some(Effect::TerminalSnapshot { session_id }) if session_id == "term-two"
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert_eq!(state.terminal.sessions.len(), 2);
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-two")
    );
    update(
        &mut state,
        Action::TerminalSnapshotLoaded(TerminalSnapshot {
            session_id: "term-two".into(),
            revision: 1,
            running: true,
            exit_code: None,
            cols: 48,
            rows: 32,
            lines: vec!["second session".into()],
            scrollback: Vec::new(),
            cursor_row: 0,
            cursor_col: 14,
            ..Default::default()
        }),
    );
    let effects = update(&mut state, Action::TerminalPoll);
    assert_eq!(effects.len(), 2);
    for id in ["term-one", "term-two"] {
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::TerminalSnapshot { session_id } if session_id == id)),
            "poll must cover session {id}"
        );
    }

    state.terminal.input.text = "draft for two".into();
    let effects = update(&mut state, Action::TerminalSelectSession("term-one".into()));
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-one")
    );
    assert!(state.terminal.input.text.is_empty());
    assert_eq!(
        state
            .terminal
            .active_snapshot()
            .and_then(|snapshot| snapshot.lines.first().map(String::as_str)),
        Some("first session")
    );
    assert!(state.terminal.snapshots.contains_key("term-two"));

    let effects = update(&mut state, Action::TerminalCloseSession("term-two".into()));
    assert!(matches!(
        effects.first(),
        Some(Effect::TerminalKill { session_id }) if session_id == "term-two"
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert_eq!(state.terminal.sessions.len(), 1);
    assert!(!state.terminal.snapshots.contains_key("term-two"));
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-one")
    );
    assert_eq!(update(&mut state, Action::TerminalPoll).len(), 1);

    let effects = update(&mut state, Action::TerminalCloseSession("term-one".into()));
    assert!(matches!(
        effects.first(),
        Some(Effect::TerminalKill { session_id }) if session_id == "term-one"
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert!(state.terminal.sessions.is_empty());
    assert!(state.terminal.snapshots.is_empty());
    assert!(state.terminal.active_session_id.is_none());
    assert!(!state.terminal.any_running());
}

#[test]
fn r4b_terminal_selector_drives_real_create_shell_workspace_and_collapse() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_shell(&mut state);
    let first = r3_changes_workspace();
    let mut second = first.clone();
    second.id = "workspace-second".into();
    second.name = "second".into();
    second.path = "E:/workspaces/second".into();
    second.root_path = "E:/workspaces/second".into();
    state.files.workspaces = vec![first.clone(), second.clone()];
    state.files.current = Some(first);

    update(&mut state, Action::TerminalToggleNavigator);
    assert!(state.terminal.navigator_collapsed);
    update(&mut state, Action::TerminalToggleNavigator);
    assert!(!state.terminal.navigator_collapsed);

    let (profile, _) = *crate::features::terminal::shell_profiles()
        .last()
        .expect("at least one shell profile");
    update(&mut state, Action::TerminalToggleSelectorMenu);
    assert!(state.terminal.selector_menu_open);
    update(
        &mut state,
        Action::TerminalSelectPreferredShell(profile.to_string()),
    );
    assert_eq!(state.terminal.preferred_shell.as_deref(), Some(profile));
    assert!(!state.terminal.selector_menu_open);

    update(&mut state, Action::TerminalToggleSelectorMenu);
    update(
        &mut state,
        Action::TerminalSelectPreferredWorkspace(second.id.clone()),
    );
    assert_eq!(
        state.terminal.preferred_workspace.as_deref(),
        Some(second.id.as_str())
    );
    assert!(!state.terminal.selector_menu_open);
    let effects = update(&mut state, Action::TerminalNewSession);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate {
            shell: Some(shell),
            cwd: Some(cwd),
            ..
        }] if shell == profile && cwd == &second.root_path
    ));
}

#[test]
fn r4b_terminal_selector_menu_renders_profiles_workspaces_and_clicks() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let current = state.files.current.clone().expect("current workspace");
    let mut second = current.clone();
    second.id = "workspace-second".into();
    second.name = "second".into();
    second.root_path = "E:/workspaces/second".into();
    state.files.workspaces = vec![current, second.clone()];
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "terminal-shell-toggle");
    assert!(rt.find("terminal-shell-menu").is_some());
    let (profile, _) = *crate::features::terminal::shell_profiles()
        .last()
        .expect("at least one shell profile");
    assert!(
        rt.find(&format!("terminal-shell-option-{profile}"))
            .is_some()
    );
    assert!(rt.find("terminal-workspace-option-0").is_some());
    assert!(rt.find("terminal-workspace-option-1").is_some());
    click(&mut rt, "terminal-workspace-option-1");
    assert_eq!(
        rt.state.terminal.preferred_workspace.as_deref(),
        Some(second.id.as_str())
    );
    assert!(rt.find("terminal-shell-menu").is_none());
    click(&mut rt, "terminal-shell-toggle");
    click(&mut rt, &format!("terminal-shell-option-{profile}"));
    assert_eq!(rt.state.terminal.preferred_shell.as_deref(), Some(profile));
    assert!(rt.find("terminal-shell-menu").is_none());
}

#[test]
fn r4b_terminal_profiles_load_dynamic_choices_and_fallback_on_failure() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    state.terminal.preferred_shell = Some("powershell".into());
    let effects = update(&mut state, Action::TerminalProfilesRequest);
    assert!(matches!(effects.as_slice(), [Effect::TerminalProfiles]));
    assert!(state.terminal.profiles_loading);
    assert!(update(&mut state, Action::TerminalProfilesRequest).is_empty());

    let effects = update(
        &mut state,
        Action::TerminalProfilesLoaded(vec!["pwsh".into(), "cmd".into(), "bogus".into()]),
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert!(state.terminal.profiles_loaded);
    assert!(!state.terminal.profiles_loading);
    assert_eq!(
        state.terminal.available_profiles,
        vec!["pwsh".to_string(), "cmd".to_string()]
    );
    assert!(state.terminal.preferred_shell.is_none());
    assert!(state.terminal.profile_available("pwsh"));
    assert!(!state.terminal.profile_available("powershell"));
    assert!(
        update(
            &mut state,
            Action::TerminalSelectPreferredShell("powershell".into())
        )
        .is_empty()
    );
    let effects = update(
        &mut state,
        Action::TerminalSelectPreferredShell("pwsh".into()),
    );
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert_eq!(state.terminal.preferred_shell.as_deref(), Some("pwsh"));

    let mut failed = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut failed);
    let effects = update(&mut failed, Action::TerminalProfilesRequest);
    assert!(matches!(effects.as_slice(), [Effect::TerminalProfiles]));
    update(
        &mut failed,
        Action::TerminalProfilesFailed("network down".into()),
    );
    assert!(!failed.terminal.profiles_loaded);
    assert!(!failed.terminal.profiles_loading);
    assert_eq!(
        failed.terminal.profiles_error.as_deref(),
        Some("network down")
    );
    let fallback: Vec<String> = crate::features::terminal::shell_profiles()
        .iter()
        .map(|(profile, _)| (*profile).to_string())
        .collect();
    assert_eq!(failed.terminal.profile_ids(), fallback);
}

#[test]
fn r4b_terminal_profile_menu_renders_detected_options_only() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    state.terminal.profiles_loaded = true;
    state.terminal.available_profiles = vec!["pwsh".into(), "cmd".into()];
    state.terminal.preferred_shell = None;
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "terminal-shell-toggle");
    assert!(rt.find("terminal-shell-option-pwsh").is_some());
    assert!(rt.find("terminal-shell-option-cmd").is_some());
    assert!(rt.find("terminal-shell-option-powershell").is_none());
    assert!(rt.find("terminal-shell-option-bash").is_none());
    click(&mut rt, "terminal-shell-option-pwsh");
    assert_eq!(rt.state.terminal.preferred_shell.as_deref(), Some("pwsh"));
    assert!(rt.find("terminal-shell-menu").is_none());
}

#[test]
fn r4b_terminal_close_all_kills_only_panel_sessions_and_preserves_center_tab() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_center_terminal(&mut state);
    assert_eq!(state.terminal.sessions.len(), 3);
    let effects = update(&mut state, Action::TerminalCloseAll);
    assert_eq!(effects.len(), 3);
    assert_eq!(
        effects
            .iter()
            .filter(|effect| matches!(effect, Effect::TerminalKill { .. }))
            .count(),
        2
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert_eq!(state.terminal.sessions.len(), 1);
    assert_eq!(state.terminal.sessions[0].session_id, "term-center-fixture");
    assert!(state.terminal.snapshots.contains_key("term-center-fixture"));
    assert_eq!(state.terminal.snapshots.len(), 1);
    assert!(
        state
            .terminal
            .center_sessions
            .contains("term-center-fixture")
    );
    assert!(state.terminal.active_session_id.is_none());
    assert!(state.terminal.active_session().is_none());
    assert_eq!(
        state
            .shell
            .active_center_tab()
            .and_then(|tab| tab.ref_id.as_deref()),
        Some("term-center-fixture")
    );
    let mut state = state;
    state.shell.active_tool = ToolId::Terminal;
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("center-terminal-screen").is_some());
    assert!(rt.find("terminal-empty").is_some());
    assert!(rt.find("terminal-screen").is_none());
}
