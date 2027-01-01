use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::state::ToolId;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use crate::features::terminal::PaneLayoutMode;
use crate::features::terminal::PaneNode;
use crate::features::terminal::PaneOrientation;
use adlo_protocol::TerminalSessionInfo;

#[test]
fn r4b_terminal_free_layout_drag_clamps_and_preserves_other_panes_on_split() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let tab = "term-center-fixture";
    update(
        &mut state,
        Action::TerminalSetLayoutMode {
            tab_id: tab.into(),
            mode: PaneLayoutMode::Free,
        },
    );
    assert_eq!(state.terminal.layout_mode(tab), PaneLayoutMode::Free);
    let rects = state.terminal.free_rects_for_tab(tab);
    assert!((rects["term-center-fixture"].w - 0.5).abs() < 0.001);
    assert!((rects["term-split-fixture-2"].x - 0.5).abs() < 0.001);
    update(
        &mut state,
        Action::TerminalSplitLayoutMeasured {
            tab_id: tab.into(),
            rect: [0.0, 0.0, 800.0, 400.0],
        },
    );
    // Move the right pane left: clamped inside the host, left pane untouched.
    update(
        &mut state,
        Action::TerminalFreeDragStart {
            tab_id: tab.into(),
            pane_id: "term-split-fixture-2".into(),
            edge: "move".into(),
        },
    );
    update(
        &mut state,
        Action::TerminalFreeDragMove { dx: -80.0, dy: 0.0 },
    );
    update(&mut state, Action::TerminalFreeDragEnd);
    let rects = state.terminal.free_rects_for_tab(tab);
    assert!((rects["term-split-fixture-2"].x - 0.4).abs() < 0.001);
    assert!((rects["term-center-fixture"].x).abs() < 0.001);
    // West edge + east overflow clamps width to the 200px minimum and keeps
    // the right edge anchored while the left edge moves with the pointer.
    update(
        &mut state,
        Action::TerminalFreeDragStart {
            tab_id: tab.into(),
            pane_id: "term-split-fixture-2".into(),
            edge: "w".into(),
        },
    );
    update(
        &mut state,
        Action::TerminalFreeDragMove { dx: 400.0, dy: 0.0 },
    );
    let rects = state.terminal.free_rects_for_tab(tab);
    let right = rects["term-split-fixture-2"];
    assert!((right.w - 0.25).abs() < 0.001, "{right:?}");
    assert!((right.x - 0.65).abs() < 0.001, "{right:?}");
    // North edge clamps height to 120px and cannot leave the host.
    update(
        &mut state,
        Action::TerminalFreeDragStart {
            tab_id: tab.into(),
            pane_id: "term-split-fixture-2".into(),
            edge: "n".into(),
        },
    );
    update(
        &mut state,
        Action::TerminalFreeDragMove {
            dx: 0.0,
            dy: 1000.0,
        },
    );
    let rects = state.terminal.free_rects_for_tab(tab);
    let right = rects["term-split-fixture-2"];
    assert!((right.h - 0.3).abs() < 0.001, "{right:?}");
    assert!((right.y - 0.7).abs() < 0.001, "{right:?}");
    update(&mut state, Action::TerminalFreeDragEnd);
    // Free-mode split only halves the focused pane; its neighbor keeps its
    // geometry and the new PTY session becomes the focused center pane.
    update(
        &mut state,
        Action::TerminalAutoLayout { tab_id: tab.into() },
    );
    update(
        &mut state,
        Action::TerminalSetLayoutMode {
            tab_id: tab.into(),
            mode: PaneLayoutMode::Free,
        },
    );
    update(
        &mut state,
        Action::TerminalSplitSession {
            direction: "right".into(),
        },
    );
    update(
        &mut state,
        Action::TerminalSessionCreated(TerminalSessionInfo {
            session_id: "term-free-new".into(),
            shell: "powershell".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        }),
    );
    assert_eq!(state.terminal.active_pane_for_tab(tab), "term-free-new");
    let rects = state.terminal.free_rects_for_tab(tab);
    assert!(
        (rects["term-center-fixture"].x).abs() < 0.001
            && (rects["term-center-fixture"].w - 0.5).abs() < 0.001
    );
    assert!((rects["term-split-fixture-2"].x - 0.5).abs() < 0.001);
    assert!((rects["term-split-fixture-2"].w - 0.25).abs() < 0.001);
    assert!((rects["term-free-new"].x - 0.75).abs() < 0.001);
    assert!((rects["term-free-new"].w - 0.25).abs() < 0.001);
}

