//! 插件注册表：把校验通过的插件复制进宿主数据目录，并在独立 SQLite 中记账。

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::PluginError;
use crate::manifest::{DomainKind, Manifest};

/// 宿主侧持有的插件副本与记账信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPlugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub domain: DomainKind,
    pub status: PluginStatus,
    pub consented: bool,
    pub grants: Vec<String>,
    pub install_dir: PathBuf,
    pub source_dir: PathBuf,
    pub installed_at: String,
}

/// 持久化的插件生命周期状态。运行态（running/error）是派生值，不落库。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginStatus {
    Enabled,
    Stopped,
    Disabled,
}

impl PluginStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::Stopped => "stopped",
            Self::Disabled => "disabled",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, PluginError> {
        match raw {
            "enabled" => Ok(Self::Enabled),
            "stopped" => Ok(Self::Stopped),
            "disabled" => Ok(Self::Disabled),
            other => Err(PluginError::Corrupt {
                id: String::new(),
                reason: format!("未知状态 {other}"),
            }),
        }
    }
}

impl std::fmt::Display for PluginStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS plugins (
    id            TEXT PRIMARY KEY,
    name          TEXT NOT NULL,
    version       TEXT NOT NULL,
    domain        TEXT NOT NULL,
    status        TEXT NOT NULL,
    consented     INTEGER NOT NULL,
    grants        TEXT NOT NULL,
    manifest_json TEXT NOT NULL,
    install_dir   TEXT NOT NULL,
    source_dir    TEXT NOT NULL,
    installed_at  TEXT NOT NULL
);
";

const SELECT_COLUMNS: &str = "id, name, version, domain, status, consented, grants, \
                              manifest_json, install_dir, source_dir, installed_at";

/// 清单文件名；导入流程只读取此文件。
pub const MANIFEST_FILE: &str = "adlo-plugin.json";

/// 插件图标上限（字节），与 README §7 决策 I 一致。
const ICON_MAX_BYTES: u64 = 64 * 1024;

/// 插件注册表。数据库与插件副本目录都由调用方给定，crate 不解析宿主数据根。
pub struct PluginRegistry {
    conn: Connection,
    plugins_dir: PathBuf,
}

