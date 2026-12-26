//! 应用自身更新：检查 / 下载 / 安装三段式（见 ADR-0026、ADR-0027）。
//!
//! 职责边界：本模块负责「按来源顺序检查、合并结论、把进度转给前端、安装已暂存的安装包」。
//! 清单解析与下载交给官方 `tauri-plugin-updater`；暂存落盘、minisign 签名与签名内版本校验、
//! 重启恢复及过期/遗留临时目录清理在 `update_stage`（带单测）。
//!
//! 下载结果会落盘到 `<数据根>/updates/`：重启或安装失败后仍能恢复「已下载」状态并直接
//! 重试安装；版本过期、校验失败或已更新后由暂存层清理。

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use adl_errors::AppError;
use adl_types::IpcResult;
use adl_update::{
    Decision, SourceState, UPDATE_SOURCES, decide, is_newer, summarize_notes, target_key,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterBuilder, UpdaterExt};
use url::Url;

use crate::commands::ipc;
use crate::state::AppState;
use crate::update_stage::{self, StageUpdateInput, StagedUpdate, load_staged_update, stage_update};

/// 下载进度事件：`{ downloaded: number, total: number | null }`。
pub const PROGRESS_EVENT: &str = "digital-life://app-update-progress";
/// 安装开始事件：Windows 上随后应用会退出，前端没有机会再更新界面。
pub const INSTALLING_EVENT: &str = "digital-life://app-update-installing";

/// 单源清单检查超时。
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);
/// 安装包下载的整体超时：CDN 半挂（连上但不发数据）时不能无限停在某个百分比。
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(900);
/// 卡片里展示的更新说明上限（字符）。卡片自己用两行截断 + 展开滚动消化长文案。
const NOTES_MAX_CHARS: usize = 8000;
/// 进度事件的最小间隔字节数。
const PROGRESS_EMIT_STEP: u64 = 512 * 1024;
/// 更新安装失败的追加式诊断文件（应用日志目录下，不随下次启动覆盖）。
const INSTALL_FAILURE_LOG_FILE: &str = "update-install-failure.log";
/// 传给 NSIS 安装器的诊断路径与版本环境变量（安装退出后仍可读取）。
const UPDATE_DIAG_FILE_ENV: &str = "ADL_UPDATE_DIAG_FILE";
const UPDATE_FROM_VERSION_ENV: &str = "ADL_UPDATE_FROM_VERSION";
const UPDATE_TO_VERSION_ENV: &str = "ADL_UPDATE_TO_VERSION";

/// 由 `main.rs` 注册的托管状态。
#[derive(Default)]
pub struct UpdateState {
    /// 下载重入保护：重复点击/并发 IPC 只会启动一次下载。
    downloading: AtomicBool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub current_version: String,
    pub available: bool,
    pub version: Option<String>,
    /// 已按界面语言整理成纯文本（保留段落换行，卡片不渲染 Markdown）。
    pub notes: Option<String>,
    /// 插件给出的时间字符串（不保证 RFC 3339）；前端目前不渲染。
    pub published_at: Option<String>,
    pub source: Option<String>,
    /// 仅当**所有**来源都不可用时给出。
    pub error: Option<String>,
    /// 当前可用的最新版本是否已有校验通过的暂存安装包（重启后可直接安装）。
    pub downloaded: bool,
}

/// 启动时快速恢复的已暂存更新信息（不访问网络）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedUpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub published_at: Option<String>,
    pub source: String,
    pub downloaded_at: u64,
}

fn updater_pubkey() -> Result<String, AppError> {
    let config: serde_json::Value = serde_json::from_str(include_str!("../../tauri.conf.json"))
        .map_err(|error| AppError::Config(format!("invalid tauri.conf.json: {error}")))?;
    config
        .pointer("/plugins/updater/pubkey")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| AppError::Config("plugins.updater.pubkey missing in tauri.conf.json".into()))
}

fn storage_root(app: &AppHandle) -> std::path::PathBuf {
    app.state::<AppState>().storage.paths().root.clone()
}

