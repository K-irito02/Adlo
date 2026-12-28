//! HTTP transport and environment operations against `adl-server`.

use crate::model::{Snapshot, combine_probe};
use crate::workspace::WorkspaceView;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Probe { initial: bool },
    Install { dep: String },
    Recheck { dep: Option<String> },
    SelectHost { deps: Vec<String> },
}

impl Op {
    pub fn busy_label(&self) -> String {
        match self {
            Op::Probe { .. } => "探测环境".to_string(),
            Op::Install { dep } => format!("安装 {dep}"),
            Op::Recheck { dep: Some(dep) } => format!("刷新 {dep}"),
            Op::Recheck { dep: None } => "刷新环境".to_string(),
            Op::SelectHost { deps } => format!("钉定来源 {}", deps.join("/")),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::time::Duration;

    use super::*;
    use crate::model::{combine_recheck, parse_env_status};

    fn client() -> Result<reqwest::blocking::Client, String> {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(|e| format!("http client: {e}"))
    }

    fn ipc_error(body: &str) -> Option<String> {
        let value: serde_json::Value = serde_json::from_str(body).ok()?;
        let code = value.pointer("/error/code").and_then(|v| v.as_str()).unwrap_or("ERROR");
        let message = value.pointer("/error/message").and_then(|v| v.as_str())?;
        Some(format!("{code}: {message}"))
    }

    fn get_json(client: &reqwest::blocking::Client, url: &str) -> Result<String, String> {
        let response = client.get(url).send().map_err(|e| format!("请求 {url}: {e}"))?;
        let status = response.status();
        let body = response.text().map_err(|e| format!("读取 {url}: {e}"))?;
        if !status.is_success() {
            return Err(
                ipc_error(&body).unwrap_or_else(|| format!("{url} -> HTTP {}", status.as_u16()))
            );
        }
        Ok(body)
    }

    fn post_json(
        client: &reqwest::blocking::Client,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<String, String> {
        let response = client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .map_err(|e| format!("请求 {url}: {e}"))?;
        let status = response.status();
        let text = response.text().map_err(|e| format!("读取 {url}: {e}"))?;
        if !status.is_success() {
            return Err(
                ipc_error(&text).unwrap_or_else(|| format!("{url} -> HTTP {}", status.as_u16()))
            );
        }
        Ok(text)
    }

    fn fetch_workspace(client: &reqwest::blocking::Client, base_url: &str) -> WorkspaceView {
        use crate::workspace::{
            parse_git_status, parse_workspace_current, parse_workspace_tree, workspace_from_parts,
        };
        let summary = match get_json(client, &format!("{base_url}/workspace/current"))
            .and_then(|body| parse_workspace_current(&body))
        {
            Ok(summary) => summary,
            Err(error) => {
                return WorkspaceView {
                    note: format!("工作区加载失败：{error}"),
                    ..WorkspaceView::default()
                };
            },
        };
        let Some(summary) = summary else {
            return workspace_from_parts(None, Ok(Vec::new()), Ok(Default::default()));
        };
        let tree = post_json(client, &format!("{base_url}/workspace/tree"), &serde_json::json!({}))
            .and_then(|body| parse_workspace_tree(&body));
        let git =
            post_json(client, &format!("{base_url}/workspace/git/status"), &serde_json::json!({}))
                .and_then(|body| parse_git_status(&body));
        workspace_from_parts(Some(summary), tree, git)
    }

    pub fn probe_snapshot(base_url: &str) -> Result<Snapshot, String> {
        let client = client()?;
        let health = get_json(&client, &format!("{base_url}/health"))?;
        let env = get_json(&client, &format!("{base_url}/env/status"))?;
        let dsh =
            post_json(&client, &format!("{base_url}/dsh/source-status"), &serde_json::json!({}))
                .unwrap_or_else(|_| r#"{"ok":false}"#.to_string());
        let opencode = post_json(
            &client,
            &format!("{base_url}/opencode/source-status"),
            &serde_json::json!({}),
        )
        .unwrap_or_else(|_| r#"{"ok":false}"#.to_string());
        let mut snapshot = combine_probe(&health, &env, &dsh, &opencode)?;
        snapshot.workspace = fetch_workspace(&client, base_url);
        Ok(snapshot)
    }

    fn recheck(
        base_url: &str,
        dep: Option<&str>,
        previous: Option<&Snapshot>,
    ) -> Result<Snapshot, String> {
        let client = client()?;
        let body = match dep {
            Some(dep) => serde_json::json!({ "deps": [dep] }),
            None => serde_json::json!({}),
        };
        let env = post_json(&client, &format!("{base_url}/env/recheck"), &body)?;
        let health = get_json(&client, &format!("{base_url}/health"))?;
        match previous {
            Some(previous) => combine_recheck(&health, &env, previous),
            None => {
                let mut snapshot = parse_env_status(&env)?;
                snapshot.health_port = crate::model::parse_health(&health)?;
                Ok(snapshot)
            },
        }
    }

    fn carry_harness_fields(mut snapshot: Snapshot, previous: Option<&Snapshot>) -> Snapshot {
        if let Some(previous) = previous {
            snapshot.dsh_ready = previous.dsh_ready;
            snapshot.dsh_note = previous.dsh_note.clone();
            snapshot.opencode_ready = previous.opencode_ready;
            snapshot.opencode_note = previous.opencode_note.clone();
            snapshot.workspace = previous.workspace.clone();
        }
        snapshot
    }

    fn install(base_url: &str, dep: &str, previous: Option<&Snapshot>) -> Result<Snapshot, String> {
        let client = client()?;
        post_json(&client, &format!("{base_url}/env/install"), &serde_json::json!({ "dep": dep }))?;
        let expect_kind = format!("env-{dep}-install");
        let mut empty_polls = 0u32;
        for _ in 0..600 {
            std::thread::sleep(Duration::from_millis(500));
            let env = get_json(&client, &format!("{base_url}/env/status"))?;
            let snapshot = parse_env_status(&env)?;
            if let Some(task) = &snapshot.task {
                if task.kind == expect_kind {
                    if let Some(error) = &task.error {
                        return Err(error.clone());
                    }
                    empty_polls = 0;
                    continue;
                }
                if task.is_running() {
                    empty_polls = 0;
                    continue;
                }
            }
            let section = snapshot.dep(dep);
            if section.is_host_ready() || (dep == "bash" && section.effective == "host") {
                return Ok(carry_harness_fields(snapshot, previous));
            }
            empty_polls += 1;
            if empty_polls >= 4 {
                return Err(format!("安装 {dep} 未就绪"));
            }
        }
        Err(format!("安装 {dep} 超时"))
    }

    fn select_host(
        base_url: &str,
        deps: &[String],
        previous: Option<&Snapshot>,
    ) -> Result<Snapshot, String> {
        let client = client()?;
        for dep in deps {
            post_json(
                &client,
                &format!("{base_url}/env/select-source"),
                &serde_json::json!({ "dep": dep, "mode": "host" }),
            )
            .map_err(|error| format!("钉定 {dep} 宿主来源失败：{error}"))?;
        }
        let _ = previous;
        probe_snapshot(base_url)
    }

    pub fn run_op(
        base_url: &str,
        op: &Op,
        previous: Option<&Snapshot>,
    ) -> Result<Snapshot, String> {
        match op {
            Op::Probe { .. } => probe_snapshot(base_url),
            Op::Recheck { dep } => recheck(base_url, dep.as_deref(), previous),
            Op::Install { dep } => install(base_url, dep, previous),
            Op::SelectHost { deps } => select_host(base_url, deps, previous),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::run_op;

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;

    async fn fetch_json(method: &str, url: &str, body: Option<&str>) -> Result<String, String> {
        use js_sys::futures::JsFuture;
        use wasm_bindgen::JsCast;

        let window = web_sys::window().ok_or_else(|| "no browser window".to_string())?;
        let headers = web_sys::Headers::new().map_err(|e| format!("headers: {e:?}"))?;
        headers.set("Accept", "application/json").map_err(|e| format!("headers: {e:?}"))?;
        let init = web_sys::RequestInit::new();
        init.set_method(method);
        init.set_headers_headers(&headers);
        if let Some(body) = body {
            headers
                .set("Content-Type", "application/json")
                .map_err(|e| format!("headers: {e:?}"))?;
            init.set_body(&wasm_bindgen::JsValue::from_str(body));
        }
        let promise = window.fetch_with_str_and_init(url, &init);
        let response: web_sys::Response = JsFuture::from(promise)
            .await
            .map_err(|e| format!("请求 {url}: {e:?}"))?
            .dyn_into()
            .map_err(|_| "unexpected fetch response".to_string())?;
        let text = JsFuture::from(response.text().map_err(|e| format!("读取 {url}: {e:?}"))?)
            .await
            .map_err(|e| format!("读取 {url}: {e:?}"))?;
        let text = text.as_string().ok_or_else(|| "non-string response body".to_string())?;
        if !response.ok() {
            return Err(format!("{url} -> HTTP {}: {}", response.status(), text.trim()));
        }
        Ok(text)
    }

    async fn fetch_workspace(base_url: &str) -> WorkspaceView {
        use crate::workspace::{
            parse_git_status, parse_workspace_current, parse_workspace_tree, workspace_from_parts,
        };
        let summary = match fetch_json("GET", &format!("{base_url}/workspace/current"), None)
            .await
            .and_then(|body| parse_workspace_current(&body))
        {
            Ok(summary) => summary,
            Err(error) => {
                return WorkspaceView {
                    note: format!("工作区加载失败：{error}"),
                    ..WorkspaceView::default()
                };
            },
        };
        let Some(summary) = summary else {
            return workspace_from_parts(None, Ok(Vec::new()), Ok(Default::default()));
        };
        let tree = fetch_json("POST", &format!("{base_url}/workspace/tree"), Some("{}"))
            .await
            .and_then(|body| parse_workspace_tree(&body));
        let git = fetch_json("POST", &format!("{base_url}/workspace/git/status"), Some("{}"))
            .await
            .and_then(|body| parse_git_status(&body));
        workspace_from_parts(Some(summary), tree, git)
    }

    pub async fn probe_snapshot(base_url: &str) -> Result<Snapshot, String> {
        let health = fetch_json("GET", &format!("{base_url}/health"), None).await?;
        let env = fetch_json("GET", &format!("{base_url}/env/status"), None).await?;
        let dsh = fetch_json("POST", &format!("{base_url}/dsh/source-status"), Some("{}"))
            .await
            .unwrap_or_else(|_| r#"{"ok":false}"#.to_string());
        let opencode =
            fetch_json("POST", &format!("{base_url}/opencode/source-status"), Some("{}"))
                .await
                .unwrap_or_else(|_| r#"{"ok":false}"#.to_string());
        let mut snapshot = combine_probe(&health, &env, &dsh, &opencode)?;
        snapshot.workspace = fetch_workspace(base_url).await;
        Ok(snapshot)
    }

    pub async fn recheck(base_url: &str, dep: Option<&str>) -> Result<Snapshot, String> {
        let body = match dep {
            Some(dep) => serde_json::json!({ "deps": [dep] }).to_string(),
            None => "{}".to_string(),
        };
        let _ = fetch_json("POST", &format!("{base_url}/env/recheck"), Some(&body)).await?;
        probe_snapshot(base_url).await
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm::{probe_snapshot as wasm_probe_snapshot, recheck as wasm_recheck};
