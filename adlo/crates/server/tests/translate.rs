// 翻译域 HTTP 端点测试：走真实 router，不启端口。
//
// 覆盖的是「契约」而非引擎本身（引擎有自己的真实模型测试）：
// 清单是否暴露、未安装时的错误是否可读、超限是否明确拒绝、卸载幂等。
// 不在这里下载真实模型——那需要 31.7 MB 网络流量，属于 adl-translate 的
// real_download 测试职责。
#![allow(clippy::unwrap_used)]

mod common;

use axum::http::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
async fn status_lists_bundled_packs_and_reports_not_installed() {
    let state = common::state("translate-status").await;
    let (status, body) = common::send_request(state, Method::GET, "/translate/status", None).await;

    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["ok"], true);
    let data = &body["data"];

    assert_eq!(data["engineReady"], true, "测试态应注入可用的 Translator");

    let packs = data["packs"].as_array().expect("packs 应为数组");
    assert!(!packs.is_empty(), "内置清单应至少有一个语言对");

    let en_zh = packs
        .iter()
        .find(|p| p["source"] == "en" && p["target"] == "zh-Hans")
        .expect("内置清单应包含 en→zh-Hans");
    // 全新数据根：本用例断言模型未安装。
    assert_eq!(en_zh["installed"], false);
    assert!(en_zh["totalSize"].as_u64().unwrap() > 40 * 1024 * 1024, "模型应在 40 MB 以上");
    // 语言码必须是 BCP-47 风格，不能是简写 `zh`。
    assert_eq!(en_zh["target"], "zh-Hans");

    assert!(data["progress"].is_null(), "没有下载任务时 progress 应为 null");
}

#[tokio::test]
async fn run_without_model_returns_readable_not_found() {
    let state = common::state("translate-run-missing").await;
    let (status, body) = common::send_request(
        state,
        Method::POST,
        "/translate/run",
        Some(json!({ "source": "en", "target": "zh-Hans", "texts": ["hello"] })),
    )
    .await;

    // 未安装模型：必须是 NOT_FOUND，而不是 500 或静默返回原文。
    assert_eq!(status, StatusCode::NOT_FOUND, "body={body}");
    assert_eq!(body["ok"], false);
    assert_eq!(body["error"]["code"], "NOT_FOUND");
    let message = body["error"]["message"].as_str().unwrap();
    assert!(message.contains("尚未安装"), "错误文案应说明未安装，实际：{message}");
}

