use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::terminal_runtime::normalize_reported_cwd;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use adlo_protocol::{
    TerminalEvent, TerminalEventRecord, TerminalEventsQuery, TerminalFocusRequest,
    TerminalKeyAction, TerminalKeyRequest, TerminalMouseAction, TerminalMouseButton,
    TerminalMouseGeometry, TerminalMouseRequest, TerminalPasteRequest, TerminalSnapshot,
    TerminalWin32Key,
};

fn online_split_state() -> AppState {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_terminal_split(&mut state);
    state
}

#[test]
fn r4b_terminal_key_action_emits_key_request_and_ignores_inactive_sessions() {
    let mut state = online_split_state();
    let win32 = TerminalWin32Key {
        virtual_key: 0x41,
        scan_code: 0x1e,
        extended: false,
        has_unicode_char: true,
        unicode_char: 0x61,
    };
    let effects = update(
        &mut state,
        Action::TerminalKey {
            session_id: "term-split-fixture-2".into(),
            key: "a".into(),
            action: TerminalKeyAction::Press,
            text: Some("A".into()),
            modifiers: vec!["shift".into()],
            repeat: false,
            unshifted_codepoint: Some(0x61),
            win32: Some(win32),
        },
    );
    let expected = TerminalKeyRequest {
        session_id: "term-split-fixture-2".into(),
        key: "a".into(),
        action: TerminalKeyAction::Press,
        text: Some("A".into()),
        modifiers: vec!["shift".into()],
        repeat: false,
        unshifted_codepoint: Some(0x61),
        win32: Some(win32),
    };
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalKey(request)] if *request == expected
    ));
    let encoded = serde_json::to_value(&expected).unwrap();
    assert_eq!(encoded["sessionId"], "term-split-fixture-2");
    assert_eq!(encoded["action"], "press");
    assert_eq!(encoded["modifiers"][0], "shift");
    assert_eq!(encoded["win32"]["virtualKey"], 0x41);
    assert_eq!(encoded["unshiftedCodepoint"], 0x61);

    assert!(
        update(
            &mut state,
            Action::TerminalKey {
                session_id: "missing".into(),
                key: "a".into(),
                action: TerminalKeyAction::Press,
                text: None,
                modifiers: Vec::new(),
                repeat: false,
                unshifted_codepoint: None,
                win32: None,
            },
        )
        .is_empty(),
        "unknown sessions do not emit a key effect"
    );
    if let Some(snapshot) = state.terminal.snapshots.get_mut("term-split-fixture-2") {
        snapshot.running = false;
    }
    assert!(
        update(
            &mut state,
            Action::TerminalKey {
                session_id: "term-split-fixture-2".into(),
                key: "a".into(),
                action: TerminalKeyAction::Press,
                text: None,
                modifiers: Vec::new(),
                repeat: false,
                unshifted_codepoint: None,
                win32: None,
            },
        )
        .is_empty(),
        "exited panes do not accept key input"
    );

    let mut offline = AppState::new(None, None);
    scenes::scene_terminal_split(&mut offline);
    assert!(
        update(
            &mut offline,
            Action::TerminalKey {
                session_id: "term-split-fixture-2".into(),
                key: "a".into(),
                action: TerminalKeyAction::Press,
                text: None,
                modifiers: Vec::new(),
                repeat: false,
                unshifted_codepoint: None,
                win32: None,
            },
        )
        .is_empty()
    );
    assert_eq!(
        offline.terminal.error.as_deref(),
        Some(crate::i18n::t(offline.language, "workspace.offline"))
    );
}

#[test]
fn r4b_terminal_paste_text_action_emits_paste_request_without_changing_legacy_paste() {
    let mut state = online_split_state();
    let effects = update(
        &mut state,
        Action::TerminalPasteText {
            session_id: "term-split-fixture-2".into(),
            text: "echo bracketed".into(),
            bracketed: Some(true),
        },
    );
    let expected = TerminalPasteRequest {
        session_id: "term-split-fixture-2".into(),
        text: "echo bracketed".into(),
        bracketed: Some(true),
    };
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalPaste(request)] if *request == expected
    ));
    let encoded = serde_json::to_value(&expected).unwrap();
    assert_eq!(encoded["sessionId"], "term-split-fixture-2");
    assert_eq!(encoded["text"], "echo bracketed");
    assert_eq!(encoded["bracketed"], true);

    let unbracketed = TerminalPasteRequest {
        session_id: "term-split-fixture-2".into(),
        text: "plain".into(),
        bracketed: None,
    };
    let encoded = serde_json::to_value(&unbracketed).unwrap();
    assert!(encoded.get("bracketed").is_none());

    assert!(
        update(
            &mut state,
            Action::TerminalPasteText {
                session_id: "term-split-fixture-2".into(),
                text: String::new(),
                bracketed: None,
            },
        )
        .is_empty(),
        "empty paste text emits no effect"
    );

    let legacy = update(
        &mut state,
        Action::TerminalPaste {
            session_id: "term-split-fixture-2".into(),
            text: "legacy".into(),
            has_media: false,
        },
    );
    assert!(matches!(
        legacy.as_slice(),
        [Effect::TerminalInput { session_id, data }]
            if session_id == "term-split-fixture-2" && data == "legacy"
    ));
}

