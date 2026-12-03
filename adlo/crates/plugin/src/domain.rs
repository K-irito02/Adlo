//! 能力标识与插件域。
//!
//! 内核只认识稳定的能力 ID；哪个域能声明哪些能力由 [`DomainRegistry`] 决定。
//! 域标识是开放字符串，宿主可以在启动时注册新域；`v1()` 只启用浏览器域。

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

/// 插件域标识。v1 内置浏览器、终端、应用三个域，宿主可注册更多。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DomainId(String);

impl DomainId {
    /// v1 内置域：浏览器。
    pub const BROWSER: &'static str = "browser";
    /// v1 内置域：终端（仅登记，不可启用）。
    pub const TERMINAL: &'static str = "terminal";
    /// v1 内置域：应用（仅登记，不可启用）。
    pub const APP: &'static str = "app";

    /// 清单与登记表使用的域字符串。
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 校验并构造域标识：1–32 位小写字母、数字或短横线。
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        let invalid =
            |reason: &str| AppError::InvalidInput(format!("插件域标识 {raw:?} 不合法：{reason}"));
        if raw.is_empty() || raw.len() > 32 {
            return Err(invalid("长度必须在 1–32 之间"));
        }
        if !raw.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(invalid("只允许小写字母、数字与短横线"));
        }
        Ok(Self(raw.to_string()))
    }
}

impl std::fmt::Display for DomainId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// 一个域的规格：是否可启用，以及允许声明哪些能力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainSpec {
    pub id: DomainId,
    pub enabled: bool,
    pub capabilities: Vec<CapabilityId>,
}

impl DomainSpec {
    /// 构造一个域规格；`capabilities` 为该域允许声明的能力集合。
    pub fn new(id: DomainId, enabled: bool, capabilities: Vec<CapabilityId>) -> Self {
        Self { id, enabled, capabilities }
    }
}

/// 插件域表。`v1()` 给出 Adlo 当前支持的域集合；宿主用 [`DomainRegistry::register`]
/// 追加自定义域后，用 `Manifest::parse_with` 校验对应清单。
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
                DomainSpec::new(
                    DomainId(DomainId::BROWSER.to_string()),
                    true,
                    CapabilityId::ALL.to_vec(),
                ),
                DomainSpec::new(
                    DomainId(DomainId::TERMINAL.to_string()),
                    false,
                    vec![CapabilityId::PanelUi],
                ),
                DomainSpec::new(
                    DomainId(DomainId::APP.to_string()),
                    false,
                    vec![CapabilityId::PanelUi],
                ),
            ],
        }
    }

    /// 注册一个新域。重复注册同一域标识视为调用方 bug，直接拒绝。
    pub fn register(&mut self, spec: DomainSpec) -> Result<(), AppError> {
        if self.spec(&spec.id).is_some() {
            return Err(AppError::InvalidInput(format!("插件域 {} 已注册，不能重复注册", spec.id)));
        }
        if spec.capabilities.is_empty() {
            return Err(AppError::InvalidInput(format!("插件域 {} 必须至少允许一种能力", spec.id)));
        }
        self.specs.push(spec);
        Ok(())
    }

    /// 按域标识查规格；未注册返回 `None`。
    pub fn spec(&self, id: &DomainId) -> Option<&DomainSpec> {
        self.specs.iter().find(|spec| &spec.id == id)
    }

    /// 该域是否可启用；未注册的域返回 `false`。
    pub fn is_enabled(&self, id: &DomainId) -> bool {
        self.spec(id).is_some_and(|spec| spec.enabled)
    }

    /// 该域允许的能力；未注册的域返回空表。
    pub fn allowed_capabilities(&self, id: &DomainId) -> &[CapabilityId] {
        self.spec(id).map(|spec| spec.capabilities.as_slice()).unwrap_or(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_enables_only_browser_domain() {
        let registry = DomainRegistry::v1();
        let browser = DomainId::parse(DomainId::BROWSER).unwrap();
        let terminal = DomainId::parse(DomainId::TERMINAL).unwrap();
        let app = DomainId::parse(DomainId::APP).unwrap();

        assert!(registry.is_enabled(&browser));
        assert!(!registry.is_enabled(&terminal));
        assert!(!registry.is_enabled(&app));
        assert_eq!(registry.allowed_capabilities(&browser).len(), 3);
        assert_eq!(registry.allowed_capabilities(&terminal), &[CapabilityId::PanelUi]);
    }

    #[test]
    fn custom_domain_can_be_registered() {
        let mut registry = DomainRegistry::v1();
        let docker = DomainId::parse("docker").unwrap();
        registry
            .register(DomainSpec::new(
                docker.clone(),
                true,
                vec![CapabilityId::PanelUi, CapabilityId::Storage],
            ))
            .expect("新域应可注册");

        assert!(registry.is_enabled(&docker));
        assert_eq!(registry.allowed_capabilities(&docker).len(), 2);
    }

    #[test]
    fn duplicate_domain_registration_is_rejected() {
        let mut registry = DomainRegistry::v1();
        let browser = DomainId::parse(DomainId::BROWSER).unwrap();
        let error = registry
            .register(DomainSpec::new(browser, false, vec![CapabilityId::PanelUi]))
            .expect_err("重复注册必须被拒绝");
        assert!(format!("{error}").contains("已注册"), "{error}");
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
