use super::*;
use adlo_protocol::TerminalFocusRequest;

#[test]
fn screen_handles_cursor_erase_scroll_and_utf8() {
    let mut screen = TerminalScreen::new(3, 20);
    screen.feed_str("hello");
    assert_eq!(screen.lines()[0], "hello");
    screen.feed_str("\rworld");
    assert_eq!(screen.lines()[0], "world");
    screen.feed_str("\x1b[2;3H!\x1b[K");
    assert_eq!(screen.lines()[1], "  !");
    screen.feed_str("\r\n\r\n\r\nline4");
    assert_eq!(screen.lines()[2], "line4");
    screen.resize(2, 10);
    assert_eq!(screen.lines().len(), 2);
}

#[test]
fn scrollback_keeps_scrolled_rows_oldest_first_and_bounds_history() {
    let mut screen = TerminalScreen::new(2, 10);
    screen.feed_str("one\r\ntwo\r\nthree");
    assert_eq!(screen.lines(), vec!["two", "three"]);
    assert_eq!(screen.scrollback(), vec!["one"]);

    // Clearing the visible screen keeps history, as does a resize.
    screen.feed_str("\x1b[2J");
    assert_eq!(screen.scrollback(), vec!["one"]);
    screen.resize(4, 20);
    assert_eq!(screen.scrollback(), vec!["one"]);

    let mut bounded = TerminalScreen::new(2, 10);
    let mut input = String::new();
    for index in 0..(SCROLLBACK_LINES + 5) {
        input.push_str(&format!("L{index}\r\n"));
    }
    bounded.feed_str(&input);
    let history = bounded.scrollback();
    assert_eq!(history.len(), SCROLLBACK_LINES);
    let first: u32 = history[0][1..].parse().unwrap();
    let last: u32 = history[SCROLLBACK_LINES - 1][1..].parse().unwrap();
    assert_eq!(last - first + 1, SCROLLBACK_LINES as u32);
}

#[test]
fn screen_records_sgr_colors_attributes_reset_and_styled_scrollback() {
    let mut screen = TerminalScreen::new(2, 16);
    screen.feed_str("\x1b[1;2;3;4;31;44mhi\x1b[0m there");
    let lines = screen.styled_lines();
    assert_eq!(lines[0].runs.len(), 1);
    let run = &lines[0].runs[0];
    assert_eq!((run.start, run.length), (0, 2));
    assert_eq!(run.foreground, Some(TerminalColor::Indexed { index: 1 }));
    assert_eq!(run.background, Some(TerminalColor::Indexed { index: 4 }));
    assert!(run.bold && run.dim && run.italic && run.underline);
    assert!(!run.inverse);

    screen.feed_str("\r\n\x1b[38;2;1;2;3;48;5;196;7mX\x1b[27mY");
    let lines = screen.styled_lines();
    let inverse = &lines[1].runs[0];
    assert_eq!(
        inverse.foreground,
        Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 })
    );
    assert_eq!(
        inverse.background,
        Some(TerminalColor::Indexed { index: 196 })
    );
    assert!(inverse.inverse);
    let plain = &lines[1].runs[1];
    assert_eq!((plain.start, plain.length), (1, 1));
    assert!(!plain.inverse);
    assert_eq!(
        plain.foreground,
        Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 })
    );
    assert_eq!(
        plain.background,
        Some(TerminalColor::Indexed { index: 196 })
    );

    screen.feed_str("\r\nscroll");
    assert_eq!(screen.scrollback(), vec!["hi there"]);
    let scrolled = screen.styled_scrollback();
    assert_eq!(
        scrolled[0].runs[0].foreground,
        Some(TerminalColor::Indexed { index: 1 })
    );
    assert_eq!(scrolled[0].runs[0].length, 2);
}

#[test]
fn screen_resets_sgr_with_empty_and_bright_color_codes() {
    let mut screen = TerminalScreen::new(1, 8);
    screen.feed_str("\x1b[91;102mR\x1b[;39;49mN");
    let runs = &screen.styled_lines()[0].runs;
    assert_eq!(runs.len(), 1);
    assert_eq!(
        runs[0].foreground,
        Some(TerminalColor::Indexed { index: 9 })
    );
    assert_eq!(
        runs[0].background,
        Some(TerminalColor::Indexed { index: 10 })
    );
    assert_eq!((runs[0].start, runs[0].length), (0, 1));
}

