mod common;

use axum::http::{Method, StatusCode};
use common::{open_workspace_via_api, send_post, send_request, state};
use serde_json::{Map, Value, json};

const STATE_KEY: &str = "git_vis_branch_label_state";
const BRANCH_LABEL_STATE_ROUTE: &str = "/workspace/git-vis/branch-label-state";

fn state_payload(workspace_id: &str) -> Value {
    let mut workspaces = Map::new();
    workspaces.insert(
        workspace_id.to_string(),
        json!({ "colorSlots": { "main": 5 }, "labelOrder": ["main"] }),
    );
    json!({ "workspaces": workspaces })
}

/// Reads persisted state directly. Asserting through GET would hide whether the
/// write/delete path pruned a bucket, because the GET handler prunes on read.
fn stored_workspaces(st: &adl_server::ServerState) -> Map<String, Value> {
    let Some(raw) = st.db.get_state(STATE_KEY).expect("read branch label state") else {
        return Map::new();
    };
    let value: Value = serde_json::from_str(&raw).expect("branch label state JSON");
    value["workspaces"].as_object().cloned().unwrap_or_default()
}

#[tokio::test]
async fn branch_label_state_round_trips_and_prunes_ghost_workspace() {
    let st = state("git-vis-label-state").await;
    let ws = open_workspace_via_api(st.clone(), "git-vis-label-state-ws").await;

    let mut workspaces = state_payload(&ws)["workspaces"].as_object().unwrap().clone();
    workspaces.insert(
        "ghost-ws".to_string(),
        json!({ "colorSlots": { "main": 7 }, "labelOrder": ["main"] }),
    );
    let payload = json!({ "workspaces": workspaces });

    let (status, body) = send_post(st.clone(), BRANCH_LABEL_STATE_ROUTE, Some(payload)).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");

    // 写入路径自己剪枝：不依赖随后的 GET 兜底。
    let stored = stored_workspaces(&st);
    assert!(stored.contains_key(&ws));
    assert!(!stored.contains_key("ghost-ws"));

    let (status, body) =
        send_request(st.clone(), Method::GET, BRANCH_LABEL_STATE_ROUTE, None).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");
    let workspaces = body["data"]["workspaces"].as_object().unwrap();
    assert!(workspaces.contains_key(&ws));
    assert!(!workspaces.contains_key("ghost-ws"));
}

#[tokio::test]
async fn removing_workspace_from_sidebar_deletes_its_branch_label_state() {
    let st = state("git-vis-label-state-remove").await;
    let ws = open_workspace_via_api(st.clone(), "git-vis-label-state-rm").await;

    let payload = state_payload(&ws);
    send_post(st.clone(), BRANCH_LABEL_STATE_ROUTE, Some(payload)).await;

    let (status, body) =
        send_post(st.clone(), "/sidebar/remove", Some(json!({ "workspaceId": ws }))).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");

    // 删除即清：直接查库，不靠 GET 的读取剪枝。
    assert!(!stored_workspaces(&st).contains_key(&ws));

    let (_, body) = send_request(st, Method::GET, BRANCH_LABEL_STATE_ROUTE, None).await;
    assert!(!body["data"]["workspaces"].as_object().unwrap().contains_key(&ws));
}

#[tokio::test]
async fn branch_label_state_prunes_ghost_workspace_on_read() {
    // 读取路径的剪枝：直接预置 ghost（不经 POST 的写入剪枝），GET 必须清掉并写回。
    let st = state("git-vis-label-state-read-prune").await;
    let ws = open_workspace_via_api(st.clone(), "git-vis-label-state-read-ws").await;

    let mut workspaces = state_payload(&ws)["workspaces"].as_object().unwrap().clone();
    workspaces.insert(
        "ghost-ws".to_string(),
        json!({ "colorSlots": { "main": 7 }, "labelOrder": ["main"] }),
    );
    st.db.put_state(STATE_KEY, &json!({ "workspaces": workspaces }).to_string()).unwrap();

    let (status, body) =
        send_request(st.clone(), Method::GET, BRANCH_LABEL_STATE_ROUTE, None).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");
    let returned = body["data"]["workspaces"].as_object().unwrap();
    assert!(returned.contains_key(&ws));
    assert!(!returned.contains_key("ghost-ws"));
    assert!(!stored_workspaces(&st).contains_key("ghost-ws"));
}

#[tokio::test]
async fn branch_label_state_skips_pruning_when_workspace_table_is_empty() {
    // 构造期（尚无任何工作区）的空表不代表用户删光了工作区，不能把状态清空。
    let st = state("git-vis-label-state-empty").await;

    let payload = state_payload("ghost-ws");
    let (status, body) = send_post(st.clone(), BRANCH_LABEL_STATE_ROUTE, Some(payload)).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");

    assert!(stored_workspaces(&st).contains_key("ghost-ws"));
}

#[tokio::test]
async fn branch_label_state_rejects_invalid_payload_and_bad_json() {
    let st = state("git-vis-label-state-bad").await;
    let (status, body) =
        send_post(st.clone(), BRANCH_LABEL_STATE_ROUTE, Some(json!({ "workspaces": [] }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "unexpected: {body}");
    assert_eq!(body["error"]["code"], "INVALID_INPUT");

    st.db.put_state(STATE_KEY, "{not-json").unwrap();
    let (status, body) = send_request(st, Method::GET, BRANCH_LABEL_STATE_ROUTE, None).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");
    assert_eq!(body["data"], json!({ "workspaces": {} }));
}
