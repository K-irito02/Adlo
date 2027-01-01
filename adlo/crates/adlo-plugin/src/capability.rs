//! 能力标识。
//!
//! 内核只认识稳定的能力 ID；插件按清单声明能力，经用户同意后才可调用。

/// 稳定能力 ID。取值只增不改，清单与授权记录都用字符串形式持久化。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CapabilityId {
    /// 面板 UI：在插件面板内以沙箱 iframe 渲染插件界面。
    PanelUi,
    /// 插件私有存储：按插件身份命名空间隔离。
    Storage,
    /// 网页内容脚本：按 origin 限定注入。
    ContentScript,
}

impl CapabilityId {
    /// 当前内核认识的全部能力。
    pub const ALL: [Self; 3] = [Self::PanelUi, Self::Storage, Self::ContentScript];

    /// 稳定的持久化字符串，例如 `panel.ui`。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PanelUi => "panel.ui",
            Self::Storage => "plugin.storage",
            Self::ContentScript => "browser.contentScript",
        }
    }

    /// 解析能力 ID；未知值返回 `None`，由调用方给出可读错误。
    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.as_str() == raw)
    }
}

impl std::fmt::Display for CapabilityId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_ids_are_stable_strings() {
        assert_eq!(CapabilityId::PanelUi.as_str(), "panel.ui");
        assert_eq!(CapabilityId::Storage.as_str(), "plugin.storage");
        assert_eq!(
            CapabilityId::ContentScript.as_str(),
            "browser.contentScript"
        );
        assert_eq!(CapabilityId::parse("panel.ui"), Some(CapabilityId::PanelUi));
        assert_eq!(CapabilityId::parse("panel.unknown"), None);
    }
}
