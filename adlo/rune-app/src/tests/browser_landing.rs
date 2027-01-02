use super::support::*;
use crate::app::scenes;
use crate::app::state::{AppState, CenterTab, CenterTabKind, ToolId};
use crate::app::update::{Action, Effect, update};
use crate::features::browser::landing::{self, LocalAuthOpener};
use crate::features::browser::{BrowserUiState, is_new_tab_url};
use adlo_protocol::{
    BrowserBackgroundConfig, BrowserBackgroundFit, BrowserBackgroundMode, BrowserLandingSettings,
    BrowserLocalPort, BrowserPortDetails, BrowserPortProcess, BrowserPortScanEntry,
    BrowserPortScanResponse, BrowserShortcut, BrowserState, BrowserTab,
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

fn browser_connected_state(tabs: Vec<BrowserTab>, active: Option<&str>) -> AppState {
    let mut state = shell_state(Some("http://127.0.0.1:1"));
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

fn landing_visible_state() -> AppState {
    let mut state = browser_connected_state(
        vec![tab_fixture("browser-1", "about:blank", "")],
        Some("browser-1"),
    );
    state.shell.active_tool = ToolId::Browser;
    state
}

fn take_state(rt: &mut rune::Runtime<AppState>) -> AppState {
    std::mem::replace(&mut rt.state, AppState::new(None, None))
}

fn element_text(rt: &rune::Runtime<AppState>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .and_then(|element| element.text)
        .unwrap_or_default()
}

fn shortcut(id: &str, name: &str, url: &str, order: i64) -> BrowserShortcut {
    BrowserShortcut {
        id: id.into(),
        name: name.into(),
        url: url.into(),
        icon: None,
        sort_order: order,
        created_at: order,
    }
}

fn local_port(id: &str, port: u16, order: i64) -> BrowserLocalPort {
    BrowserLocalPort {
        id: id.into(),
        host: "localhost".into(),
        port,
        label: None,
        is_auto_discovered: false,
        healthy: true,
        last_alive_at: 1,
        sort_order: order,
    }
}

fn png_bytes() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(2, 1, image::Rgba([255, 0, 0, 255]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    bytes
}

#[test]
fn r5b_new_tab_detection_and_shortcut_dialog_validation() {
    for url in [
        "",
        "about:blank",
        "about:newtab",
        "adlo://newtab",
        "ABOUT:BLANK",
    ] {
        assert!(is_new_tab_url(url), "{url} should be a new-tab URL");
    }
    for url in ["https://example.test", "about:blankx", "adlo://other"] {
        assert!(!is_new_tab_url(url), "{url} should not be a new-tab URL");
    }

    let mut state = landing_visible_state();
    let effects = update(&mut state, Action::BrowserShortcutDialogOpenAdd);
    assert!(effects.is_empty());
    assert!(state.browser.shortcut_dialog.open);
    assert!(!state.browser.shortcut_dialog.is_editing());

    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "browser-newtab",
        "browser-new-tab-landing",
        "browser-shortcut-grid",
        "browser-shortcut-add",
        "browser-shortcuts-empty",
        "browser-port-refresh",
        "browser-port-add",
        "browser-bg-settings",
        "browser-shortcut-dialog",
        "browser-shortcut-name",
        "browser-shortcut-url",
        "browser-shortcut-dialog-submit",
        "browser-shortcut-dialog-cancel",
    ] {
        assert!(rt.find(key).is_some(), "missing landing key {key}");
    }
    let mut state = take_state(&mut rt);
    state.browser.shortcut_dialog.name = rune::TextEdit::new("Docs");
    state.browser.shortcut_dialog.url = rune::TextEdit::new("");
    let effects = update(&mut state, Action::BrowserShortcutDialogSubmit);
    assert!(effects.is_empty());
    assert!(state.browser.shortcut_dialog.error.is_some());
    assert!(state.browser.landing.shortcuts.is_empty());

    state.browser.shortcut_dialog.url = rune::TextEdit::new("ftp://example.test");
    let effects = update(&mut state, Action::BrowserShortcutDialogSubmit);
    assert!(effects.is_empty());
    assert!(state.browser.shortcut_dialog.error.is_some());
    assert!(state.browser.landing.shortcuts.is_empty());

    state.browser.shortcut_dialog.url = rune::TextEdit::new("example.com");
    let effects = update(&mut state, Action::BrowserShortcutDialogSubmit);
    assert!(!state.browser.shortcut_dialog.open);
    assert_eq!(state.browser.landing.shortcuts.len(), 1);
    let added = state.browser.landing.shortcuts[0].clone();
    assert_eq!(added.id, "shortcut-1");
    assert_eq!(added.name, "Docs");
    assert_eq!(added.url, "https://example.com");
    assert_eq!(added.sort_order, 1);
    let persisted = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui.browser.clone()),
            _ => None,
        })
        .expect("shortcut add persists UI state");
    assert_eq!(persisted.shortcuts.len(), 1);
    assert_eq!(persisted.shortcuts[0].url, "https://example.com");

    update(
        &mut state,
        Action::BrowserShortcutDialogOpenEdit("shortcut-1".into()),
    );
    assert!(state.browser.shortcut_dialog.open);
    assert_eq!(state.browser.shortcut_dialog.name.text, "Docs");
    assert_eq!(
        state.browser.shortcut_dialog.url.text,
        "https://example.com"
    );
    state.browser.shortcut_dialog.name = rune::TextEdit::new("Docs 2");
    state.browser.shortcut_dialog.url = rune::TextEdit::new("http://localhost:3000/app");
    let effects = update(&mut state, Action::BrowserShortcutDialogSubmit);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    let updated = state.browser.shortcut("shortcut-1").unwrap();
    assert_eq!(updated.name, "Docs 2");
    assert_eq!(updated.url, "http://localhost:3000/app");

    update(&mut state, Action::BrowserShortcutDialogOpenAdd);
    state.browser.shortcut_dialog.name = rune::TextEdit::new("Rust");
    state.browser.shortcut_dialog.url = rune::TextEdit::new("rust-lang.org");
    update(&mut state, Action::BrowserShortcutDialogSubmit);
    assert_eq!(state.browser.landing.shortcuts.len(), 2);
    let effects = update(
        &mut state,
        Action::BrowserShortcutMove {
            id: "shortcut-2".into(),
            offset: -1,
        },
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    let ordered = state.browser.sorted_shortcuts();
    assert_eq!(
        ordered
            .iter()
            .map(|shortcut| shortcut.id.as_str())
            .collect::<Vec<_>>(),
        vec!["shortcut-2", "shortcut-1"]
    );
    assert_eq!(
        ordered
            .iter()
            .map(|shortcut| shortcut.sort_order)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    let effects = update(
        &mut state,
        Action::BrowserShortcutDelete("shortcut-1".into()),
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert_eq!(state.browser.landing.shortcuts.len(), 1);
    assert_eq!(state.browser.landing.shortcuts[0].id, "shortcut-2");

    // Persisted UI state round-trips and sanitizes invalid entries on restore.
    let effects = update(&mut state, Action::PersistShell);
    let mut ui = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui.clone()),
            _ => None,
        })
        .expect("persist shell emits ui state");
    assert_eq!(ui.browser.shortcuts.len(), 1);
    ui.browser
        .shortcuts
        .push(shortcut("", "Bad", "https://bad.test", 3));
    ui.browser.local_ports.push(local_port("p0", 0, 1));
    ui.browser.configured_ports.push(0);
    let (restored, _) = restore_ui_state_with_effects(ui);
    assert_eq!(restored.browser.landing.shortcuts.len(), 1);
    assert_eq!(restored.browser.landing.shortcuts[0].id, "shortcut-2");
    assert!(restored.browser.landing.local_ports.is_empty());
    assert!(!restored.browser.landing.configured_ports.contains(&0));
}