#[test]
fn r4b_terminal_mouse_action_emits_mouse_request_with_geometry() {
    let mut state = online_split_state();
    let geometry = TerminalMouseGeometry {
        screen_width: 720.0,
        screen_height: 733.0,
        cell_width: 8.0,
        cell_height: 16.0,
        padding_left: 2.0,
        padding_top: 2.0,
    };
    let effects = update(
        &mut state,
        Action::TerminalMouse {
            session_id: "term-split-fixture-2".into(),
            action: TerminalMouseAction::Motion,
            button: Some(TerminalMouseButton::Left),
            modifiers: vec!["ctrl".into()],
            col: Some(4),
            row: Some(2),
            x: Some(40.5),
            y: Some(33.0),
            pixel_x: Some(40),
            pixel_y: Some(33),
            geometry: Some(geometry.clone()),
        },
    );
    let expected = TerminalMouseRequest {
        session_id: "term-split-fixture-2".into(),
        action: TerminalMouseAction::Motion,
        button: Some(TerminalMouseButton::Left),
        modifiers: vec!["ctrl".into()],
        col: Some(4),
        row: Some(2),
        x: Some(40.5),
        y: Some(33.0),
        pixel_x: Some(40),
        pixel_y: Some(33),
        geometry: Some(geometry),
    };
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalMouse(request)] if *request == expected
    ));
    let encoded = serde_json::to_value(&expected).unwrap();
    assert_eq!(encoded["action"], "motion");
    assert_eq!(encoded["button"], "left");
    assert_eq!(encoded["geometry"]["cellWidth"], 8.0);

    assert!(
        update(
            &mut state,
            Action::TerminalMouse {
                session_id: "missing".into(),
                action: TerminalMouseAction::Press,
                button: Some(TerminalMouseButton::Left),
                modifiers: Vec::new(),
                col: Some(1),
                row: Some(1),
                x: None,
                y: None,
                pixel_x: None,
                pixel_y: None,
                geometry: None,
            },
        )
        .is_empty()
    );

    let mut offline = AppState::new(None, None);
    scenes::scene_terminal_split(&mut offline);
    assert!(
        update(
            &mut offline,
            Action::TerminalMouse {
                session_id: "term-split-fixture-2".into(),
                action: TerminalMouseAction::Press,
                button: Some(TerminalMouseButton::Left),
                modifiers: Vec::new(),
                col: Some(1),
                row: Some(1),
                x: None,
                y: None,
                pixel_x: None,
                pixel_y: None,
                geometry: None,
            },
        )
        .is_empty()
    );
}

#[test]
fn r4b_terminal_focus_action_emits_focus_request_and_maps_failures() {
    let mut state = online_split_state();
    let effects = update(
        &mut state,
        Action::TerminalFocus {
            session_id: "term-split-fixture-2".into(),
            focused: true,
        },
    );
    let expected = TerminalFocusRequest {
        session_id: "term-split-fixture-2".into(),
        focused: true,
    };
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalFocus(request)] if *request == expected
    ));
    let encoded = serde_json::to_value(&expected).unwrap();
    assert_eq!(encoded["sessionId"], "term-split-fixture-2");
    assert_eq!(encoded["focused"], true);

    assert!(
        update(
            &mut state,
            Action::TerminalFocus {
                session_id: "missing".into(),
                focused: false,
            },
        )
        .is_empty()
    );
    let mut offline = AppState::new(None, None);
    scenes::scene_terminal_split(&mut offline);
    assert!(
        update(
            &mut offline,
            Action::TerminalFocus {
                session_id: "term-split-fixture-2".into(),
                focused: true,
            },
        )
        .is_empty()
    );

    let failed = crate::transport::perform(
        None,
        &Effect::TerminalFocus(TerminalFocusRequest {
            session_id: "s1".into(),
            focused: true,
        }),
    );
    assert!(matches!(
        failed.as_slice(),
        [Action::TerminalFocusFailed { session_id, .. }] if session_id == "s1"
    ));
    for action in failed {
        update(&mut state, action);
    }
    assert_eq!(
        state.terminal_runtime.last_error("s1"),
        Some("server is not configured")
    );
}

