//! Network download-source + harness version contract tests against the real
//! `adlo-server` binary, using only loopback fixtures (no external network).

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use reqwest::Client;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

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

/// Local loopback fixture serving both source probes (`/ok`, `/fail`) and the
/// npm packument endpoints used by DSH / OpenCode catalog/status queries.
async fn spawn_registry_fixture() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind fixture");
    let addr = listener.local_addr().expect("fixture addr");
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buffer = Vec::new();
                let mut chunk = [0u8; 1024];
                loop {
                    let Ok(n) = socket.read(&mut chunk).await else {
                        return;
                    };
                    if n == 0 {
                        return;
                    }
                    buffer.extend_from_slice(&chunk[..n]);
                    if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                    if buffer.len() > 8192 {
                        break;
                    }
                }
                let request = String::from_utf8_lossy(&buffer);
                let first = request.lines().next().unwrap_or_default();
                let method = first.split_whitespace().next().unwrap_or("GET");
                let path = first.split_whitespace().nth(1).unwrap_or("/");
                let (status, body) = if path.contains("/ok") {
                    ("200 OK", String::new())
                } else if path.contains("/fail") {
                    ("500 Internal Server Error", "failure".to_string())
                } else if path.contains("/@deepseek-ai/dsh/latest") {
                    ("200 OK", r#"{"version":"0.2.1"}"#.to_string())
                } else if path.ends_with("/@deepseek-ai/dsh") {
                    (
                        "200 OK",
                        r#"{"versions":{"0.2.0":{},"0.2.1":{},"0.2.2-rc.1":{}},"time":{"0.2.1":"2026-09-29T09:56:27.000Z"},"dist-tags":{"latest":"0.2.1","next":"0.2.2-rc.1"}}"#.to_string(),
                    )
                } else if path.contains("/opencode-ai/latest") {
                    ("200 OK", r#"{"version":"1.19.5"}"#.to_string())
                } else if path.ends_with("/opencode-ai") {
                    (
                        "200 OK",
                        r#"{"versions":{"1.19.5":{}},"time":{"1.19.5":"2026-01-01T00:00:00.000Z"},"dist-tags":{"latest":"1.19.5"}}"#.to_string(),
                    )
                } else if path.contains("/@opencode/cli/latest") {
                    ("200 OK", r#"{"version":"2.2.5"}"#.to_string())
                } else if path.ends_with("/@opencode/cli") {
                    (
                        "200 OK",
                        r#"{"versions":{"2.2.5":{}},"time":{"2.2.5":"2026-02-01T00:00:00.000Z"},"dist-tags":{"latest":"2.2.5"}}"#.to_string(),
                    )
                } else {
                    ("404 Not Found", String::new())
                };
                let response = if method == "HEAD" {
                    format!(
                        "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                        body.len()
                    )
                } else {
                    format!(
                        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    )
                };
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    format!("http://{addr}")
}

fn closed_local_url() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    format!("http://127.0.0.1:{port}/")
}

#[tokio::test]
async fn source_config_persists_and_probes_classify_failures() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let fixture = spawn_registry_fixture().await;
    let client = Client::builder().no_proxy().build().unwrap();

    {
        let server = spawn_server(&data);
        let base = &server.base;
        let (status, config) = get_json(&client, &format!("{base}/api/v1/source/config")).await;
        assert_eq!(status, 200);
        assert_eq!(config["version"], 1);
        assert_eq!(config["npmRegistry"], "https://registry.npmjs.org");
        assert_eq!(config["sourceMode"], "auto");
        assert_eq!(config["versionSource"], "auto");
        assert_eq!(config["opencodeVersionSource"], "auto");
        assert_eq!(config["opencodeIsolatedSessionDb"], false);
        assert_eq!(config["proxy"]["mode"], "auto");

        // Save a manual config pointing at the loopback fixture.
        let saved = json!({
            "sourceMode": "manual",
            "npmRegistry": format!("{fixture}/registry"),
            "proxy": {"mode": "none", "httpProxy": null, "httpsProxy": null, "noProxy": null}
        });
        let (status, updated) =
            post_json(&client, &format!("{base}/api/v1/source/config"), saved).await;
        assert_eq!(status, 200);
        assert_eq!(updated["sourceMode"], "manual");
        assert_eq!(updated["npmRegistry"], format!("{fixture}/registry"));
        assert_eq!(updated["proxy"]["mode"], "none");
        assert!(data.join("config/download-sources.json").is_file());

        // Invalid PATCH types reject atomically (stored config unchanged).
        for bad in [
            json!({"sourceMode": "bogus"}),
            json!({"sourceMode": 123}),
            json!({"npmRegistry": 5}),
            json!({"proxy": "nope"}),
            json!({"proxy": {"httpProxy": 1}}),
        ] {
            let (status, error) = post_json(
                &client,
                &format!("{base}/api/v1/source/config"),
                bad.clone(),
            )
            .await;
            assert_eq!(status, 400, "expected invalid_request for {bad:?}");
            assert_eq!(error["code"], "invalid_request");
        }
        let (_, after_bad) = get_json(&client, &format!("{base}/api/v1/source/config")).await;
        assert_eq!(after_bad["npmRegistry"], format!("{fixture}/registry"));
        assert_eq!(after_bad["sourceMode"], "manual");

        // POST null clears proxy fields; proxy mode stays manual.
        let (status, cleared) = post_json(
            &client,
            &format!("{base}/api/v1/source/config"),
            json!({"proxy": {"mode": "manual", "httpProxy": "http://127.0.0.1:9", "noProxy": "localhost\n.internal"}}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(cleared["proxy"]["mode"], "manual");
        assert_eq!(cleared["proxy"]["httpProxy"], "http://127.0.0.1:9");
        assert_eq!(cleared["proxy"]["noProxy"], "localhost\n.internal");
        let (status, cleared) = post_json(
            &client,
            &format!("{base}/api/v1/source/config"),
            json!({"proxy": {"httpProxy": null, "noProxy": null}}),
        )
        .await;
        assert_eq!(status, 200);
        assert!(cleared["proxy"]["httpProxy"].is_null());
        assert!(cleared["proxy"]["noProxy"].is_null());

        // Reset proxy to none for direct probe classifications.
        let (status, _) = post_json(
            &client,
            &format!("{base}/api/v1/source/config"),
            json!({"proxy": {"mode": "none"}}),
        )
        .await;
        assert_eq!(status, 200);

        let (status, ok) = post_json(
            &client,
            &format!("{base}/api/v1/source/test"),
            json!({"url": format!("{fixture}/ok")}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(ok["reachable"], true);
        assert!(ok["latencyMs"].is_number());
        assert!(ok["errorKind"].is_null());

        let (status, http_fail) = post_json(
            &client,
            &format!("{base}/api/v1/source/test"),
            json!({"url": format!("{fixture}/fail")}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(http_fail["reachable"], false);
        assert_eq!(http_fail["errorKind"], "http");
        assert_eq!(http_fail["httpStatus"], 500);

        let closed = closed_local_url();
        let (status, network_fail) = post_json(
            &client,
            &format!("{base}/api/v1/source/test"),
            json!({"url": closed}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(network_fail["reachable"], false);
        assert_eq!(network_fail["errorKind"], "network");
        assert!(network_fail["proxy"].is_null());

        // Dead manual proxy must classify as proxy_unreachable, not network.
        let (status, _) = post_json(
            &client,
            &format!("{base}/api/v1/source/config"),
            json!({"proxy": {"mode": "manual", "httpProxy": closed}}),
        )
        .await;
        assert_eq!(status, 200);
        let (status, proxy_fail) = post_json(
            &client,
            &format!("{base}/api/v1/source/test"),
            json!({"url": format!("{fixture}/ok")}),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(proxy_fail["reachable"], false);
        assert_eq!(proxy_fail["errorKind"], "proxy_unreachable");
        assert!(
            proxy_fail["proxy"]
                .as_str()
                .is_some_and(|value| value.starts_with("http://127.0.0.1:"))
        );

        let (status, error) = post_json(
            &client,
            &format!("{base}/api/v1/source/test"),
            json!({"url": ""}),
        )
        .await;
        assert_eq!(status, 400);
        assert_eq!(error["code"], "invalid_request");

        let (status, source_status) =
            get_json(&client, &format!("{base}/api/v1/source/status")).await;
        assert_eq!(status, 200);
        assert_eq!(source_status["config"]["proxy"]["mode"], "manual");
        assert_eq!(source_status["proxyEffective"]["autoFallback"], false);
        assert!(
            source_status["proxyEffective"]["endpoint"]
                .as_str()
                .is_some_and(|value| value.starts_with("http://127.0.0.1:"))
        );

        // Leave a clean persisted config for the restart assertion.
        let (status, _) = post_json(
            &client,
            &format!("{base}/api/v1/source/config"),
            json!({
                "sourceMode": "manual",
                "npmRegistry": format!("{fixture}/registry"),
                "proxy": {"mode": "none", "httpProxy": null, "httpsProxy": null, "noProxy": null}
            }),
        )
        .await;
        assert_eq!(status, 200);
    }

    {
        let server = spawn_server(&data);
        let (status, config) =
            get_json(&client, &format!("{}/api/v1/source/config", server.base)).await;
        assert_eq!(status, 200);
        assert_eq!(config["npmRegistry"], format!("{fixture}/registry"));
        assert_eq!(config["sourceMode"], "manual");
        assert_eq!(config["proxy"]["mode"], "none");
    }
}

#[tokio::test]
async fn harness_version_status_catalog_and_source_routes_use_real_roots_and_fixture() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let fixture = spawn_registry_fixture().await;
    let client = Client::builder().no_proxy().build().unwrap();

    // Fake host-managed installs under the real version roots.
    let dsh_root = data.join("harnesses/dsh/versions");
    let dsh_marker = dsh_root.join("installed/0.2.0/node_modules/@deepseek-ai/dsh/lib/bin.js");
    fs::create_dir_all(dsh_marker.parent().unwrap()).unwrap();
    fs::write(&dsh_marker, b"fake-dsh").unwrap();
    fs::write(dsh_root.join("selected.txt"), "0.2.0\n").unwrap();
    let opencode_root = data.join("harnesses/opencode/versions");
    let opencode_marker = if cfg!(windows) {
        "installed/1.19.5/bin/opencode.exe"
    } else {
        "installed/1.19.5/bin/opencode"
    };
    let marker = opencode_root.join(opencode_marker);
    fs::create_dir_all(marker.parent().unwrap()).unwrap();
    fs::write(&marker, b"fake-opencode").unwrap();
    fs::write(opencode_root.join("selected.txt"), "1.19.5\n").unwrap();

    let server = spawn_server(&data);
    let base = &server.base;

    // Before configuring the fixture registry the default npmjs is never
    // contacted: point at a closed loopback registry and expect unavailable.
    let closed = closed_local_url();
    let (status, _) = post_json(
        &client,
        &format!("{base}/api/v1/source/config"),
        json!({
            "sourceMode": "manual",
            "npmRegistry": closed,
            "proxy": {"mode": "none", "httpProxy": null, "httpsProxy": null, "noProxy": null}
        }),
    )
    .await;
    assert_eq!(status, 200);
    let (status, error) = get_json(&client, &format!("{base}/api/v1/dsh/version-status")).await;
    assert_eq!(status, 503);
    assert_eq!(error["code"], "unavailable");

    // Configure loopback registry fixture for catalog/status.
    let (status, _) = post_json(
        &client,
        &format!("{base}/api/v1/source/config"),
        json!({
            "sourceMode": "manual",
            "npmRegistry": format!("{fixture}/registry"),
            "proxy": {"mode": "none", "httpProxy": null, "httpsProxy": null, "noProxy": null}
        }),
    )
    .await;
    assert_eq!(status, 200);

    // --- DSH ---
    let (status, version) = get_json(&client, &format!("{base}/api/v1/dsh/version-status")).await;
    assert_eq!(status, 200);
    assert_eq!(version["currentSelected"], "0.2.0");
    assert_eq!(version["installed"], json!(["0.2.0"]));
    assert_eq!(version["latestAvailable"], "0.2.1");
    assert_eq!(version["hasUpdate"], true);
    assert_eq!(version["prereleaseAvailable"], "0.2.2-rc.1");
    assert_eq!(version["hasPrereleaseUpdate"], true);
    assert_eq!(version["prereleaseUnknown"], false);

    let (status, catalog) = get_json(&client, &format!("{base}/api/v1/dsh/version-catalog")).await;
    assert_eq!(status, 200);
    let stable: Vec<&str> = catalog["stable"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["version"].as_str())
        .collect();
    assert_eq!(stable, vec!["0.2.1", "0.2.0"]);
    assert_eq!(catalog["prerelease"][0]["version"], "0.2.2-rc.1");
    assert_eq!(catalog["latestStable"], "0.2.1");
    assert_eq!(catalog["latestPrerelease"], "0.2.2-rc.1");

    let (status, source) = get_json(&client, &format!("{base}/api/v1/dsh/source-status")).await;
    assert_eq!(status, 200);
    assert!(source["running"].is_null());
    assert_eq!(source["starting"], false);
    assert_eq!(source["versionSource"]["mode"], "auto");
    assert_eq!(source["versionSource"]["hostVersion"], "0.2.0");
    assert_eq!(source["versionSource"]["effective"], "host");
    assert!(source["proxyEffective"].is_object());
    assert_eq!(
        source["config"]["npmRegistry"],
        format!("{fixture}/registry")
    );
    assert!(source["isolatedSessionDb"].is_null());

    let (status, snapshot) =
        get_json(&client, &format!("{base}/api/v1/dsh/settings-snapshot")).await;
    assert_eq!(status, 200);
    assert_eq!(snapshot["sourceStatus"]["versionSource"]["mode"], "auto");
    assert_eq!(snapshot["versionStatus"]["currentSelected"], "0.2.0");
    assert_eq!(snapshot["catalog"]["latestStable"], "0.2.1");

    let (status, saved) = post_json(
        &client,
        &format!("{base}/api/v1/dsh/version-source"),
        json!({"mode": "host"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(saved, true);
    let (_, source) = get_json(&client, &format!("{base}/api/v1/dsh/source-status")).await;
    assert_eq!(source["versionSource"]["mode"], "host");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/dsh/version-source"),
        json!({"mode": "bogus"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");

    let (status, version) = post_json(
        &client,
        &format!("{base}/api/v1/dsh/revert"),
        json!({"version": "0.2.0"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(version, "0.2.0");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/dsh/revert"),
        json!({"version": "9.9.9"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/dsh/revert"),
        json!({"version": "not-semver"}),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "invalid_request");

    // --- OpenCode ---
    let (status, version) =
        get_json(&client, &format!("{base}/api/v1/opencode/version-status")).await;
    assert_eq!(status, 200);
    assert_eq!(version["currentSelected"], "1.19.5");
    assert_eq!(version["installed"], json!(["1.19.5"]));
    assert_eq!(version["latestAvailable"], "2.2.5");
    assert_eq!(version["hasUpdate"], true);

    let (status, local_only) = get_json(
        &client,
        &format!("{base}/api/v1/opencode/version-status?localOnly=true"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(local_only["currentSelected"], "1.19.5");
    assert_eq!(local_only["installed"], json!(["1.19.5"]));
    assert!(local_only["latestAvailable"].is_null());
    assert_eq!(local_only["hasUpdate"], false);
    assert_eq!(local_only["prereleaseUnknown"], true);

    let (status, catalog) =
        get_json(&client, &format!("{base}/api/v1/opencode/version-catalog")).await;
    assert_eq!(status, 200);
    let stable: Vec<&str> = catalog["stable"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["version"].as_str())
        .collect();
    assert_eq!(stable, vec!["2.2.5", "1.19.5"]);
    assert_eq!(catalog["latestStable"], "2.2.5");

    let (status, source) =
        get_json(&client, &format!("{base}/api/v1/opencode/source-status")).await;
    assert_eq!(status, 200);
    assert!(source["running"].is_null());
    assert_eq!(source["versionSource"]["mode"], "auto");
    assert_eq!(source["versionSource"]["hostVersion"], "1.19.5");
    assert_eq!(source["versionSource"]["effective"], "host");
    assert_eq!(source["isolatedSessionDb"], false);
    assert!(source["proxyEffective"].is_null());

    let (status, saved) = post_json(
        &client,
        &format!("{base}/api/v1/opencode/version-source"),
        json!({"mode": "system"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(saved, true);
    let (status, state) = get_json(
        &client,
        &format!("{base}/api/v1/opencode/isolated-session-db"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(state["enabled"], false);
    let (status, state) = post_json(
        &client,
        &format!("{base}/api/v1/opencode/isolated-session-db"),
        json!({"enabled": true}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(state["enabled"], true);
    let (_, source) = get_json(&client, &format!("{base}/api/v1/opencode/source-status")).await;
    assert_eq!(source["isolatedSessionDb"], true);
    assert_eq!(source["versionSource"]["mode"], "system");
    let (status, snapshot) = get_json(
        &client,
        &format!("{base}/api/v1/opencode/settings-snapshot"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(snapshot["sourceStatus"]["isolatedSessionDb"], true);
    assert_eq!(snapshot["versionStatus"]["currentSelected"], "1.19.5");
    assert_eq!(snapshot["catalog"]["latestStable"], "2.2.5");
}

#[tokio::test]
async fn harness_task_and_mutation_validation_errors_are_consistent() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let client = Client::builder().no_proxy().build().unwrap();
    let server = spawn_server(&data);
    let base = &server.base;

    let (status, task) = get_json(&client, &format!("{base}/api/v1/dsh/version-task")).await;
    assert_eq!(status, 200);
    assert!(task["task"].is_null());
    let (status, cancelled) = post_json(
        &client,
        &format!("{base}/api/v1/dsh/cancel-version-task"),
        json!({}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(cancelled, true);
    let (status, task) = get_json(&client, &format!("{base}/api/v1/opencode/version-task")).await;
    assert_eq!(status, 200);
    assert!(task["task"].is_null());
    let (status, cancelled) = post_json(
        &client,
        &format!("{base}/api/v1/opencode/cancel-version-task"),
        json!({}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(cancelled, true);

    // Invalid / malformed install bodies reject before touching npm/network.
    for body in [json!({"version": "bogus!!"}), json!({"nope": 1})] {
        let (status, error) = post_json(
            &client,
            &format!("{base}/api/v1/dsh/install-version"),
            body.clone(),
        )
        .await;
        assert_eq!(status, 400, "dsh install {body:?}");
        assert_eq!(error["code"], "invalid_request");
        let (status, error) = post_json(
            &client,
            &format!("{base}/api/v1/opencode/install-version"),
            body,
        )
        .await;
        assert_eq!(status, 400);
        assert_eq!(error["code"], "invalid_request");
    }
    for endpoint in ["/api/v1/dsh/reinstall", "/api/v1/opencode/reinstall"] {
        let (status, error) = post_json(&client, &format!("{base}{endpoint}"), json!({})).await;
        assert_eq!(status, 404, "{endpoint}");
        assert_eq!(error["code"], "not_found");
    }
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/dsh/uninstall"),
        json!({"version": "1.2.3"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");
    let (status, error) = post_json(
        &client,
        &format!("{base}/api/v1/opencode/uninstall"),
        json!({"version": "1.2.3"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["code"], "not_found");
    // Tasks are released after validation/operation errors.
    let (_, task) = get_json(&client, &format!("{base}/api/v1/dsh/version-task")).await;
    assert!(task["task"].is_null());
    let (_, task) = get_json(&client, &format!("{base}/api/v1/opencode/version-task")).await;
    assert!(task["task"].is_null());
}
