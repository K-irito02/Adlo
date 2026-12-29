//! Plugin domain HTTP handlers.
//!
//! 业务逻辑全部在 `adl-plugin` 内核里；这里只做参数解析、状态读取、错误映射与
//! 序列化。安装与卸载是阻塞 I/O，统一走 `run_blocking`。

use std::path::Path;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::header;
use axum::response::IntoResponse;

use super::run_blocking;
use crate::ServerState;
use crate::ipc;
use adl_errors::AppError;
use adl_plugin::{
    CapabilityId, ContentScriptDecision, InstalledPlugin, PluginRegistry, PluginStatus, SkipReason,
    read_plugin_asset, wrap_for_eval,
};

/// 面板需要的插件摘要；字段与 `shared/ipc/plugin.ts` 的 `PluginSummary` 对齐。
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PluginSummary {
    id: String,
    name: String,
    version: String,
    status: String,
    consented: bool,
    grants: Vec<String>,
    capabilities: Vec<String>,
    origins: Vec<String>,
    panel_entry: Option<String>,
    icon: Option<String>,
    /// 出厂内置插件标记：普通导入恒为 `false`，只有宿主注册内置插件时置位。
    builtin: bool,
    /// 宿主副本目录（绝对路径）。界面「打开选中插件目录」消费它；
    /// 缺失时该动作会拿到 `undefined` 并静默失败。
    install_dir: String,
    installed_at: String,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportBody {
    source_path: String,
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
        status: plugin.status.as_str().to_string(),
        consented: plugin.consented,
        grants: plugin.grants.iter().map(|id| id.as_str().to_string()).collect(),
        capabilities: plugin.capabilities.iter().map(|id| id.as_str().to_string()).collect(),
        origins: plugin.origins,
        panel_entry: plugin.panel_entry,
        icon: plugin.icon,
        builtin: plugin.builtin,
        install_dir: plugin.install_dir.to_string_lossy().into_owned(),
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

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatusBody {
    id: String,
    status: String,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct GrantsBody {
    id: String,
    grants: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct IdBody {
    id: String,
}

fn capability_ids(raw: &[String]) -> Result<Vec<CapabilityId>, AppError> {
    raw.iter()
        .map(|id| {
            CapabilityId::parse(id).ok_or_else(|| AppError::InvalidInput(format!("未知能力 {id}")))
        })
        .collect()
}

/// `POST /plugin/status`：启用 / 停止 / 禁用。启用前内核会校验授权确认与副本存在。
pub async fn set_status(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: StatusBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let status = match parsed.status.as_str() {
            "enabled" => PluginStatus::Enabled,
            "stopped" => PluginStatus::Stopped,
            "disabled" => PluginStatus::Disabled,
            other => {
                return Err(AppError::InvalidInput(format!(
                    "未知插件状态 {other}（只允许 enabled / stopped / disabled）"
                )));
            },
        };
        registry.set_status(&parsed.id, status)?;
        Ok(serde_json::to_value(summarize(registry.get(&parsed.id)?))?)
    })
    .await;
    ipc::to_response(result)
}

/// `POST /plugin/grants`：写入授权集合（面板「权限」表开关，勾选即授权、取消即撤销）。
pub async fn set_grants(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: GrantsBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let grants = capability_ids(&parsed.grants)?;
        registry.set_grants(&parsed.id, &grants)?;
        Ok(serde_json::to_value(summarize(registry.get(&parsed.id)?))?)
    })
    .await;
    ipc::to_response(result)
}

