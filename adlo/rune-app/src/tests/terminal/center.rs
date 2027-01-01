use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::state::CenterTabKind;
use crate::app::state::ToolId;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use adlo_protocol::TerminalSessionInfo;
use adlo_protocol::TerminalSnapshot;

#[test]
fn r4b_center_open_terminal_converts_launcher_and_shares_session_views() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_shell(&mut state);
    let effects = update(&mut state, Action::CenterOpenTerminal);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    let tab = state
        .shell
        .active_center_tab()
        .expect("active center tab")
        .clone();
    assert_eq!(tab.kind, CenterTabKind::Terminal);
    assert!(tab.ref_id.is_none());
    assert!(state.terminal.center_chooser_open);

    let effects = update(&mut state, Action::TerminalCenterCreate);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate { .. }]
    ));
    assert!(!state.terminal.center_chooser_open);
    let info = TerminalSessionInfo {
        session_id: "term-center".into(),
        shell: "cmd".into(),
        cwd: "E:/workspaces/adlo-demo".into(),
        cols: 48,
        rows: 32,
        running: true,
        exit_code: None,
    };
    let effects = update(&mut state, Action::TerminalSessionCreated(info));
    assert!(matches!(
        effects.first(),
        Some(Effect::TerminalSnapshot { session_id }) if session_id == "term-center"
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert_eq!(
        state
            .shell
            .active_center_tab()
            .and_then(|tab| tab.ref_id.as_deref()),
        Some("term-center")
    );
    assert!(state.terminal.center_sessions.contains("term-center"));
    assert!(state.terminal.active_session().is_none());
    let snapshot = TerminalSnapshot {
        session_id: "term-center".into(),
        revision: 2,
        running: true,
        exit_code: None,
        cols: 48,
        rows: 32,
        lines: vec!["shared terminal".into()],
        scrollback: Vec::new(),
        cursor_row: 0,
        cursor_col: 16,
        ..Default::default()
    };
    update(&mut state, Action::TerminalSnapshotLoaded(snapshot));
    state.shell.active_tool = ToolId::Terminal;
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "center-terminal-panel",
        "center-terminal-toolbar",
        "center-terminal-layout-toggle",
        "center-terminal-layout-equal",
        "center-terminal-layout-free",
        "center-terminal-auto-layout",
        "center-terminal-add-pane",
        "center-terminal-custom-layout",
        "center-terminal-more",
        "center-terminal-screen",
        "center-terminal-input",
        "center-terminal-send",
        "center-terminal-region-actions",
        "center-terminal-maximize",
        "center-terminal-kill",
        "terminal-panel",
        "terminal-navigator",
        "terminal-empty",
    ] {
        assert!(rt.find(key).is_some(), "shared terminal key missing: {key}");
    }
    assert!(rt.find("terminal-screen").is_none());
    assert!(rt.find("terminal-input").is_none());
    assert!(rt.find("center-terminal-navigator").is_none());
    assert!(rt.find("terminal-navigator").is_some());
    rt.frame(0.0);
    let center_grid =
        crate::features::terminal::view::grid_for_rect(rect(&rt, "center-terminal-screen"));
    assert_eq!(rt.state.terminal.viewport, Some(center_grid));
}

#[test]
fn r4b_entry_terminal_button_is_enabled_and_converts_active_tab() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "entry-open-terminal");
    assert_eq!(
        rt.state.shell.active_center_tab().map(|tab| tab.kind),
        Some(CenterTabKind::Terminal)
    );
    assert!(rt.state.terminal.center_chooser_open);
    assert!(rt.find("center-terminal-panel").is_some());
    assert!(rt.find("center-terminal-chooser-card").is_some());
    assert!(rt.find("center-terminal-return-entry").is_some());
    assert!(rt.find("center-terminal-type").is_some());
    assert!(rt.find("center-terminal-workspace").is_some());
    assert!(rt.find("center-terminal-create").is_some());
    assert!(rt.find("center-terminal-toolbar").is_none());
    assert!(rt.find("center-terminal-empty").is_none());
    assert!(rt.find("center-tab-placeholder").is_none());
    click(&mut rt, "center-terminal-return-entry");
    assert!(!rt.state.terminal.center_chooser_open);
    assert_eq!(
        rt.state.shell.active_center_tab().map(|tab| tab.kind),
        Some(CenterTabKind::Launcher)
    );
    assert!(rt.find("center-entry-page").is_some());
}

