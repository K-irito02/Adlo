//! 插件私有存储：按插件身份命名空间隔离的键值表，落在同一个 `plugins.db`。
//!
//! 隔离靠复合主键 `(plugin_id, key)` 与「每条语句都带 `plugin_id`」保证：调用方
//! 只能传插件标识，读不到别的命名空间；沙箱拿不到宿主连接，只能经消息总线请求。
//! 配额取自清单的 `plugin.storage.quotaKb`，缺省用 [`DEFAULT_QUOTA_KB`]。

use rusqlite::{OptionalExtension, TransactionBehavior};

use crate::PluginRegistry;
use crate::capability::CapabilityId;
use crate::error::PluginError;
use crate::manifest::Manifest;

/// 清单未声明 `quotaKb` 时的宿主默认配额。
pub(crate) const DEFAULT_QUOTA_KB: u32 = 5120;

/// 单条键的长度上限（字节）；键是插件自定义的短标识，不需要长文本。
///
/// 与 `shared/ipc/plugin-bus.ts` 的 `KEY_MAX_BYTES` 成对：两侧的边界用例各自钉住
/// 字面量，改动一侧必须同步另一侧，否则超长键会在总线放行、到内核才被拒绝。
const KEY_MAX_BYTES: usize = 256;

/// 已用字节数的统计口径：SQLite 的 `LENGTH` 对 TEXT 返回字符数，转 BLOB 才是字节。
const SQL_USED_BYTES: &str = "SELECT COALESCE(SUM(LENGTH(CAST(value AS BLOB))), 0) \
                              FROM plugin_storage WHERE plugin_id = ?1 AND key <> ?2";

/// 宿主保留配置键：插件写入它，宿主在注入时读出并注入为 `window.__adloPluginConfig`。
pub(crate) const RESERVED_CONFIG_KEY: &str = "__adlo.config";

impl PluginRegistry {
    /// 读取插件自己的一个键；不存在时返回 `None`。
    ///
    /// 读取同样要求已授权 `plugin.storage`：未授权的插件不应通过读取探测宿主状态。
    ///
    /// 与写入不同，读取不看生命周期状态：它不改变任何数据，且 `disabled` 的插件
    /// 面板不会挂载，实际只有宿主自己会读。
    pub fn storage_get(&self, id: &str, key: &str) -> Result<Option<String>, PluginError> {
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
        .map_err(|error| PluginError::Storage(format!("读取插件 {id} 的存储失败：{error}")))
    }

    /// 写入插件自己的一个键；超出配额时不写入并返回明确错误。
    pub fn storage_set(
        &self,
        id: &str,
        key: &str,
        value: &str,
        updated_at: &str,
    ) -> Result<(), PluginError> {
        let plugin = self.get(id)?;
        require_storage_grant(&plugin)?;
        require_running(id, plugin.status)?;
        validate_key(id, key)?;

        let quota_kb = self.storage_quota_kb(id)?;
        let quota_bytes = u64::from(quota_kb) * 1024;
        let incoming = value.len() as u64;

        // 用量判定与写入放在同一个即时事务里：先取写锁再统计，避免并发写各自
        // 通过检查后一起超额。
        let mut conn = self.connection()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| PluginError::Storage(format!("开启存储写事务失败：{error}")))?;
        let used: i64 = tx
            .query_row(SQL_USED_BYTES, rusqlite::params![id, key], |row| row.get(0))
            .map_err(|error| {
                PluginError::Storage(format!("统计插件 {id} 的存储用量失败：{error}"))
            })?;
        let used = used.max(0) as u64;
        if used + incoming > quota_bytes {
            return Err(PluginError::InvalidInput(format!(
                "插件 {id} 的存储配额不足：上限 {quota_kb} KB，已用 {} KB，本次写入 {} KB",
                used.div_ceil(1024),
                incoming.div_ceil(1024)
            )));
        }

