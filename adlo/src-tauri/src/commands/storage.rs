use crate::commands::ipc;
use crate::state::AppState;
use adl_errors::AppError;
use adl_kernel::storage as st;
use adl_types::IpcResult;
use adl_workspace::tree_cache_store::{
    TreeCacheOptions, TreeCacheStats, TreeCacheStore, validate_tree_cache_ttl,
};
use tauri::{AppHandle, State};

/// 成功值包 `IpcResult` 信封（与 `download_*` 等命令的 `Ok(ipc(Ok(..)))` 同构的简写）。
fn ok_ipc<T>(value: T) -> Result<IpcResult<T>, AppError> {
    Ok(ipc(Ok(value)))
}

/// 状态快照在 blocking 线程执行 —— Tauri 同步命令在调用线程（WebView2 UI 线程）
/// 内联执行，全部分类目录遍历（dsh-versions 下 6 万级文件）会把窗口卡成
/// "未响应"（事项 9 根因：cdb 取证主线程停在 `dir_usage_limited` 的 `metadata`）。
/// 命令层只做 `spawn_blocking` 转发；快照纯构造在 `adl_kernel::storage::status_snapshot`。
#[tauri::command]
pub async fn storage_get_status(
    state: State<'_, AppState>,
) -> Result<IpcResult<st::StorageStatus>, AppError> {
    let svc = state.storage.clone();
    let status = tokio::task::spawn_blocking(move || st::status_snapshot(&svc))
        .await
        .map_err(|e| AppError::Internal(format!("storage status join failed: {e}")))?;
    ok_ipc(status)
}

#[tauri::command]
pub async fn storage_scan_foreign_cmd(
    state: State<'_, AppState>,
) -> Result<IpcResult<Vec<st::ForeignScanDto>>, AppError> {
    // 同 `storage_get_status`：全树扫描进 blocking 线程，不占 UI 线程。
    let paths = state.storage.paths().clone();
    let out = tokio::task::spawn_blocking(move || st::foreign_scan_dtos(&paths))
        .await
        .map_err(|e| AppError::Internal(format!("storage foreign-scan join failed: {e}")))?;
    ok_ipc(out)
}

#[tauri::command]
pub async fn storage_preflight_cmd(
    state: State<'_, AppState>,
    patch: st::StoragePathPatch,
) -> Result<IpcResult<st::PreflightDto>, AppError> {
    let selection = st::patch_to_selection(&patch)?;
    ok_ipc(run_preflight_off_thread(&state, selection).await?)
}

/// 预检核心（命令与内部调用共用，避免 `IpcResult` 解包/重包）。
/// 输入全为 owned 快照：调用方在命令线程取值，目录 walks 在 blocking 线程执行。
/// 接收已解析的 `selection`，调用方只解析一次。
async fn run_preflight_off_thread(
    state: &AppState,
    selection: st::StorageSelection,
) -> Result<st::PreflightDto, AppError> {
    let defaults = state.storage_defaults.clone();
    let from = state.storage.paths().clone();
    let dl = state.download_manager.clone();
    tokio::task::spawn_blocking(move || {
        let to = st::StoragePaths::resolve(&selection, &defaults);
        // 可用空间经 `DownloadManager::available_space_bytes`（B3）获取；探测失败按 0 处理。
        st::preflight_dto(&from, &to, |root| dl.available_space_bytes(root).ok())
    })
    .await
    .map_err(|e| AppError::Internal(format!("storage preflight join failed: {e}")))
}

#[tauri::command]
pub async fn storage_set_paths(
    state: State<'_, AppState>,
    patch: st::StoragePathPatch,
    apply_now: bool,
) -> Result<IpcResult<st::StorageApplyResult>, AppError> {
    let to = st::patch_to_selection(&patch)?;
    // 预检（含磁盘空间）；有硬错误则拒绝写入（直接调核心，不经 IpcResult 解包）。
    let preflight = run_preflight_off_thread(&state, to.clone()).await?;
    if !preflight.ok {
        return ok_ipc(st::StorageApplyResult { restart_required: false, preflight });
    }
    let mut locator = st::load_locator();
    locator.pending_migration = Some(st::PendingMigration {
        from: locator.selection.clone(),
        to,
        retain_source: patch.retain_source,
        requested_at: adl_types::now_ms(),
        failed: false,
        error: None,
    });
    st::save_locator(&locator)?;

    // 不在命令内重启：迁移在下次启动、DB 打开前执行。`restart_required` 告知前端
    // 是否应随即调用 `app_restart`。这样避免了「发散调用后返回」的不可达代码。
    ok_ipc(st::StorageApplyResult { restart_required: apply_now, preflight })
}

#[tauri::command]
pub fn storage_cancel_pending(_state: State<'_, AppState>) -> Result<IpcResult<()>, AppError> {
    let mut locator = st::load_locator();
    locator.pending_migration = None;
    st::save_locator(&locator)?;
    ok_ipc(())
}

/// TreeCache 落盘目录：与 `storage_get_status` 同源（`state.storage.paths()`，
/// 回落 `paths.root`——locator 无 root 时即 `defaults.root`，壳层为 `app_data_dir()`）。
/// 优先级：
/// 1. `ADL_TREE_CACHE_DIR` 绝对覆盖（测试注入/运维，与 L2 `tree_cache_dir()` 同口径；
///    运维覆盖需指向可写目录，此处不做包含校验——能设进程环境者与进程同权）；
/// 2. `paths.tree_cache_store_dir()`（`tree-cache.db` 父目录；相对路径回 None，防 CWD 漂移建库）；
/// 3. 绝对统一根；仍非绝对则 `InvalidInput` 拒绝建库（fail-loud：前端区段不渲染，
///    仅相对路径配置时触发，正常部署恒为绝对路径）。
///
/// stats 在此建空库与旧 `Some` 分支行为一致（`TreeCacheStore::open` 含建库；
/// options/clear 本就需建库写语义，故不做只读 open）。
fn tree_cache_dir_from_state(state: &AppState) -> Result<std::path::PathBuf, AppError> {
    if let Some(dir) = adl_workspace::tree_cache_dir_env_override() {
        return Ok(dir);
    }
    let paths = state.storage.paths();
    paths
        .tree_cache_store_dir()
        .or_else(|| paths.root.is_absolute().then(|| paths.root.clone()))
        .ok_or_else(|| AppError::InvalidInput("tree-cache directory is not absolute".to_string()))
}

