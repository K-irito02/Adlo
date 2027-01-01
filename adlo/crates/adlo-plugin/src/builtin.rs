//! 出厂内置插件的**最小元数据**。
//!
//! R7 预览只保留目录元数据（id / name / version）与内置判定，供路由层与面板
//! 展示「可恢复的内置插件」。翻译插件运行时（模型、内容脚本与面板资源）不随
//! 内核移植；调用方通过 [`crate::PluginRegistry::ensure_builtin`] /
//! [`crate::PluginRegistry::restore_builtin`] 显式传入源目录。

/// 内置插件目录条目（仅元数据，不含内嵌资源）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinPluginMetadata {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
}

/// 翻译内置插件标识。
pub const BUILTIN_TRANSLATE_ID: &str = "adlo.builtin.translate";

/// 当前内核认识的内置插件目录。
pub const BUILTIN_PLUGINS: &[BuiltinPluginMetadata] = &[BuiltinPluginMetadata {
    id: BUILTIN_TRANSLATE_ID,
    name: "翻译",
    version: "0.1.0",
}];

/// 该标识是否属于内置插件目录。
pub fn is_builtin_id(id: &str) -> bool {
    BUILTIN_PLUGINS.iter().any(|plugin| plugin.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_catalog_contains_translate_only() {
        assert_eq!(BUILTIN_PLUGINS.len(), 1);
        assert!(is_builtin_id(BUILTIN_TRANSLATE_ID));
        assert!(is_builtin_id("adlo.builtin.translate"));
        assert!(!is_builtin_id("dev.example.demo"));
        assert!(!BUILTIN_PLUGINS[0].version.is_empty());
    }
}
