//! Plugin domain contract tests against the real `adlo-server` binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use reqwest::{Client, Method};
use serde_json::{Value, json};
use tempfile::TempDir;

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

fn spawn_server(data_dir: &Path) -> ServerProcess {
    fs::create_dir_all(data_dir).unwrap();
    let _ = fs::remove_file(data_dir.join("server.json"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_adlo-server"));
    command
        .arg("--port")
        .arg("0")
        .arg("--data-dir")
        .arg(data_dir)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    for key in [
        "ADLO_DATA_DIR",
        "ADLO_LOG_DIR",
        "ADLO_LOG_LEVEL",
        "ADLO_SERVER_PORT",
        "ADLO_CEF_PATH",
        "CEF_PATH",
        "ADLO_BROWSER_ENGINE",
        "ADLO_BROWSER_SOCKET",
        "ADLO_INSTALL_SOURCE_DIR",
    ] {
        command.env_remove(key);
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

fn write_plugin(
    root: &Path,
    dir_name: &str,
    id: &str,
    version: &str,
    capabilities: &str,
    extra_manifest: &str,
    files: &[(&str, &[u8])],
) -> PathBuf {
    let dir = root.join(dir_name);
    fs::create_dir_all(dir.join("panel")).unwrap();
    fs::write(
        dir.join("adlo-plugin.json"),
        format!(
            r#"{{
              "spec": "adlo-plugin/0.1",
              "id": "{id}",
              "name": "Plugin {id}",
              "version": "{version}",
              "entry": {{ "panel": "panel/index.html" }},
              "capabilities": [ {capabilities} ]{extra_manifest}
            }}"#
        ),
    )
    .unwrap();
    fs::write(dir.join("panel/index.html"), "<html>panel</html>").unwrap();
    for (relative, bytes) in files {
        let path = dir.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }
    dir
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

async fn post_raw(client: &Client, url: &str, body: &'static str) -> (u16, Value) {
    let response = client
        .request(Method::POST, url)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

struct RawResponse {
    status: u16,
    headers: reqwest::header::HeaderMap,
    body: Vec<u8>,
}

async fn get_raw(client: &Client, url: &str) -> RawResponse {
    let response = client.get(url).send().await.unwrap();
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body = response.bytes().await.unwrap().to_vec();
    RawResponse {
        status,
        headers,
        body,
    }
}

fn header(response: &RawResponse, name: &str) -> Option<String> {
    response
        .headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(ToString::to_string)
}

const STORAGE_CAPS: &str = r#"{ "id": "panel.ui" }, { "id": "plugin.storage", "quotaKb": 64 }"#;

#[tokio::test]
async fn plugin_import_rejects_invalid_sources_and_conflicts_on_same_version() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("data");
    let server = spawn_server(&data);
    let client = Client::new();
    let base = server.base.clone();

    let (status, body) = get_json(&client, &format!("{base}/api/v1/plugin/list")).await;
    assert_eq!(status, 200);
    assert_eq!(body, json!([]));

    // Missing manifest is a client error with a readable message.
    let empty = temp.path().join("empty-plugin");
    fs::create_dir_all(&empty).unwrap();
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/import"),
        json!({ "sourcePath": empty.to_string_lossy() }),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "invalid_request");
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("adlo-plugin.json")
    );

    // Malformed manifest JSON leaves no trace.
    let broken = temp.path().join("broken-plugin");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("adlo-plugin.json"), "{ not json").unwrap();
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/import"),
        json!({ "sourcePath": broken.to_string_lossy() }),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "invalid_request");

    // Malformed request body is rejected before touching the registry.
    let (status, body) = post_raw(&client, &format!("{base}/api/v1/plugin/import"), "{ nope").await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "invalid_request");

    let source = write_plugin(
        temp.path(),
        "source",
        "dev.example.demo",
        "1.0.0",
        STORAGE_CAPS,
        "",
        &[],
    );
    let (status, imported) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/import"),
        json!({ "sourcePath": source.to_string_lossy() }),
    )
    .await;
    assert_eq!(status, 200, "{imported}");
    assert_eq!(imported["id"], "dev.example.demo");
    assert_eq!(imported["status"], "disabled");
    assert_eq!(imported["consented"], true);
    assert_eq!(imported["grants"], json!([]));
    assert_eq!(
        imported["capabilities"],
        json!(["panel.ui", "plugin.storage"])
    );
    assert_eq!(imported["builtin"], false);
    assert_eq!(imported["tombstone"], false);
    assert_eq!(imported["version"], "1.0.0");
    assert_eq!(imported["sourcePath"], source.to_string_lossy().as_ref());
    let installed_path = imported["installedPath"].as_str().unwrap();
    assert!(
        installed_path.ends_with("dev.example.demo"),
        "installedPath must point at the host copy: {installed_path}"
    );
    assert_eq!(imported["icon"], Value::Null);
    assert!(Path::new(installed_path).join("panel/index.html").exists());
    assert!(source.join("panel/index.html").exists());

    let (status, list) = get_json(&client, &format!("{base}/api/v1/plugin/list")).await;
    assert_eq!(status, 200);
    let plugins = list.as_array().unwrap();
    assert_eq!(plugins.len(), 1);
    assert_eq!(plugins[0]["id"], "dev.example.demo");
    assert_eq!(plugins[0]["installedPath"], installed_path);

    // Same id + same version is a conflict.
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/import"),
        json!({ "sourcePath": source.to_string_lossy() }),
    )
    .await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["code"], "conflict");
}

