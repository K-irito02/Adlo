use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::state::ToolId;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use adlo_protocol::TerminalSessionInfo;

#[test]
fn r4b_terminal_more_menu_scene_toggles_font_and_closes_on_actions() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_more_menu(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.frame(0.0);
    for key in [
        "terminal-more",
        "terminal-more-menu",
        "terminal-more-menu-scrim",
        "terminal-more-pane-borders",
        "terminal-more-active-highlight",
        "terminal-more-font-increase",
        "terminal-more-font-decrease",
        "terminal-more-font-reset",
        "terminal-more-kill",
    ] {
        assert!(rt.find(key).is_some(), "more menu key missing: {key}");
    }
    let initial_line_height = rect(&rt, "terminal-line-0")[3];
    let initial_grid = crate::features::terminal::view::grid_for_rect(rect(&rt, "terminal-screen"));
    assert_eq!(rt.state.terminal.viewport, Some(initial_grid));

    click(&mut rt, "terminal-more-font-reset");
    assert_eq!(rt.state.terminal.display.font_size, 13);
    assert!(rt.find("terminal-more-menu").is_some());

    click(&mut rt, "terminal-more-pane-borders");
    assert!(!rt.state.terminal.display.show_pane_borders);
    assert!(rt.find("terminal-more-menu").is_some());

    click(&mut rt, "terminal-more-active-highlight");
    assert!(rt.state.terminal.display.show_active_highlight);
    assert!(rt.find("terminal-more-menu").is_some());
    rt.frame(0.016);
    assert!(rt.find("terminal-active-frame").is_some());

    click(&mut rt, "terminal-more-font-increase");
    rt.frame(0.0);
    rt.frame(0.016);
    assert_eq!(rt.state.terminal.display.font_size, 14);
    assert!(rt.find("terminal-more-menu").is_some());
    let expected_grid =
        crate::features::terminal::view::grid_for_rect_with_font(rect(&rt, "terminal-screen"), 14);
    assert_eq!(rt.state.terminal.viewport, Some(expected_grid));
    let raised_line_height = rect(&rt, "terminal-line-0")[3];
    assert!(
        raised_line_height > initial_line_height,
        "font increase must grow terminal rows: before={initial_line_height}, after={raised_line_height}, font={}",
        rt.state.terminal.display.font_size
    );

    click(&mut rt, "terminal-more-font-reset");
    rt.frame(0.0);
    assert_eq!(rt.state.terminal.display.font_size, 13);
    assert_eq!(rt.state.terminal.viewport, Some(initial_grid));

    click(&mut rt, "terminal-more-menu-scrim");
    assert!(!rt.state.terminal.more_menu_open);
    assert!(rt.find("terminal-more-menu").is_none());

    click(&mut rt, "terminal-more");
    assert!(rt.find("terminal-more-menu").is_some());
    click(&mut rt, "terminal-more-kill");
    assert!(!rt.state.terminal.more_menu_open);
    assert!(rt.state.terminal.error.is_some());
}

#[test]
fn r4b_terminal_more_menu_belongs_to_one_host_and_center_menu_closes() {
    let mut state = AppState::new(None, None);
    scenes::scene_center_terminal(&mut state);
    state.shell.active_tool = ToolId::Files;
    update(
        &mut state,
        Action::TerminalToggleMoreMenu {
            prefix: "terminal".into(),
        },
    );
    assert!(state.terminal.more_menu_open_for("terminal"));
    update(
        &mut state,
        Action::TerminalToggleMoreMenu {
            prefix: "center-terminal".into(),
        },
    );
    assert!(state.terminal.more_menu_open_for("center-terminal"));
    assert!(!state.terminal.more_menu_open_for("terminal"));

    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("center-terminal-more-menu").is_some());
    assert!(rt.find("center-terminal-more-menu-scrim").is_some());
    assert!(rt.find("terminal-more-menu").is_none());
    for key in [
        "center-terminal-more-pane-borders",
        "center-terminal-more-active-highlight",
        "center-terminal-more-font-increase",
        "center-terminal-more-font-decrease",
        "center-terminal-more-font-reset",
        "center-terminal-more-kill",
    ] {
        assert!(rt.find(key).is_some(), "center more key missing: {key}");
    }
    click(&mut rt, "center-terminal-more-menu-scrim");
    assert!(!rt.state.terminal.more_menu_open);
    assert!(rt.find("center-terminal-more-menu").is_none());
}

