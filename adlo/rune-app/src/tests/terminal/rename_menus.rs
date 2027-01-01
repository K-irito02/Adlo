use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::update;

#[test]
fn r4b_terminal_rename_commits_trims_cancels_and_cleans_closed_session() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal(&mut state);
    assert_eq!(
        state.terminal.session_label("term-fixture").as_deref(),
        Some("PowerShell")
    );
    update(
        &mut state,
        Action::TerminalBeginRename("term-fixture".into()),
    );
    assert_eq!(
        state.terminal.renaming_session_id.as_deref(),
        Some("term-fixture")
    );
    assert_eq!(state.terminal.rename_input.text, "PowerShell");
    state.terminal.rename_input.text = "  Build Shell  ".into();
    update(&mut state, Action::TerminalRenameSubmit);
    assert_eq!(
        state.terminal.session_label("term-fixture").as_deref(),
        Some("Build Shell")
    );
    assert!(state.terminal.renaming_session_id.is_none());

    update(
        &mut state,
        Action::TerminalBeginRename("term-fixture-2".into()),
    );
    state.terminal.rename_input.text = "   ".into();
    update(&mut state, Action::TerminalRenameSubmit);
    assert_eq!(
        state.terminal.session_label("term-fixture-2").as_deref(),
        Some("PowerShell 2")
    );

    update(
        &mut state,
        Action::TerminalBeginRename("term-fixture".into()),
    );
    assert_eq!(state.terminal.rename_input.text, "Build Shell");
    state.terminal.rename_input.text = "Other".into();
    update(&mut state, Action::TerminalRenameCancel);
    assert_eq!(
        state.terminal.session_label("term-fixture").as_deref(),
        Some("Build Shell")
    );
    assert!(state.terminal.renaming_session_id.is_none());

    update(
        &mut state,
        Action::TerminalCloseSession("term-fixture".into()),
    );
    assert!(!state.terminal.session_titles.contains_key("term-fixture"));
    assert_eq!(
        state.terminal.active_session_id.as_deref(),
        Some("term-fixture-2")
    );
}

#[test]
fn r4b_terminal_rename_scene_renders_inline_input_without_close_button() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_rename(&mut state);
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("terminal-tab-0").is_some());
    assert!(rt.find("terminal-rename-input").is_some());
    assert!(rt.find("terminal-tab-1").is_some());
    assert!(rt.find("terminal-tab-center-0").is_none());
    assert!(rt.find("terminal-tab-close-0").is_none());
}

#[test]
fn r4b_terminal_tab_menu_moves_to_center_and_rename_stays_panel_only() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    let expected = {
        let (x, y) = rt.find("terminal-tab-0").expect("tab");
        [x, y]
    };
    right_click(&mut rt, "terminal-tab-0");
    let menu = rt.state.terminal.tab_menu.clone().expect("tab menu");
    assert_eq!(menu.session_id, "term-fixture");
    assert_eq!((menu.x, menu.y), (expected[0], expected[1]));
    for key in [
        "terminal-tab-menu",
        "terminal-tab-menu-scrim",
        "terminal-tab-menu-rename",
        "terminal-tab-menu-center",
        "terminal-tab-menu-delete",
    ] {
        assert!(rt.find(key).is_some(), "tab menu key missing: {key}");
    }
    // "Show in middle area" moves ownership to the center strip and clamps
    // the panel active tab to the remaining panel session.
    click(&mut rt, "terminal-tab-menu-center");
    assert!(rt.find("terminal-tab-menu").is_none());
    assert_eq!(rt.state.terminal.sessions.len(), 2);
    assert!(rt.state.terminal.center_sessions.contains("term-fixture"));
    assert_eq!(
        rt.state
            .shell
            .active_center_tab()
            .and_then(|tab| tab.ref_id.as_deref()),
        Some("term-fixture")
    );
    assert_eq!(
        rt.state.terminal.active_session_id.as_deref(),
        Some("term-fixture-2")
    );
    assert!(rt.find("terminal-tab-0").is_some());
    assert_eq!(rt.find("terminal-tab-1"), None);

    right_click(&mut rt, "terminal-tab-0");
    click(&mut rt, "terminal-tab-menu-rename");
    assert!(rt.state.terminal.tab_menu.is_none());
    assert_eq!(
        rt.state.terminal.renaming_session_id.as_deref(),
        Some("term-fixture-2")
    );
    assert_eq!(focused_key(&rt).as_deref(), Some("terminal-rename-input"));
}

#[test]
fn r4b_terminal_tab_menu_targets_inactive_tab_and_delete_uses_close_flow() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    right_click(&mut rt, "terminal-tab-1");
    assert_eq!(
        rt.state
            .terminal
            .tab_menu
            .as_ref()
            .map(|menu| menu.session_id.as_str()),
        Some("term-fixture-2")
    );
    assert_eq!(
        rt.state.terminal.active_session_id.as_deref(),
        Some("term-fixture")
    );
    click(&mut rt, "terminal-tab-menu-delete");
    assert!(rt.state.terminal.tab_menu.is_none());
    assert_eq!(rt.state.terminal.sessions.len(), 1);
    assert_eq!(
        rt.state.terminal.sessions[0].session_id.as_str(),
        "term-fixture"
    );
    assert!(rt.find("terminal-tab-menu").is_none());
    assert!(rt.find("terminal-tab-1").is_none());
}

#[test]
fn r4b_terminal_tab_menu_closes_from_scrim_and_other_terminal_menus() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal(&mut state);
    update(
        &mut state,
        Action::TerminalOpenTabMenu {
            session_id: "term-fixture-2".into(),
            x: 920.0,
            y: 210.0,
        },
    );
    update(
        &mut state,
        Action::TerminalOpenTabMenu {
            session_id: "missing".into(),
            x: 0.0,
            y: 0.0,
        },
    );
    assert_eq!(
        state
            .terminal
            .tab_menu
            .as_ref()
            .map(|menu| menu.session_id.as_str()),
        Some("term-fixture-2")
    );
    update(
        &mut state,
        Action::TerminalToggleMoreMenu {
            prefix: "terminal".into(),
        },
    );
    assert!(state.terminal.tab_menu.is_none());
    assert!(state.terminal.more_menu_open);
    update(
        &mut state,
        Action::TerminalOpenTabMenu {
            session_id: "term-fixture".into(),
            x: 920.0,
            y: 170.0,
        },
    );
    assert!(!state.terminal.more_menu_open);
    assert!(state.terminal.tab_menu.is_some());
    update(&mut state, Action::TerminalToggleSelectorMenu);
    assert!(state.terminal.tab_menu.is_none());
    assert!(state.terminal.selector_menu_open);
    update(
        &mut state,
        Action::TerminalOpenTabMenu {
            session_id: "term-fixture".into(),
            x: 920.0,
            y: 170.0,
        },
    );
    update(
        &mut state,
        Action::TerminalBeginRename("term-fixture".into()),
    );
    assert!(state.terminal.tab_menu.is_none());

    let mut fresh = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut fresh);
    let mut rt = runtime(fresh, 1280.0, 800.0);
    right_click(&mut rt, "terminal-tab-0");
    assert!(rt.find("terminal-tab-menu").is_some());
    click(&mut rt, "terminal-tab-menu-scrim");
    assert!(rt.state.terminal.tab_menu.is_none());
    assert!(rt.find("terminal-tab-menu").is_none());
}