#[test]
fn r5b_shortcut_open_and_center_effects() {
    let mut state = browser_connected_state(
        vec![tab_fixture("browser-1", "about:blank", "")],
        Some("browser-1"),
    );
    landing::add_shortcut(&mut state.browser.landing, "Rust", "rust-lang.org").unwrap();
    let effects = update(
        &mut state,
        Action::BrowserOpenShortcut {
            id: "shortcut-1".into(),
            center: false,
            tab_id: Some("browser-1".into()),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserNavigate { tab_id, url }]
            if tab_id == "browser-1" && url == "https://rust-lang.org"
    ));
    assert_eq!(state.browser.address_synced_url, "https://rust-lang.org");

    // "Show in center" converts the active launcher and creates the real tab
    // with the shortcut URL.
    let mut state = browser_connected_state(
        vec![tab_fixture("browser-1", "about:blank", "")],
        Some("browser-1"),
    );
    landing::add_shortcut(&mut state.browser.landing, "Rust", "rust-lang.org").unwrap();
    let effects = update(
        &mut state,
        Action::BrowserOpenShortcut {
            id: "shortcut-1".into(),
            center: true,
            tab_id: None,
        },
    );
    assert_eq!(state.shell.center_tabs[0].kind, CenterTabKind::Browser);
    assert_eq!(
        state.shell.center_active_tab_id.as_deref(),
        Some("center-1")
    );
    let create = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserCreateTab {
                request,
                center_tab_id,
            } => Some((request.clone(), center_tab_id.clone())),
            _ => None,
        })
        .expect("center shortcut opens a center browser tab");
    assert_eq!(create.0.url.as_deref(), Some("https://rust-lang.org"));
    assert_eq!(create.1.as_deref(), Some("center-1"));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );

    // Existing center browser tab navigates in place.
    let mut state = browser_connected_state(
        vec![tab_fixture("browser-1", "about:blank", "")],
        Some("browser-1"),
    );
    state.shell.center_tabs = vec![CenterTab {
        id: "center-1".into(),
        kind: CenterTabKind::Browser,
        ref_id: Some("browser-1".into()),
    }];
    state.shell.center_active_tab_id = Some("center-1".into());
    landing::add_shortcut(&mut state.browser.landing, "Rust", "rust-lang.org").unwrap();
    let effects = update(
        &mut state,
        Action::BrowserOpenShortcut {
            id: "shortcut-1".into(),
            center: true,
            tab_id: None,
        },
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::BrowserNavigate { tab_id, url }
                if tab_id == "browser-1" && url == "https://rust-lang.org"
        )),
        "existing center browser tab must navigate: {effects:?}"
    );
    let effects = update(
        &mut state,
        Action::BrowserOpenInCenter {
            url: "https://center.test/".into(),
        },
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserNavigate { tab_id, url }
            if tab_id == "browser-1" && url == "https://center.test/"
    )));
}