#[test]
fn shared_feed_drains_query_replies_for_pty_writeback() {
    let mut shared = TerminalShared {
        screen: TerminalScreen::new(4, 20),
        running: true,
        exit_code: None,
        revision: 0,
        pending_utf8: Vec::new(),
    };
    let replies = shared.feed_and_take_replies(b"\x1b[c\x1b]11;?\x1b\\");
    assert_eq!(
        replies,
        b"\x1b[?1;2c\x1b]11;rgb:0c0c/0c0c/0c0c\x1b\\".to_vec()
    );
    assert_eq!(shared.revision, 1);
    assert!(shared.feed_and_take_replies(b"ok").is_empty());
    assert_eq!(shared.revision, 2);
}

#[test]
fn parser_suppresses_dcs_apc_sos_pm_until_st_and_never_leaks_payloads() {
    let mut screen = TerminalScreen::new(3, 30);
    screen.feed_str(
        "A\x1bP+q544e\x1b\\B\x1b_Ga=T,f=100;AAAA\x1b\\C\x1b^private\x1b\\D\x1bXsos\x1b\\E",
    );
    assert_eq!(screen.lines()[0], "ABCDE");

    // Control sequences embedded in a DCS/APC payload must not execute or
    // leak; both 7-bit ST (ESC \\) and 8-bit ST (U+009C) terminate.
    screen.feed_str("\r\n\x1bP\x1b[31mLEAK\x1b\\X\x1b_ignored\u{009c}Y\x1bPz\u{009c}Z");
    assert_eq!(screen.lines()[1], "XYZ");
    assert!(screen.styled_lines()[1].runs.is_empty());

    // A normal OSC title after the ignored strings still parses.
    screen.feed_str("\x1b]2;after\x1b\\");
    assert_eq!(screen.title(), "after");
    assert!(screen.take_replies().is_empty());
}

#[test]
fn parses_terminal_modes_origin_autowrap_insert_and_reset() {
    let mut screen = TerminalScreen::new(4, 10);
    screen.feed_str(
        "\x1b[?1h\x1b[?4h\x1b[?6h\x1b[?7l\x1b[?2004h\x1b[?1004h\x1b[?1002h\x1b[?1015h\x1b[?2026h\x1b[?9001h",
    );
    let modes = screen.input_modes();
    assert!(modes.application_cursor);
    assert!(modes.insert);
    assert!(modes.origin);
    assert!(!modes.auto_wrap);
    assert!(modes.bracketed_paste);
    assert!(modes.focus_reporting);
    assert_eq!(modes.mouse_tracking, MouseTrackingMode::Button);
    assert_eq!(modes.mouse_encoding, MouseEncoding::Urxvt);
    assert!(modes.synchronized_output);
    assert!(modes.win32_input);
    assert!(modes.mouse_tracking_enabled());

    screen.feed_str("\x1b[?1002l\x1b[?1015l");
    let modes = screen.input_modes();
    assert_eq!(modes.mouse_tracking, MouseTrackingMode::None);
    assert_eq!(modes.mouse_encoding, MouseEncoding::Default);
    assert!(!modes.mouse_tracking_enabled());

    // Origin mode confines CUP and cursor movement to the scroll region.
    let mut origin = TerminalScreen::new(4, 10);
    origin.feed_str("\x1b[2;3r\x1b[?6h");
    assert_eq!(origin.cursor(), (1, 0));
    origin.feed_str("\x1b[1;1H");
    assert_eq!(origin.cursor(), (1, 0));
    origin.feed_str("\x1b[9;1H");
    assert_eq!(origin.cursor(), (2, 0));
    origin.feed_str("\x1b[?6l");
    assert_eq!(origin.cursor(), (0, 0));

    // DECAWM off overwrites the right margin instead of wrapping.
    let mut nowrap = TerminalScreen::new(2, 4);
    nowrap.feed_str("\x1b[?7lABCDE");
    assert_eq!(nowrap.lines()[0], "ABCE");
    assert_eq!(nowrap.cursor(), (0, 3));

    // IRM shifts existing cells to the right.
    let mut insert = TerminalScreen::new(1, 8);
    insert.feed_str("abc\x1b[?4h\x1b[1;1HZ");
    assert_eq!(insert.lines()[0], "Zabc");
    insert.feed_str("Q");
    assert_eq!(insert.lines()[0], "ZQabc");
    insert.feed_str("\x1b[?4l\x1b[1;1H!");
    assert_eq!(insert.lines()[0], "!Qabc");

    // RIS resets input modes.
    screen.feed_str("\x1bc");
    let modes = screen.input_modes();
    assert!(!modes.bracketed_paste);
    assert!(modes.auto_wrap);
    assert_eq!(modes.mouse_tracking, MouseTrackingMode::None);
}