fn install_failure_log_path(app: &AppHandle) -> std::path::PathBuf {
    app.state::<AppState>().log_manager.log_dir().join(INSTALL_FAILURE_LOG_FILE)
}

/// 追加一条安装失败诊断记录；安装器钩子以相同 KV 段格式写入同名文件。
fn append_install_failure_record(path: &Path, fields: &[(&str, &str)]) -> std::io::Result<()> {
    use std::io::Write;

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "[update-install-failure]")?;
    for (key, value) in fields {
        writeln!(file, "{key}={value}")?;
    }
    Ok(())
}

fn staged_info(staged: StagedUpdate, language: &str) -> StagedUpdateInfo {
    let notes = staged
        .meta
        .notes
        .as_deref()
        .map(|body| summarize_notes(body, language, NOTES_MAX_CHARS))
        .filter(|notes| !notes.is_empty());
    StagedUpdateInfo {
        version: staged.meta.version,
        notes,
        published_at: staged.meta.published_at,
        source: staged.meta.source,
        downloaded_at: staged.meta.downloaded_at,
    }
}

/// 只保留与 `target_version` 匹配的暂存包；不匹配的清理掉。
fn staged_matches_version(
    root: &Path,
    pubkey: &str,
    current_version: &str,
    target_version: &str,
) -> Result<bool, AppError> {
    let staged = load_staged_update(root, pubkey, current_version)?;
    match staged {
        Some(staged) if staged.meta.version == target_version => Ok(true),
        Some(_) => {
            update_stage::clear_staged_update(root);
            Ok(false)
        },
        None => Ok(false),
    }
}

/// 阻塞读取/校验暂存包，放到 blocking 线程池执行。
async fn load_staged_blocking(
    root: std::path::PathBuf,
    pubkey: String,
    current_version: String,
) -> Result<Option<StagedUpdate>, AppError> {
    tokio::task::spawn_blocking(move || load_staged_update(&root, &pubkey, &current_version))
        .await
        .map_err(|error| AppError::Internal(format!("staged update load join failed: {error}")))?
}

/// 阻塞读取/校验暂存包并核对目标版本，放到 blocking 线程池执行。
async fn staged_matches_version_blocking(
    root: std::path::PathBuf,
    pubkey: String,
    current_version: String,
    target_version: String,
) -> Result<bool, AppError> {
    tokio::task::spawn_blocking(move || {
        staged_matches_version(&root, &pubkey, &current_version, &target_version)
    })
    .await
    .map_err(|error| AppError::Internal(format!("staged update check join failed: {error}")))?
}

#[tauri::command]
pub async fn app_update_check(app: AppHandle, language: String) -> IpcResult<UpdateCheck> {
    let current_version = app.package_info().version.to_string();
    // 未发布阶段的开发构建没有可用的 `latest.json`：插件会对两个源各打一条 ERROR，
    // 把普通 dev 启动日志染红。开发构建直接返回「无更新」，发布构建保持真实检查。
    if cfg!(debug_assertions) {
        return ipc(Ok(UpdateCheck {
            current_version,
            available: false,
            version: None,
            notes: None,
            published_at: None,
            source: None,
            error: None,
            downloaded: false,
        }));
    }
    let outcome = resolve_update(&app).await;
    let check = match outcome {
        Ok(ResolveOutcome::Found(found)) => {
            let version = found.update.version.clone();
            let downloaded = match updater_pubkey() {
                Ok(pubkey) => {
                    let root = storage_root(&app);
                    match staged_matches_version_blocking(
                        root,
                        pubkey,
                        current_version.clone(),
                        version.clone(),
                    )
                    .await
                    {
                        Ok(downloaded) => downloaded,
                        Err(error) => {
                            tracing::warn!(%error, "[update] failed to inspect staged update");
                            false
                        },
                    }
                },
                Err(error) => {
                    tracing::warn!(%error, "[update] failed to load updater pubkey");
                    false
                },
            };
            UpdateCheck {
                current_version,
                available: true,
                version: Some(version),
                notes: found
                    .update
                    .body
                    .as_deref()
                    .map(|body| summarize_notes(body, &language, NOTES_MAX_CHARS))
                    .filter(|notes| !notes.is_empty()),
                published_at: found.update.date.as_ref().map(|date| date.to_string()),
                source: Some(found.source.to_string()),
                error: None,
                downloaded,
            }
        },
        Ok(ResolveOutcome::UpToDate) => {
            let root = storage_root(&app);
            let _ =
                tokio::task::spawn_blocking(move || update_stage::clear_staged_update(&root)).await;
            UpdateCheck {
                current_version,
                available: false,
                version: None,
                notes: None,
                published_at: None,
                source: None,
                error: None,
                downloaded: false,
            }
        },
        Err(message) => UpdateCheck {
            current_version,
            available: false,
            version: None,
            notes: None,
            published_at: None,
            source: None,
            error: Some(message),
            downloaded: false,
        },
    };
    ipc(Ok(check))
}

