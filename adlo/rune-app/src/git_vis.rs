#![cfg_attr(target_arch = "wasm32", allow(dead_code))]
//! Git visualization domain (Slice 7): models, parsers and native transport for
//! `/workspace/git-vis/*` charts (commit stats, branch graph, code evolution,
//! contributor modules, file hotspots, first commit year).

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitRowView {
    pub short_hash: String,
    pub author: String,
    pub date: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DailyCommitView {
    pub date: String,
    pub count: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BranchNodeView {
    pub short_hash: String,
    pub branch: String,
    pub refs: Vec<String>,
    pub date: String,
    pub author: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodeEvolutionDayView {
    pub date: String,
    pub additions: i32,
    pub deletions: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModuleEntryView {
    pub module: String,
    pub count: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContributorModuleView {
    pub author: String,
    pub modules: Vec<ModuleEntryView>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HotspotFileView {
    pub path: String,
    pub change_count: i32,
    pub additions: i32,
    pub deletions: i32,
    pub last_modified: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitVisBundle {
    pub commits: Vec<CommitRowView>,
    pub daily_commits: Vec<DailyCommitView>,
    pub contributor_count: usize,
    pub branch_nodes: Vec<BranchNodeView>,
    pub branches: Vec<String>,
    pub edges: usize,
    pub evolution_days: Vec<CodeEvolutionDayView>,
    pub contributor_modules: Vec<ContributorModuleView>,
    pub hotspots: Vec<HotspotFileView>,
    pub first_year: Option<i64>,
    pub errors: Vec<String>,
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

fn str_at(value: &Value, key: &str) -> String {
    value.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn i32_at(value: &Value, key: &str) -> i32 {
    value.get(key).and_then(|v| v.as_i64()).unwrap_or(0) as i32
}

pub fn parse_commit_stats(
    body: &str,
) -> Result<(Vec<CommitRowView>, Vec<DailyCommitView>, usize), String> {
    let data = ipc_data(body)?;
    let commits = data
        .get("commits")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|row| CommitRowView {
                    short_hash: str_at(row, "shortHash"),
                    author: str_at(row, "author"),
                    date: str_at(row, "date"),
                    message: str_at(row, "message"),
                })
                .collect()
        })
        .unwrap_or_default();
    let daily_commits = data
        .get("dailyCommits")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|row| DailyCommitView {
                    date: str_at(row, "date"),
                    count: i32_at(row, "count"),
                })
                .collect()
        })
        .unwrap_or_default();
    let contributor_count = data
        .get("contributorActivity")
        .and_then(|v| v.as_array())
        .map(|list| list.len())
        .unwrap_or(0);
    Ok((commits, daily_commits, contributor_count))
}

pub fn parse_branch_graph(body: &str) -> Result<(Vec<BranchNodeView>, Vec<String>, usize), String> {
    let data = ipc_data(body)?;
    let nodes = data
        .get("nodes")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|node| BranchNodeView {
                    short_hash: str_at(node, "shortHash"),
                    branch: str_at(node, "branch"),
                    refs: node
                        .get("refs")
                        .and_then(|v| v.as_array())
                        .map(|items| {
                            items.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()
                        })
                        .unwrap_or_default(),
                    date: str_at(node, "date"),
                    author: str_at(node, "author"),
                    message: str_at(node, "message"),
                })
                .collect()
        })
        .unwrap_or_default();
    let branches = data
        .get("branches")
        .and_then(|v| v.as_array())
        .map(|list| list.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let edges = data.get("edges").and_then(|v| v.as_array()).map(|v| v.len()).unwrap_or(0);
    Ok((nodes, branches, edges))
}

pub fn parse_code_evolution(body: &str) -> Result<Vec<CodeEvolutionDayView>, String> {
    let data = ipc_data(body)?;
    Ok(data
        .get("days")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|day| CodeEvolutionDayView {
                    date: str_at(day, "date"),
                    additions: i32_at(day, "additions"),
                    deletions: i32_at(day, "deletions"),
                })
                .collect()
        })
        .unwrap_or_default())
}

