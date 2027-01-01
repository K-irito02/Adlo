use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::{Action, Effect, update};
use crate::features::terminal::TerminalTestTrace;
use adlo_protocol::{
    TerminalColor, TerminalGraphic, TerminalGraphicPlacement, TerminalGraphicProtocol,
    TerminalHyperlinkLine, TerminalHyperlinkRun, TerminalKeyAction, TerminalMouseAction,
    TerminalMouseButton, TerminalSnapshot, TerminalStyleRun, TerminalStyledLine,
    TerminalUnderlineStyle,
};

fn take_trace(rt: &mut rune::Runtime<AppState>) -> Vec<TerminalTestTrace> {
    std::mem::take(&mut rt.state.terminal.test_trace)
}

fn tracked_state(mouse_shape: Option<&str>) -> AppState {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal(&mut state);
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.mouse_tracking = true;
        snapshot.mouse_shape = mouse_shape.map(str::to_string);
    }
    state
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 63) as usize] as char);
        out.push(TABLE[((triple >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[test]
fn r4b_terminal_screen_dispatches_keys_shortcuts_and_release() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    focus(&mut rt, "terminal-screen");
    let _ = take_trace(&mut rt);

    let key = |key: rune::Key, mods: rune::Mods| rune::KeyEvent { key, mods };
    rt.key(key(rune::Key::Text("a".into()), rune::Mods::default()));
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(matches!(
        trace.as_slice(),
        [TerminalTestTrace::Key(req)]
            if req.session_id == "term-fixture"
                && req.key == "a"
                && req.text.as_deref() == Some("a")
                && req.action == TerminalKeyAction::Press
                && req.modifiers.is_empty()
                && !req.repeat
    ));

    // Ctrl+C with no selection must reach the PTY as a key, not be swallowed.
    rt.key(key(
        rune::Key::Text("c".into()),
        rune::Mods {
            ctrl: true,
            cmd: true,
            ..Default::default()
        },
    ));
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(matches!(
        trace.as_slice(),
        [TerminalTestTrace::Key(req)]
            if req.key == "c" && req.modifiers == vec!["ctrl".to_string()]
                && req.action == TerminalKeyAction::Press
    ));

    for (event_key, expected) in [
        (rune::Key::Enter, "enter"),
        (rune::Key::Backspace, "backspace"),
        (rune::Key::Tab, "tab"),
        (rune::Key::Escape, "escape"),
        (rune::Key::Up, "arrowup"),
        (rune::Key::Down, "arrowdown"),
        (rune::Key::Left, "arrowleft"),
        (rune::Key::Right, "arrowright"),
        (rune::Key::Home, "home"),
        (rune::Key::End, "end"),
        (rune::Key::PageUp, "pageup"),
        (rune::Key::PageDown, "pagedown"),
        (rune::Key::Insert, "insert"),
        (rune::Key::Delete, "delete"),
        (rune::Key::Function(24), "f24"),
    ] {
        rt.key(key(event_key, rune::Mods::default()));
        rt.frame(0.0);
        let trace = take_trace(&mut rt);
        assert!(
            matches!(
                trace.as_slice(),
                [TerminalTestTrace::Key(req)] if req.key == expected
            ),
            "expected key {expected}, trace {trace:?}"
        );
    }

    // Shift+Tab and Alt+Arrow carry modifiers.
    rt.key(key(
        rune::Key::Tab,
        rune::Mods {
            shift: true,
            ..Default::default()
        },
    ));
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(matches!(
        trace.as_slice(),
        [TerminalTestTrace::Key(req)]
            if req.key == "tab" && req.modifiers == vec!["shift".to_string()]
    ));
    rt.key(key(
        rune::Key::Left,
        rune::Mods {
            ctrl: true,
            shift: true,
            ..Default::default()
        },
    ));
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(matches!(
        trace.as_slice(),
        [TerminalTestTrace::Key(req)]
            if req.key == "arrowleft"
                && req.modifiers == vec!["ctrl".to_string(), "shift".to_string()]
    ));

    // Key release reports Release.
    rt.key_up(key(rune::Key::Enter, rune::Mods::default()));
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(matches!(
        trace.as_slice(),
        [TerminalTestTrace::Key(req)]
            if req.key == "enter" && req.action == TerminalKeyAction::Release
    ));

    // Shift+Space and super modifier mapping.
    rt.key(key(
        rune::Key::Text(" ".into()),
        rune::Mods {
            shift: true,
            ..Default::default()
        },
    ));
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(matches!(
        trace.as_slice(),
        [TerminalTestTrace::Key(req)]
            if req.key == "space" && req.text.as_deref() == Some(" ")
                && req.modifiers == vec!["shift".to_string()]
    ));
    rt.key(key(
        rune::Key::Text("x".into()),
        rune::Mods {
            logo: true,
            ..Default::default()
        },
    ));
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(matches!(
        trace.as_slice(),
        [TerminalTestTrace::Key(req)]
            if req.modifiers == vec!["super".to_string()]
    ));

    // The composer keeps its own typing and does not leak terminal keys.
    focus(&mut rt, "terminal-input");
    let _ = take_trace(&mut rt);
    rt.key(key(rune::Key::Text("z".into()), rune::Mods::default()));
    rt.frame(0.0);
    assert!(take_trace(&mut rt).is_empty());
    assert!(rt.state.terminal.input.text.contains('z'));

    // Escape while search is open closes search instead of going to the PTY.
    focus(&mut rt, "terminal-screen");
    rt.update(|s, _| {
        s.terminal.search_open = true;
        s.terminal.search_host = Some("terminal".into());
    });
    rt.frame(0.0);
    let _ = take_trace(&mut rt);
    rt.key(key(rune::Key::Escape, rune::Mods::default()));
    rt.frame(0.0);
    assert!(!rt.state.terminal.search_open);
    assert!(
        take_trace(&mut rt).is_empty(),
        "Escape belongs to the open search bar"
    );
}

#[test]
fn r4b_terminal_screen_focus_reports_dec_1004_and_ime_composition() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);

    focus(&mut rt, "terminal-screen");
    let trace = take_trace(&mut rt);
    assert!(
        trace.iter().any(|event| matches!(
            event,
            TerminalTestTrace::Focus(req)
                if req.session_id == "term-fixture" && req.focused
        )),
        "focusing the active terminal screen reports focus: {trace:?}"
    );
    assert_eq!(
        rt.state.terminal.cursor_focus.as_deref(),
        Some("terminal-screen")
    );

    // IME preedit renders at the cursor, hides the cursor and suppresses keys.
    rt.hooks.on_ime = Some(crate::features::terminal::view::terminal_on_ime);
    rt.ime(rune::Ime::Preedit("ni".into(), Some((2, 2)), Vec::new()));
    rt.frame(0.0);
    let preedit = rt
        .state
        .terminal
        .ime_preedit_for("term-fixture")
        .expect("preedit recorded");
    assert_eq!(preedit.text, "ni");
    assert!(rt.find("terminal-ime-preedit").is_some());
    let preedit_text = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("terminal-ime-preedit-text"))
        .and_then(|element| element.text);
    assert_eq!(preedit_text.as_deref(), Some("ni"));
    assert!(rt.find("terminal-cursor").is_none());
    assert!(rt.find("terminal-ime-anchor").is_some());

    let _ = take_trace(&mut rt);
    rt.key(rune::KeyEvent {
        key: rune::Key::Text("a".into()),
        mods: rune::Mods::default(),
    });
    rt.frame(0.0);
    assert!(
        take_trace(&mut rt).is_empty(),
        "keys are ignored while a composition is open"
    );

    rt.ime(rune::Ime::Commit("你".into()));
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(matches!(
        trace.as_slice(),
        [TerminalTestTrace::Key(req)]
            if req.key == "ime"
                && req.text.as_deref() == Some("你")
                && req.action == TerminalKeyAction::Press
    ));
    assert!(rt.state.terminal.ime_preedit_for("term-fixture").is_none());
    assert!(rt.find("terminal-cursor").is_some());

    // Blur clears an in-progress composition and reports focus loss.
    rt.ime(rune::Ime::Preedit("ab".into(), None, Vec::new()));
    rt.frame(0.0);
    assert!(rt.state.terminal.ime_preedit_for("term-fixture").is_some());
    focus(&mut rt, "terminal-input");
    rt.frame(0.0);
    assert!(rt.state.terminal.ime_preedit_for("term-fixture").is_none());
    let trace = take_trace(&mut rt);
    assert!(
        trace.iter().any(|event| matches!(
            event,
            TerminalTestTrace::Focus(req)
                if req.session_id == "term-fixture" && !req.focused
        )),
        "blur reports focus loss: {trace:?}"
    );
}

