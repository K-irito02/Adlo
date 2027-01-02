use super::*;

#[test]
fn named_key_codes_map_to_windows_virtual_keys() {
    assert_eq!(named_key_code("Enter"), 13);
    assert_eq!(named_key_code("backspace"), 8);
    assert_eq!(named_key_code("ArrowLeft"), 37);
    assert_eq!(named_key_code("Space"), 32);
    assert_eq!(named_key_code("unknown"), 0);
    assert_eq!(key_event_fields(Some("a"), None), (0, b'a' as u16));
    assert_eq!(key_event_fields(None, Some("Space")), (32, b' ' as u16));
    assert_eq!(key_event_fields(None, Some("Enter")), (13, 0));
    assert!(closed_matches_generation(Some(&2), 2));
    assert!(!closed_matches_generation(Some(&3), 2));
    assert!(!closed_matches_generation(None, 2));
    let (down, char_event) = key_events(true, Some("a"), None, 0);
    let char_event = char_event.expect("text key must emit char event");
    assert_eq!(
        char_event.type_,
        sys::cef_key_event_type_t::KEYEVENT_CHAR.into()
    );
    assert_eq!(char_event.character, b'a' as u16);
    assert_eq!(char_event.unmodified_character, b'a' as u16);
    assert_eq!(down.character, b'a' as u16);
    let (up, no_char) = key_events(false, Some("a"), None, 0);
    assert!(no_char.is_none());
    assert_eq!(up.character, b'a' as u16);

    let mut tabs = CefTabManager::new();
    let mut generations = HashMap::new();
    tabs.set_viewport(1, 800.0, 600.0, 1.0);
    generations.insert(1, 9);
    prepare_open_tab_meta(&mut tabs, &mut generations, 1, 1024.0, 768.0, 1.5);
    assert_eq!(tabs.viewport_bounds(1), Some((1024, 768, 1.5)));
    assert_eq!(tabs.close_tab_calls(), 1);
    assert!(!generations.contains_key(&1));
    let sequence = key_sequence(true, Some("a"), None, 0);
    assert_eq!(sequence.len(), 2);
    assert_eq!(
        sequence[0].type_,
        sys::cef_key_event_type_t::KEYEVENT_RAWKEYDOWN.into()
    );
    assert_eq!(
        sequence[1].type_,
        sys::cef_key_event_type_t::KEYEVENT_CHAR.into()
    );
    let up_sequence = key_sequence(false, Some("a"), None, 0);
    assert_eq!(up_sequence.len(), 1);
    assert_eq!(
        up_sequence[0].type_,
        sys::cef_key_event_type_t::KEYEVENT_KEYUP.into()
    );

    let mut session = CefSession::new();
    let info = EngineInfo {
        chromium_major: 158,
        pid: 1,
    };
    let _ = session
            .state
            .handle_line(
                r#"{"type":"open_tab","tab_id":1,"url":"https://a.test/","width_pt":800,"height_pt":600,"scale":1.0,"focused":true}"#,
                info,
            )
            .unwrap();
    session.tab_generations.insert(1, 2);
    assert!(session.apply_closed_event(1, 1).is_empty());
    assert!(session.state.tabs.contains_key(&1));
    let _ = session.pump_tx.send(Event::Address {
        tab_id: 1,
        generation: 1,
        url: "https://old.test/".into(),
    });
    assert!(session.poll_events().is_empty());
    let _ = session.pump_tx.send(Event::Address {
        tab_id: 1,
        generation: 2,
        url: "https://new.test/".into(),
    });
    assert!(!session.poll_events().is_empty());
    let closed = session.apply_closed_event(1, 2);
    assert!(!closed.is_empty());
    assert!(!session.state.tabs.contains_key(&1));

    let mut meta = CefSession::new();
    meta.tab_generations.insert(1, 4);
    let _ = meta.handle_line(
            r#"{"type":"open_tab","tab_id":1,"url":"https://b.test/","width_pt":1024,"height_pt":768,"scale":1.5,"focused":true}"#,
            info,
        );
    assert_eq!(meta.tabs.viewport_bounds(1), Some((1024, 768, 1.5)));
    assert_eq!(meta.tabs.close_tab_calls(), 1);
    assert!(!meta.tab_generations.contains_key(&1));
}

#[test]
fn poll_events_drops_stale_generation_for_non_address_events() {
    use crate::wire::DownloadState;

    let mut session = CefSession::new();
    let info = EngineInfo {
        chromium_major: 158,
        pid: 1,
    };
    let _ = session
            .state
            .handle_line(
                r#"{"type":"open_tab","tab_id":1,"url":"https://a.test/","width_pt":800,"height_pt":600,"scale":1.0,"focused":true}"#,
                info,
            )
            .unwrap();
    session.tab_generations.insert(1, 7);

    let stale_download = DownloadFile {
        id: "file_1".into(),
        name: "stale.bin".into(),
        mime: "application/octet-stream".into(),
        bytes: 1,
        state: DownloadState::Completed,
        path: "/tmp/stale.bin".into(),
        error: None,
        source_url: None,
    };
    for event in [
        Event::Loading {
            tab_id: 1,
            generation: 6,
            is_loading: 1,
        },
        Event::Title {
            tab_id: 1,
            generation: 6,
            title: "stale".into(),
        },
        Event::Frame {
            tab_id: 1,
            generation: 6,
            width: 1,
            height: 1,
            pixels: Arc::new(vec![0; 4]),
        },
        Event::Download {
            tab_id: 1,
            generation: 6,
            file: stale_download,
        },
        Event::CdpResult {
            tab_id: 1,
            generation: 6,
            request_id: 1,
            ok: true,
            result: serde_json::json!({}),
        },
        Event::CdpNotification {
            tab_id: 1,
            generation: 6,
            method: "Page.loadEventFired".into(),
            params: serde_json::json!({}),
        },
        Event::FaviconUrls {
            tab_id: 1,
            generation: 6,
            urls: vec!["https://a.test/favicon.ico".into()],
        },
    ] {
        session.pump_tx.send(event).unwrap();
    }
    assert!(session.poll_events().is_empty());
    let tab = session.state.tabs.get(&1).expect("tab should remain");
    assert_eq!(tab.title, "", "stale Title must not update tab state");
    assert!(!tab.loading, "stale Loading must not update tab state");

    session
        .pump_tx
        .send(Event::Title {
            tab_id: 1,
            generation: 7,
            title: "fresh".into(),
        })
        .unwrap();
    assert!(!session.poll_events().is_empty());
    assert_eq!(
        session.state.tabs.get(&1).expect("tab should remain").title,
        "fresh"
    );
}

#[test]
fn cef_api_hash_and_args_are_available() {
    assert_ne!(api_hash(), 0);
    assert!(args_constructible());
}