/// `POST /plugin/uninstall`：卸载插件——删除登记项、授权、宿主副本与存储命名空间。
///
/// 只删宿主副本与登记，**不触碰用户源目录**；登记项与存储行在同一事务里删除，
/// 副本在事务提交后清理（失败由守卫挪回）。
///
/// 另外：卸载**内置翻译插件**时，连带删除它下载的模型文件。模型动辄几十 MB，
/// 留在磁盘上没有用处；用户也会合理地认为「卸载 = 数据也清掉」。
pub async fn uninstall(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: IdBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    let plugin_id = parsed.id.clone();
    // 先取出清理模型所需的数据，避免 `state` 被移进闭包后还要用。
    let data_dir = state.data_dir.clone();
    let translator = state.translator.clone();

    let result = run_blocking(move || {
        let registry = registry(&state)?;
        registry.uninstall(&parsed.id)?;
        Ok(serde_json::Value::Null)
    })
    .await;

    // 模型清理放在登记表删除之后：即使清理失败，插件也已经卸载掉了，
    // 不该因为「磁盘上多了几个文件」把卸载整体报成失败。
    if result.is_ok() && crate::builtin_plugins::is_translate_plugin(&plugin_id) {
        purge_translate_data(&data_dir, translator.as_deref(), &plugin_id);
    }
    ipc::to_response(result)
}

/// 删除翻译模型的全部本地数据（模型目录 + 源配置）。
///
/// 失败只记日志：卸载已经成功，残留文件属于可清理的卫生问题，
/// 不该让用户看到一个「卸载失败」但其实插件已经没了的状态。
fn purge_translate_data(
    data_dir: &std::path::Path,
    translator: Option<&adl_translate::Translator>,
    plugin_id: &str,
) {
    if let Some(translator) = translator {
        // 先关引擎线程：Windows 上映射中的模型文件删不掉（mmap 是默认加载路径）。
        translator.shutdown();
    }
    let root = data_dir.join("translation-models");
    if root.exists() {
        match std::fs::remove_dir_all(&root) {
            Ok(()) => tracing::info!(plugin = plugin_id, "已删除翻译模型目录"),
            Err(error) => {
                tracing::warn!(plugin = plugin_id, error = %error, "删除翻译模型目录失败")
            },
        }
    }
    let config = adl_translate::source::config_path(data_dir);
    let _ = std::fs::remove_file(&config);
}

/// `GET /plugin/builtin`：内嵌内置插件目录 + 当前登记 / 墓碑状态。
pub async fn list_builtin(State(state): State<ServerState>) -> impl IntoResponse {
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let entries: Vec<BuiltinEntry> = crate::builtin_plugins::BUILTIN_PLUGINS
            .iter()
            .map(|plugin| {
                Ok(BuiltinEntry {
                    id: plugin.id.to_string(),
                    name: plugin.name.to_string(),
                    version: plugin.version.to_string(),
                    installed: match registry.get(plugin.id) {
                        Ok(_) => true,
                        Err(AppError::NotFound(_)) => false,
                        Err(error) => return Err(error),
                    },
                    dismissed: registry.builtin_dismissed(plugin.id)?,
                })
            })
            .collect::<Result<_, AppError>>()?;
        Ok(serde_json::to_value(entries)?)
    })
    .await;
    ipc::to_response(result)
}

/// `POST /plugin/restore`：恢复被卸载的内置插件。
pub async fn restore(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: IdBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        // 只允许恢复宿主内嵌目录里的插件：否则任何能在数据根下放一个有效插件
        // 目录的人，都能登记出一个自带全部授权的内置插件。
        if !crate::builtin_plugins::is_builtin_id(&parsed.id) {
            return Err(AppError::NotFound(format!("内置插件 {} 不存在", parsed.id)));
        }
        let source = state.storage.paths().root.join("builtin-plugins").join(&parsed.id);
        // 资源目录由启动期播种落盘；缺失时内核只会报「缺少 adlo-plugin.json」，
        // 对按「恢复」的用户毫无意义，这里先给出可操作的提示。
        if !source.is_dir() {
            return Err(AppError::NotFound(format!(
                "内置插件 {} 的资源缺失，请重启应用后重试",
                parsed.id
            )));
        }
        let installed_at = chrono::Utc::now().to_rfc3339();
        let plugin = registry.restore_builtin(&parsed.id, &source, &installed_at)?;
        Ok(serde_json::to_value(summarize(plugin))?)
    })
    .await;
    ipc::to_response(result)
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct BuiltinEntry {
    id: String,
    name: String,
    version: String,
    installed: bool,
    dismissed: bool,
}

