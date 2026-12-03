//! 插件私有存储：按插件身份命名空间隔离的键值表，落在同一个 `plugins.db`。
//!
//! 隔离靠复合主键 `(plugin_id, key)` 与「每条语句都带 `plugin_id`」保证：调用方
//! 只能传插件标识，读不到别的命名空间；沙箱拿不到宿主连接，只能经消息总线请求。
//! 配额取自清单的 `plugin.storage.quotaKb`，缺省用 [`DEFAULT_QUOTA_KB`]。

use crate::PluginRegistry;
use crate::domain::CapabilityId;
use crate::manifest::Manifest;
use adl_errors::AppError;
use rusqlite::OptionalExtension;

/// 清单未声明 `quotaKb` 时的宿主默认配额。
pub const DEFAULT_QUOTA_KB: u32 = 5120;

/// 单条键的长度上限（字节）；键是插件自定义的短标识，不需要长文本。
const KEY_MAX_BYTES: usize = 256;

/// 已用字节数的统计口径：SQLite 的 `LENGTH` 对 TEXT 返回字符数，转 BLOB 才是字节。
const SQL_USED_BYTES: &str = "SELECT COALESCE(SUM(LENGTH(CAST(value AS BLOB))), 0) \
                              FROM plugin_storage WHERE plugin_id = ?1 AND key <> ?2";

impl PluginRegistry {
    /// 读取插件自己的一个键；不存在时返回 `None`。
    ///
    /// 读取同样要求已授权 `plugin.storage`：未授权的插件不应通过读取探测宿主状态。
    pub fn storage_get(&self, id: &str, key: &str) -> Result<Option<String>, AppError> {
        let plugin = self.get(id)?;
        require_storage_grant(&plugin)?;
        validate_key(id, key)?;
        let conn = self.connection()?;
        conn.query_row(
            "SELECT value FROM plugin_storage WHERE plugin_id = ?1 AND key = ?2",
            rusqlite::params![id, key],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| AppError::Storage(format!("读取插件 {id} 的存储失败：{error}")))
    }

    /// 写入插件自己的一个键；超出配额时不写入并返回明确错误。
    pub fn storage_set(
        &self,
        id: &str,
        key: &str,
        value: &str,
        updated_at: &str,
    ) -> Result<(), AppError> {
        let plugin = self.get(id)?;
        require_storage_grant(&plugin)?;
        require_running(id, plugin.status)?;
        validate_key(id, key)?;

        let quota_kb = self.storage_quota_kb(id)?;
        let quota_bytes = u64::from(quota_kb) * 1024;
        let conn = self.connection()?;
        let used: i64 = conn
            .query_row(SQL_USED_BYTES, rusqlite::params![id, key], |row| row.get(0))
            .map_err(|error| AppError::Storage(format!("统计插件 {id} 的存储用量失败：{error}")))?;
        let used = u64::try_from(used).unwrap_or(0);
        let incoming = value.len() as u64;
        if used + incoming > quota_bytes {
            return Err(AppError::InvalidInput(format!(
                "插件 {id} 的存储配额不足：上限 {quota_kb} KB，已用 {} KB，本次写入 {} KB",
                used.div_ceil(1024),
                incoming.div_ceil(1024)
            )));
        }

        conn.execute(
            "INSERT INTO plugin_storage (plugin_id, key, value, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(plugin_id, key) DO UPDATE SET
                 value = excluded.value,
                 updated_at = excluded.updated_at",
            rusqlite::params![id, key, value, updated_at],
        )
        .map_err(|error| AppError::Storage(format!("写入插件 {id} 的存储失败：{error}")))?;
        Ok(())
    }

    /// 删除插件自己的一个键；返回是否确有数据被删除。
    pub fn storage_delete(&self, id: &str, key: &str) -> Result<bool, AppError> {
        let plugin = self.get(id)?;
        require_storage_grant(&plugin)?;
        require_running(id, plugin.status)?;
        validate_key(id, key)?;
        let conn = self.connection()?;
        let deleted = conn
            .execute(
                "DELETE FROM plugin_storage WHERE plugin_id = ?1 AND key = ?2",
                rusqlite::params![id, key],
            )
            .map_err(|error| AppError::Storage(format!("删除插件 {id} 的存储失败：{error}")))?;
        Ok(deleted > 0)
    }

    /// 该插件当前生效的配额（KB）：清单声明优先，否则宿主默认值。
    fn storage_quota_kb(&self, id: &str) -> Result<u32, AppError> {
        Ok(quota_of(&self.manifest_of(id)?).unwrap_or(DEFAULT_QUOTA_KB))
    }
}

