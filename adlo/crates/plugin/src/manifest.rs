//! `adlo-plugin.json` 的强类型表示与校验。
//!
//! 清单是**不可信输入**：宁可整份拒绝，也不猜测或忽略未知字段。字段集与规则以
//! `.scratch/adlo-plugin-system/README.md` §7「清单格式」为准。

use semver::Version;
use serde::Deserialize;
use std::fmt;

use crate::error::PluginError;

/// 当前宿主支持的清单规范标识。
pub const SUPPORTED_SPEC: &str = "adlo-plugin/0.1";

/// `plugin.storage` 允许的配额范围（KB）。
const STORAGE_QUOTA_KB_MIN: u32 = 64;
const STORAGE_QUOTA_KB_MAX: u32 = 102_400;

/// 反向域名形式的插件标识，安装、授权与存储都以此为准。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PluginId(String);

impl PluginId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn parse(raw: &str) -> Result<Self, PluginError> {
        let invalid =
            |reason: &str| PluginError::InvalidField { field: "id", reason: reason.to_string() };
        if !(3..=96).contains(&raw.len()) {
            return Err(invalid("长度必须在 3–96 之间"));
        }
        if raw.starts_with('.') || raw.ends_with('.') || raw.contains("..") {
            return Err(invalid("不能以点开头/结尾，也不能出现连续点"));
        }
        if !raw.contains('.') {
            return Err(invalid("必须是反向域名形式（至少包含一个点）"));
        }
        if !raw
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
        {
            return Err(invalid("只允许小写字母、数字、点与短横线"));
        }
        Ok(Self(raw.to_string()))
    }
}

impl fmt::Display for PluginId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 插件目录内的相对路径，禁止绝对路径、盘符与 `..`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeRelPath(String);

impl SafeRelPath {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn parse(field: &'static str, raw: &str) -> Result<Self, PluginError> {
        let unsafe_path =
            |reason: &'static str| PluginError::InvalidPath { path: raw.to_string(), reason };
        if raw.is_empty() {
            return Err(PluginError::InvalidField { field, reason: "不能为空".to_string() });
        }
        if raw.len() > 256 {
            return Err(unsafe_path("长度超过 256"));
        }
        if raw.contains('\\') {
            return Err(unsafe_path("必须使用正斜杠分隔"));
        }
        if raw.contains('\0') {
            return Err(unsafe_path("包含空字节"));
        }
        if raw.starts_with('/') {
            return Err(unsafe_path("不能是绝对路径"));
        }
        if raw.contains(':') {
            return Err(unsafe_path("不能包含盘符或协议前缀"));
        }
        for segment in raw.split('/') {
            if segment.is_empty() {
                return Err(unsafe_path("不能包含空路径段"));
            }
            if segment == "." || segment == ".." {
                return Err(unsafe_path("不能包含 . 或 .. 路径段"));
            }
        }
        Ok(Self(raw.to_string()))
    }
}

impl fmt::Display for SafeRelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 插件所属域。v1 只让浏览器域生效，终端与应用域可解析但不可启用。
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

    /// 该域在当前宿主是否可启用（不启用＝可登记展示，但不能运行）。
    pub fn is_enabled(self) -> bool {
        matches!(self, Self::Browser)
    }

    /// 该域允许声明的能力 ID。
    pub fn allowed_capabilities(self) -> &'static [&'static str] {
        match self {
            Self::Browser => &["panel.ui", "plugin.storage", "browser.contentScript"],
            Self::Terminal | Self::App => &["panel.ui"],
        }
    }

    pub fn parse(raw: &str) -> Result<Self, PluginError> {
        match raw {
            "browser" => Ok(Self::Browser),
            "terminal" => Ok(Self::Terminal),
            "app" => Ok(Self::App),
            _ => Err(PluginError::InvalidField {
                field: "domain",
                reason: format!("未知域 {raw}（只允许 browser / terminal / app）"),
            }),
        }
    }
}

impl fmt::Display for DomainKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 面板 UI 入口：相对插件目录的 HTML 路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelEntry {
    pub panel: SafeRelPath,
}

/// 清单声明的能力，作用域随能力类型不同。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capability {
    PanelUi,
    Storage { quota_kb: Option<u32> },
    ContentScript { matches: Vec<String>, js: SafeRelPath, css: Option<SafeRelPath> },
}

