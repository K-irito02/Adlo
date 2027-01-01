use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::state::ToolId;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use adlo_protocol::TerminalCursorStyle;
use adlo_protocol::TerminalSessionInfo;
use adlo_protocol::TerminalSnapshot;

#[test]
fn r4a_terminal_session_actions_poll_input_kill_and_recovery() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    state.shell.active_tool = ToolId::Terminal;
    let workspace = r3_changes_workspace();
    state.files.current = Some(workspace.clone());
    let effects = update(&mut state, Action::TerminalEnsureSession);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate { cwd: Some(cwd), cols: 48, rows: 32, .. }]
            if cwd == &workspace.root_path
    ));
    assert!(state.terminal.creating);
    assert!(state.terminal.auto_started);
    assert!(update(&mut state, Action::TerminalEnsureSession).is_empty());

    let info = TerminalSessionInfo {
        session_id: "term-test".into(),
        shell: "cmd".into(),
        cwd: workspace.root_path.clone(),
        cols: 80,
        rows: 24,
        running: true,
        exit_code: None,
    };
    let effects = update(&mut state, Action::TerminalSessionCreated(info));
    assert!(matches!(
        effects.first(),
        Some(Effect::TerminalSnapshot { session_id }) if session_id == "term-test"
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert!(!state.terminal.creating);
    assert_eq!(state.terminal.session_id(), Some("term-test"));

    let snapshot = TerminalSnapshot {
        session_id: "term-test".into(),
        revision: 2,
        running: true,
        exit_code: None,
        cols: 80,
        rows: 24,
        lines: vec!["hello".into()],
        scrollback: Vec::new(),
        cursor_row: 0,
        cursor_col: 5,
        ..Default::default()
    };
    update(&mut state, Action::TerminalSnapshotLoaded(snapshot.clone()));
    assert_eq!(state.terminal.snapshots.get("term-test"), Some(&snapshot));
    assert!(state.terminal.running());

    state.terminal.input.text = "echo hello".into();
    let effects = update(&mut state, Action::TerminalInputSubmit);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalInput { session_id, data }]
            if session_id == "term-test" && data == "echo hello\r"
    ));
    assert!(state.terminal.sending);
    assert!(state.terminal.input.text.is_empty());
    assert!(update(&mut state, Action::TerminalInputSubmit).is_empty());
    update(
        &mut state,
        Action::TerminalInputFailed("network down".into()),
    );
    assert!(!state.terminal.sending);
    assert_eq!(state.terminal.input.text, "echo hello");
    assert_eq!(state.terminal.error.as_deref(), Some("network down"));
    let effects = update(&mut state, Action::TerminalInputSubmit);
    assert_eq!(effects.len(), 1);
    update(&mut state, Action::TerminalInputSent);
    assert!(!state.terminal.sending);
    assert!(state.terminal.error.is_none());

    let effects = update(&mut state, Action::TerminalKill);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalKill { session_id }] if session_id == "term-test"
    ));
    update(
        &mut state,
        Action::TerminalKillResult {
            session_id: "term-test".into(),
            ok: true,
        },
    );
    assert!(!state.terminal.running());
    assert!(!state.terminal.snapshots.get("term-test").unwrap().running);
    let effects = update(&mut state, Action::TerminalNewSession);
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalCreate { .. }]
    ));
    assert_eq!(state.terminal.sessions.len(), 1);
    assert!(!state.terminal.sessions[0].running);
    assert!(state.terminal.creating);

    let mut offline = AppState::new(None, None);
    assert!(update(&mut offline, Action::TerminalEnsureSession).is_empty());
    assert!(offline.terminal.auto_started);
    assert!(offline.terminal.error.is_some());
    assert!(!offline.terminal.creating);
}