/// 启动时恢复上次已下载但未安装的更新（只读暂存包，不访问网络）。
#[tauri::command]
pub async fn app_update_staged(
    app: AppHandle,
    language: String,
) -> IpcResult<Option<StagedUpdateInfo>> {
    let current_version = app.package_info().version.to_string();
    let root = storage_root(&app);
    let pubkey = match updater_pubkey() {
        Ok(pubkey) => pubkey,
        Err(error) => return ipc(Err(error)),
    };
    let app_name = app.package_info().name.clone();
    let temp_dir = std::env::temp_dir();
    let loaded =
        match tokio::task::spawn_blocking(move || -> Result<Option<StagedUpdate>, AppError> {
            update_stage::cleanup_legacy_temp_updaters(&temp_dir, &app_name);
            load_staged_update(&root, &pubkey, &current_version)
        })
        .await
        {
            Ok(result) => result,
            Err(error) => {
                Err(AppError::Internal(format!("staged update load join failed: {error}")))
            },
        };
    ipc(loaded.map(|staged| staged.map(|staged| staged_info(staged, &language))))
}

#[tauri::command]
pub async fn app_update_download(app: AppHandle) -> IpcResult<()> {
    let state = app.state::<UpdateState>();
    if state.downloading.swap(true, Ordering::SeqCst) {
        return ipc(Err(AppError::InvalidInput("update download already in progress".into())));
    }
    let result = download_inner(&app).await;
    state.downloading.store(false, Ordering::SeqCst);
    ipc(result)
}

