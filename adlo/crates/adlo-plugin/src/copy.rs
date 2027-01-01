//! 插件副本的落盘细节：复制、图标校验、目录替换/摘除与孤儿清理。
//!
//! 只处理文件系统，不认识登记表。替换先经过同级 `.trash-*`；未 `commit()` 的
//! [`DirGuard`] 在 `Drop` 中把旧副本挪回原位。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use crate::error::PluginError;
use crate::manifest::{Capability, Manifest};

/// 图标上限（字节）：64 KB。
const ICON_MAX_BYTES: u64 = 64 * 1024;

/// 孤儿目录的“成熟”阈值：短于它的暂存目录可能属于另一进程正在进行的安装。
/// 取 30 分钟，覆盖慢速磁盘上大目录的复制时间。
const ORPHAN_MIN_AGE: Duration = Duration::from_secs(30 * 60);

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// 当前实现用进程号与自增序号生成后缀。
pub(crate) fn unique_suffix() -> String {
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{}-{sequence}", std::process::id())
}

/// 递归复制插件目录。当前实现对符号链接报错，并拒绝解析后落在源目录之外的条目
/// （junction 与目录重定向会在此被拦下）。
///
/// 已知边界：当前实现不区分硬链接；源目录里的硬链接文件会被当作普通文件复制。
pub(crate) fn copy_tree(source: &Path, target: &Path) -> Result<(), PluginError> {
    let root = fs::canonicalize(source).map_err(|error| {
        PluginError::Io(format!("插件目录不可访问 {}：{error}", source.display()))
    })?;
    copy_node(source, &root, target)
}

fn copy_node(source: &Path, root: &Path, target: &Path) -> Result<(), PluginError> {
    let metadata = fs::symlink_metadata(source)
        .map_err(|error| PluginError::Io(format!("读取 {} 失败：{error}", source.display())))?;
    if metadata.file_type().is_symlink() {
        return Err(link_rejected(source));
    }
    if metadata.is_file() {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                PluginError::Io(format!("创建 {} 失败：{error}", parent.display()))
            })?;
        }
        fs::copy(source, target).map_err(|error| {
            PluginError::Io(format!(
                "复制 {} → {} 失败：{error}",
                source.display(),
                target.display()
            ))
        })?;
        return Ok(());
    }

    fs::create_dir_all(target)
        .map_err(|error| PluginError::Io(format!("创建 {} 失败：{error}", target.display())))?;
    let entries = fs::read_dir(source)
        .map_err(|error| PluginError::Io(format!("读取目录 {} 失败：{error}", source.display())))?;
    for entry in entries {
        let entry = entry.map_err(|error| PluginError::Io(format!("遍历插件目录失败：{error}")))?;
        let path = entry.path();
        // junction / 符号链接解析后可能指向源目录之外；以真实路径做包含性判断。
        let resolved = fs::canonicalize(&path)
            .map_err(|error| PluginError::Io(format!("解析 {} 失败：{error}", path.display())))?;
        if !resolved.starts_with(root) {
            return Err(link_rejected(&path));
        }
        copy_node(&path, root, &target.join(entry.file_name()))?;
    }
    Ok(())
}

fn link_rejected(path: &Path) -> PluginError {
    PluginError::InvalidInput(format!(
        "插件目录包含指向外部的链接，已拒绝导入：{}",
        path.display()
    ))
}

/// 确认清单引用的文件都在暂存目录里：入口页、内容脚本/样式、图标。
///
/// 只读形状无法发现“声明了但文件不存在”，这类错误留到导入时暴露，且不污染正式副本。
pub(crate) fn ensure_declared_files(
    staging: &Path,
    manifest: &Manifest,
) -> Result<(), PluginError> {
    if let Some(entry) = manifest.entry.as_ref() {
        require_file(staging, entry.as_str(), "entry.panel")?;
    }
    for capability in &manifest.capabilities {
        if let Capability::ContentScript { js, css, .. } = capability {
            require_file(staging, js.as_str(), "capabilities.js")?;
            if let Some(css) = css.as_ref() {
                require_file(staging, css.as_str(), "capabilities.css")?;
            }
        }
    }
    if let Some(icon) = manifest.icon.as_ref() {
        let metadata = require_file(staging, icon.as_str(), "icon")?;
        if metadata.len() > ICON_MAX_BYTES {
            return Err(PluginError::InvalidInput(format!(
                "清单字段 icon 不得超过 {} KB",
                ICON_MAX_BYTES / 1024
            )));
        }
    }
    Ok(())
}

