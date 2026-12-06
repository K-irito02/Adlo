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

/// 该 id 是否是宿主内置的插件（与内嵌资源表对表）。
pub fn is_builtin_id(id: &str) -> bool {
    BUILTIN_PLUGINS.iter().any(|plugin| plugin.id == id)
}

/// 内置翻译插件的 id。
///
/// 单独提出来是因为它带**外部数据**（下载的模型，几十 MB）：卸载时要连带清理，
/// 而不像其它内置插件那样只删登记与副本。
pub const TRANSLATE_PLUGIN_ID: &str = "adlo.builtin.translate";

/// 该 id 是否是内置翻译插件（决定卸载时是否清理模型数据）。
pub fn is_translate_plugin(id: &str) -> bool {
    id == TRANSLATE_PLUGIN_ID
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// 取某条目录项里内嵌的清单原文（`adlo-plugin.json`）。
    fn manifest_json(plugin: &BuiltinPlugin) -> Option<&'static str> {
        plugin.files.iter().find(|(rel, _)| *rel == "adlo-plugin.json").map(|(_, body)| *body)
    }

    /// 目录里的 `id` / `name` / `version` 是清单的副本，两者漂移会让
    /// `/plugin/builtin` 报告过期版本，或让条目因 id 不符而无法恢复。
    #[test]
    fn catalog_metadata_matches_the_embedded_manifest() {
        for plugin in BUILTIN_PLUGINS {
            let raw = manifest_json(plugin)
                .unwrap_or_else(|| panic!("内置插件 {} 缺少 adlo-plugin.json", plugin.id));
            let manifest: serde_json::Value =
                serde_json::from_str(raw).expect("内嵌清单必须是合法 JSON");

            assert_eq!(manifest["id"], plugin.id, "目录 id 与清单 id 漂移");
            assert_eq!(manifest["name"], plugin.name, "目录 name 与清单 name 漂移");
            assert_eq!(manifest["version"], plugin.version, "目录 version 与清单 version 漂移");
        }
    }
}
