use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::state::CenterTabKind;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use crate::features::terminal::PaneNode;
use crate::features::terminal::PaneOrientation;

#[test]
fn r4b_saved_terminal_tabs_restore_panel_and_center_with_layout_metadata() {
    let panel = "term-fixture";
    let panel_second = "term-fixture-2";
    let center = "term-center-fixture";
    let center_second = "term-split-fixture-2";
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    state
        .terminal
        .sessions
        .insert(2, session_fixture("term-third"));
    state.terminal.tab_panes.insert(
        panel.into(),
        vec![panel.to_string(), panel_second.to_string()],
    );
    state
        .terminal
        .pane_active
        .insert(panel.into(), panel_second.to_string());
    state.terminal.tab_layouts.insert(
        panel.into(),
        PaneNode::Split {
            orientation: PaneOrientation::Row,
            ratio: 0.5,
            first: Box::new(PaneNode::Leaf(panel.into())),
            second: Box::new(PaneNode::Leaf(panel_second.into())),
        },
    );
    state.terminal.active_session_id = Some(panel_second.into());
    state
        .terminal
        .session_titles
        .insert(panel.into(), "Build".into());
    state
        .terminal
        .session_titles
        .insert(center.into(), "Center".into());
    state
        .terminal
        .pane_labels
        .insert(panel_second.into(), "R".into());
    state.terminal.pane_labels.insert(center.into(), "C".into());
    state.terminal.pane_colors.insert(panel.into(), 2);
    state.terminal.pane_colors.insert(panel_second.into(), 5);
    state.terminal.pane_colors.insert(center.into(), 1);
    state.terminal.pane_colors.insert(center_second.into(), 4);
    update(
        &mut state,
        Action::TerminalSetSplitRatio {
            tab_id: panel.into(),
            path: String::new(),
            ratio: 0.35,
        },
    );
    update(
        &mut state,
        Action::TerminalSetSplitRatio {
            tab_id: center.into(),
            path: String::new(),
            ratio: 0.6,
        },
    );
    let ui = pane_layout_ui_state(&mut state);

    let terminal = &ui.shell.as_ref().unwrap()["terminal"];
    assert_eq!(terminal["activePanelRoot"], panel);
    assert_eq!(terminal["activeCenterRoot"], center);
    let tabs = terminal["savedTabs"].as_array().unwrap();
    assert_eq!(tabs.len(), 3, "two panel tabs and one center tab");
    let panel_tab = tabs.iter().find(|tab| tab["rootId"] == panel).unwrap();
    assert_eq!(panel_tab["location"], "panel");
    assert_eq!(panel_tab["activePane"], panel_second);
    let panes = panel_tab["panes"].as_array().unwrap();
    assert_eq!(panes.len(), 2);
    assert_eq!(panes[0]["id"], panel);
    assert_eq!(panes[0]["shell"], "powershell");
    assert_eq!(panes[0]["cwd"], "E:/workspaces/adlo-demo");
    assert_eq!(panes[0]["title"], "Build");
    assert_eq!(panes[0]["color"], 2);
    assert_eq!(panes[1]["id"], panel_second);
    assert_eq!(panes[1]["label"], "R");
    assert_eq!(panes[1]["color"], 5);
    let center_tab = tabs.iter().find(|tab| tab["rootId"] == center).unwrap();
    assert_eq!(center_tab["location"], "center");
    assert_eq!(center_tab["activePane"], center_second);
    assert_eq!(center_tab["panes"][0]["title"], "Center");
    assert_eq!(center_tab["panes"][0]["label"], "C");
    assert_eq!(center_tab["panes"][0]["color"], 1);
    assert_eq!(center_tab["panes"][1]["color"], 4);

    let (mut restored, effects) = restore_ui_state_with_effects(ui);
    assert_eq!(restored.terminal.saved_tabs.len(), 3);
    assert!(restored.terminal.sessions.is_empty());
    assert!(restored.terminal.creating);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate {
            shell: Some(shell),
            cwd: Some(cwd),
            ..
        }] if shell == "powershell" && cwd == "E:/workspaces/adlo-demo"
    ));

    let effects = update(
        &mut restored,
        Action::TerminalSessionCreated(session_fixture("new-panel-1")),
    );
    assert!(effects.iter().any(
        |effect| matches!(effect, Effect::TerminalSnapshot { session_id } if session_id == "new-panel-1")
    ));
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::TerminalCreate { shell: Some(shell), .. } if shell == "powershell"
    )));
    assert!(restored.terminal.creating);
    assert_eq!(restored.terminal.restore_active.as_ref().unwrap().next, 1);

    let effects = update(
        &mut restored,
        Action::TerminalSessionCreated(session_fixture("new-panel-2")),
    );
    assert!(matches!(
        effects
            .iter()
            .find(|effect| matches!(effect, Effect::TerminalCreate { .. })),
        Some(Effect::TerminalCreate {
            shell: Some(shell),
            cwd: Some(cwd),
            ..
        }) if shell == "powershell" && cwd == "E:/workspaces/adlo-demo"
    ));
    assert_eq!(
        restored.terminal.tab_panes.get("new-panel-1"),
        Some(&vec!["new-panel-1".to_string(), "new-panel-2".to_string()])
    );
    assert_eq!(
        restored
            .terminal
            .pane_active
            .get("new-panel-1")
            .map(String::as_str),
        Some("new-panel-2")
    );
    match restored.terminal.tab_layouts.get("new-panel-1") {
        Some(PaneNode::Split {
            orientation: PaneOrientation::Row,
            ratio,
            first,
            second,
        }) => {
            assert!((ratio - 0.35).abs() < 0.001);
            assert_eq!(first.as_ref(), &PaneNode::Leaf("new-panel-1".into()));
            assert_eq!(second.as_ref(), &PaneNode::Leaf("new-panel-2".into()));
        }
        other => panic!("expected remapped equal split, got {other:?}"),
    }
    assert_eq!(
        restored
            .terminal
            .session_titles
            .get("new-panel-1")
            .map(String::as_str),
        Some("Build")
    );
    assert_eq!(
        restored
            .terminal
            .pane_labels
            .get("new-panel-2")
            .map(String::as_str),
        Some("R")
    );
    assert_eq!(restored.terminal.pane_colors.get("new-panel-1"), Some(&2));
    assert_eq!(restored.terminal.pane_colors.get("new-panel-2"), Some(&5));
    assert_eq!(
        restored.terminal.active_session_id.as_deref(),
        Some("new-panel-1")
    );

    let effects = update(
        &mut restored,
        Action::TerminalSessionCreated(session_fixture("new-panel-single")),
    );
    assert!(matches!(
        effects
            .iter()
            .find(|effect| matches!(effect, Effect::TerminalCreate { .. })),
        Some(Effect::TerminalCreate {
            shell: Some(shell),
            cwd: Some(cwd),
            ..
        }) if shell == "powershell" && cwd == "E:/workspaces/adlo-demo"
    ));

    update(
        &mut restored,
        Action::TerminalSessionCreated(session_fixture("new-center-1")),
    );
    update(
        &mut restored,
        Action::TerminalSessionCreated(session_fixture("new-center-2")),
    );
    assert!(restored.terminal.restore_active.is_none());
    assert!(restored.terminal.restore_queue.is_empty());
    assert!(!restored.terminal.creating);
    assert!(restored.terminal.saved_tabs.is_empty());
    assert!(restored.terminal.saved_active_panel_root.is_none());
    assert!(restored.terminal.saved_active_center_root.is_none());
    assert!(restored.terminal.restore_target_panel.is_none());
    assert!(restored.terminal.restore_target_center.is_none());
    assert_eq!(restored.terminal.sessions.len(), 5);
    assert_eq!(
        restored.terminal.center_sessions,
        ["new-center-1".to_string(), "new-center-2".to_string()]
            .into_iter()
            .collect()
    );
    let center_tab = restored
        .shell
        .center_tabs
        .iter()
        .find(|tab| {
            tab.kind == CenterTabKind::Terminal && tab.ref_id.as_deref() == Some("new-center-1")
        })
        .expect("the restored center terminal owns a center tab");
    assert_eq!(center_tab.id, "center-terminal-new-center-1");
    assert_eq!(
        restored.shell.center_active_tab_id.as_deref(),
        Some("center-terminal-new-center-1")
    );
    assert_eq!(
        restored.terminal.tab_panes.get("new-center-1"),
        Some(&vec![
            "new-center-1".to_string(),
            "new-center-2".to_string()
        ])
    );
    assert_eq!(
        restored
            .terminal
            .pane_active
            .get("new-center-1")
            .map(String::as_str),
        Some("new-center-2")
    );
    match restored.terminal.tab_layouts.get("new-center-1") {
        Some(PaneNode::Split {
            orientation: PaneOrientation::Row,
            ratio,
            first,
            second,
        }) => {
            assert!((ratio - 0.6).abs() < 0.001);
            assert_eq!(first.as_ref(), &PaneNode::Leaf("new-center-1".into()));
            assert_eq!(second.as_ref(), &PaneNode::Leaf("new-center-2".into()));
        }
        other => panic!("expected remapped center split, got {other:?}"),
    }
    assert_eq!(
        restored
            .terminal
            .session_titles
            .get("new-center-1")
            .map(String::as_str),
        Some("Center")
    );
    assert_eq!(
        restored
            .terminal
            .pane_labels
            .get("new-center-1")
            .map(String::as_str),
        Some("C")
    );
    assert_eq!(restored.terminal.pane_colors.get("new-center-1"), Some(&1));
    assert_eq!(restored.terminal.pane_colors.get("new-center-2"), Some(&4));

    let ui = pane_layout_ui_state(&mut restored);
    let terminal = &ui.shell.as_ref().unwrap()["terminal"];
    let tabs = terminal["savedTabs"].as_array().unwrap();
    assert_eq!(tabs.len(), 3, "restored live tabs persist under new roots");
    let panel_tab = tabs
        .iter()
        .find(|tab| tab["rootId"] == "new-panel-1")
        .unwrap();
    assert_eq!(panel_tab["activePane"], "new-panel-2");
    assert_eq!(panel_tab["panes"][0]["title"], "Build");
    assert_eq!(panel_tab["panes"][1]["label"], "R");
    assert_eq!(panel_tab["panes"][1]["color"], 5);
    assert_eq!(terminal["activePanelRoot"], "new-panel-1");
    assert_eq!(terminal["activeCenterRoot"], "new-center-1");
    assert!(terminal["paneLayouts"].get("new-panel-1").is_some());
    assert!(terminal["paneLayouts"].get("new-center-1").is_some());
}

