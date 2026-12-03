//! 能力标识与插件域。
//!
//! 内核只认识稳定的能力 ID；哪个域能声明哪些能力由 [`DomainRegistry`] 决定。
//! 宿主可以在启动时注册新域，当前 `v1` 只启用浏览器域。

use adl_errors::AppError;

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

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PanelUi => "panel.ui",
            Self::Storage => "plugin.storage",
            Self::ContentScript => "browser.contentScript",
        }
    }

    /// 解析能力 ID；未知值返回 `None`（由调用方给出可读错误）。
    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.as_str() == raw)
    }
}

impl std::fmt::Display for CapabilityId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 插件所属域。`terminal` / `app` 在 v1 可登记但不可启用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainKind {
    Browser,
    Terminal,
    App,
}

impl DomainKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::Terminal => "terminal",
            Self::App => "app",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, AppError> {
        match raw {
            "browser" => Ok(Self::Browser),
            "terminal" => Ok(Self::Terminal),
            "app" => Ok(Self::App),
            other => Err(AppError::InvalidInput(format!(
                "清单字段 domain 的值 {other:?} 不合法：只允许 browser / terminal / app"
            ))),
        }
    }
}

impl std::fmt::Display for DomainKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 一个域的规格：是否可启用，以及允许声明哪些能力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainSpec {
    pub kind: DomainKind,
    pub enabled: bool,
    pub capabilities: Vec<CapabilityId>,
}

impl DomainSpec {
    pub fn new(kind: DomainKind, enabled: bool, capabilities: Vec<CapabilityId>) -> Self {
        Self { kind, enabled, capabilities }
    }
}

/// 插件域表。`v1()` 给出 Adlo 当前支持的域集合。
#[derive(Debug, Clone)]
pub struct DomainRegistry {
    specs: Vec<DomainSpec>,
}

impl Default for DomainRegistry {
    fn default() -> Self {
        Self::v1()
    }
}

impl DomainRegistry {
    /// Adlo v1：仅浏览器域可启用；终端与应用域只登记、不启用。
    pub fn v1() -> Self {
        Self {
            specs: vec![
                DomainSpec::new(DomainKind::Browser, true, CapabilityId::ALL.to_vec()),
                DomainSpec::new(DomainKind::Terminal, false, vec![CapabilityId::PanelUi]),
                DomainSpec::new(DomainKind::App, false, vec![CapabilityId::PanelUi]),
            ],
        }
    }

    /// 注册（或替换）一个域。重复注册同一域视为调用方 bug，直接拒绝。
    pub fn register(&mut self, spec: DomainSpec) -> Result<(), AppError> {
        if self.specs.iter().any(|existing| existing.kind == spec.kind) {
            return Err(AppError::InvalidInput(format!(
                "插件域 {} 已注册，不能重复注册",
                spec.kind
            )));
        }
        if spec.capabilities.is_empty() {
            return Err(AppError::InvalidInput(format!(
                "插件域 {} 必须至少允许一种能力",
                spec.kind
            )));
        }
        self.specs.push(spec);
        Ok(())
    }

    pub fn spec(&self, kind: DomainKind) -> Option<&DomainSpec> {
        self.specs.iter().find(|spec| spec.kind == kind)
    }

    /// 该域是否可启用；未注册的域返回 `false`。
    pub fn is_enabled(&self, kind: DomainKind) -> bool {
        self.spec(kind).is_some_and(|spec| spec.enabled)
    }

    /// 该域允许的能力；未注册的域返回空表。
    pub fn allowed_capabilities(&self, kind: DomainKind) -> &[CapabilityId] {
        self.spec(kind).map(|spec| spec.capabilities.as_slice()).unwrap_or(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_enables_only_browser_domain() {
        let registry = DomainRegistry::v1();
        assert!(registry.is_enabled(DomainKind::Browser));
        assert!(!registry.is_enabled(DomainKind::Terminal));
        assert!(!registry.is_enabled(DomainKind::App));
        assert_eq!(registry.allowed_capabilities(DomainKind::Browser).len(), 3);
        assert_eq!(registry.allowed_capabilities(DomainKind::Terminal), &[CapabilityId::PanelUi]);
    }

    #[test]
    fn registered_domain_becomes_visible() {
        let mut registry = DomainRegistry::v1();
        registry
            .register(DomainSpec::new(DomainKind::Terminal, true, vec![CapabilityId::PanelUi]))
            .expect_err("v1 已登记终端域，重复注册必须被拒绝");

        let mut custom = DomainRegistry::v1();
        custom.specs.clear();
        custom
            .register(DomainSpec::new(DomainKind::Browser, true, CapabilityId::ALL.to_vec()))
            .unwrap();
        assert!(custom.is_enabled(DomainKind::Browser));
        assert!(!custom.is_enabled(DomainKind::Terminal));
    }

    #[test]
    fn capability_ids_are_stable_strings() {
        assert_eq!(CapabilityId::PanelUi.as_str(), "panel.ui");
        assert_eq!(CapabilityId::Storage.as_str(), "plugin.storage");
        assert_eq!(CapabilityId::ContentScript.as_str(), "browser.contentScript");
        assert_eq!(CapabilityId::parse("panel.ui"), Some(CapabilityId::PanelUi));
        assert_eq!(CapabilityId::parse("panel.unknown"), None);
    }
}
