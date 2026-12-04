//! 插件规范文档的宿主本地副本。
//!
//! 目的：插件面板「更多操作 → 打开插件开发文档」要在 Adlo 右侧文件面板打开一个
//! **宿主本地的真实文件**（用户在资源管理器里也能直接看到并阅读），而不是外链仓库。
//!
//! 因此把仓库内的 `docs/plugin-spec/SPEC.md` 编译期嵌入二进制（单一真源，不会与仓库
//! 文档漂移），首次使用时写到 `<数据根>/docs/plugin-spec/SPEC.md` 并返回绝对路径。
//! 内容不同即刷新：应用升级带入新规范时，本机副本自动跟到最新。
//!
//! 只读契约：写入目标是宿主数据根下的自有目录，不碰用户的插件源目录，也不改登记表。

use std::path::PathBuf;

use crate::state::AppState;
use adl_errors::AppError;
use adl_types::IpcResult;

/// 仓库内规范正文；编译期嵌入，保证单一真源。
const PLUGIN_SPEC_MARKDOWN: &str = include_str!("../../../../docs/plugin-spec/SPEC.md");

/// 相对数据根的目标位置，与仓库布局保持一致，便于用户对照文档互链。
const SPEC_RELATIVE_PATH: &str = "docs/plugin-spec/SPEC.md";

/// 确保宿主持有一份最新的插件规范，并返回其绝对路径。
///
/// 幂等：目录不存在则创建；内容与内嵌版本一致时**不写盘**（只读比对，保留用户的 mtime）。
///
/// 只接受绝对数据根：调用方（`openFileOutsideWorkspaces` → `splitAbsolutePath`）
/// 按绝对路径解析，相对路径会落到进程 CWD 且被消费端拒绝——命令成功但用户看到
/// 打开失败。与同层 `tree_cache_dir_from_state` 的守卫同口径（fail-loud）。
fn ensure_local_plugin_spec(data_root: &std::path::Path) -> Result<PathBuf, AppError> {
    if !data_root.is_absolute() {
        return Err(AppError::InvalidInput(format!(
            "plugin spec data root is not absolute: {}",
            data_root.display()
        )));
    }
    let target = data_root.join(SPEC_RELATIVE_PATH);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            AppError::Io(format!("创建插件文档目录失败 {}：{error}", parent.display()))
        })?;
    }

    let up_to_date =
        std::fs::read_to_string(&target).is_ok_and(|existing| existing == PLUGIN_SPEC_MARKDOWN);
    if !up_to_date {
        std::fs::write(&target, PLUGIN_SPEC_MARKDOWN).map_err(|error| {
            AppError::Io(format!("写入插件文档失败 {}：{error}", target.display()))
        })?;
    }
    Ok(target)
}

/// `plugin_local_spec_doc`：返回宿主本地插件规范的绝对路径（不存在则落盘）。
///
/// 返回绝对路径而非内容：调用方用 `openFileOutsideWorkspaces` 在右侧文件面板打开，
/// 与「外部文件」同一条链路（不登记侧栏工作区、不落盘额外状态）。
#[tauri::command]
pub fn plugin_local_spec_doc(state: tauri::State<'_, AppState>) -> IpcResult<String> {
    crate::commands::ipc(
        ensure_local_plugin_spec(&state.storage.paths().root)
            .map(|path| path.to_string_lossy().into_owned()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "adl-plugin-spec-{tag}-{}-{}",
            std::process::id(),
            adl_types::now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn writes_the_spec_once_and_reports_a_stable_absolute_path() {
        let root = temp_root("write");
        let first = ensure_local_plugin_spec(&root).unwrap();
        assert!(first.is_file());
        assert!(first.ends_with("SPEC.md"));
        // 调用方按绝对路径解析（splitAbsolutePath 拒绝相对路径），必须如实返回。
        assert!(first.is_absolute());
        assert_eq!(std::fs::read_to_string(&first).unwrap(), PLUGIN_SPEC_MARKDOWN);

        // 幂等且不重写：把目标钉到一个远古时间戳再调用一次。
        // 若实现每次都写盘，mtime 会被刷新到「现在」；只比较两次 mtime 相等不够
        // （Windows 时钟粒度粗，重写可能落在同一 tick），因此先钉死基准时间。
        let pinned = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::File::options().write(true).open(&first).unwrap().set_modified(pinned).unwrap();
        let second = ensure_local_plugin_spec(&root).unwrap();
        assert_eq!(first, second);
        assert_eq!(std::fs::read_to_string(&second).unwrap(), PLUGIN_SPEC_MARKDOWN);
        assert_eq!(
            std::fs::metadata(&second).unwrap().modified().unwrap(),
            pinned,
            "up-to-date copy must not be rewritten (pinned mtime changed)"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_a_relative_data_root_instead_of_writing_into_the_cwd() {
        // 回归：数据根可被配成相对路径（storage preflight 允许），若照写会落到进程
        // CWD 并返回相对路径；消费端 splitAbsolutePath 拒绝 → 命令成功但打不开。
        let err = ensure_local_plugin_spec(std::path::Path::new("relative/root"));
        assert!(err.is_err(), "relative data root must be rejected");
    }

    #[test]
    fn refreshes_a_stale_local_copy() {
        let root = temp_root("stale");
        let target = ensure_local_plugin_spec(&root).unwrap();
        // 模拟旧版本留下的内容，再次调用应被内嵌版本覆盖。
        std::fs::write(&target, "# old spec\n").unwrap();
        let refreshed = ensure_local_plugin_spec(&root).unwrap();
        assert_eq!(std::fs::read_to_string(&refreshed).unwrap(), PLUGIN_SPEC_MARKDOWN);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn creates_missing_parent_directories() {
        let root = temp_root("nested");
        let path = ensure_local_plugin_spec(&root.join("fresh-root")).unwrap();
        assert!(path.parent().unwrap().is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }
}
