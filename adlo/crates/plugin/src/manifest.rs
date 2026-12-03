//! `adlo-plugin.json` 的强类型表示与校验。
//!
//! 当前实现把清单按不可信输入处理：字段集固定，遇到未知字段、未知能力、越界路径
//! 或域-能力错配时整份拒绝。

use semver::Version;
use serde::Deserialize;

use crate::domain::{CapabilityId, DomainId, DomainRegistry};
use crate::ids::{PluginId, SafeRelPath};
use adl_errors::AppError;

/// 清单文件名；导入流程只读取这个文件。
pub const MANIFEST_FILE: &str = "adlo-plugin.json";

/// 当前宿主支持的清单规范标识。
pub const SUPPORTED_SPEC: &str = "adlo-plugin/0.1";

/// `plugin.storage` 允许的配额上限（KB）。缺省值由宿主按能力策略决定。
const STORAGE_QUOTA_KB_MAX: u32 = 1_048_576;

/// 清单声明的能力，作用域随能力类型不同。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capability {
    /// 面板 UI：需同时提供 `entry.panel`。
    PanelUi,
    /// 插件私有存储；`quota_kb` 为空表示使用宿主默认配额。
    Storage { quota_kb: Option<u32> },
    /// 网页内容脚本；`matches` 为 origin 作用范围，`js` 必填。
    ContentScript { matches: Vec<String>, js: SafeRelPath, css: Option<SafeRelPath> },
}

impl Capability {
    /// 该能力声明的稳定 ID。
    pub fn id(&self) -> CapabilityId {
        match self {
            Self::PanelUi => CapabilityId::PanelUi,
            Self::Storage { .. } => CapabilityId::Storage,
            Self::ContentScript { .. } => CapabilityId::ContentScript,
        }
    }
}

/// 校验通过的插件清单。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// 清单规范标识，当前固定为 [`SUPPORTED_SPEC`]。
    pub spec: String,
    pub id: PluginId,
    pub name: String,
    pub version: Version,
    pub domain: DomainId,
    /// 面板入口页（相对插件目录）；由 `panel.ui` 能力要求，二者必须成对出现。
    pub entry: Option<SafeRelPath>,
    pub capabilities: Vec<Capability>,
    pub icon: Option<SafeRelPath>,
    /// 最低宿主版本；安装时用 [`Manifest::is_compatible_with`] 与宿主版本比较。
    pub min_host: Option<Version>,
}

impl Manifest {
    /// 用 Adlo v1 域集合解析清单。
    pub fn parse(json: &str) -> Result<Self, AppError> {
        Self::parse_with(json, &DomainRegistry::v1())
    }