#[test]
fn r4b_terminal_equal_divider_drag_clamps_nested_ratios_and_auto_resets() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let tab = "term-center-fixture";
    update(
        &mut state,
        Action::TerminalSplitLayoutMeasured {
            tab_id: tab.into(),
            rect: [0.0, 0.0, 800.0, 400.0],
        },
    );
    update(
        &mut state,
        Action::TerminalSetSplitRatio {
            tab_id: tab.into(),
            path: String::new(),
            ratio: 0.9,
        },
    );
    let PaneNode::Split { ratio, .. } = state.terminal.tab_layouts[tab].clone() else {
        panic!("expected split layout");
    };
    assert!((ratio - 0.75).abs() < 0.001, "clamped to max {ratio}");
    update(
        &mut state,
        Action::TerminalSetSplitRatio {
            tab_id: tab.into(),
            path: String::new(),
            ratio: 0.01,
        },
    );
    let PaneNode::Split { ratio, .. } = state.terminal.tab_layouts[tab].clone() else {
        panic!("expected split layout");
    };
    assert!((ratio - 0.25).abs() < 0.001, "clamped to min {ratio}");

    let nested = PaneNode::Split {
        orientation: PaneOrientation::Row,
        ratio: 0.4,
        first: Box::new(PaneNode::Leaf("term-center-fixture".into())),
        second: Box::new(PaneNode::Split {
            orientation: PaneOrientation::Column,
            ratio: 0.5,
            first: Box::new(PaneNode::Leaf("nested-a".into())),
            second: Box::new(PaneNode::Leaf("nested-b".into())),
        }),
    };
    state.terminal.tab_layouts.insert(tab.into(), nested);
    update(
        &mut state,
        Action::TerminalSetSplitRatio {
            tab_id: tab.into(),
            path: "1".into(),
            ratio: 0.99,
        },
    );
    let Some(PaneNode::Split { second, .. }) = state.terminal.tab_layouts.get(tab) else {
        panic!("expected split layout");
    };
    let PaneNode::Split { ratio, .. } = **second else {
        panic!("expected nested split");
    };
    assert!((ratio - 0.7).abs() < 0.001, "column clamp {ratio}");
    // Free rect edits disappear when auto layout restores an even tree.
    update(
        &mut state,
        Action::TerminalSetLayoutMode {
            tab_id: tab.into(),
            mode: PaneLayoutMode::Free,
        },
    );
    assert!(state.terminal.free_pane_rects.contains_key(tab));
    update(
        &mut state,
        Action::TerminalAutoLayout { tab_id: tab.into() },
    );
    assert_eq!(state.terminal.layout_mode(tab), PaneLayoutMode::Equal);
    assert!(!state.terminal.free_pane_rects.contains_key(tab));
    let Some(PaneNode::Split { ratio, second, .. }) = state.terminal.tab_layouts.get(tab) else {
        panic!("expected split layout");
    };
    assert!((*ratio - 0.5).abs() < 0.001);
    let PaneNode::Split { ratio, .. } = **second else {
        panic!("expected nested split");
    };
    assert!((ratio - 0.5).abs() < 0.001);
}

