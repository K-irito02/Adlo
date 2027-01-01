//! 插件内核的错误类型。
//!
//! 内核不依赖 `adlo-server` 或 HTTP 类型：这里只给出语义分类，宿主路由层再把
//! [`PluginError`] 映射成协议错误（`adlo-protocol` 的 `ApiError`）或 HTTP 状态。

use thiserror::Error;

/// 插件内核错误的稳定分类，供宿主路由层映射响应码。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PluginErrorKind {
    NotFound,
    InvalidInput,
    Storage,
    Io,
    Security,
    ApprovalRequired,
}

impl PluginErrorKind {
    /// 稳定的错误代码字符串（与旧版 `AppError::error_code` 对齐）。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotFound => "NOT_FOUND",
            Self::InvalidInput => "INVALID_INPUT",
            Self::Storage => "STORAGE_ERROR",
            Self::Io => "IO_ERROR",
            Self::Security => "SECURITY_ERROR",
            Self::ApprovalRequired => "APPROVAL_REQUIRED",
        }
    }
}

/// 插件内核错误。消息保持可读，分类用于路由层映射。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PluginError {
    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("IO error: {0}")]
    Io(String),

    #[error("Security error: {0}")]
    Security(String),

    #[error("Approval required: {0}")]
    ApprovalRequired(String),
}

impl PluginError {
    /// 语义分类。
    pub fn kind(&self) -> PluginErrorKind {
        match self {
            Self::NotFound(_) => PluginErrorKind::NotFound,
            Self::InvalidInput(_) => PluginErrorKind::InvalidInput,
            Self::Storage(_) => PluginErrorKind::Storage,
            Self::Io(_) => PluginErrorKind::Io,
            Self::Security(_) => PluginErrorKind::Security,
            Self::ApprovalRequired(_) => PluginErrorKind::ApprovalRequired,
        }
    }

    /// 稳定错误代码字符串。
    pub fn code(&self) -> &'static str {
        self.kind().as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_messages_and_maps_kinds() {
        let error = PluginError::NotFound("插件 x 不存在".to_string());
        assert_eq!(error.to_string(), "Not found: 插件 x 不存在");
        assert_eq!(error.kind(), PluginErrorKind::NotFound);
        assert_eq!(error.code(), "NOT_FOUND");
        assert_eq!(
            PluginError::ApprovalRequired("a".into()).code(),
            "APPROVAL_REQUIRED"
        );
        assert_eq!(PluginError::Security("s".into()).code(), "SECURITY_ERROR");
        assert_eq!(PluginError::Storage("s".into()).code(), "STORAGE_ERROR");
        assert_eq!(
            PluginError::InvalidInput("i".into()).code(),
            "INVALID_INPUT"
        );
        assert_eq!(PluginError::Io("i".into()).code(), "IO_ERROR");
    }
}
