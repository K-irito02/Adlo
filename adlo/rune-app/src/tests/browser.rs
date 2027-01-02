use super::support::*;
use crate::app::scenes;
use crate::app::state::{AppState, CenterTab, CenterTabKind, ToolId};
use crate::app::update::{Action, Effect, update};
use crate::features::browser::BrowserTestTrace;
use adlo_protocol::{
    BrowserClipboardAction, BrowserClipboardInput, BrowserFocusInput, BrowserFrameMeta,
    BrowserImeAction, BrowserImeInput, BrowserKeyAction, BrowserKeyInput, BrowserModifiers,
    BrowserPointerAction, BrowserPointerButton, BrowserPointerInput, BrowserState, BrowserTab,
    BrowserWheelInput, EventEnvelope,
};

fn tab_fixture(id: &str, url: &str, title: &str) -> BrowserTab {
    BrowserTab {
        id: id.into(),
        engine_id: Some(1),
        url: url.into(),
        title: title.into(),
        loading: false,
        can_go_back: false,
        can_go_forward: false,
        width_pt: 800.0,
        height_pt: 600.0,
        scale: 1.0,
        favicon: None,
    }
}

fn shell_state(base_url: Option<&str>) -> AppState {
    let mut state = AppState::new(base_url.map(str::to_string), None);
    scenes::scene_shell(&mut state);
    state
}

fn loaded_browser_state(tabs: Vec<BrowserTab>, active: Option<&str>) -> AppState {
    let mut state = shell_state(None);
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: true,
            engine_version: Some("Chromium 158".into()),
            error: None,
            tabs,
            active_tab_id: active.map(str::to_string),
        }),
    );
    state
}

fn load_frame(
    state: &mut AppState,
    tab_id: &str,
    frame_id: u64,
    width: u32,
    height: u32,
    bytes: Vec<u8>,
) {
    let effects = update(
        state,
        Action::BrowserFrameUpdated(BrowserFrameMeta {
            tab_id: tab_id.to_string(),
            frame_id,
            width,
            height,
        }),
    );
    let (generation, _) = effects
        .into_iter()
        .find_map(|effect| match effect {
            Effect::BrowserFetchFrame {
                tab_id: effect_tab,
                frame_id: effect_frame,
                generation,
                width: effect_width,
                height: effect_height,
            } if effect_tab == tab_id
                && effect_frame == frame_id
                && effect_width == width
                && effect_height == height =>
            {
                Some((generation, effect_frame))
            }
            _ => None,
        })
        .expect("frame metadata must request a frame fetch");
    update(
        state,
        Action::BrowserFrameLoaded {
            tab_id: tab_id.to_string(),
            frame_id,
            generation,
            width,
            height,
            bytes,
        },
    );
}

#[test]
fn r5a_launcher_open_browser_converts_center_tab_and_creates_real_tab() {
    let mut state = shell_state(Some("http://127.0.0.1:1"));
    let effects = update(&mut state, Action::CenterOpenBrowser);
    assert_eq!(state.shell.center_tabs.len(), 1);
    assert_eq!(state.shell.center_tabs[0].kind, CenterTabKind::Browser);
    assert_eq!(state.shell.center_tabs[0].ref_id, None);
    assert_eq!(
        state.shell.center_active_tab_id.as_deref(),
        Some("center-1")
    );
    assert!(state.browser.creating);
    assert!(state.browser.loading);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::BrowserFetchState)),
        "center browser visibility must fetch runtime state: {effects:?}"
    );
    let (request, center_tab_id) = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserCreateTab {
                request,
                center_tab_id,
            } => Some((request.clone(), center_tab_id.clone())),
            _ => None,
        })
        .expect("launcher must create a real browser tab");
    assert_eq!(center_tab_id.as_deref(), Some("center-1"));
    assert_eq!(request.url, None);

    let effects = update(
        &mut state,
        Action::BrowserTabCreated {
            tab: tab_fixture("browser-1", "about:blank", ""),
            center_tab_id: Some("center-1".into()),
        },
    );
    assert_eq!(
        state.shell.center_tabs[0].ref_id.as_deref(),
        Some("browser-1")
    );
    assert_eq!(state.browser.active_tab_id.as_deref(), Some("browser-1"));
    assert_eq!(state.browser.tabs.len(), 1);
    assert!(!state.browser.creating);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_))),
        "new center browser binding must persist shell state"
    );
    let effects = update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: true,
            engine_version: Some("Chromium 158".into()),
            error: None,
            tabs: vec![tab_fixture("browser-1", "about:blank", "")],
            active_tab_id: Some("browser-1".into()),
        }),
    );
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::BrowserCreateTab { .. }))
    );

    let expected_title = crate::i18n::t(state.language, "browser.newTab").to_string();
    let rt = runtime(state, 1280.0, 800.0);
    for key in [
        "center-browser-panel",
        "center-browser-toolbar",
        "center-browser-address",
        "center-browser-newtab",
    ] {
        assert!(rt.find(key).is_some(), "missing key {key}");
    }
    assert!(rt.find("center-browser-frame").is_none());
    assert!(rt.find("center-tab-placeholder").is_none());
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "center-tab-center-1").label(),
        Some(expected_title.as_str())
    );

    // The actual launcher button click converts the launcher and reports the
    // offline error truthfully when there is no server transport.
    let offline = shell_state(None);
    let mut rt = runtime(offline, 1280.0, 800.0);
    click(&mut rt, "entry-open-browser");
    assert_eq!(rt.state.shell.center_tabs[0].kind, CenterTabKind::Browser);
    assert!(rt.state.browser.error.is_some());
    assert!(rt.find("center-browser-unavailable").is_some());
    assert!(rt.find("center-browser-newtab").is_none());
    assert!(rt.find("center-browser-frame").is_none());
}

#[test]
fn r5a_address_submit_dispatches_navigate_and_nav_actions_map_to_effects() {
    let mut state = loaded_browser_state(
        vec![tab_fixture("browser-1", "https://start.test/", "Start")],
        Some("browser-1"),
    );
    state.base_url = Some("http://127.0.0.1:1".into());
    let effects = update(
        &mut state,
        Action::BrowserNavigate {
            tab_id: Some("browser-1".into()),
            url: "https://example.test/path".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserNavigate { tab_id, url }]
            if tab_id == "browser-1" && url == "https://example.test/path"
    ));

    for (action, expect) in [
        (
            Action::BrowserBack {
                tab_id: Some("browser-1".into()),
            },
            "back",
        ),
        (
            Action::BrowserForward {
                tab_id: Some("browser-1".into()),
            },
            "forward",
        ),
        (
            Action::BrowserReload {
                tab_id: Some("browser-1".into()),
            },
            "reload",
        ),
        (
            Action::BrowserStop {
                tab_id: Some("browser-1".into()),
            },
            "stop",
        ),
        (Action::BrowserFocus("browser-1".into()), "focus"),
    ] {
        let effects = update(&mut state, action);
        assert!(
            effects.iter().any(|effect| match (expect, effect) {
                ("back", Effect::BrowserBack { tab_id })
                | ("forward", Effect::BrowserForward { tab_id })
                | ("reload", Effect::BrowserReload { tab_id })
                | ("stop", Effect::BrowserStop { tab_id })
                | ("focus", Effect::BrowserFocus { tab_id }) => tab_id == "browser-1",
                _ => false,
            }),
            "expected {expect} effect, got {effects:?}"
        );
    }
    let effects = update(
        &mut state,
        Action::BrowserClose {
            tab_id: "browser-1".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserClose { tab_id }] if tab_id == "browser-1"
    ));

    // Runtime address input: typing updates the bound TextEdit and Enter
    // dispatches BrowserNavigate with the typed URL.
    let mut state = loaded_browser_state(
        vec![tab_fixture("browser-1", "https://start.test/", "Start")],
        Some("browser-1"),
    );
    state.base_url = Some("http://127.0.0.1:1".into());
    state.shell.active_tool = ToolId::Browser;
    state.browser.address = rune::TextEdit::new("https://typed.test/");
    let mut rt = runtime(state, 1280.0, 800.0);
    focus(&mut rt, "browser-address");
    press(&mut rt, rune::Key::Text("a".into()));
    assert_eq!(rt.state.browser.address.text, "https://typed.test/a");
    rt.update(|state, _| {
        state.browser.address = rune::TextEdit::new("https://typed.test/");
    });
    rt.frame(0.0);
    focus(&mut rt, "browser-address");
    press(&mut rt, rune::Key::Enter);
    assert_eq!(
        rt.state.browser.address_synced_url, "https://typed.test/",
        "address submit must dispatch navigate with the typed URL"
    );
}