#[test]
fn r4b_terminal_layout_controls_switch_modes_and_drag_real_dividers_and_handles() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_split(&mut state);
    let tab = "term-center-fixture";
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.frame(0.0);
    assert!(rt.find("center-terminal-layout-free").is_some());
    assert!(rt.find("center-terminal-auto-layout").is_some());
    assert!(rt.find("center-terminal-divider-root").is_some());
    let (x, y) = rt
        .find("center-terminal-divider-root")
        .expect("root divider");
    let before = rt.state.terminal.tab_layouts[tab].clone();
    rt.pointer_down(x, y);
    rt.pointer_move(x + 48.0, y);
    rt.pointer_up(x + 48.0, y);
    rt.frame(0.0);
    let PaneNode::Split { ratio, .. } = rt.state.terminal.tab_layouts[tab].clone() else {
        panic!("expected split layout");
    };
    assert!(ratio > 0.5, "divider drag changed ratio: {before:?}");
    click(&mut rt, "center-terminal-layout-free");
    rt.frame(0.0);
    assert_eq!(rt.state.terminal.layout_mode(tab), PaneLayoutMode::Free);
    assert!(rt.find("center-terminal-split-dividers").is_none());
    for suffix in [
        "move-handle",
        "resize-n",
        "resize-s",
        "resize-e",
        "resize-w",
        "resize-nw",
        "resize-ne",
        "resize-sw",
        "resize-se",
    ] {
        assert!(
            rt.find(&format!(
                "center-terminal-pane-term-split-fixture-2-{suffix}"
            ))
            .is_some(),
            "free handle missing: {suffix}"
        );
    }
    assert!(
        rt.state
            .terminal
            .split_rects
            .get(tab)
            .is_some_and(|rect| rect[2] > 100.0 && rect[3] > 100.0)
    );
    let before = rect(&rt, "center-terminal-pane-term-split-fixture-2");
    let (hx, hy) = rt
        .find("center-terminal-pane-term-split-fixture-2-move-handle")
        .expect("move handle");
    rt.pointer_down(hx, hy);
    rt.pointer_move(hx - 100.0, hy);
    rt.pointer_up(hx - 100.0, hy);
    rt.frame(0.0);
    let after = rect(&rt, "center-terminal-pane-term-split-fixture-2");
    assert!(
        (after[0] - (before[0] - 100.0)).abs() < 2.0,
        "pane moved in free layout: {before:?} -> {after:?}"
    );
    click(&mut rt, "center-terminal-auto-layout");
    rt.frame(0.0);
    assert_eq!(rt.state.terminal.layout_mode(tab), PaneLayoutMode::Equal);
    assert!(rt.find("center-terminal-divider-root").is_some());
    assert!(
        rt.find("center-terminal-pane-term-split-fixture-2-move-handle")
            .is_none()
    );
    click(&mut rt, "center-terminal-more");
    rt.frame(0.0);
    assert!(rt.find("center-terminal-more-menu").is_some());
    click(&mut rt, "center-terminal-more-pane-borders");
    rt.frame(0.0);
    assert!(!rt.state.terminal.display.show_pane_borders);
    assert!(rt.find("center-terminal-divider-root").is_none());
    click(&mut rt, "center-terminal-more-pane-borders");
    rt.frame(0.0);
    assert!(rt.state.terminal.display.show_pane_borders);
    assert!(rt.find("center-terminal-divider-root").is_some());
}

#[test]
fn r4b_add_pane_button_hover_tooltip_pointer_quadrants_and_explicit_host() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    let [bx, by, bw, bh] = rect(&rt, "center-terminal-add-pane");
    assert_eq!(
        crate::features::terminal::view::split_direction_at(bw * 0.5, bh * 0.5, bw, bh),
        "right",
        "the dead-center of the add-pane button falls back to a right split"
    );
    assert_eq!(
        crate::features::terminal::view::split_direction_at(bw * 0.5 - 4.0, bh * 0.5 - 4.0, bw, bh),
        "left",
        "horizontal and vertical offsets tie toward the horizontal direction"
    );
    rt.pointer_move(bx + bw * 0.15, by + bh * 0.5);
    rt.frame(0.0);
    assert_eq!(
        rt.state
            .terminal
            .add_pane_hover
            .as_ref()
            .map(|(prefix, direction, _)| (prefix.as_str(), direction.as_str())),
        Some(("center-terminal", "left"))
    );
    let tooltip = rt.find("center-terminal-add-pane-tooltip");
    assert!(
        tooltip.is_some(),
        "left hover should show the split tooltip"
    );
    rt.pointer_move(10.0, 300.0);
    rt.frame(0.0);
    assert!(rt.state.terminal.add_pane_hover.is_none());
    assert!(rt.find("center-terminal-add-pane-tooltip").is_none());

    let px = bx + bw * 0.85;
    let py = by + bh * 0.5;
    rt.pointer_down(px, py);
    rt.pointer_up(px, py);
    rt.frame(0.0);
    let pending = rt
        .state
        .terminal
        .split_pending
        .as_ref()
        .expect("pointer click should start a split");
    assert_eq!(pending.host, "center-terminal");
    assert_eq!(pending.direction, "right");
    assert_eq!(pending.tab_id, "term-center-fixture");
    assert!(rt.state.terminal.creating);
    assert!(!rt.state.terminal.center_create_pending);
    assert!(rt.find("center-terminal-add-pane-menu").is_none());

    let effects = update(
        &mut rt.state,
        Action::TerminalSessionCreated(TerminalSessionInfo {
            session_id: "term-four-dir".into(),
            shell: "powershell".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        }),
    );
    assert!(effects.iter().any(
        |effect| matches!(effect, Effect::TerminalSnapshot { session_id } if session_id == "term-four-dir")
    ));
    assert_eq!(
        rt.state.terminal.tab_panes.get("term-center-fixture"),
        Some(&vec![
            "term-center-fixture".to_string(),
            "term-split-fixture-2".to_string(),
            "term-four-dir".to_string()
        ])
    );
    assert_eq!(
        rt.state
            .terminal
            .pane_active
            .get("term-center-fixture")
            .map(String::as_str),
        Some("term-four-dir")
    );

    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let effects = update(
        &mut state,
        Action::TerminalSplitSessionAt {
            direction: "down".into(),
            center: false,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate { shell: Some(shell), .. }] if shell == "powershell"
    ));
    let pending = state.terminal.split_pending.as_ref().unwrap();
    assert_eq!(pending.host, "terminal");
    assert_eq!(pending.direction, "down");
    assert!(pending.tab_id.starts_with("term-fixture"));
    assert!(!state.terminal.center_create_pending);
    assert!(
        update(
            &mut state,
            Action::TerminalSplitSessionAt {
                direction: "down".into(),
                center: true,
            }
        )
        .is_empty()
    );
}

