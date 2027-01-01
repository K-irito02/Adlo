use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use adlo_protocol::WorkspaceMeta;

#[test]
fn r4b_navigator_group_header_selects_toggles_persists_and_clears_outside() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let effects = update(
        &mut state,
        Action::TerminalClickGroupHeader {
            group: "adlo-demo".into(),
            workspace_id: Some("workspace-demo".into()),
        },
    );
    let ui = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui.clone()),
            _ => None,
        })
        .expect("selecting a directory group persists");
    assert_eq!(
        ui.shell.as_ref().unwrap()["terminal"]["navigatorActiveWorkspace"],
        "workspace-demo"
    );
    assert_eq!(
        state.terminal.navigator_active_workspace.as_deref(),
        Some("workspace-demo")
    );
    assert!(state.terminal.collapsed_groups.contains("adlo-demo"));
    update(
        &mut state,
        Action::TerminalClickGroupHeader {
            group: "adlo-demo".into(),
            workspace_id: Some("workspace-demo".into()),
        },
    );
    assert!(!state.terminal.collapsed_groups.contains("adlo-demo"));
    let effects = update(&mut state, Action::TerminalClearNavigatorActiveWorkspace);
    assert!(state.terminal.navigator_active_workspace.is_none());
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert!(update(&mut state, Action::TerminalClearNavigatorActiveWorkspace).is_empty());

    let restored = crate::features::terminal::TerminalPreferences {
        navigator_active_workspace: Some("workspace-demo".into()),
        ..Default::default()
    };
    state.terminal.restore_preferences(restored);
    assert_eq!(
        state.terminal.navigator_active_workspace.as_deref(),
        Some("workspace-demo")
    );

    let mut fresh = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut fresh);
    let mut rt = runtime(fresh, 1280.0, 800.0);
    let header = rect(&rt, "terminal-group-1");
    assert_eq!(header[3], 34.0, "legacy group header height");
    let clear = rect(&rt, "terminal-group-clear-1");
    let new = rect(&rt, "terminal-group-new-1");
    let more = rect(&rt, "terminal-group-more-1");
    for button in [clear, new, more] {
        assert_eq!(button[2], 22.0);
        assert_eq!(button[3], 22.0);
        assert!((button[1] - (header[1] + 6.0)).abs() < 0.01);
    }
    assert!((new[0] - (clear[0] + 24.0)).abs() < 0.01);
    assert!((more[0] - (new[0] + 24.0)).abs() < 0.01);
    assert!(rt.find("terminal-tab-rename-0").is_none());
    assert!(rt.find("terminal-tab-center-0").is_some());
    let tab = rect(&rt, "terminal-tab-0");
    assert_eq!(tab[3], 28.0);
    assert!((tab[1] - (header[1] + 34.0)).abs() < 0.01);
    assert!((tab[0] - header[0]).abs() < 0.01);
    let tab2 = rect(&rt, "terminal-tab-1");
    assert!((tab2[1] - (tab[1] + 29.0)).abs() < 0.01);

    let name_x = header[0] + 50.0;
    let name_y = header[1] + header[3] / 2.0;
    rt.pointer_down(name_x, name_y);
    rt.pointer_up(name_x, name_y);
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.navigator_active_workspace.as_deref(),
        Some("workspace-demo")
    );
    assert!(rt.state.terminal.collapsed_groups.contains("adlo-demo"));
    assert!(rt.find("terminal-group-current-1").is_some());
    assert!(rt.find("terminal-tab-0").is_none());
    click(&mut rt, "terminal-group-toggle-1");
    rt.frame(0.0);
    assert!(rt.find("terminal-tab-0").is_some());
    assert_eq!(
        rt.state.terminal.navigator_active_workspace.as_deref(),
        Some("workspace-demo"),
        "expanding a group does not change the selected folder"
    );
    let default_header = rect(&rt, "terminal-group-0");
    let default_x = default_header[0] + 50.0;
    let default_y = default_header[1] + default_header[3] / 2.0;
    rt.pointer_down(default_x, default_y);
    rt.pointer_up(default_x, default_y);
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.navigator_active_workspace.as_deref(),
        Some("__independent__")
    );
    assert!(rt.state.terminal.collapsed_groups.contains("默认终端目录"));
    rt.pointer_down(default_x, default_y);
    rt.pointer_up(default_x, default_y);
    rt.frame(0.0);
    assert!(rt.find("terminal-group-empty-0").is_some());
    click(&mut rt, "leftbar");
    rt.frame(0.0);
    assert!(rt.state.terminal.navigator_active_workspace.is_none());
    assert!(rt.find("terminal-group-current-1").is_none());
}