#[test]
fn r5b_manual_port_validation_add_rename_remove_and_scan_effects() {
    let mut state = browser_connected_state(
        vec![tab_fixture("browser-1", "about:blank", "")],
        Some("browser-1"),
    );
    update(&mut state, Action::BrowserManualPortDialogOpen);
    assert!(state.browser.manual_port_dialog.open);
    for invalid in ["", "abc", "0", "65536", "-1", "12.5"] {
        state.browser.manual_port_dialog.port = rune::TextEdit::new(invalid);
        let effects = update(&mut state, Action::BrowserManualPortDialogSubmit);
        assert!(
            effects.is_empty(),
            "invalid port {invalid} must not emit effects"
        );
        assert!(
            state.browser.manual_port_dialog.error.is_some(),
            "invalid port {invalid} must show an error"
        );
        assert!(state.browser.landing.local_ports.is_empty());
    }
    state.browser.manual_port_dialog.port = rune::TextEdit::new("3000");
    state.browser.manual_port_dialog.label = rune::TextEdit::new(" API ");
    let effects = update(&mut state, Action::BrowserManualPortDialogSubmit);
    assert!(!state.browser.manual_port_dialog.open);
    assert_eq!(state.browser.landing.local_ports.len(), 1);
    let port = state.browser.landing.local_ports[0].clone();
    assert_eq!(port.id, "localport-1");
    assert_eq!(port.host, "localhost");
    assert_eq!(port.port, 3000);
    assert_eq!(port.label.as_deref(), Some("API"));
    assert!(!port.is_auto_discovered);
    assert!(!port.healthy);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    let scan = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserPortScan { ports, generation } => Some((ports.clone(), *generation)),
            _ => None,
        })
        .expect("adding a manual port triggers a real scan request");
    assert!(scan.0.contains(&3000));
    assert!(scan.0.contains(&8080));
    assert!(state.browser.port_scanning);
    assert_eq!(state.browser.port_scan_pending, Some(scan.1));

    update(&mut state, Action::BrowserManualPortDialogOpen);
    state.browser.manual_port_dialog.port = rune::TextEdit::new("3000");
    let effects = update(&mut state, Action::BrowserManualPortDialogSubmit);
    assert!(effects.is_empty());
    assert!(state.browser.manual_port_dialog.error.is_some());
    assert_eq!(state.browser.landing.local_ports.len(), 1);

    update(
        &mut state,
        Action::BrowserPortRenameOpen("localport-1".into()),
    );
    state.browser.port_rename.as_mut().unwrap().label = rune::TextEdit::new(" Dev ");
    let effects = update(&mut state, Action::BrowserPortRenameSubmit);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert_eq!(
        state.browser.landing.local_ports[0].label.as_deref(),
        Some("Dev")
    );
    assert!(state.browser.port_rename.is_none());

    let effects = update(&mut state, Action::BrowserPortRemove("localport-1".into()));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert!(state.browser.landing.local_ports.is_empty());
}