async fn download_inner(app: &AppHandle) -> Result<(), AppError> {
    let candidates = match resolve_update(app).await {
        Ok(ResolveOutcome::Found(found)) => {
            // 只回落到**同一个版本**：不同版本的备用源会让「卡片显示 v0.3.0、实际装 v0.2.0」。
            let target_version = found.update.version.clone();
            let mut candidates: Vec<(Update, &'static str)> = vec![(found.update, found.source)];
            candidates.extend(
                found.alternates.into_iter().filter(|(update, _)| update.version == target_version),
            );
            candidates
        },
        Ok(ResolveOutcome::UpToDate) => {
            return Err(AppError::NotFound("no update available".into()));
        },
        Err(message) => return Err(AppError::Network(message)),
    };

    let pubkey = updater_pubkey()?;
    let root = storage_root(app);
    // 逐个来源尝试：清单版本更高的源附件 404/被墙时，回落到另一源的同一版本。
    let mut last_error = None;
    for (update, source) in candidates {
        let progress_app = app.clone();
        let mut downloaded: u64 = 0;
        let mut emitted: u64 = 0;
        let attempt = tokio::time::timeout(
            DOWNLOAD_TIMEOUT,
            update.download(
                move |chunk_len: usize, total: Option<u64>| {
                    downloaded = downloaded.saturating_add(chunk_len as u64);
                    let is_last = total.is_some_and(|total| downloaded >= total);
                    if is_last || downloaded.saturating_sub(emitted) >= PROGRESS_EMIT_STEP {
                        emitted = downloaded;
                        let _ = progress_app.emit(
                            PROGRESS_EVENT,
                            serde_json::json!({ "downloaded": downloaded, "total": total }),
                        );
                    }
                },
                || {},
            ),
        )
        .await;

        match attempt {
            Ok(Ok(bytes)) => {
                let input = StageUpdateInput {
                    version: update.version.clone(),
                    source: source.to_string(),
                    notes: update.body.clone(),
                    published_at: update.date.as_ref().map(|date| date.to_string()),
                    signature: update.signature.clone(),
                };
                let root = root.clone();
                let pubkey = pubkey.clone();
                let staged = tokio::task::spawn_blocking(move || {
                    stage_update(&root, &pubkey, input, &bytes)
                })
                .await
                .map_err(|error| {
                    AppError::Internal(format!("update staging join failed: {error}"))
                })?;
                staged.map(|_| ())?;
                return Ok(());
            },
            Ok(Err(error)) => last_error = Some(error.to_string()),
            Err(_) => last_error = Some("download timed out".into()),
        }
    }

    Err(AppError::Network(format!(
        "download failed: {}",
        last_error.unwrap_or_else(|| "no candidate".into())
    )))
}

/// 安装已暂存的更新。Windows 上启动安装器后退出当前进程。
///
/// 安装器由 `update_stage` 的校验后文件直接启动（不再经插件重新解出临时副本）；
/// 启动成功后隐藏窗口、结束 sidecar 并退出，安装器钩子会等待文件解锁后覆盖文件。
#[tauri::command]
pub async fn app_update_install(app: AppHandle) -> IpcResult<()> {
    let current_version = app.package_info().version.to_string();
    let pubkey = match updater_pubkey() {
        Ok(pubkey) => pubkey,
        Err(error) => return ipc(Err(error)),
    };
    let root = storage_root(&app);
    let staged = match load_staged_blocking(root, pubkey, current_version.clone()).await {
        Ok(Some(staged)) => staged,
        Ok(None) => return ipc(Err(AppError::NotFound("no downloaded update".into()))),
        Err(error) => return ipc(Err(error)),
    };

    let _ = app.emit(INSTALLING_EVENT, serde_json::json!({}));
    let diag_path = install_failure_log_path(&app);
    match launch_installer(&staged.path, &diag_path, &current_version, &staged.meta.version) {
        Ok(()) => {
            if let Some(window) = app.get_window("main") {
                let _ = window.hide();
            }
            let ad_server = app.state::<AppState>().ad_server.clone();
            let _ = tokio::task::spawn_blocking(move || ad_server.terminate()).await;
            tracing::info!(
                version = %staged.meta.version,
                "[update] installer launched; exiting app"
            );
            std::process::exit(0)
        },
        Err(error) => {
            let message = error.to_string();
            if let Err(write_error) = append_install_failure_record(
                &diag_path,
                &[
                    ("stage", "launch"),
                    ("fromVersion", current_version.as_str()),
                    ("toVersion", staged.meta.version.as_str()),
                    ("error", message.as_str()),
                ],
            ) {
                tracing::warn!(
                    error = %write_error,
                    path = %diag_path.display(),
                    "[update] failed to record installer launch failure"
                );
            }
            tracing::error!(%error, "[update] failed to launch staged installer");
            ipc(Err(error))
        },
    }
}

#[cfg(windows)]
fn installer_launch_params<I>(args: I) -> std::ffi::OsString
where
    I: IntoIterator<Item = std::ffi::OsString>,
{
    use std::ffi::OsString;

    let mut params = OsString::from("/P /UPDATE /R /ARGS");
    for arg in args {
        params.push(" ");
        params.push(escape_nsis_current_exe_arg(arg));
    }
    params
}

#[cfg(windows)]
fn installer_command(
    path: &Path,
    params: &std::ffi::OsStr,
    diag_path: &Path,
    from_version: &str,
    to_version: &str,
) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    let mut command = Command::new(path);
    command.raw_arg(params);
    command
        .env(UPDATE_DIAG_FILE_ENV, diag_path)
        .env(UPDATE_FROM_VERSION_ENV, from_version)
        .env(UPDATE_TO_VERSION_ENV, to_version);
    command
}