#[test]
fn r4b_terminal_screen_paste_uses_bracketed_snapshot_mode() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal(&mut state);
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.bracketed_paste = true;
    }
    let mut rt = runtime(state, 1280.0, 800.0);
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    rt.frame(0.0);
    board.set_text("echo x\necho y");
    focus(&mut rt, "terminal-screen");
    let _ = take_trace(&mut rt);

    rt.update(|_, tx| tx.request_paste());
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(
        trace.iter().any(|event| matches!(
            event,
            TerminalTestTrace::Paste(req)
                if req.session_id == "term-fixture"
                    && req.text == "echo x\necho y"
                    && req.bracketed == Some(true)
        )),
        "bracketed paste uses the snapshot mode: {trace:?}"
    );

    rt.update(|s, _| {
        if let Some(snapshot) = s.terminal.snapshots.get_mut("term-fixture") {
            snapshot.bracketed_paste = false;
        }
    });
    rt.frame(0.0);
    rt.update(|_, tx| tx.request_paste());
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(trace.iter().any(|event| matches!(
        event,
        TerminalTestTrace::Paste(req)
            if req.session_id == "term-fixture" && req.bracketed == Some(false)
    )));

    // Composer paste stays owned by the text field.
    focus(&mut rt, "terminal-input");
    let _ = take_trace(&mut rt);
    rt.update(|_, tx| tx.request_paste());
    rt.frame(0.0);
    assert!(
        !take_trace(&mut rt)
            .iter()
            .any(|event| matches!(event, TerminalTestTrace::Paste(_)))
    );
}