impl PluginRegistry {
    /// 打开（必要时创建）注册表，并确保副本目录存在。
    pub fn open(db_path: &Path, plugins_dir: &Path) -> Result<Self, PluginError> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::create_dir_all(plugins_dir)?;
        let conn = Connection::open(db_path)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn, plugins_dir: plugins_dir.to_path_buf() })
    }

    /// 全部已登记插件，按标识排序。
    pub fn list(&self) -> Result<Vec<InstalledPlugin>, PluginError> {
        let sql = format!("SELECT {SELECT_COLUMNS} FROM plugins ORDER BY id");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], row_to_plugin)?;
        let mut plugins = Vec::new();
        for row in rows {
            plugins.push(row?);
        }
        Ok(plugins)
    }

    /// 按标识取单个插件。
    pub fn get(&self, id: &str) -> Result<InstalledPlugin, PluginError> {
        let sql = format!("SELECT {SELECT_COLUMNS} FROM plugins WHERE id = ?1");
        self.conn
            .query_row(&sql, params![id], row_to_plugin)
            .optional()?
            .ok_or_else(|| PluginError::NotFound { id: id.to_string() })
    }

    /// 从本地目录导入插件：校验清单 → 复制副本 → 记账。
    ///
    /// 同版本重复导入被拒绝；版本变化视为重新导入，副本替换、授权清空并回到
    /// `disabled + 未同意`，等待用户重新确认。
    pub fn install_from_dir(
        &self,
        source_dir: &Path,
        installed_at: &str,
    ) -> Result<InstalledPlugin, PluginError> {
        let manifest_path = source_dir.join(MANIFEST_FILE);
        let raw = match fs::read_to_string(&manifest_path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(PluginError::InvalidField {
                    field: "adlo-plugin.json",
                    reason: "插件目录缺少 adlo-plugin.json".to_string(),
                });
            },
            Err(error) => return Err(PluginError::Io(error)),
        };
        let manifest = Manifest::parse(&raw)?;
        let id = manifest.id.as_str().to_string();

        let existing = self.find(&id)?;
        if let Some(existing) = existing.as_ref() {
            if existing.version == manifest.version.to_string() {
                return Err(PluginError::AlreadyInstalled {
                    id: id.clone(),
                    version: existing.version.clone(),
                });
            }
        }

        let staging = self.plugins_dir.join(format!(".staging-{id}-{}", unique_stamp()));
        if let Err(error) = copy_tree(source_dir, &staging) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
        if let Err(error) = check_icon(&staging, &manifest) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }

        let install_dir = self.plugins_dir.join(&id);
        if let Some(existing) = existing.as_ref() {
            remove_dir_if_present(&existing.install_dir)?;
        }
        if let Err(error) = fs::rename(&staging, &install_dir) {
            let _ = fs::remove_dir_all(&staging);
            return Err(PluginError::Io(error));
        }

        if let Err(error) = self.upsert(&manifest, &raw, &install_dir, source_dir, installed_at) {
            let _ = fs::remove_dir_all(&install_dir);
            return Err(error);
        }

        self.get(&id)
    }

    /// 记录插件当前状态；不可用域不允许被启用。
    pub fn set_status(&self, id: &str, status: PluginStatus) -> Result<(), PluginError> {
        let plugin = self.get(id)?;
        if status == PluginStatus::Enabled && !plugin.domain.is_enabled() {
            return Err(PluginError::DomainUnavailable {
                id: id.to_string(),
                domain: plugin.domain.as_str().to_string(),
            });
        }
        self.conn.execute(
            "UPDATE plugins SET status = ?2 WHERE id = ?1",
            params![id, status.as_str()],
        )?;
        Ok(())
    }

    /// 写入授权列表；只允许授权清单里声明过的能力。
    pub fn set_grants(&self, id: &str, grants: &[&str]) -> Result<(), PluginError> {
        let manifest = self.manifest_of(id)?;
        let mut accepted = Vec::with_capacity(grants.len());
        for grant in grants {
            if !manifest.declares(grant) {
                return Err(PluginError::UndeclaredGrant {
                    id: id.to_string(),
                    capability: (*grant).to_string(),
                });
            }
            if !accepted.iter().any(|existing: &String| existing == grant) {
                accepted.push((*grant).to_string());
            }
        }
        let serialized = serde_json::to_string(&accepted)?;
        self.conn
            .execute("UPDATE plugins SET grants = ?2 WHERE id = ?1", params![id, serialized])?;
        Ok(())
    }

    /// 记录用户是否已完成该身份的显式同意。
    pub fn set_consented(&self, id: &str, consented: bool) -> Result<(), PluginError> {
        let changed = self.conn.execute(
            "UPDATE plugins SET consented = ?2 WHERE id = ?1",
            params![id, i64::from(consented)],
        )?;
        if changed == 0 {
            return Err(PluginError::NotFound { id: id.to_string() });
        }
        Ok(())
    }

    /// 卸载：删除注册项与宿主副本，**不触碰用户源目录**。
    pub fn uninstall(&self, id: &str) -> Result<(), PluginError> {
        let plugin = self.get(id)?;
        self.conn.execute("DELETE FROM plugins WHERE id = ?1", params![id])?;
        remove_dir_if_present(&plugin.install_dir)
    }

    /// 已登记插件的清单（重新解析落库的原文，保证与安装时一致）。
    pub fn manifest_of(&self, id: &str) -> Result<Manifest, PluginError> {
        let json: Option<String> = self
            .conn
            .query_row("SELECT manifest_json FROM plugins WHERE id = ?1", params![id], |row| {
                row.get(0)
            })
            .optional()?;
        let json = json.ok_or_else(|| PluginError::NotFound { id: id.to_string() })?;
        Manifest::parse(&json)
    }

    fn find(&self, id: &str) -> Result<Option<InstalledPlugin>, PluginError> {
        let sql = format!("SELECT {SELECT_COLUMNS} FROM plugins WHERE id = ?1");
        self.conn.query_row(&sql, params![id], row_to_plugin).optional().map_err(PluginError::from)
    }

    fn upsert(
        &self,
        manifest: &Manifest,
        manifest_json: &str,
        install_dir: &Path,
        source_dir: &Path,
        installed_at: &str,
    ) -> Result<(), PluginError> {
        self.conn.execute(
            "INSERT INTO plugins (
                 id, name, version, domain, status, consented, grants,
                 manifest_json, install_dir, source_dir, installed_at
             ) VALUES (?1, ?2, ?3, ?4, 'disabled', 0, '[]', ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                 name = excluded.name,
                 version = excluded.version,
                 domain = excluded.domain,
                 status = 'disabled',
                 consented = 0,
                 grants = '[]',
                 manifest_json = excluded.manifest_json,
                 install_dir = excluded.install_dir,
                 source_dir = excluded.source_dir,
                 installed_at = excluded.installed_at",
            params![
                manifest.id.as_str(),
                manifest.name,
                manifest.version.to_string(),
                manifest.domain.as_str(),
                manifest_json,
                path_text(install_dir),
                path_text(source_dir),
                installed_at,
            ],
        )?;
        Ok(())
    }
}