#[test]
fn r4b_terminal_poll_events_action_passes_since_cursor_and_validates_session() {
    let mut state = online_split_state();
    let effects = update(
        &mut state,
        Action::TerminalPollEvents {
            session_id: "term-split-fixture-2".into(),
            since: Some(7),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalEvents { session_id, since: Some(7) }]
            if session_id == "term-split-fixture-2"
    ));
    let effects = update(
        &mut state,
        Action::TerminalPollEvents {
            session_id: "term-split-fixture-2".into(),
            since: None,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::TerminalEvents { session_id, since: None }]
            if session_id == "term-split-fixture-2"
    ));
    let query = TerminalEventsQuery {
        session_id: "term-split-fixture-2".into(),
        since: Some(7),
    };
    let encoded = serde_json::to_value(&query).unwrap();
    assert_eq!(encoded["sessionId"], "term-split-fixture-2");
    assert_eq!(encoded["since"], 7);

    assert!(
        update(
            &mut state,
            Action::TerminalPollEvents {
                session_id: "missing".into(),
                since: Some(1),
            },
        )
        .is_empty()
    );
    let mut offline = AppState::new(None, None);
    scenes::scene_terminal_split(&mut offline);
    assert!(
        update(
            &mut offline,
            Action::TerminalPollEvents {
                session_id: "term-split-fixture-2".into(),
                since: None,
            },
        )
        .is_empty()
    );
}

#[test]
fn r4b_terminal_events_loaded_updates_seq_dropped_cwd_bell_title_and_clipboard() {
    let mut state = online_split_state();
    let events = vec![
        TerminalEventRecord {
            seq: 1,
            event: TerminalEvent::Bell,
        },
        TerminalEventRecord {
            seq: 2,
            event: TerminalEvent::Title {
                title: " build ".into(),
            },
        },
        TerminalEventRecord {
            seq: 3,
            event: TerminalEvent::Cwd {
                cwd: "/e/workspaces/adlo-demo".into(),
            },
        },
        TerminalEventRecord {
            seq: 4,
            event: TerminalEvent::Clipboard {
                selection: "c".into(),
                text: "aGVsbG8=".into(),
            },
        },
        TerminalEventRecord {
            seq: 5,
            event: TerminalEvent::Bell,
        },
    ];
    let effects = update(
        &mut state,
        Action::TerminalEventsLoaded {
            session_id: "term-split-fixture-2".into(),
            events,
            next_seq: 5,
            dropped: 2,
        },
    );
    assert!(effects.is_empty());
    let runtime = &state.terminal_runtime;
    assert_eq!(runtime.last_event_seq("term-split-fixture-2"), 5);
    assert_eq!(runtime.since("term-split-fixture-2"), Some(5));
    assert_eq!(runtime.bell_count("term-split-fixture-2"), 2);
    assert_eq!(runtime.title("term-split-fixture-2"), Some("build"));
    assert_eq!(
        runtime.effective_cwd("term-split-fixture-2"),
        Some("E:\\workspaces\\adlo-demo")
    );
    assert_eq!(runtime.dropped_count("term-split-fixture-2"), 2);
    assert_eq!(runtime.clipboard.len(), 1);
    assert_eq!(runtime.clipboard[0].session_id, "term-split-fixture-2");
    assert_eq!(runtime.clipboard[0].selection, "c");
    assert_eq!(runtime.clipboard[0].text, "aGVsbG8=");

    // A stale/short reply never moves the cursor backwards and the cumulative
    // dropped count keeps earlier lost events.
    update(
        &mut state,
        Action::TerminalEventsLoaded {
            session_id: "term-split-fixture-2".into(),
            events: Vec::new(),
            next_seq: 4,
            dropped: 1,
        },
    );
    assert_eq!(
        state
            .terminal_runtime
            .last_event_seq("term-split-fixture-2"),
        5
    );
    assert_eq!(
        state.terminal_runtime.dropped_count("term-split-fixture-2"),
        3
    );
}