#[test]
fn r5a_center_tab_close_closes_browser_tab_and_keeps_others() {
    let mut state = loaded_browser_state(
        vec![
            tab_fixture("browser-1", "https://one.test/", "One"),
            tab_fixture("browser-2", "https://two.test/", "Two"),
        ],
        Some("browser-1"),
    );
    state.base_url = Some("http://127.0.0.1:1".into());
    state.shell.center_tabs = vec![
        CenterTab {
            id: "center-1".into(),
            kind: CenterTabKind::Browser,
            ref_id: Some("browser-1".into()),
        },
        CenterTab {
            id: "center-2".into(),
            kind: CenterTabKind::Browser,
            ref_id: Some("browser-2".into()),
        },
    ];
    state.shell.center_active_tab_id = Some("center-1".into());
    let effects = update(&mut state, Action::CenterTabClose("center-1".into()));
    assert!(
        effects.iter().any(
            |effect| matches!(effect, Effect::BrowserClose { tab_id } if tab_id == "browser-1")
        ),
        "closing a center browser tab must call /browser/close: {effects:?}"
    );
    assert!(state.browser.tab("browser-1").is_none());
    assert!(state.browser.tab("browser-2").is_some());
    assert_eq!(state.shell.center_tabs.len(), 1);
    assert_eq!(state.shell.center_tabs[0].id, "center-2");
    assert_eq!(
        state.shell.center_active_tab_id.as_deref(),
        Some("center-2")
    );
}

#[test]
fn r5a_layout_measures_viewport_and_sends_resize_only_on_change() {
    let mut state = shell_state(Some("http://127.0.0.1:1"));
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: true,
            engine_version: Some("Chromium 158".into()),
            error: None,
            tabs: vec![tab_fixture("browser-1", "https://page.test/", "Page")],
            active_tab_id: Some("browser-1".into()),
        }),
    );
    // Matching dimensions require no resize.
    assert!(
        update(
            &mut state,
            Action::BrowserLayoutMeasured {
                host: "browser".into(),
                rect: [0.0, 0.0, 800.0, 600.0],
                scale: 1.0,
            }
        )
        .is_empty()
    );
    // Repeated identical layout is ignored.
    assert!(
        update(
            &mut state,
            Action::BrowserLayoutMeasured {
                host: "browser".into(),
                rect: [0.0, 0.0, 800.0, 600.0],
                scale: 1.0,
            }
        )
        .is_empty()
    );
    let effects = update(
        &mut state,
        Action::BrowserLayoutMeasured {
            host: "browser".into(),
            rect: [0.0, 0.0, 900.0, 600.0],
            scale: 1.0,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserResize { tab_id, width_pt, height_pt, scale }]
            if tab_id == "browser-1"
                && (*width_pt - 900.0).abs() < 0.01
                && (*height_pt - 600.0).abs() < 0.01
                && (*scale - 1.0).abs() < 0.001
    ));
    // Pending resize suppresses duplicate requests for the same target.
    assert!(
        update(
            &mut state,
            Action::BrowserLayoutMeasured {
                host: "browser".into(),
                rect: [0.0, 0.0, 900.0, 600.0],
                scale: 1.0,
            }
        )
        .is_empty()
    );
    // Sub-threshold change is ignored.
    assert!(
        update(
            &mut state,
            Action::BrowserLayoutMeasured {
                host: "browser".into(),
                rect: [0.0, 0.0, 900.2, 600.0],
                scale: 1.0,
            }
        )
        .is_empty()
    );
    // Server tab metadata clears the pending target.
    let mut resized = tab_fixture("browser-1", "https://page.test/", "Page");
    resized.width_pt = 900.0;
    update(&mut state, Action::BrowserTabUpdated(resized));
    assert!(state.browser.resize_pending.is_empty());
    let effects = update(
        &mut state,
        Action::BrowserLayoutMeasured {
            host: "browser".into(),
            rect: [0.0, 0.0, 1000.0, 620.0],
            scale: 1.0,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserResize { tab_id, .. }] if tab_id == "browser-1"
    ));

    // New tabs created from the measured host carry its real viewport size.
    let mut state = shell_state(Some("http://127.0.0.1:1"));
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: true,
            engine_version: None,
            error: None,
            tabs: Vec::new(),
            active_tab_id: None,
        }),
    );
    assert!(
        update(
            &mut state,
            Action::BrowserLayoutMeasured {
                host: "browser".into(),
                rect: [0.0, 0.0, 720.0, 480.0],
                scale: 1.25,
            }
        )
        .is_empty()
    );
    let effects = update(&mut state, Action::BrowserNewTab);
    let request = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserCreateTab { request, .. } => Some(request.clone()),
            _ => None,
        })
        .expect("new tab must create a browser tab");
    assert_eq!(request.url, None);
    assert_eq!(request.width_pt, Some(720.0));
    assert_eq!(request.height_pt, Some(480.0));
    assert_eq!(request.scale, Some(1.25));
}