fn require_file(
    staging: &Path,
    relative: &str,
    field: &str,
) -> Result<std::fs::Metadata, PluginError> {
    let path = staging.join(relative);
    fs::metadata(&path).map_err(|error| {
        PluginError::InvalidInput(format!(
            "清单字段 {field} 指向的文件不可用（{relative}）：{error}"
        ))
    })
}

/// 目录切换的守卫：持有期间新副本已就位、旧副本在 `.trash-*`。
///
/// - `commit()`：认为切换成功，删除旧副本。
/// - 未 commit 就 `Drop`（例如后续登记写入失败）：删除新副本并把旧副本挪回原位。
pub(crate) struct DirGuard {
    install_dir: PathBuf,
    trash: Option<PathBuf>,
    remove_install_on_drop: bool,
    committed: bool,
}

impl DirGuard {
    /// 把暂存目录换成正式副本，旧副本进 trash。
    pub(crate) fn swap_in(staging: &Path, install_dir: &Path) -> Result<Self, PluginError> {
        let trash = sibling_trash(install_dir)?;
        let had_previous = install_dir.exists();
        if had_previous {
            fs::rename(install_dir, &trash).map_err(|error| {
                PluginError::Io(format!(
                    "暂存旧插件副本失败 {}：{error}",
                    install_dir.display()
                ))
            })?;
        }

        if let Err(error) = fs::rename(staging, install_dir) {
            if had_previous {
                restore(&trash, install_dir);
            }
            return Err(PluginError::Io(format!(
                "落盘插件副本失败 {}：{error}",
                install_dir.display()
            )));
        }

        Ok(Self {
            install_dir: install_dir.to_path_buf(),
            trash: had_previous.then_some(trash),
            remove_install_on_drop: true,
            committed: false,
        })
    }

    /// 把正式副本移到 trash（用于卸载）；`commit()` 后 trash 被删除。
    pub(crate) fn detach(install_dir: &Path) -> Result<Self, PluginError> {
        let trash = sibling_trash(install_dir)?;
        fs::rename(install_dir, &trash).map_err(|error| {
            PluginError::Io(format!(
                "移出插件副本失败 {}：{error}",
                install_dir.display()
            ))
        })?;
        Ok(Self {
            install_dir: install_dir.to_path_buf(),
            trash: Some(trash),
            remove_install_on_drop: false,
            committed: false,
        })
    }

    /// 确认切换成功，清理 trash。
    pub(crate) fn commit(mut self) {
        self.committed = true;
        if let Some(trash) = self.trash.take() {
            if let Err(error) = fs::remove_dir_all(&trash) {
                tracing::warn!(
                    path = %trash.display(),
                    error = %error,
                    "清理插件旧副本失败，留待下次启动清理"
                );
            }
        }
    }
}

impl Drop for DirGuard {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        if self.remove_install_on_drop {
            if let Err(error) = fs::remove_dir_all(&self.install_dir) {
                tracing::warn!(
                    path = %self.install_dir.display(),
                    error = %error,
                    "回滚时清理新副本失败，留待下次启动清理"
                );
            }
        }
        if let Some(trash) = self.trash.take() {
            restore(&trash, &self.install_dir);
        }
    }
}

fn sibling_trash(install_dir: &Path) -> Result<PathBuf, PluginError> {
    let parent = install_dir.parent().ok_or_else(|| {
        PluginError::Io(format!("插件副本目录没有父目录：{}", install_dir.display()))
    })?;
    Ok(parent.join(format!(".trash-{}", unique_suffix())))
}

/// 回滚时把旧副本挪回原位；回滚本身失败只记录日志，不再掩盖原始错误。
fn restore(trash: &Path, install_dir: &Path) {
    if let Err(error) = fs::rename(trash, install_dir) {
        tracing::warn!(
            trash = %trash.display(),
            target = %install_dir.display(),
            error = %error,
            "插件副本回滚失败，旧副本留在 trash 目录"
        );
    }
}

/// 删除目录；不存在视为成功。
pub(crate) fn remove_dir_if_present(dir: &Path) -> Result<(), PluginError> {
    if !dir.exists() {
        return Ok(());
    }
    fs::remove_dir_all(dir)
        .map_err(|error| PluginError::Io(format!("删除目录 {} 失败：{error}", dir.display())))
}

/// 清理上次异常退出遗留的 `.staging-*` / `.trash-*` 目录。
///
/// 只清理“成熟”的目录：桌面进程与 ad-server 可能共用同一数据根，短于阈值的目录
/// 可能属于另一进程正在进行的安装。
pub(crate) fn cleanup_orphans(plugins_dir: &Path) {
    cleanup_orphans_older_than(plugins_dir, ORPHAN_MIN_AGE);
}

