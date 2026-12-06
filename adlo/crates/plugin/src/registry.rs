//! 插件登记表：把校验通过的插件复制进宿主数据目录，并在独立 SQLite 中记账。
//!
//! 独立数据库（`plugins.db`）而非主 `data.db`：插件内核要能脱离 Adlo 应用单独
//! 复用，且插件数据可按需整体清理。建表用 `CREATE TABLE IF NOT EXISTS`；当前
//! 代码不含迁移分支，也不保留历史数据。
//!
//! 表结构不用 `EntityTable`，由下方 `SCHEMA` 常量自描述：本 crate 要能脱离主库
//! 独立复用，不接入主库的建表/迁移链路。

mod rows;

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{Connection, OptionalExtension, params};
use semver::Version;

use crate::copy;
use crate::domain::{CapabilityId, DomainId, DomainRegistry};
use crate::ids::PluginId;
use crate::manifest::{Capability, MANIFEST_FILE, Manifest};
use adl_errors::AppError;
use rows::{RawRow, encode_grants, path_text};

/// 连接池上限；登记表只做短事务，8 足够覆盖桌面 + ad-server 并发。
const POOL_SIZE: u32 = 8;

/// 单条语句等待写锁的上限，避免并发安装直接报 `database is locked`。
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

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
    installed_at  TEXT NOT NULL,
    builtin       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS plugin_storage (
    plugin_id  TEXT NOT NULL,
    key        TEXT NOT NULL,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (plugin_id, key)
);

CREATE TABLE IF NOT EXISTS builtin_plugins (
    plugin_id TEXT PRIMARY KEY,
    dismissed INTEGER NOT NULL
);
";

const EXPECTED_COLUMNS: [&str; 12] = [
    "id",
    "name",
    "version",
    "domain",
    "status",
    "consented",
    "grants",
    "manifest_json",
    "install_dir",
    "source_dir",
    "installed_at",
    "builtin",
];

const COLUMNS: &str = "id, name, version, domain, status, consented, grants, \
                       manifest_json, install_dir, source_dir, installed_at, builtin";

static SQL_LIST: LazyLock<String> =
    LazyLock::new(|| format!("SELECT {COLUMNS} FROM plugins ORDER BY id"));
static SQL_ONE: LazyLock<String> =
    LazyLock::new(|| format!("SELECT {COLUMNS} FROM plugins WHERE id = ?1"));

/// 列集与当前实现不一致时重建登记表。
///
/// 未发布阶段的取舍：不写迁移与兼容分支；旧列集（例如中间版本加过的
/// `capabilities`）会让新代码的 INSERT 直接违反约束，因此这里清表重建。
fn ensure_schema(conn: &Connection) -> Result<(), AppError> {
    let mut stmt = conn
        .prepare("PRAGMA table_info(plugins)")
        .map_err(|error| AppError::Storage(format!("读取插件表结构失败：{error}")))?;
    let existing: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| AppError::Storage(format!("读取插件表结构失败：{error}")))?
        .collect::<Result<_, _>>()
        .map_err(|error| AppError::Storage(format!("读取插件表结构失败：{error}")))?;
    drop(stmt);

    let expected: Vec<String> = EXPECTED_COLUMNS.iter().map(|name| (*name).to_string()).collect();
    if !existing.is_empty() && existing != expected {
        tracing::warn!(
            existing = ?existing,
            expected = ?expected,
            "插件登记表列集与当前实现不一致，按未发布策略重建"
        );
        // 登记表与存储表同属一次重建：只丢登记表会让重装同 id 的插件继承旧数据。
        // 墓碑表必须跟着清：漏掉 `builtin_plugins` 会让重建后的内置插件带着
        // 「已卸载」墓碑永久消失，用户再也装不回来。
        conn.execute_batch(
            "DROP TABLE plugins;
             DROP TABLE IF EXISTS plugin_storage;
             DROP TABLE IF EXISTS builtin_plugins;",
        )
        .map_err(|error| AppError::Storage(format!("重建插件登记表失败：{error}")))?;
    }

    conn.execute_batch(SCHEMA)
        .map_err(|error| AppError::Storage(format!("创建插件登记表失败：{error}")))
}

/// 持久化的插件生命周期状态。运行态（running / error）是派生值，不落库。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginStatus {
    Enabled,
    Stopped,
    Disabled,
}

impl PluginStatus {
    /// 落库与前端展示共用的状态字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::Stopped => "stopped",
            Self::Disabled => "disabled",
        }
    }

    /// 解析落库的状态字符串；无法识别时按登记数据损坏处理。
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        match raw {
            "enabled" => Ok(Self::Enabled),
            "stopped" => Ok(Self::Stopped),
            "disabled" => Ok(Self::Disabled),
            other => Err(AppError::Storage(format!("插件登记表中的状态 {other:?} 无法识别"))),
        }
    }
}

impl std::fmt::Display for PluginStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 宿主侧持有的插件副本与记账信息（等于登记表一行的语义）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPlugin {
    pub id: PluginId,
    pub name: String,
    pub version: Version,
    pub domain: DomainId,
    pub status: PluginStatus,
    pub consented: bool,
    /// 出厂内置插件标记；普通导入恒为 `false`，只有宿主注册内置插件时置位。
    pub builtin: bool,
    pub grants: Vec<CapabilityId>,
    /// 清单声明的全部能力（授权是它的子集）。
    pub capabilities: Vec<CapabilityId>,
    /// 清单声明的网页注入 origin 范围（来自 `browser.contentScript.matches`）。
    pub origins: Vec<String>,
    /// 面板入口页（相对副本目录）；无面板 UI 的插件为 `None`。
    pub panel_entry: Option<String>,
    /// 声明式图标（相对副本目录，`.png` / `.svg`）；缺省时界面回落域图标。
    pub icon: Option<String>,
    /// 宿主副本目录（绝对路径）；仅供宿主界面「打开插件目录」使用，运行期不读它。
    pub install_dir: PathBuf,
    /// 导入时的源目录，供界面展示与排查；运行期不读它。
    pub source_dir: PathBuf,
    pub installed_at: String,
}

/// 插件登记表。数据库路径、副本目录与宿主版本都由调用方给定。
pub struct PluginRegistry {
    pool: Pool<SqliteConnectionManager>,
    plugins_dir: PathBuf,
    domains: DomainRegistry,
    host_version: Version,
}