#[test]
fn r5a_frame_bytes_decode_to_pixels_and_stale_frames_are_ignored() {
    let mut state = loaded_browser_state(
        vec![tab_fixture("browser-1", "https://page.test/", "Page")],
        Some("browser-1"),
    );
    assert!(
        update(
            &mut state,
            Action::BrowserFrameUpdated(BrowserFrameMeta {
                tab_id: "missing-tab".into(),
                frame_id: 1,
                width: 1,
                height: 1,
            })
        )
        .is_empty(),
        "frames for unknown tabs are stale"
    );
    let effects = update(
        &mut state,
        Action::BrowserFrameUpdated(BrowserFrameMeta {
            tab_id: "browser-1".into(),
            frame_id: 7,
            width: 2,
            height: 1,
        }),
    );
    let generation = match effects.as_slice() {
        [
            Effect::BrowserFetchFrame {
                tab_id,
                frame_id,
                generation,
                width,
                height,
            },
        ] => {
            assert_eq!(tab_id, "browser-1");
            assert_eq!(*frame_id, 7);
            assert_eq!(*width, 2);
            assert_eq!(*height, 1);
            *generation
        }
        other => panic!("unexpected frame fetch effects: {other:?}"),
    };
    // Wrong generation is a stale response and must not replace anything.
    update(
        &mut state,
        Action::BrowserFrameLoaded {
            tab_id: "browser-1".into(),
            frame_id: 7,
            generation: generation + 99,
            width: 2,
            height: 1,
            bytes: vec![0; 8],
        },
    );
    assert!(state.browser.frame.is_none());
    assert!(state.browser.frame_pending.is_some());

    let bytes = vec![0x30, 0x20, 0x10, 0xff, 0x01, 0x02, 0x03, 0xff];
    update(
        &mut state,
        Action::BrowserFrameLoaded {
            tab_id: "browser-1".into(),
            frame_id: 7,
            generation,
            width: 2,
            height: 1,
            bytes: bytes.clone(),
        },
    );
    let frame = state.browser.frame.as_ref().expect("frame decoded");
    assert_eq!((frame.tab_id.as_str(), frame.frame_id), ("browser-1", 7));
    assert_eq!((frame.width, frame.height), (2, 1));
    assert_eq!(frame.pixels.size(), (2, 1));
    assert_eq!(frame.rgba(), bytes);
    assert!(state.browser.frame_pending.is_none());

    // Older metadata cannot replace a newer frame.
    assert!(
        update(
            &mut state,
            Action::BrowserFrameUpdated(BrowserFrameMeta {
                tab_id: "browser-1".into(),
                frame_id: 6,
                width: 1,
                height: 1,
            })
        )
        .is_empty()
    );
    // Newer frame request supersedes the previous frame id.
    let effects = update(
        &mut state,
        Action::BrowserFrameUpdated(BrowserFrameMeta {
            tab_id: "browser-1".into(),
            frame_id: 8,
            width: 1,
            height: 1,
        }),
    );
    let generation2 = match effects.as_slice() {
        [Effect::BrowserFetchFrame { generation, .. }] => *generation,
        other => panic!("unexpected frame fetch effects: {other:?}"),
    };
    assert!(generation2 != generation);
    // The previous frame stays visible until a new real frame arrives.
    assert_eq!(state.browser.frame.as_ref().map(|f| f.frame_id), Some(7));
    update(
        &mut state,
        Action::BrowserFrameLoaded {
            tab_id: "browser-1".into(),
            frame_id: 8,
            generation: generation2,
            width: 1,
            height: 1,
            bytes: vec![9, 8, 7, 255],
        },
    );
    let frame = state.browser.frame.as_ref().expect("latest frame");
    assert_eq!(frame.frame_id, 8);
    assert_eq!(frame.pixels.size(), (1, 1));
    assert_eq!(frame.rgba(), vec![9, 8, 7, 255]);

    // Malformed payload never becomes fake pixels.
    let effects = update(
        &mut state,
        Action::BrowserFrameUpdated(BrowserFrameMeta {
            tab_id: "browser-1".into(),
            frame_id: 9,
            width: 2,
            height: 2,
        }),
    );
    let generation3 = match effects.as_slice() {
        [Effect::BrowserFetchFrame { generation, .. }] => *generation,
        other => panic!("unexpected frame fetch effects: {other:?}"),
    };
    update(
        &mut state,
        Action::BrowserFrameLoaded {
            tab_id: "browser-1".into(),
            frame_id: 9,
            generation: generation3,
            width: 2,
            height: 2,
            bytes: vec![1, 2, 3],
        },
    );
    assert_eq!(state.browser.frame.as_ref().map(|f| f.frame_id), Some(8));
    assert!(state.browser.frame_error.is_some());
}

#[test]
fn r5a_browser_events_update_tabs_metadata_and_frames() {
    let mut state = shell_state(None);
    let snapshot = BrowserState {
        connected: true,
        engine_version: Some("Chromium 158".into()),
        error: None,
        tabs: vec![tab_fixture("browser-1", "https://one.test/", "One")],
        active_tab_id: Some("browser-1".into()),
    };
    update(
        &mut state,
        Action::ServerEvent(EventEnvelope::new(
            "browser.state.changed",
            serde_json::to_value(&snapshot).unwrap(),
        )),
    );
    assert!(state.browser.connected);
    assert_eq!(
        state.browser.engine_version.as_deref(),
        Some("Chromium 158")
    );
    assert_eq!(state.browser.tabs.len(), 1);
    assert_eq!(state.browser.address.text, "https://one.test/");

    let mut updated = tab_fixture("browser-1", "https://two.test/", "Two");
    updated.loading = true;
    updated.can_go_back = true;
    updated.can_go_forward = true;
    update(
        &mut state,
        Action::ServerEvent(EventEnvelope::new(
            "browser.tab.updated",
            serde_json::to_value(&updated).unwrap(),
        )),
    );
    let tab = state.browser.tab("browser-1").unwrap();
    assert_eq!(tab.title, "Two");
    assert_eq!(tab.url, "https://two.test/");
    assert!(tab.loading && tab.can_go_back && tab.can_go_forward);
    assert_eq!(state.browser.address.text, "https://two.test/");

    let effects = update(
        &mut state,
        Action::ServerEvent(EventEnvelope::new(
            "browser.frame.updated",
            serde_json::json!({
                "tabId": "browser-1",
                "frameId": 3,
                "width": 4,
                "height": 2
            }),
        )),
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserFetchFrame { tab_id, frame_id, width, height, .. }]
            if tab_id == "browser-1" && *frame_id == 3 && *width == 4 && *height == 2
    ));

    state.shell.center_tabs = vec![CenterTab {
        id: "center-1".into(),
        kind: CenterTabKind::Browser,
        ref_id: Some("browser-1".into()),
    }];
    state.shell.center_active_tab_id = Some("center-1".into());
    update(
        &mut state,
        Action::ServerEvent(EventEnvelope::new(
            "browser.tab.closed",
            serde_json::json!({ "tabId": "browser-1" }),
        )),
    );
    assert!(state.browser.tab("browser-1").is_none());
    assert!(state.browser.frame.is_none());
    assert_eq!(state.shell.center_tabs.len(), 1);
    assert_eq!(state.shell.center_tabs[0].kind, CenterTabKind::Launcher);
}

#[test]
fn r5a_panel_browser_tool_replaces_placeholder_and_renders_new_tab_landing() {
    let mut state = shell_state(Some("http://127.0.0.1:1"));
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: true,
            engine_version: Some("Chromium 158".into()),
            error: None,
            tabs: vec![tab_fixture("browser-1", "about:blank", "")],
            active_tab_id: Some("browser-1".into()),
        }),
    );
    let effects = update(&mut state, Action::SelectTool(ToolId::Browser));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("browser-panel").is_some());
    assert!(rt.find("tool-placeholder-browser").is_none());
    assert!(rt.find("tool-empty-browser").is_none());
    for key in [
        "browser-toolbar",
        "browser-address",
        "browser-back",
        "browser-forward",
        "browser-reload",
        "browser-stop",
        "browser-tab-0",
        "browser-newtab",
        "browser-new-tab-landing",
    ] {
        assert!(rt.find(key).is_some(), "missing panel browser key {key}");
    }
    assert!(rt.find("browser-frame").is_none());

    // Selecting the browser tool with a loaded/connected empty runtime
    // requests a real new tab through the measured panel viewport.
    let mut state = shell_state(Some("http://127.0.0.1:1"));
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: true,
            engine_version: None,
            error: None,
            tabs: Vec::new(),
            active_tab_id: None,
        }),
    );
    let effects = update(&mut state, Action::SelectTool(ToolId::Browser));
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserCreateTab {
            center_tab_id: None,
            ..
        }
    )));
}

