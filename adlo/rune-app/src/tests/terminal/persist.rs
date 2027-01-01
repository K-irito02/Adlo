use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use crate::features::terminal::PaneLayoutMode;
use crate::features::terminal::PaneNode;

#[test]
fn r4b_terminal_preferences_persist_in_ui_state_and_restore() {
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

    let mut ui_state = None;
    for action in [
        Action::TerminalSelectPreferredShell(profile.to_string()),
        Action::TerminalSelectPreferredWorkspace(second.id.clone()),
        Action::TerminalToggleNavigator,
        Action::TerminalToggleGroup("adlo-changes".into()),
    ] {
        let effects = update(&mut state, action);
        if let Some(Effect::PersistUiState(ui)) = effects
            .iter()
            .find(|effect| matches!(effect, Effect::PersistUiState(_)))
        {
            ui_state = Some(ui.clone());
        }
    }
    let ui_state = ui_state.expect("terminal preference persist effect");
    let shell = ui_state.shell.as_ref().expect("shell snapshot");
    assert_eq!(shell["terminal"]["preferredShell"], profile);
    assert_eq!(shell["terminal"]["preferredWorkspace"], second.id);
    assert_eq!(shell["terminal"]["navigatorCollapsed"], true);
    assert_eq!(shell["terminal"]["collapsedGroups"][0], "adlo-changes");

    let mut restored = AppState::new(Some("http://127.0.0.1:1".into()), None);
    let data = crate::app::state::BootstrapData {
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
            wizard: Default::default(),
        },
        ui_state,
    };
    update(&mut restored, Action::BootstrapLoaded(data));
    assert_eq!(restored.terminal.preferred_shell.as_deref(), Some(profile));
    assert_eq!(
        restored.terminal.preferred_workspace.as_deref(),
        Some(second.id.as_str())
    );
    assert!(restored.terminal.navigator_collapsed);
    assert!(restored.terminal.collapsed_groups.contains("adlo-changes"));
}

#[test]
fn r4b_pane_layouts_persist_equal_ratio_and_free_rects_and_hydrate() {
    let tab = "term-center-fixture";
    let second = "term-split-fixture-2";
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    update(
        &mut state,
        Action::TerminalSetSplitRatio {
            tab_id: tab.into(),
            path: String::new(),
            ratio: 0.4,
        },
    );
    let ui = pane_layout_ui_state(&mut state);
    let saved = &ui.shell.as_ref().unwrap()["terminal"]["paneLayouts"][tab];
    assert_eq!(saved["mode"], "equal");
    assert_eq!(saved["tree"]["kind"], "split");
    assert_eq!(saved["tree"]["orientation"], "row");
    assert!(saved["tree"]["ratio"].as_f64().unwrap() > 0.39);
    assert_eq!(saved["tree"]["first"]["paneId"], tab);
    assert_eq!(saved["tree"]["second"]["paneId"], second);
    assert_eq!(saved["freeRects"], serde_json::json!({}));

    let mut restored = restore_ui_state(ui);
    assert!(restored.terminal.tab_layouts.is_empty());
    restored
        .terminal
        .tab_panes
        .insert(tab.into(), vec![tab.to_string(), second.to_string()]);
    restored.terminal.hydrate_pane_layout(tab);
    assert_eq!(restored.terminal.layout_mode(tab), PaneLayoutMode::Equal);
    let PaneNode::Split { ratio, .. } = restored.terminal.tab_layouts[tab].clone() else {
        panic!("equal layout tree should hydrate");
    };
    assert!((ratio - 0.4).abs() < 0.001, "ratio restored: {ratio}");

    let mut free = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut free);
    update(
        &mut free,
        Action::TerminalSetSplitRatio {
            tab_id: tab.into(),
            path: String::new(),
            ratio: 0.4,
        },
    );
    update(
        &mut free,
        Action::TerminalSetLayoutMode {
            tab_id: tab.into(),
            mode: PaneLayoutMode::Free,
        },
    );
    free.terminal.free_pane_rects.insert(
        tab.into(),
        std::collections::BTreeMap::from([
            (
                tab.to_string(),
                crate::features::terminal::PaneRect {
                    x: 0.1,
                    y: 0.2,
                    w: 0.3,
                    h: 0.4,
                },
            ),
            (
                second.to_string(),
                crate::features::terminal::PaneRect {
                    x: 0.4,
                    y: 0.6,
                    w: 0.5,
                    h: 0.4,
                },
            ),
        ]),
    );
    let ui = pane_layout_ui_state(&mut free);
    let saved = &ui.shell.as_ref().unwrap()["terminal"]["paneLayouts"][tab];
    assert_eq!(saved["mode"], "free");
    assert_eq!(saved["tree"]["kind"], "split");
    assert!((saved["freeRects"][tab]["x"].as_f64().unwrap() - 0.1).abs() < 1e-5);
    assert!((saved["freeRects"][second]["y"].as_f64().unwrap() - 0.6).abs() < 1e-5);

    let mut restored = restore_ui_state(ui);
    restored
        .terminal
        .tab_panes
        .insert(tab.into(), vec![tab.to_string(), second.to_string()]);
    restored.terminal.hydrate_pane_layout(tab);
    assert_eq!(restored.terminal.layout_mode(tab), PaneLayoutMode::Free);
    let rects = restored.terminal.free_rects_for_tab(tab);
    assert_eq!(
        rects[tab],
        crate::features::terminal::PaneRect {
            x: 0.1,
            y: 0.2,
            w: 0.3,
            h: 0.4
        }
    );
    assert_eq!(
        rects[second],
        crate::features::terminal::PaneRect {
            x: 0.4,
            y: 0.6,
            w: 0.5,
            h: 0.4
        }
    );
    let PaneNode::Split { ratio, .. } = restored.terminal.tab_layouts[tab].clone() else {
        panic!("free layout keeps its equal tree");
    };
    assert!((ratio - 0.4).abs() < 0.001);
}