#[test]
fn r4b_center_chooser_create_and_return_entry_use_real_preferences() {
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
    let (profile, _) = *crate::features::terminal::shell_profiles()
        .last()
        .expect("at least one shell profile");
    update(
        &mut state,
        Action::TerminalSelectCenterShell(profile.to_string()),
    );
    update(
        &mut state,
        Action::TerminalSelectCenterWorkspace(second.id.clone()),
    );
    assert!(state.terminal.preferred_shell.is_none());
    assert!(state.terminal.preferred_workspace.is_none());
    assert_eq!(
        state.terminal.center_terminal_profile.as_deref(),
        Some(profile)
    );
    assert_eq!(
        state.terminal.center_workspace_id.as_deref(),
        Some(second.id.as_str())
    );
    let effects = update(&mut state, Action::CenterOpenTerminal);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert!(state.terminal.center_chooser_open);
    assert!(
        state
            .shell
            .active_center_tab()
            .is_some_and(|tab| tab.kind == CenterTabKind::Terminal && tab.ref_id.is_none())
    );

    let effects = update(&mut state, Action::TerminalCenterCreate);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate {
            shell: Some(shell),
            cwd: Some(cwd),
            ..
        }] if shell == profile && cwd == &second.root_path
    ));
    assert!(!state.terminal.center_chooser_open);
    assert!(state.terminal.creating);

    let info = TerminalSessionInfo {
        session_id: "term-center-chooser".into(),
        shell: profile.into(),
        cwd: second.root_path.clone(),
        cols: 48,
        rows: 32,
        running: true,
        exit_code: None,
    };
    update(&mut state, Action::TerminalSessionCreated(info));
    let center_tab_id = state
        .shell
        .active_center_tab()
        .map(|tab| tab.id.clone())
        .expect("center tab");
    assert_eq!(
        state
            .shell
            .active_center_tab()
            .and_then(|tab| tab.ref_id.as_deref()),
        Some("term-center-chooser")
    );
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("center-terminal-toolbar").is_some());
    assert!(rt.find("center-terminal-chooser-card").is_none());
    assert!(
        rt.find(&format!("center-tab-return-{center_tab_id}"))
            .is_some(),
        "a bound center terminal tab exposes show-in-right-panel"
    );

    let mut state = rt.state;
    let effects = update(
        &mut state,
        Action::TerminalCenterReturnToPanel(center_tab_id.clone()),
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert!(!state.terminal.center_chooser_open);
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-center-chooser")
    );
    assert!(
        !state
            .terminal
            .center_sessions
            .contains("term-center-chooser")
    );
    assert_eq!(state.terminal.sessions.len(), 1);
    assert!(
        state
            .shell
            .active_center_tab()
            .is_some_and(|tab| tab.kind == CenterTabKind::Launcher && tab.ref_id.is_none())
    );
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("center-entry-page").is_some());
    assert!(rt.find("center-terminal-chooser-card").is_none());
}

#[test]
fn r4b_center_session_drafts_snapshots_and_kill_are_host_scoped() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_center_terminal(&mut state);
    assert_eq!(state.terminal.sessions.len(), 3);
    assert_eq!(state.terminal.panel_sessions().count(), 2);
    assert_eq!(
        state
            .terminal
            .active_session()
            .map(|s| s.session_id.as_str()),
        Some("term-fixture")
    );
    assert_eq!(
        crate::features::terminal::view::host_snapshot(&state, "center-terminal")
            .map(|snapshot| snapshot.lines[0].as_str()),
        Some("Adlo Center Terminal")
    );
    assert_eq!(
        crate::features::terminal::view::host_snapshot(&state, "terminal")
            .map(|snapshot| snapshot.lines[0].as_str()),
        Some("Adlo Terminal")
    );

    state.terminal.loading = true;
    let panel_snapshot = state
        .terminal
        .snapshots
        .get("term-fixture")
        .cloned()
        .expect("panel snapshot");
    update(&mut state, Action::TerminalSnapshotLoaded(panel_snapshot));
    assert!(
        state.terminal.loading,
        "a panel snapshot must not settle the visible center host"
    );
    let center_snapshot = state
        .terminal
        .snapshots
        .get("term-center-fixture")
        .cloned()
        .expect("center snapshot");
    update(&mut state, Action::TerminalSnapshotLoaded(center_snapshot));
    assert!(!state.terminal.loading);

    state.terminal.input = rune::TextEdit::new("panel draft");
    state.terminal.center_input = rune::TextEdit::new("center draft");
    let effects = update(&mut state, Action::TerminalCenterInputSubmit);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalInput { session_id, data }]
            if session_id == "term-center-fixture" && data == "center draft\r"
    ));
    assert_eq!(state.terminal.input.text, "panel draft");
    assert!(state.terminal.center_input.text.is_empty());
    assert!(state.terminal.pending_input_center);
    update(
        &mut state,
        Action::TerminalInputFailed("network down".into()),
    );
    assert_eq!(state.terminal.center_input.text, "center draft");
    assert_eq!(state.terminal.input.text, "panel draft");
    assert!(!state.terminal.pending_input_center);

    state.terminal.center_input = rune::TextEdit::new("second center draft");
    update(&mut state, Action::TerminalCenterInputSubmit);
    update(&mut state, Action::TerminalInputSent);
    assert!(!state.terminal.sending);
    assert_eq!(state.terminal.input.text, "panel draft");

    let effects = update(&mut state, Action::TerminalKill);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalKill { session_id }] if session_id == "term-center-fixture"
    ));
    // Both hosts are visible at once; the right panel's own kill and
    // restart controls must stay scoped to the right panel session even
    // though keyboard focus prioritizes the center terminal.
    let effects = update(&mut state, Action::TerminalKillAt("terminal".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalKill { session_id }] if session_id == "term-fixture"
    ));

    let mut restart = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_center_terminal(&mut restart);
    let effects = update(
        &mut restart,
        Action::TerminalRestartSessionAt("center-terminal".into()),
    );
    assert!(matches!(
        effects.first(),
        Some(Effect::TerminalKill { session_id }) if session_id == "term-center-fixture"
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::TerminalCreate { .. }))
    );
    assert!(
        restart
            .terminal
            .restarting
            .as_ref()
            .is_some_and(|pending| pending.center)
    );
    assert_eq!(
        restart.terminal.active_session_id.as_deref(),
        Some("term-fixture")
    );
}