/// 编译期内嵌的插件规范（APS），桌面与浏览器模式共用同一份本地副本。
const PLUGIN_SPEC_DOC: &str = include_str!("../../../../../docs/plugin-spec/SPEC.md");

fn write_local_spec(data_dir: &std::path::Path) -> Result<std::path::PathBuf, AppError> {
    let path = data_dir.join("docs").join("plugin-spec").join("SPEC.md");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| AppError::Io(e.to_string()))?;
    }
    std::fs::write(&path, PLUGIN_SPEC_DOC).map_err(|e| AppError::Io(e.to_string()))?;
    Ok(path)
}

/// `GET /plugin/local-spec`：把内嵌规范写到 `<数据根>/docs/plugin-spec/SPEC.md` 并返回路径。
pub async fn local_spec(State(state): State<ServerState>) -> impl IntoResponse {
    let data_dir = state.data_dir.clone();
    let result = run_blocking(move || -> Result<serde_json::Value, AppError> {
        let path = write_local_spec(&data_dir)?;
        Ok(serde_json::json!({ "path": path.to_string_lossy() }))
    })
    .await;
    ipc::to_response(result)
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetQuery {
    id: String,
    path: String,
}

/// `GET /plugin-asset?id=…&path=…`：读取插件面板的静态资源。
///
/// 桌面端走 `plugin://` 协议，浏览器模式走这里；两端的路径判定都在内核
/// `read_plugin_asset` 里（当前实现会拒绝越界路径、解析后落在目录外的链接与超过 8 MB 的文件）。
pub async fn asset(
    State(state): State<ServerState>,
    Query(query): Query<AssetQuery>,
) -> axum::response::Response {
    let plugins_dir = state.storage.paths().root.join("plugins");
    let result =
        run_blocking(move || read_plugin_asset(&plugins_dir, &query.id, &query.path)).await;
    match result {
        Ok(asset) => (
            [
                (header::CONTENT_TYPE, asset.content_type),
                (header::CACHE_CONTROL, "no-cache"),
                // 资源被顶层打开时也按沙箱文档执行，且禁止自行联网：能力只能走消息总线。
                (header::CONTENT_SECURITY_POLICY, "sandbox allow-scripts; connect-src 'none'"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            asset.bytes,
        )
            .into_response(),
        Err(error) => ipc::to_response(Err(error)).into_response(),
    }
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct StorageKeyBody {
    id: String,
    key: String,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct StorageSetBody {
    id: String,
    key: String,
    value: String,
}

/// `POST /plugin/storage/get`：读插件自己命名空间里的一个键。
///
/// 插件身份由调用方传入（宿主从消息总线的沙箱上下文取得），内核再按身份过滤，
/// 因此跨插件读取在 SQL 层就不成立。
pub async fn storage_get(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: StorageKeyBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let value = registry.storage_get(&parsed.id, &parsed.key)?;
        Ok(serde_json::json!(value))
    })
    .await;
    ipc::to_response(result)
}

/// `POST /plugin/storage/set`：写入插件自己的键；超配额或未授权时不写入。
pub async fn storage_set(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: StorageSetBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let updated_at = chrono::Utc::now().to_rfc3339();
        registry.storage_set(&parsed.id, &parsed.key, &parsed.value, &updated_at)?;
        Ok(serde_json::Value::Null)
    })
    .await;
    ipc::to_response(result)
}

/// `POST /plugin/storage/clear`：清空某插件的全部私有存储（保留登记项/授权/副本）。
pub async fn storage_clear(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: IdBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let deleted = registry.storage_clear(&parsed.id)?;
        Ok(serde_json::Value::from(deleted))
    })
    .await;
    ipc::to_response(result)
}