        tx.execute(
            "INSERT INTO plugin_storage (plugin_id, key, value, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(plugin_id, key) DO UPDATE SET
                 value = excluded.value,
                 updated_at = excluded.updated_at",
            rusqlite::params![id, key, value, updated_at],
        )
        .map_err(|error| PluginError::Storage(format!("写入插件 {id} 的存储失败：{error}")))?;
        tx.commit()
            .map_err(|error| PluginError::Storage(format!("提交存储写事务失败：{error}")))?;
        Ok(())
    }

    /// 删除插件自己的一个键；返回是否确有数据被删除。
    pub fn storage_delete(&self, id: &str, key: &str) -> Result<bool, PluginError> {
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
            .map_err(|error| PluginError::Storage(format!("删除插件 {id} 的存储失败：{error}")))?;
        Ok(deleted > 0)
    }

    /// 清空该插件的全部私有存储键（「清空本插件数据」，票 15 决策 I）。
    ///
    /// 与逐键 `storage_delete` 不同，这是显式的用户意图，因此不看生命周期状态、
    /// 也不要求 `plugin.storage` 仍被授权：禁用/重新确认后用户仍应能清干净自己的数据。
    /// 返回删除的行数（0 表示本来就没有数据）。
    pub fn storage_clear(&self, id: &str) -> Result<u64, PluginError> {
        self.get(id)?;
        let conn = self.connection()?;
        let deleted = conn
            .execute(
                "DELETE FROM plugin_storage WHERE plugin_id = ?1",
                rusqlite::params![id],
            )
            .map_err(|error| PluginError::Storage(format!("清空插件 {id} 的存储失败：{error}")))?;
        Ok(deleted as u64)
    }

    /// 该插件当前生效的配额（KB）：清单声明优先，否则宿主默认值。
    fn storage_quota_kb(&self, id: &str) -> Result<u32, PluginError> {
        Ok(quota_of(&self.manifest_of(id)?).unwrap_or(DEFAULT_QUOTA_KB))
    }

    /// 读取宿主保留配置键 `__adlo.config`。
    ///
    /// 未授权 `plugin.storage` 或键不存在都返回 `None`（不是错误）：插件可以只声明
    /// `browser.contentScript` 而不用存储，注入时不应因此失败。
    pub fn config_of(&self, id: &str) -> Result<Option<String>, PluginError> {
        let plugin = self.get(id)?;
        if !plugin.grants.contains(&CapabilityId::Storage) {
            return Ok(None);
        }
        let conn = self.connection()?;
        conn.query_row(
            "SELECT value FROM plugin_storage WHERE plugin_id = ?1 AND key = ?2",
            rusqlite::params![id, RESERVED_CONFIG_KEY],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| PluginError::Storage(format!("读取插件 {id} 的配置失败：{error}")))
    }
}

/// 从清单里取 `plugin.storage.quotaKb`。
fn quota_of(manifest: &Manifest) -> Option<u32> {
    manifest
        .capabilities
        .iter()
        .find_map(|capability| match capability {
            crate::manifest::Capability::Storage { quota_kb } => *quota_kb,
            _ => None,
        })
}

fn require_storage_grant(plugin: &crate::InstalledPlugin) -> Result<(), PluginError> {
    if !plugin.grants.contains(&CapabilityId::Storage) {
        return Err(PluginError::ApprovalRequired(format!(
            "插件 {} 未授权能力 plugin.storage",
            plugin.id
        )));
    }
    Ok(())
}

/// `stopped` 仍挂载面板沙箱（决策 C），所以只有 `disabled` 拒绝写入。
fn require_running(id: &str, status: crate::PluginStatus) -> Result<(), PluginError> {
    if status == crate::PluginStatus::Disabled {
        return Err(PluginError::InvalidInput(format!(
            "插件 {id} 未启用，不能修改存储"
        )));
    }
    Ok(())
}