#[test]
fn r4b_center_close_return_and_tab_title_are_independent_from_panel() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_center_terminal(&mut state);
    let effects = update(&mut state, Action::CenterTabClose("center-terminal".into()));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "term-center-fixture"))
    );
    assert_eq!(state.terminal.sessions.len(), 2);
    assert!(!state.terminal.snapshots.contains_key("term-center-fixture"));
    assert!(state.terminal.center_sessions.is_empty());
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-fixture")
    );
    assert_eq!(
        state.shell.active_center_tab().map(|tab| tab.kind),
        Some(CenterTabKind::Launcher)
    );

    let mut returned = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_center_terminal(&mut returned);
    let effects = update(
        &mut returned,
        Action::TerminalCenterReturnToPanel("center-terminal".into()),
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::TerminalKill { .. }))
    );
    assert_eq!(returned.terminal.sessions.len(), 3);
    assert!(
        !returned
            .terminal
            .center_sessions
            .contains("term-center-fixture")
    );
    assert_eq!(
        returned.terminal.active_session_id.as_deref(),
        Some("term-center-fixture")
    );
    assert_eq!(
        returned.shell.active_center_tab().map(|tab| tab.kind),
        Some(CenterTabKind::Launcher)
    );

    let mut titled = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_center_terminal(&mut titled);
    titled.shell.center_tabs.push(crate::app::state::CenterTab {
        id: "center-empty".into(),
        kind: CenterTabKind::Terminal,
        ref_id: None,
    });
    titled.shell.center_active_tab_id = Some("center-empty".into());
    titled.terminal.center_chooser_open = false;
    titled.shell.active_tool = ToolId::Terminal;
    let rt = runtime(titled, 1280.0, 800.0);
    let center_title = rt.state.terminal.session_label("term-center-fixture");
    assert!(
        center_title
            .as_deref()
            .is_some_and(|label| label.starts_with("PowerShell")),
        "center title must come from the bound session: {center_title:?}"
    );
    let language = rt.state.language;
    let tree = rt.accessibility_tree();
    let tab = rect(&rt, "center-tab-center-terminal");
    assert!(
        (tab[0] - 44.0).abs() < 0.01
            && (tab[1] - 4.5).abs() < 0.01
            && (tab[2] - 180.0).abs() < 0.01
            && (tab[3] - 26.0).abs() < 0.01,
        "legacy center tab geometry: {tab:?}"
    );
    let return_button = rect(&rt, "center-tab-return-center-terminal");
    assert!(
        (return_button[0] - 172.0).abs() < 0.01
            && (return_button[1] - 6.5).abs() < 0.01
            && (return_button[2] - 22.0).abs() < 0.01
            && (return_button[3] - 22.0).abs() < 0.01,
        "legacy center tab return button geometry: {return_button:?}"
    );
    let close_button = rect(&rt, "center-tab-close-center-terminal");
    assert!(
        (close_button[0] - 196.0).abs() < 0.01
            && (close_button[1] - 6.5).abs() < 0.01
            && (close_button[2] - 22.0).abs() < 0.01
            && (close_button[3] - 22.0).abs() < 0.01,
        "legacy center tab close button geometry: {close_button:?}"
    );
    assert_eq!(
        a11y_node(&tree, "center-tab-center-empty").label(),
        Some(crate::i18n::t(language, "center.tab.terminal"))
    );
    assert_eq!(
        a11y_node(&tree, "center-tab-center-terminal").label(),
        Some(center_title.as_deref().unwrap())
    );
    assert_eq!(
        a11y_node(&tree, "center-tab-return-center-terminal").label(),
        Some(crate::i18n::t(language, "center.tab.showInRightPanel"))
    );
    assert!(rt.find("center-tab-return-center-empty").is_none());
    for key in ["terminal-tab-0", "terminal-tab-1"] {
        assert!(rt.find(key).is_some(), "panel navigator missing {key}");
    }
    assert!(rt.find("terminal-tab-2").is_none());
}
