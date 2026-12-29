#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
//! Patch review domain (Slice 3): patch set model, parsers and native
//! transport for `/patch/*` routes (get / hunk-decision / apply / rollback).

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatchHunkView {
    pub id: String,
    pub preview: String,
    pub before_text: String,
    pub after_text: String,
    pub decision: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilePatchView {
    pub relative_path: String,
    pub hunks: Vec<PatchHunkView>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatchSetView {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub status: String,
    pub files: Vec<FilePatchView>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatchOp {
    Get { id: String },
    Decide { patch_set_id: String, hunk_id: String, decision: String },
    Apply { id: String },
    Rollback { id: String },
}

impl PatchOp {
    pub fn busy_label(&self) -> &'static str {
        match self {
            Self::Get { .. } => "读取补丁集",
            Self::Decide { .. } => "更新 hunk 决策",
            Self::Apply { .. } => "应用补丁集",
            Self::Rollback { .. } => "回滚补丁集",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatchUpdate {
    pub view: Option<PatchSetView>,
    pub note: Option<String>,
    pub error: Option<String>,
}

fn ipc_data(body: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(body).map_err(|e| format!("解析响应失败：{e}"))?;
    if value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        let message =
            value.pointer("/error/message").and_then(|v| v.as_str()).unwrap_or("请求失败");
        return Err(message.to_string());
    }
    Ok(value.get("data").cloned().unwrap_or(Value::Null))
}

pub fn parse_patch_set_value(data: &Value) -> Option<PatchSetView> {
    if data.is_null() {
        return None;
    }
    let files = data
        .get("filePatches")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|file| FilePatchView {
                    relative_path: file
                        .get("relativePath")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    hunks: file
                        .get("hunks")
                        .and_then(|v| v.as_array())
                        .map(|items| {
                            items
                                .iter()
                                .map(|hunk| PatchHunkView {
                                    id: hunk
                                        .get("id")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    preview: hunk
                                        .get("preview")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    before_text: hunk
                                        .get("beforeText")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    after_text: hunk
                                        .get("afterText")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    decision: hunk
                                        .get("decision")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("pending")
                                        .to_string(),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();
    Some(PatchSetView {
        id: data.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        title: data.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        summary: data.get("summary").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        status: data.get("status").and_then(|v| v.as_str()).unwrap_or("draft").to_string(),
        files,
    })
}

pub fn parse_patch_set(body: &str) -> Result<Option<PatchSetView>, String> {
    let data = ipc_data(body)?;
    Ok(parse_patch_set_value(&data))
}

pub fn parse_apply_result(body: &str) -> Result<PatchSetView, String> {
    let data = ipc_data(body)?;
    let patch_set = data.get("patchSet").cloned().unwrap_or(data);
    parse_patch_set_value(&patch_set).ok_or_else(|| "响应缺少 patchSet".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::time::Duration;

    use super::*;

    fn client() -> Result<reqwest::blocking::Client, String> {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("http client: {e}"))
    }

    fn get(client: &reqwest::blocking::Client, url: &str) -> Result<String, String> {
        let response = client.get(url).send().map_err(|e| format!("请求 {url}: {e}"))?;
        let status = response.status();
        let text = response.text().map_err(|e| format!("读取 {url}: {e}"))?;
        if !status.is_success() {
            return Err(format!("{url} -> HTTP {}", status.as_u16()));
        }
        Ok(text)
    }

    fn post(client: &reqwest::blocking::Client, url: &str, body: &Value) -> Result<String, String> {
        let response = client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .map_err(|e| format!("请求 {url}: {e}"))?;
        let status = response.status();
        let text = response.text().map_err(|e| format!("读取 {url}: {e}"))?;
        if !status.is_success() {
            return Err(format!("{url} -> HTTP {}", status.as_u16()));
        }
        Ok(text)
    }

    pub fn run(base_url: &str, op: &PatchOp) -> PatchUpdate {
        let client = match client() {
            Ok(client) => client,
            Err(error) => return PatchUpdate { error: Some(error), ..Default::default() },
        };
        match op {
            PatchOp::Get { id } => match get(&client, &format!("{base_url}/patch/{id}")) {
                Ok(body) => match parse_patch_set(&body) {
                    Ok(view) => PatchUpdate {
                        note: if view.is_none() {
                            Some("未找到该补丁集".to_string())
                        } else {
                            None
                        },
                        view,
                        error: None,
                    },
                    Err(error) => PatchUpdate { error: Some(error), ..Default::default() },
                },
                Err(error) => PatchUpdate { error: Some(error), ..Default::default() },
            },
            PatchOp::Decide { patch_set_id, hunk_id, decision } => {
                let sent = post(
                    &client,
                    &format!("{base_url}/patch/hunk-decision"),
                    &serde_json::json!({
                        "patchSetId": patch_set_id,
                        "hunkId": hunk_id,
                        "decision": decision,
                    }),
                );
                match sent.and_then(|body| parse_patch_set(&body)) {
                    Ok(view) => PatchUpdate { view, ..Default::default() },
                    Err(error) => PatchUpdate { error: Some(error), ..Default::default() },
                }
            },
            PatchOp::Apply { id } => {
                let sent = post(
                    &client,
                    &format!("{base_url}/patch/apply"),
                    &serde_json::json!({ "patchSetId": id }),
                );
                match sent.and_then(|body| parse_apply_result(&body)) {
                    Ok(view) => PatchUpdate {
                        note: Some(format!("已应用（{}）", view.status)),
                        view: Some(view),
                        error: None,
                    },
                    Err(error) => PatchUpdate { error: Some(error), ..Default::default() },
                }
            },
            PatchOp::Rollback { id } => {
                let sent = post(
                    &client,
                    &format!("{base_url}/patch/rollback"),
                    &serde_json::json!({ "patchSetId": id }),
                );
                match sent.and_then(|body| parse_patch_set(&body)) {
                    Ok(view) => {
                        PatchUpdate { note: Some("已回滚".to_string()), view, error: None }
                    },
                    Err(error) => PatchUpdate { error: Some(error), ..Default::default() },
                }
            },
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::run;

#[cfg(target_arch = "wasm32")]
pub fn run(_base_url: &str, _op: &PatchOp) -> PatchUpdate {
    PatchUpdate {
        error: Some("浏览器模式暂不支持补丁审查，请在桌面端执行".to_string()),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_set_parses_files_and_hunks() {
        let body = r#"{"ok":true,"data":{
            "id":"ps1","title":"Fix bug","summary":"2 files","status":"ready",
            "filePatches":[{
                "relativePath":"src/a.rs",
                "hunks":[{"id":"h1","preview":"@@ -1 +1 @@","beforeText":"old","afterText":"new","decision":"pending"}]
            }]
        }}"#;
        let view = parse_patch_set(body).unwrap().expect("set");
        assert_eq!(view.id, "ps1");
        assert_eq!(view.status, "ready");
        assert_eq!(view.files[0].relative_path, "src/a.rs");
        assert_eq!(view.files[0].hunks[0].decision, "pending");
        assert_eq!(parse_patch_set(r#"{"ok":true,"data":null}"#).unwrap(), None);
        assert!(parse_patch_set(r#"{"ok":false,"error":{"message":"nope"}}"#).is_err());
    }

    #[test]
    fn apply_result_parses_nested_patch_set() {
        let body = r#"{"ok":true,"data":{
            "patchSet":{"id":"ps1","title":"Fix","summary":"","status":"applied","filePatches":[]},
            "repairPatchSet":null,"rolledBack":false
        }}"#;
        let view = parse_apply_result(body).unwrap();
        assert_eq!(view.status, "applied");
    }
}