/// 按给定阈值清理孤儿目录；阈值可注入，便于测试。
pub(crate) fn cleanup_orphans_older_than(plugins_dir: &Path, min_age: Duration) {
    let entries = match fs::read_dir(plugins_dir) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!(
                path = %plugins_dir.display(),
                error = %error,
                "读取插件目录失败，跳过孤儿清理"
            );
            return;
        }
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !(name.starts_with(".staging-") || name.starts_with(".trash-")) {
            continue;
        }
        let modified = match entry.metadata().and_then(|metadata| metadata.modified()) {
            Ok(modified) => modified,
            Err(error) => {
                tracing::warn!(
                    path = %entry.path().display(),
                    error = %error,
                    "读取插件暂存目录时间失败，跳过清理"
                );
                continue;
            }
        };
        let age = match SystemTime::now().duration_since(modified) {
            Ok(age) => age,
            Err(_) => continue,
        };
        if age < min_age {
            continue;
        }
        if let Err(error) = fs::remove_dir_all(entry.path()) {
            tracing::warn!(
                path = %entry.path().display(),
                error = %error,
                "清理插件暂存目录失败"
            );
        }
    }
}

/// 确保插件目录存在。
pub(crate) fn ensure_plugins_dir(plugins_dir: &Path) -> Result<(), PluginError> {
    fs::create_dir_all(plugins_dir).map_err(|error| {
        PluginError::Io(format!(
            "创建插件目录失败 {}：{error}",
            plugins_dir.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Manifest {
        Manifest::parse(
            r#"{
              "spec": "adlo-plugin/0.1",
              "id": "dev.example.demo",
              "name": "演示插件",
              "version": "1.0.0",
              "entry": { "panel": "panel/index.html" },
              "capabilities": [
                { "id": "panel.ui" },
                { "id": "browser.contentScript", "matches": ["http://localhost/*"], "js": "content.js" }
              ]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn cleanup_removes_orphans_older_than_threshold() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join(".staging-leftover")).unwrap();
        fs::create_dir_all(temp.path().join(".trash-leftover")).unwrap();
        fs::create_dir_all(temp.path().join("dev.example.demo")).unwrap();

        cleanup_orphans_older_than(temp.path(), Duration::ZERO);

        let names: Vec<String> = fs::read_dir(temp.path())
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["dev.example.demo".to_string()]);
    }

    #[test]
    fn cleanup_keeps_fresh_orphans() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join(".staging-inflight")).unwrap();

        cleanup_orphans(temp.path());

        assert!(temp.path().join(".staging-inflight").exists());
    }

    #[test]
    fn declared_files_missing_entry_is_reported() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("content.js"), "// noop").unwrap();

        let error =
            ensure_declared_files(temp.path(), &manifest()).expect_err("缺少入口页必须报错");

        assert!(format!("{error}").contains("entry.panel"), "{error}");
    }

    #[test]
    fn declared_files_all_present_passes() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("panel")).unwrap();
        fs::write(temp.path().join("panel/index.html"), "<html></html>").unwrap();
        fs::write(temp.path().join("content.js"), "// noop").unwrap();

        ensure_declared_files(temp.path(), &manifest()).expect("文件齐全应通过");
    }

    #[test]
    fn declared_files_missing_js_is_reported() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("panel")).unwrap();
        fs::write(temp.path().join("panel/index.html"), "<html></html>").unwrap();

        let error = ensure_declared_files(temp.path(), &manifest()).expect_err("缺少脚本必须报错");

        assert!(format!("{error}").contains("capabilities.js"), "{error}");
    }

    #[test]
    fn declared_files_missing_css_is_reported() {
        let json = r#"{
              "spec": "adlo-plugin/0.1",
              "id": "dev.example.demo",
              "name": "演示插件",
              "version": "1.0.0",
              "entry": { "panel": "panel/index.html" },
              "capabilities": [
                { "id": "panel.ui" },
                { "id": "browser.contentScript", "matches": ["http://localhost/*"], "js": "content.js", "css": "content.css" }
              ]
            }"#;
        let manifest = Manifest::parse(json).unwrap();
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("panel")).unwrap();
        fs::write(temp.path().join("panel/index.html"), "<html></html>").unwrap();
        fs::write(temp.path().join("content.js"), "// noop").unwrap();

        let error = ensure_declared_files(temp.path(), &manifest).expect_err("缺少样式必须报错");

        assert!(format!("{error}").contains("capabilities.css"), "{error}");
    }
}