#[test]
fn r5a_missing_cef_renders_real_error_without_fake_page() {
    let mut state = shell_state(Some("http://127.0.0.1:1"));
    let cef_error = "CEF unavailable: missing required CEF file: Adlo Browser Engine/libcef.dll";
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: false,
            engine_version: None,
            error: Some(cef_error.into()),
            tabs: vec![tab_fixture("browser-1", "https://stale.test/", "Stale")],
            active_tab_id: Some("browser-1".into()),
        }),
    );
    state.shell.active_tool = ToolId::Browser;
    let rt = runtime(state, 1280.0, 800.0);
    for key in [
        "browser-panel",
        "browser-unavailable",
        "browser-error",
        "browser-retry",
    ] {
        assert!(rt.find(key).is_some(), "missing unavailable key {key}");
    }
    let text = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("browser-error"))
        .and_then(|element| element.text)
        .unwrap_or_default();
    assert!(
        text.contains(cef_error),
        "real backend error text required, got {text}"
    );
    for absent in [
        "browser-frame",
        "browser-newtab",
        "browser-address",
        "browser-waiting",
    ] {
        assert!(
            rt.find(absent).is_none(),
            "unavailable browser must not render fake page key {absent}"
        );
    }

    // Center Browser tab shows the same real error and no frame/landing shell.
    let mut state = shell_state(None);
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: false,
            engine_version: None,
            error: Some(cef_error.into()),
            tabs: Vec::new(),
            active_tab_id: None,
        }),
    );
    state.shell.center_tabs = vec![CenterTab {
        id: "center-browser".into(),
        kind: CenterTabKind::Browser,
        ref_id: None,
    }];
    state.shell.center_active_tab_id = Some("center-browser".into());
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("center-browser-panel").is_some());
    assert!(rt.find("center-browser-unavailable").is_some());
    let text = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("center-browser-error"))
        .and_then(|element| element.text)
        .unwrap_or_default();
    assert!(text.contains(cef_error), "center error text lost: {text}");
    assert!(rt.find("center-browser-frame").is_none());
    assert!(rt.find("center-browser-newtab").is_none());
}

#[test]
fn r5a_panel_and_center_browser_hosts_render_real_frames_and_isolate_display() {
    let mut state = loaded_browser_state(
        vec![
            tab_fixture("browser-1", "https://panel.test/", "Panel"),
            tab_fixture("browser-2", "https://center.test/", "Center"),
        ],
        Some("browser-1"),
    );
    state.base_url = None;
    state.shell.active_tool = ToolId::Browser;
    state.shell.center_tabs = vec![CenterTab {
        id: "center-browser".into(),
        kind: CenterTabKind::Browser,
        ref_id: Some("browser-2".into()),
    }];
    state.shell.center_active_tab_id = Some("center-browser".into());
    load_frame(&mut state, "browser-1", 1, 1, 1, vec![10, 20, 30, 255]);
    let expected_title = "Center".to_string();
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "browser-panel",
        "browser-toolbar",
        "browser-address",
        "browser-back",
        "browser-forward",
        "browser-reload",
        "browser-stop",
        "browser-tab-0",
        "browser-tab-1",
        "browser-frame",
        "center-browser-panel",
        "center-browser-toolbar",
        "center-browser-address",
        "center-browser-frame",
    ] {
        if key == "center-browser-frame" {
            assert!(
                rt.find(key).is_none(),
                "center host must not show another tab's frame"
            );
            continue;
        }
        assert!(rt.find(key).is_some(), "missing browser host key {key}");
    }
    assert!(
        rt.find("center-browser-waiting").is_some() || rt.find("center-browser-loading").is_some(),
        "center host without its own frame shows an explicit wait state"
    );
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "center-tab-center-browser").label(),
        Some(expected_title.as_str()),
        "center tab title follows the real browser tab title"
    );
    // Switching the right panel tool keeps the center host isolated.
    click(&mut rt, "tool-tab-files");
    assert!(rt.find("browser-panel").is_none());
    assert!(rt.find("center-browser-panel").is_some());
    // Center frame appears once its referenced tab receives a real frame.
    rt.update(|state, _| {
        load_frame(state, "browser-2", 1, 1, 1, vec![40, 50, 60, 255]);
    });
    rt.frame(0.0);
    assert!(rt.find("center-browser-frame").is_some());
}

fn browser_frame_state(base_url: Option<&str>, tabs: Vec<BrowserTab>, active: &str) -> AppState {
    let mut state = loaded_browser_state(tabs, Some(active));
    state.base_url = base_url.map(str::to_string);
    state.shell.active_tool = ToolId::Browser;
    load_frame(&mut state, active, 1, 2, 2, vec![255; 16]);
    state
}

fn take_browser_trace(rt: &mut rune::Runtime<AppState>) -> Vec<BrowserTestTrace> {
    std::mem::take(&mut rt.state.browser.test_trace)
}

fn trace_pointers(trace: &[BrowserTestTrace]) -> Vec<&BrowserPointerInput> {
    trace
        .iter()
        .filter_map(|event| match event {
            BrowserTestTrace::Pointer(input) => Some(input),
            _ => None,
        })
        .collect()
}

#[test]
fn r5d_bookmark_import_export_actions_merge_snapshot_and_report_summary() {
    use adlo_protocol::{
        BrowserBookmarkFolder, BrowserBookmarkIndexEntry, BrowserBookmarksImportResponse,
        BrowserBookmarksSnapshot,
    };
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    let effects = update(
        &mut state,
        Action::BrowserBookmarksImportFile("C:/tmp/bookmarks.html".into()),
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserBookmarksImportFile { path }] if path == "C:/tmp/bookmarks.html"
    ));
    let effects = update(
        &mut state,
        Action::BrowserBookmarksExportFile("C:/tmp/export.html".into()),
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserBookmarksExportFile { path }] if path == "C:/tmp/export.html"
    ));

    let snapshot = BrowserBookmarksSnapshot {
        bookmarks: vec![BrowserBookmarkIndexEntry {
            url: "https://imported.test/".into(),
            title: "Imported".into(),
        }],
        folders: vec![BrowserBookmarkFolder {
            id: "folder-1".into(),
            name: "Imported".into(),
            created_at: 1,
            is_user_created: true,
            parent_id: None,
            parent_type: None,
            entries: Vec::new(),
        }],
        workspace_bookmarks: std::collections::BTreeMap::new(),
    };
    let effects = update(
        &mut state,
        Action::BrowserBookmarksImportLoaded(BrowserBookmarksImportResponse {
            snapshot,
            imported: 3,
            skipped: 2,
            invalid: 1,
            folders_created: 1,
        }),
    );
    assert!(effects.is_empty());
    assert_eq!(state.browser.bookmarks.len(), 1);
    assert_eq!(state.browser.folders.len(), 1);
    let summary = state.browser.bookmark_transfer_summary.clone().unwrap();
    assert!(summary.contains('3') && summary.contains('2') && summary.contains('1'));

    update(
        &mut state,
        Action::BrowserBookmarksExported("C:/tmp/export.html".into(), 42),
    );
    assert!(
        state
            .browser
            .bookmark_transfer_summary
            .as_deref()
            .is_some_and(|text| text.contains("C:/tmp/export.html") && text.contains("42"))
    );
    update(
        &mut state,
        Action::BrowserBookmarksTransferFailed("disk full".into()),
    );
    assert_eq!(
        state.browser.bookmark_transfer_error.as_deref(),
        Some("disk full")
    );
    assert!(state.browser.bookmark_transfer_summary.is_none());
    update(&mut state, Action::BrowserBookmarksTransferDismiss);
    assert!(state.browser.bookmark_transfer_error.is_none());
    assert!(state.browser.bookmark_transfer_summary.is_none());
}

