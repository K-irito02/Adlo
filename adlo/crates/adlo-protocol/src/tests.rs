use super::*;

#[test]
fn download_source_dtos_use_camel_case_and_defaults() {
    let config = DownloadSourceConfig::default();
    assert_eq!(config.npm_registry, "https://registry.npmjs.org");
    assert_eq!(config.source_mode, DownloadSourceMode::Auto);
    assert_eq!(config.version_source, HarnessSourceMode::Auto);
    assert!(!config.opencode_isolated_session_db);
    let value = serde_json::to_value(&config).unwrap();
    assert_eq!(value["npmRegistry"], "https://registry.npmjs.org");
    assert_eq!(value["sourceMode"], "auto");
    assert_eq!(value["proxy"]["mode"], "auto");
    assert_eq!(value["opencodeIsolatedSessionDb"], false);
    let parsed: DownloadSourceConfig =
        serde_json::from_value(serde_json::json!({"npmRegistry": "http://127.0.0.1:1"})).unwrap();
    assert_eq!(parsed.npm_registry, "http://127.0.0.1:1");
    assert_eq!(parsed.proxy.mode, ProxyMode::Auto);
}

#[test]
fn source_test_result_uses_camel_case_fields() {
    let result = SourceTestResult {
        reachable: false,
        latency_ms: None,
        error: Some("boom".into()),
        error_kind: Some(SourceProbeErrorKind::ProxyUnreachable),
        proxy: Some("http://127.0.0.1:1".into()),
        http_status: Some(503),
    };
    let value = serde_json::to_value(&result).unwrap();
    assert_eq!(value["errorKind"], "proxy_unreachable");
    assert_eq!(value["httpStatus"], 503);
    assert!(value.get("latencyMs").is_some());
}

#[test]
fn harness_dtos_roundtrip_with_defaults() {
    let status: HarnessVersionStatus =
        serde_json::from_value(serde_json::json!({"hasUpdate": true})).unwrap();
    assert!(status.has_update);
    assert!(status.installed.is_empty());
    let task: HarnessVersionTask =
        serde_json::from_value(serde_json::json!({"kind": "dsh-install"})).unwrap();
    assert_eq!(task.phase, HarnessTaskPhase::Preparing);
    let snapshot = HarnessSettingsSnapshot::default();
    assert!(snapshot.source_status.is_none());
    assert_eq!(
        serde_json::to_value(HarnessSourceMode::Host).unwrap(),
        "host"
    );
}

#[test]
fn event_envelope_has_protocol_version_and_type_name() {
    let event = EventEnvelope::new("server.status", serde_json::json!({"ok": true}));
    let value = serde_json::to_value(&event).unwrap();
    assert_eq!(value["protocolVersion"], 1);
    assert_eq!(value["type"], "server.status");
    assert!(value.get("requestId").is_none());
    let back: EventEnvelope = serde_json::from_value(value).unwrap();
    assert_eq!(back.protocol_version, PROTOCOL_VERSION);
}

#[test]
fn error_codes_map_to_expected_http_statuses() {
    assert_eq!(ErrorCode::InvalidRequest.http_status(), 400);
    assert_eq!(ErrorCode::NotFound.http_status(), 404);
    assert_eq!(ErrorCode::Internal.http_status(), 500);
    assert_eq!(ErrorCode::Unavailable.http_status(), 503);
    assert_eq!(ErrorCode::TaskConflict.http_status(), 409);
    assert_eq!(
        serde_json::to_string(&ErrorCode::InvalidDependency).unwrap(),
        "\"invalid_dependency\""
    );
}

#[test]
fn plugin_dtos_round_trip_camel_case_and_keep_status_strings() {
    let summary = PluginSummary {
        id: "dev.example.demo".into(),
        name: "Demo".into(),
        version: "1.0.0".into(),
        description: None,
        author: Some("Adlo".into()),
        status: PluginStatus::Stopped,
        capabilities: vec!["panel.ui".into(), "plugin.storage".into()],
        grants: vec!["plugin.storage".into()],
        consented: true,
        origins: vec!["https://example.com/*".into()],
        category: None,
        panel_entry: Some("panel/index.html".into()),
        icon: Some("assets/icon.png".into()),
        source_path: "E:/src/demo".into(),
        installed_path: "E:/data/plugins/dev.example.demo".into(),
        builtin: false,
        tombstone: false,
        installed_at: "1".into(),
        error: None,
    };
    let value = serde_json::to_value(&summary).unwrap();
    assert_eq!(value["status"], "stopped");
    assert_eq!(value["sourcePath"], "E:/src/demo");
    assert_eq!(value["installedPath"], "E:/data/plugins/dev.example.demo");
    assert_eq!(value["panelEntry"], "panel/index.html");
    assert_eq!(value["consented"], true);
    assert!(value.get("description").is_some());
    let back: PluginSummary = serde_json::from_value(value).unwrap();
    assert_eq!(back, summary);
    assert_eq!(PluginStatus::parse("enabled"), Some(PluginStatus::Enabled));
    assert_eq!(PluginStatus::parse("bogus"), None);
    assert_eq!(PluginStatus::Disabled.as_str(), "disabled");

    // Older/minimal peer payloads may omit optional fields.
    let minimal: PluginSummary = serde_json::from_value(serde_json::json!({
        "id": "dev.example.min",
        "name": "Min",
        "version": "1.0.0",
        "status": "disabled"
    }))
    .unwrap();
    assert!(!minimal.consented);
    assert!(minimal.capabilities.is_empty());
    assert!(!minimal.tombstone);

    let import: PluginImportRequest =
        serde_json::from_value(serde_json::json!({"sourcePath": "E:/src"})).unwrap();
    assert_eq!(import.source_path, "E:/src");
    let status_req: PluginStatusRequest =
        serde_json::from_value(serde_json::json!({"id": "a.b.c", "status": "enabled"})).unwrap();
    assert_eq!(status_req.status, PluginStatus::Enabled);
    let grants: PluginGrantsRequest =
        serde_json::from_value(serde_json::json!({"id": "a.b.c", "grants": ["panel.ui"]})).unwrap();
    assert_eq!(grants.grants, ["panel.ui"]);
    let asset: PluginAssetQuery = serde_json::from_value(serde_json::json!({
        "id": "dev.example.min",
        "path": "panel/index.html"
    }))
    .unwrap();
    assert_eq!(asset.path, "panel/index.html");
}

