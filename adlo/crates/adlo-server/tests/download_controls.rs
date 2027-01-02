//! Browser download control route tests against a real fake engine socket.

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Write as IoWrite};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
use std::os::unix::net::UnixListener;
#[cfg(windows)]
use uds_windows::UnixListener;

use reqwest::Client;
use serde_json::{Value, json};

struct ServerProcess {
    child: Child,
    base: String,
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
        thread::sleep(Duration::from_millis(25));
    }
    let port = port.expect("adlo-server did not publish its port within 10s");
    ServerProcess {
        child,
        base: format!("http://127.0.0.1:{port}"),
    }
}

fn send_line(writer: &mut impl IoWrite, value: &Value) {
    let mut line = serde_json::to_string(value).unwrap();
    line.push('\n');
    writer.write_all(line.as_bytes()).unwrap();
    writer.flush().unwrap();
}

fn spawn_fake_engine(
    socket: PathBuf,
    active_path: String,
    done_path: String,
    retry_path: String,
) -> (Arc<Mutex<Vec<Value>>>, thread::JoinHandle<()>) {
    let _ = fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).expect("bind fake engine socket");
    let received = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&received);
    let handle = thread::spawn(move || {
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
            captured.lock().unwrap().push(value.clone());
            match value.get("type").and_then(Value::as_str) {
                Some("hello") => send_line(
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
                        ];
                        for file in files {
                            send_line(
                                &mut writer,
                                &json!({"type": "download", "tab_id": tab_id, "file": file}),
                            );
                        }
                    } else if url.contains("retry") {
                        send_line(
                            &mut writer,
                            &json!({
                                "type": "download",
                                "tab_id": tab_id,
                                "file": {
                                    "id": format!("engine_retry_{tab_id}"),
                                    "name": "retry.txt",
                                    "mime": "text/plain",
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
                                    "id": "engine_done_again",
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
    (received, handle)
}

async fn get_json(client: &Client, url: &str) -> (u16, Value) {
    let response = client.get(url).send().await.unwrap();
    (
        response.status().as_u16(),
        response.json().await.unwrap_or(Value::Null),
    )
}

async fn post_json(client: &Client, url: &str, body: Value) -> (u16, Value) {
    let response = client.post(url).json(&body).send().await.unwrap();
    (
        response.status().as_u16(),
        response.json().await.unwrap_or(Value::Null),
    )
}

async fn wait_downloads(
    client: &Client,
    base: &str,
    predicate: impl Fn(&[Value]) -> bool,
) -> Vec<Value> {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let (status, list) = get_json(client, &format!("{base}/api/v1/browser/downloads")).await;
        assert_eq!(status, 200);
        let records = list.as_array().cloned().unwrap_or_default();
        if predicate(&records) {
            return records;
        }
        if Instant::now() >= deadline {
            panic!("downloads did not match before timeout: {list}");
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn find<'a>(records: &'a [Value], id: &str) -> &'a Value {
    records
        .iter()
        .find(|record| record["id"] == id)
        .unwrap_or_else(|| panic!("missing download {id}: {records:?}"))
}

#[tokio::test]
async fn download_control_and_redownload_routes_follow_engine_callbacks() {
    let temp = tempfile::tempdir().unwrap();
    let socket = temp.path().join("browser-downloads.sock");
    let data = temp.path().join("data");
    let dl_dir = temp.path().join("dl");
    fs::create_dir_all(&dl_dir).unwrap();
    let active_path = dl_dir.join("active.bin").to_string_lossy().to_string();
    let done_path = dl_dir.join("done.txt").to_string_lossy().to_string();
    let retry_path = dl_dir.join("retry.txt").to_string_lossy().to_string();
    let (received, engine) = spawn_fake_engine(socket.clone(), active_path, done_path, retry_path);
    let server = spawn_server(
        &data,
        vec![(
            "ADLO_BROWSER_SOCKET".to_string(),
            socket.clone().into_os_string(),
        )],
    );
    let base = server.base.clone();
    let client = Client::builder().no_proxy().build().unwrap();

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
    wait_downloads(&client, &base, |records| records.len() >= 3).await;

    let (status, record) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/pause"),
        json!({"id": "file_1"}),
    )
    .await;
    assert_eq!(status, 200, "pause: {record}");
    assert_eq!(record["id"], "file_1");
    let records = wait_downloads(&client, &base, |records| {
        find(records, "file_1")["state"] == "paused" && find(records, "file_1")["paused"] == true
    })
    .await;
    assert_eq!(find(&records, "file_1")["receivedBytes"], 10);
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/pause"),
        json!({"id": "file_1"}),
    )
    .await;
    assert_eq!(status, 400, "pause paused: {error}");
    assert_eq!(error["code"], "invalid_request");

    let (status, _) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/resume"),
        json!({"id": "file_1"}),
    )
    .await;
    assert_eq!(status, 200);
    wait_downloads(&client, &base, |records| {
        find(records, "file_1")["state"] == "inProgress"
            && find(records, "file_1")["paused"] == false
    })
    .await;
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/resume"),
        json!({"id": "file_1"}),
    )
    .await;
    assert_eq!(status, 400, "resume active: {error}");
    assert_eq!(error["code"], "invalid_request");

    let (status, _) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/cancel"),
        json!({"id": "file_1"}),
    )
    .await;
    assert_eq!(status, 200);
    let records = wait_downloads(&client, &base, |records| {
        find(records, "file_1")["state"] == "canceled"
    })
    .await;
    assert_eq!(find(&records, "file_1")["error"], "canceled");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/cancel"),
        json!({"id": "file_1"}),
    )
    .await;
    assert_eq!(status, 400, "cancel canceled: {error}");
    assert_eq!(error["code"], "invalid_request");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/pause"),
        json!({"id": "missing"}),
    )
    .await;
    assert_eq!(status, 404, "pause missing: {error}");
    assert_eq!(error["code"], "not_found");

    let (status, record) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/redownload"),
        json!({"id": "file_2", "tabId": "browser-1"}),
    )
    .await;
    assert_eq!(status, 200, "redownload: {record}");
    assert_eq!(record["id"], "file_2");
    assert!(matches!(
        record["state"].as_str(),
        Some("completed") | Some("inProgress")
    ));
    let records = wait_downloads(&client, &base, |records| {
        find(records, "file_2")["state"] == "inProgress"
            && find(records, "file_2")["tabId"] == "browser-1"
    })
    .await;
    assert_eq!(find(&records, "file_2")["filename"], "done.txt");
    {
        let messages = received.lock().unwrap();
        assert!(messages.iter().any(|value| {
            value["type"] == "navigate" && value["url"] == "https://example.test/done.txt"
        }));
        assert!(
            messages
                .iter()
                .any(|value| { value["type"] == "pause_download" && value["file_id"] == "file_1" })
        );
        assert!(
            messages.iter().any(|value| {
                value["type"] == "resume_download" && value["file_id"] == "file_1"
            })
        );
        assert!(
            messages.iter().any(|value| {
                value["type"] == "cancel_download" && value["file_id"] == "file_1"
            })
        );
    }
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/redownload"),
        json!({"id": "file_2", "tabId": "browser-1"}),
    )
    .await;
    assert_eq!(status, 400, "active redownload: {error}");
    assert_eq!(error["code"], "invalid_request");

    let (status, record) = post_json(
        &client,
        &format!("{base}/api/v1/browser/downloads/redownload"),
        json!({"id": "file_3"}),
    )
    .await;
    assert_eq!(status, 200, "redownload new tab: {record}");
    let records = wait_downloads(&client, &base, |records| {
        find(records, "file_3")["state"] == "inProgress"
            && find(records, "file_3")["tabId"] == "browser-2"
    })
    .await;
    assert_eq!(
        find(&records, "file_3")["url"],
        "https://example.test/retry.txt"
    );

    drop(client);
    drop(server);
    let _ = engine.join();
}