#[test]
fn r4b_terminal_mouse_tracking_reports_buttons_motion_wheel_and_cursor() {
    let mut state = tracked_state(Some("crosshair"));
    scenes::scene_terminal(&mut state);
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.mouse_tracking = true;
        snapshot.mouse_shape = Some("crosshair".into());
    }
    let mut rt = runtime(state, 1280.0, 800.0);
    let screen = rect(&rt, "terminal-screen");
    let cell_w = 6.9_f32;
    let cell_h = 16.0_f32;
    let px = screen[0] + 8.0 + 2.0 * cell_w + 3.0;
    let py = screen[1] + 8.0 + 1.0 * cell_h + 4.0;

    rt.pointer_move(px, py);
    rt.frame(0.0);
    assert_eq!(
        rt.cursor(),
        rune::Cursor::Crosshair,
        "OSC 22 mouse shape maps to the Rune cursor"
    );
    let _ = take_trace(&mut rt);

    rt.pointer_down(px, py);
    rt.frame(1.0 / 60.0);
    let trace = take_trace(&mut rt);
    let press = trace
        .iter()
        .find_map(|event| match event {
            TerminalTestTrace::Mouse(req) if req.action == TerminalMouseAction::Press => Some(req),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing press mouse request in {trace:?}"));
    assert_eq!(press.session_id, "term-fixture");
    assert_eq!(press.button, Some(TerminalMouseButton::Left));
    assert_eq!(press.col, Some(2));
    assert_eq!(press.row, Some(1));
    let geometry = press.geometry.as_ref().expect("geometry supplied");
    assert!((geometry.cell_width - 6.9).abs() < 0.01);
    assert!((geometry.cell_height - 16.0).abs() < 0.01);
    assert!((geometry.padding_left - 8.0).abs() < 0.01);
    assert!(press.pixel_x.is_some() && press.pixel_y.is_some());
    assert_eq!(
        rt.state.terminal.pointer_button,
        Some(("term-fixture".into(), TerminalMouseButton::Left))
    );

    rt.pointer_move(px + cell_w, py);
    rt.frame(1.0 / 60.0);
    let trace = take_trace(&mut rt);
    let motion = trace
        .iter()
        .find_map(|event| match event {
            TerminalTestTrace::Mouse(req) if req.action == TerminalMouseAction::Motion => Some(req),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing motion request in {trace:?}"));
    assert_eq!(motion.button, Some(TerminalMouseButton::Left));
    assert_eq!(motion.col, Some(3));

    rt.pointer_up(px + cell_w, py);
    rt.frame(1.0 / 60.0);
    let trace = take_trace(&mut rt);
    assert!(trace.iter().any(|event| matches!(
        event,
        TerminalTestTrace::Mouse(req)
            if req.action == TerminalMouseAction::Release
                && req.button == Some(TerminalMouseButton::Left)
    )));
    assert!(rt.state.terminal.pointer_button.is_none());

    // Wheel is reported as buttons 4/5 and does not scroll the viewport.
    rt.wheel_xy(px, py, 0.0, -16.0);
    rt.frame(1.0 / 60.0);
    let trace = take_trace(&mut rt);
    assert!(trace.iter().any(|event| matches!(
        event,
        TerminalTestTrace::Mouse(req)
            if req.action == TerminalMouseAction::Press
                && req.button == Some(TerminalMouseButton::Four)
    )));
    assert_eq!(
        rt.state
            .terminal
            .scroll_metrics_for("term-fixture")
            .map(|metrics| metrics.offset)
            .unwrap_or(0.0),
        0.0
    );

    // Dragging under tracking does not create a native text selection.
    rt.pointer_down(px, py);
    rt.frame(1.0 / 60.0);
    rt.pointer_move(px + 120.0, py + 48.0);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(px + 120.0, py + 48.0);
    rt.frame(1.0 / 60.0);
    assert!(
        rt.selected_text().is_none(),
        "text selection is disabled while mouse tracking is active"
    );
}

#[test]
fn r4b_terminal_osc8_hyperlinks_combine_with_weblinks_visible_only() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal(&mut state);
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.lines[0] = "docs here".into();
        snapshot.lines[1] = "plain https://plain.example/y".into();
        snapshot.hyperlinks = vec![
            TerminalHyperlinkLine {
                runs: vec![TerminalHyperlinkRun {
                    start: 0,
                    length: 4,
                    uri: "https://osc8.example/x".into(),
                    id: None,
                }],
            },
            TerminalHyperlinkLine::default(),
        ];
        snapshot.scrollback = vec!["history row".into()];
        snapshot.scrollback_hyperlinks = vec![TerminalHyperlinkLine {
            runs: vec![TerminalHyperlinkRun {
                start: 0,
                length: 7,
                uri: "https://osc8.example/history".into(),
                id: None,
            }],
        }];
    }
    let mut rt = runtime(state, 1280.0, 800.0);
    let (x, y) = rt
        .find("https://osc8.example/x")
        .expect("visible OSC 8 hyperlink is clickable");
    assert!(
        rt.find("https://osc8.example/history").is_none(),
        "OSC 8 links in scrollback are not clickable"
    );
    assert!(
        rt.find("https://plain.example/y").is_some(),
        "plain WebLinks still combine with OSC 8 runs"
    );
    rt.pointer_move(x, y);
    rt.frame(0.0);
    assert_eq!(rt.cursor(), rune::Cursor::Pointer);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.take_url_requests(), ["https://osc8.example/x"]);

    // Mouse tracking suppresses link activation.
    rt.update(|s, _| {
        if let Some(snapshot) = s.terminal.snapshots.get_mut("term-fixture") {
            snapshot.mouse_tracking = true;
        }
    });
    rt.frame(0.0);
    assert!(rt.find("https://osc8.example/x").is_none());
    assert!(rt.find("https://plain.example/y").is_none());
}