#[test]
fn ui_state_plugins_section_is_defaults_compatible_and_round_trips() {
    let legacy: UiState = serde_json::from_value(serde_json::json!({
        "revision": 3,
        "shell": {"leftCollapsed": true}
    }))
    .unwrap();
    assert_eq!(legacy.revision, 3);
    assert!(legacy.plugins.is_none());
    assert_eq!(UiState::default(), UiState::default());

    let state = UiState {
        revision: 4,
        shell: None,
        browser: Default::default(),
        plugins: Some(serde_json::json!({
            "navigatorMode": "search",
            "categories": [{"id": "cat-1", "name": "Work", "parent": null}]
        })),
    };
    let value = serde_json::to_value(&state).unwrap();
    assert_eq!(value["plugins"]["navigatorMode"], "search");
    let back: UiState = serde_json::from_value(value).unwrap();
    assert_eq!(back, state);
}

#[test]
fn preferences_defaults_cover_exactly_the_six_dependencies() {
    let prefs = Preferences::default();
    assert_eq!(prefs.theme_mode, ThemeMode::System);
    assert_eq!(prefs.language, LanguagePreference::System);
    assert_eq!(prefs.env_sources.len(), 6);
    for key in ENV_DEP_KEYS {
        assert_eq!(prefs.env_sources[key], SourceMode::Auto);
    }
    let removed = ["web", "view2"].concat();
    assert!(!prefs.env_sources.contains_key(&removed));
    assert_eq!(prefs.log_level, LogLevel::Info);
    assert_eq!(prefs.terminal_log_mode, LogMode::Overwrite);
    assert_eq!(prefs.debug_log_mode, LogMode::Overwrite);
    assert_eq!(prefs.max_concurrent_workspaces, 6);
    assert_eq!(prefs.link_open_method, LinkOpenMethod::Middle);
    assert!(!prefs.agent_link_intercept);
    assert_eq!(prefs.browser_inactive_tab_suspend_ms, 900_000);
    assert!(prefs.keybinds.is_empty());
    assert_eq!(prefs.fonts, FontPreferences::default());
    assert_eq!(
        LanguagePreference::System.resolve(Language::EnUs),
        Language::EnUs
    );
    assert_eq!(
        LanguagePreference::ZhCn.resolve(Language::EnUs),
        Language::ZhCn
    );
}

#[test]
fn language_and_source_mode_round_trip_on_the_wire() {
    let prefs = Preferences {
        theme_mode: ThemeMode::Dark,
        language: LanguagePreference::EnUs,
        ..Preferences::default()
    };
    let value = serde_json::to_value(&prefs).unwrap();
    assert_eq!(value["language"], "en-US");
    assert_eq!(value["themeMode"], "dark");
    assert_eq!(value["envSources"]["cef"], "auto");
    assert_eq!(value["logLevel"], "info");
    assert_eq!(value["terminalLogMode"], "overwrite");
    assert_eq!(value["maxConcurrentWorkspaces"], 6);
    assert_eq!(value["linkOpenMethod"], "middle");
    assert_eq!(value["fonts"]["uiFont"], "");
    assert_eq!(SourceMode::parse("custom"), Some(SourceMode::Custom));
    assert_eq!(SourceMode::parse("chocolate"), None);
    assert_eq!(Language::parse("en-US"), Some(Language::EnUs));
    assert_eq!(Language::parse("fr-FR"), None);
    assert_eq!(
        LanguagePreference::parse("system"),
        Some(LanguagePreference::System)
    );
    assert_eq!(
        LanguagePreference::parse("zh-CN"),
        Some(LanguagePreference::ZhCn)
    );
}

#[test]
fn legacy_preferences_without_new_fields_load_with_defaults() {
    let legacy = serde_json::json!({
        "themeMode": "light",
        "language": "zh-CN",
        "envSources": {"node": "system"}
    });
    let prefs: Preferences = serde_json::from_value(legacy).unwrap();
    assert_eq!(prefs.theme_mode, ThemeMode::Light);
    assert_eq!(prefs.language, LanguagePreference::ZhCn);
    assert_eq!(prefs.env_sources["node"], SourceMode::System);
    assert_eq!(prefs.log_level, LogLevel::Info);
    assert_eq!(prefs.keybinds.len(), 0);
    assert_eq!(prefs.max_concurrent_workspaces, 6);
    assert_eq!(prefs.workspace_priority_ids.len(), 0);
    assert!(PreferencesPatch::default().is_empty());
    assert!(
        !PreferencesPatch {
            max_concurrent_workspaces: Some(8),
            ..PreferencesPatch::default()
        }
        .is_empty()
    );
}