/// 工作区树缓存统计（设置页展示用），与服务端 `POST /storage/tree-cache/stats` 同语义。
#[tauri::command]
pub async fn storage_tree_cache_stats(
    state: State<'_, AppState>,
) -> Result<IpcResult<TreeCacheStats>, AppError> {
    // 与核心数据路径同一真源：不再走 `tree_cache_dir()`（壳层无 `--data-dir` 且
    // locator 缺 root 时回 None → 空表零值，与磁盘 3.8MB 文件不一致）。
    let dir = tree_cache_dir_from_state(&state)?;
    let stats = tokio::task::spawn_blocking(move || -> Result<TreeCacheStats, AppError> {
        TreeCacheStore::open(&dir)?.stats()
    })
    .await
    .map_err(|e| AppError::Internal(format!("spawn_blocking failed: {e}")))??;
    Ok(ipc(Ok(stats)))
}

/// 工作区树缓存开关/TTL 写入（参数信封 `{ opts }`，与 `tauri-bridge` 的
/// `invokeIpc(…, { opts })` 对应）；`ttl_minutes` 越界报 `InvalidInput`。
#[tauri::command]
pub async fn storage_tree_cache_options(
    state: State<'_, AppState>,
    opts: TreeCacheOptions,
) -> Result<IpcResult<()>, AppError> {
    validate_tree_cache_ttl(opts.ttl_minutes)?;
    let dir = tree_cache_dir_from_state(&state)?;
    tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        TreeCacheStore::open(&dir)?.set_options(opts.enabled, opts.ttl_minutes)?;
        Ok(())
    })
    .await
    .map_err(|e| AppError::Internal(format!("spawn_blocking failed: {e}")))??;
    ok_ipc(())
}

/// 清除全部树缓存行（元数据开关/TTL 保留），与服务端 `POST /storage/tree-cache/clear` 同语义。
#[tauri::command]
pub async fn storage_tree_cache_clear(
    state: State<'_, AppState>,
) -> Result<IpcResult<()>, AppError> {
    let dir = tree_cache_dir_from_state(&state)?;
    tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        TreeCacheStore::open(&dir)?.clear()?;
        Ok(())
    })
    .await
    .map_err(|e| AppError::Internal(format!("spawn_blocking failed: {e}")))??;
    ok_ipc(())
}

/// 重启应用。前端在 `storage_set_paths` 返回 `restartRequired == true` 后调用。
/// 从不返回（进程重启），签名仍包 `IpcResult` 以与其它存储命令统一。
#[tauri::command]
pub fn app_restart(app: AppHandle) -> Result<IpcResult<()>, AppError> {
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wire-format lock: shell DTOs come from the shared kernel contract and
    /// keep camelCase keys for cross-mode parity with adl-server.
    #[test]
    fn shared_dtos_serialize_with_camel_case_keys() {
        let status = st::StorageStatus {
            mode: "unified".into(),
            root: "/r".into(),
            default_root: "/d".into(),
            categories: vec![],
            locator_path: "/l".into(),
            pending: Some(st::PendingDto { failed: false, error: None }),
            last_report: Some(st::StorageReportDto {
                at: 1,
                ok: true,
                switched: true,
                moved_files: 0,
                moved_bytes: 0,
                removed_dirs: vec![],
                kept_dirs: vec![st::KeptDirDto { path: "/k".into(), foreign_files: vec![] }],
                retained: false,
                error: None,
            }),
        };
        let v = serde_json::to_value(status).unwrap();
        assert!(v.get("defaultRoot").is_some());
        assert!(v.get("locatorPath").is_some());
        assert!(v["lastReport"].get("keptDirs").is_some());
        assert!(v["lastReport"].get("movedFiles").is_some());

        let preflight = st::PreflightDto {
            ok: true,
            errors: vec![],
            warnings: vec![],
            total_files: 3,
            total_bytes: 9,
            free_bytes: 0,
        };
        let v = serde_json::to_value(preflight).unwrap();
        assert!(v.get("totalFiles").is_some());
        assert!(v.get("totalBytes").is_some());
        assert!(v.get("freeBytes").is_some());

        let apply = st::StorageApplyResult {
            restart_required: true,
            preflight: st::PreflightDto {
                ok: true,
                errors: vec![],
                warnings: vec![],
                total_files: 0,
                total_bytes: 0,
                free_bytes: 0,
            },
        };
        let v = serde_json::to_value(apply).unwrap();
        assert!(v.get("restartRequired").is_some());
        assert!(v.get("preflight").is_some());
    }

    #[test]
    fn path_patch_deserializes_camel_case_with_defaults() {
        let patch: st::StoragePathPatch = serde_json::from_str(r#"{"mode":"unified"}"#).unwrap();
        assert!(patch.root.is_none());
        assert!(patch.categories.is_empty());
        assert!(!patch.retain_source);

        let patch: st::StoragePathPatch =
            serde_json::from_str(r#"{"mode":"per_category","retainSource":true}"#).unwrap();
        assert!(patch.retain_source);
    }
}