#[test]
fn r4b_terminal_extended_sgr_full_width_background_and_color_overrides() {
    use crate::features::terminal::view::{
        terminal_line_decorations, terminal_line_text, terminal_screen_bg, terminal_screen_fg,
        terminal_style_spans_for,
    };

    let tokens = crate::design::tokens(true);
    let mut snapshot = TerminalSnapshot {
        foreground_color: Some(TerminalColor::Rgb {
            r: 200,
            g: 201,
            b: 202,
        }),
        background_color: Some(TerminalColor::Rgb {
            r: 10,
            g: 20,
            b: 30,
        }),
        cursor_color: Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 }),
        ..Default::default()
    };
    snapshot
        .palette
        .insert(1, TerminalColor::Rgb { r: 9, g: 8, b: 7 });
    assert_eq!(
        terminal_screen_fg(&snapshot, tokens),
        rune::Color::srgb(0xc8c9ca)
    );
    assert_eq!(
        terminal_screen_bg(&snapshot, tokens),
        rune::Color::srgb(0x0a141e)
    );

    let styled = TerminalStyledLine {
        width: 5,
        runs: vec![
            TerminalStyleRun {
                start: 0,
                length: 1,
                foreground: Some(TerminalColor::Indexed { index: 1 }),
                background: Some(TerminalColor::Indexed { index: 4 }),
                bold: true,
                dim: false,
                faint: true,
                italic: true,
                underline: true,
                underline_style: TerminalUnderlineStyle::Curly,
                underline_color: Some(TerminalColor::Rgb { r: 4, g: 5, b: 6 }),
                blink: true,
                strikethrough: true,
                overline: true,
                invisible: false,
                inverse: false,
            },
            TerminalStyleRun {
                start: 2,
                length: 3,
                foreground: None,
                background: Some(TerminalColor::Rgb {
                    r: 50,
                    g: 60,
                    b: 70,
                }),
                bold: false,
                dim: false,
                faint: false,
                italic: false,
                underline: false,
                underline_style: TerminalUnderlineStyle::None,
                underline_color: None,
                blink: false,
                strikethrough: false,
                overline: false,
                invisible: true,
                inverse: false,
            },
        ],
    };
    let text = terminal_line_text("A B", Some(&styled));
    assert_eq!(text, "A B  ", "trailing background cells are padded");
    let spans = terminal_style_spans_for(&text, Some(&styled), tokens, Some(&snapshot));
    assert_eq!(spans.len(), 2);
    assert_eq!(
        spans[0].color,
        Some(rune::Color::srgb(0x090807).alpha(0.55)),
        "palette override + faint alpha"
    );
    assert_eq!(spans[0].weight, Some(700.0));
    assert!(spans[0].italic);
    assert_eq!(
        spans[0].underline,
        Some(rune::Color::srgb(0x040506)),
        "SGR 58 underline color"
    );
    assert_eq!(spans[0].bg, Some(rune::Color::srgb(0x81a2be)));
    assert_eq!(
        spans[1].color,
        Some(rune::Color::srgb(0xc8c9ca).alpha(0.0)),
        "invisible keeps layout but paints transparent"
    );
    assert_eq!(spans[1].bg, Some(rune::Color::srgb(0x323c46)));

    let decorations = terminal_line_decorations(&text, Some(&styled), tokens, Some(&snapshot));
    assert_eq!(
        decorations.strikes,
        vec![(0, 1, Some(rune::Color::srgb(0x090807)))]
    );
    assert_eq!(
        decorations.overlines,
        vec![(0, 1, Some(rune::Color::srgb(0x090807)))]
    );

    // Render integration: padded row, canvas colors and cursor override.
    let mut state = AppState::new(None, None);
    scenes::scene_terminal(&mut state);
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.lines[0] = "A B".into();
        snapshot.styled_lines = vec![styled.clone()];
        snapshot.background_color = Some(TerminalColor::Rgb {
            r: 10,
            g: 20,
            b: 30,
        });
        snapshot.foreground_color = Some(TerminalColor::Rgb {
            r: 200,
            g: 201,
            b: 202,
        });
        snapshot.cursor_color = Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 });
        snapshot.cursor_style = adlo_protocol::TerminalCursorStyle::Block;
        snapshot.cursor_visible = true;
    }
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.frame(0.0);
    let line = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("terminal-line-0"))
        .expect("line rendered");
    assert_eq!(
        line.text.as_deref(),
        Some("A B  "),
        "styled row pads full-width background cells"
    );
    let wrap = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("terminal-screen-wrap"))
        .expect("wrap rendered");
    assert_eq!(wrap.fill, rune::Color::srgb(0x0a141e));
    focus(&mut rt, "terminal-screen");
    let cursor = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("terminal-cursor-shape-block"))
        .expect("focused block cursor rendered");
    assert_eq!(cursor.fill, rune::Color::srgb(0x010203));
}