pub fn parse_contributor_modules(body: &str) -> Result<Vec<ContributorModuleView>, String> {
    let data = ipc_data(body)?;
    Ok(data
        .get("matrix")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|row| ContributorModuleView {
                    author: str_at(row, "author"),
                    modules: row
                        .get("modules")
                        .and_then(|v| v.as_array())
                        .map(|items| {
                            items
                                .iter()
                                .map(|module| ModuleEntryView {
                                    module: str_at(module, "module"),
                                    count: i32_at(module, "count"),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default())
}

pub fn parse_hotspots(body: &str) -> Result<Vec<HotspotFileView>, String> {
    let data = ipc_data(body)?;
    Ok(data
        .get("files")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .map(|file| HotspotFileView {
                    path: str_at(file, "path"),
                    change_count: i32_at(file, "changeCount"),
                    additions: i32_at(file, "additions"),
                    deletions: i32_at(file, "deletions"),
                    last_modified: str_at(file, "lastModified"),
                })
                .collect()
        })
        .unwrap_or_default())
}

pub fn parse_first_year(body: &str) -> Result<Option<i64>, String> {
    let data = ipc_data(body)?;
    Ok(data.as_i64())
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

    fn post(
        client: &reqwest::blocking::Client,
        base_url: &str,
        path: &str,
        root_path: &str,
    ) -> Result<String, String> {
        let url = format!("{base_url}{path}");
        let response = client
            .post(&url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(serde_json::json!({ "rootPath": root_path }).to_string())
            .send()
            .map_err(|e| format!("请求 {path}: {e}"))?;
        let status = response.status();
        let text = response.text().map_err(|e| format!("读取 {path}: {e}"))?;
        if !status.is_success() {
            return Err(format!("{path} -> HTTP {}", status.as_u16()));
        }
        Ok(text)
    }

    pub fn load(base_url: &str, root_path: &str) -> GitVisBundle {
        let mut bundle = GitVisBundle::default();
        let client = match client() {
            Ok(client) => client,
            Err(error) => {
                bundle.errors.push(error);
                return bundle;
            },
        };
        match post(&client, base_url, "/workspace/git-vis/commit-stats", root_path)
            .and_then(|body| parse_commit_stats(&body))
        {
            Ok((commits, daily, contributors)) => {
                bundle.commits = commits;
                bundle.daily_commits = daily;
                bundle.contributor_count = contributors;
            },
            Err(error) => bundle.errors.push(format!("提交统计：{error}")),
        }
        match post(&client, base_url, "/workspace/git-vis/branch-graph", root_path)
            .and_then(|body| parse_branch_graph(&body))
        {
            Ok((nodes, branches, edges)) => {
                bundle.branch_nodes = nodes;
                bundle.branches = branches;
                bundle.edges = edges;
            },
            Err(error) => bundle.errors.push(format!("分支图谱：{error}")),
        }
        match post(&client, base_url, "/workspace/git-vis/code-evolution", root_path)
            .and_then(|body| parse_code_evolution(&body))
        {
            Ok(days) => bundle.evolution_days = days,
            Err(error) => bundle.errors.push(format!("代码演进：{error}")),
        }
        match post(&client, base_url, "/workspace/git-vis/contributor-modules", root_path)
            .and_then(|body| parse_contributor_modules(&body))
        {
            Ok(matrix) => bundle.contributor_modules = matrix,
            Err(error) => bundle.errors.push(format!("贡献者模块：{error}")),
        }
        match post(&client, base_url, "/workspace/git-vis/file-hotspots", root_path)
            .and_then(|body| parse_hotspots(&body))
        {
            Ok(files) => bundle.hotspots = files,
            Err(error) => bundle.errors.push(format!("文件热点：{error}")),
        }
        match post(&client, base_url, "/workspace/git-vis/first-commit-year", root_path)
            .and_then(|body| parse_first_year(&body))
        {
            Ok(year) => bundle.first_year = year,
            Err(error) => bundle.errors.push(format!("首次提交年份：{error}")),
        }
        bundle
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::load;

#[cfg(target_arch = "wasm32")]
pub fn load(_base_url: &str, _root_path: &str) -> GitVisBundle {
    GitVisBundle {
        errors: vec!["浏览器模式暂不支持 Git 可视化，请在桌面端执行".to_string()],
        ..GitVisBundle::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_stats_and_branch_graph_parse_summaries() {
        let stats = r#"{"ok":true,"data":{
            "dailyCommits":[{"date":"2026-12-01","count":3}],
            "hourlyDistribution":[],
            "contributorActivity":[{"author":"a","authorEmail":"a@x","totalCommits":3,"periods":[]}],
            "commitTimeline":[],
            "commits":[{"hash":"abcdef","shortHash":"abcdef","date":"2026-12-01","author":"Alice","authorEmail":"a@x","message":"init"}]
        }}"#;
        let (commits, daily, contributors) = parse_commit_stats(stats).unwrap();
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].short_hash, "abcdef");
        assert_eq!(daily[0].count, 3);
        assert_eq!(contributors, 1);
        let graph = r#"{"ok":true,"data":{
            "nodes":[{"hash":"abcdef","shortHash":"abcdef","parentHashes":[],"branch":"main","refs":["HEAD","main"],"date":"2026-12-01","message":"init","author":"Alice","authorEmail":"a@x","tag":null}],
            "edges":[{"from":"abcdef","to":"123456"}],
            "branches":["main","dev"],
            "branchProgress":{}
        }}"#;
        let (nodes, branches, edges) = parse_branch_graph(graph).unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].refs, vec!["HEAD".to_string(), "main".to_string()]);
        assert_eq!(branches.len(), 2);
        assert_eq!(edges, 1);
    }

    #[test]
    fn evolution_contributors_hotspots_and_year_parse() {
        let evo =
            r#"{"ok":true,"data":{"days":[{"date":"2026-12-01","additions":10,"deletions":2}]}}"#;
        let days = parse_code_evolution(evo).unwrap();
        assert_eq!(days[0].additions, 10);
        let modules = r#"{"ok":true,"data":{"matrix":[{"author":"Alice","authorEmail":"a@x","modules":[{"module":"src","count":4}]}],"allPaths":["src"]}}"#;
        let matrix = parse_contributor_modules(modules).unwrap();
        assert_eq!(matrix[0].modules[0].module, "src");
        let hotspots = r#"{"ok":true,"data":{"tree":{"name":"root","nodeType":"dir"},"files":[{"path":"src/a.rs","changeCount":5,"additions":10,"deletions":3,"lastModified":"2026-12-01"}]}}"#;
        let files = parse_hotspots(hotspots).unwrap();
        assert_eq!(files[0].path, "src/a.rs");
        assert_eq!(files[0].change_count, 5);
        assert_eq!(parse_first_year(r#"{"ok":true,"data":2024}"#).unwrap(), Some(2024));
        assert_eq!(parse_first_year(r#"{"ok":true,"data":null}"#).unwrap(), None);
        assert!(parse_first_year(r#"{"ok":false,"error":{"message":"not a repo"}}"#).is_err());
    }
}