#[cfg(windows)]
fn launch_installer(
    path: &Path,
    diag_path: &Path,
    from_version: &str,
    to_version: &str,
) -> Result<(), AppError> {
    let params = installer_launch_params(std::env::args_os().skip(1));
    installer_command(path, &params, diag_path, from_version, to_version)
        .spawn()
        .map(|_| ())
        .map_err(|error| AppError::Internal(format!("failed to launch update installer: {error}")))
}

/// 按 Tauri 插件的 NSIS 参数转义口径转义转发给重开应用的参数。
/// Adapted from `tauri-plugin-updater` 2.12.0 `escape_nsis_current_exe_arg` (MIT OR Apache-2.0).
#[cfg(windows)]
fn escape_nsis_current_exe_arg(arg: impl AsRef<std::ffi::OsStr>) -> std::ffi::OsString {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    let arg = arg.as_ref();
    let mut cmd: Vec<u16> = Vec::new();
    let quote = arg.as_encoded_bytes().iter().any(|c| *c == b' ' || *c == b'\t' || *c == b'/')
        || arg.is_empty();
    if quote {
        cmd.push('"' as u16);
    }
    let mut backslashes: usize = 0;
    for x in arg.encode_wide() {
        if x == '\\' as u16 {
            backslashes += 1;
        } else {
            if x == '"' as u16 {
                cmd.extend((0..=backslashes).map(|_| '\\' as u16));
            }
            backslashes = 0;
        }
        cmd.push(x);
    }
    if quote {
        cmd.extend((0..backslashes).map(|_| '\\' as u16));
        cmd.push('"' as u16);
    }
    std::ffi::OsString::from_wide(&cmd)
}

#[cfg(not(windows))]
fn launch_installer(
    _path: &Path,
    _diag_path: &Path,
    _from_version: &str,
    _to_version: &str,
) -> Result<(), AppError> {
    Err(AppError::Internal("staged update installer launch is only implemented on Windows".into()))
}

enum ResolveOutcome {
    UpToDate,
    Found(Box<ResolveFound>),
}