#[test]
fn replies_to_device_attributes_status_reports_and_color_queries() {
    let mut screen = TerminalScreen::new(4, 20);
    screen.feed_str("\x1b[c");
    assert_eq!(screen.take_replies(), b"\x1b[?1;2c".to_vec());
    assert!(screen.take_replies().is_empty());

    screen.feed_str("\x1b[>c");
    assert_eq!(screen.take_replies(), b"\x1b[>0;10;1c".to_vec());

    screen.feed_str("ab\x1b[5n\x1b[6n\x1b[?6n");
    assert_eq!(
        screen.take_replies(),
        b"\x1b[0n\x1b[1;3R\x1b[?1;3R".to_vec()
    );

    screen.feed_str("\x1b[?2004h\x1b[?2004$p\x1b[?99$p\x1b[4h\x1b[4$p");
    assert_eq!(
        screen.take_replies(),
        b"\x1b[?2004;1$y\x1b[?99;0$y\x1b[4;1$y".to_vec()
    );
    screen.feed_str("\x1b[?2004l\x1b[?2004$p");
    assert_eq!(screen.take_replies(), b"\x1b[?2004;2$y".to_vec());

    screen.feed_str("\x1b]11;?\x1b\\");
    assert_eq!(
        screen.take_replies(),
        b"\x1b]11;rgb:0c0c/0c0c/0c0c\x1b\\".to_vec()
    );
    screen.feed_str("\x1b]11;#112233\x1b\\\x1b]11;?\x1b\\");
    assert_eq!(
        screen.take_replies(),
        b"\x1b]11;rgb:1111/2222/3333\x1b\\".to_vec()
    );
    screen.feed_str("\x1b]4;1;?\x1b\\\x1b]4;2;#abcdef\x1b\\\x1b]4;2;?\x1b\\");
    assert_eq!(
        screen.take_replies(),
        b"\x1b]4;1;rgb:cdcd/0000/0000\x1b\\\x1b]4;2;rgb:abab/cdcd/efef\x1b\\".to_vec()
    );

    screen.feed_str("\x1b[?u\x1b[>5u\x1b[?u");
    assert_eq!(screen.take_replies(), b"\x1b[?0u\x1b[?5u".to_vec());
}

#[test]
fn parses_osc_metadata_events_hyperlinks_colors_and_clipboard() {
    let mut screen = TerminalScreen::new(3, 40);
    screen.feed_str("\x1b]2;Title\x1b\\");
    screen.feed_str("\x1b]0;Title2\x07");
    screen.feed_str("\x1b]7;file://host/home/a%20b\x1b\\");
    screen.feed_str("\x1b]9;9;C:\\work\x07");
    screen.feed_str("\x07");
    screen.feed_str("\x1b]8;id=abc;https://example.com\x1b\\link\x1b]8;;\x1b\\tail");
    screen.feed_str("\x1b]22;pointer\x1b\\");
    screen.feed_str("\x1b]4;1;#010203\x1b\\");
    screen.feed_str("\x1b]10;#111213\x1b\\");
    screen.feed_str("\x1b]11;rgb:2020/3030/4040\x1b\\");
    screen.feed_str("\x1b]52;c;aGVsbG8=\x1b\\");

    assert_eq!(screen.title(), "Title2");
    assert_eq!(screen.cwd(), "C:\\work");
    assert_eq!(screen.mouse_shape(), Some("pointer"));
    assert_eq!(screen.lines()[0], "linktail");

    let links = screen.hyperlinks();
    assert_eq!(links[0].runs.len(), 1);
    assert_eq!((links[0].runs[0].start, links[0].runs[0].length), (0, 4));
    assert_eq!(links[0].runs[0].uri, "https://example.com");
    assert_eq!(links[0].runs[0].id.as_deref(), Some("abc"));

    assert_eq!(
        screen.palette().get(&1),
        Some(&TerminalColor::Rgb { r: 1, g: 2, b: 3 })
    );
    assert_eq!(
        screen.foreground_color(),
        Some(TerminalColor::Rgb {
            r: 0x11,
            g: 0x12,
            b: 0x13
        })
    );
    assert_eq!(
        screen.background_color(),
        Some(TerminalColor::Rgb {
            r: 0x20,
            g: 0x30,
            b: 0x40
        })
    );

    let events = screen.events_since(Some(0));
    let kinds: Vec<&str> = events
        .events
        .iter()
        .map(|record| match &record.event {
            TerminalEvent::Bell => "bell",
            TerminalEvent::Title { .. } => "title",
            TerminalEvent::Cwd { .. } => "cwd",
            TerminalEvent::Clipboard { .. } => "clipboard",
        })
        .collect();
    assert_eq!(
        kinds,
        vec!["title", "title", "cwd", "cwd", "bell", "clipboard"]
    );
    assert_eq!(events.next_seq, 6);
    assert_eq!(screen.event_seq(), 6);
    let last = events.events.last().unwrap();
    assert_eq!(
        last.event,
        TerminalEvent::Clipboard {
            selection: "c".into(),
            text: "aGVsbG8=".into()
        }
    );

    let later = screen.events_since(Some(4));
    assert_eq!(later.events.len(), 2);
    assert_eq!((later.events[0].seq, later.events[1].seq), (5, 6));
    assert_eq!(later.next_seq, 6);
    assert_eq!(later.dropped, 0);
    assert!(screen.take_replies().is_empty());
}

