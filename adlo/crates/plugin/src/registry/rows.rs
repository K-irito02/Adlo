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
    pub(super) capabilities: String,
    pub(super) install_dir: String,
    pub(super) source_dir: String,
    pub(super) installed_at: String,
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
            capabilities: row.get("capabilities")?,
            install_dir: row.get("install_dir")?,
            source_dir: row.get("source_dir")?,
            installed_at: row.get("installed_at")?,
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
        let grants = parse_capability_ids(&id, &raw.grants, "授权记录")?;
        let capabilities = parse_capability_ids(&id, &raw.capabilities, "能力声明")?;
        Ok(Self {
            id,
            name: raw.name,
            version,
            domain,
            status,
            consented: raw.consented != 0,
            grants,
            capabilities,
            install_dir: PathBuf::from(raw.install_dir),
            source_dir: PathBuf::from(raw.source_dir),
            installed_at: raw.installed_at,
        })
    }
}

/// 完整行（含清单原文），用于安装补偿回滚。
pub(super) struct StoredRow {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) version: String,
    pub(super) domain: String,
    pub(super) status: String,
    pub(super) consented: i64,
    pub(super) grants: String,
    pub(super) capabilities: String,
    pub(super) manifest_json: String,
    pub(super) install_dir: String,
    pub(super) source_dir: String,
    pub(super) installed_at: String,
}

impl StoredRow {
    pub(super) fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("name")?,
            version: row.get("version")?,
            domain: row.get("domain")?,
            status: row.get("status")?,
            consented: row.get("consented")?,
            grants: row.get("grants")?,
            capabilities: row.get("capabilities")?,
            manifest_json: row.get("manifest_json")?,
            install_dir: row.get("install_dir")?,
            source_dir: row.get("source_dir")?,
            installed_at: row.get("installed_at")?,
        })
    }
}

/// 能力 ID 列表的落库形式：只含小写字母、点与短横线，可直接拼 JSON 数组。
pub(super) fn encode_ids(ids: &[CapabilityId]) -> String {
    let items: Vec<String> = ids.iter().map(|id| format!("\"{}\"", id.as_str())).collect();
    format!("[{}]", items.join(","))
}

/// 授权列表的落库形式（与能力声明同构）。
pub(super) fn encode_grants(grants: &[CapabilityId]) -> String {
    encode_ids(grants)
}

fn parse_capability_ids(
    id: &PluginId,
    raw: &str,
    label: &str,
) -> Result<Vec<CapabilityId>, AppError> {
    let stored: Vec<String> = serde_json::from_str(raw)
        .map_err(|error| AppError::Storage(format!("插件 {id} 的{label}无法解析：{error}")))?;
    let mut ids = Vec::with_capacity(stored.len());
    for capability in stored {
        let parsed = CapabilityId::parse(&capability).ok_or_else(|| {
            AppError::Storage(format!("插件 {id} 的{label}含未知能力 {capability:?}"))
        })?;
        ids.push(parsed);
    }
    Ok(ids)
}

pub(super) fn path_text(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}