fn validate_key(id: &str, key: &str) -> Result<(), PluginError> {
    if key.trim().is_empty() {
        return Err(PluginError::InvalidInput("存储键不能为空".to_string()));
    }
    if key.len() > KEY_MAX_BYTES {
        return Err(PluginError::InvalidInput(format!(
            "插件 {id} 的存储键超过 {KEY_MAX_BYTES} 字节"
        )));
    }
    if key.chars().any(|ch| ch.is_control()) {
        return Err(PluginError::InvalidInput(
            "存储键不能包含控制字符".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::test_support::{Fixture, INSTALLED_AT as NOW, fixture_multi, manifest_body};

    /// 单插件夹具：只声明 `panel.ui` + `plugin.storage`。
    fn one(quota: Option<u32>) -> Fixture {
        let manifest = storage_manifest("dev.example.demo", quota);
        fixture_multi(&[("demo", &manifest)])
    }

    fn storage_manifest(id: &str, quota: Option<u32>) -> String {
        let quota = quota
            .map(|kb| format!(", \"quotaKb\": {kb}"))
            .unwrap_or_default();
        manifest_body(
            id,
            "1.0.0",
            &format!(r#"{{ "id": "panel.ui" }}, {{ "id": "plugin.storage"{quota} }}"#),
            "",
        )
    }

    /// 装好并置为「已同意 + 已启用」。
    fn ready(registry: &PluginRegistry, source: &Path, id: &str) {
        use crate::CapabilityId;
        registry.install_from_dir(source, NOW).unwrap();
        registry
            .record_consent(id, &[CapabilityId::Storage])
            .unwrap();
        registry
            .set_status(id, crate::PluginStatus::Enabled)
            .unwrap();
    }

    #[test]
    fn data_survives_reopen() {
        let fixture = one(Some(64));
        {
            let registry = fixture.open();
            ready(&registry, &fixture.dir("demo"), "dev.example.demo");
            registry
                .storage_set("dev.example.demo", "theme", "dark", NOW)
                .unwrap();
        }

        let reopened = fixture.open();
        assert_eq!(
            reopened.storage_get("dev.example.demo", "theme").unwrap(),
            Some("dark".to_string())
        );
    }

    #[test]
    fn namespaces_are_isolated() {
        let fixture = fixture_multi(&[
            ("a", &storage_manifest("dev.example.a", Some(64))),
            ("b", &storage_manifest("dev.example.b", Some(64))),
        ]);
        let registry = fixture.open();
        ready(&registry, &fixture.dir("a"), "dev.example.a");
        ready(&registry, &fixture.dir("b"), "dev.example.b");

        registry
            .storage_set("dev.example.a", "shared", "from-a", NOW)
            .unwrap();
        registry
            .storage_set("dev.example.b", "shared", "from-b", NOW)
            .unwrap();
        registry
            .storage_set("dev.example.a", "only-a", "x", NOW)
            .unwrap();

        assert_eq!(
            registry
                .storage_get("dev.example.a", "shared")
                .unwrap()
                .as_deref(),
            Some("from-a")
        );
        assert_eq!(
            registry
                .storage_get("dev.example.b", "shared")
                .unwrap()
                .as_deref(),
            Some("from-b")
        );
        assert_eq!(
            registry.storage_get("dev.example.b", "only-a").unwrap(),
            None
        );
    }

    #[test]
    fn ungranted_plugin_cannot_read_or_write() {
        use crate::CapabilityId;
        let fixture = one(Some(64));
        let registry = fixture.open();
        registry
            .install_from_dir(&fixture.dir("demo"), NOW)
            .unwrap();
        registry
            .record_consent("dev.example.demo", &[CapabilityId::PanelUi])
            .unwrap();
        registry
            .set_status("dev.example.demo", crate::PluginStatus::Enabled)
            .unwrap();

        let read = registry.storage_get("dev.example.demo", "k").unwrap_err();
        assert!(matches!(read, PluginError::ApprovalRequired(_)), "{read}");
        let write = registry
            .storage_set("dev.example.demo", "k", "v", NOW)
            .unwrap_err();
        assert!(matches!(write, PluginError::ApprovalRequired(_)), "{write}");

        registry
            .record_consent("dev.example.demo", &[CapabilityId::Storage])
            .unwrap();
        assert_eq!(
            registry.storage_get("dev.example.demo", "k").unwrap(),
            None,
            "被拒的写入不得留下数据"
        );
    }

    #[test]
    fn quota_is_enforced_without_partial_write() {
        let fixture = one(Some(1));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");

        registry
            .storage_set("dev.example.demo", "k1", &"a".repeat(900), NOW)
            .unwrap();

        let error = registry
            .storage_set("dev.example.demo", "k2", &"b".repeat(200), NOW)
            .unwrap_err();
        assert!(matches!(error, PluginError::InvalidInput(_)), "{error}");
        assert_eq!(
            registry.storage_get("dev.example.demo", "k2").unwrap(),
            None,
            "超配额不得写入"
        );

        // 覆写自身按「排除当前键后的用量」算，不重复占额。
        registry
            .storage_set("dev.example.demo", "k1", &"c".repeat(1000), NOW)
            .unwrap();
        // 但单值本身超过上限仍要拒绝，且不得覆盖已有内容。
        let too_large = registry
            .storage_set("dev.example.demo", "k1", &"d".repeat(2000), NOW)
            .unwrap_err();
        assert!(
            matches!(too_large, PluginError::InvalidInput(_)),
            "{too_large}"
        );
        assert_eq!(
            registry.storage_get("dev.example.demo", "k1").unwrap(),
            Some("c".repeat(1000)),
            "被配额拒绝的覆写不得改动原值"
        );
    }

    #[test]
    fn disabled_plugin_cannot_write() {
        let fixture = one(Some(64));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");
        registry
            .set_status("dev.example.demo", crate::PluginStatus::Disabled)
            .unwrap();

        let error = registry
            .storage_set("dev.example.demo", "k", "v", NOW)
            .unwrap_err();
        assert!(matches!(error, PluginError::InvalidInput(_)), "{error}");
    }

    /// 「清空本插件数据」：删掉该插件的全部私有存储行，但保留登记项、授权与副本。
    ///
    /// 与卸载不同——插件仍在、下次启用后从空存储开始；不看生命周期状态（显式用户意图）。
    #[test]
    fn storage_clear_removes_every_key_but_keeps_the_plugin() {
        let fixture = one(Some(64));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");
        registry
            .storage_set("dev.example.demo", "a", "1", NOW)
            .unwrap();
        registry
            .storage_set("dev.example.demo", "b", "2", NOW)
            .unwrap();

        assert_eq!(registry.storage_clear("dev.example.demo").unwrap(), 2);

        assert_eq!(registry.storage_get("dev.example.demo", "a").unwrap(), None);
        assert_eq!(registry.storage_get("dev.example.demo", "b").unwrap(), None);
        // 登记项与授权仍在：清空数据不等于卸载。
        let plugin = registry.get("dev.example.demo").unwrap();
        assert!(plugin.consented);
        assert!(plugin.grants.contains(&CapabilityId::Storage));
        // 再次写入从空存储起算（不残留配额占用）。
        registry
            .storage_set("dev.example.demo", "c", &"x".repeat(60 * 1024), NOW)
            .unwrap();
    }

    /// 空存储清空返回 0；未知插件返回 NOT_FOUND（不创建幽灵行）。
    #[test]
    fn storage_clear_reports_zero_and_rejects_unknown_plugin() {
        let fixture = one(Some(64));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");

        assert_eq!(registry.storage_clear("dev.example.demo").unwrap(), 0);
        let error = registry
            .storage_clear("dev.example.missing")
            .expect_err("未知插件必须被拒绝");
        assert!(matches!(error, PluginError::NotFound(_)), "{error}");
    }

    #[test]
    fn delete_reports_whether_a_row_existed() {
        let fixture = one(Some(64));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");
        registry
            .storage_set("dev.example.demo", "k", "v", NOW)
            .unwrap();

        assert!(registry.storage_delete("dev.example.demo", "k").unwrap());
        assert!(!registry.storage_delete("dev.example.demo", "k").unwrap());
        assert_eq!(registry.storage_get("dev.example.demo", "k").unwrap(), None);
    }

    #[test]
    fn uninstall_drops_storage() {
        let fixture = one(Some(64));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");
        registry
            .storage_set("dev.example.demo", "k", "v", NOW)
            .unwrap();

        registry.uninstall("dev.example.demo").unwrap();

        let conn = registry.connection().unwrap();
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM plugin_storage", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn rejects_unusable_keys() {
        let fixture = one(Some(64));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");

        for key in ["", "   ", "a\u{0}b", &"k".repeat(KEY_MAX_BYTES + 1)] {
            let error = registry
                .storage_set("dev.example.demo", key, "v", NOW)
                .unwrap_err();
            assert!(
                matches!(error, PluginError::InvalidInput(_)),
                "键 {key:?}：{error}"
            );
        }
    }

    #[test]
    fn key_at_the_length_limit_is_accepted() {
        assert_eq!(KEY_MAX_BYTES, 256, "总线侧同名字面量必须与这里一致");
        let fixture = one(Some(64));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");

        let key = "k".repeat(KEY_MAX_BYTES);
        registry
            .storage_set("dev.example.demo", &key, "v", NOW)
            .unwrap();

        assert_eq!(
            registry
                .storage_get("dev.example.demo", &key)
                .unwrap()
                .as_deref(),
            Some("v")
        );
    }

    #[test]
    fn column_rebuild_also_drops_storage() {
        let fixture = one(Some(64));
        {
            let registry = fixture.open();
            ready(&registry, &fixture.dir("demo"), "dev.example.demo");
            registry
                .storage_set("dev.example.demo", "k", "v", NOW)
                .unwrap();

            // 模拟中间版本的列集：多一列，触发重建分支。
            let conn = registry.connection().unwrap();
            conn.execute_batch(
                "ALTER TABLE plugins ADD COLUMN capabilities TEXT NOT NULL DEFAULT '';",
            )
            .unwrap();
        }

        let reopened = fixture.open();
        let conn = reopened.connection().unwrap();
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM plugin_storage", [], |row| row.get(0))
            .unwrap();

        assert!(reopened.list().unwrap().is_empty(), "旧列集应被重建为空表");
        assert_eq!(
            left, 0,
            "重建登记表时存储行必须一起丢弃，否则重装同 id 会继承旧数据"
        );
    }

    #[test]
    fn omitted_quota_uses_host_default() {
        let fixture = one(None);
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");

        // 未声明 quotaKb 时按宿主默认配额放行 1 MB 写入。
        registry
            .storage_set("dev.example.demo", "k", &"a".repeat(1024 * 1024), NOW)
            .unwrap();
        assert_eq!(DEFAULT_QUOTA_KB, 5120);
    }

    #[test]
    fn concurrent_writes_cannot_exceed_quota() {
        let fixture = one(Some(1));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");
        let started = std::sync::Barrier::new(2);

        let results = std::thread::scope(|scope| {
            let handles: Vec<_> = ["k1", "k2"]
                .into_iter()
                .map(|key| {
                    let registry = &registry;
                    let started = &started;
                    scope.spawn(move || {
                        started.wait();
                        registry.storage_set("dev.example.demo", key, &"a".repeat(600), NOW)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect::<Vec<_>>()
        });

        // 1 KB 配额下 600 + 600 只能成一个：先拿到写锁的那个赢。
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        let stored: usize = ["k1", "k2"]
            .iter()
            .filter_map(|key| registry.storage_get("dev.example.demo", key).unwrap())
            .map(|value| value.len())
            .sum();
        assert_eq!(stored, 600, "并发写入后总量必须仍在配额内");
    }

    #[test]
    fn stopped_plugin_can_still_write() {
        let fixture = one(Some(64));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"), "dev.example.demo");
        registry
            .set_status("dev.example.demo", crate::PluginStatus::Stopped)
            .unwrap();

        // 决策 C：stopped 仍挂载面板沙箱，因此仍可读写自己的存储。
        registry
            .storage_set("dev.example.demo", "k", "v", NOW)
            .unwrap();
        assert_eq!(
            registry
                .storage_get("dev.example.demo", "k")
                .unwrap()
                .as_deref(),
            Some("v")
        );
    }
}