#[test]
fn r4b_navigator_group_context_menu_uses_pointer_and_submenu_delays_close() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    right_click(&mut rt, "terminal-group-name-1");
    let menu = rt.state.terminal.group_menu.clone().expect("group menu");
    assert_eq!(menu.group, "adlo-demo");
    assert_eq!(menu.workspace_id.as_deref(), Some("workspace-demo"));
    let pointer = menu.pointer.expect("context menu keeps the pointer anchor");
    let menu_rect = rect(&rt, "terminal-group-menu");
    assert!((menu_rect[0] - (pointer.0 + 4.0)).abs() < 0.51);
    assert!((menu_rect[1] - pointer.1).abs() < 0.51);
    assert!(rt.find("terminal-group-menu-profiles").is_none());

    let (default_x, default_y) = rt
        .find("terminal-group-menu-default")
        .expect("default profile row");
    rt.pointer_move(default_x, default_y);
    rt.frame(0.0);
    let opened = rt.state.terminal.group_menu.clone().expect("group menu");
    assert!(opened.default_submenu_open);
    assert!(opened.default_submenu_hide_at.is_none());
    assert!(rt.find("terminal-group-menu-profiles").is_some());

    rt.pointer_move(10.0, 400.0);
    rt.frame(0.0);
    let left = rt.state.terminal.group_menu.clone().expect("group menu");
    assert!(
        left.default_submenu_open,
        "delayed leave keeps the submenu open"
    );
    let due = left.default_submenu_hide_at.expect("150ms hide deadline");
    update(
        &mut rt.state,
        Action::TerminalGroupMenuDefaultHideDue { clock: due - 0.01 },
    );
    assert!(
        rt.state
            .terminal
            .group_menu
            .as_ref()
            .unwrap()
            .default_submenu_open
    );
    update(
        &mut rt.state,
        Action::TerminalGroupMenuDefaultHideDue { clock: due },
    );
    assert!(
        !rt.state
            .terminal
            .group_menu
            .as_ref()
            .unwrap()
            .default_submenu_open
    );
    assert!(
        rt.state
            .terminal
            .group_menu
            .as_ref()
            .unwrap()
            .default_submenu_hide_at
            .is_none()
    );
    rt.pointer_move(12.0, 401.0);
    rt.frame(0.0);
    assert!(rt.find("terminal-group-menu-profiles").is_none());
    assert!(rt.find("terminal-group-menu").is_some());

    update(&mut rt.state, Action::TerminalGroupMenuDefaultHover(true));
    update(
        &mut rt.state,
        Action::TerminalGroupMenuDefaultLeave { due: 2.0 },
    );
    assert!(
        rt.state
            .terminal
            .group_menu
            .as_ref()
            .unwrap()
            .default_submenu_open
    );
    update(&mut rt.state, Action::TerminalGroupMenuDefaultHover(true));
    assert!(
        rt.state
            .terminal
            .group_menu
            .as_ref()
            .unwrap()
            .default_submenu_hide_at
            .is_none()
    );

    click(&mut rt, "terminal-group-menu-scrim");
    rt.frame(0.0);
    assert!(rt.state.terminal.group_menu.is_none());
}