#[test]
fn r4b_terminal_graphics_fetch_decode_and_render_placement() {
    let mut rgba = Vec::new();
    for _ in 0..4 {
        rgba.extend_from_slice(&[255, 0, 0, 255]);
    }
    let placement = TerminalGraphicPlacement {
        id: 7,
        placement_id: 0,
        protocol: TerminalGraphicProtocol::Kitty,
        row: 1,
        col: 2,
        cols: 2,
        rows: 1,
        x: 0,
        y: 0,
        pixel_width: 2,
        pixel_height: 2,
        format: "rgba".into(),
    };
    let graphic = TerminalGraphic {
        placement: placement.clone(),
        payload_base64: base64_encode(&rgba),
        byte_len: rgba.len() as u64,
    };

    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal(&mut state);
    let mut snapshot = state.terminal.snapshots["term-fixture"].clone();
    snapshot.graphics = vec![placement.clone()];
    let effects = update(&mut state, Action::TerminalSnapshotLoaded(snapshot));
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::TerminalGraphics { session_id } if session_id == "term-fixture"
    )));
    let effects = update(
        &mut state,
        Action::TerminalGraphicsLoaded {
            session_id: "term-fixture".into(),
            graphics: vec![graphic],
        },
    );
    assert!(effects.is_empty());
    assert_eq!(state.terminal.graphics_for("term-fixture").len(), 1);
    // A repeat snapshot with the same placements does not refetch.
    let snapshot = state.terminal.snapshots["term-fixture"].clone();
    let effects = update(&mut state, Action::TerminalSnapshotLoaded(snapshot));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::TerminalGraphics { .. }))
    );

    state.base_url = None;
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.frame(0.0);
    let (gx, gy) = rt
        .find("terminal-graphic-7-0")
        .expect("decoded graphic placement renders");
    let screen = rect(&rt, "terminal-screen");
    let expected_x = screen[0] + 8.0 + 2.0 * 6.9;
    let expected_y = screen[1] + 8.0 + 1.0 * 16.0;
    assert!((gx - (expected_x + 2.0 * 6.9 * 0.5)).abs() < 1.0);
    assert!((gy - (expected_y + 8.0)).abs() < 1.0);
}

