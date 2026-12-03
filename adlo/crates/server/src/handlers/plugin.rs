//! Plugin domain HTTP handlers.
//!
//! 业务逻辑全部在 `adl-plugin` 内核里；这里只做参数解析、状态读取、错误映射与
//! 序列化。安装与卸载是阻塞 I/O，统一走 `run_blocking`。

use std::path::Path;
use std::sync::Arc;

use axum::extract::State;
use axum::response::IntoResponse;

use crate::ServerState;
use crate::ipc;
use adl_errors::AppError;
use adl_plugin::{InstalledPlugin, PluginRegistry};

/// 面板需要的插件摘要；字段与 `shared/ipc/plugin.ts` 的 `PluginSummary` 对齐。
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PluginSummary {
    id: String,
    name: String,
    version: String,
    domain: String,
    status: String,
    consented: bool,
    grants: Vec<String>,
    capabilities: Vec<String>,
    installed_at: String,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportBody {
    source_path: String,
}

async fn run_blocking<T, F>(f: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|error| AppError::Internal(format!("spawn_blocking failed: {error}")))?
}

fn registry(state: &ServerState) -> Result<&Arc<PluginRegistry>, AppError> {
    state.plugins.as_ref().ok_or_else(|| {
        AppError::Storage("插件登记表不可用：服务启动时初始化失败，请查看日志".to_string())
    })
}

fn summarize(plugin: InstalledPlugin) -> PluginSummary {
    PluginSummary {
        id: plugin.id.as_str().to_string(),
        name: plugin.name,
        version: plugin.version.to_string(),
        domain: plugin.domain.as_str().to_string(),
        status: plugin.status.as_str().to_string(),
        consented: plugin.consented,
        grants: plugin.grants.iter().map(|id| id.as_str().to_string()).collect(),
        capabilities: plugin.capabilities.iter().map(|id| id.as_str().to_string()).collect(),
        installed_at: plugin.installed_at,
    }
}

/// `GET /plugin/list`：全部已登记插件，按标识排序。
pub async fn list(State(state): State<ServerState>) -> impl IntoResponse {
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let plugins = registry.list()?;
        Ok(serde_json::to_value(plugins.into_iter().map(summarize).collect::<Vec<_>>())?)
    })
    .await;
    ipc::to_response(result)
}

/// `POST /plugin/import`：从本地目录导入插件。
///
/// 目录路径由桌面端的原生选择器给出；浏览器模式没有等价入口（见票 07 的降级约定）。
pub async fn import(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: ImportBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let installed_at = chrono::Utc::now().to_rfc3339();
        let plugin = registry.install_from_dir(Path::new(&parsed.source_path), &installed_at)?;
        Ok(serde_json::to_value(summarize(plugin))?)
    })
    .await;
    ipc::to_response(result)
}