#[test]
fn r5f_content_scripts_fetch_once_per_loaded_url_and_evaluate_scripts() {
    use adlo_protocol::PluginContentScript;
    let mut state = browser_frame_state(
        Some("http://127.0.0.1:9"),
        vec![tab_fixture("browser-1", "https://page.test/", "Page")],
        "browser-1",
    );
    let mut loading = tab_fixture("browser-1", "https://page.test/", "Page");
    loading.loading = true;
    let effects = update(&mut state, Action::BrowserTabUpdated(loading));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::BrowserFetchContentScripts { .. })),
        "loading tabs do not fetch content scripts yet"
    );
    let loaded = tab_fixture("browser-1", "https://page.test/", "Page");
    let effects = update(&mut state, Action::BrowserTabUpdated(loaded.clone()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserFetchContentScripts { tab_id, url }]
            if tab_id == "browser-1" && url == "https://page.test/"
    ));
    let effects = update(&mut state, Action::BrowserTabUpdated(loaded));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::BrowserFetchContentScripts { .. })),
        "the same loaded URL is fetched once"
    );
    let script = PluginContentScript {
        plugin_id: "dev.example.demo".into(),
        js: "document.body.dataset.adlo = '1';".into(),
        matches: vec!["https://page.test/*".into()],
    };
    let effects = update(
        &mut state,
        Action::BrowserScriptsLoaded(
            "browser-1".into(),
            "https://page.test/".into(),
            vec![script.clone()],
        ),
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserEvaluateScript { tab_id, script: js }]
            if tab_id == "browser-1" && js == "document.body.dataset.adlo = '1';"
    ));
    let effects = update(
        &mut state,
        Action::BrowserScriptsLoaded(
            "browser-1".into(),
            "https://other.test/".into(),
            vec![script],
        ),
    );
    assert!(
        effects.is_empty(),
        "stale content-script responses for a previous URL are ignored"
    );
}

#[test]
fn r5f_browser_tabs_persist_and_restore_against_the_real_engine() {
    use crate::app::state::{BootstrapData, CenterTab, CenterTabKind, ShellSnapshot, ToolId};
    use crate::features::browser::SavedBrowserTab;

    let mut state = loaded_browser_state(
        vec![
            tab_fixture("browser-1", "https://one.test/", "One"),
            tab_fixture("browser-2", "https://two.test/", "Two"),
        ],
        Some("browser-2"),
    );
    state.shell.center_tabs.push(CenterTab {
        id: "center-2".into(),
        kind: CenterTabKind::Browser,
        ref_id: Some("browser-1".into()),
    });
    state.shell.next_center_tab = 3;
    let saved = state.browser.persisted_saved_tabs(&state.shell);
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0].center_tab_id.as_deref(), Some("center-2"));
    assert!(!saved[0].active);
    assert_eq!(saved[1].center_tab_id, None);
    assert!(saved[1].active);

    let mut snapshot: ShellSnapshot = AppState::new(None, None).shell.snapshot();
    snapshot.active_tool = ToolId::Browser.key().to_string();
    snapshot.center_tabs = vec![
        CenterTab::launcher("center-1"),
        CenterTab {
            id: "center-2".into(),
            kind: CenterTabKind::Browser,
            ref_id: Some("browser-1".into()),
        },
    ];
    snapshot.center_active_tab_id = Some("center-2".into());
    snapshot.next_center_tab = 3;
    snapshot.browser_saved_tabs = saved;
    let mut fresh = AppState::new(Some("http://127.0.0.1:9".into()), None);
    let effects = update(
        &mut fresh,
        Action::BootstrapLoaded(BootstrapData {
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
                wizard: adlo_protocol::WizardState::default(),
            },
            ui_state: adlo_protocol::UiState {
                revision: 3,
                shell: Some(serde_json::to_value(snapshot).unwrap()),
                ..adlo_protocol::UiState::default()
            },
        }),
    );
    assert!(fresh.shell.center_tabs.iter().any(|tab| {
        tab.id == "center-2" && tab.kind == CenterTabKind::Browser && tab.ref_id.is_some()
    }));
    let first_create = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserCreateTab {
                request,
                center_tab_id,
            } => Some((request.clone(), center_tab_id.clone())),
            _ => None,
        })
        .expect("first saved browser tab is created against the engine");
    assert_eq!(first_create.0.url.as_deref(), Some("https://one.test/"));
    assert_eq!(first_create.1.as_deref(), Some("center-2"));
    assert_eq!(fresh.browser.restore_queue.len(), 1);

    let effects = update(
        &mut fresh,
        Action::BrowserTabCreated {
            tab: tab_fixture("browser-10", "https://one.test/", "One"),
            center_tab_id: first_create.1.clone(),
        },
    );
    assert_eq!(
        fresh
            .shell
            .center_tabs
            .iter()
            .find(|tab| tab.id == "center-2")
            .and_then(|tab| tab.ref_id.as_deref()),
        Some("browser-10")
    );
    let second_create = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserCreateTab {
                request,
                center_tab_id,
            } => Some((request.clone(), center_tab_id.clone())),
            _ => None,
        })
        .expect("second saved panel tab is created");
    assert_eq!(second_create.0.url.as_deref(), Some("https://two.test/"));
    assert_eq!(second_create.1, None);

    let effects = update(
        &mut fresh,
        Action::BrowserTabCreated {
            tab: tab_fixture("browser-11", "https://two.test/", "Two"),
            center_tab_id: None,
        },
    );
    assert_eq!(fresh.browser.active_tab_id.as_deref(), Some("browser-11"));
    assert!(fresh.browser.saved_tabs.is_empty());
    assert!(fresh.browser.restore_queue.is_empty());
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_))),
        "finished restore persists the concrete live tabs"
    );

    let mut failing = AppState::new(Some("http://127.0.0.1:9".into()), None);
    failing.browser.restore_saved_tabs(vec![SavedBrowserTab {
        id: "browser-1".into(),
        url: "https://one.test/".into(),
        title: "One".into(),
        center_tab_id: None,
        active: true,
    }]);
    let _ = update(&mut failing, Action::BrowserFetchState { silent: true });
    let _ = update(
        &mut failing,
        Action::BrowserCreateFailed("engine unavailable".into()),
    );
    assert!(failing.browser.restore_queue.is_empty());
    assert!(failing.browser.restore_active.is_none());
    assert_eq!(failing.browser.error.as_deref(), Some("engine unavailable"));
}

#[test]
fn r5c_page_clipboard_actions_emit_wire_effect_and_copy_to_host_clipboard() {
    let mut state = browser_frame_state(
        Some("http://127.0.0.1:9"),
        vec![tab_fixture("browser-1", "https://page.test/", "Page")],
        "browser-1",
    );
    let effects = update(
        &mut state,
        Action::BrowserClipboardInput(BrowserClipboardInput {
            tab_id: "browser-1".into(),
            action: BrowserClipboardAction::Paste,
            text: Some("pasted text".into()),
        }),
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserClipboardInput(input)]
            if input.tab_id == "browser-1"
                && input.action == BrowserClipboardAction::Paste
                && input.text.as_deref() == Some("pasted text")
    ));

    let effects = update(
        &mut state,
        Action::BrowserClipboardInput(BrowserClipboardInput {
            tab_id: "missing".into(),
            action: BrowserClipboardAction::Copy,
            text: None,
        }),
    );
    assert!(effects.is_empty(), "unknown tabs never emit wire effects");

    let effects = update(&mut state, Action::BrowserClipboardCopied("copied".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserCopyText { text }] if text == "copied"
    ));
    assert!(update(&mut state, Action::BrowserClipboardCopied(String::new())).is_empty());
}

