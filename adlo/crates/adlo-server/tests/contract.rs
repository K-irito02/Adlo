//! Contract tests against the real `adlo-server` binary.

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Write as IoWrite};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(unix)]
use std::os::unix::net::UnixListener as ContractUnixListener;
#[cfg(windows)]
use uds_windows::UnixListener as ContractUnixListener;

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
        "ADLO_BROWSER_ENGINE",
        "ADLO_BROWSER_SOCKET",
        "ADLO_BROWSER_DOWNLOAD_OPENER_LOG",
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

async fn connect_ws_ready(port: u16) -> (Ws, Value) {
    let mut ws = connect_ws(port).await;
    let initial = next_event(&mut ws, 3000).await;
    assert_eq!(initial["type"], "server.status");
    (ws, initial)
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

async fn put_json(client: &Client, url: &str, body: Value) -> (u16, Value) {
    let response = client.put(url).json(&body).send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn write_fixture(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

fn run_git(workspace: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(args)
        .status()
        .expect("spawn git");
    assert!(status.success(), "git {args:?} failed");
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

    let (mut ws, initial) = connect_ws_ready(server.port).await;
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
        assert_eq!(reset["language"], "system");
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
async fn ui_state_survives_restart_and_ignores_older_revisions() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let client = Client::new();
    {
        let server = spawn_server(&data, vec![]);
        let url = format!("{}/api/v1/ui-state", server.base);
        let (status, state) = get_json(&client, &url).await;
        assert_eq!(status, 200);
        assert_eq!(state["revision"], 0);
        assert!(state["shell"].is_null());
        assert!(state["plugins"].is_null());

        let shell = json!({
            "leftCollapsed": true,
            "rightWidth": 420.0,
            "centerTabs": [{"id": "center-1", "kind": "launcher"}]
        });
        let plugins = json!({
            "navigatorMode": "list",
            "navigatorWidth": 240.0,
            "categories": [{"id": "cat-1", "name": "Work", "parent": null}],
            "categoryByPlugin": {"dev.example.alpha": "cat-1"},
            "categoryExpanded": {"cat-1": false},
            "categoryOrder": {"cat-1": ["plugin:dev.example.alpha"]},
            "statusFilter": ["enabled"],
            "toolbarVisible": {"dev.example.alpha": {"center": true, "panel": false}}
        });
        let (status, saved) = put_json(
            &client,
            &url,
            json!({"revision": 2, "shell": shell, "plugins": plugins}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(saved["revision"], 2);
        assert_eq!(saved["shell"]["leftCollapsed"], true);
        assert_eq!(saved["plugins"]["navigatorMode"], "list");
        assert_eq!(saved["plugins"]["categories"][0]["name"], "Work");

        let (status, stale) = put_json(
            &client,
            &url,
            json!({"revision": 1, "shell": {"leftCollapsed": false}}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(stale["revision"], 2, "an older worker write must not win");
        assert_eq!(stale["shell"]["leftCollapsed"], true);
    }
    assert!(data.join("ui-state.json").is_file());
    {
        let server = spawn_server(&data, vec![]);
        let url = format!("{}/api/v1/ui-state", server.base);
        let (status, state) = get_json(&client, &url).await;
        assert_eq!(status, 200);
        assert_eq!(state["revision"], 2);
        assert_eq!(state["shell"]["rightWidth"], 420.0);
        assert_eq!(state["shell"]["centerTabs"][0]["id"], "center-1");
        assert_eq!(state["plugins"]["navigatorMode"], "list");
        assert_eq!(
            state["plugins"]["categoryByPlugin"]["dev.example.alpha"],
            "cat-1"
        );
        assert_eq!(
            state["plugins"]["toolbarVisible"]["dev.example.alpha"]["center"],
            true
        );
    }
}

#[tokio::test]
async fn clipboard_search_assets_edit_events_and_clear_work_against_real_process() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let clipboard = data.join("clipboard");
    fs::create_dir_all(clipboard.join("html")).unwrap();
    fs::write(
        clipboard.join("history.json"),
        r#"{"items":[
            {"id":"a","kind":"text","content":"Alpha Beta","createdAt":1},
            {"id":"h","kind":"html","content":"rich plain","createdAt":2,"htmlFile":"html/h.html"}
        ]}"#,
    )
    .unwrap();
    fs::write(clipboard.join("html").join("h.html"), "<b>rich</b>").unwrap();
    let client = Client::new();
    {
        let server = spawn_server(&data, vec![]);
        let base = format!("{}/api/v1/clipboard", server.base);
        let (mut ws, _initial) = connect_ws_ready(server.port).await;
        let (status, list) = get_json(&client, &format!("{base}/list?limit=500")).await;
        assert_eq!(status, 200);
        assert_eq!(list["total"], 2);
        assert_eq!(list["items"][0]["id"], "h");
        assert_eq!(list["kindCounts"]["text"], 1);
        assert_eq!(list["kindCounts"]["html"], 1);

        let (_, search) =
            get_json(&client, &format!("{base}/list?query=Alpha&matchCase=true")).await;
        assert_eq!(search["total"], 1);
        assert_eq!(search["items"][0]["id"], "a");
        let (_, no_match) = get_json(&client, &format!("{base}/list?query=(&useRegex=true")).await;
        assert_eq!(no_match["total"], 0);
        let (_, page) = get_json(&client, &format!("{base}/list?limit=1&offset=1")).await;
        assert_eq!(page["items"][0]["id"], "a");
        assert_eq!(page["hasMore"], false);

        let html = client
            .get(format!("{base}/items/h/html"))
            .send()
            .await
            .unwrap();
        assert_eq!(html.status().as_u16(), 200);
        assert_eq!(
            html.headers()
                .get("content-type")
                .unwrap()
                .to_str()
                .unwrap(),
            "text/plain; charset=utf-8"
        );
        assert_eq!(html.text().await.unwrap(), "<b>rich</b>");

        let (status, updated) = post_json(
            &client,
            &format!("{base}/update"),
            json!({"id": "a", "content": "Changed text"}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(updated["content"], "Changed text");
        let event = wait_for_type(&mut ws, "clipboard.changed", 3000).await;
        assert_eq!(event["payload"]["operation"], "updated");
        assert_eq!(event["payload"]["itemId"], "a");
    }
    {
        let server = spawn_server(&data, vec![]);
        let base = format!("{}/api/v1/clipboard", server.base);
        let (_, list) = get_json(&client, &format!("{base}/list?limit=500")).await;
        assert_eq!(list["items"][1]["content"], "Changed text");
        let (status, removed) =
            post_json(&client, &format!("{base}/remove"), json!({"id": "h"})).await;
        assert_eq!(status, 200);
        assert_eq!(removed, true);
        let (status, cleared) = post_json(&client, &format!("{base}/clear"), json!({})).await;
        assert_eq!(status, 200);
        assert_eq!(cleared, 1);
        let (_, after) = get_json(&client, &format!("{base}/list?limit=500")).await;
        assert_eq!(after["total"], 0);
        let missing = client
            .get(format!("{base}/items/h/html"))
            .send()
            .await
            .unwrap();
        assert_eq!(missing.status().as_u16(), 404);
    }
}

#[tokio::test]
async fn sysmon_snapshot_returns_real_cpu_memory_disk_network_process_data() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let server = spawn_server(&data, vec![]);
    let client = Client::new();
    let url = format!("{}/api/v1/sysmon/snapshot", server.base);
    let (status, first) = get_json(&client, &url).await;
    assert_eq!(status, 200);
    assert!(first["cpuTotal"].is_number());
    assert!(
        first["cpuPerCore"]
            .as_array()
            .is_some_and(|cores| !cores.is_empty())
    );
    assert!(first["memoryTotal"].is_number());
    assert!(
        first["processes"]
            .as_array()
            .is_some_and(|items| !items.is_empty())
    );
    assert!(first["disks"].is_array());
    assert!(first["networks"].is_array());
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let (status, second) = get_json(&client, &url).await;
    assert_eq!(status, 200);
    assert!(second["uptimeSecs"].is_number());
    assert!(second["processes"].is_array());
}

#[tokio::test]
async fn workspace_open_add_tree_persist_and_reject_traversal() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let workspace_a = temp.path().join("workspace-a");
    let workspace_b = temp.path().join("workspace-b");
    fs::create_dir_all(workspace_a.join("src")).unwrap();
    fs::write(workspace_a.join("README.md"), "a").unwrap();
    fs::write(workspace_a.join("src").join("main.rs"), "fn main() {}").unwrap();
    fs::create_dir_all(&workspace_b).unwrap();
    let client = Client::new();
    {
        let server = spawn_server(&data, vec![]);
        let base = format!("{}/api/v1/workspace", server.base);
        let (status, current) = get_json(&client, &format!("{base}/current")).await;
        assert_eq!(status, 200);
        assert!(current.is_null());

        let (status, opened) = post_json(
            &client,
            &format!("{base}/open"),
            json!({"workspacePath": workspace_a.to_string_lossy(), "create": false}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(opened["name"], "workspace-a");
        assert_eq!(opened["rootPath"], opened["path"]);
        let workspace_id = opened["id"].as_str().unwrap().to_string();
        let (_, current) = get_json(&client, &format!("{base}/current")).await;
        assert_eq!(current["id"], workspace_id);

        let (status, tree) = get_json(&client, &format!("{base}/tree")).await;
        assert_eq!(status, 200);
        assert_eq!(tree["children"][0]["path"], "src");
        assert_eq!(tree["children"][0]["kind"], "directory");
        assert_eq!(tree["children"][1]["name"], "README.md");
        let (_, src) = get_json(&client, &format!("{base}/tree?relativePath=src")).await;
        assert_eq!(src["children"][0]["path"], "src/main.rs");
        let (status, _) = get_json(&client, &format!("{base}/tree?relativePath=../")).await;
        assert_eq!(status, 400);

        let (status, added) = post_json(
            &client,
            &format!("{base}/add"),
            json!({"workspacePath": workspace_b.to_string_lossy()}),
        )
        .await;
        assert_eq!(status, 200);
        assert_ne!(added["id"], workspace_id);
        let (status, list) = get_json(&client, &format!("{base}/list")).await;
        assert_eq!(status, 200);
        let registered = list.as_array().unwrap();
        assert_eq!(registered.len(), 2);
        assert!(registered.iter().any(|item| item["id"] == workspace_id));
        assert!(registered.iter().any(|item| item["id"] == added["id"]));
        let (_, current) = get_json(&client, &format!("{base}/current")).await;
        assert_eq!(current["id"], workspace_id, "add does not activate");

        let (status, opened) = post_json(
            &client,
            &format!("{base}/open"),
            json!({"workspacePath": workspace_b.to_string_lossy()}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(opened["name"], "workspace-b");
    }
    {
        let server = spawn_server(&data, vec![]);
        let base = format!("{}/api/v1/workspace", server.base);
        let (_, current) = get_json(&client, &format!("{base}/current")).await;
        assert_eq!(current["name"], "workspace-b");
        let (status, cleared) =
            post_json(&client, &format!("{base}/clear-current"), json!({})).await;
        assert_eq!(status, 200);
        assert_eq!(cleared, true);
        let (_, current) = get_json(&client, &format!("{base}/current")).await;
        assert!(current.is_null());
        let (status, _) = get_json(&client, &format!("{base}/tree")).await;
        assert_eq!(status, 404);
    }
}

#[tokio::test]
async fn workspace_remove_clears_current_and_persists_without_deleting_files() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let workspace_a = temp.path().join("workspace-a");
    let workspace_b = temp.path().join("workspace-b");
    fs::create_dir_all(&workspace_a).unwrap();
    fs::write(workspace_a.join("keep.txt"), "keep me").unwrap();
    fs::create_dir_all(&workspace_b).unwrap();
    let client = Client::new();
    {
        let server = spawn_server(&data, vec![]);
        let base = format!("{}/api/v1/workspace", server.base);
        let (status, opened) = post_json(
            &client,
            &format!("{base}/open"),
            json!({"workspacePath": workspace_a.to_string_lossy()}),
        )
        .await;
        assert_eq!(status, 200);
        let a_id = opened["id"].as_str().unwrap().to_string();
        let (status, added) = post_json(
            &client,
            &format!("{base}/add"),
            json!({"workspacePath": workspace_b.to_string_lossy()}),
        )
        .await;
        assert_eq!(status, 200);
        let b_id = added["id"].as_str().unwrap().to_string();

        let (status, removed_b) =
            post_json(&client, &format!("{base}/remove"), json!({"id": b_id})).await;
        assert_eq!(status, 200);
        assert_eq!(removed_b["removed"], true);
        assert_eq!(removed_b["current"]["id"], a_id);
        assert_eq!(removed_b["workspaces"].as_array().unwrap().len(), 1);
        assert!(
            workspace_b.is_dir(),
            "removal must not delete the directory"
        );

        let (status, removed_a) =
            post_json(&client, &format!("{base}/remove"), json!({"id": a_id})).await;
        assert_eq!(status, 200);
        assert_eq!(removed_a["removed"], true);
        assert!(removed_a["current"].is_null());
        assert!(removed_a["workspaces"].as_array().unwrap().is_empty());
        assert!(workspace_a.join("keep.txt").is_file());
        let (status, again) =
            post_json(&client, &format!("{base}/remove"), json!({"id": a_id})).await;
        assert_eq!(status, 200);
        assert_eq!(again["removed"], false);
    }
    {
        let server = spawn_server(&data, vec![]);
        let base = format!("{}/api/v1/workspace", server.base);
        let (_, current) = get_json(&client, &format!("{base}/current")).await;
        assert!(current.is_null());
        let (_, list) = get_json(&client, &format!("{base}/list")).await;
        assert!(list.as_array().unwrap().is_empty());
    }
}

#[tokio::test]
async fn workspace_git_status_and_local_init_follow_real_repository_state() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let workspace = temp.path().join("workspace-git");
    fs::create_dir_all(&workspace).unwrap();
    fs::write(workspace.join("readme.txt"), "before\n").unwrap();
    let client = Client::new();
    let server = spawn_server(&data, vec![]);
    let api = format!("{}/api/v1/workspace", server.base);
    let (status, opened) = post_json(
        &client,
        &format!("{api}/open"),
        json!({"workspacePath": workspace.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);
    assert!(opened["id"].is_string());

    let (status, before) = post_json(&client, &format!("{api}/git/status"), json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(before["isRepo"], false);
    assert_eq!(before["staged"], json!([]));
    assert!(before["capturedAt"].as_i64().unwrap() > 0);
    let (status, _) = post_json(
        &client,
        &format!("{api}/change-preview"),
        json!({"relativePath": "readme.txt"}),
    )
    .await;
    assert_eq!(status, 400, "preview requires a Git repository");

    let (status, _) = post_json(&client, &format!("{api}/git/init"), json!({})).await;
    assert_eq!(status, 400);
    let (status, _) = post_json(
        &client,
        &format!("{api}/git/init"),
        json!({"workspacePath": temp.path().join("missing").to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 400);

    let (status, initialized) = post_json(
        &client,
        &format!("{api}/git/init"),
        json!({"workspacePath": workspace.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(initialized["isRepo"], true);
    assert_eq!(initialized["untracked"], json!(["readme.txt"]));
    assert!(workspace.join(".git").is_dir());

    run_git(
        &workspace,
        &["config", "user.email", "adlo@example.invalid"],
    );
    run_git(&workspace, &["config", "user.name", "Adlo Test"]);
    run_git(&workspace, &["add", "readme.txt"]);
    run_git(&workspace, &["commit", "-q", "-m", "initial"]);
    let (status, clean) = post_json(&client, &format!("{api}/git/status"), json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(clean["isRepo"], true);
    assert!(
        clean["branch"]
            .as_str()
            .is_some_and(|branch| !branch.is_empty())
    );
    assert!(clean["head"].as_str().is_some_and(|head| !head.is_empty()));
    assert_eq!(clean["staged"], json!([]));
    assert_eq!(clean["unstaged"], json!([]));
    assert_eq!(clean["untracked"], json!([]));
    let (status, _) = post_json(
        &client,
        &format!("{api}/change-preview"),
        json!({"relativePath": "readme.txt"}),
    )
    .await;
    assert_eq!(status, 404, "clean files have no change preview");

    fs::write(workspace.join("readme.txt"), "after\n").unwrap();
    fs::write(workspace.join("untracked.txt"), "new\n").unwrap();
    fs::write(workspace.join("staged.txt"), "staged\n").unwrap();
    run_git(&workspace, &["add", "staged.txt"]);
    let (status, changed) = post_json(&client, &format!("{api}/git/status"), json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(changed["staged"], json!(["staged.txt"]));
    assert_eq!(changed["unstaged"], json!(["readme.txt"]));
    assert_eq!(changed["untracked"], json!(["untracked.txt"]));
    assert_eq!(changed["conflicts"], json!([]));

    let (status, modified) = post_json(
        &client,
        &format!("{api}/change-preview"),
        json!({"relativePath": "readme.txt"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(modified["changeKind"], "modified");
    assert_eq!(modified["status"], "modified");
    assert_eq!(modified["baseExists"], true);
    assert_eq!(modified["currentExists"], true);
    assert_eq!(modified["baseContent"], "before\n");
    assert_eq!(modified["currentContent"], "after\n");

    let (status, staged_preview) = post_json(
        &client,
        &format!("{api}/change-preview"),
        json!({"relativePath": "staged.txt"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(staged_preview["changeKind"], "added");
    assert_eq!(staged_preview["status"], "staged");
    assert_eq!(staged_preview["baseExists"], false);
    assert_eq!(staged_preview["baseContent"], "");
    assert_eq!(staged_preview["currentContent"], "staged\n");

    let (status, untracked_preview) = post_json(
        &client,
        &format!("{api}/change-preview"),
        json!({"relativePath": "untracked.txt"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(untracked_preview["changeKind"], "added");
    assert_eq!(untracked_preview["status"], "untracked");
    assert_eq!(untracked_preview["currentContent"], "new\n");

    fs::remove_file(workspace.join("readme.txt")).unwrap();
    let (status, deleted) = post_json(
        &client,
        &format!("{api}/change-preview"),
        json!({"relativePath": "readme.txt"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(deleted["changeKind"], "deleted");
    assert_eq!(deleted["baseExists"], true);
    assert_eq!(deleted["currentExists"], false);
    assert_eq!(deleted["baseContent"], "before\n");
    assert_eq!(deleted["currentContent"], "");

    let (status, _) = post_json(
        &client,
        &format!("{api}/change-preview"),
        json!({"relativePath": "../escape.txt"}),
    )
    .await;
    assert_eq!(status, 400);
}

#[tokio::test]
async fn workspace_git_mutations_stage_unstage_discard_and_commit_work() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let workspace = temp.path().join("workspace-git-mutations");
    fs::create_dir_all(&workspace).unwrap();
    run_git(&workspace, &["init", "-q"]);
    run_git(
        &workspace,
        &["config", "user.email", "adlo@example.invalid"],
    );
    run_git(&workspace, &["config", "user.name", "Adlo Test"]);
    fs::write(workspace.join("tracked.txt"), "base\n").unwrap();
    run_git(&workspace, &["add", "tracked.txt"]);
    run_git(&workspace, &["commit", "-q", "-m", "initial"]);

    let client = Client::new();
    let server = spawn_server(&data, vec![]);
    let api = format!("{}/api/v1/workspace", server.base);
    let (status, _) = post_json(
        &client,
        &format!("{api}/open"),
        json!({"workspacePath": workspace.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);
    let (_, before) = post_json(&client, &format!("{api}/git/status"), json!({})).await;
    let head_before = before["head"].as_str().unwrap().to_string();
    fs::write(workspace.join("tracked.txt"), "changed\n").unwrap();
    fs::write(workspace.join("new.txt"), "new\n").unwrap();

    let (status, staged) = post_json(
        &client,
        &format!("{api}/git/stage"),
        json!({"relativePath": "tracked.txt"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(staged["staged"], json!(["tracked.txt"]));
    assert_eq!(staged["untracked"], json!(["new.txt"]));
    let (status, unstaged) = post_json(
        &client,
        &format!("{api}/git/unstage"),
        json!({"relativePath": "tracked.txt"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(unstaged["staged"], json!([]));
    assert_eq!(unstaged["unstaged"], json!(["tracked.txt"]));

    let (status, _) = post_json(&client, &format!("{api}/git/stage-all"), json!({})).await;
    assert_eq!(status, 400, "stage-all requires an explicit workspacePath");
    let (status, staged) = post_json(
        &client,
        &format!("{api}/git/stage-all"),
        json!({"workspacePath": workspace.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(staged["staged"], json!(["new.txt", "tracked.txt"]));
    let (status, unstaged) = post_json(
        &client,
        &format!("{api}/git/unstage-all"),
        json!({"workspacePath": workspace.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(unstaged["staged"], json!([]));
    assert_eq!(unstaged["unstaged"], json!(["tracked.txt"]));
    assert_eq!(unstaged["untracked"], json!(["new.txt"]));
    assert!(workspace.join("new.txt").exists());

    let (status, discarded) = post_json(
        &client,
        &format!("{api}/git/discard"),
        json!({"relativePath": "new.txt"}),
    )
    .await;
    assert_eq!(status, 200);
    assert!(discarded["untracked"].as_array().unwrap().is_empty());
    assert!(!workspace.join("new.txt").exists());
    let (status, discarded) = post_json(
        &client,
        &format!("{api}/git/discard"),
        json!({"relativePath": "tracked.txt"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(discarded["unstaged"], json!([]));
    assert_eq!(
        fs::read_to_string(workspace.join("tracked.txt"))
            .unwrap()
            .replace("\r\n", "\n"),
        "base\n"
    );

    fs::write(workspace.join("commit.txt"), "commit\n").unwrap();
    fs::write(workspace.join("extra.txt"), "extra\n").unwrap();
    let (status, invalid) = post_json(
        &client,
        &format!("{api}/git/commit"),
        json!({"workspacePath": workspace.to_string_lossy(), "message": "   "}),
    )
    .await;
    assert_eq!(status, 400);
    let (status, committed) = post_json(
        &client,
        &format!("{api}/git/commit"),
        json!({
            "workspacePath": workspace.to_string_lossy(),
            "message": "  adlo test commit  ",
            "stageAll": true
        }),
    )
    .await;
    assert_eq!(status, 200);
    assert_ne!(committed["head"].as_str(), Some(head_before.as_str()));
    assert_eq!(committed["staged"], json!([]));
    assert_eq!(committed["unstaged"], json!([]));
    assert_eq!(committed["untracked"], json!([]));
    assert_eq!(invalid["code"], "invalid_request");

    fs::write(workspace.join("tracked.txt"), "again\n").unwrap();
    fs::create_dir_all(workspace.join("nested")).unwrap();
    fs::write(workspace.join("nested").join("new.txt"), "new\n").unwrap();
    let (status, discarded) = post_json(
        &client,
        &format!("{api}/git/discard-all"),
        json!({"workspacePath": workspace.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        fs::read_to_string(workspace.join("tracked.txt"))
            .unwrap()
            .replace("\r\n", "\n"),
        "base\n"
    );
    assert!(!workspace.join("nested").exists());
    assert_eq!(discarded["untracked"], json!([]));
}

#[tokio::test]
async fn terminal_pty_create_input_resize_snapshot_kill_work_against_real_process() {
    let temp = tempfile::tempdir().unwrap();
    let client = Client::new();
    let server = spawn_server(&temp.path().join("data"), vec![]);
    let api = format!("{}/api/v1/pty", server.base);
    let shell = if cfg!(windows) { "cmd" } else { "sh" };

    let (status, created) = post_json(
        &client,
        &format!("{api}/create"),
        json!({"shell": shell, "cols": 80, "rows": 24}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(created["running"], true);
    assert_eq!(created["cols"], 80);
    let session_id = created["sessionId"].as_str().unwrap().to_string();

    let (status, sent) = post_json(
        &client,
        &format!("{api}/input"),
        json!({"sessionId": session_id, "data": "echo adlo-pty-contract\r\n"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(sent, true);

    let deadline = Instant::now() + Duration::from_secs(8);
    let mut found = false;
    let mut snapshot = Value::Null;
    while Instant::now() < deadline {
        let (status, current) =
            get_json(&client, &format!("{api}/snapshot?sessionId={session_id}")).await;
        assert_eq!(status, 200);
        snapshot = current;
        if snapshot["lines"].as_array().is_some_and(|lines| {
            lines.iter().any(|line| {
                line.as_str()
                    .is_some_and(|text| text.contains("adlo-pty-contract"))
            })
        }) {
            found = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    assert!(
        found,
        "real PTY snapshot did not contain echoed command: {snapshot}"
    );

    let (status, resized) = post_json(
        &client,
        &format!("{api}/resize"),
        json!({"sessionId": session_id, "cols": 100, "rows": 30}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(resized, true);
    let (_, snapshot) = get_json(&client, &format!("{api}/snapshot?sessionId={session_id}")).await;
    assert_eq!(snapshot["cols"], 100);
    assert_eq!(snapshot["rows"], 30);

    let (status, listed) = get_json(&client, &format!("{api}/list")).await;
    assert_eq!(status, 200);
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .any(|info| info["sessionId"] == session_id)
    );

    let (status, _) = post_json(
        &client,
        &format!("{api}/create"),
        json!({"shell": "definitely-not-a-shell"}),
    )
    .await;
    assert_eq!(status, 400);
    let (status, _) = get_json(&client, &format!("{api}/snapshot?sessionId=missing")).await;
    assert_eq!(status, 404);

    let (status, killed) = post_json(
        &client,
        &format!("{api}/kill"),
        json!({"sessionId": session_id}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(killed, true);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let (_, snapshot) =
            get_json(&client, &format!("{api}/snapshot?sessionId={session_id}")).await;
        if snapshot["running"] == false {
            break;
        }
        assert!(Instant::now() < deadline, "kill did not terminate real PTY");
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
}

#[tokio::test]
async fn terminal_key_paste_mouse_events_and_snapshot_modes_work_against_real_process() {
    let temp = tempfile::tempdir().unwrap();
    let client = Client::new();
    let server = spawn_server(&temp.path().join("data"), vec![]);
    let api = format!("{}/api/v1/pty", server.base);
    let shell = if cfg!(windows) { "cmd" } else { "sh" };

    let (status, created) = post_json(
        &client,
        &format!("{api}/create"),
        json!({"shell": shell, "cols": 80, "rows": 24}),
    )
    .await;
    assert_eq!(status, 200);
    let session_id = created["sessionId"].as_str().unwrap().to_string();

    // Snapshot exposes stable mode/event state with defaults for a new session.
    let (status, snapshot) =
        get_json(&client, &format!("{api}/snapshot?sessionId={session_id}")).await;
    assert_eq!(status, 200);
    for key in [
        "bracketedPaste",
        "focusReporting",
        "mouseTracking",
        "applicationCursor",
        "alternateScreen",
        "synchronizedOutput",
        "win32Input",
    ] {
        assert_eq!(snapshot[key], false, "expected default false for {key}");
    }
    assert!(snapshot.get("title").is_none());
    assert!(snapshot.get("cwd").is_none());
    assert!(snapshot.get("mouseShape").is_none());
    assert!(snapshot.get("hyperlinks").is_none());
    assert!(snapshot["eventSeq"].is_u64());

    // Events endpoint returns a well-formed cursor window and validates session.
    let (status, events) = get_json(
        &client,
        &format!("{api}/events?sessionId={session_id}&since=0"),
    )
    .await;
    assert_eq!(status, 200);
    assert!(events["events"].is_array());
    assert!(events["nextSeq"].is_u64());
    assert_eq!(events["dropped"], 0);
    let (status, _) = get_json(&client, &format!("{api}/events?sessionId=missing&since=0")).await;
    assert_eq!(status, 404);

    // Key route writes real bytes to the PTY: type a command and press Enter.
    for ch in "echo adlo-key-route".chars() {
        let body = if ch == ' ' {
            json!({"sessionId": session_id, "key": "space", "text": " "})
        } else {
            json!({"sessionId": session_id, "key": ch.to_string(), "text": ch.to_string()})
        };
        let (status, ok) = post_json(&client, &format!("{api}/key"), body).await;
        assert_eq!(status, 200);
        assert_eq!(ok, true);
    }
    let (status, ok) = post_json(
        &client,
        &format!("{api}/key"),
        json!({"sessionId": session_id, "key": "enter", "action": "press"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(ok, true);

    let deadline = Instant::now() + Duration::from_secs(8);
    let mut found_key = false;
    while Instant::now() < deadline {
        let (_, snapshot) =
            get_json(&client, &format!("{api}/snapshot?sessionId={session_id}")).await;
        if snapshot["lines"].as_array().is_some_and(|lines| {
            lines.iter().any(|line| {
                line.as_str()
                    .is_some_and(|text| text.contains("adlo-key-route"))
            })
        }) {
            found_key = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    assert!(
        found_key,
        "key route bytes were not observed by the real PTY"
    );

    // Paste route writes sanitized text (newlines become CR) and wraps when
    // bracketed mode or an explicit bracketed flag applies.
    let (status, ok) = post_json(
        &client,
        &format!("{api}/paste"),
        json!({
            "sessionId": session_id,
            "text": "echo adlo-paste-route\n",
            "bracketed": false
        }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(ok, true);
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut found_paste = false;
    while Instant::now() < deadline {
        let (_, snapshot) =
            get_json(&client, &format!("{api}/snapshot?sessionId={session_id}")).await;
        if snapshot["lines"].as_array().is_some_and(|lines| {
            lines.iter().any(|line| {
                line.as_str()
                    .is_some_and(|text| text.contains("adlo-paste-route"))
            })
        }) {
            found_paste = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    assert!(
        found_paste,
        "paste route bytes were not observed by the real PTY"
    );

    // Mouse route dispatches for a live session even when tracking is off
    // (encoding is a no-op), and reports missing sessions as 404.
    let (status, ok) = post_json(
        &client,
        &format!("{api}/mouse"),
        json!({
            "sessionId": session_id,
            "action": "press",
            "button": "left",
            "col": 1,
            "row": 1
        }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(ok, true);
    let (status, error) = post_json(
        &client,
        &format!("{api}/mouse"),
        json!({"sessionId": "missing", "action": "press", "button": "left"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");

    // Invalid key names map to invalid_request; unknown sessions map to 404.
    let (status, error) = post_json(
        &client,
        &format!("{api}/key"),
        json!({"sessionId": session_id, "key": "not-a-real-key"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");
    let (status, error) = post_json(
        &client,
        &format!("{api}/key"),
        json!({"sessionId": "missing", "key": "a"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");
    let (status, error) = post_json(
        &client,
        &format!("{api}/paste"),
        json!({"sessionId": "missing", "text": "x"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");

    // Focus route follows DEC mode 1004: a live session with reporting off is
    // a successful no-op, and missing sessions map to 404.
    for focused in [true, false] {
        let (status, ok) = post_json(
            &client,
            &format!("{api}/focus"),
            json!({"sessionId": session_id, "focused": focused}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(ok, true);
    }
    let (status, error) = post_json(
        &client,
        &format!("{api}/focus"),
        json!({"sessionId": "missing", "focused": true}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");

    // Graphics endpoint returns bounded placement metadata + payloads; a new
    // session has no images, and unknown sessions map to 404.
    let (status, graphics) =
        get_json(&client, &format!("{api}/graphics?sessionId={session_id}")).await;
    assert_eq!(status, 200);
    assert!(graphics["graphics"].as_array().is_some_and(Vec::is_empty));
    assert!(graphics["nextSeq"].is_u64());
    let (status, error) = get_json(&client, &format!("{api}/graphics?sessionId=missing")).await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");

    let (status, killed) = post_json(
        &client,
        &format!("{api}/kill"),
        json!({"sessionId": session_id}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(killed, true);
}

#[tokio::test]
async fn terminal_wsl_detection_returns_structured_result() {
    let temp = tempfile::tempdir().unwrap();
    let client = Client::new();
    let server = spawn_server(&temp.path().join("data"), vec![]);
    let (status, result) = post_json(
        &client,
        &format!("{}/api/v1/pty/wsl-detect", server.base),
        json!({}),
    )
    .await;
    assert_eq!(status, 200);
    assert!(result["supported"].is_boolean());
    assert!(result["distros"].is_array());
    if let Some(distro) = result["distros"].as_array().and_then(|items| items.first()) {
        assert!(distro["name"].is_string());
        assert!(distro["version"].is_u64());
        assert!(distro["isDefault"].is_boolean());
        assert!(
            distro["duplicateCount"]
                .as_u64()
                .is_some_and(|count| count >= 1)
        );
    }
}

#[tokio::test]
async fn terminal_pty_profiles_endpoint_reports_available_shells() {
    let temp = tempfile::tempdir().unwrap();
    let client = Client::new();
    let server = spawn_server(&temp.path().join("data"), vec![]);
    let api = format!("{}/api/v1/pty", server.base);
    let (status, profiles) = get_json(&client, &format!("{api}/profiles")).await;
    assert_eq!(status, 200);
    let list = profiles
        .as_array()
        .expect("profiles response must be an array")
        .iter()
        .map(|value| value.as_str().expect("profile id must be a string"))
        .collect::<Vec<_>>();
    assert!(!list.is_empty(), "no shell profile detected");
    for profile in &list {
        assert!(
            ["powershell", "pwsh", "cmd", "bash", "sh"].contains(profile)
                || profile
                    .strip_prefix("wsl:")
                    .is_some_and(|distro| !distro.trim().is_empty()),
            "unexpected profile advertised: {profile}"
        );
    }
    #[cfg(windows)]
    assert!(list.contains(&"cmd"), "cmd.exe must be detected on Windows");
    #[cfg(not(windows))]
    assert!(list.contains(&"sh"), "sh must be detected on Unix");
}

#[tokio::test]
async fn workspace_file_ops_search_outline_conflict_and_events_work() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let workspace = temp.path().join("workspace-ops");
    let workspace_dest = temp.path().join("workspace-dest");
    fs::create_dir_all(workspace.join("src")).unwrap();
    fs::create_dir_all(&workspace_dest).unwrap();
    let client = Client::new();
    let server = spawn_server(&data, vec![]);
    let workspace_api = format!("{}/api/v1/workspace", server.base);
    let (status, _) = post_json(
        &client,
        &format!("{workspace_api}/open"),
        json!({"workspacePath": workspace.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);
    let (mut ws, _initial) = connect_ws_ready(server.port).await;

    let (status, created) = post_json(
        &client,
        &format!("{workspace_api}/file"),
        json!({"relativePath": "src/main.rs", "content": "fn main() {}\nstruct Demo;\n"}),
    )
    .await;
    assert_eq!(status, 200);
    let read = post_json(
        &client,
        &format!("{workspace_api}/read"),
        json!({"relativePath": "src/main.rs"}),
    )
    .await;
    assert_eq!(read.0, 200);
    assert_eq!(read.1["content"], "fn main() {}\nstruct Demo;\n");
    let (status, updated) = post_json(
        &client,
        &format!("{workspace_api}/update-file"),
        json!({
            "relativePath": "src/main.rs",
            "content": "fn main() {}\nstruct Changed;\n",
            "expectedModifiedAt": created["lastModifiedAt"]
        }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(updated["content"], "fn main() {}\nstruct Changed;\n");
    let created_event = loop {
        let event = wait_for_type(&mut ws, "workspace.file.changed", 3000).await;
        if event["payload"]["operation"] != "external" {
            break event;
        }
    };
    assert_eq!(created_event["payload"]["operation"], "created");
    assert_eq!(created_event["payload"]["path"], "src/main.rs");
    let event = loop {
        let event = wait_for_type(&mut ws, "workspace.file.changed", 3000).await;
        if event["payload"]["operation"] != "external" {
            break event;
        }
    };
    assert_eq!(event["payload"]["operation"], "updated");
    assert_eq!(event["payload"]["path"], "src/main.rs");

    let (status, conflict) = post_json(
        &client,
        &format!("{workspace_api}/update-file"),
        json!({
            "relativePath": "src/main.rs",
            "content": "stale",
            "expectedModifiedAt": created["lastModifiedAt"].as_i64().unwrap() - 1000
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(conflict["code"], "conflict");

    assert_eq!(
        post_json(
            &client,
            &format!("{workspace_api}/folder"),
            json!({"relativePath": "docs"})
        )
        .await
        .0,
        200
    );
    assert_eq!(
        post_json(
            &client,
            &format!("{workspace_api}/file"),
            json!({"relativePath": "docs/note.md", "content": "# Title\nhello world\n"})
        )
        .await
        .0,
        200
    );
    let (_, names) = post_json(
        &client,
        &format!("{workspace_api}/search-file-names"),
        json!({"query": "main"}),
    )
    .await;
    assert_eq!(names["hits"][0]["path"], "src/main.rs");
    let (_, content) = post_json(
        &client,
        &format!("{workspace_api}/search-in-files"),
        json!({"query": "hello"}),
    )
    .await;
    assert_eq!(content["hits"][0]["path"], "docs/note.md");
    assert_eq!(content["hits"][0]["line"], 2);
    let (_, excluded_content) = post_json(
        &client,
        &format!("{workspace_api}/search-in-files"),
        json!({"query": "hello", "excludedPaths": ["docs"]}),
    )
    .await;
    assert!(
        excluded_content["hits"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
    let (_, excluded_names) = post_json(
        &client,
        &format!("{workspace_api}/search-file-names"),
        json!({"query": "note", "excludedPaths": ["docs"]}),
    )
    .await;
    assert!(excluded_names["hits"].as_array().is_some_and(Vec::is_empty));
    let (_, outline) = post_json(
        &client,
        &format!("{workspace_api}/outline"),
        json!({"relativePath": "src/main.rs"}),
    )
    .await;
    assert_eq!(outline[0]["kind"], "function");
    assert_eq!(outline[1]["label"], "Changed");

    let (_, renamed) = post_json(
        &client,
        &format!("{workspace_api}/rename"),
        json!({"relativePath": "src/main.rs", "newName": "lib.rs"}),
    )
    .await;
    assert_eq!(renamed, "src/lib.rs");
    assert_eq!(
        post_json(
            &client,
            &format!("{workspace_api}/duplicate"),
            json!({"relativePath": "src/lib.rs", "newPath": "src/copy.rs"})
        )
        .await
        .1,
        true
    );
    let (status, cross_copied) = post_json(
        &client,
        &format!("{workspace_api}/duplicate"),
        json!({
            "relativePath": "src/copy.rs",
            "newPath": "transferred.rs",
            "targetWorkspacePath": workspace_dest.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(cross_copied, true);
    assert!(workspace_dest.join("transferred.rs").exists());
    let (status, cross_moved) = post_json(
        &client,
        &format!("{workspace_api}/move"),
        json!({
            "relativePath": "src/lib.rs",
            "newPath": "moved-lib.rs",
            "targetWorkspacePath": workspace_dest.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(cross_moved, true);
    assert!(workspace_dest.join("moved-lib.rs").exists());
    assert!(!workspace.join("src").join("lib.rs").exists());
    let (status, moved_doc) = post_json(
        &client,
        &format!("{workspace_api}/read"),
        json!({
            "relativePath": "moved-lib.rs",
            "workspacePath": workspace_dest.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(moved_doc["content"], "fn main() {}\nstruct Changed;\n");
    assert_eq!(
        post_json(
            &client,
            &format!("{workspace_api}/move"),
            json!({"relativePath": "src/copy.rs", "newPath": "copy.rs"})
        )
        .await
        .1,
        true
    );
    assert_eq!(
        post_json(
            &client,
            &format!("{workspace_api}/delete"),
            json!({"relativePath": "docs"})
        )
        .await
        .1,
        true
    );
    let (status, _) = post_json(
        &client,
        &format!("{workspace_api}/read"),
        json!({"relativePath": "docs/note.md"}),
    )
    .await;
    assert_eq!(status, 404);
    let (status, _) = post_json(
        &client,
        &format!("{workspace_api}/read"),
        json!({"relativePath": "../outside"}),
    )
    .await;
    assert_eq!(status, 400);
}

#[tokio::test]
async fn external_workspace_file_changes_emit_external_event() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let workspace = temp.path().join("workspace-external");
    fs::create_dir_all(&workspace).unwrap();
    let client = Client::new();
    let server = spawn_server(&data, vec![]);
    let base = format!("{}/api/v1/workspace", server.base);
    let (status, _) = post_json(
        &client,
        &format!("{base}/open"),
        json!({"workspacePath": workspace.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);
    let (mut ws, _initial) = connect_ws_ready(server.port).await;

    fs::write(workspace.join("external.txt"), "changed outside server").unwrap();
    let event = wait_for_type(&mut ws, "workspace.file.changed", 5000).await;
    assert_eq!(event["payload"]["operation"], "external");
    assert_eq!(event["payload"]["path"], "external.txt");
}

#[tokio::test]
async fn workspace_media_returns_bytes_mime_and_rejects_traversal() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let workspace = temp.path().join("workspace-media");
    fs::create_dir_all(&workspace).unwrap();
    fs::write(workspace.join("pixel.png"), b"png-bytes").unwrap();
    let client = Client::new();
    let server = spawn_server(&data, vec![]);
    let base = format!("{}/api/v1/workspace", server.base);
    let (status, _) = post_json(
        &client,
        &format!("{base}/open"),
        json!({"workspacePath": workspace.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);

    let response = client
        .get(format!("{base}/media?relativePath=pixel.png"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(
        response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
        Some("image/png")
    );
    assert_eq!(response.bytes().await.unwrap().as_ref(), b"png-bytes");

    let response = client
        .get(format!("{base}/media?relativePath=../outside.png"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 400);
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
    let (mut ws, _initial) = connect_ws_ready(server.port).await;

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
    let task = wait_for_terminal_task(&mut ws, "node", 15000).await;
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
    let task = wait_for_terminal_task(&mut ws, "node", 15000).await;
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
    let task = wait_for_terminal_task(&mut ws, "node", 15000).await;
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

struct FakeBrowserEngine {
    received: Arc<Mutex<Vec<Value>>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl FakeBrowserEngine {
    fn spawn(socket: PathBuf) -> Self {
        let _ = fs::remove_file(&socket);
        let listener = ContractUnixListener::bind(&socket).expect("bind fake browser socket");
        let received = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&received);
        let handle = std::thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let mut writer = stream.try_clone().expect("clone fake browser socket");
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
                    Some("hello") => send_browser_line(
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
                        send_browser_line(
                            &mut writer,
                            &json!({
                                "type": "tab_update",
                                "tab": {
                                    "tab_id": tab_id,
                                    "url": url,
                                    "title": "Fake Title",
                                    "loading": false,
                                    "can_go_back": false,
                                    "can_go_forward": false,
                                    "zoom": 1.0,
                                    "cursor": "default"
                                }
                            }),
                        );
                        send_browser_line(
                            &mut writer,
                            &json!({
                                "type": "cpu_frame",
                                "tab_id": tab_id,
                                "frame_id": 1,
                                "width": 1,
                                "height": 1,
                                "bgra_b64": "ECAw/w=="
                            }),
                        );
                    }
                    Some("navigate") => {
                        let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                        let url = value["url"].as_str().unwrap_or("");
                        send_browser_line(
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
                        send_browser_line(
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

    fn wait_received(&self, kind: &str) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if self
                .received
                .lock()
                .unwrap()
                .iter()
                .any(|value| value["type"] == kind)
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("fake browser engine did not receive {kind}");
    }

    fn first_received(&self, kind: &str) -> Value {
        self.received
            .lock()
            .unwrap()
            .iter()
            .find(|value| value["type"] == kind)
            .cloned()
            .unwrap_or(Value::Null)
    }

    fn received_of(&self, kind: &str) -> Vec<Value> {
        self.received
            .lock()
            .unwrap()
            .iter()
            .filter(|value| value["type"] == kind)
            .cloned()
            .collect()
    }

    fn join(mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn send_browser_line(writer: &mut impl IoWrite, value: &Value) {
    let mut line = serde_json::to_string(value).unwrap();
    line.push('\n');
    writer.write_all(line.as_bytes()).unwrap();
    writer.flush().unwrap();
}

async fn wait_browser_state(
    client: &Client,
    base: &str,
    predicate: impl Fn(&Value) -> bool,
) -> Value {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let (status, state) = get_json(client, &format!("{base}/api/v1/browser/state")).await;
        assert_eq!(status, 200);
        if predicate(&state) {
            return state;
        }
        if Instant::now() >= deadline {
            panic!("browser state did not match before timeout: {state}");
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn browser_routes_frames_and_events_work_with_fake_engine_socket() {
    let temp = tempfile::tempdir().unwrap();
    let socket = temp.path().join("browser.sock");
    let engine = FakeBrowserEngine::spawn(socket.clone());
    let data = temp.path().join("data");
    let server = spawn_server(
        &data,
        vec![(
            "ADLO_BROWSER_SOCKET".to_string(),
            socket.clone().into_os_string(),
        )],
    );
    let base = server.base.clone();
    let client = Client::new();
    let (mut ws, _initial) = connect_ws_ready(server.port).await;

    let (status, state) = get_json(&client, &format!("{base}/api/v1/browser/state")).await;
    assert_eq!(status, 200);
    assert_eq!(state["connected"], true);
    assert_eq!(state["tabs"], json!([]));
    assert!(
        state["engineVersion"]
            .as_str()
            .is_some_and(|version| version.contains("158")),
        "state: {state}"
    );
    let started = wait_for_type(&mut ws, "browser.state.changed", 3000).await;
    assert_eq!(started["payload"]["connected"], true);
    assert_eq!(started["protocolVersion"], 1);
    engine.wait_received("hello");
    assert_eq!(engine.first_received("hello")["software_frames"], true);

    let (status, tab) = post_json(
        &client,
        &format!("{base}/api/v1/browser/tabs"),
        json!({
            "url": "https://start.test",
            "widthPt": 800,
            "heightPt": 600,
            "scale": 1.0
        }),
    )
    .await;
    assert_eq!(status, 200, "tab: {tab}");
    assert_eq!(tab["id"], "browser-1");
    assert_eq!(tab["engineId"], 1);
    assert_eq!(tab["url"], "https://start.test");
    assert_eq!(tab["widthPt"], 800.0);
    assert_eq!(tab["heightPt"], 600.0);
    assert_eq!(tab["scale"], 1.0);
    engine.wait_received("open_tab");
    let open = engine.first_received("open_tab");
    assert_eq!(open["tab_id"], 1);
    assert_eq!(open["url"], "https://start.test");
    assert_eq!(open["width_pt"], 800.0);
    assert_eq!(open["height_pt"], 600.0);
    assert_eq!(open["focused"], true);

    let frame_event = wait_for_type(&mut ws, "browser.frame.updated", 3000).await;
    assert_eq!(frame_event["payload"]["tabId"], "browser-1");
    assert_eq!(frame_event["payload"]["frameId"], 1);
    assert_eq!(frame_event["payload"]["width"], 1);
    assert_eq!(frame_event["payload"]["height"], 1);
    assert!(frame_event["payload"].get("rgba").is_none());
    assert!(frame_event["payload"].get("pixels").is_none());
    let state = wait_browser_state(&client, &base, |state| {
        state["tabs"][0]["title"] == "Fake Title"
    })
    .await;
    assert_eq!(state["tabs"][0]["id"], "browser-1");
    assert_eq!(state["activeTabId"], "browser-1");

    let response = client
        .get(format!(
            "{base}/api/v1/browser/frame?tabId=browser-1&frameId=1"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(
        response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok()),
        Some("application/octet-stream")
    );
    let bytes = response.bytes().await.unwrap();
    assert_eq!(bytes.as_ref(), &[0x30, 0x20, 0x10, 0xff]);

    let stale = client
        .get(format!(
            "{base}/api/v1/browser/frame?tabId=browser-1&frameId=999"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(stale.status().as_u16(), 204);
    let missing_frame = client
        .get(format!(
            "{base}/api/v1/browser/frame?tabId=missing&frameId=1"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(missing_frame.status().as_u16(), 204);

    let (status, navigated) = post_json(
        &client,
        &format!("{base}/api/v1/browser/navigate"),
        json!({"tabId": "browser-1", "url": "https://next.test"}),
    )
    .await;
    assert_eq!(status, 200, "navigate: {navigated}");
    assert_eq!(navigated["url"], "https://next.test");
    engine.wait_received("navigate");
    let navigate_message = engine.first_received("navigate");
    assert_eq!(navigate_message["tab_id"], 1);
    assert_eq!(navigate_message["url"], "https://next.test");
    let state = wait_browser_state(&client, &base, |state| {
        state["tabs"][0]["title"] == "Navigated"
    })
    .await;
    assert_eq!(state["tabs"][0]["url"], "https://next.test");
    assert_eq!(state["tabs"][0]["canGoBack"], true);

    for (route, wire_type) in [
        ("back", "back"),
        ("forward", "forward"),
        ("reload", "reload"),
        ("stop", "stop"),
        ("focus", "focus_tab"),
    ] {
        let (status, result) = post_json(
            &client,
            &format!("{base}/api/v1/browser/{route}"),
            json!({"tabId": "browser-1"}),
        )
        .await;
        assert_eq!(status, 200, "{route}: {result}");
        assert_eq!(result["id"], "browser-1");
        engine.wait_received(wire_type);
        assert_eq!(engine.first_received(wire_type)["tab_id"], 1);
    }

    let (status, resized) = post_json(
        &client,
        &format!("{base}/api/v1/browser/resize"),
        json!({
            "tabId": "browser-1",
            "widthPt": 640,
            "heightPt": 480,
            "scale": 1.5
        }),
    )
    .await;
    assert_eq!(status, 200, "resize: {resized}");
    assert_eq!(resized["widthPt"], 640.0);
    assert_eq!(resized["heightPt"], 480.0);
    assert_eq!(resized["scale"], 1.5);
    engine.wait_received("resize");
    let resize_message = engine.first_received("resize");
    assert_eq!(resize_message["tab_id"], 1);
    assert_eq!(resize_message["width_pt"], 640.0);
    assert_eq!(resize_message["height_pt"], 480.0);
    assert_eq!(resize_message["scale"], 1.5);

    for (route, body, wire_type, expected_len) in [
        (
            "pointer",
            json!({
                "tabId": "browser-1",
                "action": "move",
                "x": 12.5,
                "y": 20.0,
                "modifiers": {"ctrl": true, "shift": true, "alt": true, "super": true}
            }),
            "mouse_move",
            1usize,
        ),
        (
            "pointer",
            json!({
                "tabId": "browser-1",
                "action": "down",
                "x": 30.0,
                "y": 40.0,
                "button": "right",
                "clickCount": 2,
                "modifiers": {"alt": true}
            }),
            "mouse_button",
            1,
        ),
        (
            "pointer",
            json!({
                "tabId": "browser-1",
                "action": "up",
                "x": 30.0,
                "y": 40.0,
                "button": "right",
                "clickCount": 2,
                "modifiers": {"alt": true}
            }),
            "mouse_button",
            2,
        ),
        (
            "pointer",
            json!({"tabId": "browser-1", "action": "leave", "x": 0.0, "y": 0.0}),
            "mouse_move",
            2,
        ),
        (
            "wheel",
            json!({
                "tabId": "browser-1",
                "x": 5.0,
                "y": 6.5,
                "deltaX": -4.0,
                "deltaY": 24.0,
                "modifiers": {"shift": true}
            }),
            "wheel",
            1,
        ),
        (
            "key",
            json!({
                "tabId": "browser-1",
                "action": "press",
                "key": "a",
                "text": "A",
                "modifiers": {"shift": true}
            }),
            "key",
            1,
        ),
        (
            "key",
            json!({
                "tabId": "browser-1",
                "action": "press",
                "key": "space",
                "text": " ",
                "repeat": true
            }),
            "key",
            2,
        ),
        (
            "key",
            json!({
                "tabId": "browser-1",
                "action": "release",
                "key": "enter"
            }),
            "key",
            3,
        ),
        (
            "ime",
            json!({"tabId": "browser-1", "action": "start", "text": "ni"}),
            "ime",
            1,
        ),
        (
            "ime",
            json!({"tabId": "browser-1", "action": "update", "text": "nih"}),
            "ime",
            2,
        ),
        (
            "ime",
            json!({"tabId": "browser-1", "action": "commit", "text": "浣犲ソ"}),
            "ime",
            3,
        ),
        (
            "ime",
            json!({"tabId": "browser-1", "action": "cancel"}),
            "ime",
            4,
        ),
    ] {
        let (status, accepted) =
            post_json(&client, &format!("{base}/api/v1/browser/{route}"), body).await;
        assert_eq!(status, 200, "{route} input rejected: {accepted}");
        assert_eq!(accepted, true, "{route} input must report accepted");
        engine.wait_received(wire_type);
        let deadline = Instant::now() + Duration::from_secs(3);
        while engine.received_of(wire_type).len() < expected_len && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(
            engine.received_of(wire_type).len() >= expected_len,
            "{wire_type} count {expected_len} not reached"
        );
    }
    let moves = engine.received_of("mouse_move");
    assert_eq!(moves[0]["tab_id"], 1);
    assert_eq!(moves[0]["x"], 12.5);
    assert_eq!(moves[0]["y"], 20.0);
    assert_eq!(moves[0]["mods"], 15);
    assert_eq!(moves[0]["leave"], false);
    assert_eq!(moves[1]["leave"], true);
    let buttons = engine.received_of("mouse_button");
    assert_eq!(buttons[0]["button"], "secondary");
    assert_eq!(buttons[0]["up"], false);
    assert_eq!(buttons[0]["clicks"], 2);
    assert_eq!(buttons[0]["mods"], 4);
    assert_eq!(buttons[1]["up"], true);
    let wheels = engine.received_of("wheel");
    assert_eq!(wheels[0]["dx"], -4.0);
    assert_eq!(wheels[0]["dy"], 24.0);
    assert_eq!(wheels[0]["mods"], 1);
    let keys = engine.received_of("key");
    assert_eq!(keys[0]["down"], true);
    assert_eq!(keys[0]["text"], "A");
    assert_eq!(keys[0]["named"], Value::Null);
    assert_eq!(keys[0]["mods"], 1);
    assert_eq!(keys[1]["named"], "space");
    assert_eq!(keys[1]["text"], " ");
    assert_eq!(keys[2]["down"], false);
    assert_eq!(keys[2]["named"], "enter");
    let imes = engine.received_of("ime");
    assert_eq!(imes[0]["preedit"], "ni");
    assert_eq!(imes[1]["preedit"], "nih");
    assert_eq!(imes[2]["commit"], "浣犲ソ");
    assert_eq!(imes[2]["preedit"], Value::Null);
    assert_eq!(imes[3]["preedit"], "");

    let (status, blurred) = post_json(
        &client,
        &format!("{base}/api/v1/browser/focus"),
        json!({"tabId": "browser-1", "focused": false}),
    )
    .await;
    assert_eq!(status, 200, "page focus blur: {blurred}");
    assert_eq!(blurred["id"], "browser-1");
    let deadline = Instant::now() + Duration::from_secs(3);
    while engine
        .received_of("focus_tab")
        .iter()
        .all(|message| message["focused"] != false)
        && Instant::now() < deadline
    {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(
        engine
            .received_of("focus_tab")
            .iter()
            .any(|message| message["focused"] == false && message["tab_id"] == 1),
        "blur must forward focus_tab focused=false"
    );

    // Invalid coordinates and unknown tabs map to protocol errors.
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/pointer"),
        json!({"tabId": "browser-1", "action": "move", "x": -1.0, "y": 2.0}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/key"),
        json!({"tabId": "browser-1", "action": "press", "key": ""}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/wheel"),
        json!({"tabId": "missing", "x": 1.0, "y": 1.0, "deltaX": 0.0, "deltaY": 1.0}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/ime"),
        json!({"tabId": "missing", "action": "commit", "text": "x"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");

    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/navigate"),
        json!({"tabId": "missing", "url": "https://x.test"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");

    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/tabs"),
        json!({"url": "https://x.test", "widthPt": 0}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");

    let (status, closed) = post_json(
        &client,
        &format!("{base}/api/v1/browser/close"),
        json!({"tabId": "browser-1"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(closed, true);
    engine.wait_received("close_tab");
    let closed_event = wait_for_type(&mut ws, "browser.tab.closed", 3000).await;
    assert_eq!(closed_event["payload"]["tabId"], "browser-1");
    let state = wait_browser_state(&client, &base, |state| {
        state["tabs"].as_array().is_some_and(|tabs| tabs.is_empty())
    })
    .await;
    assert!(state.get("activeTabId").is_none());
    let after_close = client
        .get(format!(
            "{base}/api/v1/browser/frame?tabId=browser-1&frameId=1"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(after_close.status().as_u16(), 204);

    drop(client);
    drop(ws);
    drop(server);
    engine.join();
    let _ = fs::remove_file(&socket);
}

#[tokio::test]
async fn browser_missing_engine_reports_unavailable_state_and_errors() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let missing_engine = temp.path().join("no-such-engine.exe");
    let server = spawn_server(
        &data,
        vec![(
            "ADLO_BROWSER_ENGINE".to_string(),
            missing_engine.into_os_string(),
        )],
    );
    let client = Client::new();
    let base = server.base.clone();

    let (status, state) = get_json(&client, &format!("{base}/api/v1/browser/state")).await;
    assert_eq!(status, 200);
    assert_eq!(state["connected"], false);
    assert_eq!(state["tabs"], json!([]));
    let error = state["error"].as_str().unwrap_or_default();
    assert!(error.contains("ADLO_BROWSER_ENGINE"), "state: {state}");

    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/tabs"),
        json!({"url": "https://example.test"}),
    )
    .await;
    assert_eq!(status, 503);
    assert_eq!(error["code"], "unavailable");
    assert!(
        error["message"]
            .as_str()
            .unwrap_or_default()
            .contains("ADLO_BROWSER_ENGINE"),
        "error: {error}"
    );

    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/navigate"),
        json!({"tabId": "browser-1", "url": "https://example.test"}),
    )
    .await;
    assert_eq!(status, 503);
    assert_eq!(error["code"], "unavailable");

    let frame = client
        .get(format!(
            "{base}/api/v1/browser/frame?tabId=browser-1&frameId=1"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(frame.status().as_u16(), 204);
    drop(client);
    drop(server);
}

#[tokio::test]
async fn browser_library_routes_persist_validation_history_and_search_engines() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let server = spawn_server(&data, Vec::new());
    let client = Client::new();
    let base = server.base.clone();

    // Defaults.
    let (status, bookmarks) = get_json(&client, &format!("{base}/api/v1/browser/bookmarks")).await;
    assert_eq!(status, 200);
    assert_eq!(bookmarks["bookmarks"], json!([]));
    assert_eq!(bookmarks["folders"], json!([]));
    let (status, history) = get_json(&client, &format!("{base}/api/v1/browser/history")).await;
    assert_eq!(status, 200);
    assert_eq!(history["entries"], json!([]));
    assert_eq!(history["retentionDays"], 180);
    assert_eq!(history["maxEntries"], 1000);
    let (status, engines) =
        get_json(&client, &format!("{base}/api/v1/browser/search-engines")).await;
    assert_eq!(status, 200);
    assert_eq!(engines["defaultEngineId"], "google");
    assert_eq!(engines["engines"].as_array().unwrap().len(), 7);

    // Folder creation and validation.
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/folders/create"),
        json!({"name": "   "}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");
    let (status, snapshot) = post_json(
        &client,
        &format!("{base}/api/v1/browser/folders/create"),
        json!({"name": "Docs"}),
    )
    .await;
    assert_eq!(status, 200, "{snapshot}");
    let folder_id = snapshot["folders"][0]["id"].as_str().unwrap().to_string();
    let (status, snapshot) = post_json(
        &client,
        &format!("{base}/api/v1/browser/folders/create"),
        json!({"name": "Nested", "parentId": folder_id, "parentType": "folder"}),
    )
    .await;
    assert_eq!(status, 200);
    let nested_id = snapshot["folders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|folder| folder["name"] == "Nested")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Add bookmark, duplicate conflict, and inline new folder creation.
    let (status, snapshot) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/add"),
        json!({
            "url": "https://docs.test/start",
            "title": "Docs",
            "folderId": nested_id,
            "sourceTabId": "browser-1"
        }),
    )
    .await;
    assert_eq!(status, 200, "{snapshot}");
    assert_eq!(snapshot["bookmarks"].as_array().unwrap().len(), 1);
    let entry_id = snapshot["folders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|folder| folder["id"] == nested_id.as_str())
        .unwrap()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/add"),
        json!({
            "url": "https://docs.test/start",
            "title": "Docs",
            "folderId": nested_id
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(error["code"], "conflict");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/add"),
        json!({"url": "  ", "title": "Empty"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");
    let (status, snapshot) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/add"),
        json!({
            "url": "https://auto.test/",
            "title": "Auto Saved",
            "newFolderName": "Auto Folder"
        }),
    )
    .await;
    assert_eq!(status, 200, "{snapshot}");
    let auto_folder_id = snapshot["folders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|folder| folder["name"] == "Auto Folder")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let auto_entry_id = snapshot["folders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|folder| folder["id"] == auto_folder_id.as_str())
        .unwrap()["entries"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Folder rename and bookmark update/remove validations.
    let (status, snapshot) = post_json(
        &client,
        &format!("{base}/api/v1/browser/folders/update"),
        json!({"id": auto_folder_id, "name": "Renamed Auto"}),
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        snapshot["folders"]
            .as_array()
            .unwrap()
            .iter()
            .any(|folder| folder["name"] == "Renamed Auto")
    );
    let (status, snapshot) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/update"),
        json!({"id": auto_entry_id, "url": "https://auto.test/new", "title": "Updated Auto"}),
    )
    .await;
    assert_eq!(status, 200, "{snapshot}");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/update"),
        json!({"id": "missing", "url": "https://auto.test/new", "title": "Updated Auto"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");
    let (status, snapshot) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/remove"),
        json!({"id": entry_id, "url": "https://docs.test/start"}),
    )
    .await;
    assert_eq!(status, 200, "{snapshot}");

    // History record strips token, dedupes, searches, updates and deletes.
    let (status, response) = post_json(
        &client,
        &format!("{base}/api/v1/browser/history/record"),
        json!({"url": "https://hist.test/page?token=secret&x=1", "title": "Hist"}),
    )
    .await;
    assert_eq!(status, 200, "{response}");
    assert_eq!(response["entries"].as_array().unwrap().len(), 1);
    assert_eq!(response["entries"][0]["url"], "https://hist.test/page?x=1");
    let history_id = response["entries"][0]["id"].as_str().unwrap().to_string();
    let (status, response) = post_json(
        &client,
        &format!("{base}/api/v1/browser/history/record"),
        json!({"url": "https://hist.test/page?x=1", "title": "Hist"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(response["entries"].as_array().unwrap().len(), 1);
    let (status, response) = post_json(
        &client,
        &format!("{base}/api/v1/browser/history/record"),
        json!({"url": "https://second.test/", "title": "Second"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(response["entries"].as_array().unwrap().len(), 2);
    let (status, filtered) = get_json(
        &client,
        &format!("{base}/api/v1/browser/history?query=second"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(filtered["entries"].as_array().unwrap().len(), 1);
    assert_eq!(filtered["entries"][0]["url"], "https://second.test/");
    let (status, response) = post_json(
        &client,
        &format!("{base}/api/v1/browser/history/title"),
        json!({"url": "https://hist.test/page?x=1", "title": "Hist Better"}),
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        response["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["title"] == "Hist Better")
    );
    let (status, response) = post_json(
        &client,
        &format!("{base}/api/v1/browser/history/url"),
        json!({"oldUrl": "https://hist.test/page?x=1", "newUrl": "https://hist.test/final?token=s"}),
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        response["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["url"] == "https://hist.test/final")
    );
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/history/delete"),
        json!({"level": "day", "key": "bad"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");
    let (status, response) = post_json(
        &client,
        &format!("{base}/api/v1/browser/history/delete"),
        json!({"id": history_id}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(response["entries"].as_array().unwrap().len(), 1);

    // Search engines: custom save/select, template validation, built-in guard.
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/search-engines/save"),
        json!({"name": "Bad", "urlTemplate": "https://bad.test/search"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");
    let (status, engines) = post_json(
        &client,
        &format!("{base}/api/v1/browser/search-engines/save"),
        json!({"name": "Custom", "urlTemplate": "https://search.test/?q=%s"}),
    )
    .await;
    assert_eq!(status, 200, "{engines}");
    let custom_id = engines["engines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|engine| engine["name"] == "Custom")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, engines) = post_json(
        &client,
        &format!("{base}/api/v1/browser/search-engines/select"),
        json!({"id": custom_id}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(engines["defaultEngineId"], custom_id);
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/search-engines/delete"),
        json!({"id": "google"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");

    // Import/export round-trip and duplicate skip.
    let (status, exported) =
        get_json(&client, &format!("{base}/api/v1/browser/bookmarks/export")).await;
    assert_eq!(status, 200);
    let html = exported["html"].as_str().unwrap_or_default();
    assert!(html.contains("HREF=\"https://auto.test/new\""));
    let (status, first_import) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/import"),
        json!({"html": exported["html"].clone()}),
    )
    .await;
    assert_eq!(status, 200, "{first_import}");
    assert_eq!(first_import["imported"], 0);
    assert!(first_import["skipped"].as_u64().unwrap() >= 1);
    let (status, imported) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/import"),
        json!({"html": "<DL><p><DT><A HREF=\"https://imported.test/\">Imported</A></DL>"}),
    )
    .await;
    assert_eq!(status, 200, "{imported}");
    assert_eq!(imported["imported"], 1);
    let (status, again) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/import"),
        json!({"html": "<DL><p><DT><A HREF=\"https://imported.test/\">Imported</A></DL>"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(again["imported"], 0);
    assert_eq!(again["skipped"], 1);

    // Restart: persistent store survives a server process restart.
    drop(client);
    drop(server);
    let server = spawn_server(&data, Vec::new());
    let client = Client::new();
    let base = server.base.clone();
    let (status, bookmarks) = get_json(&client, &format!("{base}/api/v1/browser/bookmarks")).await;
    assert_eq!(status, 200);
    assert!(
        bookmarks["folders"]
            .as_array()
            .unwrap()
            .iter()
            .any(|folder| folder["name"] == "Renamed Auto")
    );
    assert!(
        bookmarks["bookmarks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["url"] == "https://imported.test/")
    );
    let (status, engines) =
        get_json(&client, &format!("{base}/api/v1/browser/search-engines")).await;
    assert_eq!(status, 200);
    assert_eq!(engines["defaultEngineId"], custom_id);
    let (status, history) = get_json(&client, &format!("{base}/api/v1/browser/history")).await;
    assert_eq!(status, 200);
    assert_eq!(history["entries"].as_array().unwrap().len(), 1);

    // Delete selected custom engine falls back to Google; delete-all keeps folders.
    let (status, engines) = post_json(
        &client,
        &format!("{base}/api/v1/browser/search-engines/delete"),
        json!({"id": custom_id}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(engines["defaultEngineId"], "google");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/toggle"),
        json!({"url": "https://t.test/", "title": "T"}),
    )
    .await;
    assert_eq!(status, 200, "{error}");
    let (status, cleared) = post_json(
        &client,
        &format!("{base}/api/v1/browser/bookmarks/delete-all"),
        json!({}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(cleared["bookmarks"], json!([]));
    assert!(!cleared["folders"].as_array().unwrap().is_empty());
    let (status, response) = post_json(
        &client,
        &format!("{base}/api/v1/browser/history/clear"),
        json!({}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(response["entries"], json!([]));
    drop(client);
    drop(server);
}
#[tokio::test]
async fn browser_port_scan_routes_probe_real_local_sockets_and_report_details() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let server = spawn_server(&data, vec![]);
    let base = server.base.clone();
    let client = Client::new();

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let open_port = listener.local_addr().unwrap().port();
    let closed_socket = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let closed_port = closed_socket.local_addr().unwrap().port();
    drop(closed_socket);

    let (status, scan) = get_json(
        &client,
        &format!("{base}/api/v1/browser/ports/scan?ports={open_port},{closed_port}"),
    )
    .await;
    assert_eq!(status, 200, "scan: {scan}");
    let entries = scan["ports"].as_array().expect("ports array");
    assert_eq!(entries.len(), 2, "scan: {scan}");
    let open_entry = entries
        .iter()
        .find(|entry| entry["port"] == open_port as u64)
        .expect("open port entry");
    assert_eq!(open_entry["isOpen"], true, "open: {open_entry}");
    assert_eq!(open_entry["healthy"], true, "open: {open_entry}");
    assert_eq!(open_entry["host"], "localhost");
    assert_eq!(open_entry["protocol"], "TCP");
    assert_eq!(open_entry["localAddress"], format!("127.0.0.1:{open_port}"));
    assert!(open_entry["responseTimeMs"].is_u64());
    assert!(open_entry["processes"].is_array(), "open: {open_entry}");
    if let Some(processes) = open_entry["processes"].as_array() {
        for process in processes {
            assert!(process["pid"].is_u64(), "process: {process}");
            assert!(process["name"].is_string(), "process: {process}");
        }
    }
    assert!(
        open_entry.get("processError").is_none_or(Value::is_string),
        "open: {open_entry}"
    );

    let closed_entry = entries
        .iter()
        .find(|entry| entry["port"] == closed_port as u64)
        .expect("closed port entry");
    assert_eq!(closed_entry["isOpen"], false, "closed: {closed_entry}");
    assert_eq!(closed_entry["healthy"], false, "closed: {closed_entry}");
    assert_eq!(closed_entry["host"], "localhost");
    assert_eq!(closed_entry["protocol"], "TCP");
    assert_eq!(
        closed_entry["localAddress"],
        format!("127.0.0.1:{closed_port}")
    );
    assert_eq!(closed_entry["processes"], json!([]));
    assert!(closed_entry.get("processError").is_none());

    let (status, defaults) = get_json(&client, &format!("{base}/api/v1/browser/ports/scan")).await;
    assert_eq!(status, 200, "default scan: {defaults}");
    let default_entries = defaults["ports"].as_array().expect("default ports");
    assert_eq!(default_entries.len(), 21);
    let default_ports: Vec<u64> = default_entries
        .iter()
        .filter_map(|entry| entry["port"].as_u64())
        .collect();
    let mut sorted = default_ports.clone();
    sorted.sort_unstable();
    assert_eq!(default_ports, sorted);
    assert!(default_ports.contains(&3000));
    assert!(default_ports.contains(&5173));
    assert!(default_ports.contains(&5182));

    for query in [
        "?ports=",
        "?ports=0",
        "?ports=abc",
        "?ports=70000",
        "?ports=3000,not-a-port",
    ] {
        let (status, error) =
            get_json(&client, &format!("{base}/api/v1/browser/ports/scan{query}")).await;
        assert_eq!(status, 400, "query {query}: {error}");
        assert_eq!(error["code"], "invalid_request", "query {query}: {error}");
    }
    let too_many: Vec<String> = (1..=101).map(|port| port.to_string()).collect();
    let (status, error) = get_json(
        &client,
        &format!(
            "{base}/api/v1/browser/ports/scan?ports={}",
            too_many.join(",")
        ),
    )
    .await;
    assert_eq!(status, 400, "too many: {error}");
    assert_eq!(error["code"], "invalid_request");

    let (status, details) = get_json(
        &client,
        &format!("{base}/api/v1/browser/ports/details?port={open_port}"),
    )
    .await;
    assert_eq!(status, 200, "details: {details}");
    assert_eq!(details["port"], open_port as u64);
    assert_eq!(details["isOpen"], true);
    assert_eq!(details["protocol"], "TCP");
    assert_eq!(details["localAddress"], format!("127.0.0.1:{open_port}"));
    assert!(details["processes"].is_array());
    assert!(details.get("processError").is_none_or(Value::is_string));

    let (status, closed_details) = get_json(
        &client,
        &format!("{base}/api/v1/browser/ports/details?port={closed_port}"),
    )
    .await;
    assert_eq!(status, 200, "closed details: {closed_details}");
    assert_eq!(closed_details["port"], closed_port as u64);
    assert_eq!(closed_details["isOpen"], false);
    assert_eq!(closed_details["processes"], json!([]));
    assert!(closed_details.get("processError").is_none());

    for query in ["?port=0", "?port=70000", "?port=abc", "?port=", ""] {
        let (status, error) = get_json(
            &client,
            &format!("{base}/api/v1/browser/ports/details{query}"),
        )
        .await;
        assert_eq!(status, 400, "details query {query}: {error}");
        assert_eq!(error["code"], "invalid_request", "query {query}: {error}");
    }

    drop(listener);
    drop(client);
    drop(server);
}

#[tokio::test]
async fn browser_landing_settings_persist_in_ui_state_and_filter_invalid_entries() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let client = Client::new();
    let payload = json!({
        "revision": 2,
        "shell": {"leftCollapsed": true},
        "browser": {
            "shortcuts": [
                {"id": " ok ", "name": " Docs ", "url": "https://example.test ", "icon": "data:image/png;base64,AA==", "sortOrder": 1, "createdAt": 1},
                {"id": "bad-url", "name": "Bad", "url": "javascript:alert(1)", "sortOrder": 2, "createdAt": 2},
                {"id": "empty", "name": "   ", "url": "https://empty.test", "sortOrder": 3, "createdAt": 3},
                {"id": "ok", "name": "Duplicate", "url": "https://dup.test", "sortOrder": 4, "createdAt": 4}
            ],
            "localPorts": [
                {"id": "p1", "host": "localhost", "port": 3000, "label": " API ", "isAutoDiscovered": false, "healthy": true, "lastAliveAt": 1, "sortOrder": 1},
                {"id": "p2", "host": "", "port": 3001, "sortOrder": 2, "lastAliveAt": 2},
                {"id": "p3", "host": "localhost", "port": 0, "sortOrder": 3, "lastAliveAt": 3},
                {"id": "p4", "host": "localhost", "port": 3000, "sortOrder": 4, "lastAliveAt": 4}
            ],
            "background": {
                "mode": "image",
                "fit": "repeat",
                "assetPath": " C:/wall.png ",
                "fileName": " wall.png ",
                "volume": 2.0,
                "adjust": {"scale": 99.0, "offsetX": -100.0, "offsetY": 100.0}
            },
            "configuredPorts": [8080, 0, 3000, 8080]
        }
    });
    {
        let server = spawn_server(&data, vec![]);
        let url = format!("{}/api/v1/ui-state", server.base);
        let (status, initial) = get_json(&client, &url).await;
        assert_eq!(status, 200);
        assert_eq!(initial["browser"]["shortcuts"], json!([]));
        assert_eq!(initial["browser"]["localPorts"], json!([]));
        assert_eq!(initial["browser"]["background"]["mode"], "default");
        assert_eq!(initial["browser"]["background"]["fit"], "cover");
        assert_eq!(
            initial["browser"]["configuredPorts"]
                .as_array()
                .map(Vec::len),
            Some(21)
        );

        let (status, saved) = put_json(&client, &url, payload.clone()).await;
        assert_eq!(status, 200, "saved: {saved}");
        assert_eq!(saved["revision"], 2);
        let browser = &saved["browser"];
        let shortcuts = browser["shortcuts"].as_array().unwrap();
        assert_eq!(shortcuts.len(), 1, "shortcuts: {shortcuts:?}");
        assert_eq!(shortcuts[0]["id"], "ok");
        assert_eq!(shortcuts[0]["name"], "Docs");
        assert_eq!(shortcuts[0]["url"], "https://example.test");
        assert_eq!(shortcuts[0]["icon"], "data:image/png;base64,AA==");
        let ports = browser["localPorts"].as_array().unwrap();
        assert_eq!(ports.len(), 1, "ports: {ports:?}");
        assert_eq!(ports[0]["id"], "p1");
        assert_eq!(ports[0]["label"], "API");
        assert_eq!(browser["configuredPorts"], json!([3000, 8080]));
        assert_eq!(browser["background"]["assetPath"], "C:/wall.png");
        assert_eq!(browser["background"]["fileName"], "wall.png");
        assert_eq!(browser["background"]["volume"], 1.0);
        assert_eq!(browser["background"]["adjust"]["scale"], 5.0);
        assert_eq!(browser["background"]["adjust"]["offsetX"], -50.0);
        assert_eq!(browser["background"]["adjust"]["offsetY"], 50.0);
        assert_eq!(saved["shell"]["leftCollapsed"], true);

        let (status, fetched) = get_json(&client, &url).await;
        assert_eq!(status, 200);
        assert_eq!(fetched, saved);

        let (status, stale) = put_json(
            &client,
            &url,
            json!({
                "revision": 1,
                "shell": null,
                "browser": {"shortcuts": [], "localPorts": [], "configuredPorts": [1234]}
            }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(stale["revision"], 2);
        assert_eq!(
            stale["browser"]["shortcuts"].as_array().map(Vec::len),
            Some(1)
        );
        assert_eq!(stale["browser"]["configuredPorts"], json!([3000, 8080]));

        let (status, error) = put_json(
            &client,
            &url,
            json!({
                "revision": 3,
                "shell": null,
                "browser": {"configuredPorts": [70000]}
            }),
        )
        .await;
        assert_eq!(status, 400, "invalid typed port: {error}");
        assert_eq!(error["code"], "invalid_request");
    }
    {
        let server = spawn_server(&data, vec![]);
        let url = format!("{}/api/v1/ui-state", server.base);
        let (status, restored) = get_json(&client, &url).await;
        assert_eq!(status, 200);
        assert_eq!(restored["revision"], 2);
        assert_eq!(
            restored["browser"]["shortcuts"].as_array().map(Vec::len),
            Some(1)
        );
        assert_eq!(restored["browser"]["shortcuts"][0]["name"], "Docs");
        assert_eq!(
            restored["browser"]["localPorts"].as_array().map(Vec::len),
            Some(1)
        );
        assert_eq!(restored["browser"]["configuredPorts"], json!([3000, 8080]));
        assert_eq!(restored["browser"]["background"]["fit"], "repeat");
    }
    drop(client);
}

#[tokio::test]
async fn browser_download_routes_persist_settings_and_manage_files_without_launching_apps() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let dl_dir = temp.path().join("downloads");
    fs::create_dir_all(&dl_dir).unwrap();
    let file_a = dl_dir.join("a.txt");
    let file_b = dl_dir.join("b.txt");
    let missing_file = dl_dir.join("missing.txt");
    fs::write(&file_a, b"hello").unwrap();
    fs::write(&file_b, b"world").unwrap();
    let path_a = file_a.to_string_lossy().to_string();
    let path_b = file_b.to_string_lossy().to_string();
    let path_missing = missing_file.to_string_lossy().to_string();
    let dir_text = dl_dir.to_string_lossy().to_string();
    fs::create_dir_all(data.join("browser")).unwrap();
    let ledger = json!({
        "version": 1,
        "settings": {
            "mode": "auto",
            "defaultDir": dir_text,
            "migrateTrackedOnChange": false
        },
        "records": [
            {
                "id": "dl-1",
                "tabId": "browser-1",
                "url": "https://example.test/a.txt",
                "filename": "a.txt",
                "path": path_a,
                "receivedBytes": 5,
                "totalBytes": 5,
                "state": "completed",
                "startedAt": 10,
                "completedAt": 11,
                "canResume": false,
                "paused": false,
                "fromDefaultPath": true,
                "fileExists": true
            },
            {
                "id": "dl-2",
                "url": "https://example.test/missing.txt",
                "filename": "missing.txt",
                "path": path_missing,
                "receivedBytes": 3,
                "totalBytes": 3,
                "state": "completed",
                "startedAt": 20,
                "completedAt": 21,
                "fromDefaultPath": true,
                "fileExists": true
            },
            {
                "id": "dl-3",
                "url": "https://example.test/b.txt",
                "filename": "b.txt",
                "path": path_b,
                "receivedBytes": 5,
                "totalBytes": 5,
                "state": "completed",
                "startedAt": 30,
                "completedAt": 31,
                "fromDefaultPath": true,
                "fileExists": true
            }
        ]
    });
    fs::write(
        data.join("browser").join("downloads.json"),
        serde_json::to_string_pretty(&ledger).unwrap(),
    )
    .unwrap();
    let opener_log = temp.path().join("opener.log");
    let server = spawn_server(
        &data,
        vec![(
            "ADLO_BROWSER_DOWNLOAD_OPENER_LOG".to_string(),
            opener_log.clone().into_os_string(),
        )],
    );
    let base = server.base.clone();
    let client = Client::new();

    let (status, list) = get_json(&client, &format!("{base}/api/v1/browser/downloads")).await;
    assert_eq!(status, 200, "list: {list}");
    let records = list.as_array().unwrap();
    assert_eq!(records.len(), 3);
    assert_eq!(records[0]["id"], "dl-3");
    assert_eq!(records[0]["filename"], "b.txt");
    assert_eq!(records[0]["receivedBytes"], 5);
    assert_eq!(records[0]["state"], "completed");
    assert_eq!(records[0]["fromDefaultPath"], true);
    assert_eq!(records[0]["fileExists"], true);
    assert_eq!(records[1]["fileExists"], false);
    assert_eq!(records[1]["state"], "completed");

    let (status, settings) = get_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/settings"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(settings["mode"], "auto");
    assert_eq!(settings["defaultDir"], dir_text);
    assert_eq!(settings["migrateTrackedOnChange"], false);

    let (status, opened) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/open"),
        json!({"id": "dl-1"}),
    )
    .await;
    assert_eq!(status, 200, "open: {opened}");
    assert_eq!(opened, true);
    let (status, shown) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/show"),
        json!({"id": "dl-1"}),
    )
    .await;
    assert_eq!(status, 200, "show: {shown}");
    assert_eq!(shown, true);
    let (status, revealed) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/reveal"),
        json!({"id": "dl-1"}),
    )
    .await;
    assert_eq!(status, 200, "reveal: {revealed}");
    let (status, folder) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/open-folder"),
        json!({}),
    )
    .await;
    assert_eq!(status, 200, "open-folder: {folder}");
    assert_eq!(folder, true);
    let log_text = fs::read_to_string(&opener_log).unwrap();
    assert!(log_text.contains(&format!("open\t{path_a}")), "{log_text}");
    assert!(
        log_text.contains(&format!("reveal\t{path_a}")),
        "{log_text}"
    );
    assert!(
        log_text.matches(&format!("reveal\t{path_a}")).count() >= 2,
        "both show and reveal must invoke the injected opener: {log_text}"
    );
    assert!(
        log_text.contains(&format!("open-folder\t{dir_text}")),
        "{log_text}"
    );
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/open"),
        json!({"id": "dl-2"}),
    )
    .await;
    assert_eq!(status, 404, "missing file open: {error}");
    assert_eq!(error["code"], "not_found");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/open"),
        json!({"id": "missing"}),
    )
    .await;
    assert_eq!(status, 404, "unknown id: {error}");
    assert_eq!(error["code"], "not_found");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/redownload"),
        json!({"id": "dl-1", "tabId": "browser-1"}),
    )
    .await;
    assert_eq!(status, 503, "redownload without engine: {error}");
    assert_eq!(error["code"], "unavailable");
    assert!(
        error["message"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .contains("browser engine"),
        "{error}"
    );
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/remove"),
        json!({}),
    )
    .await;
    assert_eq!(status, 400, "missing id body: {error}");
    assert_eq!(error["code"], "invalid_request");

    let (status, updated) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/update-settings"),
        json!({"mode": "ask"}),
    )
    .await;
    assert_eq!(status, 200, "update-settings: {updated}");
    assert_eq!(updated["mode"], "ask");
    assert_eq!(updated["defaultDir"], dir_text);
    assert_eq!(updated["migrateTrackedOnChange"], false);
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/update-settings"),
        json!({"defaultDir": "relative/downloads"}),
    )
    .await;
    assert_eq!(status, 400, "relative dir: {error}");
    assert_eq!(error["code"], "invalid_request");

    let (status, deleted) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/delete-file"),
        json!({"id": "dl-3"}),
    )
    .await;
    assert_eq!(status, 200, "delete-file: {deleted}");
    assert_eq!(deleted, true);
    assert!(!file_b.exists());
    assert!(file_a.exists());
    let (status, remaining) = get_json(&client, &format!("{base}/api/v1/browser/downloads")).await;
    assert_eq!(status, 200);
    assert_eq!(remaining.as_array().unwrap().len(), 2);

    let (status, removed) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/remove"),
        json!({"id": "dl-2"}),
    )
    .await;
    assert_eq!(status, 200, "remove: {removed}");
    assert_eq!(removed, true);
    assert!(!file_b.exists());
    let (status, cleared) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/clear-history"),
        json!({}),
    )
    .await;
    assert_eq!(status, 200, "clear-history: {cleared}");
    assert_eq!(cleared, 1);
    let (status, empty) = get_json(&client, &format!("{base}/api/v1/browser/downloads")).await;
    assert_eq!(status, 200);
    assert_eq!(empty, json!([]));
    assert!(file_a.exists(), "clear history must not delete files");

    drop(client);
    drop(server);
    let restarted = spawn_server(
        &data,
        vec![(
            "ADLO_BROWSER_DOWNLOAD_OPENER_LOG".to_string(),
            opener_log.into_os_string(),
        )],
    );
    let client = Client::new();
    let (status, settings) = get_json(
        &client,
        &format!("{}/api/v1/browser/downloads/settings", restarted.base),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(settings["mode"], "ask");
    assert_eq!(settings["defaultDir"], dir_text);
    let (status, list) = get_json(
        &client,
        &format!("{}/api/v1/browser/downloads", restarted.base),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(list, json!([]));
    drop(client);
}

struct FakeDownloadEngine {
    handle: Option<std::thread::JoinHandle<()>>,
}

impl FakeDownloadEngine {
    fn spawn(socket: PathBuf, file_a: PathBuf, file_b: PathBuf) -> Self {
        let _ = fs::remove_file(&socket);
        let listener = ContractUnixListener::bind(&socket).expect("bind fake download socket");
        let path_a = file_a.to_string_lossy().to_string();
        let path_b = file_b.to_string_lossy().to_string();
        let handle = std::thread::spawn(move || {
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
                match value.get("type").and_then(Value::as_str) {
                    Some("hello") => send_browser_line(
                        &mut writer,
                        &json!({
                            "type": "ready",
                            "chromium_major": 158,
                            "pid": 77,
                            "downloads": true,
                            "extensions": false,
                            "software_frames": true,
                            "cpu_shm_version": 0
                        }),
                    ),
                    Some("open_tab") => {
                        let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                        let files = [
                            json!({"id":"file_1","name":"a.txt","mime":"text/plain","bytes":0,"state":"pending","path":path_a,"source_url":"https://example.test/a.txt"}),
                            json!({"id":"file_1","name":"a.txt","mime":"text/plain","bytes":5,"state":"completed","path":path_a,"source_url":"https://example.test/a.txt"}),
                            json!({"id":"file_2","name":"b.txt","mime":"text/plain","bytes":1,"state":"pending","path":path_b,"source_url":"https://example.test/b.txt"}),
                        ];
                        for file in files {
                            send_browser_line(
                                &mut writer,
                                &json!({"type": "download", "tab_id": tab_id, "file": file}),
                            );
                        }
                    }
                    Some("close_tab") => {
                        let tab_id = value["tab_id"].as_u64().unwrap_or(0);
                        send_browser_line(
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
            handle: Some(handle),
        }
    }

    fn join(mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

async fn wait_downloads(client: &Client, base: &str, predicate: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let (status, list) = get_json(client, &format!("{base}/api/v1/browser/downloads")).await;
        assert_eq!(status, 200);
        if predicate(&list) {
            return list;
        }
        if Instant::now() >= deadline {
            panic!("downloads did not match before timeout: {list}");
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn browser_download_events_and_controls_follow_real_fake_engine_stream() {
    let temp = tempfile::tempdir().unwrap();
    let socket = temp.path().join("browser-downloads.sock");
    let data = temp.path().join("data");
    let old_dir = temp.path().join("old-dl");
    let new_dir = temp.path().join("new-dl");
    fs::create_dir_all(&old_dir).unwrap();
    fs::create_dir_all(&new_dir).unwrap();
    let file_a = old_dir.join("a.txt");
    let file_b = old_dir.join("b.txt");
    fs::write(&file_a, b"hello").unwrap();
    let engine = FakeDownloadEngine::spawn(socket.clone(), file_a.clone(), file_b.clone());
    let server = spawn_server(
        &data,
        vec![(
            "ADLO_BROWSER_SOCKET".to_string(),
            socket.clone().into_os_string(),
        )],
    );
    let base = server.base.clone();
    let client = Client::new();
    let (mut ws, _initial) = connect_ws_ready(server.port).await;

    let (status, state) = get_json(&client, &format!("{base}/api/v1/browser/state")).await;
    assert_eq!(status, 200, "state: {state}");
    assert_eq!(state["connected"], true);

    let (status, tab) = post_json(
        &client,
        &format!("{base}/api/v1/browser/tabs"),
        json!({"url": "https://example.test/page", "widthPt": 640, "heightPt": 480}),
    )
    .await;
    assert_eq!(status, 200, "tab: {tab}");
    assert_eq!(tab["id"], "browser-1");

    let list = wait_downloads(&client, &base, |list| {
        let records = list.as_array().map(Vec::as_slice).unwrap_or(&[]);
        records.len() >= 2
            && records
                .iter()
                .any(|record| record["id"] == "file_1" && record["state"] == "completed")
    })
    .await;
    let records = list.as_array().unwrap();
    let a = records
        .iter()
        .find(|record| record["id"] == "file_1")
        .unwrap();
    assert_eq!(a["tabId"], "browser-1");
    assert_eq!(a["filename"], "a.txt");
    assert_eq!(a["url"], "https://example.test/a.txt");
    assert_eq!(a["receivedBytes"], 5);
    assert_eq!(a["fileExists"], true);
    assert!(a["completedAt"].is_number());
    let b = records
        .iter()
        .find(|record| record["id"] == "file_2")
        .unwrap();
    assert_eq!(b["state"], "inProgress");
    assert_eq!(b["fileExists"], false);

    // Wait for the download event on the existing websocket stream.
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut saw_updated = false;
    while Instant::now() < deadline {
        let event = next_event(&mut ws, 300).await;
        if event["type"] == "browser.download.updated"
            && event["payload"]["id"] == "file_1"
            && event["payload"]["state"] == "completed"
        {
            assert_eq!(event["payload"]["filename"], "a.txt");
            saw_updated = true;
            break;
        }
    }
    assert!(saw_updated, "expected browser.download.updated event");

    for route in ["pause", "cancel"] {
        let (status, record) = post_json(
            &client,
            &format!("{base}/api/v1/browser/downloads/{route}"),
            json!({"id": "file_2"}),
        )
        .await;
        assert_eq!(status, 200, "{route}: {record}");
        assert_eq!(record["id"], "file_2");
    }
    let (status, record) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/redownload"),
        json!({"id": "file_1", "tabId": "browser-1"}),
    )
    .await;
    assert_eq!(status, 200, "redownload: {record}");
    assert_eq!(record["id"], "file_1");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/redownload"),
        json!({"id": "file_2", "tabId": "browser-1"}),
    )
    .await;
    assert_eq!(status, 400, "active redownload: {error}");
    assert_eq!(error["code"], "invalid_request");

    let old_text = old_dir.to_string_lossy().to_string();
    let new_text = new_dir.to_string_lossy().to_string();
    let (status, settings) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/update-settings"),
        json!({"defaultDir": old_text}),
    )
    .await;
    assert_eq!(status, 200, "old dir settings: {settings}");
    let list = wait_downloads(&client, &base, |list| {
        list.as_array()
            .unwrap()
            .iter()
            .any(|record| record["id"] == "file_1" && record["fromDefaultPath"] == true)
    })
    .await;
    assert!(!list.as_array().unwrap().is_empty());

    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/update-settings"),
        json!({"defaultDir": new_text, "migrateTrackedOnChange": true}),
    )
    .await;
    assert_eq!(status, 400, "migration with active download: {error}");
    assert_eq!(error["code"], "invalid_request");
    assert!(
        error["message"]
            .as_str()
            .unwrap_or_default()
            .contains("downloads_active")
    );
    assert!(file_a.is_file());

    let (status, removed) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/remove"),
        json!({"id": "file_2"}),
    )
    .await;
    assert_eq!(status, 200, "remove active record: {removed}");
    assert_eq!(removed, true);
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut saw_changed = false;
    while Instant::now() < deadline {
        let event = next_event(&mut ws, 300).await;
        if event["type"] == "browser.downloads.changed" {
            let downloads = event["payload"]["downloads"].as_array().unwrap();
            if downloads.iter().all(|record| record["id"] != "file_2") {
                saw_changed = true;
                break;
            }
        }
    }
    assert!(saw_changed, "expected browser.downloads.changed event");

    let (status, settings) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/update-settings"),
        json!({"defaultDir": new_text, "migrateTrackedOnChange": true}),
    )
    .await;
    assert_eq!(status, 200, "migrate: {settings}");
    assert_eq!(settings["defaultDir"], new_text);
    assert_eq!(settings["migrateTrackedOnChange"], true);
    let moved_a = new_dir.join("a.txt");
    assert!(moved_a.is_file());
    assert!(!file_a.exists());
    let list = wait_downloads(&client, &base, |list| {
        list.as_array().unwrap().iter().any(|record| {
            record["id"] == "file_1"
                && record["path"] == moved_a.to_string_lossy().as_ref()
                && record["fromDefaultPath"] == true
        })
    })
    .await;
    assert_eq!(list.as_array().unwrap().len(), 1);

    drop(client);
    drop(ws);
    drop(server);
    engine.join();
    let _ = fs::remove_file(&socket);
}

#[tokio::test]
async fn app_info_reports_real_runtime_paths_and_current_workspace() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let server = spawn_server(&data, vec![]);
    let client = Client::new();
    let base = server.base.clone();

    let (status, info) = get_json(&client, &format!("{base}/api/v1/app/info")).await;
    assert_eq!(status, 200);
    assert_eq!(info["appName"], "Adlo");
    assert!(
        info["version"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    );
    assert_eq!(info["runtime"]["shell"], "native-wasm");
    assert!(
        info["runtime"]["os"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    );
    assert!(
        info["runtime"]["arch"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    );
    assert!(
        info["runtime"]["logDir"]
            .as_str()
            .unwrap()
            .replace('\\', "/")
            .ends_with("logs")
    );
    assert!(
        info["dataDir"]
            .as_str()
            .unwrap()
            .replace('\\', "/")
            .ends_with("data")
    );
    assert!(info["currentWorkspace"].is_null());
    assert!(info["runtime"].get("tauriVersion").is_none());
    assert!(info["runtime"].get("webviewVersion").is_none());
    assert_eq!(info["preferences"]["language"], "system");

    let workspace = temp.path().join("workspace-info");
    fs::create_dir_all(&workspace).unwrap();
    let (status, _) = post_json(
        &client,
        &format!("{base}/api/v1/workspace/open"),
        json!({"workspacePath": workspace.to_string_lossy()}),
    )
    .await;
    assert_eq!(status, 200);
    let (_, info) = get_json(&client, &format!("{base}/api/v1/app/info")).await;
    assert_eq!(info["currentWorkspace"]["name"], "workspace-info");
    drop(client);
    drop(server);
}

#[tokio::test]
async fn extended_preferences_validate_persist_across_restart_and_reset() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let client = Client::new();
    let prefs_url;
    {
        let server = spawn_server(&data, vec![]);
        let base = server.base.clone();
        prefs_url = format!("{base}/api/v1/preferences");
        let (status, prefs) = get_json(&client, &prefs_url).await;
        assert_eq!(status, 200);
        assert_eq!(prefs["language"], "system");
        assert_eq!(prefs["logLevel"], "info");
        assert_eq!(prefs["terminalLogMode"], "overwrite");
        assert_eq!(prefs["debugLogMode"], "overwrite");
        assert_eq!(prefs["maxConcurrentWorkspaces"], 6);
        assert_eq!(prefs["linkOpenMethod"], "middle");
        assert_eq!(prefs["agentLinkIntercept"], false);
        assert_eq!(prefs["fonts"]["uiFont"], "");
        assert!(prefs["keybinds"].as_object().unwrap().is_empty());

        let (status, updated) = patch_json(
            &client,
            &prefs_url,
            json!({
                "themeMode": "dark",
                "language": "en-US",
                "logLevel": "debug",
                "terminalLogMode": "append",
                "debugLogMode": "multi",
                "fonts": {"uiFont": "Inter", "codeFont": "JetBrains Mono", "terminalFont": ""},
                "keybinds": {"settings.open": "mod+k"},
                "maxConcurrentWorkspaces": 8,
                "workspacePriorityIds": ["ws-a"],
                "workspaceDeferredIds": ["ws-b"],
                "workspaceNaturalOrder": ["ws-c", "ws-a"],
                "linkOpenMethod": "panel",
                "agentLinkIntercept": true
            }),
        )
        .await;
        assert_eq!(status, 200, "patch failed: {updated}");
        assert_eq!(updated["logLevel"], "debug");
        assert_eq!(updated["terminalLogMode"], "append");
        assert_eq!(updated["debugLogMode"], "multi");
        assert_eq!(updated["fonts"]["uiFont"], "Inter");
        assert_eq!(updated["keybinds"]["settings.open"], "mod+k");
        assert_eq!(updated["maxConcurrentWorkspaces"], 8);
        assert_eq!(updated["workspacePriorityIds"], json!(["ws-a"]));
        assert_eq!(updated["workspaceDeferredIds"], json!(["ws-b"]));
        assert_eq!(updated["workspaceNaturalOrder"], json!(["ws-c", "ws-a"]));
        assert_eq!(updated["linkOpenMethod"], "panel");
        assert_eq!(updated["agentLinkIntercept"], true);

        for bad in [
            json!({}),
            json!({"maxConcurrentWorkspaces": 0}),
            json!({"maxConcurrentWorkspaces": 21}),
            json!({"workspacePriorityIds": ["same"], "workspaceDeferredIds": ["same"]}),
            json!({"workspacePriorityIds": ["dup", "dup"]}),
            json!({"keybinds": {"settings.open": " "}}),
            json!({"fonts": {"uiFont": "bad\nfont"}}),
            json!({"envSources": {"nope": "auto"}}),
        ] {
            let (status, error) = patch_json(&client, &prefs_url, bad.clone()).await;
            assert_eq!(status, 400, "expected 400 for {bad}, got {error}");
            assert_eq!(error["code"], "invalid_request");
        }
        drop(client);
        drop(server);
    }
    {
        let server = spawn_server(&data, vec![]);
        let base = server.base.clone();
        let client = Client::new();
        let (status, prefs) = get_json(&client, &format!("{base}/api/v1/preferences")).await;
        assert_eq!(status, 200);
        assert_eq!(prefs["themeMode"], "dark");
        assert_eq!(prefs["language"], "en-US");
        assert_eq!(prefs["logLevel"], "debug");
        assert_eq!(prefs["terminalLogMode"], "append");
        assert_eq!(prefs["debugLogMode"], "multi");
        assert_eq!(prefs["fonts"]["codeFont"], "JetBrains Mono");
        assert_eq!(prefs["keybinds"]["settings.open"], "mod+k");
        assert_eq!(prefs["maxConcurrentWorkspaces"], 8);
        assert_eq!(prefs["workspacePriorityIds"], json!(["ws-a"]));
        assert_eq!(prefs["workspaceDeferredIds"], json!(["ws-b"]));
        assert_eq!(prefs["workspaceNaturalOrder"], json!(["ws-c", "ws-a"]));
        assert_eq!(prefs["linkOpenMethod"], "panel");
        assert_eq!(prefs["agentLinkIntercept"], true);
        let (_, info) = get_json(&client, &format!("{base}/api/v1/app/info")).await;
        assert_eq!(info["preferences"]["keybinds"]["settings.open"], "mod+k");
        let (status, reset) = patch_json(
            &client,
            &format!("{base}/api/v1/preferences"),
            json!({"reset": true}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(reset["language"], "system");
        assert_eq!(reset["logLevel"], "info");
        assert_eq!(reset["maxConcurrentWorkspaces"], 6);
        assert!(reset["keybinds"].as_object().unwrap().is_empty());
        assert_eq!(reset["linkOpenMethod"], "middle");
    }
}

#[tokio::test]
async fn storage_status_reports_real_data_layout_and_is_read_only() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let client = Client::new();
    let server = spawn_server(&data, vec![]);
    let base = server.base.clone();

    // Real files in the fresh data layout, including foreign files that must
    // be preserved and reported.
    write_fixture(&data.join("preferences.json"), "1234567890");
    write_fixture(&data.join("env-config.json"), "12345");
    write_fixture(
        &data.join("config").join("download-sources.json"),
        "1234567",
    );
    write_fixture(&data.join("clipboard").join("history.json"), "123");
    write_fixture(
        &data.join("clipboard").join("images").join("a.png"),
        "12345",
    );
    write_fixture(&data.join("clipboard").join("user.txt"), "12");
    write_fixture(
        &data.join("browser").join("profile").join("Preferences"),
        "1234",
    );
    write_fixture(&data.join("browser").join("stray.bin"), "1");
    write_fixture(
        &data
            .join("harnesses")
            .join("dsh")
            .join("versions")
            .join("selected.txt"),
        "1",
    );
    write_fixture(&data.join("harnesses").join("other.txt"), "12");
    write_fixture(
        &data.join("env-hosted").join("node").join("VERSION"),
        "123456",
    );
    write_fixture(&data.join("env-hosted").join("intruder.txt"), "1");
    write_fixture(&data.join("logs").join("fixture.log"), "1234");
    write_fixture(&data.join("logs").join("notes.txt"), "12");

    let url = format!("{base}/api/v1/storage/status");
    let (status, body) = get_json(&client, &url).await;
    assert_eq!(status, 200, "storage status failed: {body}");
    assert_eq!(body["mode"], "unified");
    assert_eq!(body["readOnly"], true);
    assert_eq!(body["root"], data.to_string_lossy().as_ref());
    assert_eq!(body["defaultRoot"], data.to_string_lossy().as_ref());
    assert_eq!(body["dataDir"], data.to_string_lossy().as_ref());
    assert!(body["logDir"].as_str().unwrap().ends_with("logs"));
    assert!(!body["categories"].as_array().unwrap().is_empty());

    let category = |key: &str| {
        body["categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|category| category["key"] == key)
            .unwrap_or_else(|| panic!("missing category {key}: {body}"))
    };
    assert_eq!(category("preferences")["exists"], true);
    assert_eq!(category("preferences")["bytes"], 10);
    assert_eq!(category("preferences")["fileCount"], 1);
    assert_eq!(category("preferences")["immutable"], false);
    assert_eq!(category("config")["bytes"], 7);
    assert_eq!(category("clipboard")["bytes"], 10);
    assert_eq!(category("clipboard")["fileCount"], 3);
    assert_eq!(category("clipboard")["foreignFiles"], json!(["user.txt"]));
    assert_eq!(category("browser")["bytes"], 5);
    assert_eq!(category("browser")["foreignFiles"], json!(["stray.bin"]));
    assert_eq!(category("harnesses")["bytes"], 3);
    assert_eq!(category("harnesses")["foreignFiles"], json!(["other.txt"]));
    assert_eq!(category("env_hosted")["bytes"], 7);
    assert_eq!(
        category("env_hosted")["foreignFiles"],
        json!(["intruder.txt"])
    );
    assert_eq!(category("logs")["foreignFiles"], json!(["notes.txt"]));
    assert!(category("logs")["bytes"].as_u64().unwrap() >= 6);
    assert!(category("plugins")["exists"].as_bool().unwrap());

    let omitted: Vec<&str> = body["omittedCategories"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["key"].as_str())
        .collect();
    for key in [
        "database",
        "downloads_db",
        "site_meta_db",
        "tree_cache",
        "snapshot",
        "credentials_fallback",
        "downloads_default",
    ] {
        assert!(omitted.contains(&key), "missing omitted category {key}");
    }
    let tools: Vec<&str> = body["toolPaths"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["key"].as_str())
        .collect();
    assert_eq!(tools, ["node", "git", "bash", "cef", "dsh", "opencode"]);
    for tool in body["toolPaths"].as_array().unwrap() {
        assert!(tool["source"].is_string());
        assert!(tool["detected"].is_boolean());
        assert!(tool["path"].is_string() || tool["path"].is_null());
    }

    // Read-only: the route must not create/delete fixture files.
    assert_eq!(
        fs::read_to_string(data.join("clipboard").join("user.txt")).unwrap(),
        "12"
    );
    // Removing a category directory yields exists=false without an error.
    fs::remove_dir_all(data.join("browser")).unwrap();
    let (status, body) = get_json(&client, &url).await;
    assert_eq!(status, 200);
    let browser = body["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|category| category["key"] == "browser")
        .unwrap();
    assert_eq!(browser["exists"], false);
    assert_eq!(browser["bytes"], 0);
}

#[tokio::test]
async fn browser_default_status_is_read_only_and_never_registers() {
    // Only the read-only status route is exercised here. The register route
    // writes the Windows per-user registry and is never called by tests.
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let client = Client::new();
    let server = spawn_server(&data, vec![]);
    let (status, body) = get_json(
        &client,
        &format!("{}/api/v1/browser/default-status", server.base),
    )
    .await;
    assert_eq!(status, 200, "default status failed: {body}");
    assert!(body["supported"].is_boolean());
    assert!(body["isDefault"].is_boolean());
    assert!(body["httpDefault"].is_boolean());
    assert!(body["httpsDefault"].is_boolean());
    assert!(body["htmlDefault"].is_boolean());
    #[cfg(not(windows))]
    {
        assert_eq!(body["supported"], false);
        assert_eq!(body["isDefault"], false);
    }
    #[cfg(windows)]
    {
        if body["supported"] == true {
            assert_eq!(
                body["isDefault"],
                body["httpDefault"].as_bool().unwrap()
                    && body["httpsDefault"].as_bool().unwrap()
                    && body["htmlDefault"].as_bool().unwrap()
            );
        }
    }
}

#[tokio::test]
async fn browser_preferences_validate_persist_across_restart_and_reset() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let client = Client::new();
    let download_dir = std::env::temp_dir()
        .join("adlo-contract-downloads")
        .to_string_lossy()
        .into_owned();
    let prefs_url;
    {
        let server = spawn_server(&data, vec![]);
        let base = server.base.clone();
        prefs_url = format!("{base}/api/v1/preferences");
        let (status, prefs) = get_json(&client, &prefs_url).await;
        assert_eq!(status, 200);
        assert_eq!(prefs["browserShareProfile"], true);
        assert_eq!(prefs["browserDefaultOpenLocation"], "center");
        assert_eq!(prefs["browserSuspendWhitelistEnabled"], false);
        assert_eq!(prefs["browserSuspendWhitelist"], json!([]));
        assert_eq!(prefs["browserInactiveTabSuspendMs"], 900_000);
        assert_eq!(prefs["downloadMode"], "auto");
        assert!(prefs["downloadDefaultDir"].is_null());
        assert_eq!(prefs["migrateTrackedOnChange"], false);

        let (status, updated) = patch_json(
            &client,
            &prefs_url,
            json!({
                "browserShareProfile": false,
                "browserDefaultOpenLocation": "panel",
                "browserSuspendWhitelistEnabled": true,
                "browserSuspendWhitelist": [
                    "https://Docs.Example.com:443/path",
                    "https://docs.example.com",
                    "http://127.0.0.1:3080/"
                ],
                "browserInactiveTabSuspendMs": 0,
                "downloadMode": "ask",
                "downloadDefaultDir": download_dir,
                "migrateTrackedOnChange": true
            }),
        )
        .await;
        assert_eq!(status, 200, "browser prefs patch failed: {updated}");
        assert_eq!(updated["browserShareProfile"], false);
        assert_eq!(updated["browserDefaultOpenLocation"], "panel");
        assert_eq!(updated["browserSuspendWhitelistEnabled"], true);
        assert_eq!(
            updated["browserSuspendWhitelist"],
            json!(["https://docs.example.com", "http://127.0.0.1:3080"])
        );
        assert_eq!(updated["browserInactiveTabSuspendMs"], 0);
        assert_eq!(updated["downloadMode"], "ask");
        assert_eq!(updated["downloadDefaultDir"], download_dir);
        assert_eq!(updated["migrateTrackedOnChange"], true);

        for bad in [
            json!({"browserSuspendWhitelist": ["ftp://example.com"]}),
            json!({"browserSuspendWhitelist": ["not a url"]}),
            json!({"browserDefaultOpenLocation": "elsewhere"}),
            json!({"downloadMode": "always"}),
            json!({"downloadDefaultDir": "relative/path"}),
            json!({"browserInactiveTabSuspendMs": 500}),
            json!({"browserInactiveTabSuspendMs": 2_592_000_001u64}),
        ] {
            let (status, error) = patch_json(&client, &prefs_url, bad.clone()).await;
            assert_eq!(status, 400, "expected 400 for {bad}, got {error}");
            assert_eq!(error["code"], "invalid_request");
        }
        // Maximum custom timeout (30 days) is accepted.
        let (status, updated) = patch_json(
            &client,
            &prefs_url,
            json!({"browserInactiveTabSuspendMs": 2_592_000_000u64}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(updated["browserInactiveTabSuspendMs"], 2_592_000_000u64);
        // Clearing the download directory via empty string persists null.
        let (status, cleared) =
            patch_json(&client, &prefs_url, json!({"downloadDefaultDir": ""})).await;
        assert_eq!(status, 200);
        assert!(cleared["downloadDefaultDir"].is_null());
        drop(client);
        drop(server);
    }
    {
        let server = spawn_server(&data, vec![]);
        let base = server.base.clone();
        let client = Client::new();
        let (status, prefs) = get_json(&client, &format!("{base}/api/v1/preferences")).await;
        assert_eq!(status, 200);
        assert_eq!(prefs["browserShareProfile"], false);
        assert_eq!(prefs["browserDefaultOpenLocation"], "panel");
        assert_eq!(prefs["browserSuspendWhitelistEnabled"], true);
        assert_eq!(
            prefs["browserSuspendWhitelist"],
            json!(["https://docs.example.com", "http://127.0.0.1:3080"])
        );
        assert_eq!(prefs["browserInactiveTabSuspendMs"], 2_592_000_000u64);
        assert_eq!(prefs["downloadMode"], "ask");
        assert!(prefs["downloadDefaultDir"].is_null());
        assert_eq!(prefs["migrateTrackedOnChange"], true);
        let (status, reset) = patch_json(
            &client,
            &format!("{base}/api/v1/preferences"),
            json!({"reset": true}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(reset["browserShareProfile"], true);
        assert_eq!(reset["browserDefaultOpenLocation"], "center");
        assert_eq!(reset["browserSuspendWhitelistEnabled"], false);
        assert_eq!(reset["browserSuspendWhitelist"], json!([]));
        assert_eq!(reset["browserInactiveTabSuspendMs"], 900_000);
        assert_eq!(reset["downloadMode"], "auto");
        assert!(reset["downloadDefaultDir"].is_null());
        assert_eq!(reset["migrateTrackedOnChange"], false);
    }
}

fn write_no_proxy_download_source_config(data_dir: &Path) {
    let config_dir = data_dir.join("config");
    fs::create_dir_all(&config_dir).unwrap();
    fs::write(
        config_dir.join("download-sources.json"),
        json!({
            "proxy": {
                "mode": "none",
                "http_proxy": null,
                "https_proxy": null,
                "no_proxy": null
            }
        })
        .to_string(),
    )
    .unwrap();
}

async fn spawn_mock_update_source(
    routes: Vec<(&'static str, u16, Value)>,
) -> (String, tokio::task::JoinHandle<()>) {
    let entries: Arc<Vec<(&'static str, u16, String)>> = Arc::new(
        routes
            .into_iter()
            .map(|(path, status, body)| (path, status, body.to_string()))
            .collect(),
    );
    let router = axum::Router::new().fallback(move |request: axum::extract::Request| {
        let entries = Arc::clone(&entries);
        async move {
            let path = format!("/{}", request.uri().path().trim_start_matches('/'));
            let found = entries
                .iter()
                .find(|(route, _, _)| *route == path.as_str())
                .cloned();
            match found {
                Some((_, status, body)) => (
                    axum::http::StatusCode::from_u16(status).unwrap(),
                    [(axum::http::header::CONTENT_TYPE, "application/json")],
                    body,
                ),
                None => (
                    axum::http::StatusCode::NOT_FOUND,
                    [(axum::http::header::CONTENT_TYPE, "application/json")],
                    json!({"error": "not found"}).to_string(),
                ),
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    (format!("http://{addr}"), handle)
}

fn update_manifest(version: &str, notes: &str) -> Value {
    json!({
        "version": version,
        "notes": notes,
        "pub_date": "2026-12-28T13:24:34Z",
        "platforms": {
            "windows-x86_64": {
                "url": format!("https://example.test/Adlo_{version}_x64-setup.exe"),
                "signature": "dGVzdC1zaWduYXR1cmU="
            }
        }
    })
}

#[tokio::test]
async fn update_check_merges_mock_sources_notes_language_and_unavailable_truthfully() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    fs::create_dir_all(&data).unwrap();
    write_no_proxy_download_source_config(&data);
    let notes = "## 涓枃鏇存柊\n- 淇宕╂簝\n\n## English\n- Fixed a crash";
    let (mock_base, _mock) = spawn_mock_update_source(vec![
        ("/gitee", 200, update_manifest("v0.4.0", notes)),
        ("/github", 200, update_manifest("0.3.0", "")),
    ])
    .await;
    let sources = format!("{mock_base}/gitee,{mock_base}/github");
    let server = spawn_server(
        &data,
        vec![("ADLO_UPDATE_SOURCES".into(), OsString::from(sources))],
    );
    let client = Client::new();
    let url = format!("{}/api/v1/update/check", server.base);

    let (status, result) = post_json(
        &client,
        &url,
        json!({
            "currentVersion": "0.3.0",
            "language": "en-US",
            "target": "windows-x86_64"
        }),
    )
    .await;
    assert_eq!(status, 200, "result: {result}");
    assert_eq!(result["currentVersion"], "0.3.0");
    assert_eq!(result["decision"], "update_available");
    assert_eq!(result["newestVersion"], "0.4.0");
    assert_eq!(result["notes"], "Fixed a crash");
    assert_eq!(
        result["downloadUrl"],
        "https://example.test/Adlo_v0.4.0_x64-setup.exe"
    );
    assert!(
        result["source"]
            .as_str()
            .is_some_and(|source| source.ends_with("/gitee"))
    );
    assert!(result["checkedAt"].as_u64().is_some_and(|value| value > 0));
    assert_eq!(result["sources"][0]["state"], "update");
    assert_eq!(result["sources"][1]["state"], "up_to_date");
    assert!(result.get("error").is_none_or(Value::is_null));

    // Chinese summary selects the Chinese section before `## English`.
    let (status, zh) = post_json(
        &client,
        &url,
        json!({"currentVersion": "0.3.0", "language": "zh", "target": "windows-x86_64"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(zh["notes"], "涓枃鏇存柊\n淇宕╂簝");

    // Current version already newest -> up_to_date.
    let (status, current) = post_json(
        &client,
        &url,
        json!({"currentVersion": "0.4.0", "language": "zh"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(current["decision"], "up_to_date");
    assert!(current["newestVersion"].is_null());
    assert_eq!(current["sources"][0]["state"], "up_to_date");

    // Invalid target key is rejected at the route, not guessed.
    let (status, error) = post_json(
        &client,
        &url,
        json!({"currentVersion": "0.3.0", "target": "windows-loongarch64"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");

    // Empty body uses server defaults instead of failing.
    let (status, defaulted) = post_json(&client, &url, json!({})).await;
    assert_eq!(status, 200);
    assert!(
        defaulted["currentVersion"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    );
}

#[tokio::test]
async fn update_check_reports_all_sources_unavailable_and_survives_another_source_failing() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    fs::create_dir_all(&data).unwrap();
    write_no_proxy_download_source_config(&data);
    let (mock_base, _mock) = spawn_mock_update_source(vec![
        ("/broken", 502, json!({"error": "upstream"})),
        ("/current", 200, update_manifest("0.3.0", "")),
    ])
    .await;

    let all_broken = format!("{mock_base}/broken,{mock_base}/missing");
    {
        let server = spawn_server(
            &data,
            vec![(
                "ADLO_UPDATE_SOURCES".into(),
                OsString::from(all_broken.clone()),
            )],
        );
        let client = Client::new();
        let (status, result) = post_json(
            &client,
            &format!("{}/api/v1/update/check", server.base),
            json!({"currentVersion": "0.3.0", "target": "windows-x86_64"}),
        )
        .await;
        assert_eq!(status, 200, "result: {result}");
        assert_eq!(result["decision"], "unavailable");
        assert!(result["newestVersion"].is_null());
        assert!(
            result["error"]
                .as_str()
                .is_some_and(|error| error.contains("502"))
        );
        assert_eq!(result["sources"][0]["state"], "unavailable");
        assert_eq!(result["sources"][1]["state"], "unavailable");
        assert!(result["sources"][0]["error"].as_str().is_some());
    }

    // One failed source must not flip a real up_to_date answer into failure.
    let mixed = format!("{mock_base}/broken,{mock_base}/current");
    let server = spawn_server(
        &data,
        vec![("ADLO_UPDATE_SOURCES".into(), OsString::from(mixed))],
    );
    let client = Client::new();
    let (status, result) = post_json(
        &client,
        &format!("{}/api/v1/update/check", server.base),
        json!({"currentVersion": "0.3.0", "target": "windows-x86_64"}),
    )
    .await;
    assert_eq!(status, 200, "result: {result}");
    assert_eq!(result["decision"], "up_to_date");
    assert!(result["error"].is_null());
    assert_eq!(result["sources"][0]["state"], "unavailable");
    assert_eq!(result["sources"][1]["state"], "up_to_date");
}

#[tokio::test]
async fn update_preferences_validate_persist_across_restart_and_reset() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let client = Client::new();
    {
        let server = spawn_server(&data, vec![]);
        let base = server.base.clone();
        let (status, bad) = patch_json(
            &client,
            &format!("{base}/api/v1/preferences"),
            json!({"skippedUpdateVersion": "0.4 bad"}),
        )
        .await;
        assert_eq!(status, 400);
        assert_eq!(bad["code"], "invalid_request");

        let (status, prefs) = patch_json(
            &client,
            &format!("{base}/api/v1/preferences"),
            json!({"skippedUpdateVersion": "v0.4.0", "updateLastCheckedAt": 1767000000000u64}),
        )
        .await;
        assert_eq!(status, 200, "prefs: {prefs}");
        assert_eq!(prefs["skippedUpdateVersion"], "0.4.0");
        assert_eq!(prefs["updateLastCheckedAt"], 1_767_000_000_000u64);
    }
    {
        let server = spawn_server(&data, vec![]);
        let (status, prefs) =
            get_json(&client, &format!("{}/api/v1/preferences", server.base)).await;
        assert_eq!(status, 200);
        assert_eq!(prefs["skippedUpdateVersion"], "0.4.0");
        assert_eq!(prefs["updateLastCheckedAt"], 1_767_000_000_000u64);
        let (status, reset) = patch_json(
            &client,
            &format!("{}/api/v1/preferences", server.base),
            json!({"reset": true}),
        )
        .await;
        assert_eq!(status, 200);
        assert!(reset["skippedUpdateVersion"].is_null());
        assert!(reset["updateLastCheckedAt"].is_null());
    }
}

#[tokio::test]
async fn r28_download_preferences_sync_with_browser_runtime_and_survive_restart() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let download_dir = temp.path().join("downloads");
    let dir_text = download_dir.to_string_lossy().to_string();
    let client = Client::new();
    {
        let server = spawn_server(&data, vec![]);
        let (status, prefs) = patch_json(
            &client,
            &format!("{}/api/v1/preferences", server.base),
            json!({
                "downloadMode": "ask",
                "downloadDefaultDir": dir_text,
                "migrateTrackedOnChange": true,
            }),
        )
        .await;
        assert_eq!(status, 200, "patch preferences: {prefs}");
        assert_eq!(prefs["downloadMode"], "ask");
        assert_eq!(prefs["downloadDefaultDir"], dir_text);
        let (status, settings) = get_json(
            &client,
            &format!("{}/api/v1/browser/downloads/settings", server.base),
        )
        .await;
        assert_eq!(status, 200, "download settings: {settings}");
        assert_eq!(settings["mode"], "ask");
        assert_eq!(settings["defaultDir"], dir_text);
        assert_eq!(settings["migrateTrackedOnChange"], true);
    }
    {
        let restarted = spawn_server(&data, vec![]);
        let (status, settings) = get_json(
            &client,
            &format!("{}/api/v1/browser/downloads/settings", restarted.base),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(settings["mode"], "ask");
        assert_eq!(settings["defaultDir"], dir_text);
        assert_eq!(settings["migrateTrackedOnChange"], true);
    }
}
