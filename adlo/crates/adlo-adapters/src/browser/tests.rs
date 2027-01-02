#![allow(clippy::all)]
use super::*;
use adlo_protocol::{BrowserFrameQuery, SourceMode};
use serde_json::json;

#[cfg(unix)]
use std::os::unix::net::UnixListener;
#[cfg(windows)]
use uds_windows::UnixListener;

fn unique_socket_path(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    std::env::temp_dir().join(format!(
        "adlo-brs-{label}-{}-{nanos}.sock",
        std::process::id()
    ))
}

fn send_line(writer: &mut impl Write, value: &Value) {
    let line = wire::encode_line(value).unwrap();
    writer.write_all(line.as_bytes()).unwrap();
    writer.flush().unwrap();
}

struct FakeEngine {
    received: Arc<Mutex<Vec<Value>>>,
    handle: Option<thread::JoinHandle<()>>,
}

impl FakeEngine {
    fn spawn(socket: PathBuf, send_frame: bool) -> Self {
        let _ = fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).expect("bind fake engine socket");
        let received = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&received);
        let handle = thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let mut writer = stream.try_clone().expect("clone fake socket");
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                if line.trim().is_empty() {
                    continue;
                }
                let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
                    continue;
                };
                shared.lock().unwrap().push(value.clone());
                match value.get("type").and_then(Value::as_str) {
                    Some("hello") => send_line(
                        &mut writer,
                        &json!({
                            "type": "ready",
                            "chromium_major": 158,
                            "pid": 77,
                            "downloads": true,
                            "extensions": true,
                            "software_frames": true,
                            "cpu_shm_version": 0
                        }),
                    ),
                    Some("open_tab") => {
                        let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                        let url = value["url"].as_str().unwrap_or("");
                        send_line(
                            &mut writer,
                            &json!({
                                "type": "tab_update",
                                "tab": {
                                    "tab_id": tab_id,
                                    "url": url,
                                    "title": "Start",
                                    "loading": false,
                                    "can_go_back": false,
                                    "can_go_forward": false,
                                    "zoom": 1.0,
                                    "cursor": "default"
                                }
                            }),
                        );
                        if send_frame {
                            send_line(
                                &mut writer,
                                &json!({
                                    "type": "cpu_frame",
                                    "tab_id": tab_id,
                                    "frame_id": 7,
                                    "width": 1,
                                    "height": 1,
                                    "bgra_b64": "ECAw/w=="
                                }),
                            );
                        }
                    }
                    Some("copy_selection") => {
                        let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                        send_line(
                            &mut writer,
                            &json!({
                                "type": "copied_text",
                                "tab_id": tab_id,
                                "text": "hello from page"
                            }),
                        );
                    }
                    Some("navigate") => {
                        let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                        let url = value["url"].as_str().unwrap_or("");
                        send_line(
                            &mut writer,
                            &json!({
                                "type": "tab_update",
                                "tab": {
                                    "tab_id": tab_id,
                                    "url": url,
                                    "title": "Navigated",
                                    "loading": false,
                                    "can_go_back": true,
                                    "can_go_forward": false,
                                    "zoom": 1.0,
                                    "cursor": "default"
                                }
                            }),
                        );
                    }
                    Some("close_tab") => {
                        let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                        send_line(
                            &mut writer,
                            &json!({ "type": "tab_closed", "tab_id": tab_id }),
                        );
                    }
                    Some("shutdown") => break,
                    _ => {}
                }
            }
        });
        Self {
            received,
            handle: Some(handle),
        }
    }

    fn received_types(&self) -> Vec<String> {
        self.received
            .lock()
            .unwrap()
            .iter()
            .filter_map(|value| {
                value
                    .get("type")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .collect()
    }

    fn join(mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn wait_until(mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if predicate() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("condition was not satisfied before timeout");
}

fn runtime_config(temp: &tempfile::TempDir, socket: &Path) -> BrowserRuntimeConfig {
    BrowserRuntimeConfig::new(temp.path().join("data"))
        .with_socket_path(socket)
        .with_timeouts(Duration::from_secs(2), Duration::from_millis(10))
}

#[test]
fn runtime_connects_to_fake_engine_maps_tabs_frames_and_actions() {
    let temp = tempfile::tempdir().unwrap();
    let socket = unique_socket_path("fake");
    let engine = FakeEngine::spawn(socket.clone(), true);
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink_events = Arc::clone(&events);
    let runtime = BrowserRuntime::new(runtime_config(&temp, &socket));
    runtime.set_event_sink(move |event| {
        sink_events.lock().unwrap().push(event);
    });

    let state = runtime.ensure_started(|| {
        Ok(BrowserLaunch::Connect {
            socket_path: socket.clone(),
        })
    });
    assert!(state.connected, "state: {state:?}");
    assert_eq!(state.error, None);
    assert!(
        state
            .engine_version
            .as_deref()
            .is_some_and(|version| version.contains("158"))
    );
    assert!(engine.received_types().iter().any(|kind| kind == "hello"));
    let hello = engine
        .received
        .lock()
        .unwrap()
        .iter()
        .find(|value| value["type"] == "hello")
        .cloned()
        .unwrap();
    assert_eq!(hello["software_frames"], true);

    let tab = runtime
        .create_tab(&BrowserCreateTabRequest {
            url: Some("https://start.test".into()),
            width_pt: Some(800.0),
            height_pt: Some(600.0),
            scale: Some(1.0),
        })
        .unwrap();
    assert_eq!(tab.id, "browser-1");
    assert_eq!(tab.engine_id, Some(1));
    assert_eq!(tab.url, "https://start.test");
    assert_eq!(runtime.state().active_tab_id.as_deref(), Some("browser-1"));

    wait_until(|| {
        runtime
            .state()
            .tabs
            .first()
            .is_some_and(|tab| tab.title == "Start")
    });
    wait_until(|| runtime.frame("browser-1", Some(7)).is_some());
    let frame = runtime.frame("browser-1", Some(7)).unwrap();
    assert_eq!(frame.width, 1);
    assert_eq!(frame.height, 1);
    assert_eq!(frame.rgba.as_slice(), &[0x30, 0x20, 0x10, 0xff]);
    assert!(runtime.frame("browser-1", Some(6)).is_none());
    assert!(runtime.frame("browser-1", None).is_some());
    assert!(runtime.frame("missing", None).is_none());

    let events_guard = events.lock().unwrap();
    assert!(events_guard.iter().any(|event| matches!(
        event,
        BrowserEvent::StateChanged(state) if state.connected
    )));
    assert!(events_guard.iter().any(|event| matches!(
        event,
        BrowserEvent::TabUpdated(tab) if tab.id == "browser-1" && tab.title == "Start"
    )));
    assert!(events_guard.iter().any(|event| matches!(
        event,
        BrowserEvent::FrameUpdated(meta)
            if meta.tab_id == "browser-1"
                && meta.frame_id == 7
                && meta.width == 1
                && meta.height == 1
    )));
    drop(events_guard);

    let navigated = runtime.navigate("browser-1", "https://next.test").unwrap();
    assert_eq!(navigated.url, "https://next.test");
    wait_until(|| {
        runtime
            .state()
            .tabs
            .first()
            .is_some_and(|tab| tab.title == "Navigated" && tab.can_go_back)
    });
    let navigate_msg = engine
        .received
        .lock()
        .unwrap()
        .iter()
        .find(|value| value["type"] == "navigate")
        .cloned()
        .unwrap();
    assert_eq!(navigate_msg["tab_id"], 1);
    assert_eq!(navigate_msg["url"], "https://next.test");

    assert_eq!(runtime.back("browser-1").unwrap().id, "browser-1");
    assert_eq!(runtime.forward("browser-1").unwrap().id, "browser-1");
    assert_eq!(runtime.reload("browser-1").unwrap().id, "browser-1");
    assert_eq!(runtime.stop("browser-1").unwrap().id, "browser-1");
    assert_eq!(runtime.focus("browser-1").unwrap().id, "browser-1");
    let resized = runtime
        .resize(&BrowserResizeRequest {
            tab_id: "browser-1".into(),
            width_pt: Some(640.0),
            height_pt: Some(480.0),
            scale: Some(1.5),
        })
        .unwrap();
    assert_eq!(resized.width_pt, 640.0);
    assert_eq!(resized.height_pt, 480.0);
    assert_eq!(resized.scale, 1.5);
    wait_until(|| {
        engine
            .received
            .lock()
            .unwrap()
            .iter()
            .any(|value| value["type"] == "resize")
    });
    let resize_msg = engine
        .received
        .lock()
        .unwrap()
        .iter()
        .find(|value| value["type"] == "resize")
        .cloned()
        .unwrap();
    assert_eq!(resize_msg["tab_id"], 1);
    assert_eq!(resize_msg["width_pt"], 640.0);
    assert_eq!(resize_msg["scale"], 1.5);

    // Second tab maps to engine id 2; closing selects the remaining tab.
    let second = runtime
        .create_tab(&BrowserCreateTabRequest::default())
        .unwrap();
    assert_eq!(second.id, "browser-2");
    assert_eq!(second.engine_id, Some(2));
    assert_eq!(second.url, "about:blank");
    assert_eq!(runtime.state().active_tab_id.as_deref(), Some("browser-2"));
    assert!(runtime.close("browser-1").unwrap());
    wait_until(|| runtime.state().tabs.len() == 1);
    let closed_state = runtime.state();
    assert_eq!(closed_state.tabs[0].id, "browser-2");
    assert_eq!(closed_state.active_tab_id.as_deref(), Some("browser-2"));
    assert!(runtime.frame("browser-1", None).is_none());
    assert!(matches!(
        events
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|event| matches!(event, BrowserEvent::TabClosed { .. })),
        Some(BrowserEvent::TabClosed { tab_id }) if tab_id == "browser-1"
    ));

    assert!(matches!(
        runtime.navigate("missing", "https://x.test"),
        Err(BrowserError {
            kind: BrowserErrorKind::NotFound,
            ..
        })
    ));
    assert!(matches!(
        runtime.create_tab(&BrowserCreateTabRequest {
            width_pt: Some(0.0),
            ..BrowserCreateTabRequest::default()
        }),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    assert!(matches!(
        runtime.resize(&BrowserResizeRequest {
            tab_id: "browser-2".into(),
            width_pt: Some(100.0),
            height_pt: None,
            scale: None,
        }),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));

    // Frames are never embedded in events; the frame route uses the bytes.
    let query: BrowserFrameQuery = serde_json::from_value(json!({"tabId": "browser-2"})).unwrap();
    assert_eq!(query.tab_id, "browser-2");

    runtime.shutdown();
    drop(runtime);
    engine.join();
    let _ = fs::remove_file(&socket);
}

#[test]
fn non_cef_ready_and_missing_engine_report_unavailable() {
    let temp = tempfile::tempdir().unwrap();
    let socket = unique_socket_path("noncef");
    let _ = fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).expect("bind non-cef fake socket");
    let handle = thread::spawn(move || {
        if let Ok((stream, _)) = listener.accept() {
            let mut writer = stream.try_clone().unwrap();
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            send_line(
                &mut writer,
                &json!({
                    "type": "ready",
                    "chromium_major": 158,
                    "pid": 5,
                    "downloads": false,
                    "extensions": false,
                    "software_frames": false
                }),
            );
            thread::sleep(Duration::from_millis(50));
        }
    });
    let runtime = BrowserRuntime::new(runtime_config(&temp, &socket));
    let state = runtime.ensure_started(|| {
        Ok(BrowserLaunch::Connect {
            socket_path: socket.clone(),
        })
    });
    assert!(!state.connected);
    let error = state.error.clone().unwrap_or_default();
    assert!(error.contains("CEF"), "unexpected error: {error}");
    assert!(matches!(
        runtime.create_tab(&BrowserCreateTabRequest::default()),
        Err(BrowserError {
            kind: BrowserErrorKind::Unavailable,
            ..
        })
    ));
    handle.join().unwrap();
    let _ = fs::remove_file(&socket);

    let missing = BrowserRuntime::new(runtime_config(&temp, &unique_socket_path("missing")));
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink_events = Arc::clone(&events);
    missing.set_event_sink(move |event| sink_events.lock().unwrap().push(event));
    let state = missing.ensure_started(|| Err("CEF unavailable: missing libcef.dll".into()));
    assert!(!state.connected);
    assert_eq!(
        state.error.as_deref(),
        Some("CEF unavailable: missing libcef.dll")
    );
    assert!(matches!(
        missing.navigate("browser-1", "https://x.test"),
        Err(BrowserError {
            kind: BrowserErrorKind::Unavailable,
            ..
        })
    ));
    assert!(events.lock().unwrap().iter().any(|event| matches!(
        event,
        BrowserEvent::StateChanged(state) if !state.connected
    )));
}

#[test]
fn runtime_tracks_engine_downloads_persists_migrates_and_opens_files() {
    use adlo_protocol::{
        BrowserDownloadMode, BrowserDownloadSettingsRequest, BrowserDownloadState,
    };

    let temp = tempfile::tempdir().unwrap();
    let socket = unique_socket_path("downloads");
    let old_dir = temp.path().join("old-dl");
    let new_dir = temp.path().join("new-dl");
    fs::create_dir_all(&old_dir).unwrap();
    fs::create_dir_all(&new_dir).unwrap();
    let file_a = old_dir.join("a.bin");
    let file_b = old_dir.join("b.bin");
    let file_c = old_dir.join("c.bin");
    let file_d = old_dir.join("d.bin");
    let file_e = old_dir.join("e.bin");
    fs::write(&file_a, b"hello").unwrap();
    fs::write(&file_e, b"world").unwrap();
    let path_a = file_a.to_string_lossy().to_string();
    let path_b = file_b.to_string_lossy().to_string();
    let path_c = file_c.to_string_lossy().to_string();
    let path_d = file_d.to_string_lossy().to_string();
    let path_e = file_e.to_string_lossy().to_string();

    let _ = fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).expect("bind download fake socket");
    let script_a = path_a.clone();
    let script_b = path_b.clone();
    let script_c = path_c.clone();
    let script_d = path_d.clone();
    let script_e = path_e.clone();
    let engine = thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            if line.trim().is_empty() {
                continue;
            }
            let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
                continue;
            };
            match value.get("type").and_then(Value::as_str) {
                Some("hello") => send_line(
                    &mut writer,
                    &json!({
                        "type": "ready",
                        "chromium_major": 158,
                        "pid": 7,
                        "downloads": true,
                        "extensions": false,
                        "software_frames": true
                    }),
                ),
                Some("open_tab") => {
                    let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                    let files = [
                        json!({"id":"file_1","name":"a.bin","mime":"application/octet-stream","bytes":0,"total_bytes":100,"state":"pending","path":script_a,"source_url":"https://example.test/a.bin"}),
                        json!({"id":"file_1","name":"a.bin","mime":"application/octet-stream","bytes":40,"total_bytes":100,"state":"pending","path":script_a,"source_url":"https://example.test/a.bin"}),
                        json!({"id":"file_1","name":"a.bin","mime":"application/octet-stream","bytes":100,"total_bytes":100,"state":"completed","path":script_a,"source_url":"https://example.test/a.bin"}),
                        json!({"id":"file_2","name":"b.bin","mime":"text/plain","bytes":5,"total_bytes":10,"state":"failed","path":script_b,"error":"network_failed","source_url":"https://example.test/b.bin"}),
                        json!({"id":"file_3","name":"c.bin","mime":"text/plain","bytes":2,"state":"failed","path":script_c,"error":"canceled","source_url":"https://example.test/c.bin"}),
                        json!({"id":"file_4","name":"d.bin","mime":"text/plain","bytes":1,"state":"pending","path":script_d,"source_url":"https://example.test/d.bin"}),
                        json!({"id":"file_5","name":"e.bin","mime":"text/plain","bytes":8,"total_bytes":8,"state":"completed","path":script_e,"source_url":"https://example.test/e.bin"}),
                    ];
                    for file in files {
                        send_line(
                            &mut writer,
                            &json!({"type": "download", "tab_id": tab_id, "file": file}),
                        );
                    }
                }
                Some("shutdown") => break,
                _ => {}
            }
        }
    });

    let events = Arc::new(Mutex::new(Vec::new()));
    let sink_events = Arc::clone(&events);
    let data_dir = temp.path().join("data");
    let runtime = BrowserRuntime::new(
        BrowserRuntimeConfig::new(&data_dir)
            .with_socket_path(&socket)
            .with_timeouts(Duration::from_secs(2), Duration::from_millis(10)),
    );
    runtime.set_event_sink(move |event| {
        sink_events.lock().unwrap().push(event);
    });
    let state = runtime.ensure_started(|| {
        Ok(BrowserLaunch::Connect {
            socket_path: socket.clone(),
        })
    });
    assert!(state.connected, "state: {state:?}");
    let tab = runtime
        .create_tab(&BrowserCreateTabRequest::default())
        .unwrap();
    assert_eq!(tab.id, "browser-1");
    wait_until(|| runtime.downloads().len() >= 5);
    wait_until(|| {
        runtime
            .downloads()
            .iter()
            .any(|record| record.id == "file_5" && record.state == BrowserDownloadState::Completed)
    });
    let downloads = runtime.downloads();
    let a = downloads
        .iter()
        .find(|record| record.filename == "a.bin")
        .unwrap();
    assert_eq!(a.id, "file_1");
    assert_eq!(a.tab_id.as_deref(), Some("browser-1"));
    assert_eq!(a.url, "https://example.test/a.bin");
    assert_eq!(a.received_bytes, 100);
    assert_eq!(a.total_bytes, Some(100));
    assert_eq!(a.state, BrowserDownloadState::Completed);
    assert!(a.file_exists);
    assert!(a.completed_at.is_some());
    assert!(!a.from_default_path);
    let b = downloads
        .iter()
        .find(|record| record.filename == "b.bin")
        .unwrap();
    assert_eq!(b.state, BrowserDownloadState::Failed);
    assert_eq!(b.error.as_deref(), Some("network_failed"));
    let c = downloads
        .iter()
        .find(|record| record.filename == "c.bin")
        .unwrap();
    assert_eq!(c.state, BrowserDownloadState::Canceled);
    assert_eq!(c.error.as_deref(), Some("canceled"));
    let d = downloads
        .iter()
        .find(|record| record.filename == "d.bin")
        .unwrap();
    assert_eq!(d.state, BrowserDownloadState::InProgress);
    assert!(!d.file_exists);

    {
        let guard = events.lock().unwrap();
        assert!(guard.iter().any(|event| matches!(
            event,
            BrowserEvent::DownloadUpdated(record) if record.id == "file_1"
        )));
        assert!(guard.iter().any(|event| matches!(
            event,
            BrowserEvent::DownloadUpdated(record)
                if record.id == "file_2" && record.state == BrowserDownloadState::Failed
        )));
    }

    // Transfer commands are forwarded to the engine; state only changes when
    // the engine reports a real download update.
    let paused_request = runtime.pause_download("file_4").unwrap();
    assert_eq!(paused_request.id, "file_4");
    let canceled_request = runtime.cancel_download("file_4").unwrap();
    assert_eq!(canceled_request.id, "file_4");
    assert_eq!(
        runtime.pause_download("file_4").unwrap().state,
        BrowserDownloadState::InProgress
    );
    assert!(matches!(
        runtime.resume_download("file_4"),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    let redownload = runtime
        .redownload_download("file_1", Some("browser-1"))
        .unwrap();
    assert_eq!(redownload.id, "file_1");
    assert_eq!(redownload.state, BrowserDownloadState::Completed);
    assert!(matches!(
        runtime.pause_download("missing"),
        Err(BrowserError {
            kind: BrowserErrorKind::NotFound,
            ..
        })
    ));

    let old_dir_text = old_dir.to_string_lossy().to_string();
    let settings = runtime
        .update_download_settings(&BrowserDownloadSettingsRequest {
            mode: Some(BrowserDownloadMode::Ask),
            default_dir: Some(old_dir_text.clone()),
            migrate_tracked_on_change: Some(false),
        })
        .unwrap();
    assert_eq!(settings.mode, BrowserDownloadMode::Ask);
    assert_eq!(settings.default_dir, old_dir_text);
    assert!(
        runtime
            .downloads()
            .iter()
            .find(|record| record.filename == "a.bin")
            .unwrap()
            .from_default_path
    );

    // Migration refuses while a transfer is active.
    let new_dir_text = new_dir.to_string_lossy().to_string();
    assert!(matches!(
        runtime.update_download_settings(&BrowserDownloadSettingsRequest {
            default_dir: Some(new_dir_text.clone()),
            migrate_tracked_on_change: Some(true),
            ..BrowserDownloadSettingsRequest::default()
        }),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    assert!(runtime.remove_download("file_4").unwrap());
    assert!(
        runtime
            .downloads()
            .iter()
            .all(|record| record.id != "file_4")
    );
    let before_changed = events.lock().unwrap().len();
    let migrated = runtime
        .update_download_settings(&BrowserDownloadSettingsRequest {
            default_dir: Some(new_dir_text.clone()),
            migrate_tracked_on_change: Some(true),
            ..BrowserDownloadSettingsRequest::default()
        })
        .unwrap();
    assert_eq!(migrated.mode, BrowserDownloadMode::Ask);
    assert_eq!(migrated.default_dir, new_dir_text);
    assert!(migrated.migrate_tracked_on_change);
    let moved_a = new_dir.join("a.bin");
    let moved_e = new_dir.join("e.bin");
    assert!(moved_a.is_file());
    assert!(moved_e.is_file());
    assert!(!file_a.exists());
    let moved_record = runtime
        .downloads()
        .into_iter()
        .find(|record| record.filename == "a.bin")
        .unwrap();
    assert_eq!(PathBuf::from(&moved_record.path), moved_a);
    assert!(moved_record.from_default_path);
    assert!(
        events.lock().unwrap()[before_changed..]
            .iter()
            .any(|event| matches!(
                event,
                BrowserEvent::DownloadsChanged(records)
                    if records.iter().any(|record| record.filename == "a.bin")
            ))
    );

    // Opener is injectable and validates real paths before opening.
    let opened = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&opened);
    runtime.set_download_opener(move |kind, path| {
        recorder
            .lock()
            .unwrap()
            .push((kind, path.to_string_lossy().to_string()));
        Ok(())
    });
    assert!(runtime.open_download("file_1").unwrap());
    assert!(runtime.reveal_download("file_1").unwrap());
    assert!(runtime.open_download_folder().unwrap());
    let calls = opened.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec![
            (
                DownloadOpenKind::OpenFile,
                moved_a.to_string_lossy().to_string()
            ),
            (
                DownloadOpenKind::RevealFile,
                moved_a.to_string_lossy().to_string()
            ),
            (DownloadOpenKind::OpenFolder, new_dir_text.clone()),
        ]
    );
    assert!(matches!(
        runtime.open_download("file_4"),
        Err(BrowserError {
            kind: BrowserErrorKind::NotFound,
            ..
        })
    ));

    // Delete removes the real tracked file and its record.
    assert!(runtime.delete_download_file("file_5").unwrap());
    assert!(!moved_e.exists());
    assert!(
        runtime
            .downloads()
            .iter()
            .all(|record| record.id != "file_5")
    );

    // Remove the moved a.bin behind the ledger's back: list refreshes
    // `file_exists` and open fails truthfully.
    fs::remove_file(&moved_a).unwrap();
    let missing = runtime
        .downloads()
        .into_iter()
        .find(|record| record.id == "file_1")
        .unwrap();
    assert!(!missing.file_exists);
    assert!(matches!(
        runtime.open_download("file_1"),
        Err(BrowserError {
            kind: BrowserErrorKind::NotFound,
            ..
        })
    ));

    // Persisted settings and records survive a fresh runtime instance.
    runtime.shutdown();
    drop(runtime);
    engine.join().unwrap();
    let _ = fs::remove_file(&socket);

    let reopened = BrowserRuntime::new(BrowserRuntimeConfig::new(&data_dir));
    assert_eq!(reopened.download_settings().mode, BrowserDownloadMode::Ask);
    assert_eq!(reopened.download_settings().default_dir, new_dir_text);
    let persisted = reopened.downloads();
    let a = persisted
        .iter()
        .find(|record| record.id == "file_1")
        .unwrap();
    assert_eq!(a.filename, "a.bin");
    assert_eq!(a.path, moved_a.to_string_lossy().to_string());
    assert_eq!(a.state, BrowserDownloadState::Completed);
    assert!(!a.file_exists);
    assert!(persisted.iter().all(|record| record.id != "file_4"));
    let ledger = fs::read_to_string(data_dir.join("browser").join("downloads.json")).unwrap();
    assert!(ledger.contains("\"defaultDir\""));
    assert!(ledger.contains("\"records\""));

    // Clear history removes every record.
    assert_eq!(reopened.clear_download_history().unwrap(), 3);
    assert!(reopened.downloads().is_empty());
    assert_eq!(reopened.clear_download_history().unwrap(), 0);
}

#[test]
fn runtime_forwards_page_pointer_wheel_key_ime_and_focus_wire_messages() {
    let temp = tempfile::tempdir().unwrap();
    let socket = unique_socket_path("input");
    let engine = FakeEngine::spawn(socket.clone(), false);
    let runtime = BrowserRuntime::new(runtime_config(&temp, &socket));
    let state = runtime.ensure_started(|| {
        Ok(BrowserLaunch::Connect {
            socket_path: socket.clone(),
        })
    });
    assert!(state.connected, "state: {state:?}");
    let tab = runtime
        .create_tab(&BrowserCreateTabRequest::default())
        .unwrap();
    assert_eq!(tab.id, "browser-1");

    let ctrl_alt = BrowserModifiers {
        ctrl: true,
        alt: true,
        ..BrowserModifiers::default()
    };
    for input in [
        BrowserPointerInput {
            tab_id: "browser-1".into(),
            action: BrowserPointerAction::Move,
            x: 12.5,
            y: 20.0,
            button: BrowserPointerButton::Left,
            modifiers: BrowserModifiers::default(),
            click_count: 1,
        },
        BrowserPointerInput {
            tab_id: "browser-1".into(),
            action: BrowserPointerAction::Down,
            x: 30.0,
            y: 40.0,
            button: BrowserPointerButton::Right,
            modifiers: ctrl_alt,
            click_count: 2,
        },
        BrowserPointerInput {
            tab_id: "browser-1".into(),
            action: BrowserPointerAction::Up,
            x: 30.0,
            y: 40.0,
            button: BrowserPointerButton::Right,
            modifiers: ctrl_alt,
            click_count: 2,
        },
        BrowserPointerInput {
            tab_id: "browser-1".into(),
            action: BrowserPointerAction::Leave,
            x: 0.0,
            y: 0.0,
            button: BrowserPointerButton::Left,
            modifiers: BrowserModifiers::default(),
            click_count: 1,
        },
    ] {
        assert!(runtime.pointer(&input).unwrap());
    }
    assert!(
        runtime
            .wheel(&BrowserWheelInput {
                tab_id: "browser-1".into(),
                x: 5.0,
                y: 6.5,
                delta_x: -4.0,
                delta_y: 24.0,
                modifiers: BrowserModifiers {
                    shift: true,
                    ..BrowserModifiers::default()
                },
            })
            .unwrap()
    );
    for input in [
        BrowserKeyInput {
            tab_id: "browser-1".into(),
            action: BrowserKeyAction::Press,
            key: "a".into(),
            text: Some("A".into()),
            modifiers: BrowserModifiers {
                shift: true,
                ..BrowserModifiers::default()
            },
            repeat: false,
        },
        BrowserKeyInput {
            tab_id: "browser-1".into(),
            action: BrowserKeyAction::Press,
            key: "space".into(),
            text: Some(" ".into()),
            modifiers: BrowserModifiers::default(),
            repeat: true,
        },
        BrowserKeyInput {
            tab_id: "browser-1".into(),
            action: BrowserKeyAction::Release,
            key: "enter".into(),
            text: None,
            modifiers: BrowserModifiers::default(),
            repeat: false,
        },
        BrowserKeyInput {
            tab_id: "browser-1".into(),
            action: BrowserKeyAction::Press,
            key: "c".into(),
            text: None,
            modifiers: BrowserModifiers {
                ctrl: true,
                ..BrowserModifiers::default()
            },
            repeat: false,
        },
        BrowserKeyInput {
            tab_id: "browser-1".into(),
            action: BrowserKeyAction::Text,
            key: String::new(),
            text: Some("你".into()),
            modifiers: BrowserModifiers::default(),
            repeat: false,
        },
    ] {
        assert!(runtime.key(&input).unwrap());
    }
    for input in [
        BrowserImeInput {
            tab_id: "browser-1".into(),
            action: BrowserImeAction::Start,
            text: "ni".into(),
        },
        BrowserImeInput {
            tab_id: "browser-1".into(),
            action: BrowserImeAction::Update,
            text: "nih".into(),
        },
        BrowserImeInput {
            tab_id: "browser-1".into(),
            action: BrowserImeAction::Commit,
            text: "你好".into(),
        },
        BrowserImeInput {
            tab_id: "browser-1".into(),
            action: BrowserImeAction::Cancel,
            text: String::new(),
        },
    ] {
        assert!(runtime.ime(&input).unwrap());
    }
    assert!(
        runtime
            .focus_input(&BrowserFocusInput {
                tab_id: "browser-1".into(),
                focused: false,
            })
            .unwrap()
            .id
            == "browser-1"
    );
    assert!(
        runtime
            .focus_input(&BrowserFocusInput {
                tab_id: "browser-1".into(),
                focused: true,
            })
            .unwrap()
            .id
            == "browser-1"
    );

    wait_until(|| engine.received.lock().unwrap().len() >= 18);
    let received = engine.received.lock().unwrap().clone();
    let input_messages: Vec<&Value> = received
        .iter()
        .filter(|value| {
            matches!(
                value["type"].as_str(),
                Some("mouse_move" | "mouse_button" | "wheel" | "key" | "ime" | "focus_tab")
            )
        })
        .collect();
    assert_eq!(input_messages.len(), 16, "messages: {input_messages:#?}");
    let moves: Vec<&&Value> = input_messages
        .iter()
        .filter(|value| value["type"] == "mouse_move")
        .collect();
    assert_eq!(moves.len(), 2);
    assert_eq!(moves[0]["tab_id"], 1);
    assert_eq!(moves[0]["x"], 12.5);
    assert_eq!(moves[0]["y"], 20.0);
    assert_eq!(moves[0]["leave"], false);
    assert_eq!(moves[0]["mods"], 0);
    assert_eq!(moves[1]["leave"], true);

    let buttons: Vec<&&Value> = input_messages
        .iter()
        .filter(|value| value["type"] == "mouse_button")
        .collect();
    assert_eq!(buttons.len(), 2);
    assert_eq!(buttons[0]["tab_id"], 1);
    assert_eq!(buttons[0]["x"], 30.0);
    assert_eq!(buttons[0]["y"], 40.0);
    assert_eq!(buttons[0]["button"], "secondary");
    assert_eq!(buttons[0]["up"], false);
    assert_eq!(buttons[0]["clicks"], 2);
    assert_eq!(buttons[0]["mods"], 6);
    assert_eq!(buttons[1]["up"], true);
    assert_eq!(buttons[1]["clicks"], 2);

    let wheel = input_messages
        .iter()
        .find(|value| value["type"] == "wheel")
        .unwrap();
    assert_eq!(wheel["tab_id"], 1);
    assert_eq!(wheel["x"], 5.0);
    assert_eq!(wheel["y"], 6.5);
    assert_eq!(wheel["dx"], -4.0);
    assert_eq!(wheel["dy"], 24.0);
    assert_eq!(wheel["mods"], 1);

    let keys: Vec<&&Value> = input_messages
        .iter()
        .filter(|value| value["type"] == "key")
        .collect();
    assert_eq!(keys.len(), 5);
    assert_eq!(keys[0]["down"], true);
    assert_eq!(keys[0]["text"], "A");
    assert_eq!(keys[0]["named"], Value::Null);
    assert_eq!(keys[0]["mods"], 1);
    assert_eq!(keys[1]["down"], true);
    assert_eq!(keys[1]["named"], "space");
    assert_eq!(keys[1]["text"], " ");
    assert_eq!(keys[1]["mods"], 0);
    assert_eq!(keys[2]["down"], false);
    assert_eq!(keys[2]["named"], "enter");
    assert_eq!(keys[2]["text"], Value::Null);
    assert_eq!(keys[3]["down"], true);
    assert_eq!(keys[3]["text"], Value::Null);
    assert_eq!(keys[3]["mods"], 2);
    assert_eq!(keys[4]["down"], true);
    assert_eq!(keys[4]["text"], "你");
    assert_eq!(keys[4]["named"], Value::Null);

    let imes: Vec<&&Value> = input_messages
        .iter()
        .filter(|value| value["type"] == "ime")
        .collect();
    assert_eq!(imes.len(), 4);
    assert_eq!(imes[0]["preedit"], "ni");
    assert_eq!(imes[0]["commit"], Value::Null);
    assert_eq!(imes[1]["preedit"], "nih");
    assert_eq!(imes[2]["commit"], "你好");
    assert_eq!(imes[2]["preedit"], Value::Null);
    assert_eq!(imes[3]["preedit"], "");
    assert_eq!(imes[3]["commit"], Value::Null);

    let focuses: Vec<&&Value> = input_messages
        .iter()
        .filter(|value| value["type"] == "focus_tab")
        .collect();
    assert_eq!(focuses.len(), 2);
    assert_eq!(focuses[0]["tab_id"], 1);
    assert_eq!(focuses[0]["focused"], false);
    assert_eq!(focuses[1]["focused"], true);

    // Invalid coordinates, deltas, and key payloads map to InvalidRequest.
    for pointer in [
        BrowserPointerInput {
            tab_id: "browser-1".into(),
            x: -1.0,
            ..BrowserPointerInput::default()
        },
        BrowserPointerInput {
            tab_id: "browser-1".into(),
            x: f32::NAN,
            ..BrowserPointerInput::default()
        },
    ] {
        assert!(matches!(
            runtime.pointer(&pointer),
            Err(BrowserError {
                kind: BrowserErrorKind::InvalidRequest,
                ..
            })
        ));
    }
    assert!(matches!(
        runtime.wheel(&BrowserWheelInput {
            tab_id: "browser-1".into(),
            x: 1.0,
            y: 1.0,
            delta_x: 0.0,
            delta_y: f32::INFINITY,
            modifiers: BrowserModifiers::default(),
        }),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    assert!(matches!(
        runtime.key(&BrowserKeyInput {
            tab_id: "browser-1".into(),
            action: BrowserKeyAction::Press,
            key: String::new(),
            text: None,
            modifiers: BrowserModifiers::default(),
            repeat: false,
        }),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    assert!(matches!(
        runtime.pointer(&BrowserPointerInput {
            tab_id: "missing".into(),
            ..BrowserPointerInput::default()
        }),
        Err(BrowserError {
            kind: BrowserErrorKind::NotFound,
            ..
        })
    ));

    // Disconnected/unstarted runtime returns a real Unavailable error (no panic).
    let offline = BrowserRuntime::new(runtime_config(&temp, &unique_socket_path("offline")));
    assert!(matches!(
        offline.pointer(&BrowserPointerInput {
            tab_id: "browser-1".into(),
            ..BrowserPointerInput::default()
        }),
        Err(BrowserError {
            kind: BrowserErrorKind::Unavailable,
            ..
        })
    ));
    assert!(matches!(
        offline.key(&BrowserKeyInput {
            tab_id: "browser-1".into(),
            action: BrowserKeyAction::Press,
            key: "a".into(),
            text: Some("a".into()),
            modifiers: BrowserModifiers::default(),
            repeat: false,
        }),
        Err(BrowserError {
            kind: BrowserErrorKind::Unavailable,
            ..
        })
    ));
    assert!(matches!(
        offline.ime(&BrowserImeInput {
            tab_id: "browser-1".into(),
            action: BrowserImeAction::Commit,
            text: "x".into(),
        }),
        Err(BrowserError {
            kind: BrowserErrorKind::Unavailable,
            ..
        })
    ));
    assert!(matches!(
        offline.focus_input(&BrowserFocusInput {
            tab_id: "browser-1".into(),
            focused: false,
        }),
        Err(BrowserError {
            kind: BrowserErrorKind::Unavailable,
            ..
        })
    ));

    runtime.shutdown();
    drop(runtime);
    engine.join();
    let _ = fs::remove_file(&socket);
}

#[test]
fn runtime_bridges_page_clipboard_wire_and_emits_copied_text() {
    let temp = tempfile::tempdir().unwrap();
    let socket = unique_socket_path("clipboard");
    let engine = FakeEngine::spawn(socket.clone(), false);
    let runtime = BrowserRuntime::new(runtime_config(&temp, &socket));
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink_events = Arc::clone(&events);
    runtime.set_event_sink(move |event| sink_events.lock().unwrap().push(event));
    let state = runtime.ensure_started(|| {
        Ok(BrowserLaunch::Connect {
            socket_path: socket.clone(),
        })
    });
    assert!(state.connected, "state: {state:?}");
    let tab = runtime
        .create_tab(&BrowserCreateTabRequest::default())
        .unwrap();
    assert_eq!(tab.id, "browser-1");

    assert!(
        runtime
            .clipboard(&BrowserClipboardInput {
                tab_id: "browser-1".into(),
                action: BrowserClipboardAction::Paste,
                text: Some("pasted text".into()),
            })
            .unwrap()
    );
    wait_until(|| {
        engine
            .received
            .lock()
            .unwrap()
            .iter()
            .any(|value| value["type"] == "paste_text" && value["text"] == "pasted text")
    });

    assert!(
        runtime
            .clipboard(&BrowserClipboardInput {
                tab_id: "browser-1".into(),
                action: BrowserClipboardAction::Copy,
                text: None,
            })
            .unwrap()
    );
    wait_until(|| {
        engine
            .received
            .lock()
            .unwrap()
            .iter()
            .any(|value| value["type"] == "copy_selection")
    });
    wait_until(|| {
        events.lock().unwrap().iter().any(|event| {
            matches!(
                event,
                BrowserEvent::CopiedText { tab_id, text }
                    if tab_id == "browser-1" && text == "hello from page"
            )
        })
    });
    assert!(matches!(
        runtime.clipboard(&BrowserClipboardInput {
            tab_id: "missing".into(),
            action: BrowserClipboardAction::Copy,
            text: None,
        }),
        Err(error) if error.kind == BrowserErrorKind::NotFound
    ));

    runtime
        .evaluate_script(&adlo_protocol::BrowserScriptInput {
            tab_id: "browser-1".into(),
            script: "document.body.dataset.adlo = '1';".into(),
        })
        .unwrap();
    wait_until(|| {
        engine.received.lock().unwrap().iter().any(|value| {
            value["type"] == "cdp_call"
                && value["method"] == "Runtime.evaluate"
                && value["params"]["expression"] == "document.body.dataset.adlo = '1';"
        })
    });
    assert!(matches!(
        runtime.evaluate_script(&adlo_protocol::BrowserScriptInput {
            tab_id: "missing".into(),
            script: "1".into(),
        }),
        Err(error) if error.kind == BrowserErrorKind::NotFound
    ));
    assert!(matches!(
        runtime.evaluate_script(&adlo_protocol::BrowserScriptInput {
            tab_id: "browser-1".into(),
            script: "   ".into(),
        }),
        Err(error) if error.kind == BrowserErrorKind::InvalidRequest
    ));
}

#[test]
fn resolve_launch_uses_env_overrides_and_cef_distribution() {
    let temp = tempfile::tempdir().unwrap();
    let data_dir = temp.path().join("data");
    fs::create_dir_all(&data_dir).unwrap();
    let preferences = Preferences::default();
    let custom = BTreeMap::new();
    let empty_ctx = EnvContext::default();

    let error =
        resolve_browser_launch_with_env(&data_dir, &preferences, &custom, &empty_ctx, |_| None)
            .unwrap_err();
    assert!(error.contains("CEF"), "unexpected error: {error}");

    let socket = PathBuf::from("C:/tmp/fake-browser.sock");
    let launch =
        resolve_browser_launch_with_env(&data_dir, &preferences, &custom, &empty_ctx, |key| {
            match key {
                "ADLO_BROWSER_SOCKET" => Some(OsString::from(socket.as_os_str())),
                _ => None,
            }
        })
        .unwrap();
    assert_eq!(
        launch,
        BrowserLaunch::Connect {
            socket_path: socket.clone()
        }
    );

    let engine_file = temp.path().join(engine_binary_name());
    fs::write(&engine_file, b"fake").unwrap();
    let launch =
        resolve_browser_launch_with_env(&data_dir, &preferences, &custom, &empty_ctx, |key| {
            match key {
                "ADLO_BROWSER_ENGINE" => Some(engine_file.clone().into_os_string()),
                _ => None,
            }
        })
        .unwrap();
    assert_eq!(
        launch,
        BrowserLaunch::Spawn {
            binary: engine_file.clone()
        }
    );

    // CEF distribution fixture with all required files + VERSION.
    let dist = temp.path().join("cef-dist");
    for relative in adlo_domain::environment::CEF_REQUIRED_FILES {
        let path = dist.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"fixture").unwrap();
    }
    fs::write(dist.join("VERSION"), "158.1.0").unwrap();
    let ctx = EnvContext {
        cef_roots: vec![dist.clone()],
        ..EnvContext::default()
    };
    let mut prefs = Preferences::default();
    prefs.env_sources.insert("cef".into(), SourceMode::System);
    let launch =
        resolve_browser_launch_with_env(&data_dir, &prefs, &custom, &ctx, |_| None).unwrap();
    let expected = dist.join("Adlo Browser Engine").join(engine_binary_name());
    assert_eq!(launch, BrowserLaunch::Spawn { binary: expected });
}

#[test]
fn runtime_controls_downloads_and_redownloads_over_wire() {
    use adlo_protocol::BrowserDownloadState;

    let temp = tempfile::tempdir().unwrap();
    let socket = unique_socket_path("controls");
    let dl_dir = temp.path().join("dl");
    fs::create_dir_all(&dl_dir).unwrap();
    let path_for = |name: &str| dl_dir.join(name).to_string_lossy().to_string();
    let active_path = path_for("active.bin");
    let done_path = path_for("done.txt");
    let retry_path = path_for("retry.txt");
    let retry2_path = path_for("retry2.txt");
    let ftp_path = path_for("ftp.bin");
    let active2_path = path_for("active2.bin");
    let _ = fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).expect("bind control fake socket");
    let received = Arc::new(Mutex::new(Vec::new()));
    let received_thread = Arc::clone(&received);
    let engine = thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        let mut opened = 0u32;
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            if line.trim().is_empty() {
                continue;
            }
            let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
                continue;
            };
            received_thread.lock().unwrap().push(value.clone());
            match value.get("type").and_then(Value::as_str) {
                Some("hello") => send_line(
                    &mut writer,
                    &json!({
                        "type": "ready",
                        "chromium_major": 158,
                        "pid": 9,
                        "downloads": true,
                        "extensions": false,
                        "software_frames": true
                    }),
                ),
                Some("open_tab") => {
                    opened += 1;
                    let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                    let url = value["url"].as_str().unwrap_or("");
                    send_line(
                        &mut writer,
                        &json!({
                            "type": "tab_update",
                            "tab": {
                                "tab_id": tab_id,
                                "url": url,
                                "title": "Tab",
                                "loading": false,
                                "can_go_back": false,
                                "can_go_forward": false,
                                "zoom": 1.0,
                                "cursor": "default"
                            }
                        }),
                    );
                    if opened == 1 {
                        let files = [
                            json!({"id":"file_1","name":"active.bin","mime":"application/octet-stream","bytes":5,"total_bytes":100,"state":"pending","path":active_path,"source_url":"https://example.test/active.bin"}),
                            json!({"id":"file_2","name":"done.txt","mime":"text/plain","bytes":4,"total_bytes":4,"state":"completed","path":done_path,"source_url":"https://example.test/done.txt"}),
                            json!({"id":"file_3","name":"retry.txt","mime":"text/plain","bytes":1,"total_bytes":10,"state":"failed","path":retry_path,"error":"interrupted","source_url":"https://example.test/retry.txt"}),
                            json!({"id":"file_4","name":"ftp.bin","mime":"application/octet-stream","bytes":2,"state":"completed","path":ftp_path,"source_url":"ftp://example.test/file.bin"}),
                            json!({"id":"file_5","name":"active2.bin","mime":"application/octet-stream","bytes":3,"total_bytes":20,"state":"pending","path":active2_path,"source_url":"https://example.test/active2.bin"}),
                            json!({"id":"file_6","name":"retry2.txt","mime":"text/plain","bytes":1,"total_bytes":10,"state":"failed","path":retry2_path,"error":"interrupted","source_url":"https://example.test/retry2.txt"}),
                        ];
                        for file in files {
                            send_line(
                                &mut writer,
                                &json!({"type": "download", "tab_id": tab_id, "file": file}),
                            );
                        }
                    } else if url.contains("retry") {
                        let file_id = format!("engine_retry_{tab_id}");
                        send_line(
                            &mut writer,
                            &json!({
                                "type": "download",
                                "tab_id": tab_id,
                                "file": {
                                    "id": file_id,
                                    "name": "retry.bin",
                                    "mime": "application/octet-stream",
                                    "bytes": 0,
                                    "total_bytes": 10,
                                    "state": "pending",
                                    "path": retry_path,
                                    "source_url": url
                                }
                            }),
                        );
                    }
                }
                Some("navigate") => {
                    let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                    let url = value["url"].as_str().unwrap_or("");
                    if url.contains("done.txt") {
                        send_line(
                            &mut writer,
                            &json!({
                                "type": "download",
                                "tab_id": tab_id,
                                "file": {
                                    "id": "engine_redownload_done",
                                    "name": "done.txt",
                                    "mime": "text/plain",
                                    "bytes": 0,
                                    "total_bytes": 4,
                                    "state": "pending",
                                    "path": done_path,
                                    "source_url": url
                                }
                            }),
                        );
                    }
                }
                Some("pause_download") => {
                    let file_id = value["file_id"].as_str().unwrap_or("");
                    send_line(
                        &mut writer,
                        &json!({
                            "type": "download",
                            "tab_id": 1,
                            "file": {
                                "id": file_id,
                                "name": "active.bin",
                                "mime": "application/octet-stream",
                                "bytes": 10,
                                "total_bytes": 100,
                                "state": "paused",
                                "path": active_path,
                                "source_url": "https://example.test/active.bin"
                            }
                        }),
                    );
                }
                Some("resume_download") => {
                    let file_id = value["file_id"].as_str().unwrap_or("");
                    send_line(
                        &mut writer,
                        &json!({
                            "type": "download",
                            "tab_id": 1,
                            "file": {
                                "id": file_id,
                                "name": "active.bin",
                                "mime": "application/octet-stream",
                                "bytes": 20,
                                "total_bytes": 100,
                                "state": "pending",
                                "path": active_path,
                                "source_url": "https://example.test/active.bin"
                            }
                        }),
                    );
                }
                Some("cancel_download") => {
                    let file_id = value["file_id"].as_str().unwrap_or("");
                    send_line(
                        &mut writer,
                        &json!({
                            "type": "download",
                            "tab_id": 1,
                            "file": {
                                "id": file_id,
                                "name": "active.bin",
                                "mime": "application/octet-stream",
                                "bytes": 20,
                                "total_bytes": 100,
                                "state": "failed",
                                "path": active_path,
                                "error": "canceled",
                                "source_url": "https://example.test/active.bin"
                            }
                        }),
                    );
                }
                Some("shutdown") => break,
                _ => {}
            }
        }
    });

    let runtime = BrowserRuntime::new(runtime_config(&temp, &socket));
    let state = runtime.ensure_started(|| {
        Ok(BrowserLaunch::Connect {
            socket_path: socket.clone(),
        })
    });
    assert!(state.connected, "state: {state:?}");
    let tab = runtime
        .create_tab(&BrowserCreateTabRequest::default())
        .unwrap();
    assert_eq!(tab.id, "browser-1");
    wait_until(|| runtime.downloads().len() >= 6);

    let saw = |kind: &str, field: &str, expected: &str| {
        received.lock().unwrap().iter().any(|value| {
            value.get("type").and_then(Value::as_str) == Some(kind)
                && value.get(field).and_then(Value::as_str) == Some(expected)
        })
    };
    let record = |id: &str| {
        runtime
            .downloads()
            .into_iter()
            .find(|record| record.id == id)
    };

    runtime.pause_download("file_1").unwrap();
    wait_until(|| {
        record("file_1")
            .is_some_and(|record| record.state == BrowserDownloadState::Paused && record.paused)
    });
    assert!(saw("pause_download", "file_id", "file_1"));
    assert!(matches!(
        runtime.pause_download("file_1"),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));

    runtime.resume_download("file_1").unwrap();
    wait_until(|| {
        record("file_1").is_some_and(|record| {
            record.state == BrowserDownloadState::InProgress && !record.paused
        })
    });
    assert!(saw("resume_download", "file_id", "file_1"));
    assert!(matches!(
        runtime.resume_download("file_1"),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));

    runtime.cancel_download("file_1").unwrap();
    wait_until(|| {
        record("file_1").is_some_and(|record| {
            record.state == BrowserDownloadState::Canceled
                && record.error.as_deref() == Some("canceled")
        })
    });
    assert!(saw("cancel_download", "file_id", "file_1"));
    assert!(matches!(
        runtime.cancel_download("file_1"),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    assert!(matches!(
        runtime.pause_download("file_2"),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    assert!(matches!(
        runtime.cancel_download("file_2"),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    assert!(matches!(
        runtime.resume_download("file_2"),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    assert!(matches!(
        runtime.pause_download("missing"),
        Err(BrowserError {
            kind: BrowserErrorKind::NotFound,
            ..
        })
    ));

    assert!(matches!(
        runtime.redownload_download("file_4", None),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    assert!(matches!(
        runtime.redownload_download("file_5", None),
        Err(BrowserError {
            kind: BrowserErrorKind::InvalidRequest,
            ..
        })
    ));
    assert!(matches!(
        runtime.redownload_download("missing", None),
        Err(BrowserError {
            kind: BrowserErrorKind::NotFound,
            ..
        })
    ));

    // Completed record: reuse the valid existing tab and navigate it.
    let reused = runtime
        .redownload_download("file_2", Some("browser-1"))
        .unwrap();
    assert_eq!(reused.id, "file_2");
    wait_until(|| {
        record("file_2").is_some_and(|record| {
            record.state == BrowserDownloadState::InProgress
                && record.tab_id.as_deref() == Some("browser-1")
        })
    });
    assert!(saw("navigate", "url", "https://example.test/done.txt"));

    // Failed record without tab: create a new engine tab with the URL and map
    // the real engine download event back onto the same ledger record.
    let recreated = runtime.redownload_download("file_3", None).unwrap();
    assert_eq!(recreated.id, "file_3");
    wait_until(|| {
        record("file_3").is_some_and(|record| {
            record.state == BrowserDownloadState::InProgress
                && record.tab_id.as_deref() == Some("browser-2")
        })
    });
    assert!(saw("open_tab", "url", "https://example.test/retry.txt"));

    // Unknown tab id falls back to a new engine tab.
    let fallback = runtime
        .redownload_download("file_6", Some("browser-999"))
        .unwrap();
    assert_eq!(fallback.id, "file_6");
    wait_until(|| {
        record("file_6").is_some_and(|record| {
            record.state == BrowserDownloadState::InProgress
                && record.tab_id.as_deref() == Some("browser-3")
        })
    });
    assert!(saw("open_tab", "url", "https://example.test/retry2.txt"));
    let open_tabs = received
        .lock()
        .unwrap()
        .iter()
        .filter(|value| value["type"] == "open_tab")
        .count();
    assert_eq!(open_tabs, 3, "initial tab plus two redownload tabs");

    runtime.shutdown();
    drop(runtime);
    engine.join().unwrap();
    let _ = fs::remove_file(&socket);
}

struct FaviconScriptedEngine {
    handle: Option<thread::JoinHandle<()>>,
}

impl FaviconScriptedEngine {
    fn spawn(socket: PathBuf, build_tab: Arc<dyn Fn(u64, &str) -> Value + Send + Sync>) -> Self {
        let _ = fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).expect("bind scripted engine socket");
        let handle = thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let mut writer = stream.try_clone().expect("clone scripted socket");
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                if line.trim().is_empty() {
                    continue;
                }
                let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
                    continue;
                };
                match value.get("type").and_then(Value::as_str) {
                    Some("hello") => send_line(
                        &mut writer,
                        &json!({
                            "type": "ready",
                            "chromium_major": 158,
                            "pid": 77,
                            "downloads": true,
                            "extensions": true,
                            "software_frames": true,
                            "cpu_shm_version": 0
                        }),
                    ),
                    Some("open_tab") => {
                        let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                        let url = value["url"].as_str().unwrap_or("");
                        let tab = build_tab(tab_id, url);
                        send_line(&mut writer, &json!({ "type": "tab_update", "tab": tab }));
                    }
                    Some("shutdown") => break,
                    _ => {}
                }
            }
        });
        Self {
            handle: Some(handle),
        }
    }

    fn join(mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

struct HttpFixture {
    base: String,
    counts: Arc<Mutex<HashMap<String, usize>>>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl HttpFixture {
    fn start(routes: HashMap<String, (u16, Vec<u8>)>) -> Self {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind fixture http");
        let addr = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let routes = Arc::new(routes);
        let counts: Arc<Mutex<HashMap<String, usize>>> = Arc::new(Mutex::new(HashMap::new()));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let thread_counts = Arc::clone(&counts);
        let thread_stop = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            while !thread_stop.load(std::sync::atomic::Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut buffer = [0u8; 4096];
                        let read = stream.read(&mut buffer).unwrap_or(0);
                        let request = String::from_utf8_lossy(&buffer[..read]);
                        let path = request
                            .lines()
                            .next()
                            .and_then(|line| line.split_whitespace().nth(1))
                            .unwrap_or("/")
                            .to_string();
                        *thread_counts
                            .lock()
                            .unwrap()
                            .entry(path.clone())
                            .or_insert(0) += 1;
                        let (status, body) = match routes.get(&path) {
                            Some((200, body)) => ("200 OK".to_string(), body.clone()),
                            Some((code, _)) => (format!("{code} Error"), Vec::new()),
                            None => ("404 Not Found".to_string(), Vec::new()),
                        };
                        let header = format!(
                            "HTTP/1.1 {status}\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(header.as_bytes());
                        let _ = stream.write_all(&body);
                        let _ = stream.flush();
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base: format!("http://127.0.0.1:{}", addr.port()),
            counts,
            stop,
            handle: Some(handle),
        }
    }

    fn count(&self, path: &str) -> usize {
        self.counts.lock().unwrap().get(path).copied().unwrap_or(0)
    }
}

impl Drop for HttpFixture {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn fixture_png() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([220, 40, 40, 255]));
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png
}

#[test]
fn runtime_fetches_real_favicon_caches_memory_and_disk_and_propagates() {
    let png = fixture_png();
    let expected_data_url = format!("data:image/png;base64,{}", wire::base64_encode(&png));
    let mut routes = HashMap::new();
    routes.insert("/missing.ico".to_string(), (404, Vec::new()));
    routes.insert("/icon.png".to_string(), (200, png));
    let server = HttpFixture::start(routes);

    let favicon_urls = json!(["/missing.ico", "/icon.png"]);
    let build: Arc<dyn Fn(u64, &str) -> Value + Send + Sync> = Arc::new(move |tab_id, url| {
        json!({
            "tab_id": tab_id,
            "url": url,
            "title": "Fav",
            "loading": false,
            "can_go_back": false,
            "can_go_forward": false,
            "favicon_urls": favicon_urls
        })
    });

    let temp = tempfile::tempdir().unwrap();
    let socket = unique_socket_path("favicon-memory");
    let engine = FaviconScriptedEngine::spawn(socket.clone(), Arc::clone(&build));
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink_events = Arc::clone(&events);
    let runtime = BrowserRuntime::new(runtime_config(&temp, &socket));
    runtime.set_event_sink(move |event| {
        sink_events.lock().unwrap().push(event);
    });
    let state = runtime.ensure_started(|| {
        Ok(BrowserLaunch::Connect {
            socket_path: socket.clone(),
        })
    });
    assert!(state.connected, "state: {state:?}");

    let page_url = format!("{}/page", server.base);
    let tab = runtime
        .create_tab(&BrowserCreateTabRequest {
            url: Some(page_url.clone()),
            width_pt: Some(800.0),
            height_pt: Some(600.0),
            scale: Some(1.0),
        })
        .unwrap();
    assert_eq!(tab.favicon, None);
    wait_until(|| {
        runtime
            .state()
            .tabs
            .iter()
            .any(|tab| tab.favicon.as_deref() == Some(expected_data_url.as_str()))
    });
    assert_eq!(server.count("/missing.ico"), 1);
    assert_eq!(server.count("/icon.png"), 1);
    assert!(events.lock().unwrap().iter().any(|event| matches!(
        event,
        BrowserEvent::TabUpdated(tab)
            if tab.id == "browser-1" && tab.favicon.as_deref() == Some(expected_data_url.as_str())
    )));

    // Same-origin tab reuses the in-memory cache without any new HTTP request.
    let second = runtime
        .create_tab(&BrowserCreateTabRequest {
            url: Some(format!("{}/second", server.base)),
            width_pt: Some(800.0),
            height_pt: Some(600.0),
            scale: Some(1.0),
        })
        .unwrap();
    wait_until(|| {
        runtime.state().tabs.iter().any(|tab| {
            tab.id == second.id && tab.favicon.as_deref() == Some(expected_data_url.as_str())
        })
    });
    assert_eq!(server.count("/missing.ico"), 1);
    assert_eq!(server.count("/icon.png"), 1);

    runtime.shutdown();
    drop(runtime);
    engine.join();

    // A fresh runtime reads the bounded disk cache under the browser data dir.
    let socket2 = unique_socket_path("favicon-disk");
    let engine2 = FaviconScriptedEngine::spawn(socket2.clone(), Arc::clone(&build));
    let runtime2 = BrowserRuntime::new(runtime_config(&temp, &socket2));
    let state = runtime2.ensure_started(|| {
        Ok(BrowserLaunch::Connect {
            socket_path: socket2.clone(),
        })
    });
    assert!(state.connected);
    runtime2
        .create_tab(&BrowserCreateTabRequest {
            url: Some(page_url),
            width_pt: Some(800.0),
            height_pt: Some(600.0),
            scale: Some(1.0),
        })
        .unwrap();
    wait_until(|| {
        runtime2
            .state()
            .tabs
            .iter()
            .any(|tab| tab.favicon.as_deref() == Some(expected_data_url.as_str()))
    });
    assert_eq!(server.count("/missing.ico"), 1);
    assert_eq!(server.count("/icon.png"), 1);
    runtime2.shutdown();
    drop(runtime2);
    engine2.join();
}

#[test]
fn runtime_favicon_failures_keep_none_and_never_fabricate_an_icon() {
    let valid_data_url = format!(
        "data:image/png;base64,{}",
        wire::base64_encode(&fixture_png())
    );
    let mut routes = HashMap::new();
    routes.insert(
        "/invalid.png".to_string(),
        (200, b"not a real image".to_vec()),
    );
    let server = HttpFixture::start(routes);
    let build: Arc<dyn Fn(u64, &str) -> Value + Send + Sync> = {
        let valid_data_url = valid_data_url.clone();
        Arc::new(move |tab_id, url| {
            let (favicon, favicon_urls) = if url.contains("/bad-icon") {
                (Value::Null, json!(["/invalid.png"]))
            } else if url.contains("/plain") {
                (Value::Null, json!([]))
            } else if url.contains("/engine-good") {
                (json!(valid_data_url), json!([]))
            } else if url.contains("/engine-bad") {
                (json!("data:image/png;base64,AAAA"), json!([]))
            } else {
                (Value::Null, json!([]))
            };
            let mut tab = json!({
                "tab_id": tab_id,
                "url": url,
                "title": "Fav",
                "loading": false,
                "can_go_back": false,
                "can_go_forward": false,
                "favicon_urls": favicon_urls
            });
            if !favicon.is_null() {
                tab["favicon"] = favicon;
            }
            tab
        })
    };
    let temp = tempfile::tempdir().unwrap();
    let socket = unique_socket_path("favicon-fail");
    let engine = FaviconScriptedEngine::spawn(socket.clone(), Arc::clone(&build));
    let runtime = BrowserRuntime::new(runtime_config(&temp, &socket));
    let state = runtime.ensure_started(|| {
        Ok(BrowserLaunch::Connect {
            socket_path: socket.clone(),
        })
    });
    assert!(state.connected);

    let open = |path: &str| {
        let tab = runtime
            .create_tab(&BrowserCreateTabRequest {
                url: Some(format!("{}{path}", server.base)),
                width_pt: Some(800.0),
                height_pt: Some(600.0),
                scale: Some(1.0),
            })
            .unwrap();
        wait_until(|| {
            runtime
                .state()
                .tabs
                .iter()
                .any(|candidate| candidate.id == tab.id && candidate.title == "Fav")
        });
        tab.id
    };

    // Explicit favicon URL returning a 200 non-image body fails closed.
    let bad_id = open("/bad-icon");
    wait_until(|| server.count("/invalid.png") == 1);
    thread::sleep(Duration::from_millis(120));
    assert_eq!(
        runtime
            .state()
            .tabs
            .iter()
            .find(|tab| tab.id == bad_id)
            .and_then(|tab| tab.favicon.clone()),
        None
    );
    // A second tab on the same origin does not refetch the failed URL.
    let bad_again = open("/bad-icon-2");
    thread::sleep(Duration::from_millis(80));
    assert_eq!(server.count("/invalid.png"), 1);
    assert_eq!(
        runtime
            .state()
            .tabs
            .iter()
            .find(|tab| tab.id == bad_again)
            .and_then(|tab| tab.favicon.clone()),
        None
    );

    // No engine URL and no /favicon.ico on the server: 404 leaves None.
    let plain_id = open("/plain");
    wait_until(|| server.count("/favicon.ico") >= 1);
    thread::sleep(Duration::from_millis(120));
    assert_eq!(
        runtime
            .state()
            .tabs
            .iter()
            .find(|tab| tab.id == plain_id)
            .and_then(|tab| tab.favicon.clone()),
        None
    );

    // Invalid engine data URL is rejected (fallback already failed -> None).
    let bad_engine_id = open("/engine-bad");
    thread::sleep(Duration::from_millis(80));
    assert_eq!(
        runtime
            .state()
            .tabs
            .iter()
            .find(|tab| tab.id == bad_engine_id)
            .and_then(|tab| tab.favicon.clone()),
        None
    );

    // Validated engine PNG data URL propagates without fabricated data.
    let good_engine_id = open("/engine-good");
    wait_until(|| {
        runtime.state().tabs.iter().any(|tab| {
            tab.id == good_engine_id && tab.favicon.as_deref() == Some(valid_data_url.as_str())
        })
    });
    runtime.shutdown();
    drop(runtime);
    engine.join();
}
