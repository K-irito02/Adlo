//! Plugin domain HTTP endpoints (`/plugin/list`, `/plugin/import`).
//!
//! 每个用例都用独立的 `ServerState`（独立数据根）驱动 `app_router`，不启端口。

#![allow(clippy::unwrap_used)]

const STORAGE_CAPS: &str = r#"{ "id": "panel.ui" }, { "id": "plugin.storage", "quotaKb": 64 }"#;
const TINY_CAPS: &str = r#"{ "id": "panel.ui" }, { "id": "plugin.storage", "quotaKb": 1 }"#;

use adl_server::engine::init_server_state;
use adl_server::router::app_router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn state() -> adl_server::ServerState {
    let dir = std::env::temp_dir().join(format!("adl-plugin-api-{}", uuid::Uuid::new_v4()));
    let storage = adl_server::engine::storage_from_locator(
        &adl_kernel::storage::StorageLocator::default(),
        &dir,
    );
    init_server_state(&dir, storage).await.unwrap()
}

async fn send(
    state: adl_server::ServerState,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    let body_bytes = body.map(|v| Body::from(v.to_string())).unwrap_or_else(Body::empty);
    let req = builder.body(body_bytes).unwrap();
    let resp = app_router(state.clone()).with_state(state).oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 256 * 1024).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn write_plugin_dir(version: &str) -> std::path::PathBuf {
    write_plugin_dir_with("dev.example.demo", version, r#"{ "id": "panel.ui" }"#)
}

/// 指定 id 与能力表的插件目录，供命名空间/配额用例使用。
fn write_plugin_dir_with(id: &str, version: &str, capabilities: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("adl-plugin-src-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(dir.join("panel")).unwrap();
    std::fs::write(
        dir.join("adlo-plugin.json"),
        format!(
            r#"{{
              "spec": "adlo-plugin/0.1",
              "id": "{id}",
              "name": "{id}",
              "version": "{version}",
              "entry": {{ "panel": "panel/index.html" }},
              "capabilities": [ {capabilities} ]
            }}"#
        ),
    )
    .unwrap();
    std::fs::write(dir.join("panel/index.html"), "<html></html>").unwrap();
    dir
}

/// 带内容脚本声明的插件目录：`<id>` 可被 `content.js` 里的标记串识别。
fn write_content_plugin_dir(id: &str, matches: &str, extra_caps: &str) -> std::path::PathBuf {
    let capabilities = format!(
        r#"{{ "id": "panel.ui" }}, {{ "id": "browser.contentScript", "matches": {matches}, "js": "content.js", "css": "content.css" }}{extra_caps}"#
    );
    let dir = write_plugin_dir_with(id, "1.0.0", &capabilities);
    std::fs::write(dir.join("content.js"), format!("document.body.dataset.adloPlugin = '{id}';"))
        .unwrap();
    std::fs::write(dir.join("content.css"), "body{outline:1px solid red;}").unwrap();
    dir
}

/// 导入 → 同意（默认面板 + 存储）→ 启用，返回启用后的摘要响应体。
async fn install_ready(
    state: adl_server::ServerState,
    id: &str,
    source: &std::path::Path,
) -> Value {
    install_ready_with(state, id, source, &["panel.ui", "plugin.storage"]).await
}

/// 指定授权集合的导入 → 同意 → 启用。
async fn install_ready_with(
    state: adl_server::ServerState,
    id: &str,
    source: &std::path::Path,
    grants: &[&str],
) -> Value {
    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/import",
        Some(json!({ "sourcePath": source.to_string_lossy() })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/grants",
        Some(json!({ "id": id, "grants": grants })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) =
        send(state, Method::POST, "/plugin/status", Some(json!({ "id": id, "status": "enabled" })))
            .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn storage_set(
    state: adl_server::ServerState,
    id: &str,
    key: &str,
    value: &str,
) -> (StatusCode, Value) {
    send(
        state,
        Method::POST,
        "/plugin/storage/set",
        Some(json!({ "id": id, "key": key, "value": value })),
    )
    .await
}

async fn storage_get(state: adl_server::ServerState, id: &str, key: &str) -> (StatusCode, Value) {
    send(state, Method::POST, "/plugin/storage/get", Some(json!({ "id": id, "key": key }))).await
}

#[tokio::test]
async fn list_is_empty_on_a_fresh_data_root() {
    let state = state().await;
    let (status, body) = send(state, Method::GET, "/plugin/list", None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "ok": true, "data": [] }));
}