#[test]
fn r5c_frame_focus_click_pointer_buttons_and_leave_forward_events() {
    let state = browser_frame_state(
        None,
        vec![tab_fixture("browser-1", "https://page.test/", "Page")],
        "browser-1",
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    let [fx, fy, fw, fh] = rect(&rt, "browser-frame");
    assert!(fw > 4.0 && fh > 4.0, "frame rect {fx},{fy},{fw},{fh}");
    let center = (fx + fw / 2.0, fy + fh / 2.0);
    let _ = take_browser_trace(&mut rt);

    // Hover move forwards local viewport points without taking focus.
    rt.pointer_move(center.0, center.1);
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    let moves = trace_pointers(&trace);
    let hover = moves
        .iter()
        .find(|input| input.action == BrowserPointerAction::Move)
        .expect("hover move forwarded");
    assert!((hover.x - fw / 2.0).abs() < 1.0, "hover x {}", hover.x);
    assert!((hover.y - fh / 2.0).abs() < 1.0, "hover y {}", hover.y);
    assert_eq!(hover.button, BrowserPointerButton::Left);
    assert_eq!(hover.click_count, 1);
    assert!(hover.modifiers.is_empty());
    assert!(rt.state.browser.page_focus_tab.is_none());

    // Primary click focuses the frame and forwards focus + down/up.
    click(&mut rt, "browser-frame");
    let trace = take_browser_trace(&mut rt);
    assert!(
        matches!(
            trace.first(),
            Some(BrowserTestTrace::Focus(BrowserFocusInput { tab_id, focused: true }))
                if tab_id == "browser-1"
        ),
        "click must focus page first: {trace:?}"
    );
    let pointers = trace_pointers(&trace);
    let down = pointers
        .iter()
        .find(|input| input.action == BrowserPointerAction::Down)
        .expect("pointer down forwarded");
    let up = pointers
        .iter()
        .find(|input| input.action == BrowserPointerAction::Up)
        .expect("pointer up forwarded");
    for input in [down, up] {
        assert_eq!(input.tab_id, "browser-1");
        assert!((input.x - fw / 2.0).abs() < 1.0, "click x {}", input.x);
        assert!((input.y - fh / 2.0).abs() < 1.0, "click y {}", input.y);
        assert_eq!(input.button, BrowserPointerButton::Left);
    }
    assert_eq!(down.click_count, 1);
    assert_eq!(up.click_count, 1);
    assert_eq!(
        rt.state.browser.page_focus_tab.as_deref(),
        Some("browser-1")
    );
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("browser-frame"),
        "frame takes Rune focus"
    );
    let tree = rt.accessibility_tree();
    assert_eq!(a11y_node(&tree, "browser-frame").label(), Some("Page"));

    // Right click forwards secondary down/up without a new focus event.
    right_click(&mut rt, "browser-frame");
    let trace = take_browser_trace(&mut rt);
    assert!(
        !trace
            .iter()
            .any(|event| matches!(event, BrowserTestTrace::Focus(_))),
        "already-focused frame must not duplicate focus: {trace:?}"
    );
    let pointers = trace_pointers(&trace);
    assert!(pointers.iter().any(|input| {
        input.action == BrowserPointerAction::Down && input.button == BrowserPointerButton::Right
    }));
    assert!(pointers.iter().any(|input| {
        input.action == BrowserPointerAction::Up && input.button == BrowserPointerButton::Right
    }));

    // Middle click forwards middle button down/up.
    rt.button_down(center.0, center.1, rune::PointerButton::Middle);
    rt.button_up(center.0, center.1, rune::PointerButton::Middle);
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    let pointers = trace_pointers(&trace);
    assert!(
        pointers.iter().any(|input| {
            input.action == BrowserPointerAction::Down
                && input.button == BrowserPointerButton::Middle
        }),
        "middle down missing: {trace:?}"
    );
    assert!(pointers.iter().any(|input| {
        input.action == BrowserPointerAction::Up && input.button == BrowserPointerButton::Middle
    }));

    // Leaving the frame uses the last forwarded viewport position.
    rt.pointer_leave();
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    let pointers = trace_pointers(&trace);
    let leave = pointers
        .iter()
        .find(|input| input.action == BrowserPointerAction::Leave)
        .unwrap_or_else(|| panic!("leave forwarded: {trace:?}"));
    assert_eq!(leave.tab_id, "browser-1");
    assert!((leave.x - fw / 2.0).abs() < 1.0, "leave x {}", leave.x);
    assert!((leave.y - fh / 2.0).abs() < 1.0, "leave y {}", leave.y);
}

