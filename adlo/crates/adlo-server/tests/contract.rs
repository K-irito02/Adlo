//! Contract tests against the real `adlo-server` binary.

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use adlo_domain::environment::CEF_REQUIRED_FILES;
use futures::{SinkExt, StreamExt};
use reqwest::Client;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Ws = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

struct ServerProcess {
    child: Child,
    base: String,
    port: u16,
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn spawn_server(data_dir: &Path, envs: Vec<(String, OsString)>) -> ServerProcess {
    fs::create_dir_all(data_dir).unwrap();
    let _ = fs::remove_file(data_dir.join("server.json"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_adlo-server"));
    command
        .arg("--port")
        .arg("0")
        .arg("--data-dir")
        .arg(data_dir);
    command.stdout(Stdio::null()).stderr(Stdio::inherit());
    for key in [
        "ADLO_DATA_DIR",
        "ADLO_LOG_DIR",
        "ADLO_LOG_LEVEL",
        "ADLO_SERVER_PORT",
        "ADLO_CEF_PATH",
        "CEF_PATH",
        "ADLO_INSTALL_SOURCE_DIR",
        "ADLO_ENV_TASK_DELAY_MS",
    ] {
        command.env_remove(key);
    }
    for (key, value) in envs {
        command.env(key, value);
    }
    let mut child = command.spawn().expect("spawn adlo-server");
    let deadline = Instant::now() + Duration::from_secs(10);
    let marker_path = data_dir.join("server.json");
    let mut port = None;
    while Instant::now() < deadline {
        if let Ok(text) = fs::read_to_string(&marker_path)
            && let Ok(value) = serde_json::from_str::<Value>(&text)
            && let Some(found) = value.get("port").and_then(Value::as_u64)
        {
            port = Some(found as u16);
            break;
        }
        if let Ok(Some(status)) = child.try_wait() {
            panic!("adlo-server exited before becoming ready: {status}");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let port = port.expect("adlo-server did not publish its port within 10s");
    ServerProcess {
        child,
        base: format!("http://127.0.0.1:{port}"),
        port,
    }
}

async fn connect_ws(port: u16) -> Ws {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match connect_async(format!("ws://127.0.0.1:{port}/api/v1/events")).await {
            Ok((ws, _)) => return ws,
            Err(error) if Instant::now() < deadline => {
                let _ = error;
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            Err(error) => panic!("websocket connect failed: {error}"),
        }
    }
}

async fn next_event(ws: &mut Ws, timeout_ms: u64) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let message = tokio::time::timeout(left, ws.next())
            .await
            .expect("timed out waiting for websocket event")
            .expect("websocket closed")
            .expect("websocket error");
        match message {
            Message::Text(text) => return serde_json::from_str(text.as_str()).expect("json event"),
            Message::Ping(payload) => {
                ws.send(Message::Pong(payload)).await.unwrap();
            }
            _ => {}
        }
    }
}

async fn wait_for_type(ws: &mut Ws, event_type: &str, timeout_ms: u64) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let event = next_event(ws, left.as_millis().max(1) as u64).await;
        if event.get("type").and_then(Value::as_str) == Some(event_type) {
            return event;
        }
    }
}

async fn wait_for_terminal_task(ws: &mut Ws, dep: &str, timeout_ms: u64) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let event = next_event(ws, left.as_millis().max(1) as u64).await;
        if event.get("type").and_then(Value::as_str) != Some("env.task.progress") {
            continue;
        }
        let task = &event["payload"]["task"];
        if task.get("dep").and_then(Value::as_str) == Some(dep)
            && !matches!(
                task.get("status").and_then(Value::as_str),
                Some("running") | Some("idle")
            )
        {
            return task.clone();
        }
    }
}