/// `POST /plugin/storage/delete`：删除插件自己的键，返回是否确有数据被删除。
pub async fn storage_delete(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: StorageKeyBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let deleted = registry.storage_delete(&parsed.id, &parsed.key)?;
        Ok(serde_json::json!(deleted))
    })
    .await;
    ipc::to_response(result)
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContentScriptBody {
    url: String,
    /// 只判定列出的插件 id：宿主自动注入传当前标签页已激活集合，显式调用传单元素。
    ids: Vec<String>,
}

/// 单次响应里所有 eval 字符串的总预算（4 MB）。插件数量与条目数都不设上限，
/// 但总量必须有界，避免「N 个插件各自 1 MB」把本地服务响应撑爆。
const MAX_CONTENT_SCRIPT_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

/// 单个插件的注入判定 → 宿主可直接消费的形状。
///
/// `evals` 是包好的 `eval` 字符串：注入策略与包装都在内核里，宿主只负责执行，
/// 避免两端各写一份脚本拼接逻辑。宿主语言 / 主题随包装一起下发，页面内 UI
/// （如翻译角标）据此跟随应用设置。
fn content_script_wire(
    id: &str,
    decision: ContentScriptDecision,
    config: Option<&str>,
    env: adl_plugin::HostEnv<'_>,
    budget: &mut usize,
) -> Result<serde_json::Value, AppError> {
    match decision {
        ContentScriptDecision::Inject(scripts) => {
            let mut evals = Vec::with_capacity(scripts.len());
            for script in &scripts {
                let eval = wrap_for_eval(script, config, env);
                *budget = budget.saturating_add(eval.len());
                if *budget > MAX_CONTENT_SCRIPT_RESPONSE_BYTES {
                    return Err(AppError::InvalidInput(
                        "内容脚本总量超过 4 MB 上限，请减少插件脚本".to_string(),
                    ));
                }
                evals.push(eval);
            }
            Ok(serde_json::json!({
                "id": id,
                "injected": true,
                "reason": serde_json::Value::Null,
                "evals": evals,
            }))
        },
        ContentScriptDecision::Skipped(reason) => Ok(serde_json::json!({
            "id": id,
            "injected": false,
            "reason": reason.as_str(),
            "evals": [],
        })),
    }
}

/// `POST /plugin/content-scripts`：按页面 URL 判定该注入哪些插件脚本。
///
/// 判定（启用 / 授权 / origin 匹配）全部在内核；未启用或未授权的插件返回
/// `reason`，不会返回任何待执行脚本。
pub async fn content_scripts(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: ContentScriptBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    if parsed.url.len() > 4096 {
        return ipc::to_response(Err(AppError::InvalidInput("页面 URL 过长".to_string())));
    }
    // 宿主语言 / 主题：页面内 UI（如翻译角标）要跟随应用设置。读不到按「跟随系统」，
    // 由脚本自行解析，不会把界面钉在某个硬编码语言上。
    let (language, theme) = match state.config.read() {
        Ok(config) => (config.language.clone(), theme_mode_str(config.theme_mode)),
        Err(_) => ("system".to_string(), "system".to_string()),
    };
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let env = adl_plugin::HostEnv { language: &language, theme: &theme };
        // 多 id 批量请求按 id 隔离失败（陈旧激活 id / 清单损坏不能拖垮同标签页其它
        // 已激活插件）；单元素 ids 保留既有显式查询的错误映射（如未知 id → 404）。
        let isolate_batch_failures = parsed.ids.len() > 1;
        let mut decisions = Vec::with_capacity(parsed.ids.len());
        for id in &parsed.ids {
            match registry.content_scripts_for(id, &parsed.url) {
                Ok(decision) => decisions.push((id.clone(), decision)),
                Err(error) if isolate_batch_failures => {
                    let reason = match &error {
                        AppError::NotFound(_) => SkipReason::Unavailable,
                        _ => SkipReason::Broken,
                    };
                    tracing::warn!(plugin = %id, error = %error, "批量内容脚本判定失败，跳过该插件");
                    decisions.push((id.clone(), ContentScriptDecision::Skipped(reason)));
                },
                Err(error) => return Err(error),
            }
        }
        let mut budget = 0usize;
        let plugins: Vec<serde_json::Value> = decisions
            .into_iter()
            .map(|(id, decision)| {
                let config = if matches!(&decision, ContentScriptDecision::Inject(_)) {
                    match registry.config_of(&id) {
                        Ok(config) => config,
                        Err(error) => {
                            // 配置读不出来不等于插件不该注入：按「无配置」降级，但留痕，
                            // 否则会静默丢掉所有配置且无从排查。
                            tracing::warn!(plugin = %id, error = %error, "读取插件配置失败，按无配置注入");
                            None
                        },
                    }
                } else {
                    None
                };
                content_script_wire(&id, decision, config.as_deref(), env, &mut budget)
            })
            .collect::<Result<_, _>>()?;
        Ok(serde_json::json!({ "url": parsed.url, "plugins": plugins }))
    })
    .await;
    ipc::to_response(result)
}