#[test]
fn r4a_terminal_scene_renders_screen_input_and_controls() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.frame(0.0);
    let measured = crate::features::terminal::view::grid_for_rect(rect(&rt, "terminal-screen"));
    assert_eq!(rt.state.terminal.viewport, Some(measured));
    for key in [
        "tool-tab-terminal",
        "terminal-panel",
        "terminal-toolbar",
        "terminal-shell-pill",
        "terminal-new",
        "terminal-shell-toggle",
        "terminal-layout-toggle",
        "terminal-layout-equal",
        "terminal-layout-free",
        "terminal-auto-layout",
        "terminal-add-pane",
        "terminal-custom-layout",
        "terminal-more",
        "terminal-navigator",
        "terminal-navigator-title",
        "terminal-navigator-count",
        "terminal-group-0",
        "terminal-group-toggle-0",
        "terminal-group-toggle-1",
        "terminal-group-new-0",
        "terminal-group-new-1",
        "terminal-screen",
        "terminal-line-0",
        "terminal-tabs",
        "terminal-tab-0",
        "terminal-tab-1",
        "terminal-tab-close-0",
        "terminal-tab-center-0",
        "terminal-group-clear-0",
        "terminal-group-clear-1",
        "terminal-clear-all",
        "terminal-input",
        "terminal-send",
        "terminal-region-actions",
        "terminal-maximize",
        "terminal-kill",
    ] {
        assert!(rt.find(key).is_some(), "terminal key missing: {key}");
    }
    click(&mut rt, "terminal-navigator-toggle");
    assert!(rt.find("terminal-navigator").is_none());
    rt.frame(0.0);
    assert!(
        rt.state.terminal.viewport.expect("viewport").0 > measured.0,
        "collapsing the terminal navigator must widen the measured terminal"
    );
    click(&mut rt, "terminal-navigator-toggle");
    rt.frame(0.0);
    assert!(rt.find("terminal-navigator").is_some());
    assert_eq!(rt.state.terminal.viewport, Some(measured));
    assert!(rt.find("terminal-tab-0").is_some());
    click(&mut rt, "terminal-group-toggle-1");
    assert!(rt.state.terminal.collapsed_groups.contains("adlo-demo"));
    assert!(rt.find("terminal-tab-0").is_none());
    click(&mut rt, "terminal-group-toggle-1");
    assert!(rt.find("terminal-tab-0").is_some());
}

#[test]
fn r4b_terminal_scrollback_scene_prepends_history_before_screen_lines() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_scrollback(&mut state);
    let rt = runtime(state, 1280.0, 800.0);
    let elements = rt.elements();
    let line_text = |key: &str| {
        elements
            .iter()
            .find(|element| element.key.as_deref() == Some(key))
            .and_then(|element| element.text.clone())
    };
    assert_eq!(
        line_text("terminal-line-0").as_deref(),
        Some("history line 01")
    );
    assert_eq!(
        line_text("terminal-line-39").as_deref(),
        Some("history line 40")
    );
    assert_eq!(
        line_text("terminal-line-40").as_deref(),
        Some("Adlo Terminal")
    );
    assert_eq!(
        line_text("terminal-line-46").as_deref(),
        Some("PS E:\\workspaces\\adlo-demo> ")
    );
    assert!(rt.find("terminal-line-71").is_some());
    assert!(rt.find("terminal-line-72").is_none());
    assert_eq!(
        rt.state.terminal.snapshots["term-fixture"].scrollback.len(),
        40
    );
}

