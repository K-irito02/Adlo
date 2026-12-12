mod common;

use axum::http::{Method, StatusCode};
use common::{open_workspace_via_api, send_post, send_request, state};
use serde_json::{Map, Value, json};

fn state_payload(workspace_id: &str) -> Value {
    let mut workspaces = Map::new();
    workspaces.insert(
        workspace_id.to_string(),
        json!({ "colorSlots": { "main": 5 }, "labelOrder": ["main"] }),
    );
    json!({ "workspaces": workspaces })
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

    let (status, body) =
        send_post(st.clone(), "/workspace/git-vis/branch-label-state", Some(payload)).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");

    let (status, body) =
        send_request(st.clone(), Method::GET, "/workspace/git-vis/branch-label-state", None).await;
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
    send_post(st.clone(), "/workspace/git-vis/branch-label-state", Some(payload)).await;

    let (status, body) =
        send_post(st.clone(), "/sidebar/remove", Some(json!({ "workspaceId": ws }))).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");

    let (_, body) =
        send_request(st, Method::GET, "/workspace/git-vis/branch-label-state", None).await;
    assert!(!body["data"]["workspaces"].as_object().unwrap().contains_key(&ws));
}

#[tokio::test]
async fn branch_label_state_rejects_invalid_payload_and_bad_json() {
    let st = state("git-vis-label-state-bad").await;
    let (status, body) = send_post(
        st.clone(),
        "/workspace/git-vis/branch-label-state",
        Some(json!({ "workspaces": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "unexpected: {body}");
    assert_eq!(body["error"]["code"], "INVALID_INPUT");

    st.db.put_state("git_vis_branch_label_state", "{not-json").unwrap();
    let (status, body) =
        send_request(st, Method::GET, "/workspace/git-vis/branch-label-state", None).await;
    assert_eq!(status, StatusCode::OK, "unexpected: {body}");
    assert_eq!(body["data"], json!({ "workspaces": {} }));
}