#[test]
fn r5b_port_scan_results_update_health_merge_and_render_states() {
    let mut state = landing_visible_state();
    let mut manual = local_port("localport-1", 4000, 1);
    manual.label = Some("API".into());
    state.browser.landing.local_ports = vec![manual, local_port("localport-2", 3000, 2)];
    state.browser.landing.local_ports[1].healthy = false;

    let effects = update(&mut state, Action::BrowserPortScan);
    let generation = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserPortScan { ports, generation } => {
                assert!(ports.contains(&4000));
                assert!(ports.contains(&3000));
                Some(*generation)
            }
            _ => None,
        })
        .expect("refresh requests a real port scan");
    assert!(state.browser.port_scanning);

    // Stale responses from an older generation are ignored.
    assert!(
        update(
            &mut state,
            Action::BrowserPortScanLoaded {
                generation: generation + 5,
                response: BrowserPortScanResponse::default(),
            }
        )
        .is_empty()
    );
    assert!(state.browser.port_scanning);

    let response = BrowserPortScanResponse {
        ports: vec![
            BrowserPortScanEntry {
                port: 3000,
                is_open: true,
                healthy: true,
                response_time_ms: 2,
                host: "localhost".into(),
                protocol: "TCP".into(),
                local_address: "127.0.0.1:3000".into(),
                processes: vec![BrowserPortProcess {
                    pid: 123,
                    name: "node.exe".into(),
                    command: String::new(),
                }],
                process_error: None,
            },
            BrowserPortScanEntry {
                port: 4000,
                is_open: false,
                healthy: false,
                response_time_ms: 1,
                host: "localhost".into(),
                protocol: "TCP".into(),
                local_address: "127.0.0.1:4000".into(),
                processes: Vec::new(),
                process_error: None,
            },
            BrowserPortScanEntry {
                port: 5173,
                is_open: true,
                healthy: true,
                response_time_ms: 1,
                host: "localhost".into(),
                protocol: "TCP".into(),
                local_address: "127.0.0.1:5173".into(),
                processes: Vec::new(),
                process_error: None,
            },
        ],
    };
    let effects = update(
        &mut state,
        Action::BrowserPortScanLoaded {
            generation,
            response,
        },
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert!(!state.browser.port_scanning);
    assert!(state.browser.port_scan_error.is_none());
    assert_eq!(state.browser.landing.local_ports.len(), 3);
    let by_port = |port: u16| {
        state
            .browser
            .landing
            .local_ports
            .iter()
            .find(|entry| entry.port == port)
            .cloned()
            .unwrap()
    };
    assert!(by_port(3000).healthy);
    assert!(!by_port(4000).healthy);
    let discovered = by_port(5173);
    assert!(discovered.is_auto_discovered);
    assert!(discovered.healthy);
    assert_eq!(discovered.host, "localhost");
    let cached = state.browser.port_details.get(&3000).unwrap();
    assert_eq!(cached.processes.len(), 1);
    assert_eq!(cached.processes[0].pid, 123);
    assert_eq!(cached.local_address, "127.0.0.1:3000");
    assert!(!state.browser.port_details.get(&4000).unwrap().is_open);

    let mut rt = runtime(state, 1280.0, 800.0);
    let language = rt.state.language;
    for key in [
        "browser-port-3000",
        "browser-port-4000",
        "browser-port-5173",
        "browser-port-status-3000",
        "browser-port-status-4000",
        "browser-port-endpoint-3000",
        "browser-port-process-3000",
        "browser-port-copy-pid-3000",
        "browser-port-open-3000",
        "browser-port-open-center-3000",
        "browser-port-details-3000",
        "browser-port-remove-4000",
    ] {
        assert!(rt.find(key).is_some(), "missing port key {key}");
    }
    assert_eq!(
        element_text(&rt, "browser-port-status-3000"),
        crate::i18n::t(language, "browser.portHealthy")
    );
    assert_eq!(
        element_text(&rt, "browser-port-status-4000"),
        crate::i18n::t(language, "browser.portClosed")
    );
    let process_text = element_text(&rt, "browser-port-process-3000");
    assert!(
        process_text.contains("node.exe") && process_text.contains("123"),
        "process line lost: {process_text}"
    );

    let mut state = take_state(&mut rt);
    let effects = update(&mut state, Action::BrowserPortScan);
    let generation = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserPortScan { generation, .. } => Some(*generation),
            _ => None,
        })
        .unwrap();
    update(
        &mut state,
        Action::BrowserPortScanFailed {
            generation,
            message: "scan exploded".into(),
        },
    );
    assert_eq!(
        state.browser.port_scan_error.as_deref(),
        Some("scan exploded")
    );
    assert!(!state.browser.port_scanning);
    let rt = runtime(state, 1280.0, 800.0);
    let error_text = element_text(&rt, "browser-port-error");
    assert!(
        error_text.contains("scan exploded"),
        "error lost: {error_text}"
    );
}

