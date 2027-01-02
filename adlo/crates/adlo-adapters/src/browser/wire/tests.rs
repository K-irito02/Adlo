use super::*;

#[test]
fn host_messages_are_newline_framed_snake_case_json() {
    let hello = hello_message(42);
    assert_eq!(hello["type"], "hello");
    assert_eq!(hello["pid"], 42);
    assert_eq!(hello["software_frames"], true);
    let line = encode_line(&hello).unwrap();
    assert!(line.ends_with('\n'));
    assert_eq!(line.matches('\n').count(), 1);

    let open = open_tab_message(3, "https://example.test", 800.0, 600.0, 1.5, true);
    assert_eq!(open["type"], "open_tab");
    assert_eq!(open["tab_id"], 3);
    assert_eq!(open["width_pt"], 800.0);
    assert_eq!(open["height_pt"], 600.0);
    assert_eq!(open["scale"], 1.5);
    assert_eq!(open["focused"], true);
    assert_eq!(open["url"], "https://example.test");

    assert_eq!(navigate_message(3, "https://a.test")["tab_id"], 3);
    assert_eq!(back_message(3)["type"], "back");
    assert_eq!(forward_message(3)["type"], "forward");
    assert_eq!(reload_message(3)["type"], "reload");
    assert_eq!(stop_message(3)["type"], "stop");
    let focus = focus_message(3, true);
    assert_eq!(focus["type"], "focus_tab");
    assert_eq!(focus["tab_id"], 3);
    assert_eq!(focus["focused"], true);
    assert_eq!(focus_message(3, false)["focused"], false);
    let move_msg = mouse_move_message(3, 12.5, 20.0, 5, false);
    assert_eq!(move_msg["type"], "mouse_move");
    assert_eq!(move_msg["tab_id"], 3);
    assert_eq!(move_msg["x"], 12.5);
    assert_eq!(move_msg["y"], 20.0);
    assert_eq!(move_msg["mods"], 5);
    assert_eq!(move_msg["leave"], false);
    let leave = mouse_move_message(3, 0.0, 0.0, 0, true);
    assert_eq!(leave["leave"], true);
    let button = mouse_button_message(3, 10.0, 11.0, "secondary", true, 2, 2);
    assert_eq!(button["type"], "mouse_button");
    assert_eq!(button["button"], "secondary");
    assert_eq!(button["up"], true);
    assert_eq!(button["clicks"], 2);
    assert_eq!(button["mods"], 2);
    let wheel = wheel_message(3, 5.0, 6.0, -4.0, 24.0, 1);
    assert_eq!(wheel["type"], "wheel");
    assert_eq!(wheel["dx"], -4.0);
    assert_eq!(wheel["dy"], 24.0);
    assert_eq!(wheel["mods"], 1);
    let key = key_message(3, true, Some("a"), None, 1);
    assert_eq!(key["type"], "key");
    assert_eq!(key["down"], true);
    assert_eq!(key["text"], "a");
    assert_eq!(key["named"], Value::Null);
    assert_eq!(key["mods"], 1);
    let ime = ime_message(3, None, Some("ni"));
    assert_eq!(ime["type"], "ime");
    assert_eq!(ime["commit"], Value::Null);
    assert_eq!(ime["preedit"], "ni");
    let paste = paste_text_message(5, "hello");
    assert_eq!(paste["type"], "paste_text");
    assert_eq!(paste["tab_id"], 5);
    assert_eq!(paste["text"], "hello");
    let copy = copy_selection_message(5, false);
    assert_eq!(copy["type"], "copy_selection");
    assert_eq!(copy["tab_id"], 5);
    assert_eq!(copy["cut"], false);
    assert_eq!(close_tab_message(3)["type"], "close_tab");
    for (message, kind) in [
        (pause_download_message("file_1"), "pause_download"),
        (resume_download_message("file_1"), "resume_download"),
        (cancel_download_message("file_1"), "cancel_download"),
    ] {
        assert_eq!(message["type"], kind);
        assert_eq!(message["file_id"], "file_1");
    }
    let resize = resize_message(3, 640.0, 480.0, 2.0);
    assert_eq!(resize["type"], "resize");
    assert_eq!(resize["width_pt"], 640.0);
    assert_eq!(resize["scale"], 2.0);
    assert_eq!(shutdown_message()["type"], "shutdown");
}

#[test]
fn base64_round_trips_and_rejects_invalid_input() {
    for bytes in [
        &b""[..],
        &b"f"[..],
        &b"fo"[..],
        &b"foo"[..],
        &b"hello"[..],
        &[0x10, 0x20, 0x30, 0xff][..],
    ] {
        let encoded = base64_encode(bytes);
        assert_eq!(base64_decode(&encoded).unwrap(), bytes);
    }
    assert_eq!(base64_encode(&[0x10, 0x20, 0x30, 0xff]), "ECAw/w==");
    assert!(base64_decode("!!").is_err());
    assert!(base64_decode("abc").is_err());
    assert!(base64_decode("Zg=a").is_err());
}

#[test]
fn cpu_frame_decodes_base64_bgra_to_rgba() {
    // BGRA [B=0x10, G=0x20, R=0x30, A=0xff] -> RGBA [0x30, 0x20, 0x10, 0xff].
    let rgba = decode_cpu_frame("ECAw/w==", 1, 1).unwrap();
    assert_eq!(rgba, vec![0x30, 0x20, 0x10, 0xff]);

    let bgra = [0x10, 0x20, 0x30, 0xff, 0x01, 0x02, 0x03, 0x04];
    let rgba = bgra_to_rgba(&bgra, 2, 1).unwrap();
    assert_eq!(rgba, vec![0x30, 0x20, 0x10, 0xff, 0x03, 0x02, 0x01, 0x04]);
    assert!(bgra_to_rgba(&bgra, 1, 1).is_err());
    assert!(bgra_to_rgba(&bgra, 0, 1).is_err());
}