#[test]
fn r8b_preferences_storage_and_default_browser_dtos_round_trip() {
    let mut prefs = Preferences::default();
    assert!(prefs.browser_share_profile);
    assert_eq!(
        prefs.browser_default_open_location,
        BrowserDefaultOpenLocation::Center
    );
    assert!(!prefs.browser_suspend_whitelist_enabled);
    assert!(prefs.browser_suspend_whitelist.is_empty());
    assert_eq!(prefs.download_mode, BrowserDownloadMode::Auto);
    assert_eq!(prefs.download_default_dir, None);
    assert!(!prefs.migrate_tracked_on_change);
    prefs
        .browser_suspend_whitelist
        .push("https://example.com".into());
    prefs.download_default_dir = Some("C:/downloads".into());
    prefs.migrate_tracked_on_change = true;
    let value = serde_json::to_value(&prefs).unwrap();
    assert_eq!(value["browserShareProfile"], true);
    assert_eq!(value["browserDefaultOpenLocation"], "center");
    assert_eq!(value["browserSuspendWhitelist"][0], "https://example.com");
    assert_eq!(value["downloadMode"], "auto");
    assert_eq!(value["downloadDefaultDir"], "C:/downloads");
    assert_eq!(value["migrateTrackedOnChange"], true);
    let back: Preferences = serde_json::from_value(value).unwrap();
    assert_eq!(back, prefs);
    let legacy: Preferences =
        serde_json::from_value(serde_json::json!({"themeMode": "dark"})).unwrap();
    assert!(legacy.browser_share_profile);
    assert_eq!(legacy.browser_inactive_tab_suspend_ms, 900_000);

    assert_eq!(
        normalize_origin("https://Docs.Example.com:443/a?b=1"),
        Some("https://docs.example.com".into())
    );
    assert_eq!(
        normalize_origin("http://127.0.0.1:3080"),
        Some("http://127.0.0.1:3080".into())
    );
    assert_eq!(normalize_origin("ftp://example.com"), None);
    assert_eq!(normalize_origin("https://"), None);
    assert_eq!(normalize_origin("https://user@example.com"), None);
    assert_eq!(
        normalize_origin_list(&[
            "https://a.example.com/x".into(),
            "https://a.example.com".into(),
            "bad".into()
        ]),
        vec!["https://a.example.com"]
    );
    let dir = std::env::temp_dir().join("adlo-protocol-downloads");
    assert_eq!(
        normalize_download_dir(&dir.to_string_lossy()).unwrap(),
        Some(dir.to_string_lossy().into_owned())
    );
    assert_eq!(normalize_download_dir("   ").unwrap(), None);
    assert!(normalize_download_dir("relative/dir").is_err());

    let status = StorageStatus {
        mode: StorageMode::Unified,
        root: "E:/adlo".into(),
        default_root: "E:/adlo".into(),
        data_dir: "E:/adlo".into(),
        log_dir: "E:/adlo/logs".into(),
        read_only: true,
        categories: vec![StorageCategoryStatus {
            key: "clipboard".into(),
            path: "E:/adlo/clipboard".into(),
            exists: true,
            bytes: 12,
            file_count: 1,
            foreign_files: vec!["note.txt".into()],
            immutable: false,
        }],
        omitted_categories: vec![StorageOmittedCategory {
            key: "database".into(),
            reason: "not present".into(),
        }],
        tool_paths: vec![StorageToolPath {
            key: "node".into(),
            path: Some("C:/node/node.exe".into()),
            version: Some("24.22.1".into()),
            source: Some("host".into()),
            detected: true,
        }],
    };
    let wire = serde_json::to_value(&status).unwrap();
    assert_eq!(wire["mode"], "unified");
    assert_eq!(wire["readOnly"], true);
    assert_eq!(wire["categories"][0]["fileCount"], 1);
    assert_eq!(wire["categories"][0]["foreignFiles"][0], "note.txt");
    assert_eq!(wire["omittedCategories"][0]["key"], "database");
    assert_eq!(wire["toolPaths"][0]["detected"], true);
    let back: StorageStatus = serde_json::from_value(wire).unwrap();
    assert_eq!(back, status);

    let browser = DefaultBrowserStatus {
        supported: true,
        is_default: false,
        http_default: true,
        https_default: false,
        html_default: false,
    };
    let wire = serde_json::to_value(&browser).unwrap();
    assert_eq!(wire["httpDefault"], true);
    assert_eq!(wire["isDefault"], false);
    assert_eq!(
        DefaultBrowserStatus::unsupported(),
        DefaultBrowserStatus {
            supported: false,
            is_default: false,
            http_default: false,
            https_default: false,
            html_default: false,
        }
    );
}

#[test]
fn app_info_wire_shape_has_no_fake_shell_fields() {
    let info = AppInfo {
        app_name: "Adlo".into(),
        version: "0.1.0".into(),
        runtime: AppRuntimeInfo {
            shell: "native-wasm".into(),
            os: "windows".into(),
            arch: "x86_64".into(),
            log_dir: "logs".into(),
        },
        data_dir: "data".into(),
        current_workspace: None,
        preferences: Preferences::default(),
    };
    let value = serde_json::to_value(&info).unwrap();
    assert_eq!(value["appName"], "Adlo");
    assert_eq!(value["runtime"]["shell"], "native-wasm");
    assert!(value["runtime"].get("tauriVersion").is_none());
    assert!(value["runtime"].get("webviewVersion").is_none());
    assert_eq!(value["dataDir"], "data");
    assert!(value["preferences"]["logLevel"].is_string());
}

#[test]
fn old_terminal_snapshot_json_defaults_new_mode_and_event_fields() {
    let legacy = serde_json::json!({
        "sessionId": "s1",
        "revision": 3,
        "running": true,
        "exitCode": null,
        "cols": 80,
        "rows": 24,
        "lines": ["hello"],
        "cursorRow": 0,
        "cursorCol": 5
    });
    let snapshot: TerminalSnapshot = serde_json::from_value(legacy).unwrap();
    assert_eq!(snapshot.session_id, "s1");
    assert!(snapshot.cursor_visible);
    assert_eq!(snapshot.cursor_style, TerminalCursorStyle::Block);
    assert!(snapshot.title.is_empty());
    assert!(snapshot.cwd.is_empty());
    assert!(!snapshot.bracketed_paste);
    assert!(!snapshot.focus_reporting);
    assert!(!snapshot.mouse_tracking);
    assert_eq!(snapshot.mouse_shape, None);
    assert!(!snapshot.application_cursor);
    assert!(!snapshot.alternate_screen);
    assert!(!snapshot.synchronized_output);
    assert!(!snapshot.win32_input);
    assert!(snapshot.hyperlinks.is_empty());
    assert!(snapshot.scrollback_hyperlinks.is_empty());
    assert_eq!(snapshot.foreground_color, None);
    assert_eq!(snapshot.event_seq, 0);
}