#[test]
fn available_shell_profiles_are_supported_and_unique() {
    let profiles = available_shell_profiles();
    let mut seen = std::collections::BTreeSet::new();
    for profile in &profiles {
        assert!(seen.insert(profile.clone()), "duplicate profile: {profile}");
        assert!(
            ["powershell", "pwsh", "cmd", "bash", "sh"].contains(&profile.as_str())
                || profile.starts_with("wsl:"),
            "unsupported profile advertised: {profile}"
        );
        assert!(
            shell_spec(Some(profile)).is_ok(),
            "advertised profile cannot be launched: {profile}"
        );
    }
}

#[test]
fn wsl_profiles_preserve_distro_case_and_reject_empty_names() {
    assert!(shell_spec(Some("wsl:")).is_err());
    assert!(shell_spec(Some("wsl:   ")).is_err());
    #[cfg(windows)]
    {
        let (program, args, id) = shell_spec(Some("wsl:Ubuntu-26.04")).unwrap();
        assert_eq!(program, "wsl.exe");
        assert_eq!(args, vec!["--distribution", "Ubuntu-26.04"]);
        assert_eq!(id, "wsl:Ubuntu-26.04");
    }
    #[cfg(not(windows))]
    assert!(shell_spec(Some("wsl:Ubuntu-26.04")).is_err());
}

#[test]
fn screen_handles_alternate_screen_scroll_regions_cursor_and_common_sequences() {
    let mut screen = TerminalScreen::new(4, 8);
    screen.feed_str("L0\r\nL1\r\nL2\r\nL3");
    assert_eq!(screen.lines()[..4], ["L0", "L1", "L2", "L3"]);

    // Scroll region 2..3 only moves rows inside the region.
    screen.feed_str("\x1b[2;3r\x1b[2;1H\x1b[S");
    assert_eq!(screen.lines()[..4], ["L0", "L2", "", "L3"]);
    screen.feed_str("\x1b[T");
    assert_eq!(screen.lines()[..4], ["L0", "", "L2", "L3"]);
    screen.feed_str("\x1b[r");

    // Cursor visibility, DECSCUSR shapes, save/restore and repeat.
    let (_, _, visible, style, blinking) = screen.cursor_state();
    assert!(visible);
    assert_eq!(style, TerminalCursorStyle::Block);
    assert!(blinking);
    screen.feed_str("\x1b[?25l");
    assert!(!screen.cursor_state().2);
    screen.feed_str("\x1b[?25h\x1b[4 q");
    assert_eq!(screen.cursor_state().3, TerminalCursorStyle::Underline);
    assert!(!screen.cursor_state().4);
    screen.feed_str("\x1b[5 q");
    assert_eq!(screen.cursor_state().3, TerminalCursorStyle::Bar);
    assert!(screen.cursor_state().4);
    screen.feed_str("\x1b[2 q");
    assert_eq!(screen.cursor_state().3, TerminalCursorStyle::Block);
    assert!(!screen.cursor_state().4);
    screen.feed_str("\x1b[1;3H\x1b7\x1b[4;1H\x1b8x\x1b[3b");
    assert_eq!(screen.lines()[0], "L0xxxx");
    assert_eq!(screen.cursor(), (0, 6));

    // Alternate screen preserves the primary grid and history.
    let mut alt = TerminalScreen::new(3, 8);
    alt.feed_str("MAIN\r\nLINE2");
    let primary_cursor = alt.cursor();
    alt.feed_str("\x1b[?1049h");
    assert_eq!(alt.lines(), ["", "", ""]);
    alt.feed_str("ALT");
    assert_eq!(alt.lines()[0], "ALT");
    assert!(alt.scrollback().is_empty());
    for _ in 0..6 {
        alt.feed_str("\r\n");
    }
    assert!(
        alt.scrollback().is_empty(),
        "alternate screen must not pollute primary scrollback"
    );
    alt.feed_str("\x1b[?1049l");
    assert_eq!(alt.lines()[0], "MAIN");
    assert_eq!(alt.lines()[1], "LINE2");
    assert_eq!(alt.cursor(), primary_cursor);

    // Reverse index at the top scrolls down inside the region.
    let mut rev = TerminalScreen::new(3, 8);
    rev.feed_str("A\r\nB\r\nC");
    rev.feed_str("\x1b[1;1H\x1bM");
    assert_eq!(rev.lines(), ["", "A", "B"]);
}