/// `ThemeMode` 的线上取值（与 `serde(rename_all = "lowercase")` 一致）。
fn theme_mode_str(mode: adl_types::ThemeMode) -> String {
    match mode {
        adl_types::ThemeMode::Light => "light",
        adl_types::ThemeMode::Dark => "dark",
        adl_types::ThemeMode::System => "system",
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use adl_plugin::ContentScript;

    #[test]
    fn content_script_response_budget_is_enforced() {
        let script = ContentScript {
            plugin_id: "dev.example.demo".to_string(),
            matches: vec!["*://*/*".to_string()],
            js: "a".repeat(MAX_CONTENT_SCRIPT_RESPONSE_BYTES),
            css: None,
        };
        let mut budget = 0usize;

        let error = content_script_wire(
            "dev.example.demo",
            ContentScriptDecision::Inject(vec![script]),
            None,
            adl_plugin::HostEnv::default(),
            &mut budget,
        )
        .expect_err("超过总预算必须拒绝");

        assert!(matches!(error, AppError::InvalidInput(_)), "{error}");
    }

    #[test]
    fn local_spec_writes_embedded_document_under_data_dir() {
        let root = std::env::temp_dir().join(format!("adl-local-spec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let path = write_local_spec(&root).expect("写入本地规范失败");
        let written = std::fs::read_to_string(&path).expect("读取本地规范失败");
        assert_eq!(written, PLUGIN_SPEC_DOC);
        assert!(
            path.ends_with("docs/plugin-spec/SPEC.md")
                || path.ends_with("docs\\plugin-spec\\SPEC.md")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn content_script_wire_embeds_the_config_it_is_given() {
        let script = ContentScript {
            plugin_id: "dev.example.demo".to_string(),
            matches: vec!["*://*/*".to_string()],
            js: "void 0;".to_string(),
            css: None,
        };
        let mut budget = 0usize;

        let wire = content_script_wire(
            "dev.example.demo",
            ContentScriptDecision::Inject(vec![script]),
            Some(r#"{"targetLang":"ja"}"#),
            adl_plugin::HostEnv { language: "en-US", theme: "dark" },
            &mut budget,
        )
        .expect("应当产出一条注入项");

        let eval = wire["evals"][0].as_str().expect("evals 必须是非空字符串数组");
        assert!(eval.contains(r#"var cfg = {"targetLang":"ja"};"#), "{eval}");
        // 宿主环境随包装下发：页面内 UI（角标）要跟随应用语言与主题。
        assert!(eval.contains(r#"language: "en-US", theme: "dark""#), "{eval}");
    }
}