#[test]
fn r4b_pane_layout_auto_grid_fallback_and_invalid_entries_are_filtered() {
    let raw = serde_json::json!({
        "paneLayouts": {
            "good": {"mode": "free", "tree": {"kind": "leaf", "paneId": "good"}, "freeRects": {"good": {"x": 0.1, "y": 0.1, "w": 0.5, "h": 0.5}}},
            "badValue": 7,
            "missingTree": {"mode": "equal"},
            "badRect": {"mode": "free", "tree": {"kind": "leaf", "paneId": "badRect"}, "freeRects": {"badRect": {"x": -0.1, "y": 0, "w": 1, "h": 1}}},
            "badTree": {"mode": "equal", "tree": {"kind": "split", "orientation": "row", "ratio": 2, "first": {"kind": "leaf", "paneId": "badTree"}, "second": {"kind": "leaf", "paneId": "x"}}, "freeRects": {}}
        }
    });
    let prefs: crate::features::terminal::TerminalPreferences =
        serde_json::from_value(raw).expect("paneLayouts deserialize");
    assert_eq!(prefs.pane_layouts.len(), 3);
    assert!(!prefs.pane_layouts.contains_key("badValue"));
    assert!(!prefs.pane_layouts.contains_key("missingTree"));
    assert!(prefs.pane_layouts.contains_key("badRect"));
    assert!(
        !prefs.pane_layouts["badRect"]
            .free_rects
            .contains_key("badRect")
    );
    assert!(prefs.pane_layouts["badTree"].tree.is_none());
    let mut state = AppState::new(None, None);
    state.terminal.restore_preferences(prefs);
    assert!(!state.terminal.saved_pane_layouts.contains_key("badValue"));
    assert!(
        !state
            .terminal
            .saved_pane_layouts
            .contains_key("missingTree")
    );
    assert!(state.terminal.saved_pane_layouts.contains_key("badRect"));
    assert!(state.terminal.saved_pane_layouts["badTree"].tree.is_none());
}

#[test]
fn r4b_pane_layout_actions_persist_and_single_pane_hydrates_on_session_created() {
    let tab = "term-center-fixture";
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let effects = update(
        &mut state,
        Action::TerminalSetLayoutMode {
            tab_id: tab.into(),
            mode: PaneLayoutMode::Free,
        },
    );
    let ui = effects
        .into_iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui),
            _ => None,
        })
        .expect("switching to free layout persists");
    let saved = &ui.shell.as_ref().unwrap()["terminal"]["paneLayouts"][tab];
    assert_eq!(saved["mode"], "free");
    assert!(saved["freeRects"].get(tab).is_some());
    assert!(saved["freeRects"].get("term-split-fixture-2").is_some());

    let effects = update(
        &mut state,
        Action::TerminalAutoLayout { tab_id: tab.into() },
    );
    let ui = effects
        .into_iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui),
            _ => None,
        })
        .expect("restoring the auto layout persists");
    let saved = &ui.shell.as_ref().unwrap()["terminal"]["paneLayouts"][tab];
    assert_eq!(saved["mode"], "equal");
    assert_eq!(saved["freeRects"], serde_json::json!({}));

    let mut single = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut single);
    let root = "term-fixture";
    update(
        &mut single,
        Action::TerminalSetLayoutMode {
            tab_id: root.into(),
            mode: PaneLayoutMode::Free,
        },
    );
    single.terminal.free_pane_rects.insert(
        root.into(),
        std::collections::BTreeMap::from([(
            root.to_string(),
            crate::features::terminal::PaneRect {
                x: 0.25,
                y: 0.25,
                w: 0.75,
                h: 0.75,
            },
        )]),
    );
    let ui = pane_layout_ui_state(&mut single);
    let mut restored = restore_ui_state(ui);
    update(
        &mut restored,
        Action::TerminalSessionCreated(session_fixture(root)),
    );
    assert_eq!(restored.terminal.layout_mode(root), PaneLayoutMode::Free);
    let rect = restored.terminal.free_rects_for_tab(root)[root];
    assert_eq!(
        rect,
        crate::features::terminal::PaneRect {
            x: 0.25,
            y: 0.25,
            w: 0.75,
            h: 0.75,
        }
    );
}