#[test]
fn terminal_key_paste_mouse_and_event_dtos_round_trip_camel_case() {
    let key: TerminalKeyRequest = serde_json::from_value(serde_json::json!({
        "sessionId": "s1",
        "key": "a",
        "mods": ["ctrl", "alt"],
        "text": "a"
    }))
    .unwrap();
    assert_eq!(key.session_id, "s1");
    assert_eq!(key.action, TerminalKeyAction::Press);
    assert_eq!(key.modifiers, vec!["ctrl", "alt"]);
    let encoded = serde_json::to_value(&key).unwrap();
    assert_eq!(encoded["sessionId"], "s1");
    assert_eq!(encoded["modifiers"][0], "ctrl");

    let paste: TerminalPasteRequest = serde_json::from_value(serde_json::json!({
        "sessionId": "s1",
        "text": "hello"
    }))
    .unwrap();
    assert_eq!(paste.bracketed, None);

    let mouse: TerminalMouseRequest = serde_json::from_value(serde_json::json!({
        "sessionId": "s1",
        "action": "motion",
        "button": "left",
        "mods": ["ctrl"],
        "col": 4,
        "row": 2,
        "geometry": {"cellWidth": 8.0, "cellHeight": 16.0}
    }))
    .unwrap();
    assert_eq!(mouse.action, TerminalMouseAction::Motion);
    assert_eq!(mouse.button, Some(TerminalMouseButton::Left));
    assert_eq!(mouse.geometry.unwrap().cell_width, 8.0);

    let record = TerminalEventRecord {
        seq: 7,
        event: TerminalEvent::Clipboard {
            selection: "c".into(),
            text: "aGVsbG8=".into(),
        },
    };
    let value = serde_json::to_value(&record).unwrap();
    assert_eq!(value["seq"], 7);
    assert_eq!(value["kind"], "clipboard");
    assert_eq!(value["selection"], "c");
    let back: TerminalEventRecord = serde_json::from_value(value).unwrap();
    assert_eq!(back, record);

    let bell = serde_json::to_value(TerminalEventRecord {
        seq: 1,
        event: TerminalEvent::Bell,
    })
    .unwrap();
    assert_eq!(bell["kind"], "bell");
    assert_eq!(bell["seq"], 1);
}

