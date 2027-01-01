use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use adlo_protocol::TerminalSnapshot;

#[test]
fn r4b_terminal_paste_action_targets_running_sessions_and_keeps_composer() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    state.terminal.center_input = rune::TextEdit::new("draft");
    let effects = update(
        &mut state,
        Action::TerminalPaste {
            session_id: "term-split-fixture-2".into(),
            text: "echo pasted\r".into(),
            has_media: false,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalInput { session_id, data }]
            if session_id == "term-split-fixture-2" && data == "echo pasted\r"
    ));
    assert_eq!(state.terminal.center_input.text, "draft");
    assert!(state.terminal.error.is_none());

    let effects = update(
        &mut state,
        Action::TerminalPaste {
            session_id: "term-center-fixture".into(),
            text: String::new(),
            has_media: true,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalInput { session_id, data }]
            if session_id == "term-center-fixture" && data == "\u{16}"
    ));
    assert!(
        update(
            &mut state,
            Action::TerminalPaste {
                session_id: "term-center-fixture".into(),
                text: String::new(),
                has_media: false,
            },
        )
        .is_empty(),
        "an empty clipboard without media does nothing"
    );
    assert!(
        update(
            &mut state,
            Action::TerminalPaste {
                session_id: "missing-session".into(),
                text: "ignored".into(),
                has_media: false,
            },
        )
        .is_empty()
    );
    if let Some(session) = state
        .terminal
        .sessions
        .iter_mut()
        .find(|session| session.session_id == "term-center-fixture")
    {
        session.running = false;
    }
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-center-fixture") {
        snapshot.running = false;
    }
    assert!(
        update(
            &mut state,
            Action::TerminalPaste {
                session_id: "term-center-fixture".into(),
                text: "ignored".into(),
                has_media: false,
            },
        )
        .is_empty(),
        "paste is not sent to an exited pane"
    );

    let mut offline = AppState::new(None, None);
    scenes::scene_terminal_split(&mut offline);
    let effects = update(
        &mut offline,
        Action::TerminalPaste {
            session_id: "term-center-fixture".into(),
            text: "offline".into(),
            has_media: false,
        },
    );
    assert!(effects.is_empty());
    assert_eq!(
        offline.terminal.error.as_deref(),
        Some(crate::i18n::t(offline.language, "workspace.offline"))
    );
}

#[test]
fn r4b_terminal_native_selection_copies_only_selected_rows_with_trimmed_ends() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_split(&mut state);
    let mut lines = vec!["  LEFT_ONE    ".to_string(), "  LEFT_TWO    ".to_string()];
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
            scrollback: Vec::new(),
            cursor_row: 1,
            cursor_col: 0,
            ..Default::default()
        },
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    rt.frame(0.0);
    let first = rect(&rt, "center-terminal-pane-term-center-fixture-line-0");
    let second = rect(&rt, "center-terminal-pane-term-center-fixture-line-1");
    let (x0, y0) = (first[0] + 0.5, first[1] + first[3] / 2.0);
    let (x1, y1) = (second[0] + 230.0, second[1] + second[3] / 2.0);
    rt.pointer_move(x0, y0);
    rt.pointer_down(x0, y0);
    rt.frame(1.0 / 60.0);
    for step in 1..=6 {
        let t = step as f32 / 6.0;
        rt.pointer_move(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_up(x1, y1);
    rt.frame(1.0 / 60.0);
    let selected = rt
        .selected_text()
        .expect("dragging across the terminal rows selects text");
    assert!(
        selected.contains("LEFT_ONE") && selected.contains("LEFT_TWO"),
        "the selection spans both rows: {selected:?}"
    );
    rt.key(rune::KeyEvent {
        key: rune::Key::Command('c'),
        mods: rune::Mods {
            cmd: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    let copied = board
        .content()
        .expect("Cmd/Ctrl+C writes the selection to the clipboard");
    assert_eq!(copied.text(), "  LEFT_ONE\n  LEFT_TWO");
    assert_eq!(
        rt.state
            .terminal
            .pane_active
            .get("term-center-fixture")
            .map(String::as_str),
        Some("term-center-fixture"),
        "dragging a selection in the other pane activates that pane"
    );
}

#[test]
fn r4b_terminal_root_paste_routes_only_from_a_focused_screen() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_split(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    rt.frame(0.0);
    board.set_text("from clipboard");

    focus(&mut rt, "center-terminal-pane-term-split-fixture-2-screen");
    rt.update(|_, tx| tx.request_paste());
    rt.frame(0.0);
    assert_eq!(
        rt.state.terminal.error.as_deref(),
        Some(crate::i18n::t(rt.state.language, "workspace.offline")),
        "the terminal screen's paste reaches the paste action"
    );

    rt.state.terminal.error = None;
    focus(&mut rt, "center-terminal-input");
    rt.update(|_, tx| tx.request_paste());
    rt.frame(0.0);
    assert!(
        rt.state.terminal.error.is_none(),
        "a focused composer owns paste and must not fall through to the screen"
    );
}

#[test]
fn r4b_terminal_selection_colors_match_the_legacy_editor_selection_rgba() {
    let dark =
        crate::features::terminal::view::terminal_selection_color(crate::design::tokens(true));
    let light =
        crate::features::terminal::view::terminal_selection_color(crate::design::tokens(false));
    assert_eq!(
        dark,
        rune::Color::srgb(0x60a5fa).alpha(0.22),
        "dark terminal selection is rgba(96, 165, 250, 0.22)"
    );
    assert_eq!(
        light,
        rune::Color::srgb(0x2563eb).alpha(0.18),
        "light terminal selection is rgba(37, 99, 235, 0.18)"
    );
}