#[tokio::test]
async fn real_pty_echoes_input_and_kill_terminates() {
    let mut manager = TerminalManager::new();
    let shell = if cfg!(windows) { "cmd" } else { "sh" };
    let info = manager
        .create(&TerminalCreateRequest {
            shell: Some(shell.into()),
            cwd: None,
            cols: Some(80),
            rows: Some(24),
        })
        .await
        .unwrap();
    assert!(info.running);
    manager
        .input(&info.session_id, "echo adlo-pty-ok\r\n")
        .unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
    let mut found = false;
    loop {
        let snapshot = manager.snapshot(&info.session_id).unwrap();
        if snapshot
            .lines
            .iter()
            .any(|line| line.contains("adlo-pty-ok"))
        {
            found = true;
            break;
        }
        if tokio::time::Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    assert!(
        found,
        "real PTY output was not observed: {:?}",
        manager.snapshot(&info.session_id).unwrap().lines
    );
    assert!(manager.resize(&info.session_id, 100, 30).unwrap());
    assert!(manager.kill(&info.session_id).unwrap());
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        if !manager.snapshot(&info.session_id).unwrap().running {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "kill did not terminate session"
        );
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    assert_eq!(manager.list().len(), 1);
}
#[tokio::test]
async fn focus_request_only_writes_escape_sequences_when_mode_1004_enabled() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let shared = Arc::new(Mutex::new(TerminalShared {
        screen: TerminalScreen::new(2, 10),
        running: true,
        exit_code: None,
        revision: 1,
        pending_utf8: Vec::new(),
    }));
    let mut manager = TerminalManager::new();
    manager.sessions.insert(
        "s1".into(),
        TerminalSession {
            info: TerminalSessionInfo {
                session_id: "s1".into(),
                shell: "sh".into(),
                cwd: ".".into(),
                cols: 10,
                rows: 2,
                running: true,
                exit_code: None,
            },
            shared: shared.clone(),
            commands: tx,
        },
    );
    let focus = |focused| TerminalFocusRequest {
        session_id: "s1".into(),
        focused,
    };
    assert!(manager.focus(&focus(true)).unwrap());
    assert!(rx.try_recv().is_err());
    shared.lock().unwrap().screen.feed_str("\x1b[?1004h");
    assert!(manager.focus(&focus(true)).unwrap());
    match rx.try_recv() {
        Ok(SessionCommand::Input(bytes)) => assert_eq!(bytes, b"\x1b[I".to_vec()),
        _ => panic!("expected focus-in bytes"),
    }
    assert!(manager.focus(&focus(false)).unwrap());
    match rx.try_recv() {
        Ok(SessionCommand::Input(bytes)) => assert_eq!(bytes, b"\x1b[O".to_vec()),
        _ => panic!("expected focus-out bytes"),
    }
    let missing = TerminalFocusRequest {
        session_id: "missing".into(),
        focused: true,
    };
    assert!(
        manager
            .focus(&missing)
            .unwrap_err()
            .starts_with("not found:")
    );
}