#[test]
fn r4b_terminal_more_menu_persists_display_toggles_and_reflows_font() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    assert!(
        update(
            &mut state,
            Action::TerminalToggleMoreMenu {
                prefix: "terminal".into()
            }
        )
        .is_empty()
    );
    assert!(state.terminal.more_menu_open_for("terminal"));
    update(
        &mut state,
        Action::TerminalToggleMoreMenu {
            prefix: "center-terminal".into(),
        },
    );
    assert!(state.terminal.more_menu_open_for("center-terminal"));
    assert!(!state.terminal.more_menu_open_for("terminal"));
    update(
        &mut state,
        Action::TerminalToggleMoreMenu {
            prefix: "center-terminal".into(),
        },
    );
    assert!(!state.terminal.more_menu_open);

    let effects = update(&mut state, Action::TerminalTogglePaneBorders);
    assert!(!state.terminal.display.show_pane_borders);
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    let Effect::PersistUiState(ui) = &effects[0] else {
        unreachable!()
    };
    let terminal_prefs = &ui.shell.as_ref().expect("shell snapshot")["terminal"];
    assert_eq!(terminal_prefs["fontSize"], 13);
    assert_eq!(terminal_prefs["showPaneBorders"], false);
    assert_eq!(terminal_prefs["showActiveHighlight"], false);

    let effects = update(&mut state, Action::TerminalToggleActiveHighlight);
    assert!(state.terminal.display.show_active_highlight);
    let Effect::PersistUiState(ui) = &effects[0] else {
        panic!("toggle must persist UI state");
    };
    let terminal_prefs = &ui.shell.as_ref().expect("shell snapshot")["terminal"];
    assert_eq!(terminal_prefs["showPaneBorders"], false);
    assert_eq!(terminal_prefs["showActiveHighlight"], true);

    let measured = [0.0, 0.0, 600.0, 500.0];
    let base_grid = crate::features::terminal::view::grid_for_rect_with_font(measured, 13);
    assert_ne!(
        base_grid,
        (48, 32),
        "fixture rect must differ from PTY size"
    );
    let effects = update(
        &mut state,
        Action::TerminalLayoutMeasured { rect: measured },
    );
    assert_eq!(state.terminal.viewport, Some(base_grid));
    let Effect::TerminalResize {
        session_id,
        cols,
        rows,
    } = &effects[0]
    else {
        panic!("measured layout must resize the active PTY");
    };
    assert_eq!(session_id, "term-fixture");
    assert_eq!((*cols, *rows), base_grid);
    assert!(
        state
            .terminal
            .resize_pending
            .as_ref()
            .is_some_and(|pending| pending.session_id == "term-fixture"
                && (pending.cols, pending.rows) == base_grid)
    );

    let effects = update(&mut state, Action::TerminalFontIncrease);
    assert_eq!(state.terminal.display.font_size, 14);
    assert!(matches!(effects.first(), Some(Effect::PersistUiState(_))));
    let raised_grid = crate::features::terminal::view::grid_for_rect_with_font(measured, 14);
    assert_eq!(state.terminal.viewport, Some(raised_grid));
    let Effect::TerminalResize {
        session_id,
        cols,
        rows,
    } = &effects[1]
    else {
        panic!("font increase must resize the PTY with new cell metrics");
    };
    assert_eq!(session_id, "term-fixture");
    assert_eq!((*cols, *rows), raised_grid);
    assert!(
        state
            .terminal
            .resize_pending
            .as_ref()
            .is_some_and(|pending| pending.session_id == "term-fixture"
                && (pending.cols, pending.rows) == raised_grid)
    );

    let effects = update(
        &mut state,
        Action::TerminalResizeResult {
            session_id: "term-fixture".into(),
            cols: base_grid.0,
            rows: base_grid.1,
            ok: true,
        },
    );
    assert!(effects.is_empty());
    assert!(
        state
            .terminal
            .resize_pending
            .as_ref()
            .is_some_and(|pending| (pending.cols, pending.rows) == raised_grid),
        "an older in-flight resize must not clear the newer pending request"
    );
    let active = state.terminal.active_session().expect("active session");
    assert_eq!((active.cols, active.rows), (48, 32));

    let effects = update(
        &mut state,
        Action::TerminalResizeResult {
            session_id: "term-fixture".into(),
            cols: raised_grid.0,
            rows: raised_grid.1,
            ok: true,
        },
    );
    assert!(effects.is_empty());
    assert!(state.terminal.resize_pending.is_none());
    let active = state.terminal.active_session().expect("active session");
    assert_eq!((active.cols, active.rows), raised_grid);
    let snapshot = state.terminal.active_snapshot().expect("active snapshot");
    assert_eq!((snapshot.cols, snapshot.rows), raised_grid);
    assert!(state.terminal.next_poll_at.is_none());

    state.terminal.display.font_size = 24;
    assert!(update(&mut state, Action::TerminalFontIncrease).is_empty());
    assert_eq!(state.terminal.display.font_size, 24);
    let effects = update(&mut state, Action::TerminalFontReset);
    assert_eq!(state.terminal.display.font_size, 13);
    assert_eq!(state.terminal.viewport, Some(base_grid));
    let Effect::TerminalResize { cols, rows, .. } = &effects[1] else {
        panic!("font reset must resize back to the base grid");
    };
    assert_eq!((*cols, *rows), base_grid);

    state.terminal.display.font_size = 10;
    assert!(update(&mut state, Action::TerminalFontDecrease).is_empty());
    assert_eq!(state.terminal.display.font_size, 10);
    state.terminal.resize_pending = None;
    assert!(update(&mut state, Action::TerminalFontReset).len() == 2);
    assert!(update(&mut state, Action::TerminalFontReset).is_empty());

    state
        .terminal
        .restore_preferences(crate::features::terminal::TerminalPreferences {
            display: crate::features::terminal::TerminalDisplayPreferences {
                font_size: 99,
                show_pane_borders: false,
                show_active_highlight: true,
            },
            ..Default::default()
        });
    assert_eq!(state.terminal.display.font_size, 24);
    assert!(!state.terminal.display.show_pane_borders);
    assert!(state.terminal.display.show_active_highlight);
}

