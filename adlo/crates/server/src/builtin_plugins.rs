//! 编译期内嵌的内置插件资源。
//!
//! 每次启动把资源写到 `<数据根>/builtin-plugins/<id>/`，再交给内核 `ensure_builtin`
//! 走完整清单校验与副本复制。资源随二进制发布，用户不可编辑源目录。

use std::path::PathBuf;

/// 一个内置插件的全部文件（相对路径 → 内容）。
pub struct BuiltinPlugin {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub files: &'static [(&'static str, &'static str)],
}

pub const BUILTIN_PLUGINS: &[BuiltinPlugin] = &[BuiltinPlugin {
    id: "adlo.builtin.translate",
    name: "翻译",
    version: "0.1.0",
    files: &[
        (
            "adlo-plugin.json",
            include_str!("../../../packages/builtin-plugins/translate/adlo-plugin.json"),
        ),
        (
            "panel/index.html",
            include_str!("../../../packages/builtin-plugins/translate/panel/index.html"),
        ),
        ("content.js", include_str!("../../../packages/builtin-plugins/translate/content.js")),
        (
            "assets/icon.svg",
            include_str!("../../../packages/builtin-plugins/translate/assets/icon.svg"),
        ),
    ],
}];

/// 把内置插件资源落盘到 `<root>/builtin-plugins/<id>/`，返回各插件源目录。
pub fn materialize(root: &std::path::Path) -> Result<Vec<(String, PathBuf)>, adl_errors::AppError> {
    let mut out = Vec::with_capacity(BUILTIN_PLUGINS.len());
    for plugin in BUILTIN_PLUGINS {
        let dir = root.join("builtin-plugins").join(plugin.id);
        for (rel, body) in plugin.files {
            let path = dir.join(rel);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|error| {
                    adl_errors::AppError::Io(format!(
                        "创建内置插件目录失败 {}：{error}",
                        parent.display()
                    ))
                })?;
            }
            std::fs::write(&path, body).map_err(|error| {
                adl_errors::AppError::Io(format!(
                    "写入内置插件文件失败 {}：{error}",
                    path.display()
                ))
            })?;
        }
        out.push((plugin.id.to_string(), dir));
    }
    Ok(out)
}

/// 把内置插件落盘并交给内核登记。生产入口在启动时调用；测试按需显式调用。
pub fn seed(registry: &adl_plugin::PluginRegistry, root: &std::path::Path) {
    match materialize(root) {
        Ok(sources) => {
            let installed_at = chrono::Utc::now().to_rfc3339();
            for (id, dir) in sources {
                if let Err(error) = registry.ensure_builtin(&dir, &installed_at) {
                    tracing::warn!(plugin = %id, error = %error, "登记内置插件失败");
                }
            }
        },
        Err(error) => tracing::warn!(error = %error, "内置插件资源落盘失败"),
    }
}
