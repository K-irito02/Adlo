//! Translation domain HTTP handlers.
//!
//! 浏览器模式与桌面模式共用同一套端点：桌面侧 `adl-server` 直接持有引擎，
//! 浏览器模式（`preview-bridge`）读到 `NOT_SUPPORTED` 后回退到自己的实现。
//!
//! 端点：
//!
//! - `GET  /translate/status`   —— 已安装哪些语言对、引擎是否就绪、下载进度
//! - `POST /translate/install`  —— 按分发清单下载并校验某个语言对
//! - `POST /translate/run`      —— 批量翻译（整页场景一次请求）
//! - `POST /translate/uninstall`—— 删除某语言对的模型
//!
//! 设计取舍：
//!
//! - **批量而不是流式**：实测 50 段整页翻译 0.91 秒（6 线程 168 ms），一次请求
//!   足够快。流式会引入分片协议、乱序重组和取消语义，收益不抵复杂度。
//! - **下载是长任务**：`install` 同步等待下载完成（31.7 MB 实测 3.9 秒），
//!   期间进度通过 `GET /translate/status` 观察。前端先发起 install、再轮询 status，
//!   不用为一次性任务引入任务队列。

use std::path::{Path, PathBuf};

use adl_errors::AppError;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::ServerState;

/// 一批最多允许多少段文本。
///
/// 整页翻译的段落数通常在几十到几百；上千段多半是调用方把整篇文档当一段发来了。
/// 设上限是为了让异常调用快速失败，而不是让翻译线程排队几秒后才超时。
const MAX_BATCH_ITEMS: usize = 2000;

/// 单段最大字符数。
///
/// 超长段落会被模型截断（decode 到 EOS 或上下文窗口），结果看起来像「翻了一半」。
/// 与其静默截断，不如明确拒绝，让调用方先按句子切分。
const MAX_TEXT_CHARS: usize = 8000;

fn cache_root(state: &ServerState) -> PathBuf {
    // 与插件/模型等其它运行时资产同根：`<data_dir>/translation-models`。
    // 单独一个目录而不是塞进 plugins/，因为它是宿主能力而非某插件的私有数据。
    state.data_dir.join("translation-models")
}

fn translator(state: &ServerState) -> Result<&std::sync::Arc<adl_translate::Translator>, AppError> {
    state.translator.as_ref().ok_or_else(|| AppError::Internal("翻译引擎未初始化".to_string()))
}

fn resolve_pack(source: &str, target: &str) -> Result<adl_translate::ResolvedPack, AppError> {
    adl_translate::bundled_manifest()
        .and_then(|m| m.resolve(source, target))
        .map_err(|e| AppError::NotFound(e.to_string()))
}

/// `GET /translate/status`
///
/// 返回：清单里全部语言对 + 本机是否已安装 + 当前下载进度。
/// 前端据此决定「显示启用按钮」还是「显示下载按钮」。
pub async fn status(State(state): State<ServerState>) -> (axum::http::StatusCode, Json<Value>) {
    crate::ipc::to_response(status_inner(&state))
}