#[test]
fn r4b_terminal_viewport_resize_dedupes_tracks_pending_and_follows_session_changes() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    assert!(state.terminal.viewport.is_none());

    let effects = update(
        &mut state,
        Action::TerminalViewportResized { cols: 60, rows: 40 },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalResize { session_id, cols: 60, rows: 40 }]
            if session_id == "term-fixture"
    ));
    assert_eq!(state.terminal.viewport, Some((60, 40)));
    assert!(
        state
            .terminal
            .resize_pending
            .as_ref()
            .is_some_and(|pending| pending.session_id == "term-fixture"
                && pending.cols == 60
                && pending.rows == 40)
    );
    assert!(
        update(
            &mut state,
            Action::TerminalViewportResized { cols: 60, rows: 40 }
        )
        .is_empty()
    );

    let effects = update(
        &mut state,
        Action::TerminalResizeResult {
            session_id: "term-fixture".into(),
            cols: 60,
            rows: 40,
            ok: true,
        },
    );
    assert!(effects.is_empty());
    assert!(state.terminal.resize_pending.is_none());
    let active = state.terminal.active_session().expect("active session");
    assert_eq!((active.cols, active.rows), (60, 40));
    let snapshot = state.terminal.active_snapshot().expect("active snapshot");
    assert_eq!((snapshot.cols, snapshot.rows), (60, 40));
    assert!(state.terminal.next_poll_at.is_none());

    let effects = update(
        &mut state,
        Action::TerminalViewportResized { cols: 70, rows: 44 },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalResize { session_id, cols: 70, rows: 44 }]
            if session_id == "term-fixture"
    ));
    update(
        &mut state,
        Action::TerminalResizeFailed {
            session_id: "term-fixture".into(),
            message: "resize denied".into(),
        },
    );
    assert!(state.terminal.resize_pending.is_none());
    assert_eq!(state.terminal.error.as_deref(), Some("resize denied"));
    let active = state.terminal.active_session().expect("active session");
    assert_eq!((active.cols, active.rows), (60, 40));

    state.terminal.error = None;
    let effects = update(
        &mut state,
        Action::TerminalSelectSession("term-fixture-2".into()),
    );
    assert!(matches!(
        effects.first(),
        Some(Effect::TerminalResize { session_id, cols: 70, rows: 44 })
            if session_id == "term-fixture-2"
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_))),
        "selecting a terminal tab saves the active root for restart restoration"
    );
    assert!(
        state
            .terminal
            .resize_pending
            .as_ref()
            .is_some_and(|pending| pending.session_id == "term-fixture-2")
    );

    let effects = update(
        &mut state,
        Action::TerminalViewportResized { cols: 1, rows: 1 },
    );
    assert_eq!(state.terminal.viewport, Some((20, 4)));
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalResize { session_id, cols: 20, rows: 4 }]
            if session_id == "term-fixture-2"
    ));
    let effects = update(
        &mut state,
        Action::TerminalCloseSession("term-fixture-2".into()),
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::TerminalKill { session_id } if session_id == "term-fixture-2")),
        "closing the session must still kill its real PTY"
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::TerminalResize { session_id, cols: 20, rows: 4 } if session_id == "term-fixture")),
        "the remaining active session must inherit the measured viewport"
    );
    assert_eq!(
        state
            .terminal
            .resize_pending
            .as_ref()
            .map(|pending| pending.session_id.as_str()),
        Some("term-fixture")
    );
}

#[test]
fn r4b_terminal_ansi_spans_use_ghostty_palette_byte_ranges_and_attributes() {
    use crate::features::terminal::view::{terminal_ansi_color, terminal_style_spans};
    use adlo_protocol::{TerminalColor, TerminalStyleRun, TerminalStyledLine};

    let tokens = crate::design::tokens(true);
    assert_eq!(
        terminal_ansi_color(TerminalColor::Indexed { index: 1 }, tokens),
        rune::Color::srgb(0xcc6666)
    );
    assert_eq!(
        terminal_ansi_color(TerminalColor::Indexed { index: 15 }, tokens),
        rune::Color::srgb(0xeaeaea)
    );
    assert_eq!(
        terminal_ansi_color(TerminalColor::Indexed { index: 196 }, tokens),
        rune::Color::srgb(0xff0000)
    );
    assert_eq!(
        terminal_ansi_color(TerminalColor::Indexed { index: 232 }, tokens),
        rune::Color::srgb(0x080808)
    );
    assert_eq!(
        terminal_ansi_color(TerminalColor::Rgb { r: 1, g: 2, b: 3 }, tokens),
        rune::Color::srgb(0x010203)
    );

    let styled = TerminalStyledLine {
        runs: vec![TerminalStyleRun {
            start: 1,
            length: 2,
            foreground: Some(TerminalColor::Indexed { index: 1 }),
            background: Some(TerminalColor::Indexed { index: 4 }),
            bold: true,
            dim: false,
            faint: false,
            italic: true,
            underline: true,
            underline_style: adlo_protocol::TerminalUnderlineStyle::Single,
            underline_color: None,
            blink: false,
            strikethrough: false,
            overline: false,
            invisible: false,
            inverse: false,
        }],
        width: 0,
    };
    let spans = terminal_style_spans("héllo", Some(&styled), tokens);
    assert_eq!(spans.len(), 1);
    let span = &spans[0];
    assert_eq!((span.start, span.end), (1, 4));
    assert_eq!(span.color, Some(rune::Color::srgb(0xcc6666)));
    assert_eq!(span.bg, Some(rune::Color::srgb(0x81a2be)));
    assert_eq!(span.weight, Some(700.0));
    assert!(span.italic);
    assert_eq!(span.underline, Some(rune::Color::srgb(0xcc6666)));
    assert!(terminal_style_spans("abc", None, tokens).is_empty());
}