#[tokio::test]
async fn plugin_lifecycle_grants_storage_quota_and_restart_persistence() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("data");
    let server = spawn_server(&data);
    let client = Client::new();
    let base = server.base.clone();

    let caps = r#"{ "id": "panel.ui" }, { "id": "plugin.storage", "quotaKb": 64 }, { "id": "browser.contentScript", "matches": ["https://example.com/*"], "js": "content.js", "css": "content.css" }"#;
    let source = write_plugin(
        temp.path(),
        "source",
        "dev.example.demo",
        "1.0.0",
        caps,
        "",
        &[
            ("content.js", b"document.body.dataset.adlo = '1';"),
            ("content.css", b"body{outline:1px solid red;}"),
        ],
    );
    let (status, imported) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/import"),
        json!({ "sourcePath": source.to_string_lossy() }),
    )
    .await;
    assert_eq!(status, 200, "{imported}");
    assert_eq!(
        imported["origins"],
        json!(["https://example.com/*"]),
        "contentScript matches are projected into summary origins"
    );

    // Imported plugins are already consented and can be stopped/enabled without a consent step.
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/status"),
        json!({ "id": "dev.example.demo", "status": "stopped" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "stopped");

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/status"),
        json!({ "id": "dev.example.demo", "status": "bogus" }),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "invalid_request");

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/status"),
        json!({ "id": "dev.example.demo", "status": "enabled" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "enabled");
    assert_eq!(body["grants"], json!([]), "enabling grants no capabilities");

    // Storage requires both the grant and a non-disabled plugin.
    for (route, payload) in [
        (
            "storage/set",
            json!({ "id": "dev.example.demo", "key": "k", "value": "v" }),
        ),
        (
            "storage/get",
            json!({ "id": "dev.example.demo", "key": "k" }),
        ),
    ] {
        let (status, body) =
            post_json(&client, &format!("{base}/api/v1/plugin/{route}"), payload).await;
        assert_eq!(status, 400, "{body}");
        assert_eq!(body["code"], "invalid_request");
        assert!(body["message"].as_str().unwrap().contains("plugin.storage"));
    }

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/grants"),
        json!({ "id": "dev.example.demo", "grants": ["browser.teleport"] }),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "invalid_request");

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/grants"),
        json!({ "id": "dev.example.demo", "grants": ["panel.ui", "plugin.storage"] }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["grants"], json!(["panel.ui", "plugin.storage"]));
    assert_eq!(body["consented"], true);

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/set"),
        json!({ "id": "dev.example.demo", "key": "theme", "value": "dark" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, Value::Null);

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/get"),
        json!({ "id": "dev.example.demo", "key": "theme" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, json!("dark"));

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/set"),
        json!({ "id": "dev.example.demo", "key": "big", "value": "a".repeat(70 * 1024) }),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "invalid_request");

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/get"),
        json!({ "id": "dev.example.demo", "key": "theme" }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        body,
        json!("dark"),
        "quota failure must not alter stored data"
    );

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/delete"),
        json!({ "id": "dev.example.demo", "key": "theme" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, json!(true));

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/get"),
        json!({ "id": "dev.example.demo", "key": "theme" }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body, Value::Null);

    for (key, value) in [("a", "1"), ("b", "2")] {
        let (status, body) = post_json(
            &client,
            &format!("{base}/api/v1/plugin/storage/set"),
            json!({ "id": "dev.example.demo", "key": key, "value": value }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
    }
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/clear"),
        json!({ "id": "dev.example.demo" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, json!(2));

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/clear"),
        json!({ "id": "dev.example.missing" }),
    )
    .await;
    assert_eq!(status, 404, "{body}");
    assert_eq!(body["code"], "not_found");

    // Clearing data keeps the plugin registered and its copy on disk.
    let (_, list) = get_json(&client, &format!("{base}/api/v1/plugin/list")).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert!(data.join("plugins/dev.example.demo").exists());

    // Revoking storage blocks reads and writes.
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/grants"),
        json!({ "id": "dev.example.demo", "grants": ["panel.ui"] }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/get"),
        json!({ "id": "dev.example.demo", "key": "a" }),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "invalid_request");

    // Restore storage grant and persist one key, then stop the plugin.
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/grants"),
        json!({ "id": "dev.example.demo", "grants": ["panel.ui", "plugin.storage"] }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/set"),
        json!({ "id": "dev.example.demo", "key": "persist", "value": "yes" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/status"),
        json!({ "id": "dev.example.demo", "status": "stopped" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");

    drop(server);
    let server = spawn_server(&data);
    let base = server.base.clone();

    let (status, list) = get_json(&client, &format!("{base}/api/v1/plugin/list")).await;
    assert_eq!(status, 200);
    let plugin = &list.as_array().unwrap()[0];
    assert_eq!(plugin["status"], "stopped");
    assert_eq!(plugin["grants"], json!(["panel.ui", "plugin.storage"]));
    assert_eq!(plugin["capabilities"].as_array().unwrap().len(), 3);

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/storage/get"),
        json!({ "id": "dev.example.demo", "key": "persist" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, json!("yes"));
}

#[tokio::test]
async fn plugin_assets_are_sandboxed_and_uninstall_removes_only_the_copy() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("data");
    let server = spawn_server(&data);
    let client = Client::new();
    let base = server.base.clone();

    let source = write_plugin(
        temp.path(),
        "source",
        "dev.example.asset",
        "1.0.0",
        STORAGE_CAPS,
        r#", "icon": "assets/icon.png""#,
        &[
            ("panel/index.html", b"<html>panel</html>"),
            ("assets/icon.png", b"PNGDATA"),
        ],
    );
    let (status, imported) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/import"),
        json!({ "sourcePath": source.to_string_lossy() }),
    )
    .await;
    assert_eq!(status, 200, "{imported}");
    assert_eq!(imported["icon"], "assets/icon.png");

    let panel = get_raw(
        &client,
        &format!("{base}/api/v1/plugin-asset?id=dev.example.asset&path=panel/index.html"),
    )
    .await;
    assert_eq!(panel.status, 200);
    assert_eq!(
        header(&panel, "content-type").as_deref(),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(
        header(&panel, "content-security-policy").as_deref(),
        Some("sandbox allow-scripts; connect-src 'none'")
    );
    assert_eq!(header(&panel, "cache-control").as_deref(), Some("no-cache"));
    assert_eq!(
        header(&panel, "x-content-type-options").as_deref(),
        Some("nosniff")
    );
    assert_eq!(panel.body, b"<html>panel</html>");

    let icon = get_raw(
        &client,
        &format!("{base}/api/v1/plugin-asset?id=dev.example.asset&path=assets/icon.png"),
    )
    .await;
    assert_eq!(icon.status, 200);
    assert_eq!(header(&icon, "content-type").as_deref(), Some("image/png"));
    assert_eq!(icon.body, b"PNGDATA");

    // Traversal and malformed ids are rejected by the kernel, not the filesystem.
    fs::write(data.join("secret.txt"), "secret").unwrap();
    let traversal = get_raw(
        &client,
        &format!("{base}/api/v1/plugin-asset?id=dev.example.asset&path=../secret.txt"),
    )
    .await;
    assert_eq!(traversal.status, 400);
    let traversal_body: Value = serde_json::from_slice(&traversal.body).unwrap();
    assert_eq!(traversal_body["code"], "invalid_request");

    let bad_id = get_raw(
        &client,
        &format!("{base}/api/v1/plugin-asset?id=Bad/Id&path=panel/index.html"),
    )
    .await;
    assert_eq!(bad_id.status, 400);

    let missing = get_raw(
        &client,
        &format!("{base}/api/v1/plugin-asset?id=dev.example.asset&path=panel/missing.html"),
    )
    .await;
    assert_eq!(missing.status, 404);
    let missing_body: Value = serde_json::from_slice(&missing.body).unwrap();
    assert_eq!(missing_body["code"], "not_found");

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/uninstall"),
        json!({ "id": "dev.example.asset" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, Value::Null);

    let (_, list) = get_json(&client, &format!("{base}/api/v1/plugin/list")).await;
    assert_eq!(list, json!([]));
    assert!(!data.join("plugins/dev.example.asset").exists());
    assert!(
        source.join("panel/index.html").exists(),
        "uninstall never touches the user source directory"
    );
    let gone = get_raw(
        &client,
        &format!("{base}/api/v1/plugin-asset?id=dev.example.asset&path=panel/index.html"),
    )
    .await;
    assert_eq!(gone.status, 404);

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/uninstall"),
        json!({ "id": "dev.example.asset" }),
    )
    .await;
    assert_eq!(status, 404, "{body}");
    assert_eq!(body["code"], "not_found");

    let (status, body) = post_raw(
        &client,
        &format!("{base}/api/v1/plugin/uninstall"),
        "{ nope",
    )
    .await;
    assert_eq!(status, 400, "{body}");
}

#[tokio::test]
async fn builtin_catalog_uses_host_source_and_tombstone_survives_restart() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("data");
    let builtin_source = data.join("builtin-plugins/adlo.builtin.translate");
    fs::create_dir_all(builtin_source.join("panel")).unwrap();
    fs::write(
        builtin_source.join("adlo-plugin.json"),
        format!(
            r#"{{
              "spec": "adlo-plugin/0.1",
              "id": "adlo.builtin.translate",
              "name": "翻译",
              "version": "0.1.0",
              "entry": {{ "panel": "panel/index.html" }},
              "capabilities": [ {STORAGE_CAPS} ]
            }}"#
        ),
    )
    .unwrap();
    fs::write(builtin_source.join("panel/index.html"), "translate").unwrap();

    // Non-catalog plugin folder in builtin-plugins must never be restorable.
    let evil = data.join("builtin-plugins/dev.example.evil");
    fs::create_dir_all(evil.join("panel")).unwrap();
    fs::write(
        evil.join("adlo-plugin.json"),
        r#"{
          "spec": "adlo-plugin/0.1",
          "id": "dev.example.evil",
          "name": "Evil",
          "version": "1.0.0",
          "entry": { "panel": "panel/index.html" },
          "capabilities": [ { "id": "panel.ui" } ]
        }"#,
    )
    .unwrap();
    fs::write(evil.join("panel/index.html"), "evil").unwrap();

    let server = spawn_server(&data);
    let client = Client::new();
    let base = server.base.clone();

    let (status, list) = get_json(&client, &format!("{base}/api/v1/plugin/list")).await;
    assert_eq!(status, 200);
    let plugins = list.as_array().unwrap();
    assert_eq!(plugins.len(), 1);
    let translate = &plugins[0];
    assert_eq!(translate["id"], "adlo.builtin.translate");
    assert_eq!(translate["builtin"], true);
    assert_eq!(translate["status"], "enabled");
    assert_eq!(translate["consented"], true);
    assert_eq!(
        translate["grants"],
        json!(["panel.ui", "plugin.storage"]),
        "builtin rows are registered with all declared capabilities granted"
    );

    let (_, builtins) = get_json(&client, &format!("{base}/api/v1/plugin/builtin")).await;
    let entry = builtins
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "adlo.builtin.translate")
        .unwrap();
    assert_eq!(entry["name"], "翻译");
    assert_eq!(entry["version"], "0.1.0");
    assert_eq!(entry["installed"], true);
    assert_eq!(entry["dismissed"], false);

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/uninstall"),
        json!({ "id": "adlo.builtin.translate" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (_, list) = get_json(&client, &format!("{base}/api/v1/plugin/list")).await;
    assert_eq!(list, json!([]));

    // Tombstone survives restart: ensure_builtin must not silently reinstall it.
    drop(server);
    let server = spawn_server(&data);
    let base = server.base.clone();
    let (_, list) = get_json(&client, &format!("{base}/api/v1/plugin/list")).await;
    assert_eq!(list, json!([]));
    let (_, builtins) = get_json(&client, &format!("{base}/api/v1/plugin/builtin")).await;
    let entry = builtins
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "adlo.builtin.translate")
        .unwrap();
    assert_eq!(entry["installed"], false);
    assert_eq!(entry["dismissed"], true);

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/restore"),
        json!({ "id": "dev.example.evil" }),
    )
    .await;
    assert_eq!(status, 404, "{body}");
    assert_eq!(body["code"], "not_found");
    let (_, list) = get_json(&client, &format!("{base}/api/v1/plugin/list")).await;
    assert_eq!(list, json!([]));

    let (status, restored) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/restore"),
        json!({ "id": "adlo.builtin.translate" }),
    )
    .await;
    assert_eq!(status, 200, "{restored}");
    assert_eq!(restored["builtin"], true);
    assert_eq!(restored["status"], "enabled");
    assert_eq!(restored["grants"], json!(["panel.ui", "plugin.storage"]));

    let (_, builtins) = get_json(&client, &format!("{base}/api/v1/plugin/builtin")).await;
    let entry = builtins
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "adlo.builtin.translate")
        .unwrap();
    assert_eq!(entry["installed"], true);
    assert_eq!(entry["dismissed"], false);
}

#[tokio::test]
async fn builtin_restore_reports_missing_host_source_truthfully() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("data");
    let server = spawn_server(&data);
    let client = Client::new();
    let base = server.base.clone();

    let (status, builtins) = get_json(&client, &format!("{base}/api/v1/plugin/builtin")).await;
    assert_eq!(status, 200);
    let entry = builtins
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "adlo.builtin.translate")
        .unwrap();
    assert_eq!(entry["installed"], false);
    assert_eq!(entry["dismissed"], false);

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/restore"),
        json!({ "id": "adlo.builtin.translate" }),
    )
    .await;
    assert_eq!(status, 404, "{body}");
    assert_eq!(body["code"], "not_found");
    assert!(body["message"].as_str().unwrap().contains("资源缺失"));

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/restore"),
        json!({ "id": "dev.example.unknown" }),
    )
    .await;
    assert_eq!(status, 404, "{body}");
    assert_eq!(body["code"], "not_found");
}