#[test]
fn r4b_saved_terminal_tabs_filter_invalid_entries_and_skip_unavailable_profiles() {
    let ui = adlo_protocol::UiState {
        revision: 7,
        shell: Some(serde_json::json!({
            "terminal": {
                "savedTabs": [
                    {
                        "rootId": "old-valid",
                        "location": "panel",
                        "activePane": "old-valid-2",
                        "panes": [
                            {"id": "old-valid", "shell": "powershell", "cwd": "E:/work/a", "title": "Main"},
                            {"id": "old-valid-2", "shell": "powershell", "cwd": "E:/work/a", "title": "Side", "label": "S", "color": 3}
                        ]
                    },
                    {
                        "rootId": "old-valid",
                        "location": "panel",
                        "panes": [{"id": "old-valid", "shell": "powershell"}]
                    },
                    {
                        "rootId": "mismatch",
                        "panes": [{"id": "other", "shell": "powershell"}]
                    },
                    {
                        "rootId": "bad-color",
                        "panes": [{"id": "bad-color", "shell": "powershell", "color": 8}]
                    },
                    {
                        "rootId": "dup-pane",
                        "panes": [
                            {"id": "dup-pane", "shell": "powershell"},
                            {"id": "dup-pane", "shell": "powershell"}
                        ]
                    },
                    {"rootId": "empty", "panes": []},
                    {"rootId": "missing-shell", "panes": [{"id": "missing-shell"}]},
                    {
                        "rootId": "old-wsl",
                        "location": "panel",
                        "panes": [{"id": "old-wsl", "shell": "wsl:Missing-Distro"}]
                    },
                    {
                        "rootId": "old-unknown",
                        "location": "center",
                        "panes": [{"id": "old-unknown", "shell": "unknown-shell"}]
                    },
                    {
                        "rootId": "old-valid-2",
                        "location": "panel",
                        "activePane": "wrong-pane",
                        "panes": [{"id": "old-valid-2", "shell": "powershell", "cwd": "E:/work/b"}]
                    }
                ],
                "activePanelRoot": "old-valid",
                "activeCenterRoot": null,
                "paneLayouts": {
                    "old-valid": {
                        "mode": "equal",
                        "tree": {
                            "kind": "split",
                            "orientation": "row",
                            "ratio": 0.42,
                            "first": {"kind": "leaf", "paneId": "old-valid"},
                            "second": {"kind": "leaf", "paneId": "old-valid-2"}
                        },
                        "freeRects": {}
                    }
                }
            }
        })),
        ..adlo_protocol::UiState::default()
    };
    let (mut restored, effects) = restore_ui_state_with_effects(ui);
    assert_eq!(
        restored
            .terminal
            .saved_tabs
            .iter()
            .map(|tab| tab.root_id.as_str())
            .collect::<Vec<_>>(),
        vec!["old-valid", "old-wsl", "old-unknown", "old-valid-2"]
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate {
            shell: Some(shell),
            cwd: Some(cwd),
            ..
        }] if shell == "powershell" && cwd == "E:/work/a"
    ));
    assert_eq!(
        restored.terminal.saved_tabs.last().unwrap().active_pane,
        None,
        "an active pane that is not in the tab is dropped"
    );

    update(
        &mut restored,
        Action::TerminalSessionCreated(session_fixture("new-valid-1")),
    );
    let effects = update(
        &mut restored,
        Action::TerminalSessionCreated(session_fixture("new-valid-2")),
    );
    assert!(matches!(
        effects
            .iter()
            .find(|effect| matches!(effect, Effect::TerminalCreate { .. })),
        Some(Effect::TerminalCreate {
            shell: Some(shell),
            cwd: Some(cwd),
            ..
        }) if shell == "powershell" && cwd == "E:/work/b"
    ));
    assert!(restored.terminal.center_sessions.is_empty());
    assert_eq!(
        restored.terminal.tab_panes.get("new-valid-1"),
        Some(&vec!["new-valid-1".to_string(), "new-valid-2".to_string()])
    );
    match restored.terminal.tab_layouts.get("new-valid-1") {
        Some(PaneNode::Split {
            orientation: PaneOrientation::Row,
            ratio,
            first,
            second,
        }) => {
            assert!((ratio - 0.42).abs() < 0.001);
            assert_eq!(first.as_ref(), &PaneNode::Leaf("new-valid-1".into()));
            assert_eq!(second.as_ref(), &PaneNode::Leaf("new-valid-2".into()));
        }
        other => panic!("expected remapped split, got {other:?}"),
    }
    assert_eq!(
        restored
            .terminal
            .session_titles
            .get("new-valid-1")
            .map(String::as_str),
        Some("Main")
    );
    assert_eq!(
        restored
            .terminal
            .pane_labels
            .get("new-valid-2")
            .map(String::as_str),
        Some("S")
    );
    assert_eq!(restored.terminal.pane_colors.get("new-valid-2"), Some(&3));

    update(
        &mut restored,
        Action::TerminalSessionCreated(session_fixture("new-valid-3")),
    );
    assert_eq!(restored.terminal.sessions.len(), 3);
    assert_eq!(
        restored
            .terminal
            .sessions
            .iter()
            .map(|session| session.session_id.as_str())
            .collect::<Vec<_>>(),
        vec!["new-valid-1", "new-valid-2", "new-valid-3"]
    );
    assert!(restored.terminal.restore_active.is_none());
    assert!(restored.terminal.restore_queue.is_empty());
    assert!(restored.terminal.saved_tabs.is_empty());
    assert!(!restored.terminal.creating);
    assert_eq!(
        restored.terminal.active_session_id.as_deref(),
        Some("new-valid-1")
    );
    assert!(!restored.terminal.tab_panes.contains_key("new-valid-3"));
}