#[tokio::test]
async fn import_then_list_returns_the_plugin() {
    let state = state().await;
    let source = write_plugin_dir("1.0.0");
    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/import",
        Some(json!({ "sourcePath": source.to_string_lossy() })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["ok"], json!(true));
    assert_eq!(body["data"]["id"], json!("dev.example.demo"));
    assert_eq!(body["data"]["status"], json!("disabled"));
    // 2026-12-08 决策：导入即视为已知情（consented = true），但能力默认全关。
    assert_eq!(body["data"]["consented"], json!(true));
    assert_eq!(body["data"]["grants"], json!([]));
    assert_eq!(body["data"]["capabilities"], json!(["panel.ui"]));

    let (_, list) = send(state, Method::GET, "/plugin/list", None).await;
    assert_eq!(list["data"].as_array().unwrap().len(), 1);
    assert_eq!(list["data"][0]["version"], json!("1.0.0"));
    // 回归（2026-12-05）：`installDir` 曾被前端「打开选中插件目录」读取，
    // 但 `summarize` 没把它带出去 —— 界面拿到 undefined 后静默失败。
    let install_dir = list["data"][0]["installDir"].as_str().unwrap();
    assert!(
        install_dir.ends_with("dev.example.demo"),
        "installDir 必须是宿主副本目录，实际 {install_dir}"
    );
    assert!(
        std::path::Path::new(install_dir).is_absolute(),
        "installDir 必须是绝对路径（界面直接交给文件管理器）"
    );
}