impl Capability {
    /// 稳定能力 ID；只增不改。
    pub fn id(&self) -> &'static str {
        match self {
            Self::PanelUi => "panel.ui",
            Self::Storage { .. } => "plugin.storage",
            Self::ContentScript { .. } => "browser.contentScript",
        }
    }
}

/// 校验通过的插件清单。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub spec: String,
    pub id: PluginId,
    pub name: String,
    pub version: Version,
    pub domain: DomainKind,
    pub entry: Option<PanelEntry>,
    pub capabilities: Vec<Capability>,
    pub icon: Option<SafeRelPath>,
    pub min_host: Option<Version>,
}

impl Manifest {
    /// 解析并完整校验一份清单；任一处不合法都返回可读错误。
    pub fn parse(json: &str) -> Result<Self, PluginError> {
        let raw: RawManifest = serde_json::from_str(json)?;

        if raw.spec != SUPPORTED_SPEC {
            return Err(PluginError::UnsupportedSpec { found: raw.spec, expected: SUPPORTED_SPEC });
        }

        let id = PluginId::parse(&raw.id)?;
        let name = validate_name(&raw.name)?;
        let version = parse_version("version", &raw.version)?;
        let domain = DomainKind::parse(&raw.domain)?;
        let min_host = match raw.min_host.as_deref() {
            Some(text) => Some(parse_version("minHost", text)?),
            None => None,
        };
        let icon = match raw.icon.as_deref() {
            Some(text) => Some(parse_icon_path(text)?),
            None => None,
        };

        let mut capabilities = Vec::with_capacity(raw.capabilities.len());
        for capability in &raw.capabilities {
            let parsed = parse_capability(capability)?;
            if capabilities.iter().any(|existing: &Capability| existing.id() == parsed.id()) {
                return Err(PluginError::InvalidField {
                    field: "capabilities",
                    reason: format!("能力 {} 重复声明", parsed.id()),
                });
            }
            if !domain.allowed_capabilities().contains(&parsed.id()) {
                return Err(PluginError::CapabilityNotAllowed {
                    capability: parsed.id().to_string(),
                    domain: domain.as_str().to_string(),
                });
            }
            capabilities.push(parsed);
        }

        let entry = match raw.entry {
            Some(entry) => {
                Some(PanelEntry { panel: SafeRelPath::parse("entry.panel", &entry.panel)? })
            },
            None => None,
        };
        let declares_panel = capabilities.iter().any(|cap| cap.id() == "panel.ui");
        match (declares_panel, entry.is_some()) {
            (true, false) => {
                return Err(PluginError::InvalidField {
                    field: "entry",
                    reason: "声明 panel.ui 时必须提供 entry.panel".to_string(),
                });
            },
            (false, true) => {
                return Err(PluginError::InvalidField {
                    field: "capabilities",
                    reason: "提供 entry.panel 时必须声明 panel.ui".to_string(),
                });
            },
            _ => {},
        }

        Ok(Self { spec: raw.spec, id, name, version, domain, entry, capabilities, icon, min_host })
    }

    /// 清单声明的能力 ID 列表（顺序与声明一致）。
    pub fn capability_ids(&self) -> Vec<&'static str> {
        self.capabilities.iter().map(Capability::id).collect()
    }

    /// 是否声明了某能力。
    pub fn declares(&self, capability_id: &str) -> bool {
        self.capabilities.iter().any(|cap| cap.id() == capability_id)
    }
}

fn validate_name(raw: &str) -> Result<String, PluginError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(PluginError::InvalidField {
            field: "name", reason: "不能为空".to_string()
        });
    }
    if name.chars().count() > 64 {
        return Err(PluginError::InvalidField {
            field: "name", reason: "长度超过 64".to_string()
        });
    }
    if name.chars().any(|c| c.is_control()) {
        return Err(PluginError::InvalidField {
            field: "name",
            reason: "包含控制字符".to_string(),
        });
    }
    Ok(name.to_string())
}

fn parse_version(field: &'static str, raw: &str) -> Result<Version, PluginError> {
    Version::parse(raw).map_err(|error| PluginError::InvalidField {
        field,
        reason: format!("不是合法 semver：{error}"),
    })
}