#[test]
fn r5b_copy_pid_details_and_open_local_port_effects() {
    let mut state = browser_connected_state(
        vec![tab_fixture("browser-1", "about:blank", "")],
        Some("browser-1"),
    );
    landing::add_manual_port(&mut state.browser.landing, "3000", "API").unwrap();
    state.browser.port_details.insert(
        3000,
        BrowserPortDetails {
            port: 3000,
            is_open: true,
            protocol: "TCP".into(),
            local_address: "127.0.0.1:3000".into(),
            processes: vec![
                BrowserPortProcess {
                    pid: 123,
                    name: "node.exe".into(),
                    command: String::new(),
                },
                BrowserPortProcess {
                    pid: 456,
                    name: "node.exe".into(),
                    command: String::new(),
                },
            ],
            process_error: None,
        },
    );
    let effects = update(&mut state, Action::BrowserCopyPortPid(3000));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserCopyText { text }] if text == "123\n456"
    ));

    state.browser.port_details.insert(
        4000,
        BrowserPortDetails {
            port: 4000,
            is_open: true,
            protocol: "TCP".into(),
            local_address: "127.0.0.1:4000".into(),
            processes: Vec::new(),
            process_error: None,
        },
    );
    let toasts = state.toasts.len();
    assert!(update(&mut state, Action::BrowserCopyPortPid(4000)).is_empty());
    assert!(state.toasts.len() > toasts);

    state.browser.port_details.insert(
        4500,
        BrowserPortDetails {
            port: 4500,
            is_open: true,
            protocol: "TCP".into(),
            local_address: "127.0.0.1:4500".into(),
            processes: Vec::new(),
            process_error: Some("netstat failed".into()),
        },
    );
    assert!(update(&mut state, Action::BrowserCopyPortPid(4500)).is_empty());

    // Missing details are fetched first, then the copy effect is emitted.
    let effects = update(&mut state, Action::BrowserCopyPortPid(5000));
    let generation = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserPortDetails { port, generation } if *port == 5000 => Some(*generation),
            _ => None,
        })
        .expect("copy PID fetches port details when not cached");
    assert!(
        state
            .browser
            .port_details_pending
            .as_ref()
            .is_some_and(|pending| { pending.port == 5000 && pending.copy_pid })
    );
    let effects = update(
        &mut state,
        Action::BrowserPortDetailsLoaded {
            port: 5000,
            generation,
            details: BrowserPortDetails {
                port: 5000,
                is_open: true,
                protocol: "TCP".into(),
                local_address: "127.0.0.1:5000".into(),
                processes: vec![BrowserPortProcess {
                    pid: 999,
                    name: "python.exe".into(),
                    command: String::new(),
                }],
                process_error: None,
            },
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserCopyText { text }] if text == "999"
    ));

    // Details dialog request/response/failure guards.
    let effects = update(&mut state, Action::BrowserPortDetailsOpen(3000));
    let generation = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserPortDetails { port, generation } if *port == 3000 => Some(*generation),
            _ => None,
        })
        .unwrap();
    assert_eq!(state.browser.port_details_open, Some(3000));
    let stale = update(
        &mut state,
        Action::BrowserPortDetailsLoaded {
            port: 3000,
            generation: generation + 1,
            details: BrowserPortDetails::default(),
        },
    );
    assert!(stale.is_empty());
    let existing_details = state.browser.port_details.get(&3000).unwrap().clone();
    update(
        &mut state,
        Action::BrowserPortDetailsLoaded {
            port: 3000,
            generation,
            details: existing_details,
        },
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "browser-port-details-dialog",
        "browser-port-details-port",
        "browser-port-details-status",
        "browser-port-details-protocol",
        "browser-port-details-local-address",
        "browser-port-details-processes",
        "browser-port-details-process-123",
        "browser-port-details-close",
    ] {
        assert!(rt.find(key).is_some(), "missing details key {key}");
    }
    assert_eq!(
        element_text(&rt, "browser-port-details-local-address"),
        "127.0.0.1:3000"
    );
    let mut state = take_state(&mut rt);
    let effects = update(&mut state, Action::BrowserPortDetailsOpen(6000));
    let generation = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserPortDetails { port, generation } if *port == 6000 => Some(*generation),
            _ => None,
        })
        .unwrap();
    update(
        &mut state,
        Action::BrowserPortDetailsFailed {
            port: 6000,
            generation,
            message: "details failed".into(),
        },
    );
    let mut rt = runtime(state, 1280.0, 800.0);
    let error_text = element_text(&rt, "browser-port-details-error");
    assert!(
        error_text.contains("details failed"),
        "error lost: {error_text}"
    );
    let mut state = take_state(&mut rt);
    update(&mut state, Action::BrowserPortDetailsClose);

    // Open local URL in current/center browser.
    let effects = update(
        &mut state,
        Action::BrowserOpenLocalPort {
            port: 3000,
            center: false,
            tab_id: Some("browser-1".into()),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserNavigate { tab_id, url }]
            if tab_id == "browser-1" && url == "http://localhost:3000"
    ));
    let effects = update(
        &mut state,
        Action::BrowserOpenLocalPort {
            port: 3000,
            center: true,
            tab_id: None,
        },
    );
    let created = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserCreateTab {
                request,
                center_tab_id,
            } => Some((request.url.clone(), center_tab_id.clone())),
            _ => None,
        })
        .expect("center open creates a center browser tab");
    assert_eq!(created.0.as_deref(), Some("http://localhost:3000"));
    assert_eq!(created.1.as_deref(), Some("center-1"));
    assert_eq!(state.shell.center_tabs[0].kind, CenterTabKind::Browser);

    let mut state = browser_connected_state(
        vec![tab_fixture("browser-1", "about:blank", "")],
        Some("browser-1"),
    );
    landing::add_manual_port(&mut state.browser.landing, "3000", "API").unwrap();
    state.shell.center_tabs = vec![CenterTab {
        id: "center-1".into(),
        kind: CenterTabKind::Browser,
        ref_id: Some("browser-1".into()),
    }];
    state.shell.center_active_tab_id = Some("center-1".into());
    let effects = update(
        &mut state,
        Action::BrowserOpenLocalPort {
            port: 3000,
            center: true,
            tab_id: None,
        },
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserNavigate { tab_id, url }
            if tab_id == "browser-1" && url == "http://localhost:3000"
    )));

    assert_eq!(
        landing::classify_local_auth_url("http://127.0.0.1:3080/"),
        Some(LocalAuthOpener::Dsh)
    );
    assert_eq!(
        landing::classify_local_auth_url("http://localhost:3080/app"),
        Some(LocalAuthOpener::Dsh)
    );
    assert_eq!(
        landing::classify_local_auth_url("http://127.0.0.1:3080/api/x"),
        None
    );
    assert_eq!(
        landing::classify_local_auth_url("https://example.test:3080/"),
        None
    );
    assert_eq!(
        landing::classify_local_auth_url("http://127.0.0.1:3000/"),
        None
    );
}