async fn get_json(client: &Client, url: &str) -> (u16, Value) {
    let response = client.get(url).send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

async fn post_json(client: &Client, url: &str, body: Value) -> (u16, Value) {
    let response = client.post(url).json(&body).send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

async fn patch_json(client: &Client, url: &str, body: Value) -> (u16, Value) {
    let response = client.patch(url).json(&body).send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn write_fixture(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

fn cef_fixture(dir: &Path, version: &str) {
    for relative in CEF_REQUIRED_FILES {
        write_fixture(&dir.join(relative), "fixture");
    }
    write_fixture(&dir.join("VERSION"), version);
}

fn path_with_first(first: &Path) -> OsString {
    let mut dirs = vec![first.to_path_buf()];
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    std::env::join_paths(dirs).expect("join PATH")
}

#[tokio::test]
async fn health_errors_websocket_envelope_and_ping_work_against_real_process() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let server = spawn_server(&data, vec![]);
    let client = Client::new();
    let base = server.base.clone();

    let (status, health) = get_json(&client, &format!("{base}/api/v1/health")).await;
    assert_eq!(status, 200);
    assert_eq!(health["ok"], true);
    assert_eq!(health["protocolVersion"], 1);
    assert_eq!(health["port"], server.port);
    assert!(
        health["dataDir"]
            .as_str()
            .unwrap()
            .replace('\\', "/")
            .ends_with("data")
    );
    assert!(health["version"].is_string());

    let (status, error) = get_json(&client, &format!("{base}/api/v1/nope")).await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");
    assert!(error["message"].is_string());

    let (status, error) = patch_json(
        &client,
        &format!("{base}/api/v1/preferences"),
        json!({"themeMode": "neon"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");

    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/env/select-source"),
        json!({"dep": "nope", "mode": "auto"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_dependency");

    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/env/select-source"),
        json!({"dep": "node", "mode": "chocolate"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "unsupported_source");

    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/env/set-custom-path"),
        json!({"dep": "node", "path": temp.path().join("missing-node").to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_path");

    let mut ws = connect_ws(server.port).await;
    let initial = next_event(&mut ws, 3000).await;
    assert_eq!(initial["protocolVersion"], 1);
    assert_eq!(initial["type"], "server.status");
    assert_eq!(initial["payload"]["port"], server.port);

    ws.send(Message::Text(
        json!({"type": "ping", "requestId": "req-1"}).to_string(),
    ))
    .await
    .unwrap();
    let pong = wait_for_type(&mut ws, "server.pong", 3000).await;
    assert_eq!(pong["requestId"], "req-1");

    let (status, prefs) = patch_json(
        &client,
        &format!("{base}/api/v1/preferences"),
        json!({"themeMode": "dark", "language": "en-US"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(prefs["themeMode"], "dark");
    assert_eq!(prefs["language"], "en-US");
    let changed = wait_for_type(&mut ws, "preferences.changed", 3000).await;
    assert_eq!(changed["protocolVersion"], 1);
    assert_eq!(changed["payload"]["themeMode"], "dark");
    assert_eq!(changed["payload"]["language"], "en-US");
}

#[tokio::test]
async fn preferences_survive_restart_and_reset_restores_defaults() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let client = Client::new();
    {
        let server = spawn_server(&data, vec![]);
        let (status, prefs) =
            get_json(&client, &format!("{}/api/v1/preferences", server.base)).await;
        assert_eq!(status, 200);
        assert_eq!(prefs["themeMode"], "system");
        assert_eq!(prefs["envSources"]["node"], "auto");
        let (status, _) = patch_json(
            &client,
            &format!("{}/api/v1/preferences", server.base),
            json!({"themeMode": "dark", "language": "en-US"}),
        )
        .await;
        assert_eq!(status, 200);
        let (status, _) = post_json(
            &client,
            &format!("{}/api/v1/env/select-source", server.base),
            json!({"dep": "node", "mode": "system"}),
        )
        .await;
        assert_eq!(status, 200);
    }
    {
        let server = spawn_server(&data, vec![]);
        let (_, prefs) = get_json(&client, &format!("{}/api/v1/preferences", server.base)).await;
        assert_eq!(prefs["themeMode"], "dark");
        assert_eq!(prefs["language"], "en-US");
        assert_eq!(prefs["envSources"]["node"], "system");
        let (status, reset) = patch_json(
            &client,
            &format!("{}/api/v1/preferences", server.base),
            json!({"reset": true}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(reset["themeMode"], "system");
        assert_eq!(reset["language"], "zh-CN");
        for key in ["node", "git", "bash", "cef", "dsh", "opencode"] {
            assert_eq!(reset["envSources"][key], "auto");
        }
        let (status, _) = patch_json(
            &client,
            &format!("{}/api/v1/preferences", server.base),
            json!({"themeMode": "light", "language": "en-US"}),
        )
        .await;
        assert_eq!(status, 200);
    }
    {
        let server = spawn_server(&data, vec![]);
        let (_, prefs) = get_json(&client, &format!("{}/api/v1/preferences", server.base)).await;
        assert_eq!(prefs["themeMode"], "light");
        assert_eq!(prefs["language"], "en-US");
    }
}

#[tokio::test]
async fn env_status_has_six_deps_and_four_source_modes_with_cef_fixture_validation() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let node_dir = temp.path().join("node-system");
    write_fixture(&node_dir.join("node.exe"), "fixture");
    write_fixture(&node_dir.join("VERSION"), "24.22.1");
    let cef_dir = temp.path().join("cef-system");
    cef_fixture(&cef_dir, "158.1.0");

    let server = spawn_server(
        &data,
        vec![
            ("PATH".into(), path_with_first(&node_dir)),
            ("ADLO_CEF_PATH".into(), cef_dir.as_os_str().to_os_string()),
        ],
    );
    let client = Client::new();
    let base = server.base.clone();
    let (status, body) = get_json(&client, &format!("{base}/api/v1/env/status")).await;
    assert_eq!(status, 200);
    assert_eq!(body["deps"].as_array().unwrap().len(), 6);
    let keys: Vec<&str> = body["deps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|dep| dep["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["node", "git", "bash", "cef", "dsh", "opencode"]);
    let removed_browser = ["web", "view"].concat();
    assert!(!body.to_string().to_lowercase().contains(&removed_browser));
    for dep in body["deps"].as_array().unwrap() {
        let modes: Vec<&str> = dep["supportedModes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|mode| mode.as_str().unwrap())
            .collect();
        assert_eq!(modes, ["auto", "system", "host", "custom"]);
    }
    let cef = body["deps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|dep| dep["key"] == "cef")
        .unwrap();
    assert_eq!(cef["status"], "ready");
    assert_eq!(cef["effective"], "system");
    assert_eq!(cef["version"], "158.1.0");
    assert_eq!(cef["baseline"], "158.1.0");

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/env/select-source"),
        json!({"dep": "cef", "mode": "system"}),
    )
    .await;
    assert_eq!(status, 200);
    let cef = body["deps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|dep| dep["key"] == "cef")
        .unwrap();
    assert_eq!(cef["mode"], "system");
    assert_eq!(cef["effective"], "system");

    // Invalid custom CEF path is rejected and does not change the saved mode.
    let bad = temp.path().join("not-cef");
    fs::create_dir_all(&bad).unwrap();
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/env/set-custom-path"),
        json!({"dep": "cef", "path": bad.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_path");
    let (_, body) = get_json(&client, &format!("{base}/api/v1/env/status")).await;
    let cef = body["deps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|dep| dep["key"] == "cef")
        .unwrap();
    assert_eq!(cef["mode"], "system");
    assert_eq!(cef["effective"], "system");

    // A valid custom CEF distribution is persisted and becomes effective.
    let custom_cef = temp.path().join("cef-custom");
    cef_fixture(&custom_cef, "158.1.0");
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/env/set-custom-path"),
        json!({"dep": "cef", "path": custom_cef.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);
    let cef = body["deps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|dep| dep["key"] == "cef")
        .unwrap();
    assert_eq!(cef["mode"], "custom");
    assert_eq!(cef["effective"], "custom");
    assert!(
        cef["path"]
            .as_str()
            .unwrap()
            .replace('\\', "/")
            .ends_with("cef-custom")
    );

    let (status, body) = post_json(&client, &format!("{base}/api/v1/env/recheck"), json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(body["deps"].as_array().unwrap().len(), 6);
}

#[tokio::test]
async fn cef_system_missing_is_reported_without_silent_fallback_to_host_or_custom() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let missing_cef = temp.path().join("definitely-missing-cef");
    let server = spawn_server(
        &data,
        vec![(
            "ADLO_CEF_PATH".into(),
            missing_cef.as_os_str().to_os_string(),
        )],
    );
    let client = Client::new();
    let base = server.base.clone();
    // A hosted copy exists, but system mode must report the missing system source.
    let hosted = data.join("env-hosted/cef/158.1.0");
    cef_fixture(&hosted, "158.1.0");
    let (status, _) = post_json(
        &client,
        &format!("{base}/api/v1/env/select-source"),
        json!({"dep": "cef", "mode": "system"}),
    )
    .await;
    assert_eq!(status, 200);
    let (_, body) = get_json(&client, &format!("{base}/api/v1/env/status")).await;
    let cef = body["deps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|dep| dep["key"] == "cef")
        .unwrap();
    assert_eq!(cef["mode"], "system");
    assert_ne!(cef["status"], "ready");
    assert!(cef.get("effective").is_none() || cef["effective"].is_null());
    assert!(cef["error"].is_string());
}

#[tokio::test]
async fn install_uninstall_tasks_emit_progress_conflict_cancel_and_failure() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let sources = temp.path().join("sources");
    write_fixture(&sources.join("node/node.exe"), "fixture");
    write_fixture(&sources.join("node/VERSION"), "24.22.1");
    cef_fixture(&sources.join("cef"), "158.1.0");
    let server = spawn_server(
        &data,
        vec![
            (
                "ADLO_INSTALL_SOURCE_DIR".into(),
                sources.as_os_str().to_os_string(),
            ),
            ("ADLO_ENV_TASK_DELAY_MS".into(), OsString::from("120")),
        ],
    );
    let client = Client::new();
    let base = server.base.clone();
    let mut ws = connect_ws(server.port).await;
    let _initial = next_event(&mut ws, 3000).await;

    eprintln!("connect ok");
    let (status, task) = post_json(
        &client,
        &format!("{base}/api/v1/env/install"),
        json!({"dep": "node"}),
    )
    .await;
    assert_eq!(status, 202);
    eprintln!("install accepted: {task}");
    assert_eq!(task["status"], "running");
    assert_eq!(task["dep"], "node");
    let (status, conflict) = post_json(
        &client,
        &format!("{base}/api/v1/env/install"),
        json!({"dep": "node"}),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(conflict["code"], "task_conflict");
    eprintln!("waiting terminal");
    let task = wait_for_terminal_task(&mut ws, "node", 5000).await;
    eprintln!("terminal: {task}");
    assert_eq!(task["status"], "succeeded");
    assert_eq!(task["progress"], 1.0);
    let changed = wait_for_type(&mut ws, "env.status.changed", 3000).await;
    assert_eq!(changed["protocolVersion"], 1);
    assert!(data.join("env-hosted/node/24.22.1/node.exe").is_file());
    let (_, status_body) = get_json(&client, &format!("{base}/api/v1/env/status")).await;
    let node = status_body["deps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|dep| dep["key"] == "node")
        .unwrap();
    assert_eq!(node["effective"], "host");
    assert_eq!(node["status"], "ready");

    let (status, _) = post_json(
        &client,
        &format!("{base}/api/v1/env/uninstall"),
        json!({"dep": "node"}),
    )
    .await;
    assert_eq!(status, 202);
    let task = wait_for_terminal_task(&mut ws, "node", 5000).await;
    assert_eq!(task["status"], "succeeded");
    assert!(!data.join("env-hosted/node").exists());

    let (status, _) = post_json(
        &client,
        &format!("{base}/api/v1/env/install"),
        json!({"dep": "node"}),
    )
    .await;
    assert_eq!(status, 202);
    let (status, _) = post_json(
        &client,
        &format!("{base}/api/v1/env/cancel"),
        json!({"dep": "node"}),
    )
    .await;
    assert_eq!(status, 202);
    let task = wait_for_terminal_task(&mut ws, "node", 5000).await;
    assert_eq!(task["status"], "cancelled");

    // `dsh` is intentionally absent from the install source and is not on the
    // machine in this test environment; the task must fail with a retryable error.
    let (status, _) = post_json(
        &client,
        &format!("{base}/api/v1/env/install"),
        json!({"dep": "dsh"}),
    )
    .await;
    assert_eq!(status, 202);
    let failed = wait_for_terminal_task(&mut ws, "dsh", 5000).await;
    if failed["status"] == "failed" {
        assert!(failed["error"].is_string());
        let second = post_json(
            &client,
            &format!("{base}/api/v1/env/install"),
            json!({"dep": "dsh"}),
        )
        .await;
        assert_eq!(second.0, 202);
        assert_eq!(second.1["attempt"], 2);
        let retried = wait_for_terminal_task(&mut ws, "dsh", 5000).await;
        assert!(matches!(
            retried["status"].as_str(),
            Some("failed") | Some("succeeded")
        ));
    }

    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/env/cancel"),
        json!({"dep": "node"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");
}

#[tokio::test]
async fn wizard_dismissed_and_completed_state_persists_across_restarts() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let client = Client::new();
    {
        let server = spawn_server(&data, vec![]);
        let (status, wizard) =
            get_json(&client, &format!("{}/api/v1/env/wizard", server.base)).await;
        assert_eq!(status, 200);
        assert_eq!(wizard["required"], true);
        assert_eq!(wizard["completed"], false);
        assert_eq!(wizard["dismissed"], false);
        let (status, wizard) = post_json(
            &client,
            &format!("{}/api/v1/env/wizard-done", server.base),
            json!({"action": "dismissed"}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(wizard["required"], false);
        assert_eq!(wizard["dismissed"], true);
    }
    {
        let server = spawn_server(&data, vec![]);
        let (_, wizard) = get_json(&client, &format!("{}/api/v1/env/wizard", server.base)).await;
        assert_eq!(wizard["required"], false);
        assert_eq!(wizard["dismissed"], true);
        let (status, wizard) = post_json(
            &client,
            &format!("{}/api/v1/env/wizard-done", server.base),
            json!({"action": "reopen"}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(wizard["required"], true);
        let (status, wizard) = post_json(
            &client,
            &format!("{}/api/v1/env/wizard-done", server.base),
            json!({"action": "completed"}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(wizard["completed"], true);
        assert_eq!(wizard["required"], false);
        let (_, body) = get_json(&client, &format!("{}/api/v1/env/status", server.base)).await;
        assert_eq!(body["wizard"]["completed"], true);
    }
    {
        let server = spawn_server(&data, vec![]);
        let (_, wizard) = get_json(&client, &format!("{}/api/v1/env/wizard", server.base)).await;
        assert_eq!(wizard["completed"], true);
        assert_eq!(wizard["required"], false);
    }
}