#[test]
fn r4b_navigator_header_actions_create_and_clear_and_tab_center_action() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    if let Some(current) = state.files.current.clone() {
        state.files.workspaces = vec![current];
    }
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "terminal-group-new-1");
    rt.frame(0.0);
    assert!(rt.state.terminal.creating);
    assert_eq!(
        rt.state.terminal.preferred_workspace.as_deref(),
        Some("workspace-demo")
    );
    assert!(rt.state.terminal.split_pending.is_none());

    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "terminal-group-clear-1");
    rt.frame(0.0);
    assert!(rt.state.terminal.sessions.is_empty());
    assert!(rt.state.terminal.active_session_id.is_none());

    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "terminal-tab-center-0");
    rt.frame(0.0);
    assert!(rt.state.terminal.center_sessions.contains("term-fixture"));
    assert_eq!(
        rt.state.terminal.active_session_id.as_deref(),
        Some("term-fixture-2")
    );
}

#[test]
fn r4b_terminal_group_menu_opens_profiles_and_clears_workspace_sessions() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    update(
        &mut state,
        Action::TerminalProfilesLoaded(vec!["powershell".into(), "pwsh".into(), "cmd".into()]),
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("terminal-group-more-0").is_some());
    click(&mut rt, "terminal-group-more-1");
    let menu = rt.state.terminal.group_menu.clone().expect("group menu");
    assert_eq!(menu.group, "adlo-demo");
    assert_eq!(menu.workspace_id.as_deref(), Some("workspace-demo"));
    assert_eq!(menu.anchor, "terminal-group-more-1");
    for key in [
        "terminal-group-menu",
        "terminal-group-menu-scrim",
        "terminal-group-menu-remove",
        "terminal-group-menu-clear",
        "terminal-group-menu-new",
        "terminal-group-menu-default",
    ] {
        assert!(rt.find(key).is_some(), "group menu key missing: {key}");
    }
    let more_rect = rect(&rt, "terminal-group-more-1");
    let menu_rect = rect(&rt, "terminal-group-menu");
    // The empty default group now renders its launcher row above this
    // workspace group's header.
    assert_eq!(more_rect, [1053.0, 244.0, 22.0, 22.0]);
    assert_eq!(menu_rect[1], more_rect[1]);
    assert!(menu_rect[2] >= 200.0);
    assert!((more_rect[0] - (menu_rect[0] + menu_rect[2]) - 4.0).abs() < 0.01);
    assert_eq!(menu_rect[3], 137.0);
    assert!(rt.find("terminal-group-menu-profiles").is_none());

    click(&mut rt, "terminal-group-menu-remove");
    assert!(rt.find("terminal-group-menu").is_none());
    assert!(rt.find("workspace-remove-dialog").is_some());
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("workspace-remove-confirm")
    );
    click(&mut rt, "workspace-remove-cancel");
    assert!(rt.find("workspace-remove-dialog").is_none());
    assert_eq!(rt.state.terminal.sessions.len(), 2);

    click(&mut rt, "terminal-group-more-1");
    click(&mut rt, "terminal-group-menu-default");
    let menu = rt
        .state
        .terminal
        .group_menu
        .as_ref()
        .expect("group menu stays open");
    assert!(menu.default_submenu_open);
    assert!(rt.find("terminal-group-menu-profiles").is_some());
    let submenu = rect(&rt, "terminal-group-menu-profiles");
    let default_row = rect(&rt, "terminal-group-menu-default");
    assert_eq!(default_row[3], 30.0);
    assert_eq!(submenu[1], default_row[1]);
    assert_eq!(submenu[0], default_row[0] + default_row[2] + 6.0);
    assert_eq!(submenu[2], 120.0);
    assert_eq!(submenu[3], 98.0);
    for profile in ["powershell", "pwsh", "cmd"] {
        assert!(
            rt.find(&format!("terminal-group-menu-profile-{profile}"))
                .is_some(),
            "profile row missing: {profile}"
        );
    }
    let scrim = rect(&rt, "terminal-group-menu-scrim");
    let (scrim_x, scrim_y) = (scrim[0] + 4.0, scrim[1] + scrim[3] - 4.0);
    rt.pointer_down(scrim_x, scrim_y);
    rt.pointer_up(scrim_x, scrim_y);
    rt.frame(0.0);
    assert!(rt.state.terminal.group_menu.is_none());
    assert!(rt.find("terminal-group-menu").is_none());

    click(&mut rt, "terminal-group-more-1");
    click(&mut rt, "terminal-group-menu-clear");
    assert!(rt.state.terminal.group_menu.is_none());
    assert!(rt.state.terminal.sessions.is_empty());
    assert!(rt.state.terminal.active_session_id.is_none());
    assert!(rt.find("terminal-group-menu").is_none());
}