fn parse_icon_path(raw: &str) -> Result<SafeRelPath, PluginError> {
    let path = SafeRelPath::parse("icon", raw)?;
    let lower = path.as_str().to_ascii_lowercase();
    if !(lower.ends_with(".png") || lower.ends_with(".svg")) {
        return Err(PluginError::InvalidField {
            field: "icon",
            reason: "只支持 .png 或 .svg".to_string(),
        });
    }
    Ok(path)
}

fn parse_capability(raw: &RawCapability) -> Result<Capability, PluginError> {
    match raw.id.as_str() {
        "panel.ui" => {
            reject_extras(raw, "panel.ui")?;
            Ok(Capability::PanelUi)
        },
        "plugin.storage" => {
            if raw.matches.is_some() || raw.js.is_some() || raw.css.is_some() {
                return Err(PluginError::InvalidField {
                    field: "capabilities",
                    reason: "plugin.storage 只接受 quotaKb".to_string(),
                });
            }
            if let Some(quota) = raw.quota_kb {
                if !(STORAGE_QUOTA_KB_MIN..=STORAGE_QUOTA_KB_MAX).contains(&quota) {
                    return Err(PluginError::InvalidField {
                        field: "capabilities",
                        reason: format!(
                            "quotaKb 必须在 {STORAGE_QUOTA_KB_MIN}–{STORAGE_QUOTA_KB_MAX} 之间"
                        ),
                    });
                }
            }
            Ok(Capability::Storage { quota_kb: raw.quota_kb })
        },
        "browser.contentScript" => {
            if raw.quota_kb.is_some() {
                return Err(PluginError::InvalidField {
                    field: "capabilities",
                    reason: "browser.contentScript 不接受 quotaKb".to_string(),
                });
            }
            let matches = raw.matches.clone().unwrap_or_default();
            if matches.is_empty() {
                return Err(PluginError::InvalidField {
                    field: "capabilities",
                    reason: "browser.contentScript 必须提供至少一条 matches".to_string(),
                });
            }
            for pattern in &matches {
                validate_origin_pattern(pattern)?;
            }
            let js = raw.js.as_deref().ok_or_else(|| PluginError::InvalidField {
                field: "capabilities",
                reason: "browser.contentScript 必须提供 js".to_string(),
            })?;
            let css = match raw.css.as_deref() {
                Some(text) => Some(SafeRelPath::parse("capabilities.css", text)?),
                None => None,
            };
            Ok(Capability::ContentScript {
                matches,
                js: SafeRelPath::parse("capabilities.js", js)?,
                css,
            })
        },
        other => Err(PluginError::UnknownCapability { id: other.to_string() }),
    }
}

fn reject_extras(raw: &RawCapability, capability: &str) -> Result<(), PluginError> {
    if raw.quota_kb.is_some() || raw.matches.is_some() || raw.js.is_some() || raw.css.is_some() {
        return Err(PluginError::InvalidField {
            field: "capabilities",
            reason: format!("{capability} 不接受额外作用域字段"),
        });
    }
    Ok(())
}

fn validate_origin_pattern(pattern: &str) -> Result<(), PluginError> {
    let invalid = |reason: &'static str| PluginError::InvalidField {
        field: "capabilities",
        reason: format!("matches 中的 {pattern:?} {reason}"),
    };
    let trimmed = pattern.trim();
    if trimmed.is_empty() {
        return Err(invalid("不能为空"));
    }
    if trimmed != pattern {
        return Err(invalid("首尾不能有空白"));
    }
    if pattern.len() > 256 {
        return Err(invalid("长度超过 256"));
    }
    if pattern.chars().any(char::is_whitespace) {
        return Err(invalid("不能包含空白"));
    }
    if pattern.contains('<') || pattern.contains('>') {
        return Err(invalid("包含非法字符"));
    }
    Ok(())
}