#[test]
fn r4b_terminal_weblinks_detect_lowercase_http_ranges_in_utf8_bytes() {
    use crate::features::terminal::terminal_url_links;

    let line = "见 https://例子.test/路径 \"x\"; http://a.test/b, tail";
    let links = terminal_url_links(line);
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].1, "https://例子.test/路径");
    assert_eq!(&line[links[0].0.clone()], links[0].1);
    assert_eq!(links[1].1, "http://a.test/b,");
    assert_eq!(&line[links[1].0.clone()], links[1].1);
    assert!(
        terminal_url_links("HTTPS://EXAMPLE.COM and ftp://example.com").is_empty(),
        "only lowercase http(s) links match the legacy WebLinks pattern"
    );
    assert_eq!(
        terminal_url_links("xhttp://").len(),
        1,
        "a scheme may start mid-token like the legacy global regexp"
    );
}

#[test]
fn r4b_terminal_weblinks_open_on_plain_click_not_drag_or_scrollback() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_split(&mut state);
    let mut lines = vec![
        "open https://example.com/x now".to_string(),
        "docs <https://example.org/a>".to_string(),
    ];
    while lines.len() < 32 {
        lines.push(String::new());
    }
    state.terminal.snapshots.insert(
        "term-center-fixture".into(),
        TerminalSnapshot {
            session_id: "term-center-fixture".into(),
            revision: 2,
            running: true,
            exit_code: None,
            cols: 48,
            rows: 32,
            lines,
            scrollback: vec!["history https://history.example/x".into()],
            cursor_row: 1,
            cursor_col: 0,
            ..Default::default()
        },
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.frame(0.0);
    let (x, y) = rt
        .find("https://example.com/x")
        .expect("visible rows expose their WebLinks");
    assert!(
        rt.find("https://history.example/x").is_none(),
        "scrollback rows are not WebLinks"
    );
    assert!(
        rt.find("https://example.org/a").is_some(),
        "angle brackets end a link in the visible screen"
    );

    rt.pointer_move(x, y);
    rt.frame(0.0);
    assert_eq!(rt.cursor(), rune::Cursor::Pointer);

    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(
        rt.take_url_requests(),
        ["https://example.com/x"],
        "a plain single click asks the system handler to open the link"
    );
    assert_eq!(
        rt.state
            .terminal
            .pane_active
            .get("term-center-fixture")
            .map(String::as_str),
        Some("term-center-fixture"),
        "clicking a link also activates its pane"
    );

    let (x, y) = rt
        .find("https://example.com/x")
        .expect("the link remains after focusing its pane");
    rt.pointer_down(x, y);
    for step in 1..=6 {
        rt.pointer_move(x + 120.0 * step as f32 / 6.0, y);
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_up(x + 120.0, y);
    rt.frame(0.0);
    assert!(
        rt.take_url_requests().is_empty(),
        "dragging from a link selects text instead of opening it"
    );
    assert!(
        rt.selected_text().is_some(),
        "the drag leaves a terminal text selection"
    );

    let (x, y) = rt
        .find("https://example.org/a")
        .expect("the second link remains after the drag selection");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(
        rt.take_url_requests(),
        ["https://example.org/a"],
        "a single click opens one request and clears the drag selection"
    );
    assert!(rt.selected_text().is_none());
}

#[test]
fn r4b_terminal_cursor_theme_position_focus_visibility_and_blink() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal(&mut state);
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.cursor_row = 1;
        snapshot.cursor_col = 4;
        snapshot.cursor_visible = true;
        snapshot.cursor_style = TerminalCursorStyle::Block;
        snapshot.cursor_blinking = true;
    }
    let cursor_present = |rt: &rune::Runtime<AppState>| rt.find("terminal-cursor").is_some();
    let redraw = |rt: &mut rune::Runtime<AppState>| {
        rt.pointer_move(950.0, 255.0);
        rt.frame(0.0);
        rt.pointer_move(1100.0, 400.0);
        rt.frame(0.0);
    };
    let mut rt = runtime(state, 1280.0, 800.0);
    let screen = rect(&rt, "terminal-screen");
    let cursor = rect(&rt, "terminal-cursor");
    assert!(
        (cursor[0] - (screen[0] + 8.0 + 4.0 * 6.9)).abs() < 0.6,
        "cursor x aligns with the cell grid: {cursor:?} vs {screen:?}"
    );
    assert!(
        (cursor[1] - (screen[1] + 8.0 + 16.0)).abs() < 0.6,
        "cursor y aligns with the row grid: {cursor:?} vs {screen:?}"
    );
    assert!((cursor[2] - 6.9).abs() < 0.1);
    assert!((cursor[3] - 16.0).abs() < 0.1);
    assert!(rt.find("terminal-cursor-shape-block-hollow").is_some());
    assert_eq!(rt.state.terminal.cursor_focus, None);

    // Unfocused screens keep the hollow block visible even during blink-off.
    rt.state.terminal.cursor_blink_hidden = true;
    redraw(&mut rt);
    assert!(cursor_present(&rt));

    // Clicking the screen focuses it; focused blinking hides on the off phase.
    click(&mut rt, "terminal-screen");
    rt.frame(0.0);
    redraw(&mut rt);
    assert_eq!(
        rt.state.terminal.cursor_focus.as_deref(),
        Some("terminal-screen")
    );
    assert!(cursor_present(&rt));
    assert!(rt.find("terminal-cursor-shape-block").is_some());
    rt.state.terminal.cursor_blink_hidden = true;
    redraw(&mut rt);
    assert!(
        !cursor_present(&rt),
        "focused blinking cursor hides on the blink-off phase"
    );
    rt.state.terminal.cursor_blink_hidden = false;
    redraw(&mut rt);
    assert!(cursor_present(&rt));

    // DECTCEM hidden removes the cursor in both focus states.
    if let Some(snapshot) = rt.state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.cursor_visible = false;
    }
    redraw(&mut rt);
    assert!(!cursor_present(&rt));
    if let Some(snapshot) = rt.state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.cursor_visible = true;
        snapshot.cursor_style = TerminalCursorStyle::Bar;
        snapshot.cursor_blinking = false;
    }
    rt.state.terminal.cursor_blink_hidden = false;
    redraw(&mut rt);
    assert!(cursor_present(&rt));
    let bar = rect(&rt, "terminal-cursor-shape-bar");
    assert!((bar[2] - 1.0).abs() < 0.01, "bar cursor rect: {bar:?}");
    assert!((bar[3] - 16.0).abs() < 0.1);
    assert!(rt.find("terminal-cursor-shape-block").is_none());

    // Moving the cursor moves the live-offset wrapper.
    if let Some(snapshot) = rt.state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.cursor_row = 2;
        snapshot.cursor_col = 5;
    }
    redraw(&mut rt);
    let moved = rect(&rt, "terminal-cursor");
    assert!(
        (moved[0] - (screen[0] + 8.0 + 5.0 * 6.9)).abs() < 0.6,
        "moved cursor x: {moved:?}"
    );
    assert!(
        (moved[1] - (screen[1] + 8.0 + 2.0 * 16.0)).abs() < 0.6,
        "moved cursor y: {moved:?}"
    );

    // Losing focus returns to the hollow block even with a bar style.
    update(
        &mut rt.state,
        Action::TerminalScreenFocus {
            key: "terminal-screen".into(),
            focused: false,
            clock: 0.0,
        },
    );
    redraw(&mut rt);
    assert!(rt.state.terminal.cursor_focus.is_none());
    assert!(cursor_present(&rt));
    let hollow = rect(&rt, "terminal-cursor-shape-block-hollow");
    assert!((hollow[2] - 6.9).abs() < 0.1);
    assert!((hollow[3] - 16.0).abs() < 0.1);

    // Legacy terminal canvas background tokens.
    let light = crate::design::theme::tokens(false);
    let dark = crate::design::theme::tokens(true);
    assert_eq!(light.terminal_bg, rune::Color::srgb(0xf8f8f8));
    assert_eq!(dark.terminal_bg, rune::Color::srgb(0x0c0c0c));
}