#[test]
fn r4b_terminal_more_menu_restart_replaces_active_pty_and_keeps_title() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    state
        .terminal
        .session_titles
        .insert("term-fixture".into(), "Build shell".into());
    update(
        &mut state,
        Action::TerminalToggleMoreMenu {
            prefix: "terminal".into(),
        },
    );
    let effects = update(&mut state, Action::TerminalRestartSession);
    assert!(!state.terminal.more_menu_open);
    assert_eq!(effects.len(), 2);
    let Effect::TerminalKill { session_id } = &effects[0] else {
        panic!("restart must stop the old PTY first");
    };
    assert_eq!(session_id, "term-fixture");
    let Effect::TerminalCreate {
        shell,
        cwd,
        cols,
        rows,
    } = &effects[1]
    else {
        panic!("restart must create a replacement PTY");
    };
    assert_eq!(shell.as_deref(), Some("powershell"));
    assert_eq!(cwd.as_deref(), Some("E:/workspaces/adlo-demo"));
    assert_eq!((*cols, *rows), (48, 32));
    assert!(state.terminal.creating);
    assert!(state.terminal.loading);
    assert!(
        state
            .terminal
            .restarting
            .as_ref()
            .is_some_and(|pending| pending.old_session_id == "term-fixture"
                && pending.title.as_deref() == Some("Build shell"))
    );
    assert!(!state.terminal.snapshots.contains_key("term-fixture"));
    assert!(
        !state
            .terminal
            .sessions
            .iter()
            .find(|session| session.session_id == "term-fixture")
            .expect("old session placeholder")
            .running
    );

    let replacement = TerminalSessionInfo {
        session_id: "term-restarted".into(),
        shell: "powershell".into(),
        cwd: "E:/workspaces/adlo-demo".into(),
        cols: 48,
        rows: 32,
        running: true,
        exit_code: None,
    };
    let effects = update(&mut state, Action::TerminalSessionCreated(replacement));
    assert!(matches!(
        effects.first(),
        Some(Effect::TerminalSnapshot { session_id }) if session_id == "term-restarted"
    ));
    assert!(state.terminal.restarting.is_none());
    assert!(!state.terminal.discard_next_create);
    assert!(!state.terminal.creating);
    assert!(state.terminal.loading);
    assert_eq!(state.terminal.sessions.len(), 2);
    assert!(
        !state
            .terminal
            .sessions
            .iter()
            .any(|session| session.session_id == "term-fixture")
    );
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-restarted")
    );
    assert_eq!(
        state.terminal.session_label("term-restarted").as_deref(),
        Some("Build shell")
    );
    assert!(!state.terminal.session_titles.contains_key("term-fixture"));
}

#[test]
fn r4b_terminal_more_menu_close_all_discards_an_inflight_restart() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    update(&mut state, Action::TerminalRestartSession);
    assert!(state.terminal.restarting.is_some());
    let effects = update(&mut state, Action::TerminalCloseAll);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "term-fixture-2")),
        "close all must still kill the other running PTY"
    );
    assert!(state.terminal.sessions.is_empty());
    assert!(state.terminal.restarting.is_none());
    assert!(state.terminal.discard_next_create);

    let replacement = TerminalSessionInfo {
        session_id: "term-orphan".into(),
        shell: "powershell".into(),
        cwd: "E:/workspaces/adlo-demo".into(),
        cols: 48,
        rows: 32,
        running: true,
        exit_code: None,
    };
    let effects = update(&mut state, Action::TerminalSessionCreated(replacement));
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalKill { session_id }] if session_id == "term-orphan"
    ));
    assert!(state.terminal.sessions.is_empty());
    assert!(!state.terminal.creating);
    assert!(!state.terminal.loading);
    assert!(!state.terminal.discard_next_create);
    assert!(state.terminal.restarting.is_none());
}