/// 从清单里取 `plugin.storage.quotaKb`。
pub fn quota_of(manifest: &Manifest) -> Option<u32> {
    manifest.capabilities.iter().find_map(|capability| match capability {
        crate::manifest::Capability::Storage { quota_kb } => *quota_kb,
        _ => None,
    })
}

fn require_storage_grant(plugin: &crate::InstalledPlugin) -> Result<(), AppError> {
    if !plugin.grants.contains(&CapabilityId::Storage) {
        return Err(AppError::ApprovalRequired(format!(
            "插件 {} 未授权能力 plugin.storage",
            plugin.id
        )));
    }
    Ok(())
}

fn require_running(id: &str, status: crate::PluginStatus) -> Result<(), AppError> {
    if status == crate::PluginStatus::Disabled {
        return Err(AppError::InvalidInput(format!("插件 {id} 未启用，不能修改存储")));
    }
    Ok(())
}

fn validate_key(id: &str, key: &str) -> Result<(), AppError> {
    if key.trim().is_empty() {
        return Err(AppError::InvalidInput("存储键不能为空".to_string()));
    }
    if key.len() > KEY_MAX_BYTES {
        return Err(AppError::InvalidInput(format!("插件 {id} 的存储键超过 {KEY_MAX_BYTES} 字节")));
    }
    if key.chars().any(|ch| ch.is_control()) {
        return Err(AppError::InvalidInput("存储键不能包含控制字符".to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PluginRegistry;
    use semver::Version;
    use std::path::{Path, PathBuf};

    const NOW: &str = "2026-12-03T12:00:00Z";

    struct Fixture {
        temp: tempfile::TempDir,
        db: PathBuf,
        plugins_dir: PathBuf,
    }

    impl Fixture {
        fn new(files: &[(&str, &str)]) -> Self {
            let temp = tempfile::tempdir().unwrap();
            for (name, body) in files {
                let dir = temp.path().join(name);
                std::fs::create_dir_all(dir.join("panel")).unwrap();
                std::fs::write(dir.join("panel/index.html"), name).unwrap();
                std::fs::write(dir.join("adlo-plugin.json"), body).unwrap();
            }
            Self {
                db: temp.path().join("plugins.db"),
                plugins_dir: temp.path().join("plugins"),
                temp,
            }
        }

        fn source(&self, name: &str) -> PathBuf {
            self.temp.path().join(name)
        }

        fn open(&self) -> PluginRegistry {
            PluginRegistry::open(&self.db, &self.plugins_dir, Version::parse("0.1.0").unwrap())
                .unwrap()
        }
    }

    fn manifest(id: &str, quota: Option<u32>) -> String {
        let quota = quota.map(|kb| format!(", \"quotaKb\": {kb}")).unwrap_or_default();
        format!(
            r#"{{
              "spec": "adlo-plugin/0.1",
              "id": "{id}",
              "name": "{id}",
              "version": "1.0.0",
              "domain": "browser",
              "entry": {{ "panel": "panel/index.html" }},
              "capabilities": [{{ "id": "panel.ui" }}, {{ "id": "plugin.storage"{quota} }}]
            }}"#
        )
    }

    /// 装好并置为「已同意 + 已启用」。
    fn ready(registry: &PluginRegistry, source: &Path, id: &str) {
        use crate::CapabilityId;
        registry.install_from_dir(source, NOW).unwrap();
        registry.record_consent(id, &[CapabilityId::Storage]).unwrap();
        registry.set_status(id, crate::PluginStatus::Enabled).unwrap();
    }

    #[test]
    fn data_survives_reopen() {
        let fixture = Fixture::new(&[("demo", &manifest("dev.example.demo", Some(64)))]);
        {
            let registry = fixture.open();
            ready(&registry, &fixture.source("demo"), "dev.example.demo");
            registry.storage_set("dev.example.demo", "theme", "dark", NOW).unwrap();
        }

        let reopened = fixture.open();
        assert_eq!(
            reopened.storage_get("dev.example.demo", "theme").unwrap(),
            Some("dark".to_string())
        );
    }

    #[test]
    fn namespaces_are_isolated() {
        let fixture = Fixture::new(&[
            ("a", &manifest("dev.example.a", Some(64))),
            ("b", &manifest("dev.example.b", Some(64))),
        ]);
        let registry = fixture.open();
        ready(&registry, &fixture.source("a"), "dev.example.a");
        ready(&registry, &fixture.source("b"), "dev.example.b");

        registry.storage_set("dev.example.a", "shared", "from-a", NOW).unwrap();
        registry.storage_set("dev.example.b", "shared", "from-b", NOW).unwrap();
        registry.storage_set("dev.example.a", "only-a", "x", NOW).unwrap();

        assert_eq!(
            registry.storage_get("dev.example.a", "shared").unwrap().as_deref(),
            Some("from-a")
        );
        assert_eq!(
            registry.storage_get("dev.example.b", "shared").unwrap().as_deref(),
            Some("from-b")
        );
        assert_eq!(registry.storage_get("dev.example.b", "only-a").unwrap(), None);
    }

    #[test]
    fn ungranted_plugin_cannot_read_or_write() {
        use crate::CapabilityId;
        let fixture = Fixture::new(&[("demo", &manifest("dev.example.demo", Some(64)))]);
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source("demo"), NOW).unwrap();
        registry.record_consent("dev.example.demo", &[CapabilityId::PanelUi]).unwrap();
        registry.set_status("dev.example.demo", crate::PluginStatus::Enabled).unwrap();

        let read = registry.storage_get("dev.example.demo", "k").unwrap_err();
        assert!(matches!(read, AppError::ApprovalRequired(_)), "{read}");
        let write = registry.storage_set("dev.example.demo", "k", "v", NOW).unwrap_err();
        assert!(matches!(write, AppError::ApprovalRequired(_)), "{write}");

        registry.record_consent("dev.example.demo", &[CapabilityId::Storage]).unwrap();
        assert_eq!(
            registry.storage_get("dev.example.demo", "k").unwrap(),
            None,
            "被拒的写入不得留下数据"
        );
    }

    #[test]
    fn quota_is_enforced_without_partial_write() {
        let fixture = Fixture::new(&[("demo", &manifest("dev.example.demo", Some(1)))]);
        let registry = fixture.open();
        ready(&registry, &fixture.source("demo"), "dev.example.demo");

        registry.storage_set("dev.example.demo", "k1", &"a".repeat(900), NOW).unwrap();

        let error =
            registry.storage_set("dev.example.demo", "k2", &"b".repeat(200), NOW).unwrap_err();
        assert!(matches!(error, AppError::InvalidInput(_)), "{error}");
        assert_eq!(registry.storage_get("dev.example.demo", "k2").unwrap(), None, "超配额不得写入");

        // 覆写自身按「排除当前键后的用量」算，不重复占额。
        registry.storage_set("dev.example.demo", "k1", &"c".repeat(1000), NOW).unwrap();
        // 但单值本身超过上限仍要拒绝。
        let too_large =
            registry.storage_set("dev.example.demo", "k1", &"d".repeat(2000), NOW).unwrap_err();
        assert!(matches!(too_large, AppError::InvalidInput(_)), "{too_large}");
    }

    #[test]
    fn disabled_plugin_cannot_write() {
        let fixture = Fixture::new(&[("demo", &manifest("dev.example.demo", Some(64)))]);
        let registry = fixture.open();
        ready(&registry, &fixture.source("demo"), "dev.example.demo");
        registry.set_status("dev.example.demo", crate::PluginStatus::Disabled).unwrap();

        let error = registry.storage_set("dev.example.demo", "k", "v", NOW).unwrap_err();
        assert!(matches!(error, AppError::InvalidInput(_)), "{error}");
    }

    #[test]
    fn delete_reports_whether_a_row_existed() {
        let fixture = Fixture::new(&[("demo", &manifest("dev.example.demo", Some(64)))]);
        let registry = fixture.open();
        ready(&registry, &fixture.source("demo"), "dev.example.demo");
        registry.storage_set("dev.example.demo", "k", "v", NOW).unwrap();

        assert!(registry.storage_delete("dev.example.demo", "k").unwrap());
        assert!(!registry.storage_delete("dev.example.demo", "k").unwrap());
        assert_eq!(registry.storage_get("dev.example.demo", "k").unwrap(), None);
    }

    #[test]
    fn uninstall_drops_storage() {
        let fixture = Fixture::new(&[("demo", &manifest("dev.example.demo", Some(64)))]);
        let registry = fixture.open();
        ready(&registry, &fixture.source("demo"), "dev.example.demo");
        registry.storage_set("dev.example.demo", "k", "v", NOW).unwrap();

        registry.uninstall("dev.example.demo").unwrap();

        let conn = registry.connection().unwrap();
        let left: i64 =
            conn.query_row("SELECT COUNT(*) FROM plugin_storage", [], |row| row.get(0)).unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn rejects_unusable_keys() {
        let fixture = Fixture::new(&[("demo", &manifest("dev.example.demo", Some(64)))]);
        let registry = fixture.open();
        ready(&registry, &fixture.source("demo"), "dev.example.demo");

        for key in ["", "   ", "a\u{0}b", &"k".repeat(KEY_MAX_BYTES + 1)] {
            let error = registry.storage_set("dev.example.demo", key, "v", NOW).unwrap_err();
            assert!(matches!(error, AppError::InvalidInput(_)), "键 {key:?}：{error}");
        }
    }
}
