//! HTTP transport and environment operations against `adl-server`.

use std::collections::BTreeMap;

use crate::model::{Snapshot, combine_probe};
use crate::workspace::{
    ChangePreview, FileDocument, FileNameHit, GitView, OutlineItem, RecentWorkspace, SearchHit,
    SearchMode, TreeNode, WorkspaceSummary, WorkspaceView,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Probe { initial: bool },
    Install { dep: String },
    Recheck { dep: Option<String> },
    SelectHost { deps: Vec<String> },
    SelectSource { dep: String, mode: String },
    SetCustomPath { dep: String, path: String },
    ResetEnvironment { deps: Vec<String> },
    Uninstall { dep: String },
}

impl Op {
    pub fn busy_label(&self) -> String {
        match self {
            Op::Probe { .. } => "探测环境".to_string(),
            Op::Install { dep } => format!("安装 {dep}"),
            Op::Recheck { dep: Some(dep) } => format!("刷新 {dep}"),
            Op::Recheck { dep: None } => "刷新环境".to_string(),
            Op::SelectHost { deps } => format!("钉定来源 {}", deps.join("/")),
            Op::SelectSource { dep, mode } => format!("切换 {dep} 来源为 {mode}"),
            Op::SetCustomPath { dep, .. } => format!("保存 {dep} 自定义路径"),
            Op::ResetEnvironment { .. } => "恢复环境默认".to_string(),
            Op::Uninstall { dep } => format!("卸载 {dep}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceOp {
    Refresh,
    Open {
        workspace_path: String,
        create: bool,
    },
    Add {
        workspace_path: String,
    },
    Remove {
        workspace_id: String,
    },
    Reorder {
        ordered_ids: Vec<String>,
    },
    LoadDir {
        workspace_path: String,
        relative_path: String,
    },
    OpenFile {
        workspace_path: String,
        relative_path: String,
    },
    Search {
        mode: SearchMode,
        query: String,
        offset: usize,
        limit: usize,
        workspace_path: Option<String>,
        match_case: bool,
    },
    CreateFile {
        workspace_path: String,
        relative_path: String,
    },
    CreateFolder {
        workspace_path: String,
        relative_path: String,
    },
    Rename {
        workspace_path: String,
        relative_path: String,
        new_name: String,
    },
    Delete {
        workspace_path: String,
        relative_path: String,
    },
    SaveFile {
        workspace_path: String,
        relative_path: String,
        content: String,
    },
    ChangePreview {
        workspace_path: String,
        relative_path: String,
    },
    LoadMedia {
        workspace_path: String,
        relative_path: String,
    },
}

impl WorkspaceOp {
    pub fn busy_label(&self) -> &'static str {
        match self {
            Self::Refresh => "刷新工作区",
            Self::Open { .. } => "打开工作区",
            Self::Add { .. } => "添加工作区",
            Self::Remove { .. } => "移出工作区",
            Self::Reorder { .. } => "重排工作区",
            Self::LoadDir { .. } => "读取目录",
            Self::OpenFile { .. } => "读取文件",
            Self::Search { .. } => "检索工作区",
            Self::CreateFile { .. } => "新建文件",
            Self::CreateFolder { .. } => "新建文件夹",
            Self::Rename { .. } => "重命名",
            Self::Delete { .. } => "删除",
            Self::SaveFile { .. } => "保存文件",
            Self::ChangePreview { .. } => "读取变更预览",
            Self::LoadMedia { .. } => "读取媒体文件",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkspaceBundle {
    pub recent: Vec<RecentWorkspace>,
    pub current: Option<WorkspaceSummary>,
    pub trees: BTreeMap<String, Vec<TreeNode>>,
    pub tree_errors: BTreeMap<String, String>,
    pub git: BTreeMap<String, GitView>,
    pub git_errors: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchPageResult {
    Content { hits: Vec<SearchHit>, has_more: bool },
    FileName { hits: Vec<FileNameHit>, has_more: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceUpdate {
    Bundle(Result<WorkspaceBundle, String>),
    Dir {
        workspace_path: String,
        relative_path: String,
        result: Result<Vec<TreeNode>, String>,
    },
    File {
        workspace_path: String,
        relative_path: String,
        result: Result<FileDocument, String>,
        outline: Result<Vec<OutlineItem>, String>,
    },
    Search {
        mode: SearchMode,
        query: String,
        offset: usize,
        workspace_path: Option<String>,
        result: Result<SearchPageResult, String>,
    },
    Saved {
        workspace_path: String,
        relative_path: String,
        result: Result<FileDocument, String>,
    },
    Diff {
        workspace_path: String,
        relative_path: String,
        result: Result<ChangePreview, String>,
    },
    Media {
        workspace_path: String,
        relative_path: String,
        result: Result<(String, Vec<u8>), String>,
    },
    Error(String),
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

    fn select_host(base_url: &str, deps: &[String]) -> Result<Snapshot, String> {
        let client = client()?;
        for dep in deps {
            post_json(
                &client,
                &format!("{base_url}/env/select-source"),
                &serde_json::json!({ "dep": dep, "mode": "host" }),
            )
            .map_err(|error| format!("钉定 {dep} 宿主来源失败：{error}"))?;
        }
        probe_snapshot(base_url)
    }

    fn select_source(base_url: &str, dep: &str, mode: &str) -> Result<Snapshot, String> {
        let client = client()?;
        post_json(
            &client,
            &format!("{base_url}/env/select-source"),
            &serde_json::json!({ "dep": dep, "mode": mode }),
        )
        .map_err(|error| format!("切换 {dep} 来源失败：{error}"))?;
        probe_snapshot(base_url)
    }

    fn set_custom_path(base_url: &str, dep: &str, path: &str) -> Result<Snapshot, String> {
        let client = client()?;
        post_json(
            &client,
            &format!("{base_url}/env/set-custom-path"),
            &serde_json::json!({ "dep": dep, "path": path }),
        )
        .map_err(|error| format!("保存 {dep} 自定义路径失败：{error}"))?;
        probe_snapshot(base_url)
    }

    fn reset_environment(base_url: &str, deps: &[String]) -> Result<Snapshot, String> {
        let client = client()?;
        for dep in deps {
            post_json(
                &client,
                &format!("{base_url}/env/select-source"),
                &serde_json::json!({ "dep": dep, "mode": "auto" }),
            )
            .map_err(|error| format!("重置 {dep} 来源为自动失败：{error}"))?;
            post_json(
                &client,
                &format!("{base_url}/env/set-custom-path"),
                &serde_json::json!({ "dep": dep, "path": "" }),
            )
            .map_err(|error| format!("清空 {dep} 自定义路径失败：{error}"))?;
        }
        probe_snapshot(base_url)
    }

    fn uninstall(base_url: &str, dep: &str) -> Result<Snapshot, String> {
        let client = client()?;
        post_json(
            &client,
            &format!("{base_url}/env/uninstall"),
            &serde_json::json!({ "dep": dep }),
        )
        .map_err(|error| format!("卸载 {dep} 失败：{error}"))?;
        let expect_kind = format!("env-{dep}-uninstall");
        for _ in 0..240 {
            std::thread::sleep(Duration::from_millis(500));
            let env = get_json(&client, &format!("{base_url}/env/status"))?;
            let snapshot = parse_env_status(&env)?;
            if let Some(task) = &snapshot.task {
                if task.kind == expect_kind {
                    if let Some(error) = &task.error {
                        return Err(error.clone());
                    }
                    continue;
                }
                if task.is_running() {
                    continue;
                }
            }
            return probe_snapshot(base_url);
        }
        Err(format!("卸载 {dep} 超时"))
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
            Op::SelectHost { deps } => select_host(base_url, deps),
            Op::SelectSource { dep, mode } => select_source(base_url, dep, mode),
            Op::SetCustomPath { dep, path } => set_custom_path(base_url, dep, path),
            Op::ResetEnvironment { deps } => reset_environment(base_url, deps),
            Op::Uninstall { dep } => uninstall(base_url, dep),
        }
    }

    fn workspace_client() -> Result<reqwest::blocking::Client, String> {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("http client: {e}"))
    }

    fn fetch_bundle(
        client: &reqwest::blocking::Client,
        base_url: &str,
    ) -> Result<WorkspaceBundle, String> {
        use crate::workspace::{
            parse_git_status, parse_recent_workspaces, parse_tree_children, parse_workspace_current,
        };
        let current = get_json(client, &format!("{base_url}/workspace/current"))
            .and_then(|body| parse_workspace_current(&body))?;
        let mut recent =
            post_json(client, &format!("{base_url}/sidebar/list"), &serde_json::json!({}))
                .and_then(|body| parse_recent_workspaces(&body))?;
        if let Some(current) = &current
            && !recent.iter().any(|w| w.visible() && w.path == current.root_path)
        {
            recent.insert(
                0,
                RecentWorkspace {
                    id: current.root_path.clone(),
                    path: current.root_path.clone(),
                    root_path: current.root_path.clone(),
                    name: current.name.clone(),
                    available: true,
                    ..Default::default()
                },
            );
        }
        let mut trees = BTreeMap::new();
        let mut tree_errors = BTreeMap::new();
        let mut git = BTreeMap::new();
        let mut git_errors = BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        let paths: Vec<String> = recent
            .iter()
            .filter(|w| w.visible())
            .map(|w| w.path.clone())
            .filter(|path| seen.insert(path.clone()))
            .collect();
        for path in paths {
            let tree_body = serde_json::json!({ "workspacePath": path, "relativePath": "" });
            match post_json(client, &format!("{base_url}/workspace/tree-children"), &tree_body)
                .and_then(|body| parse_tree_children(&body))
            {
                Ok(children) => {
                    trees.insert(path.clone(), children);
                },
                Err(error) => {
                    tree_errors.insert(path.clone(), error);
                },
            }
            let git_body = serde_json::json!({ "workspacePath": path });
            match post_json(client, &format!("{base_url}/workspace/git/status"), &git_body)
                .and_then(|body| parse_git_status(&body))
            {
                Ok(view) => {
                    git.insert(path.clone(), view);
                },
                Err(error) => {
                    git_errors.insert(path, error);
                },
            }
        }
        Ok(WorkspaceBundle { recent, current, trees, tree_errors, git, git_errors })
    }

    fn encode_query(value: &str) -> String {
        let mut out = String::with_capacity(value.len());
        for byte in value.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                out.push(byte as char);
            } else {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
        out
    }

    fn fetch_media(
        client: &reqwest::blocking::Client,
        base_url: &str,
        workspace_path: &str,
        relative_path: &str,
    ) -> Result<(String, Vec<u8>), String> {
        let url = format!(
            "{base_url}/workspace/media?path={}&workspacePath={}",
            encode_query(relative_path),
            encode_query(workspace_path)
        );
        let response = client.get(&url).send().map_err(|e| format!("请求媒体文件：{e}"))?;
        let status = response.status();
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_string();
        let bytes = response.bytes().map_err(|e| format!("读取媒体文件：{e}"))?;
        if !status.is_success() {
            return Err(format!("媒体文件读取失败：HTTP {}", status.as_u16()));
        }
        Ok((content_type, bytes.to_vec()))
    }

    fn mutation_then_bundle(
        client: &reqwest::blocking::Client,
        base_url: &str,
        url: &str,
        body: &serde_json::Value,
    ) -> WorkspaceUpdate {
        match post_json(client, url, body) {
            Ok(_) => WorkspaceUpdate::Bundle(fetch_bundle(client, base_url)),
            Err(error) => WorkspaceUpdate::Error(error),
        }
    }

    pub fn run_workspace_op(base_url: &str, op: &WorkspaceOp) -> Result<WorkspaceUpdate, String> {
        use crate::workspace::{
            parse_change_preview, parse_file_document, parse_outline, parse_search_content,
            parse_search_file_names, parse_tree_children,
        };
        let client = workspace_client()?;
        let update = match op {
            WorkspaceOp::Refresh => WorkspaceUpdate::Bundle(fetch_bundle(&client, base_url)),
            WorkspaceOp::Open { workspace_path, create } => mutation_then_bundle(
                &client,
                base_url,
                &format!("{base_url}/workspace/open"),
                &serde_json::json!({ "workspacePath": workspace_path, "create": create }),
            ),
            WorkspaceOp::Add { workspace_path } => mutation_then_bundle(
                &client,
                base_url,
                &format!("{base_url}/workspace/add"),
                &serde_json::json!({ "workspacePath": workspace_path }),
            ),
            WorkspaceOp::Remove { workspace_id } => mutation_then_bundle(
                &client,
                base_url,
                &format!("{base_url}/sidebar/remove"),
                &serde_json::json!({ "workspaceId": workspace_id }),
            ),
            WorkspaceOp::Reorder { ordered_ids } => mutation_then_bundle(
                &client,
                base_url,
                &format!("{base_url}/sidebar/reorder"),
                &serde_json::json!({ "orderedIds": ordered_ids }),
            ),
            WorkspaceOp::CreateFile { workspace_path, relative_path } => mutation_then_bundle(
                &client,
                base_url,
                &format!("{base_url}/workspace/file"),
                &serde_json::json!({
                    "relativePath": relative_path,
                    "content": "",
                    "workspacePath": workspace_path,
                }),
            ),
            WorkspaceOp::CreateFolder { workspace_path, relative_path } => mutation_then_bundle(
                &client,
                base_url,
                &format!("{base_url}/workspace/folder"),
                &serde_json::json!({ "relativePath": relative_path, "workspacePath": workspace_path }),
            ),
            WorkspaceOp::Rename { workspace_path, relative_path, new_name } => {
                mutation_then_bundle(
                    &client,
                    base_url,
                    &format!("{base_url}/workspace/rename"),
                    &serde_json::json!({
                        "relativePath": relative_path,
                        "newName": new_name,
                        "workspacePath": workspace_path,
                    }),
                )
            },
            WorkspaceOp::Delete { workspace_path, relative_path } => mutation_then_bundle(
                &client,
                base_url,
                &format!("{base_url}/workspace/delete"),
                &serde_json::json!({ "relativePath": relative_path, "workspacePath": workspace_path }),
            ),
            WorkspaceOp::LoadDir { workspace_path, relative_path } => {
                let body = serde_json::json!({
                    "workspacePath": workspace_path,
                    "relativePath": relative_path,
                });
                let result =
                    post_json(&client, &format!("{base_url}/workspace/tree-children"), &body)
                        .and_then(|body| parse_tree_children(&body));
                WorkspaceUpdate::Dir {
                    workspace_path: workspace_path.clone(),
                    relative_path: relative_path.clone(),
                    result,
                }
            },
            WorkspaceOp::OpenFile { workspace_path, relative_path } => {
                let body = serde_json::json!({
                    "relativePath": relative_path,
                    "workspacePath": workspace_path,
                });
                let result = post_json(&client, &format!("{base_url}/workspace/read"), &body)
                    .and_then(|body| parse_file_document(&body));
                let outline = post_json(&client, &format!("{base_url}/workspace/outline"), &body)
                    .and_then(|body| parse_outline(&body));
                WorkspaceUpdate::File {
                    workspace_path: workspace_path.clone(),
                    relative_path: relative_path.clone(),
                    result,
                    outline,
                }
            },
            WorkspaceOp::SaveFile { workspace_path, relative_path, content } => {
                let body = serde_json::json!({
                    "relativePath": relative_path,
                    "content": content,
                    "workspacePath": workspace_path,
                });
                let result =
                    post_json(&client, &format!("{base_url}/workspace/update-file"), &body)
                        .and_then(|body| parse_file_document(&body));
                WorkspaceUpdate::Saved {
                    workspace_path: workspace_path.clone(),
                    relative_path: relative_path.clone(),
                    result,
                }
            },
            WorkspaceOp::ChangePreview { workspace_path, relative_path } => {
                let body = serde_json::json!({
                    "relativePath": relative_path,
                    "workspacePath": workspace_path,
                });
                let result =
                    post_json(&client, &format!("{base_url}/workspace/change-preview"), &body)
                        .and_then(|body| parse_change_preview(&body));
                WorkspaceUpdate::Diff {
                    workspace_path: workspace_path.clone(),
                    relative_path: relative_path.clone(),
                    result,
                }
            },
            WorkspaceOp::LoadMedia { workspace_path, relative_path } => {
                let result = fetch_media(&client, base_url, workspace_path, relative_path);
                WorkspaceUpdate::Media {
                    workspace_path: workspace_path.clone(),
                    relative_path: relative_path.clone(),
                    result,
                }
            },
            WorkspaceOp::Search { mode, query, offset, limit, workspace_path, match_case } => {
                let mut body = serde_json::json!({
                    "query": query,
                    "offset": offset,
                    "limit": limit,
                    "excludedPaths": [],
                    "useGitignore": true,
                });
                if let Some(path) = workspace_path {
                    body["workspacePath"] = serde_json::Value::String(path.clone());
                }
                let result = match mode {
                    SearchMode::Content => {
                        post_json(&client, &format!("{base_url}/workspace/search"), &body)
                            .and_then(|body| parse_search_content(&body))
                            .map(|(hits, has_more)| SearchPageResult::Content { hits, has_more })
                    },
                    SearchMode::FileName => {
                        body["matchCase"] = serde_json::Value::Bool(*match_case);
                        post_json(
                            &client,
                            &format!("{base_url}/workspace/search-file-names"),
                            &body,
                        )
                        .and_then(|body| parse_search_file_names(&body))
                        .map(|(hits, has_more)| SearchPageResult::FileName { hits, has_more })
                    },
                };
                WorkspaceUpdate::Search {
                    mode: *mode,
                    query: query.clone(),
                    offset: *offset,
                    workspace_path: workspace_path.clone(),
                    result,
                }
            },
        };
        Ok(update)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::run_op;
#[cfg(not(target_arch = "wasm32"))]
pub use native::run_workspace_op;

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

#[cfg(target_arch = "wasm32")]
pub async fn wasm_workspace_op(_base_url: &str, _op: &WorkspaceOp) -> WorkspaceUpdate {
    WorkspaceUpdate::Error("浏览器模式暂不支持工作区操作，请在桌面端执行".to_string())
}