#[test]
fn screen_parses_extended_sgr_attributes_colon_subparams_and_underline_colors() {
    let mut screen = TerminalScreen::new(3, 24);
    screen.feed_str("\x1b[1;2;3;4:3;5;8;9;31;44;58:2::1:2:3mX");
    let styled = screen.styled_lines();
    let run = &styled[0].runs[0];
    assert_eq!((run.start, run.length), (0, 1));
    assert!(run.bold && run.dim && run.faint && run.italic);
    assert!(run.underline && run.blink && run.invisible && run.strikethrough);
    assert!(!run.overline);
    assert_eq!(run.underline_style, TerminalUnderlineStyle::Curly);
    assert_eq!(
        run.underline_color,
        Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 })
    );
    assert_eq!(run.foreground, Some(TerminalColor::Indexed { index: 1 }));
    assert_eq!(run.background, Some(TerminalColor::Indexed { index: 4 }));

    screen.feed_str("\x1b[4:0;25;28;29;55;59mY");
    let styled = screen.styled_lines();
    let run = &styled[0].runs[1];
    assert_eq!((run.start, run.length), (1, 1));
    assert!(!run.underline && run.underline_style == TerminalUnderlineStyle::None);
    assert!(!run.blink && !run.invisible && !run.strikethrough && !run.overline);
    assert_eq!(run.underline_color, None);
    screen.feed_str("\x1b[58;2;9;8;7;4;21mZ");
    let styled = screen.styled_lines();
    let run = &styled[0].runs[2];
    assert_eq!(
        run.underline_color,
        Some(TerminalColor::Rgb { r: 9, g: 8, b: 7 })
    );
    assert!(run.underline);
    assert_eq!(run.underline_style, TerminalUnderlineStyle::Double);

    for (seq, expected) in [
        ("4:1", TerminalUnderlineStyle::Single),
        ("4:2", TerminalUnderlineStyle::Double),
        ("4:3", TerminalUnderlineStyle::Curly),
        ("4:4", TerminalUnderlineStyle::Dotted),
        ("4:5", TerminalUnderlineStyle::Dashed),
        ("4:0", TerminalUnderlineStyle::None),
    ] {
        let mut style = TerminalScreen::new(1, 4);
        style.feed_str(&format!("\x1b[{seq}mU"));
        let styled = style.styled_lines();
        if expected == TerminalUnderlineStyle::None {
            assert!(styled[0].runs.is_empty(), "SGR {seq} returns to default");
        } else {
            let run = &styled[0].runs[0];
            assert_eq!(run.underline_style, expected, "SGR {seq}");
            assert_eq!(run.underline, expected != TerminalUnderlineStyle::None);
        }
    }

    let mut colors = TerminalScreen::new(1, 8);
    colors.feed_str("\x1b[38:2::255:0:16;48:5:200mC");
    let run = &colors.styled_lines()[0].runs[0];
    assert_eq!(
        run.foreground,
        Some(TerminalColor::Rgb {
            r: 255,
            g: 0,
            b: 16
        })
    );
    assert_eq!(run.background, Some(TerminalColor::Indexed { index: 200 }));
    colors.feed_str("\x1b[58:5:196mD");
    let styled = colors.styled_lines();
    assert_eq!(
        styled[0].runs[1].underline_color,
        Some(TerminalColor::Indexed { index: 196 })
    );
}

#[test]
fn styled_rows_preserve_trailing_background_blanks_and_width() {
    let mut screen = TerminalScreen::new(2, 8);
    screen.feed_str("\x1b[44mhi   \x1b[0m\r\nnext\x1b[41m  \x1b[0m");
    let styled = screen.styled_lines();
    assert_eq!(screen.lines()[0], "hi");
    assert_eq!(styled[0].width, 8);
    assert_eq!(styled[0].runs.len(), 1);
    assert_eq!((styled[0].runs[0].start, styled[0].runs[0].length), (0, 5));
    assert_eq!(
        styled[0].runs[0].background,
        Some(TerminalColor::Indexed { index: 4 })
    );
    assert_eq!(screen.lines()[1], "next");
    assert_eq!(styled[1].width, 8);
    assert_eq!((styled[1].runs[0].start, styled[1].runs[0].length), (4, 2));
    assert_eq!(
        styled[1].runs[0].background,
        Some(TerminalColor::Indexed { index: 1 })
    );

    let mut scrolled = TerminalScreen::new(2, 5);
    scrolled.feed_str("\x1b[42mxy  \x1b[0m\r\n\r\nZ");
    assert_eq!(scrolled.scrollback(), vec!["xy"]);
    let styled = scrolled.styled_scrollback();
    assert_eq!(styled[0].width, 5);
    assert_eq!((styled[0].runs[0].start, styled[0].runs[0].length), (0, 4));
    assert_eq!(
        styled[0].runs[0].background,
        Some(TerminalColor::Indexed { index: 2 })
    );
}