#[tokio::test]
async fn panel_host_content_scripts_and_inject_routes_are_real() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("data");
    let server = spawn_server(&data);
    let client = Client::new();
    let base = server.base.clone();
    let capabilities = r#"{ "id": "panel.ui" }, { "id": "plugin.storage" }, { "id": "browser.contentScript", "matches": ["https://example.com/*"], "js": "content.js" }"#;
    let source = write_plugin(
        temp.path(),
        "demo",
        "dev.example.demo",
        "1.0.0",
        capabilities,
        "",
        &[("content.js", b"document.body.dataset.adlo = '1';")],
    );
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/import"),
        json!({ "sourcePath": source.to_string_lossy() }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["id"], "dev.example.demo");
    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/status"),
        json!({ "id": "dev.example.demo", "status": "enabled" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");

    let (status, body) = get_json(
        &client,
        &format!("{base}/api/v1/plugin/panel-host?id=dev.example.demo"),
    )
    .await;
    assert_eq!(status, 400, "ungranted panel must be rejected: {body}");
    let (status, body) = get_json(
        &client,
        &format!(
            "{base}/api/v1/plugin/content-scripts?url=https%3A%2F%2Fexample.com%2Fpage&pluginId=dev.example.demo"
        ),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["scripts"].as_array().unwrap().len(), 0);
    assert_eq!(body["skipped"][0]["reason"], "NOT_GRANTED");

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/grants"),
        json!({
            "id": "dev.example.demo",
            "grants": ["panel.ui", "plugin.storage", "browser.contentScript"]
        }),
    )
    .await;
    assert_eq!(status, 200, "{body}");

    let raw = get_raw(
        &client,
        &format!("{base}/api/v1/plugin/panel-host?id=dev.example.demo"),
    )
    .await;
    assert_eq!(raw.status, 200);
    assert_eq!(
        header(&raw, "content-type").as_deref(),
        Some("text/html; charset=utf-8")
    );
    assert!(
        header(&raw, "content-security-policy")
            .unwrap_or_default()
            .contains("frame-src 'self'")
    );
    let html = String::from_utf8(raw.body).unwrap();
    assert!(html.contains("sandbox=\"allow-scripts\""));
    assert!(
        html.contains("/api/v1/plugin-asset?id=dev.example.demo&amp;path=")
            || html.contains("/api/v1/plugin-asset?id=dev.example.demo&path=")
            || html.contains("/api/v1/plugin-asset?id=dev.example.demo\\u0026path=")
            || html.contains("/api/v1/plugin-asset?id=dev.example.demo")
    );
    assert!(html.contains("\"pluginId\":\"dev.example.demo\""));
    assert!(html.contains("plugin.storage.get"));
    assert!(html.contains("PLUGIN_METHOD_UNKNOWN"));

    let (status, body) = get_json(
        &client,
        &format!("{base}/api/v1/plugin/content-scripts?url=https%3A%2F%2Fexample.com%2Fpage"),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let scripts = body["scripts"].as_array().unwrap();
    assert_eq!(scripts.len(), 1, "{body}");
    assert_eq!(scripts[0]["pluginId"], "dev.example.demo");
    let js = scripts[0]["js"].as_str().unwrap();
    assert!(js.contains("document.body.dataset.adlo = '1'"), "{js}");
    assert!(js.contains("__adloPluginInjected"), "{js}");

    let (status, body) = get_json(
        &client,
        &format!(
            "{base}/api/v1/plugin/content-scripts?url=https%3A%2F%2Fother.test%2F&pluginId=dev.example.demo"
        ),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["scripts"].as_array().unwrap().len(), 0);
    assert_eq!(body["skipped"][0]["reason"], "ORIGIN_MISMATCH");

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/inject"),
        json!({ "id": "dev.example.demo" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["dispatched"], false);
    assert_eq!(body["skipped"], "NO_ACTIVE_TAB");

    let (status, body) = post_json(
        &client,
        &format!("{base}/api/v1/plugin/grants"),
        json!({ "id": "dev.example.demo", "grants": ["plugin.storage"] }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = get_json(
        &client,
        &format!("{base}/api/v1/plugin/panel-host?id=dev.example.demo"),
    )
    .await;
    assert_eq!(status, 400, "revoked grant blocks panel host: {body}");
    let (status, body) = get_json(
        &client,
        &format!(
            "{base}/api/v1/plugin/content-scripts?url=https%3A%2F%2Fexample.com%2Fpage&pluginId=dev.example.demo"
        ),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["scripts"].as_array().unwrap().len(), 0);
    assert_eq!(body["skipped"][0]["reason"], "NOT_GRANTED");
}