#[test]
fn r4b_add_pane_menu_keyboard_cycle_activate_escape_and_pointer_item() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    focus(&mut rt, "center-terminal-add-pane");
    press(&mut rt, rune::Key::Enter);
    assert!(rt.find("center-terminal-add-pane-menu").is_some());
    for direction in ["up", "down", "left", "right"] {
        assert!(
            rt.find(&format!("center-terminal-add-pane-{direction}"))
                .is_some()
        );
    }
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("center-terminal-add-pane-up")
    );
    press(&mut rt, rune::Key::Down);
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("center-terminal-add-pane-down")
    );
    press(&mut rt, rune::Key::Down);
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("center-terminal-add-pane-left")
    );
    press(&mut rt, rune::Key::Escape);
    assert!(rt.find("center-terminal-add-pane-menu").is_none());
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("center-terminal-add-pane")
    );
    assert!(rt.state.terminal.split_pending.is_none());

    press(&mut rt, rune::Key::Enter);
    press(&mut rt, rune::Key::Down);
    press(&mut rt, rune::Key::Enter);
    let pending = rt
        .state
        .terminal
        .split_pending
        .as_ref()
        .expect("Enter on a menu item should split");
    assert_eq!(pending.host, "center-terminal");
    assert_eq!(pending.direction, "down");
    assert!(rt.find("center-terminal-add-pane-menu").is_none());
    // Live Pane creation resolves over later frames; keep the trigger
    // focused across that idle stretch before the PTY arrives.
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("center-terminal-add-pane"),
        "focus stays on the trigger while the new pane is starting"
    );
    update(
        &mut rt.state,
        Action::TerminalSessionCreated(TerminalSessionInfo {
            session_id: "term-menu-down".into(),
            shell: "powershell".into(),
            cwd: "E:/workspaces/adlo-demo".into(),
            cols: 48,
            rows: 32,
            running: true,
            exit_code: None,
        }),
    );
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("center-terminal-add-pane"),
        "after the new pane mounts, focus returns to the add-pane button"
    );
    assert!(rt.state.terminal.add_pane_focus_pending.is_none());

    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    focus(&mut rt, "center-terminal-add-pane");
    press(&mut rt, rune::Key::Enter);
    click(&mut rt, "center-terminal-add-pane-left");
    let pending = rt.state.terminal.split_pending.as_ref().unwrap();
    assert_eq!(pending.host, "center-terminal");
    assert_eq!(pending.direction, "left");
    assert!(rt.find("center-terminal-add-pane-menu").is_none());
}

