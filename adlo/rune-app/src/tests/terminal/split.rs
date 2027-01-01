use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;

#[test]
fn r4b_terminal_split_creates_independent_pane_and_routes_focus_input_resize() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    begin_panel_split_fixture(&mut state, "term-split-new");
    assert_eq!(
        state.terminal.tab_panes.get("term-fixture"),
        Some(&vec![
            "term-fixture".to_string(),
            "term-split-new".to_string()
        ])
    );
    assert_eq!(
        state
            .terminal
            .pane_active
            .get("term-fixture")
            .map(String::as_str),
        Some("term-split-new")
    );
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-split-new")
    );
    assert!(matches!(
        state.terminal.tab_layouts.get("term-fixture"),
        Some(crate::features::terminal::PaneNode::Split {
            orientation: crate::features::terminal::PaneOrientation::Row,
            ..
        })
    ));
    assert_eq!(state.terminal.panel_sessions().count(), 2);

    let effects = update(
        &mut state,
        Action::TerminalFocusPane {
            session_id: "term-fixture".into(),
            center: false,
        },
    );
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-fixture")
    );
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::TerminalSnapshot { .. }))
    );
    state.terminal.input.text = "left pane".into();
    let effects = update(&mut state, Action::TerminalInputSubmit);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalInput { session_id, data }]
            if session_id == "term-fixture" && data == "left pane\r"
    ));
    update(&mut state, Action::TerminalInputSent);
    update(
        &mut state,
        Action::TerminalFocusPane {
            session_id: "term-split-new".into(),
            center: false,
        },
    );
    state.terminal.input.text = "right pane".into();
    let effects = update(&mut state, Action::TerminalInputSubmit);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalInput { session_id, data }]
            if session_id == "term-split-new" && data == "right pane\r"
    ));

    let effects = update(
        &mut state,
        Action::TerminalPaneLayoutMeasured {
            session_id: "term-split-new".into(),
            rect: [300.0, 0.0, 320.0, 360.0],
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalResize { session_id, .. }] if session_id == "term-split-new"
    ));
    let (cols, rows) = state.terminal.pane_viewports["term-split-new"];
    update(
        &mut state,
        Action::TerminalResizeResult {
            session_id: "term-split-new".into(),
            cols,
            rows,
            ok: true,
        },
    );
    assert_ne!(
        state.terminal.sessions[0].cols,
        state.terminal.sessions[2].cols
    );
    update(
        &mut state,
        Action::TerminalTogglePaneMaximized("term-split-new".into()),
    );
    assert_eq!(
        state.terminal.maximized_pane.as_deref(),
        Some("term-split-new")
    );
    update(
        &mut state,
        Action::TerminalTogglePaneMaximized("term-split-new".into()),
    );
    assert!(state.terminal.maximized_pane.is_none());
}

#[test]
fn r4b_terminal_split_close_promotes_root_pane_and_kills_only_that_session() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    begin_panel_split_fixture(&mut state, "term-split-new");
    let effects = update(&mut state, Action::TerminalClosePane("term-fixture".into()));
    assert!(effects.iter().any(
        |effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "term-fixture")
    ));
    assert!(
        !state
            .terminal
            .sessions
            .iter()
            .any(|session| session.session_id == "term-fixture")
    );
    assert_eq!(
        state.terminal.tab_id_for_session("term-split-new"),
        "term-split-new"
    );
    assert_eq!(
        state.terminal.pane_ids("term-split-new"),
        vec!["term-split-new"]
    );
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-split-new")
    );
    assert!(state.terminal.tab_panes.is_empty());
    assert!(state.terminal.tab_layouts.is_empty());
    let effects = update(
        &mut state,
        Action::TerminalClosePane("term-split-new".into()),
    );
    assert!(matches!(
        effects.first(),
        Some(Effect::TerminalKill { session_id }) if session_id == "term-split-new"
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert_eq!(state.terminal.sessions.len(), 1);
    assert_eq!(state.terminal.sessions[0].session_id, "term-fixture-2");
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-fixture-2")
    );
}

#[test]
fn r4b_center_terminal_split_keeps_panel_tabs_and_host_input_independent() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let host = crate::features::terminal::view::host_session(&state, "center-terminal")
        .expect("center active pane");
    assert_eq!(host.session_id, "term-split-fixture-2");
    assert_eq!(state.terminal.panel_sessions().count(), 2);
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-fixture")
    );
    state.terminal.input.text = "panel draft".into();
    state.terminal.center_input.text = "center right pane".into();
    let effects = update(&mut state, Action::TerminalCenterInputSubmit);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalInput { session_id, data }]
            if session_id == "term-split-fixture-2" && data == "center right pane\r"
    ));
    update(&mut state, Action::TerminalInputSent);
    assert_eq!(state.terminal.input.text, "panel draft");
    let effects = update(
        &mut state,
        Action::TerminalFocusPane {
            session_id: "term-center-fixture".into(),
            center: true,
        },
    );
    assert_eq!(
        state
            .terminal
            .pane_active
            .get("term-center-fixture")
            .map(String::as_str),
        Some("term-center-fixture")
    );
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::TerminalInput { .. }))
    );
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-fixture")
    );
    let effects = update(
        &mut state,
        Action::TerminalClosePane("term-split-fixture-2".into()),
    );
    assert!(effects.iter().any(
        |effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "term-split-fixture-2")
    ));
    let tab = state
        .shell
        .center_tabs
        .iter()
        .find(|tab| tab.id == "center-terminal")
        .expect("center tab");
    assert_eq!(tab.ref_id.as_deref(), Some("term-center-fixture"));
    assert_eq!(state.terminal.panel_sessions().count(), 2);
    assert_eq!(state.terminal.sessions.len(), 3);
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-fixture")
    );
}

#[test]
fn r4b_terminal_split_scene_renders_two_panes_and_measures_resize() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "center-terminal-split-body",
        "center-terminal-pane-term-center-fixture",
        "center-terminal-pane-term-center-fixture-screen",
        "center-terminal-pane-term-center-fixture-line-0",
        "center-terminal-pane-term-center-fixture-maximize",
        "center-terminal-pane-term-center-fixture-close",
        "center-terminal-pane-term-split-fixture-2",
        "center-terminal-pane-term-split-fixture-2-screen",
        "center-terminal-pane-term-split-fixture-2-line-1",
        "center-terminal-pane-term-split-fixture-2-maximize",
        "center-terminal-pane-term-split-fixture-2-close",
        "center-terminal-input",
        "center-terminal-send",
    ] {
        assert!(rt.find(key).is_some(), "split scene key missing: {key}");
    }
    assert!(rt.find("center-terminal-screen").is_none());
    rt.frame(0.0);
    let left = rect(&rt, "center-terminal-pane-term-center-fixture-screen");
    let right = rect(&rt, "center-terminal-pane-term-split-fixture-2-screen");
    assert!(left[0] < right[0], "left pane precedes right pane");
    assert!((left[2] - right[2]).abs() < 2.0, "equal split widths");
    assert!((left[1] - right[1]).abs() < 2.0, "aligned split tops");
    assert!(
        rt.state
            .terminal
            .pane_rects
            .contains_key("term-center-fixture")
    );
    assert!(
        rt.state
            .terminal
            .pane_rects
            .contains_key("term-split-fixture-2")
    );
    assert!(
        rt.state
            .terminal
            .pane_viewports
            .contains_key("term-split-fixture-2")
    );
    assert!(rt.state.terminal.pane_viewports["term-center-fixture"].0 != 48);
}