/// 清单的原始 JSON 形状：字段集固定，未知字段直接拒绝。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RawManifest {
    spec: String,
    id: String,
    name: String,
    version: String,
    domain: String,
    #[serde(default)]
    entry: Option<RawEntry>,
    #[serde(default)]
    capabilities: Vec<RawCapability>,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    min_host: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RawEntry {
    panel: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RawCapability {
    id: String,
    #[serde(default)]
    quota_kb: Option<u32>,
    #[serde(default)]
    matches: Option<Vec<String>>,
    #[serde(default)]
    js: Option<String>,
    #[serde(default)]
    css: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 最小合法清单：字段与 README §7 一致。
    fn minimal_manifest() -> &'static str {
        r#"{
          "spec": "adlo-plugin/0.1",
          "id": "dev.example.page-highlight",
          "name": "页面高亮助手",
          "version": "0.3.1",
          "domain": "browser",
          "entry": { "panel": "panel/index.html" },
          "capabilities": [
            { "id": "panel.ui" },
            { "id": "plugin.storage", "quotaKb": 5120 },
            { "id": "browser.contentScript", "matches": ["http://localhost:5173/*"], "js": "content.js", "css": "content.css" }
          ],
          "icon": "assets/icon.png",
          "minHost": "0.1.0"
        }"#
    }

    #[test]
    fn parses_minimal_valid_manifest() {
        let manifest = Manifest::parse(minimal_manifest()).expect("valid manifest must parse");

        assert_eq!(manifest.id.as_str(), "dev.example.page-highlight");
        assert_eq!(manifest.name, "页面高亮助手");
        assert_eq!(manifest.version.to_string(), "0.3.1");
        assert_eq!(manifest.domain, DomainKind::Browser);
        assert_eq!(manifest.capabilities.len(), 3);
        assert_eq!(manifest.capabilities[0].id(), "panel.ui");
        assert_eq!(manifest.capabilities[1].id(), "plugin.storage");
        assert_eq!(manifest.capabilities[2].id(), "browser.contentScript");
        assert_eq!(
            manifest.entry.as_ref().map(|entry| entry.panel.as_str()),
            Some("panel/index.html")
        );
        assert_eq!(manifest.icon.as_ref().map(|icon| icon.as_str()), Some("assets/icon.png"));
        assert_eq!(manifest.min_host.map(|version| version.to_string()), Some("0.1.0".into()));
    }

    #[test]
    fn rejects_unknown_capability_id() {
        let json = minimal_manifest().replace("panel.ui", "panel.ui.experimental");
        let error = Manifest::parse(&json).expect_err("unknown capability must be rejected");
        assert!(matches!(error, PluginError::UnknownCapability { .. }), "{error}");
    }

    #[test]
    fn rejects_path_escaping_entry() {
        let json = minimal_manifest().replace("panel/index.html", "../outside/index.html");
        let error = Manifest::parse(&json).expect_err("escaping path must be rejected");
        assert!(matches!(error, PluginError::InvalidPath { .. }), "{error}");
    }

    #[test]
    fn rejects_invalid_identifier() {
        let json = minimal_manifest().replace("dev.example.page-highlight", "Dev.Example");
        let error = Manifest::parse(&json).expect_err("uppercase id must be rejected");
        assert!(matches!(error, PluginError::InvalidField { field: "id", .. }), "{error}");
    }

    #[test]
    fn rejects_unknown_manifest_field() {
        let json = minimal_manifest().replace("\"name\":", "\"autoRun\": true, \"name\":");
        let error = Manifest::parse(&json).expect_err("unknown field must be rejected");
        assert!(matches!(error, PluginError::Json(_)), "{error}");
    }

    #[test]
    fn rejects_content_script_on_terminal_domain() {
        let json = minimal_manifest().replace("\"browser\"", "\"terminal\"");
        let error = Manifest::parse(&json).expect_err("contentScript is browser-only");
        assert!(matches!(error, PluginError::CapabilityNotAllowed { .. }), "{error}");
    }

    #[test]
    fn rejects_panel_ui_without_entry() {
        let json = minimal_manifest()
            .replace(",\n          \"entry\": { \"panel\": \"panel/index.html\" }", "");
        let error = Manifest::parse(&json).expect_err("panel.ui needs entry.panel");
        assert!(matches!(error, PluginError::InvalidField { field: "entry", .. }), "{error}");
    }

    #[test]
    fn rejects_content_script_without_matches() {
        let json = minimal_manifest().replace("\"matches\": [\"http://localhost:5173/*\"], ", "");
        let error = Manifest::parse(&json).expect_err("matches is required");
        assert!(
            matches!(error, PluginError::InvalidField { field: "capabilities", .. }),
            "{error}"
        );
    }
}