#[test]
fn r4b_add_pane_shortcuts_require_terminal_focus_and_skip_composer() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "center-terminal-pane-term-split-fixture-2-screen");
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("center-terminal-pane-term-split-fixture-2-screen")
    );
    rt.key(rune::KeyEvent {
        key: rune::Key::Left,
        mods: rune::Mods {
            alt: true,
            shift: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    let pending = rt
        .state
        .terminal
        .split_pending
        .as_ref()
        .expect("Alt+Shift+Left should split from a focused terminal pane");
    assert_eq!(pending.host, "center-terminal");
    assert_eq!(pending.direction, "left");
    assert_eq!(pending.active_pane, "term-split-fixture-2");

    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "center-terminal-input");
    rt.key(rune::KeyEvent {
        key: rune::Key::Left,
        mods: rune::Mods {
            alt: true,
            shift: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    assert!(
        rt.state.terminal.split_pending.is_none(),
        "the composer must receive Alt+Shift+Left without splitting"
    );
    assert!(!rt.state.terminal.creating);

    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    focus(&mut rt, "center-terminal-add-pane");
    press(&mut rt, rune::Key::Up);
    let pending = rt
        .state
        .terminal
        .split_pending
        .as_ref()
        .expect("ArrowUp on the focused add-pane button should split directly");
    assert_eq!(pending.direction, "up");
    assert_eq!(pending.host, "center-terminal");
    assert!(rt.find("center-terminal-add-pane-menu").is_none());
}

#[test]
fn r4b_layout_card_modes_select_swap_revert_and_auto_close() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_split(&mut state);
    let tab = "term-center-fixture";
    let mut rt = runtime(state, 1280.0, 800.0);

    assert!(rt.find("center-terminal-custom-layout").is_some());
    assert!(rt.find("center-terminal-layout-card").is_none());
    click(&mut rt, "center-terminal-custom-layout");
    rt.frame(0.0);

    assert!(rt.state.terminal.layout_card.open_center);
    assert!(rt.find("center-terminal-layout-card").is_some());
    assert!(rt.find("center-terminal-layout-card-minimap").is_some());
    assert!(rt.find("center-terminal-layout-card-swap").is_some());
    assert!(rt.find("center-terminal-layout-card-close").is_some());
    assert!(
        rt.find("center-terminal-layout-card-tile-term-center-fixture")
            .is_some()
    );
    assert!(
        rt.find("center-terminal-layout-card-tile-term-split-fixture-2")
            .is_some()
    );
    assert!(rt.find("center-terminal-layout-card-actions").is_none());
    assert!(rt.find("center-terminal-layout-card-confirm").is_none());

    let minimap = rect(&rt, "center-terminal-layout-card-minimap");
    assert_eq!(
        rt.state.terminal.layout_card.rect.map(|rect| (
            rect[0].round(),
            rect[1].round(),
            rect[2].round(),
            rect[3].round()
        )),
        Some((
            minimap[0].round(),
            minimap[1].round(),
            minimap[2].round(),
            minimap[3].round()
        ))
    );
    assert!(
        (minimap[2] - 194.0).abs() <= 1.5,
        "minimap width {minimap:?}"
    );
    let card = rect(&rt, "center-terminal-layout-card");
    let toolbar = rect(&rt, "center-terminal-toolbar");
    assert!(
        (card[0] - toolbar[0]).abs() <= 1.5,
        "the center card anchors to the toolbar left edge: card {card:?}, toolbar {toolbar:?}"
    );
    assert!(
        card[1] >= toolbar[1] + toolbar[3],
        "card sits below the toolbar"
    );

    click(&mut rt, "center-terminal-layout-card-swap");
    rt.frame(0.0);
    assert!(rt.state.terminal.layout_card.swap_mode);
    assert!(rt.find("center-terminal-layout-card-actions").is_some());
    assert!(rt.find("center-terminal-layout-card-confirm").is_some());
    assert!(rt.find("center-terminal-layout-card-revert").is_some());
    assert!(rt.find("center-terminal-layout-card-cancel").is_some());
    assert!(rt.find("center-terminal-layout-card-swap").is_none());

    let tile_key = "center-terminal-layout-card-tile-term-split-fixture-2";
    let tile_fill = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(tile_key))
        .and_then(|element| element.effective_fill)
        .expect("the second tile paints its pane identity color");
    click(
        &mut rt,
        "center-terminal-layout-card-tile-term-center-fixture",
    );
    click(
        &mut rt,
        "center-terminal-layout-card-tile-term-split-fixture-2",
    );
    assert_eq!(
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(tile_key))
            .and_then(|element| element.effective_fill),
        Some(tile_fill),
        "hovering or selecting a tile keeps its pane identity color"
    );
    assert_eq!(
        rt.state.terminal.layout_card.selected,
        vec![
            "term-center-fixture".to_string(),
            "term-split-fixture-2".to_string()
        ]
    );
    click(&mut rt, "center-terminal-layout-card-confirm");
    rt.frame(0.0);
    match rt.state.terminal.tab_layouts.get(tab) {
        Some(PaneNode::Split { first, second, .. }) => {
            assert_eq!(
                first.as_ref(),
                &PaneNode::Leaf("term-split-fixture-2".into())
            );
            assert_eq!(
                second.as_ref(),
                &PaneNode::Leaf("term-center-fixture".into())
            );
        }
        other => panic!("expected swapped equal tree, got {other:?}"),
    }
    assert_eq!(
        rt.state.terminal.tab_panes.get(tab),
        Some(&vec![
            "term-split-fixture-2".to_string(),
            "term-center-fixture".to_string()
        ])
    );
    assert_eq!(rt.state.terminal.layout_card.history.len(), 1);
    assert!(rt.state.terminal.layout_card.selected.is_empty());

    click(&mut rt, "center-terminal-layout-card-revert");
    rt.frame(0.0);
    match rt.state.terminal.tab_layouts.get(tab) {
        Some(PaneNode::Split { first, second, .. }) => {
            assert_eq!(
                first.as_ref(),
                &PaneNode::Leaf("term-center-fixture".into())
            );
            assert_eq!(
                second.as_ref(),
                &PaneNode::Leaf("term-split-fixture-2".into())
            );
        }
        other => panic!("expected reverted equal tree, got {other:?}"),
    }
    assert!(rt.state.terminal.layout_card.history.is_empty());

    click(&mut rt, "center-terminal-layout-card-cancel");
    rt.frame(0.0);
    assert!(!rt.state.terminal.layout_card.swap_mode);
    assert!(rt.find("center-terminal-layout-card-actions").is_none());
    assert!(rt.find("center-terminal-layout-card-swap").is_some());
    assert!(rt.state.terminal.layout_card.open_center);

    click(&mut rt, "center-terminal-layout-card-close");
    rt.frame(0.0);
    assert!(!rt.state.terminal.layout_card.open_center);
    assert!(rt.find("center-terminal-layout-card").is_none());

    click(&mut rt, "center-terminal-layout-free");
    rt.frame(0.0);
    assert_eq!(rt.state.terminal.layout_mode(tab), PaneLayoutMode::Free);
    assert!(!rt.state.terminal.layout_card.open_center);
    assert!(rt.find("center-terminal-layout-card").is_none());
    assert!(rt.find("center-terminal-custom-layout").is_none());
    assert!(
        rt.find("center-terminal-pane-term-center-fixture-move-handle")
            .is_some()
    );

    click(&mut rt, "center-terminal-auto-layout");
    rt.frame(0.0);
    assert_eq!(rt.state.terminal.layout_mode(tab), PaneLayoutMode::Equal);
    assert!(rt.find("center-terminal-custom-layout").is_some());
    assert!(rt.find("center-terminal-layout-card").is_none());
    assert!(
        rt.find("center-terminal-pane-term-center-fixture-move-handle")
            .is_none()
    );

    click(&mut rt, "center-terminal-custom-layout");
    rt.frame(0.0);
    assert!(rt.state.terminal.layout_card.open_center);
    click(&mut rt, "center-terminal-layout-card-scrim");
    rt.frame(0.0);
    assert!(
        !rt.state.terminal.layout_card.open_center,
        "clicking the scrim outside the card closes it"
    );
    assert!(rt.find("center-terminal-layout-card").is_none());
}

#[test]
fn r4b_layout_card_opens_from_the_panel_toolbar_and_closes_on_scrim() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_split(&mut state);
    state.shell.active_tool = ToolId::Terminal;
    state.terminal.active_session_id = Some("term-fixture".into());
    let mut rt = runtime(state, 1280.0, 800.0);

    assert!(rt.find("terminal-custom-layout").is_some());
    click(&mut rt, "terminal-custom-layout");
    rt.frame(0.0);
    assert!(rt.state.terminal.layout_card.open_panel);
    assert!(!rt.state.terminal.layout_card.open_center);
    assert!(rt.find("terminal-layout-card").is_some());
    assert!(rt.find("terminal-layout-card-minimap").is_some());
    assert!(
        rt.find("terminal-layout-card-close").is_some(),
        "panel card has its close action"
    );
    let minimap = rect(&rt, "terminal-layout-card-minimap");
    let toolbar = rect(&rt, "terminal-toolbar");
    let card = rect(&rt, "terminal-layout-card");
    assert!(
        (minimap[2] - 194.0).abs() <= 1.5,
        "panel minimap {minimap:?}"
    );
    assert!(
        (card[0] + card[2] - (toolbar[0] + toolbar[2])).abs() <= 1.5,
        "the panel card anchors to the toolbar right edge: card {card:?}, toolbar {toolbar:?}"
    );
    click(&mut rt, "terminal-layout-card-scrim");
    rt.frame(0.0);
    assert!(!rt.state.terminal.layout_card.open_panel);
    assert!(rt.find("terminal-layout-card").is_none());
}