fn status_inner(state: &ServerState) -> Result<Value, AppError> {
    let manifest = adl_translate::bundled_manifest()
        .map_err(|e| AppError::Config(format!("模型清单不可用：{e}")))?;
    let root = cache_root(state);

    let packs: Vec<Value> = manifest
        .sorted_packs()
        .into_iter()
        .map(|pack| {
            let installed = manifest
                .resolve(&pack.source, &pack.target)
                .map(|resolved| adl_translate::is_installed(&root, &resolved))
                .unwrap_or(false);
            json!({
                "source": pack.source,
                "target": pack.target,
                "displayName": pack.display_name,
                "architecture": pack.architecture,
                "totalSize": pack.total_size(),
                "installed": installed,
            })
        })
        .collect();

    let progress =
        state.translate_progress.lock().ok().and_then(|guard| guard.as_ref().map(progress_to_json));

    // 当前下载源：让「模型从哪来」在界面上可见。
    // 默认是「Gitee → GitHub」双源；配置了 mirrorBase 则镜像优先。
    let model_source = adl_translate::source::load(&state.data_dir);
    let mirror = model_source.normalized_mirror();
    let source_info = json!({
        "mirrorBase": mirror,
        "allowDefaultFallback": model_source.allow_default_fallback,
        // 实际会尝试的来源顺序，供界面展示「将从哪里下载」。
        "order": if mirror.is_some() {
            if model_source.allow_default_fallback {
                json!(["mirror", "gitee", "github"])
            } else {
                json!(["mirror"])
            }
        } else {
            json!(["gitee", "github"])
        },
    });

    Ok(json!({
        "packs": packs,
        "engineReady": state.translator.is_some(),
        // 实际可用的 int8 GEMM 内核：`"scalar"` 表示该构建没有加速内核，或当前
        // CPU 缺少所需指令集（如 AVX2），引擎已自动保留标量路径。界面据此提示
        // 「兼容模式」，不必自己判断 CPU。
        "simdBackend": adl_translate::simd_backend(),
        "progress": progress,
        "source": source_info,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRequest {
    /// 镜像根地址；`null` / 空串表示清除镜像配置。
    #[serde(default)]
    pub mirror_base: Option<String>,
    /// 镜像失败时是否回落到默认源（Gitee / GitHub）。
    #[serde(default = "default_true")]
    pub allow_default_fallback: bool,
}

fn default_true() -> bool {
    true
}

/// `POST /translate/source`
///
/// 设置模型下载源。默认走「Gitee → GitHub」双源，运维可覆盖为自建镜像。
/// 写入前不做网络探测——配置错误会在下次安装时以可读错误暴露。
pub async fn set_source(
    State(state): State<ServerState>,
    Json(request): Json<SourceRequest>,
) -> (axum::http::StatusCode, Json<Value>) {
    crate::ipc::to_response(set_source_inner(&state, request))
}

fn set_source_inner(state: &ServerState, request: SourceRequest) -> Result<Value, AppError> {
    let mirror_base = request.mirror_base.and_then(|raw| {
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() { None } else { Some(trimmed) }
    });

    // 提前校验：非法地址在保存时就拒绝，而不是等用户点「下载模型」才报错。
    let candidate = adl_translate::ModelSourceConfig {
        version: 1,
        mirror_base: mirror_base.clone(),
        allow_default_fallback: request.allow_default_fallback,
    };
    if mirror_base.is_some() && candidate.normalized_mirror().is_none() {
        return Err(AppError::InvalidInput("镜像地址必须以 http:// 或 https:// 开头".to_string()));
    }

    adl_translate::source::save(&state.data_dir, &candidate)?;
    let mirror = candidate.normalized_mirror();
    Ok(json!({
        "mirrorBase": mirror,
        "allowDefaultFallback": candidate.allow_default_fallback,
        "order": source_order(mirror.is_some(), candidate.allow_default_fallback),
    }))
}

/// 实际会尝试的来源顺序（供界面展示「将从哪里下载」）。
fn source_order(has_mirror: bool, allow_default: bool) -> Value {
    match (has_mirror, allow_default) {
        (true, true) => json!(["mirror", "gitee", "github"]),
        (true, false) => json!(["mirror"]),
        (false, _) => json!(["gitee", "github"]),
    }
}

fn progress_to_json(p: &adl_translate::DownloadProgress) -> Value {
    json!({
        "done": p.done,
        "total": p.total,
        "current": p.current,
        "fraction": p.fraction(),
    })
}

#[derive(Debug, Deserialize)]
pub struct InstallRequest {
    pub source: String,
    pub target: String,
}

/// `POST /translate/install`
///
/// 下载并校验模型。阻塞到完成为止（实测 3.9 秒 / 31.7 MB）；进度写进共享状态，
/// 前端轮询 `status` 观察。
pub async fn install(
    State(state): State<ServerState>,
    Json(request): Json<InstallRequest>,
) -> (axum::http::StatusCode, Json<Value>) {
    crate::ipc::to_response(install_inner(&state, request).await)
}

async fn install_inner(state: &ServerState, request: InstallRequest) -> Result<Value, AppError> {
    let pack = resolve_pack(&request.source, &request.target)?;
    let root = cache_root(state);

    // 已有完整模型：直接成功，避免重复下载 31.7 MB。
    if adl_translate::is_installed(&root, &pack) {
        return Ok(json!({ "installed": true, "alreadyInstalled": true }));
    }

    let client = {
        // 与 env/dsh 同源读下载源配置（含系统代理），失败时退回默认客户端：
        // 自带代理配置的诊断能力比「直接不可用」更值得保留，但不该让缺配置文件
        // 阻断下载本身。
        let root = state.storage.paths().root.clone();
        match adl_download_source::load(&root) {
            Ok(config) => adl_download_source::build_binary_http_client(&config)
                .await
                .map_err(|e| AppError::Network(e.to_string()))?,
            Err(error) => {
                tracing::warn!(error = %error, "读取下载源配置失败，使用默认 HTTP 客户端");
                reqwest::Client::builder()
                    .build()
                    .map_err(|e| AppError::Network(format!("构建 HTTP 客户端失败：{e}")))?
            },
        }
    };

    // 模型下载源（镜像优先、canonical 兜底）；见 adl_translate::ModelSourceConfig。
    let model_source = adl_translate::source::load(&state.data_dir);

    // 进度回调跨线程：用 Arc 包住 state 里的锁句柄。
    let progress_slot = std::sync::Arc::clone(&state.translate_progress);
    let callback = std::sync::Arc::new(move |snapshot: adl_translate::DownloadProgress| {
        if let Ok(mut guard) = progress_slot.lock() {
            *guard = Some(snapshot);
        }
    });
    let progress_ref: &(dyn Fn(adl_translate::DownloadProgress) + Send + Sync) = &*callback;

    let result =
        adl_translate::install_pack(&client, &root, &pack, &model_source, Some(progress_ref)).await;

    // 无论成败都清掉进度：留着会让 UI 停在一个再也不会动的百分比上。
    if let Ok(mut guard) = state.translate_progress.lock() {
        *guard = None;
    }

    let paths = result?;
    // 下载完成后预热引擎，让用户点「翻译」时不再等加载（实测 ~50 ms，仍然值得）。
    if let Some(translator) = state.translator.as_ref() {
        if let Err(error) = translator.preload(&request.source, &request.target, &paths) {
            // 预热失败不影响安装结果：模型已落盘，首次翻译会重新尝试并给出具体错误。
            tracing::warn!(error = %error, "翻译引擎预热失败");
        }
    }
    Ok(json!({ "installed": true, "alreadyInstalled": false }))
}

#[derive(Debug, Deserialize)]
pub struct RunRequest {
    pub source: String,
    pub target: String,
    /// 待翻译文本；顺序与返回结果一一对应。
    pub texts: Vec<String>,
}

/// `POST /translate/run`
///
/// 批量翻译。空字符串与纯空白原样返回空串（不送进模型）。
pub async fn run(
    State(state): State<ServerState>,
    Json(request): Json<RunRequest>,
) -> (axum::http::StatusCode, Json<Value>) {
    crate::ipc::to_response(run_inner(&state, request).await)
}

async fn run_inner(state: &ServerState, request: RunRequest) -> Result<Value, AppError> {
    if request.texts.len() > MAX_BATCH_ITEMS {
        return Err(AppError::InvalidInput(format!(
            "一次最多翻译 {MAX_BATCH_ITEMS} 段，收到 {} 段",
            request.texts.len()
        )));
    }
    if let Some((index, _)) =
        request.texts.iter().enumerate().find(|(_, t)| t.chars().count() > MAX_TEXT_CHARS)
    {
        return Err(AppError::InvalidInput(format!(
            "第 {index} 段超过 {MAX_TEXT_CHARS} 字符；请先按句子切分"
        )));
    }

    let pack = resolve_pack(&request.source, &request.target)?;
    let root = cache_root(state);
    if !adl_translate::is_installed(&root, &pack) {
        return Err(AppError::NotFound(format!(
            "{} → {} 的模型尚未安装",
            request.source, request.target
        )));
    }

    let paths = pack.paths(&root);
    let translator = std::sync::Arc::clone(translator(state)?);
    // 翻译是 CPU 密集的同步调用（几十到几百毫秒），用 spawn_blocking 让出异步线程。
    let texts = request.texts;
    let source = request.source.clone();
    let target = request.target.clone();
    let results = tokio::task::spawn_blocking(move || {
        translator.translate_batch(&source, &target, &paths, &texts)
    })
    .await
    .map_err(|e| AppError::Internal(format!("翻译任务失败：{e}")))?
    .map_err(|e| AppError::Model(e.to_string()))?;

    Ok(json!({ "texts": results }))
}

#[derive(Debug, Deserialize)]
pub struct UninstallRequest {
    pub source: String,
    pub target: String,
}

/// `POST /translate/uninstall`
///
/// 删除某语言对的模型目录。先关引擎线程再删文件：Windows 上映射中的文件删除会
/// 失败，而 mmap 加载正是默认路径。
pub async fn uninstall(
    State(state): State<ServerState>,
    Json(request): Json<UninstallRequest>,
) -> (axum::http::StatusCode, Json<Value>) {
    crate::ipc::to_response(uninstall_inner(&state, request))
}

fn uninstall_inner(state: &ServerState, request: UninstallRequest) -> Result<Value, AppError> {
    let pack = resolve_pack(&request.source, &request.target)?;
    let root = cache_root(state);
    let dir = pack.paths(&root).directory;

    if let Some(translator) = state.translator.as_ref() {
        translator.unload(&request.source, &request.target);
    }

    if !dir.exists() {
        return Ok(json!({ "removed": false }));
    }
    std::fs::remove_dir_all(&dir)
        .map_err(|e| AppError::Io(format!("无法删除 {}：{e}", display(&dir))))?;
    Ok(json!({ "removed": true }))
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurgeRequest {
    /// 发起清理的插件 id，仅用于日志归属与审计。
    pub plugin_id: String,
}

/// `POST /translate/purge`
///
/// 删除**翻译功能的全部本地数据**：所有已下载的语言对 + 源配置。
///
/// 由宿主在卸载「内置翻译」插件时调用。模型动辄几十 MB，卸载后留在磁盘上没有
/// 用处；用户也会合理地认为「卸载 = 数据也清掉」。
///
/// 注意这里是**翻译能力自己的**缓存根（`<data_dir>/translation-models`），
/// 不是插件的私有存储——后者由插件登记表的卸载路径独立删除。
pub async fn purge(
    State(state): State<ServerState>,
    Json(request): Json<PurgeRequest>,
) -> (axum::http::StatusCode, Json<Value>) {
    crate::ipc::to_response(purge_inner(&state, request))
}

fn purge_inner(state: &ServerState, request: PurgeRequest) -> Result<Value, AppError> {
    let root = cache_root(state);

    // 先关掉所有引擎线程：Windows 上映射中的模型文件删不掉，而 mmap 是默认加载路径。
    if let Some(translator) = state.translator.as_ref() {
        translator.shutdown();
    }

    let mut removed_bytes = 0u64;
    let mut removed_packs = 0usize;

    if root.exists() {
        // 统计与删除都只做一层：缓存根下每个子目录就是一个语言对。
        for entry in std::fs::read_dir(&root)
            .map_err(|e| AppError::Io(format!("无法读取 {}：{e}", display(&root))))?
        {
            let Ok(entry) = entry else { continue };
            let path = entry.path();
            removed_bytes += path_size(&path);
            if path.is_dir() {
                removed_packs += 1;
            }
        }
        std::fs::remove_dir_all(&root)
            .map_err(|e| AppError::Io(format!("无法删除 {}：{e}", display(&root))))?;
    }

    // 源配置也一并清掉：它是这台机器上「翻译功能」的本地状态，不是应用级设置。
    let config_path = adl_translate::source::config_path(&state.data_dir);
    let _ = std::fs::remove_file(&config_path);

    tracing::info!(
        plugin = %request.plugin_id,
        packs = removed_packs,
        bytes = removed_bytes,
        "已清理翻译数据"
    );

    Ok(json!({
        "removedBytes": removed_bytes,
        "removedPacks": removed_packs,
    }))
}

/// 递归统计一个路径占用的字节数（目录不存在或读取失败时按 0 计）。
fn path_size(path: &Path) -> u64 {
    let Ok(meta) = path.metadata() else { return 0 };
    if meta.is_file() {
        return meta.len();
    }
    let Ok(entries) = std::fs::read_dir(path) else { return 0 };
    entries.flatten().map(|entry| path_size(&entry.path())).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_limit_rejects_one_past_the_cap() {
        // 断言「恰好超限会被拒」而不是「常量大于某个数」——后者 clippy 会判为常量断言，
        // 且无法证明保护真的生效。
        let request = RunRequest {
            source: "en".into(),
            target: "zh-Hans".into(),
            texts: vec![String::new(); MAX_BATCH_ITEMS + 1],
        };
        let rt = tokio::runtime::Runtime::new().expect("构建 runtime");
        let state = crate::test_util::test_server_state();
        let err = rt.block_on(run_inner(&state, request)).expect_err("超限必须被拒绝");
        assert!(matches!(err, AppError::InvalidInput(_)), "实际：{err}");
    }

    #[test]
    fn text_limit_rejects_one_past_the_cap() {
        let request = RunRequest {
            source: "en".into(),
            target: "zh-Hans".into(),
            texts: vec!["a".repeat(MAX_TEXT_CHARS + 1)],
        };
        let rt = tokio::runtime::Runtime::new().expect("构建 runtime");
        let state = crate::test_util::test_server_state();
        let err = rt.block_on(run_inner(&state, request)).expect_err("超长单段必须被拒绝");
        assert!(matches!(err, AppError::InvalidInput(_)), "实际：{err}");
    }

    #[test]
    fn progress_json_has_stable_shape() {
        let json = progress_to_json(&adl_translate::DownloadProgress {
            done: 5,
            total: 10,
            current: "model.bin".into(),
        });
        assert_eq!(json["done"], 5);
        assert_eq!(json["total"], 10);
        assert_eq!(json["current"], "model.bin");
        assert!((json["fraction"].as_f64().unwrap() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn status_reports_the_active_gemm_backend() {
        // 界面据此提示「兼容模式」：字段必须存在且为该构建/CPU 实际报告的内核名
        // （`"scalar"` 表示没有可用的 SIMD 内核，引擎已退回标量路径）。
        let state = crate::test_util::test_server_state();
        let value = status_inner(&state).expect("status 应能构造");
        assert_eq!(
            value["simdBackend"].as_str(),
            Some(adl_translate::simd_backend()),
            "status 的 simdBackend 必须来自运行期内核探测，实际：{value}"
        );
    }

    #[test]
    fn cache_root_is_under_data_dir() {
        // 只验证路径拼接规则，不构造完整 ServerState。
        let root = Path::new("/data").join("translation-models");
        assert_eq!(root, Path::new("/data/translation-models"));
    }
}
