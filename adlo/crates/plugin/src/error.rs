//! 插件系统的错误类型。`code()` 返回稳定字符串，供 IPC 层映射错误码。

use thiserror::Error;

/// 插件内核可能返回的全部错误。
#[derive(Debug, Error)]
pub enum PluginError {
    #[error("插件目录读取失败：{0}")]
    Io(#[from] std::io::Error),

    #[error("插件清单不是合法 JSON：{0}")]
    Json(#[from] serde_json::Error),

    #[error("不支持的清单规范：{found}（本宿主支持 {expected}）")]
    UnsupportedSpec { found: String, expected: &'static str },

    #[error("字段 {field} 不合法：{reason}")]
    InvalidField { field: &'static str, reason: String },

    #[error("未知能力 ID：{id}")]
    UnknownCapability { id: String },

    #[error("插件路径不安全：{path}（{reason}）")]
    InvalidPath { path: String, reason: &'static str },

    #[error("插件 {id} 已安装（版本 {version}）")]
    AlreadyInstalled { id: String, version: String },

    #[error("插件 {id} 不存在")]
    NotFound { id: String },

    #[error("插件 {id} 的登记数据已损坏：{reason}")]
    Corrupt { id: String, reason: String },

    #[error("插件 {id} 所属域 {domain} 在当前宿主不可用")]
    DomainUnavailable { id: String, domain: String },

    #[error("能力 {capability} 不能用于域 {domain}")]
    CapabilityNotAllowed { capability: String, domain: String },

    #[error("插件 {id} 未声明能力 {capability}，不能授权")]
    UndeclaredGrant { id: String, capability: String },

    #[error("插件注册表错误：{0}")]
    Storage(#[from] rusqlite::Error),
}

impl PluginError {
    /// 稳定错误码，前端与 IPC 层据此分支；新增只追加，不改既有取值。
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io(_) => "PLUGIN_IO",
            Self::Json(_) => "PLUGIN_MANIFEST_JSON",
            Self::UnsupportedSpec { .. } => "PLUGIN_SPEC_UNSUPPORTED",
            Self::InvalidField { .. } => "PLUGIN_FIELD_INVALID",
            Self::UnknownCapability { .. } => "PLUGIN_CAPABILITY_UNKNOWN",
            Self::InvalidPath { .. } => "PLUGIN_PATH_INVALID",
            Self::AlreadyInstalled { .. } => "PLUGIN_ALREADY_INSTALLED",
            Self::NotFound { .. } => "PLUGIN_NOT_FOUND",
            Self::Corrupt { .. } => "PLUGIN_REGISTRY_CORRUPT",
            Self::DomainUnavailable { .. } => "PLUGIN_DOMAIN_UNAVAILABLE",
            Self::CapabilityNotAllowed { .. } => "PLUGIN_CAPABILITY_NOT_ALLOWED",
            Self::UndeclaredGrant { .. } => "PLUGIN_GRANT_UNDECLARED",
            Self::Storage(_) => "PLUGIN_STORAGE",
        }
    }
}