#[test]
fn r4b_layout_card_drag_swaps_and_click_is_suppressed() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_split(&mut state);
    let tab = "term-center-fixture";
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "center-terminal-custom-layout");
    rt.frame(0.0);

    let (x1, y1) = rt
        .find("center-terminal-layout-card-tile-term-center-fixture")
        .expect("first tile");
    let (x2, y2) = rt
        .find("center-terminal-layout-card-tile-term-split-fixture-2")
        .expect("second tile");
    rt.pointer_down(x1, y1);
    rt.pointer_move(x2, y2);
    rt.frame(0.0);
    let drag = rt
        .state
        .terminal
        .layout_card
        .drag
        .as_ref()
        .expect("card drag tracks the pointer while moving");
    assert!(drag.active, "drag should cross the four pixel threshold");
    assert_eq!(
        rt.state.terminal.layout_card.drop_target.as_deref(),
        Some("term-split-fixture-2")
    );
    rt.pointer_up(x2, y2);
    rt.frame(0.0);
    match rt.state.terminal.tab_layouts.get(tab) {
        Some(PaneNode::Split { first, second, .. }) => {
            assert_eq!(
                first.as_ref(),
                &PaneNode::Leaf("term-split-fixture-2".into())
            );
            assert_eq!(
                second.as_ref(),
                &PaneNode::Leaf("term-center-fixture".into())
            );
        }
        other => panic!("expected dragged tile swap, got {other:?}"),
    }
    assert_eq!(rt.state.terminal.layout_card.history.len(), 1);
    assert!(rt.state.terminal.layout_card.selected.is_empty());
    assert!(rt.state.terminal.layout_card.drag.is_none());
    assert!(rt.state.terminal.layout_card.drop_target.is_none());

    // A drag must not also act as a tile click in swap mode.
    click(&mut rt, "center-terminal-layout-card-swap");
    rt.frame(0.0);
    assert!(
        rt.state.terminal.layout_card.history.is_empty(),
        "entering swap mode starts a new swap history"
    );
    let (x1, y1) = rt
        .find("center-terminal-layout-card-tile-term-center-fixture")
        .expect("first tile after swap");
    let (x2, y2) = rt
        .find("center-terminal-layout-card-tile-term-split-fixture-2")
        .expect("second tile after swap");
    rt.pointer_down(x1, y1);
    rt.pointer_move(x2, y2);
    rt.frame(0.0);
    rt.pointer_up(x2, y2);
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.layout_card.history.len(),
        0,
        "dragging in swap mode does not perform a second swap"
    );
    match rt.state.terminal.tab_layouts.get(tab) {
        Some(PaneNode::Split { first, second, .. }) => {
            assert_eq!(
                first.as_ref(),
                &PaneNode::Leaf("term-split-fixture-2".into())
            );
            assert_eq!(
                second.as_ref(),
                &PaneNode::Leaf("term-center-fixture".into())
            );
        }
        other => panic!("expected single dragged tile swap, got {other:?}"),
    }
}