#[tokio::test]
async fn import_with_missing_manifest_is_a_client_error() {
    let state = state().await;
    let empty = std::env::temp_dir().join(format!("adl-plugin-empty-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&empty).unwrap();

    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/import",
        Some(json!({ "sourcePath": empty.to_string_lossy() })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["ok"], json!(false));
    assert_eq!(body["error"]["code"], json!("INVALID_INPUT"));
    assert!(body["error"]["message"].as_str().unwrap().contains("adlo-plugin.json"), "{body}");
}

#[tokio::test]
async fn import_rejects_a_malformed_body() {
    let state = state().await;
    let req = Request::builder()
        .method(Method::POST)
        .uri("/plugin/import")
        .header("content-type", "application/json")
        .body(Body::from("{ not json"))
        .unwrap();
    let resp = app_router(state.clone()).with_state(state).oneshot(req).await.unwrap();

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn imported_plugin_can_be_enabled_without_a_consent_step() {
    let state = state().await;
    let source = write_plugin_dir("1.0.0");
    send(
        state.clone(),
        Method::POST,
        "/plugin/import",
        Some(json!({ "sourcePath": source.to_string_lossy() })),
    )
    .await;

    // 二次确认流程已废除：导入即已确认，启用不再要求先走同意接口。
    let (status, enabled) = send(
        state,
        Method::POST,
        "/plugin/status",
        Some(json!({ "id": "dev.example.demo", "status": "enabled" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{enabled}");
    assert_eq!(enabled["data"]["status"], json!("enabled"));
    // 启用不补授权：能力仍全关，等用户在权限表里逐项开启。
    assert_eq!(enabled["data"]["grants"], json!([]));
}

#[tokio::test]
async fn grants_can_be_granted_and_revoked_in_place() {
    let state = state().await;
    let source = write_plugin_dir("1.0.0");
    send(
        state.clone(),
        Method::POST,
        "/plugin/import",
        Some(json!({ "sourcePath": source.to_string_lossy() })),
    )
    .await;

    // 勾选即授权（不再有「新增授权必须先同意」的门槛）。
    let (status, granted) = send(
        state.clone(),
        Method::POST,
        "/plugin/grants",
        Some(json!({ "id": "dev.example.demo", "grants": ["panel.ui"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{granted}");
    assert_eq!(granted["data"]["grants"], json!(["panel.ui"]));

    // 取消勾选即撤销，consented 不受影响。
    let (status, revoked) = send(
        state,
        Method::POST,
        "/plugin/grants",
        Some(json!({ "id": "dev.example.demo", "grants": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{revoked}");
    assert_eq!(revoked["data"]["grants"], json!([]));
    assert_eq!(revoked["data"]["consented"], json!(true));
}

#[tokio::test]
async fn grants_reject_unknown_capability() {
    let state = state().await;
    let source = write_plugin_dir("1.0.0");
    send(
        state.clone(),
        Method::POST,
        "/plugin/import",
        Some(json!({ "sourcePath": source.to_string_lossy() })),
    )
    .await;

    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/grants",
        Some(json!({ "id": "dev.example.demo", "grants": ["browser.teleport"] })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("INVALID_INPUT"));
}

#[tokio::test]
async fn unknown_status_is_a_client_error_not_storage() {
    let state = state().await;
    let source = write_plugin_dir("1.0.0");
    send(
        state.clone(),
        Method::POST,
        "/plugin/import",
        Some(json!({ "sourcePath": source.to_string_lossy() })),
    )
    .await;

    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/status",
        Some(json!({ "id": "dev.example.demo", "status": "bogus" })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("INVALID_INPUT"));
}

#[tokio::test]
async fn stopping_an_imported_plugin_succeeds() {
    let state = state().await;
    let source = write_plugin_dir("1.0.0");
    send(
        state.clone(),
        Method::POST,
        "/plugin/import",
        Some(json!({ "sourcePath": source.to_string_lossy() })),
    )
    .await;

    // 导入即已确认，停止（仍会挂载沙箱）不再被同意门拦住。
    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/status",
        Some(json!({ "id": "dev.example.demo", "status": "stopped" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["status"], json!("stopped"));
}

async fn send_raw(
    state: adl_server::ServerState,
    uri: &str,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let req = Request::builder().method(Method::GET).uri(uri).body(Body::empty()).unwrap();
    let resp = app_router(state.clone()).with_state(state).oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    (status, headers, String::from_utf8_lossy(&bytes).into_owned())
}

fn write_plugin_asset(root: &std::path::Path) {
    let dir = root.join("plugins/dev.example.demo/panel");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), "<html>panel</html>").unwrap();
}

#[tokio::test]
async fn serves_plugin_assets_with_content_type() {
    let state = state().await;
    write_plugin_asset(&state.data_dir);

    let (status, headers, body) =
        send_raw(state, "/plugin-asset?id=dev.example.demo&path=panel/index.html").await;

    assert_eq!(status, StatusCode::OK);
    let header = |name: &str| {
        headers.get(name).and_then(|value| value.to_str().ok()).map(ToString::to_string)
    };
    assert_eq!(header("content-type").as_deref(), Some("text/html; charset=utf-8"));
    // 资源可被顶层打开：必须按沙箱文档执行，且禁止自行联网绕过总线。
    assert_eq!(
        header("content-security-policy").as_deref(),
        Some("sandbox allow-scripts; connect-src 'none'")
    );
    assert_eq!(header("x-content-type-options").as_deref(), Some("nosniff"));
    assert_eq!(body, "<html>panel</html>");
}

#[tokio::test]
async fn rejects_plugin_asset_traversal() {
    let state = state().await;
    write_plugin_asset(&state.data_dir);
    std::fs::write(state.data_dir.join("secret.txt"), "secret").unwrap();

    let (status, _, body) =
        send_raw(state, "/plugin-asset?id=dev.example.demo&path=../secret.txt").await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body.contains("INVALID_INPUT") || body.contains("SECURITY"), "{body}");
}

#[tokio::test]
async fn storage_roundtrip_keeps_namespaces_apart() {
    let state = state().await;
    let source_a = write_plugin_dir_with("dev.example.a", "1.0.0", STORAGE_CAPS);
    let source_b = write_plugin_dir_with("dev.example.b", "1.0.0", STORAGE_CAPS);
    install_ready(state.clone(), "dev.example.a", &source_a).await;
    install_ready(state.clone(), "dev.example.b", &source_b).await;

    let (status, body) = storage_set(state.clone(), "dev.example.a", "shared", "from-a").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = storage_set(state.clone(), "dev.example.b", "shared", "from-b").await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = storage_get(state.clone(), "dev.example.a", "shared").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"], json!("from-a"));
    let (status, body) = storage_get(state.clone(), "dev.example.b", "shared").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"], json!("from-b"));

    // 另一插件独有键在自己的命名空间里不存在。
    storage_set(state.clone(), "dev.example.a", "only-a", "x").await;
    let (status, body) = storage_get(state.clone(), "dev.example.b", "only-a").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"], json!(null));

    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/storage/delete",
        Some(json!({ "id": "dev.example.a", "key": "shared" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"], json!(true));
}

#[tokio::test]
async fn storage_without_grant_is_rejected_and_writes_nothing() {
    let state = state().await;
    let source = write_plugin_dir_with("dev.example.demo", "1.0.0", STORAGE_CAPS);
    send(
        state.clone(),
        Method::POST,
        "/plugin/import",
        Some(json!({ "sourcePath": source.to_string_lossy() })),
    )
    .await;
    send(
        state.clone(),
        Method::POST,
        "/plugin/grants",
        Some(json!({ "id": "dev.example.demo", "grants": ["panel.ui"] })),
    )
    .await;
    send(
        state.clone(),
        Method::POST,
        "/plugin/status",
        Some(json!({ "id": "dev.example.demo", "status": "enabled" })),
    )
    .await;

    let (status, body) = storage_set(state.clone(), "dev.example.demo", "k", "v").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], json!("APPROVAL_REQUIRED"));

    let (status, body) = storage_get(state.clone(), "dev.example.demo", "k").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], json!("APPROVAL_REQUIRED"));

    // 补授权后仍为空，证明被拒的写入没有落库。
    send(
        state.clone(),
        Method::POST,
        "/plugin/grants",
        Some(json!({ "id": "dev.example.demo", "grants": ["panel.ui", "plugin.storage"] })),
    )
    .await;
    let (_, body) = storage_get(state, "dev.example.demo", "k").await;
    assert_eq!(body["data"], json!(null));
}

#[tokio::test]
async fn storage_clear_removes_every_key_but_keeps_the_plugin() {
    let state = state().await;
    let source = write_plugin_dir_with("dev.example.demo", "1.0.0", STORAGE_CAPS);
    install_ready(state.clone(), "dev.example.demo", &source).await;
    storage_set(state.clone(), "dev.example.demo", "a", "1").await;
    storage_set(state.clone(), "dev.example.demo", "b", "2").await;

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/storage/clear",
        Some(json!({ "id": "dev.example.demo" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"], json!(2));
    let (_, body) = storage_get(state.clone(), "dev.example.demo", "a").await;
    assert_eq!(body["data"], json!(null));

    // 插件仍在登记表里：清空数据不是卸载。
    let (_, list) = send(state.clone(), Method::GET, "/plugin/list", None).await;
    assert_eq!(list["data"].as_array().unwrap().len(), 1);
    assert!(state.data_dir.join("plugins/dev.example.demo").exists());

    // 未知插件：NOT_FOUND，不创建幽灵行。
    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/storage/clear",
        Some(json!({ "id": "dev.example.missing" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], json!("NOT_FOUND"));
}

#[tokio::test]
async fn storage_rejects_write_over_quota() {
    let state = state().await;
    let source = write_plugin_dir_with("dev.example.demo", "1.0.0", TINY_CAPS);
    install_ready(state.clone(), "dev.example.demo", &source).await;

    let (status, body) =
        storage_set(state.clone(), "dev.example.demo", "k", &"a".repeat(2000)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], json!("INVALID_INPUT"));

    let (_, body) = storage_get(state, "dev.example.demo", "k").await;
    assert_eq!(body["data"], json!(null));
}

#[tokio::test]
async fn storage_rejects_unknown_plugin() {
    let state = state().await;
    let (status, body) = storage_set(state, "dev.example.missing", "k", "v").await;

    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], json!("NOT_FOUND"));
}

#[tokio::test]
async fn content_scripts_are_scoped_to_the_declared_origin() {
    let state = state().await;
    let source = write_content_plugin_dir("dev.example.demo", r#"["https://example.com/*"]"#, "");
    install_ready_with(
        state.clone(),
        "dev.example.demo",
        &source,
        &["panel.ui", "browser.contentScript"],
    )
    .await;

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/content-scripts",
        Some(json!({ "url": "https://example.com/page", "ids": ["dev.example.demo"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let plugin = &body["data"]["plugins"][0];
    assert_eq!(plugin["id"], json!("dev.example.demo"));
    assert_eq!(plugin["injected"], json!(true));
    assert_eq!(plugin["reason"], json!(null));
    let evals = plugin["evals"].as_array().unwrap();
    assert_eq!(evals.len(), 1);
    let eval = evals[0].as_str().unwrap();
    assert!(eval.contains("dataset.adloPlugin = 'dev.example.demo'"), "{eval}");
    assert!(eval.contains("outline:1px solid red"), "{eval}");

    // 未命中的 origin 完全不注入，并给出可读原因。
    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/content-scripts",
        Some(json!({ "url": "https://evil.test/page", "ids": ["dev.example.demo"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["plugins"][0]["injected"], json!(false));
    assert_eq!(body["data"]["plugins"][0]["reason"], json!("ORIGIN_MISMATCH"));
    assert_eq!(body["data"]["plugins"][0]["evals"], json!([]));
}

#[tokio::test]
async fn content_scripts_only_evaluate_requested_ids_in_order() {
    let state = state().await;
    let source_a = write_content_plugin_dir("dev.example.a", r#"["*://*/*"]"#, "");
    let source_b = write_content_plugin_dir("dev.example.b", r#"["*://*/*"]"#, "");
    install_ready_with(
        state.clone(),
        "dev.example.a",
        &source_a,
        &["panel.ui", "browser.contentScript"],
    )
    .await;
    install_ready_with(
        state.clone(),
        "dev.example.b",
        &source_b,
        &["panel.ui", "browser.contentScript"],
    )
    .await;

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/content-scripts",
        Some(json!({ "url": "https://example.com/page", "ids": ["dev.example.b"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let plugins = body["data"]["plugins"].as_array().unwrap();
    assert_eq!(plugins.len(), 1, "只评估请求的 id：{body}");
    assert_eq!(plugins[0]["id"], json!("dev.example.b"));
    assert_eq!(plugins[0]["injected"], json!(true));

    let (_, body) = send(
        state,
        Method::POST,
        "/plugin/content-scripts",
        Some(
            json!({ "url": "https://example.com/page", "ids": ["dev.example.b", "dev.example.a"] }),
        ),
    )
    .await;
    let ids: Vec<&str> = body["data"]["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["dev.example.b", "dev.example.a"], "{body}");
}

#[tokio::test]
async fn content_scripts_batch_isolates_unknown_plugin_failures() {
    let state = state().await;
    let source = write_content_plugin_dir("dev.example.a", r#"["*://*/*"]"#, "");
    install_ready_with(
        state.clone(),
        "dev.example.a",
        &source,
        &["panel.ui", "browser.contentScript"],
    )
    .await;

    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/content-scripts",
        Some(json!({
            "url": "https://example.com/page",
            "ids": ["dev.example.missing", "dev.example.a"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "batch must isolate stale/missing id: {body}");
    let plugins = body["data"]["plugins"].as_array().unwrap();
    assert_eq!(plugins.len(), 2, "{body}");
    assert_eq!(plugins[0]["id"], json!("dev.example.missing"));
    assert_eq!(plugins[0]["injected"], json!(false));
    assert_eq!(plugins[0]["reason"], json!("PLUGIN_UNAVAILABLE"));
    assert_eq!(plugins[0]["evals"], json!([]));
    assert_eq!(plugins[1]["id"], json!("dev.example.a"));
    assert_eq!(plugins[1]["injected"], json!(true));
    assert_eq!(plugins[1]["evals"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn content_scripts_require_the_grant() {
    let state = state().await;
    let source = write_content_plugin_dir("dev.example.demo", r#"["*://*/*"]"#, "");
    send(
        state.clone(),
        Method::POST,
        "/plugin/import",
        Some(json!({ "sourcePath": source.to_string_lossy() })),
    )
    .await;
    send(
        state.clone(),
        Method::POST,
        "/plugin/grants",
        Some(json!({ "id": "dev.example.demo", "grants": ["panel.ui"] })),
    )
    .await;
    send(
        state.clone(),
        Method::POST,
        "/plugin/status",
        Some(json!({ "id": "dev.example.demo", "status": "enabled" })),
    )
    .await;

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/content-scripts",
        Some(json!({ "url": "https://example.com/", "ids": ["dev.example.demo"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["plugins"][0]["injected"], json!(false));
    assert_eq!(body["data"]["plugins"][0]["reason"], json!("NOT_GRANTED"));
    assert_eq!(body["data"]["plugins"][0]["evals"], json!([]));

    // 单元素 ids：只回该插件，且原因一致。
    assert_eq!(body["data"]["plugins"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn content_scripts_follow_the_runtime_host_env() {
    // 回归（R1 rev1 F1）：桌面端改语言 / 主题走 `/app/host-env` 同步到 server 运行时；
    // 注入下发的 env 必须跟着变，否则角标要重启应用才跟随。
    let state = state().await;
    let source = write_content_plugin_dir("dev.example.demo", r#"["https://example.com/*"]"#, "");
    install_ready_with(
        state.clone(),
        "dev.example.demo",
        &source,
        &["panel.ui", "browser.contentScript"],
    )
    .await;

    let (status, _) = send(
        state.clone(),
        Method::POST,
        "/app/host-env",
        Some(json!({ "language": "en-US", "themeMode": "light" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (_, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/content-scripts",
        Some(json!({ "url": "https://example.com/", "ids": ["dev.example.demo"] })),
    )
    .await;
    let script = body["data"]["plugins"][0]["evals"][0]["script"]
        .as_str()
        .or_else(|| body["data"]["plugins"][0]["evals"][0].as_str())
        .unwrap_or_default();
    assert!(
        script.contains("en-US") || script.contains("\\\"theme\\\":\\\"light\\\""),
        "注入的环境必须反映运行时下发的语言 / 主题，实际：{body}"
    );
}

#[tokio::test]
async fn content_scripts_stop_after_revoke() {
    let state = state().await;
    let source = write_content_plugin_dir("dev.example.demo", r#"["https://example.com/*"]"#, "");
    install_ready_with(
        state.clone(),
        "dev.example.demo",
        &source,
        &["panel.ui", "browser.contentScript"],
    )
    .await;

    let (_, before) = send(
        state.clone(),
        Method::POST,
        "/plugin/content-scripts",
        Some(json!({ "url": "https://example.com/", "ids": ["dev.example.demo"] })),
    )
    .await;
    assert_eq!(before["data"]["plugins"][0]["injected"], json!(true));

    send(
        state.clone(),
        Method::POST,
        "/plugin/grants",
        Some(json!({ "id": "dev.example.demo", "grants": ["panel.ui"] })),
    )
    .await;

    let (_, after) = send(
        state,
        Method::POST,
        "/plugin/content-scripts",
        Some(json!({ "url": "https://example.com/", "ids": ["dev.example.demo"] })),
    )
    .await;
    assert_eq!(after["data"]["plugins"][0]["injected"], json!(false));
    assert_eq!(after["data"]["plugins"][0]["reason"], json!("NOT_GRANTED"));
    assert_eq!(after["data"]["plugins"][0]["evals"], json!([]));
}

#[tokio::test]
async fn content_scripts_reject_unknown_plugin() {
    let state = state().await;
    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/content-scripts",
        Some(json!({ "url": "https://example.com/", "ids": ["dev.example.missing"] })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], json!("NOT_FOUND"));
}

#[tokio::test]
async fn content_scripts_each_plugin_gets_its_own_config() {
    let state = state().await;
    let storage_cap = r#", { "id": "plugin.storage", "quotaKb": 64 }"#;
    let source_a = write_content_plugin_dir("dev.example.a", r#"["*://*/*"]"#, storage_cap);
    let source_b = write_content_plugin_dir("dev.example.b", r#"["*://*/*"]"#, storage_cap);
    install_ready_with(
        state.clone(),
        "dev.example.a",
        &source_a,
        &["panel.ui", "plugin.storage", "browser.contentScript"],
    )
    .await;
    install_ready_with(
        state.clone(),
        "dev.example.b",
        &source_b,
        &["panel.ui", "plugin.storage", "browser.contentScript"],
    )
    .await;

    // 两个插件都匹配 `*://*/*`，同一次请求会一起判定 —— 这正是配置串台的场景。
    let (status, body) =
        storage_set(state.clone(), "dev.example.a", "__adl.config", r#"{"targetLang":"ja"}"#).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) =
        storage_set(state.clone(), "dev.example.b", "__adl.config", r#"{"targetLang":"de"}"#).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/content-scripts",
        Some(json!({
            "url": "https://example.com/page",
            "ids": ["dev.example.a", "dev.example.b"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let plugins = body["data"]["plugins"].as_array().unwrap();
    assert_eq!(plugins.len(), 2, "{body}");
    let wire_for = |id: &str| {
        let entry = plugins
            .iter()
            .find(|entry| entry["id"] == json!(id))
            .unwrap_or_else(|| panic!("响应里缺少 {id}：{body}"));
        assert_eq!(entry["injected"], json!(true), "{entry}");
        entry["evals"][0].as_str().unwrap().to_string()
    };

    // 每个插件必须拿到自己 id 的配置：若把 config_of 提到 map 之外复用第一个 id 的
    // 结果，下面的断言会同时失败。
    let a = wire_for("dev.example.a");
    assert!(a.contains(r#""ja""#), "a 必须拿到自己的配置：{a}");
    assert!(!a.contains(r#""de""#), "a 不得拿到 b 的配置：{a}");
    let b = wire_for("dev.example.b");
    assert!(b.contains(r#""de""#), "b 必须拿到自己的配置：{b}");
    assert!(!b.contains(r#""ja""#), "b 不得拿到 a 的配置：{b}");
}

#[tokio::test]
async fn uninstall_clears_registry_storage_and_copy() {
    let state = state().await;
    let source = write_plugin_dir_with("dev.example.demo", "1.0.0", STORAGE_CAPS);
    install_ready(state.clone(), "dev.example.demo", &source).await;
    storage_set(state.clone(), "dev.example.demo", "k", "v").await;

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/uninstall",
        Some(json!({ "id": "dev.example.demo" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "ok": true, "data": null }));

    let (_, list) = send(state.clone(), Method::GET, "/plugin/list", None).await;
    assert_eq!(list["data"], json!([]), "登记项必须清空");

    // 存储随身份一起消失：重装同 id 也读不到旧数据。
    let (status, body) = storage_get(state.clone(), "dev.example.demo", "k").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], json!("NOT_FOUND"));

    // 宿主副本被删除，用户源目录保留。
    assert!(!state.data_dir.join("plugins/dev.example.demo").exists(), "副本必须删除");
    assert!(source.join("panel/index.html").exists(), "用户源目录不得被改动");
}

#[tokio::test]
async fn uninstall_unknown_plugin_is_not_found() {
    let state = state().await;
    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/uninstall",
        Some(json!({ "id": "dev.example.missing" })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], json!("NOT_FOUND"));
}

#[tokio::test]
async fn uninstall_rejects_a_malformed_body() {
    let state = state().await;
    let req = Request::builder()
        .method(Method::POST)
        .uri("/plugin/uninstall")
        .header("content-type", "application/json")
        .body(Body::from("{ not json"))
        .unwrap();
    let resp = app_router(state.clone()).with_state(state).oneshot(req).await.unwrap();

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

/// 内置插件播种：沿用生产入口的同一个函数，避免测试与生产走两条路径。
fn seed_builtins(state: &adl_server::ServerState) {
    let registry = state.plugins.clone().expect("插件登记表必须可用");
    adl_server::builtin_plugins::seed(&registry, &state.storage.paths().root);
}

#[tokio::test]
async fn uninstalling_translate_plugin_removes_downloaded_models() {
    // 卸载内置翻译插件时，必须连带清掉下载的模型：几十 MB 留在磁盘上没有用处，
    // 用户也会合理地认为「卸载 = 数据也清掉」。
    let state = state().await;
    seed_builtins(&state);

    // 造一个已下载的模型目录 + 源配置。
    let models = state.data_dir.join("translation-models").join("en-zh-Hans");
    std::fs::create_dir_all(&models).expect("建模型目录");
    std::fs::write(models.join("model.bin"), vec![0u8; 2048]).expect("写模型文件");
    std::fs::write(state.data_dir.join("model-source.json"), b"{}").expect("写源配置");

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/uninstall",
        Some(json!({ "id": "adlo.builtin.translate" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!state.data_dir.join("translation-models").exists(), "模型目录应被删除");
    assert!(!state.data_dir.join("model-source.json").exists(), "模型源配置应被删除");
}

#[tokio::test]
async fn uninstalling_other_plugins_keeps_translate_models() {
    // 反向护栏：别的插件卸载不该误删翻译模型。
    let state = state().await;
    seed_builtins(&state);

    let models = state.data_dir.join("translation-models").join("en-zh-Hans");
    std::fs::create_dir_all(&models).expect("建模型目录");
    std::fs::write(models.join("model.bin"), vec![0u8; 16]).expect("写模型文件");

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/uninstall",
        // 不存在的插件：卸载会失败，但更重要的是不该碰模型目录。
        Some(json!({ "id": "dev.example.someone-else" })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(state.data_dir.join("translation-models").exists(), "非翻译插件卸载不应删除翻译模型");
}

#[tokio::test]
async fn builtin_endpoint_lists_embedded_plugins_with_state() {
    let state = state().await;
    seed_builtins(&state);

    let (status, body) = send(state, Method::GET, "/plugin/builtin", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let entries = body["data"].as_array().expect("data 必须是数组");
    let translate = entries
        .iter()
        .find(|e| e["id"] == "adlo.builtin.translate")
        .expect("内置翻译插件必须出现在目录里");
    assert_eq!(translate["installed"].as_bool(), Some(true), "seed 后应已登记");
    assert_eq!(translate["dismissed"].as_bool(), Some(false));
}

#[tokio::test]
async fn seed_registers_builtin_as_consented_and_enabled() {
    let state = state().await;
    seed_builtins(&state);

    let (_, list) = send(state, Method::GET, "/plugin/list", None).await;
    let translate = list["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "adlo.builtin.translate")
        .expect("内置插件必须已登记");
    assert_eq!(translate["builtin"].as_bool(), Some(true));
    assert_eq!(translate["consented"].as_bool(), Some(true), "出厂即视为已同意");
    assert_eq!(translate["status"].as_str(), Some("enabled"));
}

#[tokio::test]
async fn restore_endpoint_reinstates_a_dismissed_builtin() {
    let state = state().await;
    seed_builtins(&state);

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/uninstall",
        Some(json!({ "id": "adlo.builtin.translate" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (_, listed) = send(state.clone(), Method::GET, "/plugin/builtin", None).await;
    let translate = listed["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "adlo.builtin.translate")
        .unwrap();
    assert_eq!(translate["dismissed"].as_bool(), Some(true), "卸载后必须留下墓碑");

    let (status, restored) = send(
        state,
        Method::POST,
        "/plugin/restore",
        Some(json!({ "id": "adlo.builtin.translate" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{restored}");
    assert_eq!(restored["data"]["builtin"].as_bool(), Some(true));
    assert_eq!(restored["data"]["status"].as_str(), Some("enabled"));
}

/// 只允许恢复内嵌目录里的插件：否则在数据根下放一个有效插件目录就能拿到
/// 一个「已同意 + 已启用 + 全授权」的内置插件，绕过内置目录校验。
#[tokio::test]
async fn restore_rejects_an_id_outside_the_builtin_catalog() {
    let state = state().await;

    // 故意先放一个合法的插件目录到内置源根：拒绝必须来自目录校验，而不是目录缺失。
    let source = write_plugin_dir_with("dev.example.evil", "1.0.0", r#"{ "id": "panel.ui" }"#);
    let evil_dir = state.storage.paths().root.join("builtin-plugins/dev.example.evil");
    std::fs::create_dir_all(evil_dir.join("panel")).unwrap();
    std::fs::copy(source.join("adlo-plugin.json"), evil_dir.join("adlo-plugin.json")).unwrap();
    std::fs::copy(source.join("panel/index.html"), evil_dir.join("panel/index.html")).unwrap();

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/restore",
        Some(json!({ "id": "dev.example.evil" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], json!("NOT_FOUND"));

    let (_, list) = send(state, Method::GET, "/plugin/list", None).await;
    assert_eq!(list["data"], json!([]), "非内置 id 不得被登记");
}

/// 源目录缺失（未播种过）时给出可操作的提示，而不是内核的「缺少 adlo-plugin.json」。
#[tokio::test]
async fn restore_reports_a_missing_builtin_source() {
    let state = state().await;

    let (status, body) = send(
        state,
        Method::POST,
        "/plugin/restore",
        Some(json!({ "id": "adlo.builtin.translate" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], json!("NOT_FOUND"));
    assert!(body["error"]["message"].as_str().unwrap().contains("资源缺失"), "{body}");
}