/// 读取一行登记记录。`manifest_json` 不在此结构里暴露，按需经 `manifest_of` 取。
fn row_to_plugin(row: &rusqlite::Row<'_>) -> rusqlite::Result<InstalledPlugin> {
    let id: String = row.get(0)?;
    let status_raw: String = row.get(4)?;
    let domain_raw: String = row.get(3)?;
    let grants_raw: String = row.get(6)?;
    let domain = DomainKind::parse(&domain_raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(error))
    })?;
    let status = PluginStatus::parse(&status_raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(error))
    })?;
    let grants: Vec<String> = serde_json::from_str(&grants_raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(6, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(InstalledPlugin {
        id,
        name: row.get(1)?,
        version: row.get(2)?,
        domain,
        status,
        consented: row.get::<_, i64>(5)? != 0,
        grants,
        install_dir: PathBuf::from(row.get::<_, String>(8)?),
        source_dir: PathBuf::from(row.get::<_, String>(9)?),
        installed_at: row.get(10)?,
    })
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// 递归复制插件目录；当前实现遇到符号链接直接报错，避免复制越出源目录。
fn copy_tree(source: &Path, target: &Path) -> Result<(), PluginError> {
    let metadata = fs::symlink_metadata(source)?;
    if metadata.file_type().is_symlink() {
        return Err(PluginError::InvalidPath {
            path: path_text(source),
            reason: "插件目录不能包含符号链接",
        });
    }
    if metadata.is_file() {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, target)?;
        return Ok(());
    }
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            return Err(PluginError::InvalidPath {
                path: path_text(&entry.path()),
                reason: "插件目录不能包含符号链接",
            });
        }
        copy_tree(&entry.path(), &target.join(entry.file_name()))?;
    }
    Ok(())
}

fn check_icon(staging: &Path, manifest: &Manifest) -> Result<(), PluginError> {
    let Some(icon) = manifest.icon.as_ref() else {
        return Ok(());
    };
    let path = staging.join(icon.as_str());
    let metadata = match fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(PluginError::InvalidPath {
                path: icon.as_str().to_string(),
                reason: "清单声明的图标文件不存在",
            });
        },
        Err(error) => return Err(PluginError::Io(error)),
    };
    if metadata.len() > ICON_MAX_BYTES {
        return Err(PluginError::InvalidField {
            field: "icon",
            reason: format!("图标不得超过 {} KB", ICON_MAX_BYTES / 1024),
        });
    }
    Ok(())
}

fn remove_dir_if_present(dir: &Path) -> Result<(), PluginError> {
    if !dir.exists() {
        return Ok(());
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}

fn unique_stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default()
}
#[cfg(test)]
mod tests {
    use super::*;