#[test]
fn browser_dtos_round_trip_camel_case_with_defaults() {
    let tab: BrowserTab = serde_json::from_value(serde_json::json!({
        "id": "browser-1",
        "url": "https://example.test"
    }))
    .unwrap();
    assert_eq!(tab.id, "browser-1");
    assert_eq!(tab.engine_id, None);
    assert_eq!(tab.scale, 1.0);
    assert!(!tab.loading);
    assert!(!tab.can_go_back);

    let value = serde_json::to_value(BrowserTab {
        id: "browser-1".into(),
        engine_id: Some(7),
        url: "https://example.test".into(),
        title: "Example".into(),
        loading: true,
        can_go_back: true,
        can_go_forward: false,
        width_pt: 800.0,
        height_pt: 600.0,
        scale: 1.25,
        favicon: None,
    })
    .unwrap();
    assert_eq!(value["id"], "browser-1");
    assert_eq!(value["engineId"], 7);
    assert_eq!(value["canGoBack"], true);
    assert_eq!(value["canGoForward"], false);
    assert_eq!(value["widthPt"], 800.0);
    assert_eq!(value["heightPt"], 600.0);
    assert_eq!(value["scale"], 1.25);
    assert!(value.get("favicon").is_none());

    let with_favicon = serde_json::to_value(BrowserTab {
        favicon: Some("data:image/png;base64,AAAA".into()),
        ..BrowserTab::default()
    })
    .unwrap();
    assert_eq!(with_favicon["favicon"], "data:image/png;base64,AAAA");
    let parsed: BrowserTab = serde_json::from_value(serde_json::json!({
        "id": "browser-2",
        "favicon": "data:image/png;base64,BBBB"
    }))
    .unwrap();
    assert_eq!(
        parsed.favicon.as_deref(),
        Some("data:image/png;base64,BBBB")
    );

    let state: BrowserState = serde_json::from_value(serde_json::json!({
        "connected": false,
        "error": "CEF unavailable",
        "tabs": []
    }))
    .unwrap();
    assert!(!state.connected);
    assert_eq!(state.error.as_deref(), Some("CEF unavailable"));
    assert_eq!(state.engine_version, None);
    assert_eq!(state.active_tab_id, None);

    let create: BrowserCreateTabRequest = serde_json::from_value(serde_json::json!({
        "url": "https://example.test",
        "widthPt": 1024.0,
        "heightPt": 768.0,
        "scale": 2.0
    }))
    .unwrap();
    assert_eq!(create.width_pt, Some(1024.0));
    assert_eq!(create.scale, Some(2.0));

    let resize: BrowserResizeRequest = serde_json::from_value(serde_json::json!({
        "tabId": "browser-1",
        "widthPt": 640.0,
        "heightPt": 480.0,
        "scale": 1.0
    }))
    .unwrap();
    assert_eq!(resize.tab_id, "browser-1");
    assert_eq!(resize.scale, Some(1.0));

    let frame_query: BrowserFrameQuery = serde_json::from_value(serde_json::json!({
        "tabId": "browser-1",
        "frameId": 3
    }))
    .unwrap();
    assert_eq!(frame_query.frame_id, Some(3));

    let meta = BrowserFrameMeta {
        tab_id: "browser-1".into(),
        frame_id: 3,
        width: 800,
        height: 600,
    };
    let meta_value = serde_json::to_value(&meta).unwrap();
    assert_eq!(meta_value["tabId"], "browser-1");
    assert_eq!(meta_value["frameId"], 3);
    assert!(meta_value.get("rgba").is_none());

    let closed = serde_json::to_value(BrowserTabClosed {
        tab_id: "browser-1".into(),
    })
    .unwrap();
    assert_eq!(closed["tabId"], "browser-1");

    let pointer: BrowserPointerInput = serde_json::from_value(serde_json::json!({
        "tabId": "browser-1",
        "action": "down",
        "x": 12.5,
        "y": 20.0,
        "button": "right",
        "modifiers": { "ctrl": true, "shift": false, "alt": true, "super": true },
        "clickCount": 2
    }))
    .unwrap();
    assert_eq!(pointer.action, BrowserPointerAction::Down);
    assert_eq!(pointer.button, BrowserPointerButton::Right);
    assert_eq!(pointer.click_count, 2);
    assert!(pointer.modifiers.ctrl && pointer.modifiers.alt && pointer.modifiers.super_key);
    assert!(!pointer.modifiers.shift);
    let pointer_default: BrowserPointerInput =
        serde_json::from_value(serde_json::json!({ "tabId": "browser-1" })).unwrap();
    assert_eq!(pointer_default.action, BrowserPointerAction::Move);
    assert_eq!(pointer_default.button, BrowserPointerButton::Left);
    assert_eq!(pointer_default.click_count, 1);
    let pointer_value = serde_json::to_value(BrowserPointerInput {
        tab_id: "browser-1".into(),
        action: BrowserPointerAction::Up,
        x: 1.0,
        y: 2.0,
        button: BrowserPointerButton::Middle,
        modifiers: BrowserModifiers {
            super_key: true,
            ..BrowserModifiers::default()
        },
        click_count: 3,
    })
    .unwrap();
    assert_eq!(pointer_value["tabId"], "browser-1");
    assert_eq!(pointer_value["action"], "up");
    assert_eq!(pointer_value["button"], "middle");
    assert_eq!(pointer_value["modifiers"]["super"], true);
    assert_eq!(pointer_value["clickCount"], 3);

    let wheel: BrowserWheelInput = serde_json::from_value(serde_json::json!({
        "tabId": "browser-1",
        "x": 10.0,
        "y": 12.0,
        "deltaX": -4.0,
        "deltaY": 24.0,
        "modifiers": { "alt": true }
    }))
    .unwrap();
    assert_eq!(wheel.delta_x, -4.0);
    assert_eq!(wheel.delta_y, 24.0);
    assert!(wheel.modifiers.alt);

    let key: BrowserKeyInput = serde_json::from_value(serde_json::json!({
        "tabId": "browser-1",
        "action": "press",
        "key": "a",
        "text": "A",
        "modifiers": { "shift": true },
        "repeat": true
    }))
    .unwrap();
    assert_eq!(key.action, BrowserKeyAction::Press);
    assert_eq!(key.text.as_deref(), Some("A"));
    assert!(key.repeat);
    let char_key: BrowserKeyInput = serde_json::from_value(serde_json::json!({
        "tabId": "browser-1",
        "action": "char",
        "text": "x"
    }))
    .unwrap();
    assert_eq!(char_key.action, BrowserKeyAction::Text);
    let key_value = serde_json::to_value(BrowserKeyInput {
        tab_id: "browser-1".into(),
        action: BrowserKeyAction::Release,
        key: "enter".into(),
        text: None,
        modifiers: BrowserModifiers::default(),
        repeat: false,
    })
    .unwrap();
    assert_eq!(key_value["action"], "release");
    assert!(key_value.get("text").is_none());

    let ime: BrowserImeInput = serde_json::from_value(serde_json::json!({
        "tabId": "browser-1",
        "action": "update",
        "text": "ni"
    }))
    .unwrap();
    assert_eq!(ime.action, BrowserImeAction::Update);
    assert_eq!(ime.text, "ni");
    assert_eq!(
        serde_json::to_value(BrowserImeInput {
            tab_id: "browser-1".into(),
            action: BrowserImeAction::Cancel,
            text: String::new(),
        })
        .unwrap()["action"],
        "cancel"
    );

    let focus: BrowserFocusInput =
        serde_json::from_value(serde_json::json!({ "tabId": "browser-1" })).unwrap();
    assert!(focus.focused, "older focus requests default to focused");
    let blur: BrowserFocusInput = serde_json::from_value(serde_json::json!({
        "tabId": "browser-1",
        "focused": false
    }))
    .unwrap();
    assert!(!blur.focused);
    assert_eq!(
        serde_json::to_value(BrowserFocusInput {
            tab_id: "browser-1".into(),
            focused: false,
        })
        .unwrap()["focused"],
        false
    );
}