#[test]
fn engine_messages_parse_ready_tab_and_error_shapes() {
    let ready = parse_engine_line(
        r#"{"type":"ready","chromium_major":158,"pid":9,"downloads":true,"software_frames":true}"#,
    )
    .unwrap();
    assert_eq!(
        ready,
        EngineInbound::Ready {
            chromium_major: 158,
            pid: 9,
            software_frames: true,
            downloads: true,
            extensions: false,
            non_cef: false,
        }
    );

    let non_cef = parse_engine_line(
            r#"{"type":"ready","chromium_major":158,"pid":9,"downloads":false,"software_frames":false,"extensions":false}"#,
        )
        .unwrap();
    assert!(matches!(
        non_cef,
        EngineInbound::Ready { non_cef: true, .. }
    ));

    let tab = parse_engine_line(
            r#"{"type":"tab_update","tab":{"tab_id":4,"url":"https://x.test","title":"X","loading":true,"can_go_back":true,"can_go_forward":false,"zoom":1.0,"cursor":"default"}}"#,
        )
        .unwrap();
    assert_eq!(
        tab,
        EngineInbound::TabUpdate {
            tab: EngineTab {
                tab_id: 4,
                url: "https://x.test".into(),
                title: "X".into(),
                loading: true,
                can_go_back: true,
                can_go_forward: false,
                favicon: None,
                favicon_urls: Vec::new(),
            }
        }
    );

    assert_eq!(
        parse_engine_line(r#"{"type":"tab_closed","tab_id":4}"#).unwrap(),
        EngineInbound::TabClosed { tab_id: 4 }
    );

    let frame = parse_engine_line(
            r#"{"type":"cpu_frame","tab_id":4,"frame_id":11,"width":1,"height":1,"bgra_b64":"ECAw/w=="}"#,
        )
        .unwrap();
    assert_eq!(
        frame,
        EngineInbound::CpuFrame {
            tab_id: 4,
            frame_id: 11,
            width: 1,
            height: 1,
            bgra: vec![0x10, 0x20, 0x30, 0xff],
        }
    );

    assert_eq!(
        parse_engine_line(r#"{"type":"error","message":"bad command"}"#).unwrap(),
        EngineInbound::Error {
            message: "bad command".into()
        }
    );
    assert_eq!(
        parse_engine_line(r#"{"type":"bookmarks_state","request_id":1}"#).unwrap(),
        EngineInbound::Other {
            kind: "bookmarks_state".into()
        }
    );

    let download = parse_engine_line(
            r#"{"type":"download","tab_id":4,"file":{"id":"file_1","name":"a.bin","mime":"application/octet-stream","bytes":12,"total_bytes":24,"state":"pending","path":"C:/dl/a.bin","source_url":"https://x.test/a.bin"}}"#,
        )
        .unwrap();
    assert_eq!(
        download,
        EngineInbound::Download {
            tab_id: 4,
            file: EngineDownloadFile {
                id: "file_1".into(),
                name: "a.bin".into(),
                mime: "application/octet-stream".into(),
                bytes: 12,
                total_bytes: Some(24),
                state: "pending".into(),
                path: "C:/dl/a.bin".into(),
                error: None,
                source_url: Some("https://x.test/a.bin".into()),
            }
        }
    );
    let copied = parse_engine_line(r#"{"type":"copied_text","tab_id":4,"text":"hello"}"#).unwrap();
    assert_eq!(
        copied,
        EngineInbound::CopiedText {
            tab_id: 4,
            text: "hello".into(),
        }
    );
    let failed = parse_engine_line(
            r#"{"type":"download","tab_id":4,"file":{"id":"file_1","name":"a.bin","mime":"","bytes":24,"state":"failed","path":"C:/dl/a.bin","error":"too_large"}}"#,
        )
        .unwrap();
    assert!(matches!(
        failed,
        EngineInbound::Download { file, .. }
            if file.state == "failed" && file.error.as_deref() == Some("too_large")
    ));
    assert!(parse_engine_line(r#"{"type":"download","tab_id":4}"#).is_err());
    assert!(parse_engine_line("not-json").is_err());
    assert!(parse_engine_line(r#"{"type":"cpu_frame"}"#).is_err());
}

#[test]
fn tab_update_parses_real_favicon_fields() {
    let parsed = parse_engine_line(
            r#"{"type":"tab_update","tab":{"tab_id":5,"url":"https://x.test","title":"X","loading":false,"can_go_back":false,"can_go_forward":false,"favicon":"data:image/png;base64,AAAA","favicon_urls":["https://x.test/icon.png","https://cdn.x.test/fav.ico"]}}"#,
        )
        .unwrap();
    let EngineInbound::TabUpdate { tab } = parsed else {
        panic!("expected tab update");
    };
    assert_eq!(tab.favicon.as_deref(), Some("data:image/png;base64,AAAA"));
    assert_eq!(
        tab.favicon_urls,
        vec![
            "https://x.test/icon.png".to_string(),
            "https://cdn.x.test/fav.ico".to_string()
        ]
    );
}