#[test]
fn r5c_wheel_and_keyboard_input_forward_to_focused_page() {
    let state = browser_frame_state(
        None,
        vec![tab_fixture("browser-1", "https://page.test/", "Page")],
        "browser-1",
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    let [fx, fy, fw, fh] = rect(&rt, "browser-frame");
    let center = (fx + fw / 2.0, fy + fh / 2.0);
    let _ = take_browser_trace(&mut rt);

    // Wheel is consumed by the page and carries deltas, point, and modifiers.
    rt.wheel_event(
        rune::WheelEvent::new(-4.0, 24.0)
            .at(center.0, center.1)
            .mods(rune::Mods {
                shift: true,
                ..rune::Mods::default()
            }),
    );
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    let wheel = trace
        .iter()
        .find_map(|event| match event {
            BrowserTestTrace::Wheel(input) => Some(input),
            _ => None,
        })
        .unwrap_or_else(|| panic!("wheel forwarded: {trace:?}"));
    assert_eq!(wheel.tab_id, "browser-1");
    assert!((wheel.x - fw / 2.0).abs() < 1.0, "wheel x {}", wheel.x);
    assert!((wheel.y - fh / 2.0).abs() < 1.0, "wheel y {}", wheel.y);
    assert_eq!(wheel.delta_x, -4.0);
    assert_eq!(wheel.delta_y, 24.0);
    assert!(wheel.modifiers.shift);
    assert!(!wheel.modifiers.ctrl);

    // Keys only forward while the frame owns page focus.
    rt.key(rune::KeyEvent {
        key: rune::Key::Text("A".into()),
        mods: rune::Mods::SHIFT,
    });
    rt.frame(0.0);
    assert!(
        take_browser_trace(&mut rt).is_empty(),
        "wheel/frame hover must not steal keyboard focus"
    );

    focus(&mut rt, "browser-frame");
    let trace = take_browser_trace(&mut rt);
    assert!(trace.iter().any(|event| matches!(
        event,
        BrowserTestTrace::Focus(BrowserFocusInput { focused: true, .. })
    )));

    rt.key(rune::KeyEvent {
        key: rune::Key::Text("A".into()),
        mods: rune::Mods::SHIFT,
    });
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    assert!(
        matches!(
            trace.as_slice(),
            [BrowserTestTrace::Key(BrowserKeyInput {
                action: BrowserKeyAction::Press,
                key,
                text: Some(text),
                modifiers,
                repeat: false,
                ..
            })] if key == "A" && text == "A" && modifiers.shift && !modifiers.ctrl
        ),
        "shift+A press: {trace:?}"
    );

    rt.repeat_key(rune::KeyEvent {
        key: rune::Key::Text("A".into()),
        mods: rune::Mods::SHIFT,
    });
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    assert!(
        matches!(
            trace.as_slice(),
            [BrowserTestTrace::Key(input)]
                if input.action == BrowserKeyAction::Press && input.repeat
        ),
        "key repeat metadata: {trace:?}"
    );

    let _ = rt.key_up(rune::KeyEvent {
        key: rune::Key::Text("A".into()),
        mods: rune::Mods::SHIFT,
    });
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    assert!(
        matches!(
            trace.as_slice(),
            [BrowserTestTrace::Key(BrowserKeyInput {
                action: BrowserKeyAction::Release,
                key,
                text: None,
                repeat: false,
                ..
            })] if key == "A"
        ),
        "key release: {trace:?}"
    );

    for (event, expect_key, expect_text) in [
        (
            rune::KeyEvent {
                key: rune::Key::Text(" ".into()),
                mods: rune::Mods::default(),
            },
            "space",
            Some(" "),
        ),
        (
            rune::KeyEvent {
                key: rune::Key::Enter,
                mods: rune::Mods::default(),
            },
            "enter",
            None,
        ),
        (
            rune::KeyEvent {
                key: rune::Key::Escape,
                mods: rune::Mods::default(),
            },
            "escape",
            None,
        ),
        (
            rune::KeyEvent {
                key: rune::Key::Command('x'),
                mods: rune::Mods {
                    ctrl: true,
                    cmd: true,
                    shift: true,
                    ..rune::Mods::default()
                },
            },
            "x",
            None,
        ),
    ] {
        rt.key(event);
        rt.frame(0.0);
        let trace = take_browser_trace(&mut rt);
        assert!(
            matches!(
                trace.as_slice(),
                [BrowserTestTrace::Key(BrowserKeyInput {
                    action: BrowserKeyAction::Press,
                    key,
                    text,
                    modifiers,
                    repeat: false,
                    ..
                })] if key == expect_key
                    && text.as_deref() == expect_text
                    && if expect_key == "x" {
                        modifiers.ctrl && modifiers.shift && !modifiers.super_key
                    } else {
                        modifiers.is_empty()
                    }
            ),
            "key {expect_key} trace: {trace:?}"
        );
    }
    rt.key(rune::KeyEvent {
        key: rune::Key::Command('c'),
        mods: rune::Mods {
            ctrl: true,
            ..rune::Mods::default()
        },
    });
    rt.frame(0.0);
    assert!(
        take_browser_trace(&mut rt).is_empty(),
        "Ctrl+C is bridged through the host clipboard instead of reaching the page as a key"
    );
    let _ = rt.key_up(rune::KeyEvent {
        key: rune::Key::Enter,
        mods: rune::Mods::default(),
    });
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    assert!(
        matches!(
            trace.as_slice(),
            [BrowserTestTrace::Key(BrowserKeyInput {
                action: BrowserKeyAction::Release,
                key,
                text: None,
                ..
            })] if key == "enter"
        ),
        "named key release: {trace:?}"
    );
}

#[test]
fn r5c_address_bar_focus_does_not_send_page_keys_and_blur_reports_focus_false() {
    let state = browser_frame_state(
        None,
        vec![tab_fixture("browser-1", "https://page.test/", "Page")],
        "browser-1",
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    focus(&mut rt, "browser-frame");
    let trace = take_browser_trace(&mut rt);
    assert!(trace.iter().any(|event| matches!(
        event,
        BrowserTestTrace::Focus(BrowserFocusInput { focused: true, .. })
    )));
    focus(&mut rt, "browser-address");
    let trace = take_browser_trace(&mut rt);
    assert!(
        trace.iter().any(|event| matches!(
            event,
            BrowserTestTrace::Focus(BrowserFocusInput { tab_id, focused: false })
                if tab_id == "browser-1"
        )),
        "moving focus to the address bar blurs the page: {trace:?}"
    );
    assert!(rt.state.browser.page_focus_tab.is_none());

    let before = rt.state.browser.address.text.clone();
    rt.key(rune::KeyEvent {
        key: rune::Key::Text("a".into()),
        mods: rune::Mods::default(),
    });
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    assert!(
        trace.is_empty(),
        "address bar typing must not forward page keys: {trace:?}"
    );
    assert_eq!(rt.state.browser.address.text, format!("{before}a"));
}

#[test]
fn r5c_ime_composition_commit_cancel_and_blur_cancel_forward() {
    let state = browser_frame_state(
        None,
        vec![tab_fixture("browser-1", "https://page.test/", "Page")],
        "browser-1",
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.hooks.on_ime = Some(crate::on_ime_hook);
    focus(&mut rt, "browser-frame");
    let _ = take_browser_trace(&mut rt);

    rt.ime(rune::Ime::Preedit("ni".into(), Some((2, 2)), Vec::new()));
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    assert!(
        matches!(
            trace.as_slice(),
            [BrowserTestTrace::Ime(BrowserImeInput {
                action: BrowserImeAction::Start,
                text,
                ..
            })] if text == "ni"
        ),
        "IME start: {trace:?}"
    );
    assert_eq!(rt.state.browser.ime_preedit.as_deref(), Some("ni"));

    rt.ime(rune::Ime::Preedit("nih".into(), None, Vec::new()));
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    assert!(
        matches!(
            trace.as_slice(),
            [BrowserTestTrace::Ime(BrowserImeInput {
                action: BrowserImeAction::Update,
                text,
                ..
            })] if text == "nih"
        ),
        "IME update: {trace:?}"
    );

    // Keys are suppressed while composing.
    rt.key(rune::KeyEvent {
        key: rune::Key::Text("a".into()),
        mods: rune::Mods::default(),
    });
    rt.frame(0.0);
    assert!(
        take_browser_trace(&mut rt).is_empty(),
        "keys during composition must not reach the page"
    );

    rt.ime(rune::Ime::Commit("你好".into()));
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    assert!(
        matches!(
            trace.as_slice(),
            [BrowserTestTrace::Ime(BrowserImeInput {
                action: BrowserImeAction::Commit,
                text,
                ..
            })] if text == "你好"
        ),
        "IME commit: {trace:?}"
    );
    assert!(rt.state.browser.ime_preedit.is_none());

    rt.ime(rune::Ime::Preedit("a".into(), None, Vec::new()));
    rt.frame(0.0);
    let _ = take_browser_trace(&mut rt);
    rt.ime(rune::Ime::Disabled);
    rt.frame(0.0);
    let trace = take_browser_trace(&mut rt);
    assert!(
        matches!(
            trace.as_slice(),
            [BrowserTestTrace::Ime(BrowserImeInput {
                action: BrowserImeAction::Cancel,
                text,
                ..
            })] if text.is_empty()
        ),
        "IME disabled sends cancel: {trace:?}"
    );

    // Blur cancels an active composition before reporting focus loss.
    rt.ime(rune::Ime::Preedit("b".into(), None, Vec::new()));
    rt.frame(0.0);
    let _ = take_browser_trace(&mut rt);
    focus(&mut rt, "browser-address");
    let trace = take_browser_trace(&mut rt);
    assert!(
        trace.iter().any(|event| matches!(
            event,
            BrowserTestTrace::Ime(BrowserImeInput {
                action: BrowserImeAction::Cancel,
                ..
            })
        )),
        "blur cancels composition: {trace:?}"
    );
    assert!(trace.iter().any(|event| matches!(
        event,
        BrowserTestTrace::Focus(BrowserFocusInput { focused: false, .. })
    )));
    assert!(rt.state.browser.ime_preedit.is_none());
    assert!(rt.state.browser.page_focus_tab.is_none());
}

#[test]
fn r5c_page_input_actions_map_to_effects_and_clear_focus_on_switch_or_close() {
    let mut state = loaded_browser_state(
        vec![
            tab_fixture("browser-1", "https://one.test/", "One"),
            tab_fixture("browser-2", "https://two.test/", "Two"),
        ],
        Some("browser-1"),
    );
    state.base_url = Some("http://127.0.0.1:1".into());
    state.shell.active_tool = ToolId::Browser;

    let pointer = BrowserPointerInput {
        tab_id: "browser-1".into(),
        action: BrowserPointerAction::Down,
        x: 12.0,
        y: 14.0,
        button: BrowserPointerButton::Right,
        modifiers: BrowserModifiers {
            ctrl: true,
            ..BrowserModifiers::default()
        },
        click_count: 2,
    };
    let effects = update(&mut state, Action::BrowserPointerInput(pointer.clone()));
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::BrowserPointerInput(input)] if *input == pointer
        ),
        "pointer effect: {effects:?}"
    );
    let wheel = BrowserWheelInput {
        tab_id: "browser-1".into(),
        x: 2.0,
        y: 3.0,
        delta_x: 0.0,
        delta_y: 30.0,
        modifiers: BrowserModifiers::default(),
    };
    let effects = update(&mut state, Action::BrowserWheelInput(wheel.clone()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserWheelInput(input)] if *input == wheel
    ));
    let key = BrowserKeyInput {
        tab_id: "browser-1".into(),
        action: BrowserKeyAction::Press,
        key: "a".into(),
        text: Some("a".into()),
        modifiers: BrowserModifiers::default(),
        repeat: false,
    };
    let effects = update(&mut state, Action::BrowserKeyInput(key.clone()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserKeyInput(input)] if *input == key
    ));
    let ime = BrowserImeInput {
        tab_id: "browser-1".into(),
        action: BrowserImeAction::Start,
        text: "ni".into(),
    };
    let effects = update(&mut state, Action::BrowserImeInput(ime.clone()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserImeInput(input)] if *input == ime
    ));
    assert_eq!(state.browser.ime_preedit.as_deref(), Some("ni"));
    let commit = BrowserImeInput {
        tab_id: "browser-1".into(),
        action: BrowserImeAction::Commit,
        text: "你".into(),
    };
    let effects = update(&mut state, Action::BrowserImeInput(commit.clone()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserImeInput(input)] if *input == commit
    ));
    assert!(state.browser.ime_preedit.is_none());

    // Focusing the page emits a page-focus effect.
    let effects = update(
        &mut state,
        Action::BrowserPageFocus {
            tab_id: "browser-1".into(),
            focused: true,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserFocusInput(BrowserFocusInput { tab_id, focused: true })]
            if tab_id == "browser-1"
    ));
    assert_eq!(state.browser.page_focus_tab.as_deref(), Some("browser-1"));

    // Switching tabs blurs the previously focused page.
    let effects = update(&mut state, Action::BrowserSelectTab("browser-2".into()));
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::BrowserFocusInput(BrowserFocusInput { tab_id, focused: false })
                if tab_id == "browser-1"
        )),
        "tab switch must blur the old page: {effects:?}"
    );
    assert!(state.browser.page_focus_tab.is_none());

    // Closing a focused tab sends blur before close.
    let effects = update(
        &mut state,
        Action::BrowserPageFocus {
            tab_id: "browser-2".into(),
            focused: true,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserFocusInput(BrowserFocusInput { tab_id, focused: true })]
            if tab_id == "browser-2"
    ));
    let effects = update(
        &mut state,
        Action::BrowserClose {
            tab_id: "browser-2".into(),
        },
    );
    assert!(
        matches!(
            effects.first(),
            Some(Effect::BrowserFocusInput(BrowserFocusInput { tab_id, focused: false }))
                if tab_id == "browser-2"
        ),
        "close must blur focused page first: {effects:?}"
    );
    assert!(
        effects.iter().any(
            |effect| matches!(effect, Effect::BrowserClose { tab_id } if tab_id == "browser-2")
        )
    );
    assert!(state.browser.page_focus_tab.is_none());

    // Unknown tabs are ignored (no effect) and leave/pointer leave keeps coordinates.
    assert!(
        update(
            &mut state,
            Action::BrowserPointerInput(BrowserPointerInput {
                tab_id: "missing".into(),
                ..BrowserPointerInput::default()
            })
        )
        .is_empty()
    );
    let effects = update(
        &mut state,
        Action::BrowserPointerLeave {
            tab_id: "browser-1".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserPointerInput(input)]
            if input.action == BrowserPointerAction::Leave && input.x == 12.0 && input.y == 14.0
    ));
}