#[test]
fn screen_tracks_wide_emoji_combining_cells_and_column_runs() {
    let mut screen = TerminalScreen::new(3, 10);
    screen.feed_str("A中B");
    assert_eq!(screen.lines()[0], "A中B");
    assert_eq!(screen.cursor(), (0, 4));
    screen.feed_str("\x1b[31mX\x1b[0m");
    assert_eq!(screen.lines()[0], "A中BX");
    let styled = screen.styled_lines();
    assert_eq!((styled[0].runs[0].start, styled[0].runs[0].length), (4, 1));
    assert_eq!(
        styled[0].runs[0].foreground,
        Some(TerminalColor::Indexed { index: 1 })
    );
    // The styled run uses grid columns (X at column 4) while the trimmed
    // row string keeps one UTF-8 char per grapheme (X at char index 3,
    // byte offset 5 after the 3-byte CJK scalar).
    let text = &screen.lines()[0];
    assert_eq!(text.chars().position(|ch| ch == 'X'), Some(3));
    assert_eq!(text.find('X'), Some(5));
    assert!(text.contains("中B"));

    screen.feed_str("\r\n");
    screen.feed_str("e\u{301}");
    assert_eq!(screen.lines()[1], "e\u{301}");
    assert_eq!(screen.cursor(), (1, 1));
    screen.feed_str("😀");
    assert_eq!(screen.cursor(), (1, 3));

    let mut wrap = TerminalScreen::new(2, 4);
    wrap.feed_str("abc中");
    assert_eq!(wrap.lines()[0], "abc");
    assert_eq!(wrap.lines()[1], "中");
    assert_eq!(wrap.cursor(), (1, 2));

    let mut erase = TerminalScreen::new(1, 6);
    erase.feed_str("A中B\x1b[1;2H\x1b[K");
    assert_eq!(erase.lines()[0], "A");

    let mut resize = TerminalScreen::new(2, 10);
    resize.feed_str("A中e\u{301}B");
    assert_eq!(resize.cursor(), (0, 5));
    resize.resize(2, 3);
    let joined = resize.lines().join("");
    assert_eq!(joined, "A中e\u{301}B");
    resize.resize(2, 10);
    assert_eq!(resize.lines().join(""), "A中e\u{301}B");
}

#[test]
fn resize_reflows_long_lines_and_keeps_history_without_dropping_columns() {
    let mut screen = TerminalScreen::new(4, 20);
    screen.feed_str("0123456789abcde");
    screen.resize(4, 10);
    let lines = screen.lines();
    assert_eq!(lines[0], "0123456789");
    assert_eq!(lines[1], "abcde");
    assert!(screen.scrollback().is_empty());
    screen.resize(4, 20);
    assert_eq!(screen.lines()[0], "0123456789abcde");
    assert!(screen.scrollback().is_empty());

    let mut history = TerminalScreen::new(3, 10);
    history.feed_str("old\r\n0123456789abcdefghij");
    assert_eq!(history.scrollback(), vec!["old"]);
    history.resize(3, 6);
    let combined = history
        .scrollback()
        .into_iter()
        .chain(history.lines())
        .collect::<String>();
    assert_eq!(combined, "old0123456789abcdefghij");
    assert_eq!(history.scrollback()[0], "old");
    assert!(history.scrollback().len() > 1);
    history.resize(4, 12);
    let combined = history
        .scrollback()
        .into_iter()
        .chain(history.lines())
        .collect::<String>();
    assert_eq!(combined, "old0123456789abcdefghij");
    assert_eq!(history.scrollback()[0], "old");
    assert_eq!(history.lines().len(), 4);
}

