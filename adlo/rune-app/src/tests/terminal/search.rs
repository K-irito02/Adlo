use super::super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::update;
use adlo_protocol::TerminalSnapshot;

#[test]
fn r4b_terminal_search_matching_handles_case_unicode_and_scrollback() {
    use crate::features::terminal::{find_line_matches, search_snapshot};

    assert_eq!(
        find_line_matches("AbABab", "ab"),
        vec![(0, 2), (2, 4), (4, 6)]
    );
    assert_eq!(find_line_matches("aaaa", "aa"), vec![(0, 2), (2, 4)]);
    assert!(find_line_matches("anything", "   ").is_empty());
    assert!(find_line_matches("anything", "").is_empty());
    assert_eq!(find_line_matches("Äpfel äpfel", "ÄP"), vec![(0, 2), (6, 8)]);
    let snapshot = TerminalSnapshot {
        session_id: "search".into(),
        revision: 1,
        running: true,
        exit_code: None,
        cols: 20,
        rows: 2,
        scrollback: vec!["first HELLO".into(), "between".into()],
        lines: vec!["hello hello".into(), "nothing".into()],
        cursor_row: 1,
        cursor_col: 0,
        ..Default::default()
    };
    let matches = search_snapshot(&snapshot, "hello");
    assert_eq!(
        matches
            .iter()
            .map(|matched| (matched.line, matched.start, matched.end))
            .collect::<Vec<_>>(),
        vec![(0, 6, 11), (2, 0, 5), (2, 6, 11)]
    );
}

#[test]
fn r4b_terminal_search_scene_highlights_navigates_wraps_and_closes() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_search(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.frame(0.0);
    let count_text = |rt: &rune::Runtime<AppState>| {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("terminal-search-count"))
            .and_then(|element| element.text)
    };
    assert!(rt.find("terminal-search").is_some());
    assert!(rt.find("terminal-search-input").is_some());
    assert_eq!(count_text(&rt).as_deref(), Some("5/6"));
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("terminal-search-input"),
        "opening the search bar focuses its input"
    );
    assert_eq!(rt.state.terminal.search_matches().len(), 6);
    let _ = rect(&rt, "terminal-search");

    press(&mut rt, rune::Key::Enter);
    assert_eq!(rt.state.terminal.search_current, 5);
    assert_eq!(count_text(&rt).as_deref(), Some("6/6"));
    press(&mut rt, rune::Key::Enter);
    assert_eq!(rt.state.terminal.search_current, 0);
    assert_eq!(count_text(&rt).as_deref(), Some("1/6"));
    rt.key(rune::KeyEvent {
        key: rune::Key::Enter,
        mods: rune::Mods {
            shift: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    assert_eq!(rt.state.terminal.search_current, 5);
    assert_eq!(count_text(&rt).as_deref(), Some("6/6"));

    rt.update(|state, _| {
        state.terminal.search_input.text = "no such text".into();
        update(state, Action::TerminalSearchQueryChanged);
    });
    rt.frame(0.0);
    assert_eq!(count_text(&rt).as_deref(), Some("0/0"));
    press(&mut rt, rune::Key::Enter);
    assert_eq!(rt.state.terminal.search_current, 0);
    assert!(rt.state.terminal.search_open);

    rt.update(|state, _| {
        state.terminal.search_input.text = "search target".into();
        update(state, Action::TerminalSearchQueryChanged);
    });
    rt.frame(0.0);
    assert_eq!(count_text(&rt).as_deref(), Some("1/6"));
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    rt.frame(0.0);
    assert!(!rt.state.terminal.search_open);
    assert!(rt.find("terminal-search").is_none());
    assert_eq!(focused_key(&rt).as_deref(), Some("terminal-input"));
}

#[test]
fn r4b_terminal_search_shortcut_targets_active_host_and_closes_on_navigation() {
    let mut state = AppState::new(None, None);
    scenes::scene_terminal_scrollback(&mut state);
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-fixture") {
        snapshot.lines[0] = "Hello hello".into();
    }
    let mut rt = runtime(state, 1280.0, 800.0);
    focus(&mut rt, "terminal-input");
    rt.key(rune::KeyEvent {
        key: rune::Key::Text("f".into()),
        mods: rune::Mods {
            cmd: true,
            alt: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    assert!(rt.state.terminal.search_open_for("terminal"));
    assert_eq!(focused_key(&rt).as_deref(), Some("terminal-search-input"));
    // Cmd/Ctrl+Alt+F toggles the same bar closed again.
    rt.key(rune::KeyEvent {
        key: rune::Key::Command('f'),
        mods: rune::Mods {
            cmd: true,
            alt: true,
            ..Default::default()
        },
    });
    rt.frame(0.0);
    assert!(!rt.state.terminal.search_open);

    let mut state = AppState::new(None, None);
    scenes::scene_center_terminal(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.update(|state, _| {
        update(
            state,
            Action::TerminalToggleSearch {
                prefix: Some("center-terminal".into()),
            },
        );
    });
    rt.frame(0.0);
    assert!(rt.find("center-terminal-search").is_some());
    assert!(rt.find("terminal-search").is_none());
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("center-terminal-search-input")
    );
    click(&mut rt, "tool-tab-files");
    assert!(!rt.state.terminal.search_open);
}