#[test]
fn r28_restored_dsh_tab_refreshes_auth_url_before_creating_real_tab() {
    use crate::app::state::ShellSnapshot;
    use crate::features::browser::BrowserOpenMode;
    use crate::features::browser::SavedBrowserTab;

    let saved = SavedBrowserTab {
        id: "browser-1".into(),
        url: "http://127.0.0.1:3080/?token=stale".into(),
        title: "DSH".into(),
        center_tab_id: Some("center-1".into()),
        active: true,
    };
    let mut snapshot: ShellSnapshot = AppState::new(None, None).shell.snapshot();
    snapshot.center_tabs = vec![CenterTab {
        id: "center-1".into(),
        kind: CenterTabKind::Browser,
        ref_id: Some("browser-1".into()),
    }];
    snapshot.center_active_tab_id = Some("center-1".into());
    snapshot.browser_saved_tabs = vec![saved];
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    let effects = update(
        &mut state,
        Action::BootstrapLoaded(crate::app::state::BootstrapData {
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
                wizard: adlo_protocol::WizardState::default(),
            },
            ui_state: adlo_protocol::UiState {
                revision: 1,
                shell: Some(serde_json::to_value(snapshot).unwrap()),
                ..adlo_protocol::UiState::default()
            },
        }),
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::DshResolveAuthUrl { url, .. } if url.contains("3080")
        )),
        "saved DSH tab refreshes its token instead of opening a stale URL: {effects:?}"
    );
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::BrowserCreateTab { .. })),
        "tab creation waits for the fresh authenticated URL"
    );
    assert!(state.browser.restore_active.is_some());
    let effects = update(
        &mut state,
        Action::BrowserAuthUrlResolved(
            "http://127.0.0.1:3080/?token=fresh".into(),
            BrowserOpenMode::Current,
            None,
        ),
    );
    let (request, center) = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserCreateTab {
                request,
                center_tab_id,
            } => Some((request.clone(), center_tab_id.clone())),
            _ => None,
        })
        .expect("fresh auth URL creates the restored tab");
    assert_eq!(
        request.url.as_deref(),
        Some("http://127.0.0.1:3080/?token=fresh")
    );
    assert_eq!(center.as_deref(), Some("center-1"));
    let effects = update(
        &mut state,
        Action::BrowserTabCreated {
            tab: tab_fixture("browser-9", "http://127.0.0.1:3080/?token=fresh", "DSH"),
            center_tab_id: center,
        },
    );
    assert!(!state.browser.browser_restoring());
    assert!(state.browser.restore_active.is_none());
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
}