struct ResolveFound {
    source: &'static str,
    update: Update,
    /// 备用来源（同一次检查里其它回答「有更新」的来源，按版本降序）。
    alternates: Vec<(Update, &'static str)>,
}

/// 依次检查所有来源，按 `adl_update::decide` 合并结论：
/// 任一来源报「有更新」→ 取最高版本；否则只要有一源说「已是最新」就是已是最新；
/// 全部不可用才返回 `Err`。
async fn resolve_update(app: &AppHandle) -> Result<ResolveOutcome, String> {
    let mut results: Vec<Result<Option<Update>, String>> = Vec::new();
    for source in UPDATE_SOURCES {
        results.push(check_one(app, source).await);
    }

    let states: Vec<SourceState<'_>> = results
        .iter()
        .map(|result| match result {
            Ok(Some(update)) => SourceState::Update(update.version.as_str()),
            Ok(None) => SourceState::UpToDate,
            Err(_) => SourceState::Unavailable,
        })
        .collect();

    match decide(&states) {
        Decision::UpToDate => Ok(ResolveOutcome::UpToDate),
        Decision::Unavailable => {
            let messages: Vec<String> =
                results.iter().filter_map(|result| result.as_ref().err().cloned()).collect();
            Err(messages.join(" | "))
        },
        Decision::Found(index) => {
            // 取出所有「有更新」的来源，索引对应 `decide` 的选择；保留各自清单来源供暂存记录。
            let mut updates: Vec<Option<(Update, &'static str)>> = results
                .into_iter()
                .zip(UPDATE_SOURCES.iter())
                .map(|(result, source)| result.ok().flatten().map(|update| (update, *source)))
                .collect();
            let Some((best_update, best_source)) =
                updates.get_mut(index).and_then(|slot| slot.take())
            else {
                return Err("update selection failed".into());
            };
            // 其它来源按版本降序排队，下载失败时依次回落（同一版本最常见）。
            let mut alternates: Vec<(Update, &'static str)> =
                updates.into_iter().flatten().collect();
            alternates.sort_by(|(left, _), (right, _)| {
                if is_newer(&left.version, &right.version) {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                }
            });
            Ok(ResolveOutcome::Found(Box::new(ResolveFound {
                source: best_source,
                update: best_update,
                alternates,
            })))
        },
    }
}

async fn check_one(app: &AppHandle, source: &str) -> Result<Option<Update>, String> {
    let url = Url::parse(source).map_err(|error| error.to_string())?;
    // 显式钉住目标平台键：清单里必须存在 `windows-x86_64` 这类条目，否则插件会判「已是最新」。
    let target = target_key(std::env::consts::OS, std::env::consts::ARCH)
        .map_err(|error| error.to_string())?;
    let builder = apply_proxy(app, app.updater_builder())?;
    let builder = builder.target(target).endpoints(vec![url]).map_err(|error| error.to_string())?;
    builder
        .timeout(CHECK_TIMEOUT)
        .build()
        .map_err(|error| error.to_string())?
        .check()
        .await
        .map_err(|error| error.to_string())
}

/// 让更新请求沿用应用的代理设置。
///
/// 与 `adl-download-source` 的差异（有据保留）：这里不实现 `no_proxy` 与自动直连回退——
/// `UpdaterBuilder` 只接受单个代理 URL，做不到按目标匹配/回退；手动模式端点解析失败时
/// 选择直连而不是整体失败，避免一个可选字段写错就让「检查更新」永久报错。
fn apply_proxy(app: &AppHandle, builder: UpdaterBuilder) -> Result<UpdaterBuilder, String> {
    let state = app.state::<AppState>();
    let Ok(config) = adl_download_source::load(&state.storage.paths().root) else {
        return Ok(builder);
    };
    match config.proxy.mode {
        adl_download_source::ProxyMode::None => Ok(builder.no_proxy()),
        adl_download_source::ProxyMode::Manual => {
            // https 只认 https_proxy：不做跨字段回退（与 download-source 同语义）。
            match config.proxy.https_proxy.as_deref().and_then(|value| Url::parse(value).ok()) {
                Some(url) => Ok(builder.proxy(url)),
                None => Ok(builder.no_proxy()),
            }
        },
        adl_download_source::ProxyMode::Auto => Ok(builder),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::{OsStr, OsString};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP_ROOT: AtomicU64 = AtomicU64::new(0);

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(label: &str) -> Self {
            let id = NEXT_TEMP_ROOT.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir()
                .join(format!("adl-update-command-test-{label}-{}-{id}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create temp root");
            Self(path)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn is_newer_used_for_alternate_ordering() {
        assert!(is_newer("0.2.0", "0.1.9"));
    }

    #[test]
    fn updater_pubkey_reads_configured_public_key() {
        let pubkey = updater_pubkey().expect("pubkey");
        assert!(pubkey.len() > 40);
    }

    #[test]
    fn append_install_failure_record_creates_and_appends_diagnosis_blocks() {
        let temp = TempRoot::new("install-failure-log");
        let path = temp.0.join("logs").join(INSTALL_FAILURE_LOG_FILE);
        append_install_failure_record(
            &path,
            &[("stage", "launch"), ("fromVersion", "0.1.0"), ("error", "spawn failed")],
        )
        .expect("first record");
        append_install_failure_record(
            &path,
            &[
                ("stage", "preinstall"),
                ("lockedFile", "D:\\Adlo\\adlo.exe"),
                ("toVersion", "0.2.0"),
            ],
        )
        .expect("second record");

        let content = std::fs::read_to_string(&path).expect("read diagnosis log");
        assert_eq!(content.matches("[update-install-failure]").count(), 2);
        assert!(content.contains("stage=launch"));
        assert!(content.contains("error=spawn failed"));
        assert!(content.contains("stage=preinstall"));
        assert!(content.contains("lockedFile=D:\\Adlo\\adlo.exe"));
        assert!(content.contains("toVersion=0.2.0"));
    }

    #[test]
    #[cfg(windows)]
    fn installer_command_passes_diagnosis_path_and_versions() {
        let diag_path = Path::new("C:\\logs\\update-install-failure.log");
        let command = installer_command(
            Path::new("installer.exe"),
            OsStr::new("/P"),
            diag_path,
            "0.1.0",
            "0.2.0",
        );
        let envs: std::collections::HashMap<OsString, Option<OsString>> = command
            .get_envs()
            .map(|(key, value)| (key.to_os_string(), value.map(|v| v.to_os_string())))
            .collect();
        let value_of =
            |name: &str| envs.get(&OsString::from(name)).cloned().flatten().unwrap_or_default();
        assert_eq!(
            value_of(UPDATE_DIAG_FILE_ENV),
            OsString::from("C:\\logs\\update-install-failure.log")
        );
        assert_eq!(value_of(UPDATE_FROM_VERSION_ENV), OsString::from("0.1.0"));
        assert_eq!(value_of(UPDATE_TO_VERSION_ENV), OsString::from("0.2.0"));
    }

    #[test]
    fn staged_matches_version_keeps_matching_package_and_clears_other_cases() {
        let temp = TempRoot::new("staged-match");
        let pubkey = update_stage::test_support::pubkey_b64();
        update_stage::test_support::stage_fixture(&temp.0, "1.0.0");
        assert!(staged_matches_version(&temp.0, &pubkey, "0.9.0", "1.0.0").expect("match"));
        assert!(temp.0.join("updates").join("installer.exe").exists());

        assert!(!staged_matches_version(&temp.0, &pubkey, "0.9.0", "1.1.0").expect("mismatch"));
        assert!(!temp.0.join("updates").exists());

        update_stage::test_support::stage_fixture(&temp.0, "1.0.0");
        assert!(!staged_matches_version(&temp.0, &pubkey, "1.0.0", "1.0.0").expect("stale"));
        assert!(!temp.0.join("updates").exists());
    }

    #[test]
    #[cfg(windows)]
    fn escape_nsis_current_exe_arg_matches_plugin_vectors() {
        use std::ffi::OsStr;

        let cases = [
            "something",
            "--flag",
            "--empty=",
            "--arg=value",
            "some space",
            "--arg value",
            "--arg=unwrapped space",
            "--arg=\"wrapped\"",
            "--arg=\"wrapped space\"",
            "--arg=midword\"wrapped space\"",
            "",
        ];
        let cases_escaped = [
            "something",
            "--flag",
            "--empty=",
            "--arg=value",
            "\"some space\"",
            "\"--arg value\"",
            "\"--arg=unwrapped space\"",
            "--arg=\\\"wrapped\\\"",
            "\"--arg=\\\"wrapped space\\\"\"",
            "\"--arg=midword\\\"wrapped space\\\"\"",
            "\"\"",
        ];
        assert_eq!(cases.len(), cases_escaped.len());
        for (orig, escaped) in cases.iter().zip(cases_escaped) {
            assert_eq!(escape_nsis_current_exe_arg(OsStr::new(orig)), OsString::from(escaped));
        }
    }

    #[test]
    #[cfg(windows)]
    fn installer_launch_params_sets_flags_and_escapes_forwarded_args() {
        let params = installer_launch_params([
            OsString::from("--log-level"),
            OsString::from("debug mode"),
            OsString::from("/update"),
        ]);
        assert_eq!(
            params,
            OsString::from("/P /UPDATE /R /ARGS --log-level \"debug mode\" \"/update\"")
        );
    }

    #[test]
    fn installer_hooks_wait_for_every_bundled_resource_and_sidecar() {
        let hooks = include_str!("../../installer-hooks.nsh");
        assert!(hooks.contains("ADL_SIDECAR_IMAGE"));
        let preinstall = hooks
            .split("!macro NSIS_HOOK_PREINSTALL")
            .nth(1)
            .and_then(|rest| rest.split("!macroend").next())
            .expect("PREINSTALL macro body");
        let preinstall_wait_lines: Vec<&str> = preinstall
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("!insertmacro ADL_WAIT_FILE_UNLOCKED "))
            .collect();

        let config: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).expect("tauri.conf.json");
        let resources = config["bundle"]["resources"].as_array().expect("bundle.resources array");
        let resource_targets: Vec<String> = resources
            .iter()
            .map(|resource| {
                let resource = resource.as_str().expect("resource string");
                format!("$INSTDIR\\{}", resource.replace('/', "\\"))
            })
            .collect();

        let mut expected_preinstall = vec![
            "$INSTDIR\\${MAINBINARYNAME}.exe".to_string(),
            "$INSTDIR\\adl-server.exe".to_string(),
            "$INSTDIR\\ghostty-vt.dll".to_string(),
            "$INSTDIR\\uninstall.exe".to_string(),
        ];
        expected_preinstall.extend(resource_targets.iter().cloned());
        assert_eq!(
            preinstall_wait_lines.len(),
            expected_preinstall.len(),
            "PREINSTALL must wait for the exact target file set"
        );
        for target in &expected_preinstall {
            assert!(
                preinstall_wait_lines.iter().any(|line| {
                    line.contains(target.as_str()) && line.ends_with("adl_preinstall_timeout")
                }),
                "PREINSTALL must wait for {target} with the preinstall timeout label"
            );
        }
        assert!(
            preinstall
                .lines()
                .map(str::trim)
                .any(|line| line.starts_with("nsExec::Exec")
                    && line.contains("${ADL_SIDECAR_IMAGE}")),
            "PREINSTALL must stop the configured sidecar image"
        );
        assert!(
            preinstall.contains("adl_preinstall_timeout:")
                && preinstall.contains("ADL_RECORD_UPDATE_FAILURE preinstall")
                && preinstall.contains("MessageBox MB_OK|MB_ICONSTOP")
                && preinstall.contains("Quit"),
            "PREINSTALL timeout branch must record diagnosis, report and quit"
        );
        assert!(
            preinstall.find("ADL_RECORD_UPDATE_FAILURE preinstall")
                < preinstall.find("MessageBox MB_OK|MB_ICONSTOP"),
            "PREINSTALL must persist the locked file before showing the modal dialog"
        );
        assert!(
            hooks.contains("ReadEnvStr $R8 \"ADL_UPDATE_DIAG_FILE\"")
                && hooks.contains("ADL_UPDATE_FROM_VERSION")
                && hooks.contains("ADL_UPDATE_TO_VERSION")
                && hooks.contains("FileOpen $R9 $R8 a")
                && hooks.contains("[update-install-failure]"),
            "installer diagnostics macro must append the env-selected log with failure context"
        );

        let preuninstall = hooks
            .split("!macro NSIS_HOOK_PREUNINSTALL")
            .nth(1)
            .and_then(|rest| rest.split("!macroend").next())
            .expect("PREUNINSTALL macro body");
        let preuninstall_wait_lines: Vec<&str> = preuninstall
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("!insertmacro ADL_WAIT_FILE_UNLOCKED "))
            .collect();
        let mut expected_preuninstall =
            vec!["$INSTDIR\\adl-server.exe".to_string(), "$INSTDIR\\ghostty-vt.dll".to_string()];
        expected_preuninstall.extend(resource_targets);
        assert_eq!(
            preuninstall_wait_lines.len(),
            expected_preuninstall.len(),
            "PREUNINSTALL must wait for the exact target file set"
        );
        for target in &expected_preuninstall {
            assert!(
                preuninstall_wait_lines.iter().any(|line| {
                    line.contains(target.as_str()) && line.ends_with("adl_preuninstall_timeout")
                }),
                "PREUNINSTALL must wait for {target} with the preuninstall timeout label"
            );
        }
        assert!(
            preuninstall.contains("adl_preuninstall_timeout:")
                && preuninstall.contains("ADL_RECORD_UPDATE_FAILURE preuninstall")
                && preuninstall.contains("MessageBox MB_OK|MB_ICONSTOP")
                && preuninstall.contains("Quit"),
            "PREUNINSTALL timeout branch must record diagnosis, report and quit"
        );
    }
}