#[test]
fn browser_download_dtos_round_trip_camel_case_with_defaults() {
    let record = BrowserDownloadRecord {
        id: "file_1".into(),
        tab_id: Some("browser-1".into()),
        url: "https://example.test/a.bin".into(),
        filename: "a.bin".into(),
        path: "C:/Downloads/a.bin".into(),
        received_bytes: 4,
        total_bytes: Some(8),
        state: BrowserDownloadState::InProgress,
        started_at: 100,
        completed_at: None,
        error: None,
        can_resume: true,
        paused: false,
        from_default_path: true,
        file_exists: true,
        mime_type: Some("application/octet-stream".into()),
        etag: Some("etag-1".into()),
        last_modified: None,
    };
    let value = serde_json::to_value(&record).unwrap();
    assert_eq!(value["id"], "file_1");
    assert_eq!(value["tabId"], "browser-1");
    assert_eq!(value["receivedBytes"], 4);
    assert_eq!(value["totalBytes"], 8);
    assert_eq!(value["state"], "inProgress");
    assert_eq!(value["startedAt"], 100);
    assert_eq!(value["canResume"], true);
    assert_eq!(value["paused"], false);
    assert_eq!(value["fromDefaultPath"], true);
    assert_eq!(value["fileExists"], true);
    assert_eq!(value["mimeType"], "application/octet-stream");
    assert_eq!(value["etag"], "etag-1");
    assert!(value.get("completedAt").is_none());
    assert!(value.get("error").is_none());
    assert!(value.get("lastModified").is_none());
    assert_eq!(
        serde_json::from_value::<BrowserDownloadRecord>(value).unwrap(),
        record
    );

    for (wire, state) in [
        ("inProgress", BrowserDownloadState::InProgress),
        ("completed", BrowserDownloadState::Completed),
        ("failed", BrowserDownloadState::Failed),
        ("paused", BrowserDownloadState::Paused),
        ("canceled", BrowserDownloadState::Canceled),
    ] {
        let parsed: BrowserDownloadState = serde_json::from_value(serde_json::json!(wire)).unwrap();
        assert_eq!(parsed, state, "{wire}");
        assert_eq!(serde_json::to_value(state).unwrap(), wire);
    }

    let settings: BrowserDownloadSettings = serde_json::from_value(serde_json::json!({
        "defaultDir": "C:/Downloads"
    }))
    .unwrap();
    assert_eq!(settings.mode, BrowserDownloadMode::Auto);
    assert_eq!(settings.default_dir, "C:/Downloads");
    assert!(!settings.migrate_tracked_on_change);
    let value = serde_json::to_value(BrowserDownloadSettings {
        mode: BrowserDownloadMode::Ask,
        default_dir: "C:/Downloads".into(),
        migrate_tracked_on_change: true,
    })
    .unwrap();
    assert_eq!(value["mode"], "ask");
    assert_eq!(value["defaultDir"], "C:/Downloads");
    assert_eq!(value["migrateTrackedOnChange"], true);

    let request: BrowserDownloadSettingsRequest = serde_json::from_value(
        serde_json::json!({"mode": "ask", "defaultDir": "D:/dl", "migrateTrackedOnChange": true}),
    )
    .unwrap();
    assert_eq!(request.mode, Some(BrowserDownloadMode::Ask));
    assert_eq!(request.default_dir.as_deref(), Some("D:/dl"));
    assert_eq!(request.migrate_tracked_on_change, Some(true));

    let id_request: BrowserDownloadRequest =
        serde_json::from_value(serde_json::json!({"id": "file_1"})).unwrap();
    assert_eq!(id_request.id, "file_1");

    let redownload: BrowserDownloadRedownloadRequest =
        serde_json::from_value(serde_json::json!({"id": "file_1", "tabId": "browser-1"})).unwrap();
    assert_eq!(redownload.id, "file_1");
    assert_eq!(redownload.tab_id.as_deref(), Some("browser-1"));

    let changed = serde_json::to_value(BrowserDownloadsChanged {
        downloads: vec![record],
    })
    .unwrap();
    assert_eq!(changed["downloads"][0]["id"], "file_1");
}