    /// 用给定域集合解析清单；宿主注册自定义域后走这个入口。
    pub fn parse_with(json: &str, domains: &DomainRegistry) -> Result<Self, AppError> {
        let raw: RawManifest = serde_json::from_str(json)
            .map_err(|error| AppError::InvalidInput(format!("插件清单不是合法 JSON：{error}")))?;

        if raw.spec != SUPPORTED_SPEC {
            return Err(AppError::InvalidInput(format!(
                "清单规范 {} 不受支持（本宿主支持 {SUPPORTED_SPEC}）",
                raw.spec
            )));
        }

        let id = PluginId::parse(&raw.id)?;
        let name = validate_name(&raw.name)?;
        let version = parse_version("version", &raw.version)?;
        let domain = DomainId::parse(&raw.domain)?;
        if domains.spec(&domain).is_none() {
            return Err(AppError::InvalidInput(format!(
                "清单字段 domain 的域 {domain} 未在当前宿主注册"
            )));
        }
        let min_host = match raw.min_host.as_deref() {
            Some(text) => Some(parse_version("minHost", text)?),
            None => None,
        };
        let icon = match raw.icon.as_deref() {
            Some(text) => Some(parse_icon_path(text)?),
            None => None,
        };

        let allowed = domains.allowed_capabilities(&domain);
        let mut capabilities = Vec::with_capacity(raw.capabilities.len());
        for capability in &raw.capabilities {
            let parsed = parse_capability(capability)?;
            if capabilities.iter().any(|existing: &Capability| existing.id() == parsed.id()) {
                return Err(AppError::InvalidInput(format!(
                    "清单字段 capabilities 重复声明能力 {}",
                    parsed.id()
                )));
            }
            if !allowed.contains(&parsed.id()) {
                return Err(AppError::InvalidInput(format!(
                    "能力 {} 不能用于域 {}：该域允许 {:?}",
                    parsed.id(),
                    domain,
                    allowed.iter().map(|id| id.as_str()).collect::<Vec<_>>()
                )));
            }
            capabilities.push(parsed);
        }

        let entry = match raw.entry {
            Some(entry) => Some(SafeRelPath::parse("entry.panel", &entry.panel)?),
            None => None,
        };
        let declares_panel = capabilities.iter().any(|cap| cap.id() == CapabilityId::PanelUi);
        match (declares_panel, entry.is_some()) {
            (true, false) => {
                return Err(AppError::InvalidInput(
                    "清单声明 panel.ui 时必须提供 entry.panel".to_string(),
                ));
            },
            (false, true) => {
                return Err(AppError::InvalidInput(
                    "清单提供 entry.panel 时必须声明 panel.ui".to_string(),
                ));
            },
            _ => {},
        }

        Ok(Self { spec: raw.spec, id, name, version, domain, entry, capabilities, icon, min_host })
    }

    /// 清单声明的能力 ID（顺序与声明一致）。
    pub fn capability_ids(&self) -> Vec<CapabilityId> {
        self.capabilities.iter().map(Capability::id).collect()
    }

    /// 是否声明了某能力。
    pub fn declares(&self, capability: CapabilityId) -> bool {
        self.capabilities.iter().any(|cap| cap.id() == capability)
    }

    /// 宿主版本是否满足清单的 `minHost`。
    pub fn is_compatible_with(&self, host_version: &Version) -> bool {
        match self.min_host.as_ref() {
            Some(minimum) => host_version >= minimum,
            None => true,
        }
    }
}

fn validate_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(AppError::InvalidInput("清单字段 name 不能为空".to_string()));
    }
    if name.chars().count() > 64 {
        return Err(AppError::InvalidInput("清单字段 name 长度超过 64".to_string()));
    }
    if name.chars().any(char::is_control) {
        return Err(AppError::InvalidInput("清单字段 name 包含控制字符".to_string()));
    }
    Ok(name.to_string())
}

fn parse_version(field: &str, raw: &str) -> Result<Version, AppError> {
    Version::parse(raw).map_err(|error| {
        AppError::InvalidInput(format!("清单字段 {field} 不是合法 semver：{error}"))
    })
}

fn parse_icon_path(raw: &str) -> Result<SafeRelPath, AppError> {
    let path = SafeRelPath::parse("icon", raw)?;
    let lower = path.as_str().to_ascii_lowercase();
    if !(lower.ends_with(".png") || lower.ends_with(".svg")) {
        return Err(AppError::InvalidInput("清单字段 icon 只支持 .png 或 .svg".to_string()));
    }
    Ok(path)
}