#[test]
fn r4b_layout_card_labels_commit_clamp_cancel_and_close() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "center-terminal-custom-layout");
    rt.frame(0.0);

    let double_click = |rt: &mut rune::Runtime<AppState>, key: &str| {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    };

    double_click(
        &mut rt,
        "center-terminal-layout-card-tile-term-center-fixture",
    );
    assert_eq!(
        rt.state.terminal.layout_card.editing.as_deref(),
        Some("term-center-fixture")
    );
    assert!(rt.find("center-terminal-layout-card-label-input").is_some());
    rt.update(|state, _| {
        state.terminal.layout_card.label = rune::TextEdit::new("Alpha");
    });
    focus(&mut rt, "center-terminal-layout-card-label-input");
    press(&mut rt, rune::Key::Enter);
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.pane_label("term-center-fixture"),
        Some("A")
    );
    assert!(rt.state.terminal.layout_card.editing.is_none());
    assert!(rt.find("center-terminal-layout-card-label-input").is_none());

    double_click(
        &mut rt,
        "center-terminal-layout-card-tile-term-center-fixture",
    );
    rt.update(|state, _| {
        state.terminal.layout_card.label = rune::TextEdit::new("终B");
    });
    focus(&mut rt, "center-terminal-layout-card-label-input");
    press(&mut rt, rune::Key::Enter);
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.pane_label("term-center-fixture"),
        Some("终")
    );

    double_click(
        &mut rt,
        "center-terminal-layout-card-tile-term-split-fixture-2",
    );
    assert_eq!(
        rt.state.terminal.layout_card.editing.as_deref(),
        Some("term-split-fixture-2")
    );
    rt.update(|state, _| {
        state.terminal.layout_card.label = rune::TextEdit::new("Ignored");
    });
    focus(&mut rt, "center-terminal-layout-card-label-input");
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("center-terminal-layout-card-label-input"),
        "the label input takes focus for keyboard editing"
    );
    press(&mut rt, rune::Key::Escape);
    rt.frame(0.0);
    assert!(
        rt.state.terminal.layout_card.editing.is_none(),
        "Escape cancels editing (open={}, focus={:?})",
        rt.state.terminal.layout_card.open_center,
        focused_key(&rt)
    );
    assert_eq!(rt.state.terminal.pane_label("term-split-fixture-2"), None);
    assert!(
        rt.state.terminal.layout_card.open_center,
        "Escape from the label input cancels editing without closing the card"
    );

    double_click(
        &mut rt,
        "center-terminal-layout-card-tile-term-split-fixture-2",
    );
    rt.update(|state, _| {
        state.terminal.layout_card.label = rune::TextEdit::new("Zed");
    });
    focus(&mut rt, "center-terminal-layout-card-label-input");
    click(&mut rt, "center-terminal-layout-card-close");
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.pane_label("term-split-fixture-2"),
        Some("Z")
    );
    assert!(!rt.state.terminal.layout_card.open_center);
    assert!(rt.find("center-terminal-layout-card").is_none());
}

