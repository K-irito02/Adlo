use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use adlo_protocol::TerminalSessionInfo;

#[test]
fn r4b_recent_clicked_pane_drives_kill_target_and_action_buttons_do_not_activate() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    let tab = "term-center-fixture";
    assert_eq!(
        rt.state.terminal.pane_active.get(tab).map(String::as_str),
        Some("term-split-fixture-2"),
        "the split fixture starts with the right pane active"
    );

    click(&mut rt, "center-terminal-pane-term-center-fixture-maximize");
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.maximized_pane.as_deref(),
        Some("term-center-fixture")
    );
    assert_eq!(
        rt.state.terminal.pane_active.get(tab).map(String::as_str),
        Some("term-split-fixture-2"),
        "maximizing another pane must not make it the kill target"
    );
    click(&mut rt, "center-terminal-pane-term-center-fixture-maximize");
    rt.frame(0.0);
    assert!(rt.state.terminal.maximized_pane.is_none());
    click(&mut rt, "center-terminal-pane-term-center-fixture-actions");
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.pane_active.get(tab).map(String::as_str),
        Some("term-split-fixture-2"),
        "the pane action overlay is excluded from activation like the legacy capture handler"
    );

    click(&mut rt, "center-terminal-pane-term-center-fixture-screen");
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.pane_active.get(tab).map(String::as_str),
        Some("term-center-fixture"),
        "clicking the other pane makes it the most recently clicked pane"
    );

    click(&mut rt, "center-terminal-more");
    rt.frame(0.0);
    assert!(rt.find("center-terminal-more-menu").is_some());
    click(&mut rt, "center-terminal-more-kill");
    rt.frame(0.0);
    let pending = rt
        .state
        .terminal
        .restarting
        .as_ref()
        .expect("kill process restarts the most recently clicked pane");
    assert_eq!(pending.old_session_id, "term-center-fixture");
    assert!(pending.center);
    assert!(
        rt.state.terminal.creating,
        "the kill action immediately starts the replacement shell"
    );
}

#[test]
fn r4b_clicking_an_exited_pane_focuses_and_respawns_the_same_pane() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    if let Some(session) = state
        .terminal
        .sessions
        .iter_mut()
        .find(|session| session.session_id == "term-center-fixture")
    {
        session.running = false;
        session.exit_code = Some(1);
    }
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-center-fixture") {
        snapshot.running = false;
        snapshot.exit_code = Some(1);
    }
    let mut rt = runtime(state, 1280.0, 800.0);
    let tab = "term-center-fixture";
    assert!(
        rt.find("center-terminal-pane-term-center-fixture-exited")
            .is_some()
    );
    click(&mut rt, "center-terminal-pane-term-center-fixture-exited");
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.pane_active.get(tab).map(String::as_str),
        Some("term-center-fixture")
    );
    let pending = rt
        .state
        .terminal
        .restarting
        .as_ref()
        .expect("clicking an exited pane creates a replacement shell");
    assert_eq!(pending.old_session_id, "term-center-fixture");
    assert!(pending.center);
    assert!(rt.state.terminal.creating);
    let effects = update(
        &mut rt.state,
        Action::TerminalSessionCreated(TerminalSessionInfo {
            session_id: "term-respawn".into(),
            shell: "powershell".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        }),
    );
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::TerminalKill { .. })),
        "an already exited pane should not be killed again"
    );
    let respawned_tab = "term-respawn";
    assert_eq!(
        rt.state.terminal.tab_panes.get(respawned_tab),
        Some(&vec![
            "term-respawn".to_string(),
            "term-split-fixture-2".to_string()
        ]),
        "the replacement keeps the pane's position in the layout"
    );
    assert_eq!(
        rt.state
            .terminal
            .pane_active
            .get(respawned_tab)
            .map(String::as_str),
        Some("term-respawn")
    );
    assert_eq!(
        rt.state
            .shell
            .center_tabs
            .iter()
            .find(|tab| tab.id == "center-terminal")
            .and_then(|tab| tab.ref_id.as_deref()),
        Some("term-respawn"),
        "the center tab follows the renamed root pane"
    );
    assert!(!rt.state.terminal.creating);
    assert!(rt.state.terminal.restarting.is_none());

    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    begin_panel_split_fixture(&mut state, "term-panel-exited");
    if let Some(session) = state
        .terminal
        .sessions
        .iter_mut()
        .find(|session| session.session_id == "term-panel-exited")
    {
        session.running = false;
        session.exit_code = Some(1);
    }
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-panel-exited") {
        snapshot.running = false;
        snapshot.exit_code = Some(1);
    }
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("terminal-pane-term-panel-exited-exited").is_some());
    click(&mut rt, "terminal-pane-term-panel-exited-exited");
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.active_session_id.as_deref(),
        Some("term-panel-exited")
    );
    let pending = rt
        .state
        .terminal
        .restarting
        .as_ref()
        .expect("the right panel respawns an exited pane on click");
    assert_eq!(pending.old_session_id, "term-panel-exited");
    assert!(!pending.center);
    assert!(rt.state.terminal.creating);
}