#[test]
fn browser_landing_dtos_round_trip_and_sanitize_invalid_entries() {
    let shortcut = BrowserShortcut {
        id: "shortcut-1".into(),
        name: "Docs".into(),
        url: "https://example.test/docs".into(),
        icon: None,
        sort_order: 1,
        created_at: 10,
    };
    let value = serde_json::to_value(&shortcut).unwrap();
    assert_eq!(value["sortOrder"], 1);
    assert_eq!(value["createdAt"], 10);
    assert!(value.get("icon").is_none());
    assert_eq!(
        serde_json::from_value::<BrowserShortcut>(value).unwrap(),
        shortcut
    );

    let background = BrowserBackgroundConfig {
        mode: BrowserBackgroundMode::Image,
        fit: BrowserBackgroundFit::Repeat,
        asset_path: Some("C:/bg.png".into()),
        file_name: Some("bg.png".into()),
        adjust: Some(BrowserBackgroundAdjust::default()),
        ..BrowserBackgroundConfig::default()
    };
    let value = serde_json::to_value(&background).unwrap();
    assert_eq!(value["mode"], "image");
    assert_eq!(value["fit"], "repeat");
    assert_eq!(value["assetPath"], "C:/bg.png");
    assert_eq!(value["adjust"]["scale"], 1.0);
    assert!(value.get("volume").is_none());
    assert_eq!(
        serde_json::from_value::<BrowserBackgroundConfig>(value).unwrap(),
        background
    );

    let defaults = BrowserLandingSettings::default();
    assert_eq!(defaults.configured_ports, BROWSER_DEFAULT_PORTS);
    assert_eq!(
        serde_json::from_value::<BrowserLandingSettings>(serde_json::json!({})).unwrap(),
        defaults
    );
    let ui: UiState = serde_json::from_value(serde_json::json!({
        "revision": 2,
        "shell": null
    }))
    .unwrap();
    assert_eq!(ui.browser, BrowserLandingSettings::default());

    let dirty = BrowserLandingSettings {
        shortcuts: vec![
            BrowserShortcut {
                id: " ok ".into(),
                name: " Docs ".into(),
                url: " https://example.test ".into(),
                icon: Some("  ".into()),
                sort_order: 2,
                created_at: 1,
            },
            BrowserShortcut {
                id: "ok".into(),
                name: "Duplicate".into(),
                url: "https://dup.test".into(),
                icon: None,
                sort_order: 3,
                created_at: 2,
            },
            BrowserShortcut {
                id: "bad-url".into(),
                name: "Bad".into(),
                url: "javascript:alert(1)".into(),
                icon: None,
                sort_order: 1,
                created_at: 3,
            },
            BrowserShortcut {
                id: "empty-name".into(),
                name: "   ".into(),
                url: "https://empty.test".into(),
                icon: None,
                sort_order: 0,
                created_at: 4,
            },
        ],
        local_ports: vec![
            BrowserLocalPort {
                id: "p1".into(),
                host: " localhost ".into(),
                port: 3000,
                label: Some(" API ".into()),
                is_auto_discovered: false,
                healthy: true,
                last_alive_at: 5,
                sort_order: 1,
            },
            BrowserLocalPort {
                id: "p2".into(),
                host: "".into(),
                port: 3001,
                label: None,
                is_auto_discovered: false,
                healthy: true,
                last_alive_at: 1,
                sort_order: 2,
            },
            BrowserLocalPort {
                id: "p3".into(),
                host: "localhost".into(),
                port: 0,
                label: None,
                is_auto_discovered: true,
                healthy: true,
                last_alive_at: 2,
                sort_order: 3,
            },
            BrowserLocalPort {
                id: "p1".into(),
                host: "127.0.0.1".into(),
                port: 4000,
                label: None,
                is_auto_discovered: false,
                healthy: false,
                last_alive_at: 3,
                sort_order: 4,
            },
            BrowserLocalPort {
                id: "p4".into(),
                host: "localhost".into(),
                port: 3000,
                label: None,
                is_auto_discovered: true,
                healthy: true,
                last_alive_at: 4,
                sort_order: 0,
            },
        ],
        background: BrowserBackgroundConfig {
            mode: BrowserBackgroundMode::Video,
            fit: BrowserBackgroundFit::Repeat,
            asset_path: Some("  ".into()),
            asset_id: Some(" id ".into()),
            file_name: Some(" clip.mp4 ".into()),
            volume: Some(4.0),
            muted: Some(true),
            adjust: Some(BrowserBackgroundAdjust {
                scale: 99.0,
                offset_x: -100.0,
                offset_y: 100.0,
            }),
        },
        configured_ports: vec![8080, 0, 3000, 8080, 3001],
    }
    .sanitized();
    assert_eq!(dirty.shortcuts.len(), 1);
    assert_eq!(dirty.shortcuts[0].id, "ok");
    assert_eq!(dirty.shortcuts[0].name, "Docs");
    assert_eq!(dirty.shortcuts[0].url, "https://example.test");
    assert_eq!(dirty.shortcuts[0].icon, None);
    assert_eq!(dirty.local_ports.len(), 1);
    assert_eq!(dirty.local_ports[0].host, "localhost");
    assert_eq!(dirty.local_ports[0].label.as_deref(), Some("API"));
    assert_eq!(dirty.configured_ports, vec![3000, 3001, 8080]);
    assert_eq!(dirty.background.mode, BrowserBackgroundMode::Video);
    assert_eq!(dirty.background.fit, BrowserBackgroundFit::Cover);
    assert_eq!(dirty.background.asset_path, None);
    assert_eq!(dirty.background.asset_id.as_deref(), Some("id"));
    assert_eq!(dirty.background.file_name.as_deref(), Some("clip.mp4"));
    assert_eq!(dirty.background.volume, Some(1.0));
    let adjust = dirty.background.adjust.unwrap();
    assert_eq!(adjust.scale, 5.0);
    assert_eq!(adjust.offset_x, -50.0);
    assert_eq!(adjust.offset_y, 50.0);
}

#[test]
fn browser_url_normalization_and_port_dtos_round_trip() {
    assert_eq!(
        normalize_browser_url(" example.com ").unwrap(),
        "https://example.com"
    );
    assert_eq!(
        normalize_browser_url("http://localhost:3000/app").unwrap(),
        "http://localhost:3000/app"
    );
    assert!(normalize_browser_url("").is_err());
    assert!(normalize_browser_url("has space.test").is_err());
    assert!(normalize_browser_url("ftp://example.com").is_err());
    assert!(normalize_browser_url("https://").is_err());
    assert!(normalize_browser_url("https:///path").is_err());

    let details = BrowserPortDetails {
        port: 3000,
        is_open: true,
        protocol: "TCP".into(),
        local_address: "127.0.0.1:3000".into(),
        processes: vec![BrowserPortProcess {
            pid: 42,
            name: "node.exe".into(),
            command: String::new(),
        }],
        process_error: None,
    };
    let value = serde_json::to_value(&details).unwrap();
    assert_eq!(value["isOpen"], true);
    assert_eq!(value["localAddress"], "127.0.0.1:3000");
    assert_eq!(value["processes"][0]["pid"], 42);
    assert!(value.get("processError").is_none());
    assert_eq!(
        serde_json::from_value::<BrowserPortDetails>(value.clone()).unwrap(),
        details
    );

    let scan = BrowserPortScanResponse {
        ports: vec![BrowserPortScanEntry {
            port: 3000,
            is_open: true,
            healthy: true,
            response_time_ms: 3,
            host: "localhost".into(),
            protocol: "TCP".into(),
            local_address: "127.0.0.1:3000".into(),
            processes: details.processes.clone(),
            process_error: None,
        }],
    };
    let value = serde_json::to_value(&scan).unwrap();
    assert_eq!(value["ports"][0]["responseTimeMs"], 3);
    assert_eq!(value["ports"][0]["healthy"], true);
    assert_eq!(value["ports"][0]["isOpen"], true);
    assert_eq!(
        serde_json::from_value::<BrowserPortScanResponse>(value).unwrap(),
        scan
    );
}