    fn manifest_json(version: &str, domain: &str) -> String {
        // 终端/应用域在 v1 只允许面板 UI，能力表随域收窄，避免触发能力-域校验。
        let capabilities = if domain == "browser" {
            r#"{ "id": "panel.ui" }, { "id": "plugin.storage", "quotaKb": 1024 }"#
        } else {
            r#"{ "id": "panel.ui" }"#
        };
        format!(
            r#"{{
              "spec": "adlo-plugin/0.1",
              "id": "dev.example.demo",
              "name": "演示插件",
              "version": "{version}",
              "domain": "{domain}",
              "entry": {{ "panel": "panel/index.html" }},
              "capabilities": [ {capabilities} ]
            }}"#
        )
    }

    struct Fixture {
        _temp: tempfile::TempDir,
        source: PathBuf,
        db: PathBuf,
        plugins_dir: PathBuf,
    }

    fn make_fixture(version: &str, domain: &str) -> Fixture {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        fs::create_dir_all(source.join("panel")).unwrap();
        fs::write(source.join("adlo-plugin.json"), manifest_json(version, domain)).unwrap();
        fs::write(source.join("panel/index.html"), version).unwrap();
        let db = temp.path().join("plugins.db");
        let plugins_dir = temp.path().join("plugins");
        Fixture { _temp: temp, source, db, plugins_dir }
    }

    fn open(fixture: &Fixture) -> PluginRegistry {
        PluginRegistry::open(&fixture.db, &fixture.plugins_dir).unwrap()
    }

    #[test]
    fn install_copies_files_and_registers_plugin() {
        let fixture = make_fixture("1.0.0", "browser");
        let registry = open(&fixture);

        let plugin = registry.install_from_dir(&fixture.source, "2026-12-03T12:00:00Z").unwrap();

        assert_eq!(plugin.id, "dev.example.demo");
        assert_eq!(plugin.name, "演示插件");
        assert_eq!(plugin.version, "1.0.0");
        assert_eq!(plugin.domain, DomainKind::Browser);
        assert_eq!(plugin.status, PluginStatus::Disabled);
        assert!(!plugin.consented);
        assert!(plugin.grants.is_empty());
        assert!(plugin.install_dir.join("panel/index.html").exists());
        assert!(fixture.source.join("panel/index.html").exists(), "源目录不得被改动");
        assert_eq!(registry.list().unwrap().len(), 1);
    }

    #[test]
    fn invalid_manifest_leaves_no_trace() {
        let fixture = make_fixture("1.0.0", "browser");
        fs::write(fixture.source.join("adlo-plugin.json"), "{ not json").unwrap();
        let registry = open(&fixture);

        let error = registry
            .install_from_dir(&fixture.source, "2026-12-03T12:00:00Z")
            .expect_err("invalid manifest must fail");

        assert!(matches!(error, PluginError::Json(_)), "{error}");
        assert!(registry.list().unwrap().is_empty());
        assert_eq!(fs::read_dir(&fixture.plugins_dir).unwrap().count(), 0);
    }

    #[test]
    fn reimport_same_version_is_rejected() {
        let fixture = make_fixture("1.0.0", "browser");
        let registry = open(&fixture);
        registry.install_from_dir(&fixture.source, "2026-12-03T12:00:00Z").unwrap();

        let error = registry
            .install_from_dir(&fixture.source, "2026-12-03T12:05:00Z")
            .expect_err("same version must be rejected");

        assert!(matches!(error, PluginError::AlreadyInstalled { .. }), "{error}");
        assert_eq!(registry.list().unwrap().len(), 1);
    }

    #[test]
    fn version_change_disables_and_clears_grants() {
        let fixture = make_fixture("1.0.0", "browser");
        let registry = open(&fixture);
        registry.install_from_dir(&fixture.source, "2026-12-03T12:00:00Z").unwrap();
        registry.set_grants("dev.example.demo", &["panel.ui", "plugin.storage"]).unwrap();
        registry.set_consented("dev.example.demo", true).unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();

        let upgraded = make_fixture("2.0.0", "browser");
        let plugin = registry.install_from_dir(&upgraded.source, "2026-12-03T12:30:00Z").unwrap();

        assert_eq!(plugin.version, "2.0.0");
        assert_eq!(plugin.status, PluginStatus::Disabled);
        assert!(!plugin.consented);
        assert!(plugin.grants.is_empty());
        assert_eq!(
            fs::read_to_string(plugin.install_dir.join("panel/index.html")).unwrap(),
            "2.0.0"
        );
    }

    #[test]
    fn uninstall_removes_copy_but_keeps_source() {
        let fixture = make_fixture("1.0.0", "browser");
        let registry = open(&fixture);
        let plugin = registry.install_from_dir(&fixture.source, "2026-12-03T12:00:00Z").unwrap();

        registry.uninstall("dev.example.demo").unwrap();

        assert!(registry.list().unwrap().is_empty());
        assert!(!plugin.install_dir.exists());
        assert!(fixture.source.join("panel/index.html").exists());
    }

    #[test]
    fn grants_and_status_survive_reopen() {
        let fixture = make_fixture("1.0.0", "browser");
        let registry = open(&fixture);
        registry.install_from_dir(&fixture.source, "2026-12-03T12:00:00Z").unwrap();
        registry.set_grants("dev.example.demo", &["panel.ui"]).unwrap();
        registry.set_consented("dev.example.demo", true).unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Stopped).unwrap();
        drop(registry);

        let reopened = open(&fixture);
        let plugin = reopened.get("dev.example.demo").unwrap();

        assert_eq!(plugin.status, PluginStatus::Stopped);
        assert!(plugin.consented);
        assert_eq!(plugin.grants, vec!["panel.ui".to_string()]);
    }

    #[test]
    fn undeclared_grant_is_rejected() {
        let fixture = make_fixture("1.0.0", "browser");
        let registry = open(&fixture);
        registry.install_from_dir(&fixture.source, "2026-12-03T12:00:00Z").unwrap();

        let error = registry
            .set_grants("dev.example.demo", &["browser.contentScript"])
            .expect_err("grants must be declared");

        assert!(matches!(error, PluginError::UndeclaredGrant { .. }), "{error}");
        assert!(registry.get("dev.example.demo").unwrap().grants.is_empty());
    }

    #[test]
    fn disabled_domain_cannot_be_enabled() {
        let fixture = make_fixture("1.0.0", "terminal");
        let registry = open(&fixture);
        registry.install_from_dir(&fixture.source, "2026-12-03T12:00:00Z").unwrap();

        let error = registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .expect_err("terminal domain is reserved");

        assert!(matches!(error, PluginError::DomainUnavailable { .. }), "{error}");
        assert_eq!(registry.get("dev.example.demo").unwrap().status, PluginStatus::Disabled);
    }
}
