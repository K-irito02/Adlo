#![allow(clippy::all)]
use super::suspend::SuspendPolicy;
use super::*;
use serde_json::json;
use std::collections::BTreeSet;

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
        "adlo-suspend-{label}-{}-{nanos}.sock",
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
    fn spawn(socket: PathBuf) -> Self {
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
                        send_line(
                            &mut writer,
                            &json!({
                                "type": "tab_update",
                                "tab": {
                                    "tab_id": tab_id,
                                    "url": value["url"].as_str().unwrap_or(""),
                                    "title": "Start",
                                    "loading": false,
                                    "can_go_back": false,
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

    fn received(&self, kind: &str) -> Vec<Value> {
        self.received
            .lock()
            .unwrap()
            .iter()
            .filter(|value| value.get("type").and_then(Value::as_str) == Some(kind))
            .cloned()
            .collect()
    }
}

fn wait_until(mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(4);
    while Instant::now() < deadline {
        if predicate() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("condition was not satisfied before timeout");
}

#[test]
fn idle_inactive_tab_hibernates_closes_cef_and_resumes_on_focus() {
    let temp = tempfile::tempdir().unwrap();
    let socket = unique_socket_path("idle");
    let engine = FakeEngine::spawn(socket.clone());
    let runtime = BrowserRuntime::new(
        BrowserRuntimeConfig::new(temp.path().join("data"))
            .with_socket_path(&socket)
            .with_timeouts(Duration::from_secs(2), Duration::from_millis(10)),
    );
    runtime.set_suspend_policy(80, false, Vec::new());
    let state = runtime.ensure_started(|| {
        Ok(BrowserLaunch::Connect {
            socket_path: socket.clone(),
        })
    });
    assert!(state.connected);

    let first = runtime
        .create_tab(&BrowserCreateTabRequest {
            url: Some("https://a.test/".into()),
            width_pt: Some(400.0),
            height_pt: Some(300.0),
            scale: Some(1.0),
        })
        .unwrap();
    let second = runtime
        .create_tab(&BrowserCreateTabRequest {
            url: Some("https://b.test/".into()),
            width_pt: Some(400.0),
            height_pt: Some(300.0),
            scale: Some(1.0),
        })
        .unwrap();
    assert_eq!(second.engine_id, Some(2));

    wait_until(|| runtime.is_suspended(&first.id));
    let state = runtime.state();
    assert_eq!(state.tabs.len(), 2, "suspended tab metadata stays visible");
    assert_eq!(state.active_tab_id.as_deref(), Some(second.id.as_str()));
    assert!(!runtime.is_suspended(&second.id));
    let closed = engine.received("close_tab");
    assert_eq!(
        closed.first().and_then(|value| value["tab_id"].as_u64()),
        Some(1),
        "only the inactive tab's CEF browser closes"
    );
    assert!(runtime.frame(&first.id, None).is_none());

    runtime.focus(&first.id).unwrap();
    wait_until(|| !runtime.is_suspended(&first.id));
    wait_until(|| {
        engine
            .received("open_tab")
            .iter()
            .filter(|value| {
                value["tab_id"].as_u64() == Some(1) && value["url"] == "https://a.test/"
            })
            .count()
            == 2
    });
    let reopened: Vec<Value> = engine
        .received("open_tab")
        .into_iter()
        .filter(|value| value["tab_id"].as_u64() == Some(1) && value["url"] == "https://a.test/")
        .collect();
    assert_eq!(
        reopened.len(),
        2,
        "initial open plus one resume open recreate the real engine browser"
    );
    wait_until(|| {
        engine
            .received("focus_tab")
            .iter()
            .any(|value| value["tab_id"].as_u64() == Some(1) && value["focused"] == true)
    });
    let focus_ids: BTreeSet<u64> = engine
        .received("focus_tab")
        .iter()
        .filter(|value| value["focused"] == true)
        .filter_map(|value| value["tab_id"].as_u64())
        .collect();
    assert!(focus_ids.contains(&1));

    runtime.shutdown();
    drop(runtime);
    engine.handle.unwrap().join().unwrap();
}

#[test]
fn whitelist_and_active_protection_skip_suspend() {
    let policy = SuspendPolicy {
        idle_ms: 60,
        whitelist_enabled: true,
        whitelist: vec!["https://keep.test/".into()],
    }
    .sanitize();
    assert!(policy.whitelists("https://keep.test/page"));
    assert!(!policy.whitelists("https://other.test/"));
    assert!(!policy.whitelists("javascript:alert(1)"));
}
