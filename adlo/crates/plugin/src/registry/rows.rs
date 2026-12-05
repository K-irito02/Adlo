//! 登记表行形状与语义类型的转换。
//!
//! SQL 里全是 TEXT/INTEGER，语义（标识、semver、域、能力 ID）在转成
//! `InstalledPlugin` 时才校验；登记数据损坏会以 `Storage` 错误显式暴露，
//! 而不是降级成一条看似正常的记录。

use std::path::PathBuf;

use semver::Version;

use crate::domain::{CapabilityId, DomainId};
use crate::ids::PluginId;
use adl_errors::AppError;

use super::{InstalledPlugin, PluginStatus};

/// 登记表原始行（不含清单原文）。
pub(super) struct RawRow {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) version: String,
    pub(super) domain: String,
    pub(super) status: String,
    pub(super) consented: i64,
    pub(super) grants: String,
    pub(super) manifest_json: String,
    pub(super) install_dir: String,
    pub(super) source_dir: String,
    pub(super) installed_at: String,
    pub(super) builtin: i64,
}

impl RawRow {
    pub(super) fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("name")?,
            version: row.get("version")?,
            domain: row.get("domain")?,
            status: row.get("status")?,
            consented: row.get("consented")?,
            grants: row.get("grants")?,
            manifest_json: row.get("manifest_json")?,
            install_dir: row.get("install_dir")?,
            source_dir: row.get("source_dir")?,
            installed_at: row.get("installed_at")?,
            builtin: row.get("builtin")?,
        })
    }
}

impl TryFrom<RawRow> for InstalledPlugin {
    type Error = AppError;

    fn try_from(raw: RawRow) -> Result<Self, AppError> {
        let id = PluginId::parse(&raw.id).map_err(|error| {
            AppError::Storage(format!("插件登记表中的标识 {:?} 不合法：{error}", raw.id))
        })?;
        let version = Version::parse(&raw.version).map_err(|error| {
            AppError::Storage(format!("插件 {id} 的登记版本 {:?} 无法解析：{error}", raw.version))
        })?;
        let domain = DomainId::parse(&raw.domain).map_err(|error| {
            AppError::Storage(format!("插件 {id} 的域记录 {:?} 不合法：{error}", raw.domain))
        })?;
        let status = PluginStatus::parse(&raw.status)?;
        let grants = parse_grants(&id, &raw.grants)?;
        let manifest = parse_manifest_json(&id, &raw.manifest_json)?;
        let capabilities = declared_capabilities(&id, &manifest)?;
        let origins = declared_origins(&manifest);
        let panel_entry = declared_panel_entry(&manifest);
        let icon = declared_icon(&manifest);
        Ok(Self {
            id,
            name: raw.name,
            version,
            domain,
            status,
            consented: raw.consented != 0,
            builtin: raw.builtin != 0,
            grants,
            capabilities,
            origins,
            panel_entry,
            icon,
            install_dir: PathBuf::from(raw.install_dir),
            source_dir: PathBuf::from(raw.source_dir),
            installed_at: raw.installed_at,
        })
    }
}

/// 授权列表的落库形式：能力 ID 只含小写字母、点与短横线，可直接拼 JSON 数组。
pub(super) fn encode_grants(grants: &[CapabilityId]) -> String {
    let items: Vec<String> = grants.iter().map(|grant| format!("\"{}\"", grant.as_str())).collect();
    format!("[{}]", items.join(","))
}

fn parse_grants(id: &PluginId, raw: &str) -> Result<Vec<CapabilityId>, AppError> {
    let stored: Vec<String> = serde_json::from_str(raw)
        .map_err(|error| AppError::Storage(format!("插件 {id} 的授权记录无法解析：{error}")))?;
    let mut grants = Vec::with_capacity(stored.len());
    for capability in stored {
        let parsed = CapabilityId::parse(&capability).ok_or_else(|| {
            AppError::Storage(format!("插件 {id} 的授权记录含未知能力 {capability:?}"))
        })?;
        grants.push(parsed);
    }
    Ok(grants)
}

fn parse_manifest_json(id: &PluginId, manifest_json: &str) -> Result<serde_json::Value, AppError> {
    serde_json::from_str(manifest_json)
        .map_err(|error| AppError::Storage(format!("插件 {id} 的清单原文无法解析：{error}")))
}

/// 从落库的清单原文里取面板入口（安装时已校验路径形状）。
fn declared_panel_entry(value: &serde_json::Value) -> Option<String> {
    value
        .get("entry")
        .and_then(|entry| entry.get("panel"))
        .and_then(serde_json::Value::as_str)
        .map(ToString::to_string)
}

/// 从落库的清单原文里取图标相对路径（安装时已校验扩展名与体积）。
fn declared_icon(value: &serde_json::Value) -> Option<String> {
    value.get("icon").and_then(serde_json::Value::as_str).map(ToString::to_string)
}

/// 从落库的清单原文里取网页注入的 origin 范围（安装时已校验格式）。
fn declared_origins(value: &serde_json::Value) -> Vec<String> {
    let Some(items) = value.get("capabilities").and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    let mut origins = Vec::new();
    for item in items {
        let Some(matches) = item.get("matches").and_then(serde_json::Value::as_array) else {
            continue;
        };
        for pattern in matches {
            if let Some(text) = pattern.as_str() {
                origins.push(text.to_string());
            }
        }
    }
    origins
}

/// 从落库的清单原文里取声明的能力 ID（安装时已校验，这里只做投影）。
fn declared_capabilities(
    id: &PluginId,
    value: &serde_json::Value,
) -> Result<Vec<CapabilityId>, AppError> {
    let Some(items) = value.get("capabilities").and_then(serde_json::Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut capabilities = Vec::with_capacity(items.len());
    for item in items {
        let raw = item.get("id").and_then(serde_json::Value::as_str).ok_or_else(|| {
            AppError::Storage(format!("插件 {id} 的清单原文含缺少 id 的能力声明"))
        })?;
        let parsed = CapabilityId::parse(raw)
            .ok_or_else(|| AppError::Storage(format!("插件 {id} 的清单原文含未知能力 {raw:?}")))?;
        capabilities.push(parsed);
    }
    Ok(capabilities)
}

pub(super) fn path_text(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}