#[test]
fn r4b_saved_terminal_tab_restore_failure_kills_partial_sessions_and_clears_plan() {
    let ui = adlo_protocol::UiState {
        revision: 3,
        shell: Some(serde_json::json!({
            "terminal": {
                "savedTabs": [
                    {
                        "rootId": "old-a",
                        "location": "panel",
                        "panes": [
                            {"id": "old-a", "shell": "powershell"},
                            {"id": "old-b", "shell": "powershell"}
                        ]
                    },
                    {
                        "rootId": "old-c",
                        "location": "panel",
                        "panes": [{"id": "old-c", "shell": "powershell"}]
                    }
                ],
                "activePanelRoot": "old-a",
                "paneLayouts": {
                    "old-a": {
                        "mode": "equal",
                        "tree": {
                            "kind": "split",
                            "orientation": "row",
                            "ratio": 0.5,
                            "first": {"kind": "leaf", "paneId": "old-a"},
                            "second": {"kind": "leaf", "paneId": "old-b"}
                        },
                        "freeRects": {}
                    }
                }
            }
        })),
        ..adlo_protocol::UiState::default()
    };
    let (mut restored, effects) = restore_ui_state_with_effects(ui);
    assert!(restored.terminal.restore_active.is_some());
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate { .. }]
    ));
    update(
        &mut restored,
        Action::TerminalSessionCreated(session_fixture("new-a")),
    );
    assert_eq!(restored.terminal.sessions.len(), 1);
    let effects = update(
        &mut restored,
        Action::TerminalCreateFailed("network down".into()),
    );
    assert!(effects.iter().any(
        |effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "new-a")
    ));
    let saved = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui),
            _ => None,
        })
        .expect("aborting a restore persists the cleared plan");
    assert_eq!(
        saved.shell.as_ref().unwrap()["terminal"]["savedTabs"],
        serde_json::json!([])
    );
    assert!(restored.terminal.sessions.is_empty());
    assert!(restored.terminal.tab_panes.is_empty());
    assert!(restored.terminal.tab_layouts.is_empty());
    assert!(restored.terminal.saved_pane_layouts.is_empty());
    assert!(restored.terminal.saved_tabs.is_empty());
    assert!(restored.terminal.restore_active.is_none());
    assert!(restored.terminal.restore_queue.is_empty());
    assert!(restored.terminal.restore_target_panel.is_none());
    assert!(!restored.terminal.creating);
    assert!(!restored.terminal.loading);
    assert!(restored.terminal.auto_started);
    assert_eq!(restored.terminal.error.as_deref(), Some("network down"));
}
