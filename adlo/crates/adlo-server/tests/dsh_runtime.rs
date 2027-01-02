//! DSH runtime HTTP contract tests against the real `adlo-server` binary.
//!
//! Uses only loopback fixtures and an injected fake command (no real DSH or
//! npm install required).

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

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
        "ADLO_BROWSER_ENGINE",
        "ADLO_BROWSER_SOCKET",
        "ADLO_CEF_PATH",
        "ADLO_DSH_PORT",
        "ADLO_DSH_BINARY",
        "ADLO_DSH_BINARY_ARGS",
        "ADLO_DSH_READY_TIMEOUT_MS",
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

fn reserve_port() -> (std::net::TcpListener, u16) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
    let port = listener.local_addr().expect("addr").port();
    (listener, port)
}

#[tokio::test]
async fn dsh_running_route_is_truthful_when_stopped_and_offline_source_fails_cleanly() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    // Force resolution to host-managed with an empty root and a binary that
    // cannot spawn; no system DSH is ever touched. Keep the DSH port reserved
    // while the server binds its own ephemeral API port so they cannot collide.
    let missing = temp.path().join("missing-dsh-binary");
    let (dsh_port_guard, dsh_port) = reserve_port();
    let server = spawn_server(
        &data,
        vec![
            (
                "ADLO_DSH_BINARY".to_string(),
                OsString::from(missing.to_string_lossy().into_owned()),
            ),
            (
                "ADLO_DSH_PORT".to_string(),
                OsString::from(dsh_port.to_string()),
            ),
        ],
    );
    drop(dsh_port_guard);
    let client = Client::builder().no_proxy().build().unwrap();
    let base = &server.base;

    let (status, running) = get_json(&client, &format!("{base}/api/v1/dsh/running")).await;
    assert_eq!(status, 200);
    assert!(running["running"].is_null());
    assert_eq!(running["starting"], false);
    assert!(running["url"].is_null());

    let (status, open) = post_json(&client, &format!("{base}/api/v1/dsh/open"), json!({})).await;
    assert_eq!(status, 500, "unexpected open reply: {open}");
    assert_eq!(open["code"], "internal");
    assert!(
        open["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty()),
        "spawn failure must report a truthful message: {open}"
    );

    let (status, running) = get_json(&client, &format!("{base}/api/v1/dsh/running")).await;
    assert_eq!(status, 200);
    assert!(running["running"].is_null());
    assert_eq!(running["starting"], false);

    let (status, restart) =
        post_json(&client, &format!("{base}/api/v1/dsh/restart"), json!({})).await;
    assert_eq!(status, 500);
    assert_eq!(restart["code"], "internal");
}

#[cfg(windows)]
fn write_fake_script(dir: &Path, marker: &Path) -> std::path::PathBuf {
    fs::create_dir_all(dir).unwrap();
    let script = dir.join("fake_dsh.ps1");
    fs::write(
        &script,
        r#"param([int]$Port = 3080, [string]$Token = "test-token", [string]$Marker = "")
$listener = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, $Port)
$listener.Start()
Write-Output ("dsh web: http://127.0.0.1:{0}/?token={1}" -f $Port, $Token)
while ($true) {
  if ($Marker -and -not (Test-Path $Marker)) { break }
  Start-Sleep -Milliseconds 150
}
"#,
    )
    .unwrap();
    fs::write(marker, "alive").unwrap();
    script
}