#[tokio::test]
async fn run_with_unknown_language_pair_is_not_found() {
    let state = common::state("translate-run-unknown").await;
    let (status, body) = common::send_request(
        state,
        Method::POST,
        "/translate/run",
        // `zh` 是简写，清单里没有——必须明确报错而不是猜成 zh-Hans。
        Some(json!({ "source": "en", "target": "zh", "texts": ["hello"] })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND, "body={body}");
    assert_eq!(body["error"]["code"], "NOT_FOUND");
}

#[tokio::test]
async fn run_rejects_oversized_batch_before_loading_engine() {
    let state = common::state("translate-run-too-many").await;
    let texts: Vec<String> = (0..2001).map(|i| format!("text {i}")).collect();
    let (status, body) = common::send_request(
        state,
        Method::POST,
        "/translate/run",
        Some(json!({ "source": "en", "target": "zh-Hans", "texts": texts })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "body={body}");
    assert_eq!(body["error"]["code"], "INVALID_INPUT");
    let message = body["error"]["message"].as_str().unwrap();
    assert!(message.contains("2000"), "错误应指出上限，实际：{message}");
}

#[tokio::test]
async fn run_rejects_oversized_single_text() {
    let state = common::state("translate-run-too-long").await;
    let long = "a".repeat(8001);
    let (status, body) = common::send_request(
        state,
        Method::POST,
        "/translate/run",
        Some(json!({ "source": "en", "target": "zh-Hans", "texts": [long] })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "body={body}");
    assert_eq!(body["error"]["code"], "INVALID_INPUT");
}

#[tokio::test]
async fn uninstall_when_absent_is_idempotent() {
    let state = common::state("translate-uninstall-absent").await;
    let (status, body) = common::send_request(
        state,
        Method::POST,
        "/translate/uninstall",
        Some(json!({ "source": "en", "target": "zh-Hans" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["data"]["removed"], false, "没有模型时应报告 removed=false 而非报错");
}

#[tokio::test]
async fn uninstall_unknown_pair_is_not_found() {
    let state = common::state("translate-uninstall-unknown").await;
    let (status, body) = common::send_request(
        state,
        Method::POST,
        "/translate/uninstall",
        Some(json!({ "source": "en", "target": "xx" })),
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND, "body={body}");
}

#[tokio::test]
async fn status_reports_effective_source_order() {
    let state = common::state("translate-source-status").await;
    let (status, body) = common::send_request(state, Method::GET, "/translate/status", None).await;

    assert_eq!(status, StatusCode::OK, "body={body}");
    let source = &body["data"]["source"];
    // 全新数据根：没有镜像配置，默认走 Gitee → GitHub 双源。
    assert_eq!(source["mirrorBase"], serde_json::Value::Null);
    assert_eq!(source["allowDefaultFallback"], true);
    assert_eq!(source["order"], json!(["gitee", "github"]));
}

#[tokio::test]
async fn setting_a_mirror_puts_it_first_in_order() {
    let state = common::state("translate-source-set").await;
    let (status, body) = common::send_request(
        state.clone(),
        Method::POST,
        "/translate/source",
        Some(json!({
            "mirrorBase": "https://models.example.com/adlo",
            "allowDefaultFallback": true
        })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["data"]["mirrorBase"], "https://models.example.com/adlo");
    assert_eq!(body["data"]["order"], json!(["mirror", "gitee", "github"]));

    // 再次读 status，应反映同一配置（持久化已生效）。
    let (_, status_body) =
        common::send_request(state, Method::GET, "/translate/status", None).await;
    assert_eq!(status_body["data"]["source"]["order"], json!(["mirror", "gitee", "github"]));
}

#[tokio::test]
async fn mirror_without_fallback_is_the_only_source() {
    let state = common::state("translate-source-mirror-only").await;
    let (status, body) = common::send_request(
        state,
        Method::POST,
        "/translate/source",
        Some(json!({
            "mirrorBase": "https://models.example.com/adlo",
            "allowDefaultFallback": false
        })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["data"]["order"], json!(["mirror"]));
}

#[tokio::test]
async fn rejects_non_http_mirror() {
    let state = common::state("translate-source-bad").await;
    let (status, body) = common::send_request(
        state,
        Method::POST,
        "/translate/source",
        Some(json!({ "mirrorBase": "ftp://x/y", "allowDefaultFallback": true })),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "body={body}");
    assert_eq!(body["error"]["code"], "INVALID_INPUT");
}

#[tokio::test]
async fn clearing_the_mirror_returns_to_default_sources() {
    let state = common::state("translate-source-clear").await;
    let (_, first) = common::send_request(
        state.clone(),
        Method::POST,
        "/translate/source",
        Some(json!({ "mirrorBase": "https://m.example.com", "allowDefaultFallback": true })),
    )
    .await;
    assert_eq!(first["data"]["order"], json!(["mirror", "gitee", "github"]));

    let (status, cleared) = common::send_request(
        state,
        Method::POST,
        "/translate/source",
        Some(json!({ "mirrorBase": "", "allowDefaultFallback": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body={cleared}");
    assert_eq!(cleared["data"]["mirrorBase"], serde_json::Value::Null);
    assert_eq!(cleared["data"]["order"], json!(["gitee", "github"]));
}

#[tokio::test]
async fn purge_cleans_model_directory_and_is_idempotent() {
    let state = common::state("translate-purge").await;
    let root = state.data_dir.join("translation-models");
    std::fs::create_dir_all(root.join("en-zh-Hans")).expect("建目录");
    std::fs::write(root.join("en-zh-Hans").join("model.bin"), vec![0u8; 1024]).expect("写文件");

    let (status, body) = common::send_request(
        state.clone(),
        Method::POST,
        "/translate/purge",
        Some(json!({ "pluginId": "adlo.builtin.translate" })),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["data"]["removedPacks"], 1);
    assert!(body["data"]["removedBytes"].as_u64().unwrap() >= 1024);
    assert!(!root.exists(), "模型目录应被删除");

    // 再清一次：目录已不在，仍应成功且计数为 0（幂等）。
    let (status, again) = common::send_request(
        state,
        Method::POST,
        "/translate/purge",
        Some(json!({ "pluginId": "adlo.builtin.translate" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body={again}");
    assert_eq!(again["data"]["removedPacks"], 0);
}