#[test]
fn r6_terminal_split_and_search_shortcuts_follow_keybind_preferences() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    state
        .preferences
        .keybinds
        .insert("terminal.split-left".into(), "mod+alt+left".into());
    state
        .preferences
        .keybinds
        .insert("terminal.search".into(), "mod+alt+s".into());
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "center-terminal-pane-term-split-fixture-2-screen");

    rt.key(rune::KeyEvent {
        key: rune::Key::Left,
        mods: rune::Mods {
            alt: true,
            shift: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    assert!(
        rt.state.terminal.split_pending.is_none(),
        "the old default Alt+Shift+Left no longer splits once rebound"
    );

    rt.key(rune::KeyEvent {
        key: rune::Key::Left,
        mods: rune::Mods {
            ctrl: true,
            alt: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    let pending = rt
        .state
        .terminal
        .split_pending
        .as_ref()
        .expect("rebound Ctrl+Alt+Left splits the active terminal");
    assert_eq!(pending.host, "center-terminal");
    assert_eq!(pending.direction, "left");

    rt.key(rune::KeyEvent {
        key: rune::Key::Command('s'),
        mods: rune::Mods {
            ctrl: true,
            alt: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    assert!(
        rt.state.terminal.search_open,
        "rebound terminal.search opens the search bar"
    );
    assert!(rt.find("center-terminal-search-input").is_some());
}