#[test]
fn r4b_terminal_group_menu_scene_uses_legacy_metrics_and_flips_at_viewport_edge() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_group_menu(&mut state);
    let rt = runtime(state, 1280.0, 800.0);
    let more = rect(&rt, "terminal-group-more-1");
    let menu = rect(&rt, "terminal-group-menu");
    let default_row = rect(&rt, "terminal-group-menu-default");
    let submenu = rect(&rt, "terminal-group-menu-profiles");
    // The long localized default label grows the 176px minimum content width,
    // so the side menu flips left of the trigger while the submenu still fits right.
    assert!(
        menu[2] >= 200.0,
        "menu should fit the full default label: {menu:?}"
    );
    assert_eq!(menu[1], more[1]);
    assert!((more[0] - (menu[0] + menu[2]) - 4.0).abs() < 0.01);
    assert_eq!(default_row[3], 30.0);
    assert_eq!(submenu[1], default_row[1]);
    assert!((submenu[0] - (default_row[0] + default_row[2] + 6.0)).abs() < 0.01);
    assert_eq!(submenu[2], 120.0);
    assert_eq!(submenu[3], 128.0);
    assert!(submenu[0] + submenu[2] <= 1272.0);
    assert!(menu[0] + menu[2] <= 1272.0);
}

#[test]
fn r4b_terminal_group_default_profiles_persist_and_drive_group_creation() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let current = state.files.current.clone().expect("workspace fixture");
    state.files.workspaces = vec![current];
    update(
        &mut state,
        Action::TerminalProfilesLoaded(vec!["powershell".into(), "pwsh".into(), "cmd".into()]),
    );

    let effects = update(
        &mut state,
        Action::TerminalSelectGroupDefaultProfile {
            workspace_id: None,
            profile: "pwsh".into(),
        },
    );
    let ui_state = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui.clone()),
            _ => None,
        })
        .expect("global default persists");
    assert_eq!(
        ui_state.shell.as_ref().unwrap()["terminal"]["defaultTerminalProfile"],
        "pwsh"
    );
    let effects = update(
        &mut state,
        Action::TerminalSelectGroupDefaultProfile {
            workspace_id: Some("workspace-demo".into()),
            profile: "cmd".into(),
        },
    );
    let ui_state = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui.clone()),
            _ => None,
        })
        .expect("workspace default persists");
    assert_eq!(
        ui_state.shell.as_ref().unwrap()["terminal"]["workspaceDefaultProfiles"]["workspace-demo"],
        "cmd"
    );
    assert_eq!(state.terminal.group_menu, None);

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
    assert_eq!(
        restored.terminal.default_terminal_profile.as_deref(),
        Some("pwsh")
    );
    assert_eq!(
        restored
            .terminal
            .workspace_default_profiles
            .get("workspace-demo")
            .map(String::as_str),
        Some("cmd")
    );

    let effects = update(
        &mut state,
        Action::TerminalNewSessionInGroup(Some("workspace-demo".into())),
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::TerminalCreate {
                shell: Some(shell),
                cwd: Some(cwd),
                ..
            } if shell == "cmd" && cwd == "E:/workspaces/adlo-demo"
        )),
        "workspace group uses its own default profile: {effects:?}"
    );
    assert_eq!(state.terminal.preferred_shell, None);
    state.terminal.creating = false;
    let effects = update(&mut state, Action::TerminalNewSessionInGroup(None));
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::TerminalCreate {
                shell: Some(shell),
                cwd: None,
                ..
            } if shell == "pwsh"
        )),
        "default group inherits the global default profile: {effects:?}"
    );
    state.terminal.creating = false;
    update(
        &mut state,
        Action::TerminalSelectPreferredShell("cmd".into()),
    );
    let effects = update(&mut state, Action::TerminalNewSession);
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::TerminalCreate {
                shell: Some(shell),
                ..
            } if shell == "cmd"
        )),
        "the toolbar shell selector stays independent of group defaults: {effects:?}"
    );
}