#[test]
fn terminal_snapshot_round_trips_new_fields_and_omits_empty_optional_data() {
    let mut snapshot = TerminalSnapshot {
        session_id: "s1".into(),
        title: "bash".into(),
        cwd: "/tmp".into(),
        bracketed_paste: true,
        focus_reporting: true,
        mouse_tracking: true,
        mouse_shape: Some("pointer".into()),
        application_cursor: true,
        alternate_screen: true,
        synchronized_output: true,
        win32_input: true,
        hyperlinks: vec![TerminalHyperlinkLine {
            runs: vec![TerminalHyperlinkRun {
                start: 0,
                length: 3,
                uri: "https://example.com".into(),
                id: Some("doc".into()),
            }],
        }],
        scrollback_hyperlinks: vec![TerminalHyperlinkLine::default()],
        foreground_color: Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 }),
        event_seq: 9,
        ..Default::default()
    };
    snapshot
        .palette
        .insert(1, TerminalColor::Indexed { index: 1 });
    let value = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(value["title"], "bash");
    assert_eq!(value["bracketedPaste"], true);
    assert_eq!(value["mouseTracking"], true);
    assert_eq!(value["mouseShape"], "pointer");
    assert_eq!(
        value["hyperlinks"][0]["runs"][0]["uri"],
        "https://example.com"
    );
    assert_eq!(value["eventSeq"], 9);
    let back: TerminalSnapshot = serde_json::from_value(value).unwrap();
    assert_eq!(back, snapshot);

    let empty = serde_json::to_value(TerminalSnapshot::default()).unwrap();
    assert!(empty.get("title").is_none());
    assert!(empty.get("hyperlinks").is_none());
    assert!(empty.get("mouseShape").is_none());
    assert_eq!(empty["bracketedPaste"], false);
}
#[test]
fn terminal_focus_request_and_extended_style_and_graphics_round_trip() {
    let focus: TerminalFocusRequest = serde_json::from_value(serde_json::json!({
        "sessionId": "s1",
        "focused": true
    }))
    .unwrap();
    assert_eq!(focus.session_id, "s1");
    assert!(focus.focused);
    let focus_value = serde_json::to_value(&focus).unwrap();
    assert_eq!(focus_value["sessionId"], "s1");
    assert_eq!(focus_value["focused"], true);

    // Older peers omit extended style fields; they default to off.
    let legacy_style: TerminalStyleRun = serde_json::from_value(serde_json::json!({
        "start": 0,
        "length": 3,
        "foreground": {"kind": "indexed", "index": 1},
        "bold": true
    }))
    .unwrap();
    assert!(!legacy_style.strikethrough);
    assert!(!legacy_style.overline);
    assert!(!legacy_style.invisible);
    assert!(!legacy_style.faint);
    assert!(!legacy_style.blink);
    assert_eq!(legacy_style.underline_style, TerminalUnderlineStyle::None);
    assert_eq!(legacy_style.underline_color, None);

    let legacy_line: TerminalStyledLine =
        serde_json::from_value(serde_json::json!({"runs": []})).unwrap();
    assert_eq!(legacy_line.width, 0);

    let style = TerminalStyleRun {
        start: 2,
        length: 4,
        foreground: Some(TerminalColor::Rgb { r: 1, g: 2, b: 3 }),
        background: Some(TerminalColor::Indexed { index: 4 }),
        bold: true,
        dim: true,
        faint: true,
        italic: true,
        underline: true,
        underline_style: TerminalUnderlineStyle::Curly,
        underline_color: Some(TerminalColor::Rgb { r: 9, g: 8, b: 7 }),
        blink: true,
        strikethrough: true,
        overline: true,
        invisible: true,
        inverse: true,
    };
    let line = TerminalStyledLine {
        runs: vec![style.clone()],
        width: 12,
    };
    let value = serde_json::to_value(&line).unwrap();
    assert_eq!(value["width"], 12);
    assert_eq!(value["runs"][0]["underlineStyle"], "curly");
    assert_eq!(value["runs"][0]["strikethrough"], true);
    let back: TerminalStyledLine = serde_json::from_value(value).unwrap();
    assert_eq!(back, line);
    assert_eq!(
        TerminalUnderlineStyle::from_sgr(3),
        TerminalUnderlineStyle::Curly
    );
    assert_eq!(
        TerminalUnderlineStyle::from_sgr(9),
        TerminalUnderlineStyle::None
    );
    assert_eq!(TerminalUnderlineStyle::Dashed.as_sgr(), 5);

    let placement = TerminalGraphicPlacement {
        id: 7,
        placement_id: 2,
        protocol: TerminalGraphicProtocol::Kitty,
        row: 1,
        col: 3,
        cols: 4,
        rows: 2,
        x: 5,
        y: 6,
        pixel_width: 16,
        pixel_height: 32,
        format: "png".into(),
    };
    let graphic = TerminalGraphic {
        placement: placement.clone(),
        payload_base64: "QUJD".into(),
        byte_len: 3,
    };
    let response = TerminalGraphicsResponse {
        graphics: vec![graphic.clone()],
        next_seq: 4,
    };
    let response_value = serde_json::to_value(&response).unwrap();
    assert_eq!(response_value["graphics"][0]["id"], 7);
    assert_eq!(response_value["graphics"][0]["payloadBase64"], "QUJD");
    assert_eq!(response_value["graphics"][0]["byteLen"], 3);
    assert_eq!(response_value["nextSeq"], 4);
    let response_back: TerminalGraphicsResponse = serde_json::from_value(response_value).unwrap();
    assert_eq!(response_back, response);

    let mut snapshot = TerminalSnapshot::default();
    snapshot.graphics.push(placement);
    let snapshot_value = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(snapshot_value["graphics"][0]["protocol"], "kitty");
    assert!(snapshot_value["graphics"][0].get("payloadBase64").is_none());
    let snapshot_back: TerminalSnapshot = serde_json::from_value(snapshot_value).unwrap();
    assert_eq!(snapshot_back, snapshot);

    let empty_snapshot = serde_json::to_value(TerminalSnapshot::default()).unwrap();
    assert!(empty_snapshot.get("graphics").is_none());
}