fn parse_capability(raw: &RawCapability) -> Result<Capability, AppError> {
    let Some(id) = CapabilityId::parse(&raw.id) else {
        return Err(AppError::InvalidInput(format!("清单声明了未知能力 {}", raw.id)));
    };
    match id {
        CapabilityId::PanelUi => {
            reject_scope_fields(raw, "panel.ui")?;
            Ok(Capability::PanelUi)
        },
        CapabilityId::Storage => {
            if raw.matches.is_some() || raw.js.is_some() || raw.css.is_some() {
                return Err(AppError::InvalidInput(
                    "能力 plugin.storage 只接受 quotaKb".to_string(),
                ));
            }
            if let Some(quota) = raw.quota_kb {
                if quota == 0 || quota > STORAGE_QUOTA_KB_MAX {
                    return Err(AppError::InvalidInput(format!(
                        "能力 plugin.storage 的 quotaKb 必须在 1–{STORAGE_QUOTA_KB_MAX} 之间"
                    )));
                }
            }
            Ok(Capability::Storage { quota_kb: raw.quota_kb })
        },
        CapabilityId::ContentScript => {
            if raw.quota_kb.is_some() {
                return Err(AppError::InvalidInput(
                    "能力 browser.contentScript 不接受 quotaKb".to_string(),
                ));
            }
            let matches = raw.matches.clone().unwrap_or_default();
            if matches.is_empty() {
                return Err(AppError::InvalidInput(
                    "能力 browser.contentScript 必须提供至少一条 matches".to_string(),
                ));
            }
            for pattern in &matches {
                validate_origin_pattern(pattern)?;
            }
            let js = raw.js.as_deref().ok_or_else(|| {
                AppError::InvalidInput("能力 browser.contentScript 必须提供 js".to_string())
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
    }
}

fn reject_scope_fields(raw: &RawCapability, capability: &str) -> Result<(), AppError> {
    if raw.quota_kb.is_some() || raw.matches.is_some() || raw.js.is_some() || raw.css.is_some() {
        return Err(AppError::InvalidInput(format!("能力 {capability} 不接受额外作用域字段")));
    }
    Ok(())
}

fn validate_origin_pattern(pattern: &str) -> Result<(), AppError> {
    let invalid = |reason: &str| {
        AppError::InvalidInput(format!(
            "能力 browser.contentScript 的 matches {pattern:?} {reason}"
        ))
    };
    if pattern.trim().is_empty() {
        return Err(invalid("不能为空"));
    }
    if pattern.trim() != pattern {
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
    let Some((scheme, _)) = pattern.split_once("://") else {
        return Err(invalid("必须是 scheme://host/path 形式"));
    };
    if !scheme.eq_ignore_ascii_case("*")
        && !scheme.eq_ignore_ascii_case("http")
        && !scheme.eq_ignore_ascii_case("https")
    {
        return Err(invalid("scheme 只支持 * / http / https"));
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
    use crate::domain::DomainSpec;

    fn manifest_text(capabilities: &str, extra: &str) -> String {
        format!(
            r#"{{
              "spec": "adlo-plugin/0.1",
              "id": "dev.example.demo",
              "name": "演示插件",
              "version": "0.3.1",
              "domain": "browser",
              "entry": {{ "panel": "panel/index.html" }},
              "capabilities": [ {capabilities} ]{extra}
            }}"#
        )
    }

    #[test]
    fn parses_minimal_valid_manifest() {
        let json = manifest_text(
            r#"{ "id": "panel.ui" },
               { "id": "plugin.storage", "quotaKb": 5120 },
               { "id": "browser.contentScript", "matches": ["http://localhost:5173/*"], "js": "content.js", "css": "content.css" }"#,
            r#", "icon": "assets/icon.png", "minHost": "0.1.0""#,
        );
        let manifest = Manifest::parse(&json).expect("合法清单必须通过");

        assert_eq!(manifest.id.as_str(), "dev.example.demo");
        assert_eq!(manifest.name, "演示插件");
        assert_eq!(manifest.version.to_string(), "0.3.1");
        assert_eq!(manifest.domain.as_str(), "browser");
        assert_eq!(
            manifest.capability_ids(),
            vec![CapabilityId::PanelUi, CapabilityId::Storage, CapabilityId::ContentScript]
        );
        assert!(manifest.declares(CapabilityId::PanelUi));
        assert_eq!(manifest.entry.as_ref().map(SafeRelPath::as_str), Some("panel/index.html"));
        assert_eq!(manifest.icon.as_ref().map(SafeRelPath::as_str), Some("assets/icon.png"));
        assert!(manifest.is_compatible_with(&Version::parse("0.1.0").unwrap()));
        assert!(!manifest.is_compatible_with(&Version::parse("0.0.9").unwrap()));
    }

    #[test]
    fn rejects_unsupported_spec() {
        let json = manifest_text(r#"{ "id": "panel.ui" }"#, "")
            .replace("adlo-plugin/0.1", "adlo-plugin/0.2");
        let error = Manifest::parse(&json).expect_err("未知规范必须被拒绝");
        assert!(format!("{error}").contains("不受支持"), "{error}");
    }

    #[test]
    fn rejects_unknown_manifest_field() {
        let json = manifest_text(r#"{ "id": "panel.ui" }"#, r#", "autoRun": true"#);
        let error = Manifest::parse(&json).expect_err("未知字段必须被拒绝");
        assert!(format!("{error}").contains("JSON"), "{error}");
    }

    #[test]
    fn rejects_unknown_capability() {
        let json = manifest_text(r#"{ "id": "panel.experimental" }"#, "");
        let error = Manifest::parse(&json).expect_err("未知能力必须被拒绝");
        assert!(format!("{error}").contains("未知能力"), "{error}");
    }

    #[test]
    fn rejects_unknown_domain() {
        let json =
            manifest_text(r#"{ "id": "panel.ui" }"#, "").replace("\"browser\"", "\"docker\"");
        let error = Manifest::parse(&json).expect_err("未注册域必须被拒绝");
        assert!(format!("{error}").contains("未在当前宿主注册"), "{error}");
    }

    #[test]
    fn accepts_custom_registered_domain() {
        let mut domains = DomainRegistry::v1();
        domains
            .register(DomainSpec::new(
                DomainId::parse("docker").unwrap(),
                true,
                vec![CapabilityId::PanelUi],
            ))
            .unwrap();
        let json =
            manifest_text(r#"{ "id": "panel.ui" }"#, "").replace("\"browser\"", "\"docker\"");

        let manifest = Manifest::parse_with(&json, &domains).expect("自定义域应被接受");
        assert_eq!(manifest.domain.as_str(), "docker");
    }

    #[test]
    fn rejects_capability_not_allowed_for_domain() {
        let json = manifest_text(
            r#"{ "id": "browser.contentScript", "matches": ["http://localhost/*"], "js": "content.js" }"#,
            "",
        )
        .replace("\"browser\"", "\"terminal\"");
        let error = Manifest::parse(&json).expect_err("终端域不允许内容脚本");
        assert!(format!("{error}").contains("不能用于域"), "{error}");
    }

    #[test]
    fn rejects_duplicate_capability() {
        let json = manifest_text(r#"{ "id": "panel.ui" }, { "id": "panel.ui" }"#, "");
        let error = Manifest::parse(&json).expect_err("重复能力必须被拒绝");
        assert!(format!("{error}").contains("重复声明"), "{error}");
    }

    #[test]
    fn rejects_panel_ui_without_entry() {
        let json = r#"{
          "spec": "adlo-plugin/0.1",
          "id": "dev.example.demo",
          "name": "演示插件",
          "version": "0.3.1",
          "domain": "browser",
          "capabilities": [ { "id": "panel.ui" } ]
        }"#;
        let error = Manifest::parse(json).expect_err("panel.ui 必须配入口");
        assert!(format!("{error}").contains("entry.panel"), "{error}");
    }

    #[test]
    fn rejects_entry_without_panel_ui() {
        let json = manifest_text(r#"{ "id": "plugin.storage" }"#, "");
        let error = Manifest::parse(&json).expect_err("入口必须声明 panel.ui");
        assert!(format!("{error}").contains("panel.ui"), "{error}");
    }

    #[test]
    fn rejects_escaping_paths() {
        let json = manifest_text(r#"{ "id": "panel.ui" }"#, "")
            .replace("panel/index.html", "../outside/index.html");
        let error = Manifest::parse(&json).expect_err("越界入口必须被拒绝");
        assert!(format!("{error}").contains(".."), "{error}");

        let json = manifest_text(
            r#"{ "id": "browser.contentScript", "matches": ["http://localhost/*"], "js": "../evil.js" }"#,
            "",
        );
        let error = Manifest::parse(&json).expect_err("越界脚本必须被拒绝");
        assert!(format!("{error}").contains(".."), "{error}");
    }

    #[test]
    fn rejects_match_patterns_without_a_supported_scheme() {
        for pattern in ["example.com/*", "ftp://example.com/*", "https:/example.com"] {
            let body = manifest_text(
                &format!(
                    r#"{{ "id": "browser.contentScript", "matches": ["{pattern}"], "js": "content.js" }}"#
                ),
                "",
            );
            let error = Manifest::parse(&body).expect_err("非法匹配模式必须被拒绝");
            assert!(format!("{error}").contains("matches"), "{pattern}: {error}");
        }
    }

    #[test]
    fn accepts_case_insensitive_schemes() {
        let body = manifest_text(
            r#"{ "id": "panel.ui" }, { "id": "browser.contentScript", "matches": ["HTTPS://example.com/*"], "js": "content.js" }"#,
            "",
        );
        assert!(Manifest::parse(&body).is_ok());
    }

    #[test]
    fn rejects_content_script_without_matches_or_js() {
        let json = manifest_text(r#"{ "id": "browser.contentScript", "js": "content.js" }"#, "");
        let error = Manifest::parse(&json).expect_err("缺少 matches 必须被拒绝");
        assert!(format!("{error}").contains("matches"), "{error}");

        let json = manifest_text(
            r#"{ "id": "browser.contentScript", "matches": ["http://localhost/*"] }"#,
            "",
        );
        let error = Manifest::parse(&json).expect_err("缺少 js 必须被拒绝");
        assert!(format!("{error}").contains("js"), "{error}");
    }

    #[test]
    fn rejects_storage_quota_out_of_range() {
        for quota in ["0", "1048577"] {
            let json =
                manifest_text(&format!(r#"{{ "id": "plugin.storage", "quotaKb": {quota} }}"#), "");
            let error = Manifest::parse(&json).expect_err("越界配额必须被拒绝");
            assert!(format!("{error}").contains("quotaKb"), "{error}");
        }
    }

    #[test]
    fn storage_quota_is_optional() {
        let json = r#"{
          "spec": "adlo-plugin/0.1",
          "id": "dev.example.demo",
          "name": "演示插件",
          "version": "0.3.1",
          "domain": "browser",
          "capabilities": [ { "id": "plugin.storage" } ]
        }"#;
        let manifest = Manifest::parse(json).expect("缺省配额应被接受");
        assert_eq!(manifest.capabilities, vec![Capability::Storage { quota_kb: None }]);
    }

    #[test]
    fn rejects_extra_scope_on_panel_ui() {
        let json = manifest_text(r#"{ "id": "panel.ui", "quotaKb": 128 }"#, "");
        let error = Manifest::parse(&json).expect_err("panel.ui 不接受作用域字段");
        assert!(format!("{error}").contains("额外作用域"), "{error}");
    }

    #[test]
    fn rejects_icon_with_bad_extension() {
        let json = manifest_text(r#"{ "id": "panel.ui" }"#, r#", "icon": "assets/icon.gif""#);
        let error = Manifest::parse(&json).expect_err("图标格式必须受支持");
        assert!(format!("{error}").contains(".png"), "{error}");
    }

    #[test]
    fn rejects_invalid_identifier() {
        let json =
            manifest_text(r#"{ "id": "panel.ui" }"#, "").replace("dev.example.demo", "Dev.Example");
        let error = Manifest::parse(&json).expect_err("大写标识必须被拒绝");
        assert!(format!("{error}").contains("小写字母"), "{error}");
    }
}