#[cfg(windows)]
#[tokio::test]
async fn dsh_runtime_routes_open_poll_restart_and_port_conflict_contract() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let marker = temp.path().join("alive.flag");
    let script = write_fake_script(&temp.path().join("fixture"), &marker);
    let (dsh_port_guard, dsh_port) = reserve_port();
    let args = serde_json::to_string(&vec![
        "-NoProfile".to_string(),
        "-ExecutionPolicy".to_string(),
        "Bypass".to_string(),
        "-File".to_string(),
        script.to_string_lossy().into_owned(),
        "-Port".to_string(),
        dsh_port.to_string(),
        "-Token".to_string(),
        "contract-token".to_string(),
        "-Marker".to_string(),
        marker.to_string_lossy().into_owned(),
    ])
    .unwrap();
    let server = spawn_server(
        &data,
        vec![
            ("ADLO_DSH_BINARY".to_string(), OsString::from("powershell")),
            ("ADLO_DSH_BINARY_ARGS".to_string(), OsString::from(args)),
            (
                "ADLO_DSH_PORT".to_string(),
                OsString::from(dsh_port.to_string()),
            ),
            (
                "ADLO_DSH_READY_TIMEOUT_MS".to_string(),
                OsString::from("20000"),
            ),
        ],
    );
    drop(dsh_port_guard);
    let client = Client::builder().no_proxy().build().unwrap();
    let base = &server.base;
    let expected_url = format!("http://127.0.0.1:{dsh_port}/?token=contract-token");

    let (status, running) = get_json(&client, &format!("{base}/api/v1/dsh/running")).await;
    assert_eq!(status, 200);
    assert!(running["running"].is_null());
    assert_eq!(running["starting"], false);

    let (status, opened) = post_json(&client, &format!("{base}/api/v1/dsh/open"), json!({})).await;
    assert_eq!(status, 200, "open failed: {opened}");
    assert_eq!(opened["status"], "opened");
    assert_eq!(opened["url"], expected_url);
    assert!(opened.get("occupant").is_none());

    let (status, running) = get_json(&client, &format!("{base}/api/v1/dsh/running")).await;
    assert_eq!(status, 200);
    assert_eq!(running["starting"], false);
    assert_eq!(running["url"], expected_url);
    assert_eq!(running["running"]["url"], expected_url);
    assert_eq!(running["running"]["port"], dsh_port);
    assert_eq!(running["running"]["managed"], true);
    assert_eq!(running["running"]["source"], "test");

    let (status, source) = get_json(&client, &format!("{base}/api/v1/dsh/source-status")).await;
    assert_eq!(status, 200);
    assert_eq!(source["running"]["url"], expected_url);
    assert_eq!(source["starting"], false);
    assert_eq!(source["versionSource"]["effective"], "running");

    let (status, snapshot) =
        get_json(&client, &format!("{base}/api/v1/dsh/settings-snapshot")).await;
    assert_eq!(status, 200);
    assert_eq!(snapshot["sourceStatus"]["running"]["url"], expected_url);

    // Fast path reuse.
    let (status, again) = post_json(&client, &format!("{base}/api/v1/dsh/open"), json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(again["status"], "opened");
    assert_eq!(again["url"], expected_url);

    // GET open alias also works.
    let (status, alias) = get_json(&client, &format!("{base}/api/v1/dsh/open?force=false")).await;
    assert_eq!(status, 200);
    assert_eq!(alias["url"], expected_url);

    // Restart kills and respawns the managed fake process.
    let (status, restarted) =
        post_json(&client, &format!("{base}/api/v1/dsh/restart"), json!({})).await;
    assert_eq!(status, 200, "restart failed: {restarted}");
    assert_eq!(restarted["restarted"], true);
    assert_eq!(restarted["url"], expected_url);
    let (status, running) = get_json(&client, &format!("{base}/api/v1/dsh/running")).await;
    assert_eq!(status, 200);
    assert_eq!(running["running"]["url"], expected_url);
    assert_eq!(running["running"]["managed"], true);

    // Port conflict on a separate server/port with an external listener bound.
    let conflict_data = temp.path().join("conflict-data");
    let external = std::net::TcpListener::bind("127.0.0.1:0").expect("bind external");
    let conflict_port = external.local_addr().unwrap().port();
    let conflict = spawn_server(
        &conflict_data,
        vec![
            ("ADLO_DSH_BINARY".to_string(), OsString::from("powershell")),
            (
                "ADLO_DSH_PORT".to_string(),
                OsString::from(conflict_port.to_string()),
            ),
        ],
    );
    let (status, occupied) = post_json(
        &client,
        &format!("{}/api/v1/dsh/open", conflict.base),
        json!({}),
    )
    .await;
    assert_eq!(status, 200, "conflict open failed: {occupied}");
    assert_eq!(occupied["status"], "port_occupied");
    assert!(occupied["url"].is_null());
    assert_eq!(occupied["occupant"]["port"], conflict_port);
    assert!(occupied["occupant"]["processes"].is_array());
    // Default policy never kills the external listener: the port stays bound.
    assert!(std::net::TcpListener::bind(("127.0.0.1", conflict_port)).is_err());
    drop(external);
    drop(conflict);

    // Let the fake process exit cleanly and stop the server.
    let _ = fs::remove_file(&marker);
    tokio::time::sleep(Duration::from_millis(350)).await;
    drop(server);
}