#[test]
fn r4b_terminal_split_pane_screen_uses_same_keyboard_and_focus_wiring() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    let key = "center-terminal-pane-term-split-fixture-2-screen";
    focus(&mut rt, key);
    let trace = take_trace(&mut rt);
    assert!(
        trace.iter().any(|event| matches!(
            event,
            TerminalTestTrace::Focus(req)
                if req.session_id == "term-split-fixture-2" && req.focused
        )),
        "focused active split pane reports focus: {trace:?}"
    );
    rt.key(rune::KeyEvent {
        key: rune::Key::Text("q".into()),
        mods: rune::Mods::default(),
    });
    rt.frame(0.0);
    let trace = take_trace(&mut rt);
    assert!(matches!(
        trace.as_slice(),
        [TerminalTestTrace::Key(req)]
            if req.session_id == "term-split-fixture-2" && req.key == "q"
    ));
}

#[test]
fn r4b_terminal_scroll_metrics_move_cursor_show_scrollbar_and_query_scrolls() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_scrollback(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.frame(0.0);
    rt.frame(0.016);
    let screen = rect(&rt, "terminal-screen");
    let metrics = rt
        .state
        .terminal
        .scroll_metrics_for("term-fixture")
        .expect("scroll metrics reported");
    assert!(metrics.max > 0.0, "scrollback overflows the viewport");
    assert!(rt.find("terminal-scrollbar-term-fixture").is_some());
    let cursor_before = rect(&rt, "terminal-cursor");
    let thumb_before = rect(&rt, "terminal-scrollbar-term-fixture-thumb");

    // Wheel up scrolls toward history, moves the cursor with the content and
    // eventually hides it once it leaves the viewport.
    rt.wheel_xy(screen[0] + 40.0, screen[1] + 40.0, 0.0, 2000.0);
    rt.frame(0.016);
    rt.frame(0.016);
    let scrolled = rt
        .state
        .terminal
        .scroll_metrics_for("term-fixture")
        .unwrap();
    assert!(
        scrolled.offset < metrics.offset,
        "wheel up decreased the offset"
    );
    let thumb_after = rect(&rt, "terminal-scrollbar-term-fixture-thumb");
    assert!(
        thumb_after[1] < thumb_before[1],
        "thumb moves up while scrolling toward history"
    );
    assert!(
        rt.find("terminal-cursor").is_none(),
        "the cursor hides when scrolled offscreen"
    );

    // Back to the bottom restores the cursor at the same visual cell.
    rt.wheel_xy(screen[0] + 40.0, screen[1] + 40.0, 0.0, -4000.0);
    rt.frame(0.016);
    rt.frame(0.016);
    let cursor_after = rect(&rt, "terminal-cursor");
    assert!((cursor_after[1] - cursor_before[1]).abs() < 1.0);
    assert!(rt.find("terminal-scrollbar-term-fixture").is_some());

    // Typing a search query that only matches the first history row scrolls
    // the viewport to the current match.
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_scrollback(&mut state);
    state.terminal.search_open = true;
    state.terminal.search_host = Some("terminal".into());
    state.terminal.search_input = rune::TextEdit::default();
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.frame(0.0);
    rt.frame(0.016);
    focus(&mut rt, "terminal-search-input");
    let before = rt
        .state
        .terminal
        .scroll_metrics_for("term-fixture")
        .expect("metrics")
        .offset;
    for ch in "history line 01".chars() {
        rt.key(rune::KeyEvent {
            key: rune::Key::Text(ch.to_string()),
            mods: rune::Mods::default(),
        });
        rt.frame(0.016);
    }
    for _ in 0..20 {
        rt.frame(0.016);
    }
    assert_eq!(rt.state.terminal.search_input.text, "history line 01");
    let after = rt
        .state
        .terminal
        .scroll_metrics_for("term-fixture")
        .expect("metrics")
        .offset;
    assert!(
        after < before * 0.5,
        "query change scrolls to the current match: before {before}, after {after}"
    );
}
