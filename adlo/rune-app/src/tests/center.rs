use super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::state::SettingsGroup;
use crate::app::state::ToolId;
use crate::app::update::Action;
use crate::app::update::update;
use crate::poll_state;

#[test]
fn center_tabs_add_select_close_and_keep_a_launcher() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    assert_eq!(rt.state.shell.center_tabs.len(), 1);
    assert_eq!(
        rt.state.shell.center_active_tab_id.as_deref(),
        Some("center-1")
    );
    click(&mut rt, "center-tab-add");
    assert_eq!(rt.state.shell.center_tabs.len(), 2);
    assert_eq!(
        rt.state.shell.center_active_tab_id.as_deref(),
        Some("center-2")
    );
    assert!(rt.find("center-tab-center-2").is_some());
    click(&mut rt, "center-tab-center-1");
    assert_eq!(
        rt.state.shell.center_active_tab_id.as_deref(),
        Some("center-1")
    );
    click(&mut rt, "center-tab-close-center-1");
    assert_eq!(rt.state.shell.center_tabs.len(), 1);
    assert_eq!(
        rt.state.shell.center_active_tab_id.as_deref(),
        Some("center-2")
    );
    let mut state = AppState::new(None, None);
    update(&mut state, Action::CenterTabClose("center-1".into()));
    assert_eq!(state.shell.center_tabs.len(), 1);
    assert_eq!(
        state.shell.center_tabs[0].kind,
        crate::app::state::CenterTabKind::Launcher
    );
    assert_ne!(
        state.shell.center_active_tab_id.as_deref(),
        Some("center-1")
    );
}

#[test]
fn legacy_tool_switcher_and_center_tabs_rove_with_keyboard_and_select_on_focus() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    focus(&mut rt, "tool-tab-files");
    assert_eq!(focused_key(&rt).as_deref(), Some("tool-tab-files"));
    press(&mut rt, rune::Key::Right);
    assert_eq!(rt.state.shell.active_tool, ToolId::Changes);
    assert_eq!(focused_key(&rt).as_deref(), Some("tool-tab-changes"));
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "tool-tab-files").is_selected(),
        Some(false)
    );
    assert_eq!(
        a11y_node(&tree, "tool-tab-changes").is_selected(),
        Some(true)
    );
    press(&mut rt, rune::Key::End);
    assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
    press(&mut rt, rune::Key::Home);
    assert_eq!(rt.state.shell.active_tool, ToolId::Files);
    press(&mut rt, rune::Key::Left);
    assert_eq!(rt.state.shell.active_tool, ToolId::Settings);
    focus(&mut rt, "settings-nav-general");
    press(&mut rt, rune::Key::Down);
    assert_eq!(rt.state.shell.settings_group, SettingsGroup::Workspace);
    assert_eq!(focused_key(&rt).as_deref(), Some("settings-nav-workspace"));
    focus(&mut rt, "tool-tab-settings");
    press(&mut rt, rune::Key::Tab);
    assert_ne!(focused_key(&rt).as_deref(), Some("tool-tab-settings"));
    rt.key(rune::KeyEvent {
        key: rune::Key::Tab,
        mods: rune::Mods {
            shift: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("tool-tab-settings"),
        "the roving group returns Tab focus to the active tool"
    );

    click(&mut rt, "center-tab-add");
    click(&mut rt, "center-tab-add");
    assert_eq!(
        rt.state.shell.center_active_tab_id.as_deref(),
        Some("center-3")
    );
    focus(&mut rt, "center-tab-center-1");
    press(&mut rt, rune::Key::Right);
    assert_eq!(
        rt.state.shell.center_active_tab_id.as_deref(),
        Some("center-2")
    );
    assert_eq!(focused_key(&rt).as_deref(), Some("center-tab-center-2"));
    press(&mut rt, rune::Key::Home);
    assert_eq!(
        rt.state.shell.center_active_tab_id.as_deref(),
        Some("center-1")
    );
    press(&mut rt, rune::Key::End);
    assert_eq!(
        rt.state.shell.center_active_tab_id.as_deref(),
        Some("center-3")
    );
}

#[test]
fn legacy_center_tab_strip_reveals_the_active_tab_when_it_overflows() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    for _ in 0..7 {
        click(&mut rt, "center-tab-add");
        rt.update(|s, tx| {
            poll_state(s, 0.0, tx);
        });
        for _ in 0..8 {
            rt.frame(1.0 / 60.0);
        }
    }
    assert_eq!(
        rt.state.shell.center_active_tab_id.as_deref(),
        Some("center-8")
    );
    let strip = rect(&rt, "center-tab-strip");
    let active = rect(&rt, "center-tab-center-8");
    assert!(
        active[0] >= strip[0] - 0.01 && active[0] + active[2] <= strip[0] + strip[2] + 0.01,
        "active tab must be inside the strip: strip={strip:?} active={active:?}"
    );
}

#[test]
fn legacy_center_tab_drag_reorders_the_real_tab_order() {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "center-tab-add");
    let (x, y) = rt.find("center-tab-center-1").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x + 184.0, y);
    rt.pointer_up(x + 184.0, y);
    rt.frame(0.0);
    let ids: Vec<&str> = rt
        .state
        .shell
        .center_tabs
        .iter()
        .map(|tab| tab.id.as_str())
        .collect();
    assert_eq!(ids, ["center-2", "center-1"]);
}