#[test]
fn parses_kitty_and_sixel_graphics_without_leaking_text() {
    let mut screen = TerminalScreen::new(4, 20);
    screen.feed_str("\x1b_Gf=100,a=T,i=7,s=1,v=1,c=2,r=1,x=3,y=4;QUJD\x1b\\");
    screen.feed_str("\x1bPq\"1;1;16;32#0~\x1b\\");
    screen.feed_str("\x1bP+q544e\x1b\\\x1b_ignored\x1b\\");
    assert_eq!(screen.lines()[0], "");
    let graphics = screen.graphics();
    assert_eq!(graphics.len(), 2);
    let kitty = &graphics[0];
    assert_eq!(kitty.placement.protocol, TerminalGraphicProtocol::Kitty);
    assert_eq!(kitty.placement.id, 7);
    assert_eq!(kitty.placement.cols, 2);
    assert_eq!(kitty.placement.rows, 1);
    assert_eq!((kitty.placement.x, kitty.placement.y), (3, 4));
    assert_eq!(kitty.placement.format, "png");
    assert_eq!(kitty.payload_base64, "QUJD");
    assert_eq!(kitty.byte_len, 3);
    let sixel = &graphics[1];
    assert_eq!(sixel.placement.protocol, TerminalGraphicProtocol::Sixel);
    assert_eq!(
        (sixel.placement.pixel_width, sixel.placement.pixel_height),
        (16, 32)
    );
    assert_eq!((sixel.placement.cols, sixel.placement.rows), (2, 2));
    assert_eq!(sixel.placement.format, "sixel");
    assert_eq!(
        sixel.payload_base64,
        base64_encode("\"1;1;16;32#0~".as_bytes())
    );
    assert_eq!(screen.graphic_placements().len(), 2);
    let response = screen.graphics_response();
    assert_eq!(response.graphics.len(), 2);
    assert!(response.next_seq > 0);

    let mut graphics = TerminalScreen::new(2, 10);
    graphics.feed_str("\x1b_Gf=100,a=t,i=9,m=1;QU\x1b\\");
    assert!(graphics.graphics().is_empty());
    graphics.feed_str("\x1b_Gm=0;JD\x1b\\");
    assert!(graphics.graphics().is_empty());
    graphics.feed_str("\x1b_Ga=p,i=9,p=3,c=5,r=1\x1b\\");
    let placed = graphics.graphics();
    assert_eq!(placed.len(), 1);
    assert_eq!(placed[0].placement.id, 9);
    assert_eq!(placed[0].placement.placement_id, 3);
    assert_eq!(placed[0].placement.cols, 5);
    assert_eq!(placed[0].payload_base64, "QUJD");
    graphics.feed_str("\x1b_Ga=p,i=9,p=4\x1b\\");
    assert_eq!(graphics.graphics().len(), 2);
    graphics.feed_str("\x1b_Ga=d,d=p,p=3\x1b\\");
    let remaining = graphics.graphics();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].placement.placement_id, 4);
    graphics.feed_str("\x1b_Ga=d,d=a\x1b\\");
    assert!(graphics.graphics().is_empty());
    assert_eq!(graphics.lines()[0], "");
}

#[test]
fn recorded_opencode_tui_stream_replays_text_borders_and_wide_cells() {
    let fixture = include_bytes!("../../tests/fixtures/opencode_tui_stream.bin");
    let text = std::str::from_utf8(fixture).expect("recorded stream is UTF-8");
    let mut screen = TerminalScreen::new(30, 100);
    screen.feed_str(text);
    assert!(
        screen.alternate_screen_active(),
        "1049 alternate screen stays active"
    );
    let joined = screen.lines().join("\n");
    assert!(joined.contains("OpenCode"), "rendered screen:\n{joined}");
    assert!(joined.contains("New session"), "rendered screen:\n{joined}");
    let lines = screen.lines();
    assert_eq!(lines.len(), 30);
    // Box-drawing / block glyphs must be single-width so rows never shift by a column.
    let box_lines = lines
        .iter()
        .filter(|line| {
            line.contains('\u{2500}') || line.contains('\u{2502}') || line.contains('\u{2588}')
        })
        .count();
    assert!(
        box_lines > 0,
        "TUI borders/blocks are rendered as text:\n{joined}"
    );
    for line in &lines {
        let width: usize = line
            .chars()
            .map(|ch| {
                if is_wide_char(ch) {
                    2
                } else if is_combining_char(ch) {
                    0
                } else {
                    1
                }
            })
            .sum();
        assert!(width <= 100, "row exceeds 100 columns ({width}): {line:?}");
    }
}