#[test]
fn r4b_empty_directory_group_launcher_creates_in_the_group_workspace() {
    let mut offline = AppState::new(None, None);
    scenes::scene_terminal(&mut offline);
    let mut rt = runtime(offline, 1280.0, 800.0);
    let launcher = rect(&rt, "terminal-group-empty-0");
    let header = rect(&rt, "terminal-group-0");
    let tree = rect(&rt, "terminal-tabs");
    assert!((launcher[2] - tree[2]).abs() <= 1.0, "full-width launcher");
    assert!(
        (launcher[3] - 28.0).abs() <= 1.0,
        "launcher height {launcher:?}"
    );
    assert!(
        (launcher[1] - (header[1] + header[3])).abs() <= 1.0,
        "launcher sits directly under its header: header {header:?}, launcher {launcher:?}"
    );
    click(&mut rt, "terminal-group-empty-0");
    rt.frame(0.0);
    assert!(
        !rt.state.terminal.creating,
        "offline fixtures keep the launcher disabled instead of faking a session"
    );
    assert!(rt.state.terminal.sessions.len() == 2);

    let mut online = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut online);
    let mut rt = runtime(online, 1280.0, 800.0);
    click(&mut rt, "terminal-group-toggle-0");
    rt.frame(0.0);
    assert!(rt.state.terminal.collapsed_groups.contains("默认终端目录"));
    assert!(rt.find("terminal-group-empty-0").is_none());
    click(&mut rt, "terminal-group-toggle-0");
    rt.frame(0.0);
    assert!(rt.find("terminal-group-empty-0").is_some());

    click(&mut rt, "terminal-group-empty-0");
    rt.frame(0.0);
    assert!(
        rt.state.terminal.creating,
        "clicking the empty default group starts a terminal in its directory"
    );
    assert!(rt.state.terminal.split_pending.is_none());
    assert!(rt.state.terminal.preferred_workspace.is_none());
    assert!(
        !rt.state.terminal.collapsed_groups.contains("默认终端目录"),
        "creating expands the default group"
    );
    assert!(rt.find("terminal-rename-input").is_none());

    let second = WorkspaceMeta {
        id: "workspace-second".into(),
        path: "E:/workspaces/second".into(),
        root_path: "E:/workspaces/second".into(),
        name: "second".into(),
        created_at: 1,
        updated_at: 1,
        last_opened_at: 1,
    };
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let demo = state.files.current.clone().expect("demo workspace");
    state.files.current = Some(second.clone());
    state.files.workspaces = vec![demo, second];
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("terminal-group-empty-2").is_some());
    click(&mut rt, "terminal-group-empty-2");
    rt.frame(0.0);
    assert!(rt.state.terminal.creating);
    assert_eq!(
        rt.state.terminal.preferred_workspace.as_deref(),
        Some("workspace-second"),
        "a workspace group launcher starts in that workspace's directory"
    );
    assert!(rt.state.terminal.split_pending.is_none());
}