#[test]
fn r4b_terminal_cwd_normalization_and_effective_cwd_helpers() {
    assert_eq!(
        normalize_reported_cwd("/e/workspaces/adlo-demo"),
        Some("E:\\workspaces\\adlo-demo".into())
    );
    assert_eq!(normalize_reported_cwd("/e"), Some("E:\\".into()));
    assert_eq!(normalize_reported_cwd("/e/"), Some("E:\\".into()));
    assert_eq!(
        normalize_reported_cwd("/home/adlo"),
        Some("/home/adlo".into())
    );
    assert_eq!(normalize_reported_cwd("  "), None);

    let mut state = online_split_state();
    assert_eq!(
        state.effective_cwd("term-split-fixture-2").as_deref(),
        Some("E:/workspaces/adlo-demo"),
        "without a report the session creation cwd is used"
    );
    let effects = update(
        &mut state,
        Action::TerminalCwdReported {
            session_id: "term-split-fixture-2".into(),
            cwd: "/e/projects/app".into(),
        },
    );
    assert!(effects.is_empty());
    assert_eq!(
        state.terminal_runtime.effective_cwd("term-split-fixture-2"),
        Some("E:\\projects\\app")
    );
    assert_eq!(
        state.effective_cwd("term-split-fixture-2").as_deref(),
        Some("E:\\projects\\app")
    );
}

#[test]
fn r4b_terminal_snapshot_metadata_seeds_runtime_state() {
    let mut state = online_split_state();
    let snapshot = TerminalSnapshot {
        session_id: "term-split-fixture-2".into(),
        revision: 3,
        running: true,
        cols: 48,
        rows: 32,
        title: "deploy".into(),
        cwd: "/d/deploy".into(),
        event_seq: 11,
        ..Default::default()
    };
    update(&mut state, Action::TerminalSnapshotLoaded(snapshot));
    let runtime = &state.terminal_runtime;
    assert_eq!(runtime.title("term-split-fixture-2"), Some("deploy"));
    assert_eq!(
        runtime.effective_cwd("term-split-fixture-2"),
        Some("D:\\deploy")
    );
    assert_eq!(runtime.last_event_seq("term-split-fixture-2"), 11);
}

#[test]
fn r4b_terminal_transport_failures_map_to_session_scoped_actions_and_clear_on_success() {
    let key = TerminalKeyRequest {
        session_id: "s1".into(),
        key: "a".into(),
        ..Default::default()
    };
    let failed = crate::transport::perform(None, &Effect::TerminalKey(key));
    assert!(matches!(
        failed.as_slice(),
        [Action::TerminalKeyFailed { session_id, message }]
            if session_id == "s1" && message.contains("server is not configured")
    ));

    let paste = TerminalPasteRequest {
        session_id: "s1".into(),
        text: "hi".into(),
        bracketed: None,
    };
    let failed = crate::transport::perform(None, &Effect::TerminalPaste(paste));
    assert!(matches!(
        failed.as_slice(),
        [Action::TerminalPasteFailed { session_id, .. }] if session_id == "s1"
    ));

    let mouse = TerminalMouseRequest {
        session_id: "s1".into(),
        action: TerminalMouseAction::Release,
        button: Some(TerminalMouseButton::Left),
        ..Default::default()
    };
    let failed = crate::transport::perform(None, &Effect::TerminalMouse(mouse));
    assert!(matches!(
        failed.as_slice(),
        [Action::TerminalMouseFailed { session_id, .. }] if session_id == "s1"
    ));

    let failed = crate::transport::perform(
        None,
        &Effect::TerminalEvents {
            session_id: "s1".into(),
            since: Some(3),
        },
    );
    assert!(matches!(
        failed.as_slice(),
        [Action::TerminalEventsFailed { session_id, .. }] if session_id == "s1"
    ));

    let mut state = online_split_state();
    for action in failed {
        update(&mut state, action);
    }
    assert_eq!(
        state.terminal_runtime.last_error("s1"),
        Some("server is not configured")
    );
    update(
        &mut state,
        Action::TerminalEventsFailed {
            session_id: "s1".into(),
            message: "boom".into(),
        },
    );
    assert_eq!(state.terminal_runtime.last_error("s1"), Some("boom"));
    update(
        &mut state,
        Action::TerminalKeySent {
            session_id: "s1".into(),
            ok: true,
        },
    );
    assert_eq!(state.terminal_runtime.last_error("s1"), None);
}