impl PluginRegistry {
    /// 打开（必要时创建）登记表，并清理上次异常退出遗留的暂存目录。
    pub fn open(
        db_path: &Path,
        plugins_dir: &Path,
        host_version: Version,
    ) -> Result<Self, AppError> {
        copy::ensure_plugins_dir(plugins_dir)?;
        copy::cleanup_orphans(plugins_dir);

        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                AppError::Io(format!("创建插件登记表目录失败 {}：{error}", parent.display()))
            })?;
        }

        // WAL 需要排他锁，必须在连接池建立之前用一条独立连接切换一次。
        let bootstrap = Connection::open(db_path)
            .map_err(|error| AppError::Storage(format!("打开插件登记表失败：{error}")))?;
        bootstrap
            .pragma_update(None, "journal_mode", "WAL")
            .map_err(|error| AppError::Storage(format!("切换 WAL 失败：{error}")))?;
        ensure_schema(&bootstrap)
            .map_err(|error| AppError::Storage(format!("初始化插件登记表失败：{error}")))?;
        drop(bootstrap);

        let manager = SqliteConnectionManager::file(db_path).with_init(|conn| {
            conn.busy_timeout(BUSY_TIMEOUT)?;
            conn.pragma_update(None, "foreign_keys", "ON")?;
            Ok(())
        });
        let pool = Pool::builder()
            .max_size(POOL_SIZE)
            .build(manager)
            .map_err(|error| AppError::Storage(format!("创建插件连接池失败：{error}")))?;

        Ok(Self {
            pool,
            plugins_dir: plugins_dir.to_path_buf(),
            domains: DomainRegistry::v1(),
            host_version,
        })
    }

    /// 替换域集合（宿主注册自定义域后用这个入口）。
    pub fn with_domains(mut self, domains: DomainRegistry) -> Self {
        self.domains = domains;
        self
    }

    /// 全部已登记插件，按标识排序。
    pub fn list(&self) -> Result<Vec<InstalledPlugin>, AppError> {
        let conn = self.connection()?;
        let mut stmt = conn
            .prepare(&SQL_LIST)
            .map_err(|error| AppError::Storage(format!("读取插件列表失败：{error}")))?;
        let rows = stmt
            .query_map([], RawRow::from_row)
            .map_err(|error| AppError::Storage(format!("读取插件列表失败：{error}")))?;
        let mut plugins = Vec::new();
        for row in rows {
            let raw =
                row.map_err(|error| AppError::Storage(format!("读取插件列表失败：{error}")))?;
            plugins.push(InstalledPlugin::try_from(raw)?);
        }
        Ok(plugins)
    }

    /// 按标识取单个插件。
    pub fn get(&self, id: &str) -> Result<InstalledPlugin, AppError> {
        self.find(id)?.ok_or_else(|| AppError::NotFound(format!("插件 {id} 不存在")))
    }

    /// 已登记插件的清单（重新解析落库原文，保证与安装时看到的一致）。
    pub fn manifest_of(&self, id: &str) -> Result<Manifest, AppError> {
        let conn = self.connection()?;
        let json: Option<String> = conn
            .query_row("SELECT manifest_json FROM plugins WHERE id = ?1", params![id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(|error| AppError::Storage(format!("读取插件清单失败：{error}")))?;
        let json = json.ok_or_else(|| AppError::NotFound(format!("插件 {id} 不存在")))?;
        Manifest::parse_with(&json, &self.domains)
    }

    /// 该插件是否被用户卸载过（仅内置插件会有墓碑行）。
    pub fn builtin_dismissed(&self, id: &str) -> Result<bool, AppError> {
        let conn = self.connection()?;
        let value: Option<i64> = conn
            .query_row(
                "SELECT dismissed FROM builtin_plugins WHERE plugin_id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| AppError::Storage(format!("读取内置插件墓碑失败：{error}")))?;
        Ok(value.unwrap_or(0) != 0)
    }

    /// 从本地目录导入插件：校验清单 → 复制副本 → 记账。
    ///
    /// 同版本重复导入被拒绝；版本变化视为重新导入：副本替换、授权清空，回到
    /// `disabled + 未同意`，等待用户重新确认。
    pub fn install_from_dir(
        &self,
        source_dir: &Path,
        installed_at: &str,
    ) -> Result<InstalledPlugin, AppError> {
        self.install_from_dir_inner(source_dir, installed_at, false)
    }

    /// 安装实现；`allow_same_version` 仅供内置插件刷新副本使用（源码随宿主发布，
    /// 开发期改插件不升版本号是常态）。用户导入路径恒为 `false`——同版本重导必须拒绝，
    /// 否则用户会以为「又装了一遍」却拿到同一份。
    fn install_from_dir_inner(
        &self,
        source_dir: &Path,
        installed_at: &str,
        allow_same_version: bool,
    ) -> Result<InstalledPlugin, AppError> {
        let manifest_json = self.read_manifest_file(source_dir)?;
        let manifest = Manifest::parse_with(&manifest_json, &self.domains)?;
        if !manifest.is_compatible_with(&self.host_version) {
            return Err(AppError::InvalidInput(format!(
                "插件 {} 要求宿主版本不低于 {}，当前为 {}",
                manifest.id,
                manifest.min_host.as_ref().map(ToString::to_string).unwrap_or_default(),
                self.host_version
            )));
        }

        let id = manifest.id.clone();
        if let Some(existing) = self.find(id.as_str())? {
            if existing.version == manifest.version && !allow_same_version {
                return Err(AppError::InvalidInput(format!(
                    "插件 {id} 的版本 {} 已安装，如需更新请修改 version 后重新导入",
                    existing.version
                )));
            }
        }

        let staging =
            self.plugins_dir.join(format!(".staging-{}-{}", id.as_str(), copy::unique_suffix()));
        if let Err(error) = copy::copy_tree(source_dir, &staging) {
            self.discard_staging(&staging);
            return Err(error);
        }
        if let Err(error) = copy::ensure_declared_files(&staging, &manifest) {
            self.discard_staging(&staging);
            return Err(error);
        }

        let install_dir = self.plugins_dir.join(id.as_str());
        // 先落登记、再换目录：崩溃窗口落在“登记已是新版本、目录可能仍是旧版本”，
        // 此时插件为 disabled + 未同意，用户必须重新同意才会运行（决策 H）。
        let previous = self.snapshot(id.as_str())?;
        if let Err(error) =
            self.upsert(&manifest, &manifest_json, &install_dir, source_dir, installed_at)
        {
            self.discard_staging(&staging);
            return Err(error);
        }
        let guard = match copy::DirGuard::swap_in(&staging, &install_dir) {
            Ok(guard) => guard,
            Err(error) => {
                self.discard_staging(&staging);
                self.restore_snapshot(id.as_str(), previous.as_ref())?;
                return Err(error);
            },
        };
        guard.commit();

        self.get(id.as_str())
    }

    /// 登记一个内置插件；同版本已登记 → 原样返回；被用户卸载过 → 跳过。
    ///
    /// 与 [`PluginRegistry::install_from_dir`] 的区别只有三点：置 `builtin`、
    /// 出厂视为已同意、直接置为 `enabled`。清单校验与副本复制仍走同一条路径，
    /// 不放松任何校验。
    pub fn ensure_builtin(
        &self,
        source_dir: &Path,
        installed_at: &str,
    ) -> Result<Option<InstalledPlugin>, AppError> {
        let manifest_json = self.read_manifest_file(source_dir)?;
        let manifest = Manifest::parse_with(&manifest_json, &self.domains)?;
        let id = manifest.id.as_str().to_string();

        if self.builtin_dismissed(&id)? {
            return Ok(None);
        }
        self.register_builtin(&manifest, &id, source_dir, installed_at).map(Some)
    }

    /// 清除卸载墓碑并重新登记（界面「恢复」入口）。
    ///
    /// 墓碑只在登记成功之后才清：登记失败时必须保留「已卸载」状态，否则用户
    /// 既没恢复插件，也不再能在可恢复列表里看到它。
    pub fn restore_builtin(
        &self,
        id: &str,
        source_dir: &Path,
        installed_at: &str,
    ) -> Result<InstalledPlugin, AppError> {
        let manifest_json = self.read_manifest_file(source_dir)?;
        let manifest = Manifest::parse_with(&manifest_json, &self.domains)?;
        // 源目录与请求的 id 不一致时直接拒绝：否则会登记另一个插件，而请求的
        // 墓碑仍在，界面看到的「恢复」既没生效也说不清原因。
        if manifest.id.as_str() != id {
            return Err(AppError::InvalidInput(format!(
                "恢复内置插件 {id} 失败：源目录清单声明的标识为 {}",
                manifest.id
            )));
        }
        let restored = self.register_builtin(&manifest, id, source_dir, installed_at)?;

        // 登记已提交，插件此刻就可用：清墓碑只是收尾。这里失败若上抛 `Err`，界面会
        // 以为恢复没成功，却留下「已登记 + 仍有墓碑」的状态，后续 `ensure_builtin`
        // 反而会跳过它；因此只告警，仍按成功返回。
        match self.connection() {
            Ok(conn) => {
                if let Err(error) = conn.execute(
                    "DELETE FROM builtin_plugins WHERE plugin_id = ?1",
                    params![restored.id.as_str()],
                ) {
                    tracing::warn!(
                        plugin = id,
                        error = %error,
                        "清除内置插件墓碑失败，插件已恢复但墓碑仍在"
                    );
                }
            },
            Err(error) => tracing::warn!(
                plugin = id,
                error = %error,
                "清除内置插件墓碑失败（获取连接出错），插件已恢复但墓碑仍在"
            ),
        }
        Ok(restored)
    }

    /// 内置插件的登记本体（不看墓碑，由调用方决定是否允许恢复）。
    ///
    /// 同版本已登记时**不再无条件早退**：内置插件的源码随宿主发布，源码改变但版本号
    /// 未变时（开发期改面板、改内容脚本），不加判据就会让旧副本一直停留在旧代码上。
    /// 这里比对内容指纹，副本一致才早退；不一致则走「重装副本但保留用户状态」的路径。
    ///
    /// 仍不「顺手修正」既有行：`builtin` 保持原值、`status` / `consented` 由调用方
    /// 按升级分支处理，避免接管用户自行导入的插件或复活用户关掉的状态。
    fn register_builtin(
        &self,
        manifest: &Manifest,
        id: &str,
        source_dir: &Path,
        installed_at: &str,
    ) -> Result<InstalledPlugin, AppError> {
        // 升级前先记住用户的选择：`install_from_dir` 会把行重置为
        // `disabled + 未同意`，直接按出厂默认处理等于每次升级都强行重新启用。
        let previous = match self.get(id) {
            Ok(existing) => {
                // 版本相同也要看内容：源码随宿主发布，开发期改插件不升版本号是常态。
                // 副本指纹一致才早退，否则继续走安装路径刷新副本。
                if existing.version == manifest.version
                    && self.install_matches_source(&existing, source_dir)
                {
                    return Ok(existing);
                }
                Some(existing)
            },
            Err(AppError::NotFound(_)) => None,
            // 读登记失败不阻断启动：按出厂默认继续登记，并留下可排查的告警。
            Err(error) => {
                tracing::warn!(
                    plugin = id,
                    error = %error,
                    "读取内置插件既有登记失败，按出厂默认继续登记"
                );
                None
            },
        };

        // 内置插件允许同版本刷新：源码随宿主发布，开发期改插件不升版本号是常态。
        let installed = self.install_from_dir_inner(source_dir, installed_at, true)?;
        let grants: Vec<CapabilityId> = installed.capabilities.clone();
        match previous.as_ref() {
            // 首次登记：出厂即同意全部声明能力并启用。
            None => {
                // 顺序不可颠倒：`set_status(Enabled)` 要求已同意且副本存在。
                self.record_consent(id, &grants)?;
                self.set_status(id, PluginStatus::Enabled)?;
            },
            // 已有登记：恢复用户原来的生命周期选择。`install_from_dir` 已把行重置为
            // `disabled`，用户停用的不需要再同意一次。
            // 有意为之：用户自装的普通行占用内置 id 时，内容仍会被内置副本覆盖
            // （副本替换、同意与状态按普通导入重置），只是不补 `builtin` 标记——
            // 让用户自装的插件冒充出厂插件，比覆盖它更糟。
            Some(previous) => {
                // 普通行（`builtin == false`）不在这里接管：保持 `install_from_dir`
                // 落下的 `disabled`，仍需走普通确认流程。
                if previous.builtin {
                    // 同版本只是源码刷新（开发期改面板/脚本），授权与状态原样保留，
                    // 不要求用户重新同意；版本变化才需要重新确认能力集合。
                    //
                    // 注意 `install_from_dir_inner` 已经把行重置成 `consented = 0`，
                    // 所以同版本刷新同样要补写授权——否则 `set_status` 会被同意门挡住。
                    // `needs_consent` 只决定「是否按清单重新授权」，不决定「是否跳过授权写入」。
                    let same_version = previous.version == manifest.version;
                    if same_version && previous.consented {
                        // 源码刷新：沿用既有授权（与清单声明的交集），保住用户选择。
                        let kept: Vec<CapabilityId> = previous
                            .grants
                            .iter()
                            .copied()
                            .filter(|grant| grants.contains(grant))
                            .collect();
                        self.record_consent(id, &kept)?;
                    } else {
                        self.record_consent(id, &grants)?;
                    }
                    if previous.status != PluginStatus::Disabled {
                        self.set_status(id, previous.status)?;
                    }
                }
            },
        }
        // `upsert` 有意不写 `builtin`（普通升级不得误标），内置标记单独补。
        // 只可能标记两种情况：首次登记，或这一行本来就是内置（版本升级）。用户
        // 自己导入的普通行即使占用了内置 id，也不得被启动期的登记悄悄接管。
        let should_mark = match previous.as_ref() {
            None => true,
            Some(previous) => previous.builtin,
        };
        if should_mark {
            self.mark_builtin(id)?;
        }
        self.get(id)
    }

    /// 副本与源目录的内容是否一致（用于判断内置插件是否需要在同版本下刷新副本）。
    ///
    /// 只比对「清单声明的文件」（面板入口、内容脚本、样式、图标）：这些是插件的可执行
    /// 内容与服务界面。任一文件缺失或字节不同即视为需要刷新。
    fn install_matches_source(&self, existing: &InstalledPlugin, source_dir: &Path) -> bool {
        let id = existing.id.as_str();
        let manifest = match self.manifest_of(id) {
            Ok(manifest) => manifest,
            Err(_) => return false,
        };
        let install_dir = self.plugins_dir.join(id);
        let mut relatives: Vec<String> = Vec::new();
        if let Some(entry) = manifest.entry.as_ref() {
            relatives.push(entry.as_str().to_string());
        }
        if let Some(icon) = manifest.icon.as_ref() {
            relatives.push(icon.as_str().to_string());
        }
        for capability in &manifest.capabilities {
            if let Capability::ContentScript { js, css, .. } = capability {
                relatives.push(js.as_str().to_string());
                if let Some(css) = css.as_ref() {
                    relatives.push(css.as_str().to_string());
                }
            }
        }
        for relative in relatives {
            let installed = std::fs::read(install_dir.join(&relative));
            let source = std::fs::read(source_dir.join(&relative));
            match (installed, source) {
                (Ok(a), Ok(b)) if a == b => {},
                // 任一侧读不出来都按「需要刷新」处理：宁可重装一次也不让旧副本沉默留存。
                _ => return false,
            }
        }
        true
    }

    /// 把一行标记为内置插件；只有本模块的登记路径会调用。
    fn mark_builtin(&self, id: &str) -> Result<(), AppError> {
        let conn = self.connection()?;
        let changed = conn
            .execute("UPDATE plugins SET builtin = 1 WHERE id = ?1", params![id])
            .map_err(|error| AppError::Storage(format!("标记内置插件失败：{error}")))?;
        if changed == 0 {
            return Err(AppError::NotFound(format!("插件 {id} 不存在")));
        }
        Ok(())
    }

    /// 记录插件当前状态。启用前必须已确认授权，且所属域在当前宿主可用。
    pub fn set_status(&self, id: &str, status: PluginStatus) -> Result<(), AppError> {
        let plugin = self.get(id)?;
        if status != PluginStatus::Disabled {
            if !self.domains.is_enabled(&plugin.domain) {
                return Err(AppError::InvalidInput(format!(
                    "插件 {id} 所属域 {} 在当前宿主不可用",
                    plugin.domain
                )));
            }
            // stopped 仍会挂载面板沙箱（决策 C），所以未同意时同样不能离开 disabled。
            if !plugin.consented {
                return Err(AppError::ApprovalRequired(format!(
                    "插件 {id} 尚未确认授权，不能启用或停止在运行态"
                )));
            }
            // 副本被外部删除后不能再进入运行态：面板与内容脚本都要从副本读文件，
            // 放行只会得到一个看似启用、实际打不开的插件。
            if !self.plugins_dir.join(plugin.id.as_str()).is_dir() {
                return Err(AppError::InvalidInput(format!(
                    "插件 {id} 的宿主副本缺失，请重新导入后再启用"
                )));
            }
        }
        let conn = self.connection()?;
        conn.execute("UPDATE plugins SET status = ?2 WHERE id = ?1", params![id, status.as_str()])
            .map_err(|error| AppError::Storage(format!("更新插件状态失败：{error}")))?;
        Ok(())
    }

    /// 写入授权列表（逐项撤销走这里）；只允许授权清单里声明过的能力。
    pub fn set_grants(&self, id: &str, grants: &[CapabilityId]) -> Result<(), AppError> {
        self.write_grants(id, grants, false)
    }

    /// 记录用户已确认授权，并一次性写入授权列表（同意流程专用）。
    pub fn record_consent(&self, id: &str, grants: &[CapabilityId]) -> Result<(), AppError> {
        self.write_grants(id, grants, true)
    }

    /// 只做撤销：写入的授权必须是「已同意集合」的子集。
    ///
    /// 新增授权必须先经同意流程（[`PluginRegistry::record_consent`]），避免绕过授权界面提权。
    fn write_grants(
        &self,
        id: &str,
        grants: &[CapabilityId],
        consent: bool,
    ) -> Result<(), AppError> {
        let manifest = self.manifest_of(id)?;
        let accepted = self.validate_grants(id, &manifest, grants)?;
        if !consent {
            let plugin = self.get(id)?;
            if !plugin.consented {
                return Err(AppError::ApprovalRequired(format!(
                    "插件 {id} 尚未确认授权，不能修改授权"
                )));
            }
            if let Some(extra) = accepted.iter().find(|grant| !plugin.grants.contains(grant)) {
                return Err(AppError::ApprovalRequired(format!(
                    "插件 {id} 的能力 {extra} 尚未获得同意，新增授权需重新确认"
                )));
            }
        }
        let sql = if consent {
            "UPDATE plugins SET consented = 1, grants = ?2 WHERE id = ?1"
        } else {
            "UPDATE plugins SET grants = ?2 WHERE id = ?1"
        };
        let conn = self.connection()?;
        let changed = conn
            .execute(sql, params![id, encode_grants(&accepted)])
            .map_err(|error| AppError::Storage(format!("写入插件授权失败：{error}")))?;
        if changed == 0 {
            return Err(AppError::NotFound(format!("插件 {id} 不存在")));
        }
        Ok(())
    }

    /// 清空授权确认并把插件置为禁用（手动「重新确认权限」的前半段，票 15）。
    ///
    /// 与 [`PluginRegistry::set_grants`] 不同，这里允许把 `consented` 归零：用户明确要求
    /// 重新走一次同意流程，现状（副本 / 存储）保留，下一次启用必须重新确认能力。
    /// 单条 UPDATE 原子完成，避免出现「已清授权但仍 enabled」的中间态。
    pub fn reset_consent(&self, id: &str) -> Result<(), AppError> {
        self.get(id)?;
        let conn = self.connection()?;
        let changed = conn
            .execute(
                "UPDATE plugins SET consented = 0, grants = '[]', status = ?2 WHERE id = ?1",
                params![id, PluginStatus::Disabled.as_str()],
            )
            .map_err(|error| AppError::Storage(format!("重置插件授权失败：{error}")))?;
        if changed == 0 {
            return Err(AppError::NotFound(format!("插件 {id} 不存在")));
        }
        Ok(())
    }

    /// 卸载：删除登记项与宿主副本，**不触碰用户源目录**。
    ///
    /// 先把副本移进 trash 再删登记；登记删除失败时副本会由守卫挪回原位。
    pub fn uninstall(&self, id: &str) -> Result<(), AppError> {
        let plugin = self.get(id)?;
        // 只用登记表里的 id 拼路径，不信任落库的绝对路径。
        let install_dir = self.plugins_dir.join(plugin.id.as_str());
        let guard =
            if install_dir.exists() { Some(copy::DirGuard::detach(&install_dir)?) } else { None };

        let mut conn = self.connection()?;
        let tx = conn
            .transaction()
            .map_err(|error| AppError::Storage(format!("开启卸载事务失败：{error}")))?;
        // `builtin` 必须在事务内重新读：事务外的 `self.get` 可能已被并发卸载改过期，
        // 而墓碑是否该写取决于删除那一刻这一行的真实归属。
        let builtin: Option<i64> = tx
            .query_row("SELECT builtin FROM plugins WHERE id = ?1", params![id], |row| row.get(0))
            .optional()
            .map_err(|error| AppError::Storage(format!("读取插件内置标记失败：{error}")))?;
        let deleted = tx
            .execute("DELETE FROM plugins WHERE id = ?1", params![id])
            .map_err(|error| AppError::Storage(format!("删除插件登记失败：{error}")))?;
        if deleted == 0 {
            return Err(AppError::NotFound(format!("插件 {id} 不存在")));
        }
        // 墓碑与删除同事务提交：提交失败时不会留下「插件仍在、却被标记为已卸载」。
        if builtin.unwrap_or(0) != 0 {
            tx.execute(
                "INSERT INTO builtin_plugins (plugin_id, dismissed) VALUES (?1, 1)
                 ON CONFLICT(plugin_id) DO UPDATE SET dismissed = 1",
                params![id],
            )
            .map_err(|error| AppError::Storage(format!("写入内置插件墓碑失败：{error}")))?;
        }
        // 存储随插件身份一起消失，避免同名插件重新导入后读到上个身份的旧数据。
        tx.execute("DELETE FROM plugin_storage WHERE plugin_id = ?1", params![id])
            .map_err(|error| AppError::Storage(format!("清理插件存储失败：{error}")))?;
        tx.commit().map_err(|error| AppError::Storage(format!("提交卸载事务失败：{error}")))?;
        if let Some(guard) = guard {
            guard.commit();
        }
        Ok(())
    }

    /// 插件副本根目录；宿主读资源时按 `plugins_dir + id` 重建路径，不信任落库绝对路径。
    pub(crate) fn plugins_dir(&self) -> &Path {
        &self.plugins_dir
    }

    pub(crate) fn connection(
        &self,
    ) -> Result<r2d2::PooledConnection<SqliteConnectionManager>, AppError> {
        self.pool
            .get()
            .map_err(|error| AppError::Storage(format!("获取插件登记表连接失败：{error}")))
    }

    /// 取整行快照（含清单原文），用于安装失败的补偿回滚。
    fn snapshot(&self, id: &str) -> Result<Option<RawRow>, AppError> {
        let conn = self.connection()?;
        conn.query_row(&SQL_ONE, params![id], RawRow::from_row)
            .optional()
            .map_err(|error| AppError::Storage(format!("读取插件登记快照失败：{error}")))
    }

    fn restore_snapshot(&self, id: &str, previous: Option<&RawRow>) -> Result<(), AppError> {
        let conn = self.connection()?;
        match previous {
            Some(row) => conn.execute(
                "INSERT OR REPLACE INTO plugins (
                     id, name, version, domain, status, consented, grants,
                     manifest_json, install_dir, source_dir, installed_at, builtin
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    row.id,
                    row.name,
                    row.version,
                    row.domain,
                    row.status,
                    row.consented,
                    row.grants,
                    row.manifest_json,
                    row.install_dir,
                    row.source_dir,
                    row.installed_at,
                    row.builtin,
                ],
            ),
            None => conn.execute("DELETE FROM plugins WHERE id = ?1", params![id]),
        }
        .map_err(|error| AppError::Storage(format!("回滚插件登记失败：{error}")))?;
        Ok(())
    }

    fn find(&self, id: &str) -> Result<Option<InstalledPlugin>, AppError> {
        let conn = self.connection()?;
        let raw = conn
            .query_row(&SQL_ONE, params![id], RawRow::from_row)
            .optional()
            .map_err(|error| AppError::Storage(format!("读取插件登记失败：{error}")))?;
        raw.map(InstalledPlugin::try_from).transpose()
    }

    fn read_manifest_file(&self, source_dir: &Path) -> Result<String, AppError> {
        let path = source_dir.join(MANIFEST_FILE);
        std::fs::read_to_string(&path).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => AppError::InvalidInput(format!(
                "插件目录缺少 {MANIFEST_FILE}：{}",
                source_dir.display()
            )),
            _ => AppError::Io(format!("读取插件清单失败 {}：{error}", path.display())),
        })
    }

    fn discard_staging(&self, staging: &Path) {
        if let Err(error) = copy::remove_dir_if_present(staging) {
            tracing::warn!(
                path = %staging.display(),
                error = %format!("{error}"),
                "清理插件暂存目录失败"
            );
        }
    }

    fn validate_grants(
        &self,
        id: &str,
        manifest: &Manifest,
        grants: &[CapabilityId],
    ) -> Result<Vec<CapabilityId>, AppError> {
        let mut accepted = Vec::with_capacity(grants.len());
        for grant in grants {
            if !manifest.declares(*grant) {
                return Err(AppError::Security(format!("插件 {id} 未声明能力 {grant}，不能授权")));
            }
            if !accepted.contains(grant) {
                accepted.push(*grant);
            }
        }
        Ok(accepted)
    }

    fn upsert(
        &self,
        manifest: &Manifest,
        manifest_json: &str,
        install_dir: &Path,
        source_dir: &Path,
        installed_at: &str,
    ) -> Result<(), AppError> {
        let conn = self.connection()?;
        conn.execute(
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
        )
        .map_err(|error| AppError::Storage(format!("写入插件登记失败：{error}")))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test_support::{Fixture, INSTALLED_AT, capabilities_for};

    fn make_fixture(version: &str, domain: &str, extra: &str) -> Fixture {
        crate::test_support::fixture(
            "dev.example.demo",
            version,
            domain,
            capabilities_for(domain),
            extra,
        )
    }

    fn tombstone_row_count(registry: &PluginRegistry) -> i64 {
        let conn = registry.connection().unwrap();
        conn.query_row("SELECT COUNT(*) FROM builtin_plugins", [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn install_copies_files_and_registers_plugin() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();

        let plugin = registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

        assert_eq!(plugin.id.as_str(), "dev.example.demo");
        assert_eq!(plugin.name, "演示插件");
        assert_eq!(plugin.version.to_string(), "1.0.0");
        assert_eq!(plugin.domain.as_str(), "browser");
        assert_eq!(plugin.status, PluginStatus::Disabled);
        assert!(!plugin.consented);
        assert!(plugin.grants.is_empty());
        assert_eq!(plugin.panel_entry.as_deref(), Some("panel/index.html"));
        assert!(plugin.install_dir.join("panel/index.html").exists());
        assert!(fixture.source.join("panel/index.html").exists(), "源目录不得被改动");
        assert_eq!(registry.list().unwrap().len(), 1);
    }

    #[test]
    fn invalid_manifest_leaves_no_trace() {
        let fixture = make_fixture("1.0.0", "browser", "");
        fs::write(fixture.source.join("adlo-plugin.json"), "{ not json").unwrap();
        let registry = fixture.open();

        let error = registry
            .install_from_dir(&fixture.source, INSTALLED_AT)
            .expect_err("invalid manifest must fail");

        assert!(
            matches!(error, AppError::InvalidInput(ref message) if message.contains("JSON")),
            "{error}"
        );
        assert!(registry.list().unwrap().is_empty());
        assert_eq!(fs::read_dir(&fixture.plugins_dir).unwrap().count(), 0);
    }

    #[test]
    fn reimport_same_version_is_rejected() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

        let error = registry
            .install_from_dir(&fixture.source, INSTALLED_AT)
            .expect_err("same version must be rejected");

        assert!(
            matches!(error, AppError::InvalidInput(ref message) if message.contains("已安装")),
            "{error}"
        );
        assert_eq!(registry.list().unwrap().len(), 1);
    }

    #[test]
    fn version_change_disables_and_clears_grants() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry
            .record_consent("dev.example.demo", &[CapabilityId::PanelUi, CapabilityId::Storage])
            .unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();

        let upgraded = make_fixture("2.0.0", "browser", "");
        let plugin = registry.install_from_dir(&upgraded.source, INSTALLED_AT).unwrap();

        assert_eq!(plugin.version.to_string(), "2.0.0");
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
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        let plugin = registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

        registry.uninstall("dev.example.demo").unwrap();

        assert!(registry.list().unwrap().is_empty());
        assert!(!plugin.install_dir.exists());
        assert!(fixture.source.join("panel/index.html").exists());
    }

    #[test]
    fn grants_and_status_survive_reopen() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry.record_consent("dev.example.demo", &[CapabilityId::PanelUi]).unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Stopped).unwrap();
        drop(registry);

        let reopened = fixture.open();
        let plugin = reopened.get("dev.example.demo").unwrap();

        assert_eq!(plugin.status, PluginStatus::Stopped);
        assert!(plugin.consented);
        assert_eq!(plugin.grants, vec![CapabilityId::PanelUi]);
    }

    #[test]
    fn enabling_without_consent_is_rejected() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

        let error = registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .expect_err("consent gate must hold");

        assert!(matches!(error, AppError::ApprovalRequired(_)), "{error}");
        assert_eq!(registry.get("dev.example.demo").unwrap().status, PluginStatus::Disabled);
    }

    #[test]
    fn undeclared_grant_is_rejected() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

        let error = registry
            .record_consent("dev.example.demo", &[CapabilityId::ContentScript])
            .expect_err("grants must be declared");

        assert!(matches!(error, AppError::Security(_)), "{error}");
        let plugin = registry.get("dev.example.demo").unwrap();
        assert!(!plugin.consented);
        assert!(plugin.grants.is_empty());
    }

    #[test]
    fn disabled_domain_cannot_be_enabled() {
        let fixture = make_fixture("1.0.0", "terminal", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry.record_consent("dev.example.demo", &[CapabilityId::PanelUi]).unwrap();

        let error = registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .expect_err("terminal domain is reserved");

        assert!(
            matches!(error, AppError::InvalidInput(ref message) if message.contains("不可用")),
            "{error}"
        );
    }

    #[test]
    fn fresh_staging_directories_survive_open() {
        let fixture = make_fixture("1.0.0", "browser", "");
        fs::create_dir_all(fixture.plugins_dir.join(".staging-inflight")).unwrap();
        fs::create_dir_all(fixture.plugins_dir.join(".trash-inflight")).unwrap();

        let _registry = fixture.open();

        // 另一进程可能正在安装；刚创建的暂存目录不能被当孤儿删掉。
        assert_eq!(fs::read_dir(&fixture.plugins_dir).unwrap().count(), 2);
    }

    #[test]
    fn failed_upgrade_keeps_previous_install() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry.record_consent("dev.example.demo", &[CapabilityId::PanelUi]).unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();

        // 新版本清单合法，但缺入口文件：导入应在落盘/记账前失败。
        let broken = make_fixture("2.0.0", "browser", "");
        fs::remove_file(broken.source.join("panel/index.html")).unwrap();
        let error = registry
            .install_from_dir(&broken.source, INSTALLED_AT)
            .expect_err("缺少入口文件必须失败");
        assert!(
            matches!(error, AppError::InvalidInput(ref message) if message.contains("entry.panel")),
            "{error}"
        );

        let plugin = registry.get("dev.example.demo").unwrap();
        assert_eq!(plugin.version.to_string(), "1.0.0");
        assert_eq!(plugin.status, PluginStatus::Enabled);
        assert!(plugin.consented);
        assert_eq!(
            fs::read_to_string(plugin.install_dir.join("panel/index.html")).unwrap(),
            "1.0.0"
        );
    }

    #[test]
    fn host_older_than_min_host_is_rejected() {
        let fixture = make_fixture("1.0.0", "browser", r#", "minHost": "9.0.0""#);
        let registry = fixture.open();

        let error = registry
            .install_from_dir(&fixture.source, INSTALLED_AT)
            .expect_err("minHost must gate installation");

        assert!(
            matches!(error, AppError::InvalidInput(ref message) if message.contains("宿主版本")),
            "{error}"
        );
        assert!(registry.list().unwrap().is_empty());
    }

    #[test]
    fn oversized_icon_is_rejected_without_trace() {
        let fixture = make_fixture("1.0.0", "browser", r#", "icon": "assets/icon.png""#);
        fs::create_dir_all(fixture.source.join("assets")).unwrap();
        fs::write(fixture.source.join("assets/icon.png"), vec![0_u8; 70 * 1024]).unwrap();
        let registry = fixture.open();

        let error = registry
            .install_from_dir(&fixture.source, INSTALLED_AT)
            .expect_err("oversized icon must be rejected");

        assert!(
            matches!(error, AppError::InvalidInput(ref message) if message.contains("64 KB")),
            "{error}"
        );
        assert!(registry.list().unwrap().is_empty());
        assert_eq!(fs::read_dir(&fixture.plugins_dir).unwrap().count(), 0);
    }

    #[test]
    fn revoking_grant_keeps_consent() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry
            .record_consent("dev.example.demo", &[CapabilityId::PanelUi, CapabilityId::Storage])
            .unwrap();

        registry.set_grants("dev.example.demo", &[CapabilityId::PanelUi]).unwrap();

        let plugin = registry.get("dev.example.demo").unwrap();
        assert!(plugin.consented);
        assert_eq!(plugin.grants, vec![CapabilityId::PanelUi]);
    }

    #[test]
    fn expanding_grant_without_consent_is_rejected() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry.record_consent("dev.example.demo", &[CapabilityId::PanelUi]).unwrap();

        let error = registry
            .set_grants("dev.example.demo", &[CapabilityId::PanelUi, CapabilityId::Storage])
            .expect_err("新增授权必须重新同意");

        assert!(matches!(error, AppError::ApprovalRequired(_)), "{error}");
        assert_eq!(registry.get("dev.example.demo").unwrap().grants, vec![CapabilityId::PanelUi]);
    }

    #[test]
    fn editing_grants_before_consent_is_rejected() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

        let error = registry
            .set_grants("dev.example.demo", &[CapabilityId::PanelUi])
            .expect_err("未同意前不能写授权");

        assert!(matches!(error, AppError::ApprovalRequired(_)), "{error}");
    }

    #[test]
    fn legacy_column_set_is_rebuilt_on_open() {
        let fixture = make_fixture("1.0.0", "browser", "");
        {
            // 中间版本（01b 初稿）多出 capabilities 列且无默认值，直接 INSERT 会违反约束。
            let conn = Connection::open(&fixture.db).unwrap();
            conn.execute_batch(
                "CREATE TABLE plugins (
                     id TEXT PRIMARY KEY, name TEXT NOT NULL, version TEXT NOT NULL,
                     domain TEXT NOT NULL, status TEXT NOT NULL, consented INTEGER NOT NULL,
                     grants TEXT NOT NULL, capabilities TEXT NOT NULL, manifest_json TEXT NOT NULL,
                     install_dir TEXT NOT NULL, source_dir TEXT NOT NULL, installed_at TEXT NOT NULL
                 );",
            )
            .unwrap();
        }

        let registry = fixture.open();
        assert!(registry.list().unwrap().is_empty(), "旧列集应被重建为空表");
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        assert_eq!(registry.list().unwrap().len(), 1);
    }

    #[test]
    fn rebuilt_schema_drops_builtin_tombstones_too() {
        let fixture = make_fixture("1.0.0", "browser", "");
        {
            // 模拟上一版列集：缺 builtin 列
            let conn = Connection::open(&fixture.db).unwrap();
            conn.execute_batch(
                "CREATE TABLE plugins (
                     id TEXT PRIMARY KEY, name TEXT NOT NULL, version TEXT NOT NULL,
                     domain TEXT NOT NULL, status TEXT NOT NULL, consented INTEGER NOT NULL,
                     grants TEXT NOT NULL, manifest_json TEXT NOT NULL,
                     install_dir TEXT NOT NULL, source_dir TEXT NOT NULL, installed_at TEXT NOT NULL
                 );
                 CREATE TABLE builtin_plugins (plugin_id TEXT PRIMARY KEY, dismissed INTEGER NOT NULL);
                 INSERT INTO builtin_plugins VALUES ('adlo.builtin.translate', 1);",
            )
            .unwrap();
        }

        let registry = fixture.open();

        assert!(
            !registry.builtin_dismissed("adlo.builtin.translate").unwrap(),
            "重建必须连墓碑一起清，否则出厂插件永远不出现"
        );
    }

    /// 墓碑表形状必须与 `SCHEMA` 声明一致：`ensure_schema` 只校验 `plugins` 列集，
    /// 本用例直接读出 `builtin_plugins` 的列名、类型、NOT NULL 与主键，避免写入方
    /// SQL 与建表语句漂移。
    #[test]
    fn builtin_tombstone_table_matches_declared_shape() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        let conn = registry.connection().unwrap();

        let mut stmt = conn.prepare("PRAGMA table_info(builtin_plugins)").unwrap();
        // (列名, 类型, 是否 NOT NULL, 是否主键)
        let columns: Vec<(String, String, i64, i64)> = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get(3)?, row.get(5)?))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();

        assert_eq!(
            columns,
            vec![
                ("plugin_id".to_string(), "TEXT".to_string(), 0, 1),
                ("dismissed".to_string(), "INTEGER".to_string(), 1, 0),
            ]
        );
    }

    #[test]
    fn ensure_builtin_registers_consented_and_enabled() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();

        let plugin = registry
            .ensure_builtin(&fixture.source, INSTALLED_AT)
            .unwrap()
            .expect("未卸载的内置插件应被登记");

        assert!(plugin.builtin);
        assert!(plugin.consented, "内置插件出厂即视为已同意");
        assert_eq!(plugin.status, PluginStatus::Enabled);
        assert_eq!(plugin.grants, plugin.capabilities, "授权应为清单声明的全部能力");
        assert!(plugin.install_dir.join("panel/index.html").exists(), "副本必须落盘");
    }

    #[test]
    fn ensure_builtin_is_idempotent_for_same_version() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
        // 内置插件出厂已授权全部能力（含 plugin.storage），可以直接写用户数据。
        registry.storage_set("dev.example.demo", "user-note", "kept", INSTALLED_AT).unwrap();

        let again = registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap().unwrap();

        assert_eq!(again.version.to_string(), "1.0.0");
        assert!(again.builtin);
        assert_eq!(again.status, PluginStatus::Enabled);
        assert_eq!(
            registry.storage_get("dev.example.demo", "user-note").unwrap().as_deref(),
            Some("kept"),
            "同版本启动不得重装、不得丢用户数据"
        );
    }

    #[test]
    fn ensure_builtin_skips_a_dismissed_plugin() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
        registry.uninstall("dev.example.demo").unwrap();

        assert!(registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap().is_none());
        assert!(registry.builtin_dismissed("dev.example.demo").unwrap());
        assert!(registry.list().unwrap().is_empty(), "跳过时不得偷偷重建登记项");
    }

    #[test]
    fn restore_builtin_brings_a_dismissed_plugin_back() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
        registry.uninstall("dev.example.demo").unwrap();

        // 这里只断言正常路径：清墓碑失败无法在不破坏数据库的前提下构造，而它按设计
        // 只记 `tracing::warn!` 仍返回 `Ok` —— 登记已提交、插件已可用，把收尾失败
        // 报成错误会让界面误判「没恢复」，并留下 ensure_builtin 会跳过的中间态。
        let restored =
            registry.restore_builtin("dev.example.demo", &fixture.source, INSTALLED_AT).unwrap();

        assert!(restored.builtin);
        assert!(restored.consented);
        assert_eq!(restored.status, PluginStatus::Enabled);
        assert!(!registry.builtin_dismissed("dev.example.demo").unwrap());
    }

    /// 同版本下改了内置插件的源码，副本必须刷新。
    ///
    /// 内置插件的源码随宿主发布：开发期改面板/内容脚本往往不改版本号，若同版本
    /// 不加判据就早退，运行副本会停在旧代码上——用户看到的界面与仓库里的源码不一致。
    #[test]
    fn same_version_source_change_refreshes_the_copy() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();

        // 改源目录里的入口页（安装夹具把它写成版本号），版本号保持不变。
        fs::write(fixture.source.join("panel/index.html"), "patched").unwrap();
        let refreshed = registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap().unwrap();

        assert_eq!(refreshed.version.to_string(), "1.0.0");
        assert_eq!(
            fs::read_to_string(refreshed.install_dir.join("panel/index.html")).unwrap(),
            "patched",
            "同版本但内容变了，副本必须刷新"
        );
        assert!(refreshed.builtin, "刷新不得丢失内置标记");
        assert_eq!(refreshed.status, PluginStatus::Enabled, "刷新不得改动生命周期");
        assert!(refreshed.consented, "同版本刷新不要求重新同意");
    }

    /// 内容没变时同版本必须早退：不能每次都重装（会白白清掉用户数据）。
    #[test]
    fn same_version_unchanged_source_keeps_the_copy_untouched() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
        registry.storage_set("dev.example.demo", "note", "kept", INSTALLED_AT).unwrap();

        let again = registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap().unwrap();

        assert_eq!(
            registry.storage_get("dev.example.demo", "note").unwrap().as_deref(),
            Some("kept"),
            "内容一致时不得重装（重装会重置状态并丢用户数据）"
        );
        assert_eq!(again.status, PluginStatus::Enabled);
    }

    /// 恢复失败时必须保留墓碑：否则用户既没恢复插件，也不再能在可恢复列表看到它。
    #[test]
    fn failed_restore_keeps_the_tombstone() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
        registry.uninstall("dev.example.demo").unwrap();

        // 清单合法但缺入口文件：登记会在落盘前失败。
        let broken = make_fixture("1.0.0", "browser", "");
        fs::remove_file(broken.source.join("panel/index.html")).unwrap();
        let error = registry
            .restore_builtin("dev.example.demo", &broken.source, INSTALLED_AT)
            .expect_err("缺入口文件必须失败");

        assert!(
            matches!(error, AppError::InvalidInput(ref message) if message.contains("entry.panel")),
            "{error}"
        );
        assert!(registry.builtin_dismissed("dev.example.demo").unwrap(), "失败不得清墓碑");
        assert!(registry.list().unwrap().is_empty());
    }

    /// 恢复时源目录清单标识与请求 id 不符必须拒绝，避免登记错插件却清错墓碑。
    #[test]
    fn restore_builtin_rejects_a_mismatched_source() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
        registry.uninstall("dev.example.demo").unwrap();

        let other = crate::test_support::fixture(
            "dev.example.other",
            "1.0.0",
            "browser",
            capabilities_for("browser"),
            "",
        );
        let error = registry
            .restore_builtin("dev.example.demo", &other.source, INSTALLED_AT)
            .expect_err("标识不符必须拒绝");

        assert!(
            matches!(error, AppError::InvalidInput(ref message) if message.contains("dev.example.other")),
            "{error}"
        );
        assert!(registry.builtin_dismissed("dev.example.demo").unwrap());
    }

    #[test]
    fn uninstalling_a_plain_plugin_leaves_no_tombstone() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

        registry.uninstall("dev.example.demo").unwrap();

        assert!(!registry.builtin_dismissed("dev.example.demo").unwrap());
    }

    /// 卸载未知插件不得写入墓碑：否则「恢复」区会凭空出现一个从未登记过的内置标识。
    ///
    /// 未知 id 本来就没有行，所以这条用例证明的是「墓碑不是无条件写入」——
    /// 写入路径必须由真实的内置行驱动，而不是任何一次卸载都补一条。
    #[test]
    fn uninstalling_an_unknown_plugin_leaves_no_tombstone() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        let before = tombstone_row_count(&registry);

        let error = registry.uninstall("dev.example.demo").expect_err("未登记插件不能卸载");

        assert!(matches!(error, AppError::NotFound(_)), "{error}");
        assert!(!registry.builtin_dismissed("dev.example.demo").unwrap());
        // 未知 id 本来就没有行，只看 `builtin_dismissed` 无法证伪早退路径；
        // 本用例改为比较墓碑行数，覆盖「墓碑不是被无条件写入」这一行为。
        assert_eq!(tombstone_row_count(&registry), before, "未登记插件的卸载不得提交任何墓碑");
    }

    /// 卸载内置插件必须留下墓碑，且事务提交后副本与登记项都已消失。
    #[test]
    fn uninstalling_a_builtin_writes_the_tombstone() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        let plugin = registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap().unwrap();

        registry.uninstall("dev.example.demo").unwrap();

        assert!(registry.builtin_dismissed("dev.example.demo").unwrap());
        assert!(registry.list().unwrap().is_empty());
        assert!(!plugin.install_dir.exists(), "卸载必须删掉内置副本");
        assert!(fixture.source.join("panel/index.html").exists(), "源目录不得被改动");
    }

    /// 内置插件版本升级：走普通升级路径（重置为待同意）后必须重新置回
    /// `builtin + 已同意 + enabled`，否则升级过的内置插件会变成「停用的普通插件」。
    #[test]
    fn ensure_builtin_upgrades_and_restores_the_builtin_state() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();

        let upgraded = make_fixture("2.0.0", "browser", "");
        let plugin = registry.ensure_builtin(&upgraded.source, INSTALLED_AT).unwrap().unwrap();

        assert_eq!(plugin.version.to_string(), "2.0.0");
        assert!(plugin.builtin);
        assert!(plugin.consented);
        assert_eq!(plugin.status, PluginStatus::Enabled);
        assert_eq!(
            fs::read_to_string(plugin.install_dir.join("panel/index.html")).unwrap(),
            "2.0.0",
            "升级必须替换副本"
        );
    }

    /// 应用更新不得把用户停用的内置插件重新启用（升级后状态归用户所有）。
    #[test]
    fn upgrade_keeps_a_user_disabled_builtin_disabled() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Disabled).unwrap();

        let upgraded = make_fixture("2.0.0", "browser", "");
        let plugin = registry.ensure_builtin(&upgraded.source, INSTALLED_AT).unwrap().unwrap();

        assert_eq!(plugin.version.to_string(), "2.0.0");
        assert!(plugin.builtin);
        assert_eq!(plugin.status, PluginStatus::Disabled, "升级不得复活用户停用的内置插件");
    }

    /// 用户把内置插件停在「已停止」时，升级后仍应停在 stopped（而不是 enabled）。
    #[test]
    fn upgrade_keeps_a_user_stopped_builtin_stopped() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Stopped).unwrap();

        let upgraded = make_fixture("2.0.0", "browser", "");
        let plugin = registry.ensure_builtin(&upgraded.source, INSTALLED_AT).unwrap().unwrap();

        assert_eq!(plugin.version.to_string(), "2.0.0");
        assert!(plugin.builtin);
        assert!(plugin.consented, "版本变化仍要重新同意");
        assert_eq!(plugin.status, PluginStatus::Stopped, "升级不得把 stopped 变成 enabled");
    }

    /// 重启不得改写用户对内置插件做的生命周期选择（三态语义：disabled/stopped 归用户）。
    #[test]
    fn ensure_builtin_does_not_override_user_lifecycle_choice() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Disabled).unwrap();

        let again = registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap().unwrap();

        assert_eq!(
            again.status,
            PluginStatus::Disabled,
            "启动登记不得把用户停用的插件拉回 enabled"
        );
        assert!(again.builtin);
    }

    /// 内置标记必须能往返读取（否则 `freshly_installed_plugin_is_not_builtin`
    /// 的断言无法证伪）。
    #[test]
    fn builtin_mark_round_trips_through_the_registry() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
        drop(registry);

        let reopened = fixture.open();
        assert!(reopened.get("dev.example.demo").unwrap().builtin, "重开登记表后仍必须是内置");
    }

    /// 普通升级路径（`install_from_dir`）不得把内置行降级成普通插件。
    ///
    /// `upsert` 有意不写 `builtin`；这里钉住这个约定，避免某次「顺手补齐 INSERT
    /// 列」把内置标记冲掉、让插件从可恢复列表里消失。
    #[test]
    fn plain_reimport_keeps_an_existing_builtin_row() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();

        let upgraded = make_fixture("2.0.0", "browser", "");
        let plugin = registry.install_from_dir(&upgraded.source, INSTALLED_AT).unwrap();

        assert!(plugin.builtin, "普通重导入不得重置内置标记");
        assert!(!plugin.consented, "升级仍按普通路径回到待同意");
        assert_eq!(plugin.status, PluginStatus::Disabled);
    }

    #[test]
    fn freshly_installed_plugin_is_not_builtin() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();

        let plugin = registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

        assert!(!plugin.builtin);
    }

    /// 用户自己导入的普通插件占用内置 id 时，启动期登记不得把它接管为内置。
    ///
    /// 有意为之：内容仍会被内置副本覆盖（副本替换、同意与状态重置），只有
    /// `builtin` 标记不补——让用户自装的插件冒充出厂插件，比覆盖它更糟。
    /// 但版本不同会走升级分支（`install_from_dir` + 恢复生命周期），此时不能顺手
    /// 补 `builtin = 1`：那一行的归属仍是用户，`ensure_builtin` 只该在首次登记或
    /// 已内置行升级时置位。
    #[test]
    fn ensure_builtin_does_not_claim_a_plain_plugin_on_the_same_id() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        let plain = registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        assert!(!plain.builtin);

        let upgraded = make_fixture("2.0.0", "browser", "");
        let plugin = registry.ensure_builtin(&upgraded.source, INSTALLED_AT).unwrap().unwrap();

        assert_eq!(plugin.version.to_string(), "2.0.0");
        assert!(!plugin.builtin, "用户自装插件不得被启动期登记接管为内置");
        assert!(!plugin.consented, "普通行仍要走自己的同意流程");
        assert_eq!(plugin.status, PluginStatus::Disabled);
    }

    #[test]
    fn stopping_requires_consent_too() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

        let error = registry
            .set_status("dev.example.demo", PluginStatus::Stopped)
            .expect_err("stopped 仍会挂载面板沙箱，未同意时必须拒绝");

        assert!(matches!(error, AppError::ApprovalRequired(_)), "{error}");
        assert_eq!(registry.get("dev.example.demo").unwrap().status, PluginStatus::Disabled);
    }

    #[test]
    fn summary_projects_declared_origins() {
        let fixture = make_fixture("1.0.0", "browser", "");
        fs::write(
            fixture.source.join("adlo-plugin.json"),
            r#"{
              "spec": "adlo-plugin/0.1",
              "id": "dev.example.demo",
              "name": "演示插件",
              "version": "1.0.0",
              "domain": "browser",
              "capabilities": [
                { "id": "browser.contentScript", "matches": ["http://localhost:5173/*", "https://docs.internal/*"], "js": "content.js" }
              ]
            }"#,
        )
        .unwrap();
        fs::write(fixture.source.join("content.js"), "// noop").unwrap();
        let registry = fixture.open();

        let plugin = registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

        assert_eq!(
            plugin.origins,
            vec!["http://localhost:5173/*".to_string(), "https://docs.internal/*".to_string()]
        );
        assert_eq!(plugin.capabilities, vec![CapabilityId::ContentScript]);
    }

    /// 禁用保留授权与副本，重新启用后状态与授权完整恢复（票 06）。
    #[test]
    fn disable_keeps_grants_and_copy_then_reenable_restores() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        let installed = registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry
            .record_consent("dev.example.demo", &[CapabilityId::PanelUi, CapabilityId::Storage])
            .unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();

        registry.set_status("dev.example.demo", PluginStatus::Disabled).unwrap();

        let disabled = registry.get("dev.example.demo").unwrap();
        assert_eq!(disabled.status, PluginStatus::Disabled);
        assert!(disabled.consented, "禁用不得清除同意");
        assert_eq!(disabled.grants, vec![CapabilityId::PanelUi, CapabilityId::Storage]);
        assert!(installed.install_dir.exists(), "禁用不得删除宿主副本");

        registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();
        let reenabled = registry.get("dev.example.demo").unwrap();
        assert_eq!(reenabled.status, PluginStatus::Enabled);
        assert_eq!(reenabled.grants, disabled.grants);
    }

    /// 卸载后重装同一 id 不继承旧存储（存储随插件身份消失，票 06）。
    ///
    /// 登记项 / 副本 / 源目录的断言已在 `uninstall_removes_copy_but_keeps_source`
    /// 与 `storage::tests::uninstall_drops_storage` 覆盖，这里只锁新增契约：身份重置。
    #[test]
    fn reinstall_after_uninstall_does_not_inherit_storage() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry
            .record_consent("dev.example.demo", &[CapabilityId::PanelUi, CapabilityId::Storage])
            .unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();
        registry.storage_set("dev.example.demo", "k", "v", INSTALLED_AT).unwrap();

        registry.uninstall("dev.example.demo").unwrap();
        // 同版本可直接重装（旧登记已不存在）。
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry
            .record_consent("dev.example.demo", &[CapabilityId::PanelUi, CapabilityId::Storage])
            .unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();

        assert_eq!(
            registry.storage_get("dev.example.demo", "k").unwrap(),
            None,
            "重装不得继承上个身份的存储"
        );
    }

    /// 未安装直接进入运行态被拒（非法跃迁），错误可读。
    #[test]
    fn enabling_an_unknown_plugin_is_rejected() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();

        let error = registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .expect_err("未登记插件不能启用");

        assert!(matches!(error, AppError::NotFound(_)), "{error}");
        assert!(registry.list().unwrap().is_empty());
    }

    /// 副本被外部删除后不能再进入运行态，避免留下“已启用但打不开”的插件。
    #[test]
    fn enabling_without_a_copy_is_rejected() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        let plugin = registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry.record_consent("dev.example.demo", &[CapabilityId::PanelUi]).unwrap();
        fs::remove_dir_all(&plugin.install_dir).unwrap();

        let error = registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .expect_err("副本缺失必须拒绝启用");

        assert!(
            matches!(error, AppError::InvalidInput(ref message) if message.contains("副本")),
            "{error}"
        );
        assert_eq!(registry.get("dev.example.demo").unwrap().status, PluginStatus::Disabled);
    }

    /// 手动「重新确认权限」：清空授权与同意标记、把插件置为禁用，副本与存储保留（票 15）。
    #[test]
    fn reset_consent_clears_grants_and_disables_but_keeps_copy() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        let installed = registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry
            .record_consent("dev.example.demo", &[CapabilityId::PanelUi, CapabilityId::Storage])
            .unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();
        registry.storage_set("dev.example.demo", "k", "v", INSTALLED_AT).unwrap();

        registry.reset_consent("dev.example.demo").unwrap();

        let reset = registry.get("dev.example.demo").unwrap();
        assert_eq!(reset.status, PluginStatus::Disabled, "重新确认后必须回到禁用");
        assert!(!reset.consented, "重新确认必须清空同意标记");
        assert!(reset.grants.is_empty(), "重新确认必须清空授权");
        assert!(installed.install_dir.exists(), "重新确认不得删除宿主副本");
        let denied =
            registry.storage_get("dev.example.demo", "k").expect_err("授权已清空后不能再读存储");
        assert!(matches!(denied, AppError::ApprovalRequired(_)), "{denied}");

        // 同意门重新生效：不确认就不能启用。
        let error = registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .expect_err("重新确认后未同意不能启用");
        assert!(matches!(error, AppError::ApprovalRequired(_)), "{error}");
        assert_eq!(registry.get("dev.example.demo").unwrap().status, PluginStatus::Disabled);
    }

    /// 未知插件重置授权被拒（不创建幽灵行）。
    #[test]
    fn reset_consent_rejects_unknown_plugin() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();

        let error = registry.reset_consent("dev.example.demo").expect_err("未登记插件不能重置授权");
        assert!(matches!(error, AppError::NotFound(_)), "{error}");
        assert!(registry.list().unwrap().is_empty());
    }

    /// 版本变更后、重新同意前不能运行（新增契约：同意门在重导入后仍生效）。
    ///
    /// 版本 / status / consented / grants 的落库断言已由
    /// `version_change_disables_and_clears_grants` 覆盖，这里只锁“确认前被拦住”。
    #[test]
    fn version_change_re_blocks_enabling_until_consent() {
        let fixture = make_fixture("1.0.0", "browser", "");
        let registry = fixture.open();
        registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();
        registry.record_consent("dev.example.demo", &[CapabilityId::PanelUi]).unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();

        let upgraded = make_fixture("2.0.0", "browser", "");
        registry.install_from_dir(&upgraded.source, INSTALLED_AT).unwrap();

        let error = registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .expect_err("确认前不能运行");
        assert!(matches!(error, AppError::ApprovalRequired(_)), "{error}");
        // 重新确认后才可运行。
        registry.record_consent("dev.example.demo", &[CapabilityId::PanelUi]).unwrap();
        registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();
        assert_eq!(registry.get("dev.example.demo").unwrap().status, PluginStatus::Enabled);
    }
}