#[test]
fn r5b_background_pick_fit_adjust_clear_render_and_restore() {
    let mut state = landing_visible_state();
    update(&mut state, Action::BrowserBackgroundDialogOpen);
    assert!(state.browser.background_dialog_open);
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "browser-bg-dialog",
        "browser-bg-pick",
        "browser-bg-clear",
        "browser-bg-fit",
        "browser-bg-fit-cover",
        "browser-bg-fit-contain",
        "browser-bg-fit-repeat",
        "browser-bg-scale-down",
        "browser-bg-scale-up",
        "browser-bg-scale-value",
        "browser-bg-offset-left",
        "browser-bg-offset-right",
        "browser-bg-offset-up",
        "browser-bg-offset-down",
        "browser-bg-adjust-reset",
        "browser-bg-close",
    ] {
        assert!(
            rt.find(key).is_some(),
            "missing background dialog key {key}"
        );
    }
    let mut state = take_state(&mut rt);
    let effects = update(
        &mut state,
        Action::BrowserBackgroundPicked {
            path: "C:\\wallpapers\\night.png".into(),
        },
    );
    let (path, generation) = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserBackgroundLoad { path, generation } => Some((path.clone(), *generation)),
            _ => None,
        })
        .expect("picking a background loads the local image");
    assert_eq!(path, "C:\\wallpapers\\night.png");
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    let config = &state.browser.landing.background;
    assert_eq!(config.mode, BrowserBackgroundMode::Image);
    assert_eq!(config.fit, BrowserBackgroundFit::Cover);
    assert_eq!(config.asset_path.as_deref(), Some(path.as_str()));
    assert_eq!(config.file_name.as_deref(), Some("night.png"));
    assert!(state.browser.background_loading);

    // Stale load results are ignored.
    update(
        &mut state,
        Action::BrowserBackgroundLoaded {
            path: path.clone(),
            generation: generation + 1,
            bytes: png_bytes(),
        },
    );
    assert!(state.browser.background_pixels.is_none());
    assert!(state.browser.background_loading);

    update(
        &mut state,
        Action::BrowserBackgroundLoaded {
            path: path.clone(),
            generation,
            bytes: png_bytes(),
        },
    );
    assert!(!state.browser.background_loading);
    assert!(state.browser.background_error.is_none());
    assert_eq!(
        state.browser.background_loaded_path.as_deref(),
        Some(path.as_str())
    );
    let pixels = state
        .browser
        .background_pixels
        .as_ref()
        .expect("decoded pixels");
    assert_eq!(pixels.size(), (2, 1));
    assert_eq!(pixels.rgba(), vec![255, 0, 0, 255, 255, 0, 0, 255]);

    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("browser-bg").is_some());
    assert!(rt.find("browser-bg-image").is_some());
    let mut state = take_state(&mut rt);

    for fit in [
        BrowserBackgroundFit::Contain,
        BrowserBackgroundFit::Repeat,
        BrowserBackgroundFit::Cover,
    ] {
        let effects = update(&mut state, Action::BrowserBackgroundSetFit(fit));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::PersistUiState(_)))
        );
        assert_eq!(state.browser.landing.background.fit, fit);
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("browser-bg-image").is_some());
        state = take_state(&mut rt);
    }

    update(&mut state, Action::BrowserBackgroundScale { delta: 0.1 });
    let scale = state
        .browser
        .landing
        .background
        .adjust
        .as_ref()
        .unwrap()
        .scale;
    assert!((scale - 1.1).abs() < 0.001);
    update(&mut state, Action::BrowserBackgroundScale { delta: 100.0 });
    assert_eq!(
        state
            .browser
            .landing
            .background
            .adjust
            .as_ref()
            .unwrap()
            .scale,
        5.0
    );
    update(
        &mut state,
        Action::BrowserBackgroundOffset { dx: 5.0, dy: -5.0 },
    );
    let adjust = state.browser.landing.background.adjust.clone().unwrap();
    assert_eq!((adjust.offset_x, adjust.offset_y), (5.0, -5.0));
    update(
        &mut state,
        Action::BrowserBackgroundOffset {
            dx: 1000.0,
            dy: -1000.0,
        },
    );
    let adjust = state.browser.landing.background.adjust.clone().unwrap();
    assert_eq!((adjust.offset_x, adjust.offset_y), (50.0, -50.0));
    update(&mut state, Action::BrowserBackgroundResetAdjust);
    let adjust = state.browser.landing.background.adjust.clone().unwrap();
    assert_eq!(
        (adjust.scale, adjust.offset_x, adjust.offset_y),
        (1.0, 0.0, 0.0)
    );

    // Persist and restore: bootstrap re-requests the image decode effect.
    let effects = update(&mut state, Action::PersistShell);
    let ui = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui.clone()),
            _ => None,
        })
        .expect("background config persists");
    assert_eq!(
        ui.browser.background.asset_path.as_deref(),
        Some(path.as_str())
    );
    let (mut restored, effects) = restore_ui_state_with_effects(ui);
    assert_eq!(
        restored.browser.landing.background.asset_path.as_deref(),
        Some(path.as_str())
    );
    let restore_generation = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserBackgroundLoad {
                path: effect_path,
                generation,
            } if effect_path == &path => Some(*generation),
            _ => None,
        })
        .expect("bootstrap restores and re-reads the persisted background image");
    update(
        &mut restored,
        Action::BrowserBackgroundLoaded {
            path: path.clone(),
            generation: restore_generation,
            bytes: png_bytes(),
        },
    );
    assert_eq!(
        restored
            .browser
            .background_pixels
            .as_ref()
            .map(|p| p.size()),
        Some((2, 1))
    );

    // Clearing removes config, pixels and error state.
    let mut state = restored;
    let effects = update(&mut state, Action::BrowserBackgroundClear);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert_eq!(
        state.browser.landing.background.mode,
        BrowserBackgroundMode::Default
    );
    assert_eq!(
        state.browser.landing.background.fit,
        BrowserBackgroundFit::Cover
    );
    assert!(state.browser.landing.background.asset_path.is_none());
    assert!(state.browser.background_pixels.is_none());
    assert!(state.browser.background_error.is_none());
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("browser-bg-image").is_none());

    // Invalid image bytes produce a truthful error and never fake pixels.
    let mut state = take_state(&mut rt);
    let effects = update(
        &mut state,
        Action::BrowserBackgroundPicked {
            path: "C:\\wallpapers\\broken.png".into(),
        },
    );
    let generation = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserBackgroundLoad { generation, .. } => Some(*generation),
            _ => None,
        })
        .unwrap();
    update(
        &mut state,
        Action::BrowserBackgroundLoaded {
            path: "C:\\wallpapers\\broken.png".into(),
            generation,
            bytes: b"not an image".to_vec(),
        },
    );
    assert!(state.browser.background_pixels.is_none());
    assert!(state.browser.background_error.is_some());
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
    state.shell.active_tool = ToolId::Browser;
    update(&mut state, Action::BrowserBackgroundDialogOpen);
    let ro = runtime(state, 1280.0, 800.0);
    assert!(ro.find("browser-bg-image").is_none());
    assert!(ro.find("browser-bg-error").is_some());
    assert!(ro.find("browser-landing-bg-error").is_some());

    // Unsafe persisted settings are filtered before use.
    let mut filtered = BrowserUiState::default();
    filtered.apply_landing_settings(BrowserLandingSettings {
        shortcuts: vec![
            shortcut("ok", "Docs", "https://example.test", 0),
            shortcut("bad", "Bad", "javascript:alert(1)", 1),
        ],
        local_ports: vec![local_port("p0", 0, 0), local_port("p1", 3000, 1)],
        background: BrowserBackgroundConfig {
            mode: BrowserBackgroundMode::Video,
            fit: BrowserBackgroundFit::Repeat,
            ..BrowserBackgroundConfig::default()
        },
        configured_ports: vec![0, 3000, 3000],
    });
    assert_eq!(filtered.landing.shortcuts.len(), 1);
    assert_eq!(filtered.landing.local_ports.len(), 1);
    assert_eq!(filtered.landing.configured_ports, vec![3000]);
    assert_eq!(filtered.landing.background.fit, BrowserBackgroundFit::Cover);
}

#[test]
fn r5b_center_browser_landing_uses_center_prefix_and_toolbar_stays_above() {
    let mut state = browser_connected_state(
        vec![tab_fixture("browser-1", "about:blank", "")],
        Some("browser-1"),
    );
    state.shell.active_tool = ToolId::Files;
    state.shell.center_tabs = vec![CenterTab {
        id: "center-1".into(),
        kind: CenterTabKind::Browser,
        ref_id: Some("browser-1".into()),
    }];
    state.shell.center_active_tab_id = Some("center-1".into());
    let rt = runtime(state, 1280.0, 800.0);
    for key in [
        "center-browser-toolbar",
        "center-browser-address",
        "center-browser-newtab",
        "center-browser-shortcut-add",
        "center-browser-port-refresh",
        "center-browser-port-add",
        "center-browser-bg-settings",
    ] {
        assert!(rt.find(key).is_some(), "missing center landing key {key}");
    }
    assert!(rt.find("center-browser-frame").is_none());
    assert!(rt.find("browser-newtab").is_none());
}
