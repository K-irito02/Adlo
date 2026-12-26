use adl_clipboard::ClipboardStore;
use adl_kernel::config::AppConfig;
use adl_kernel::events::EventBus;
use adl_pty::AsyncSessionManager;
use adl_storage::Database;
use adl_storage::durable::DurableSessionManager;
use adl_sysmon::SystemMonitor;
use adl_types::WorkspaceMeta;
use adl_webapp_host::HostedProcess;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16};
use std::sync::{Arc, Mutex as StdMutex, RwLock};
use tokio::sync::Mutex as AsyncMutex;

/// 宿主持有的一次 dsh 拉起：子进程句柄 + 本次 spawn 的来源版本与来源类型。
/// （`HostedProcess` 未实现 `Debug`，此处不派生；需打印时逐字段记。）
pub struct ManagedDsh {
    pub process: HostedProcess,
    pub version: Option<String>,
    /// 本次 spawn 的来源（host=宿主托管版本 / system=系统安装命令）。
    /// `running.source` 对外暴露 `host|system|external`，external 只用于
    /// 非宿主持有（外部复用）进程，不会写入本结构。
    pub source: DshSpawnSource,
}

/// 宿主持有进程的 spawn 来源（对外序列化为 `host` / `system`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DshSpawnSource {
    Host,
    System,
}

impl DshSpawnSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::System => "system",
        }
    }
}

#[derive(Clone)]
pub struct ServerState {
    pub data_dir: PathBuf,
    pub storage: std::sync::Arc<adl_kernel::storage::StorageService>,
    pub db: Database,
    pub config: Arc<RwLock<AppConfig>>,
    pub event_bus: EventBus,
    /// adl-server 进程自身的日志管理器（`/app/preferences` 运行时切换级别/模式用）。
    pub log_manager: Arc<adl_logging::LogManager>,
    /// 本次进程的会话级日志覆盖（CLI/env）；`/app/preferences` 不覆盖被其锁定的字段。
    pub log_overrides: adl_logging::LogOverrides,
    pub current_workspace: Arc<RwLock<Option<WorkspaceMeta>>>,
    pub editor_dirty_paths: Arc<StdMutex<HashSet<String>>>,
    pub pty_sessions: Arc<AsyncSessionManager>,
    pub(crate) terminal_engines: Arc<crate::terminal_engine::TerminalEngineManager>,
    pub started_at: i64,
    pub durable_manager: DurableSessionManager,
    pub server_port: Arc<AtomicU16>,
    pub clipboard_store: Arc<ClipboardStore>,
    pub sysmon: Arc<StdMutex<SystemMonitor>>,
    /// dsh 宿主壳运行时状态：当前被拉起的 dsh 进程（`None` 表示未运行）。
    /// 用 tokio AsyncMutex 共享，`HostedProcess` 内含
    /// `tokio::process::Child` 不能 Clone，故整体包在 Option 中由锁保护。
    /// `version` 记录本次 spawn 的来源版本（事项 2026-10-20/1：运行中显示真实版
    /// 本用；外部复用进程无 Child 可持有，不写入此锁，`source-status` 据此区分
    /// “宿主拉起（版本已知）”与“外部运行（版本未知）”）。
    pub dsh_state: Arc<AsyncMutex<Option<ManagedDsh>>>,
    /// 本次是否正在拉起 dsh（spawn 进行中）：前端据此在读数位置显示骨架胶囊，
    /// 避免「未知/旧值 → 真实版本」的可见跳变。spawn 结束或失败即复位。
    pub dsh_starting: Arc<AtomicBool>,
    /// 串行化 dsh 启动（端口处置 + 来源探测 + spawn）的独立锁：与 `dsh_state` 分离，
    /// 使 close/revert/uninstall 在启动期间不被阻塞，同时避免两个并发
    /// `/dsh/open` 各自 spawn。
    pub dsh_start_lock: Arc<AsyncMutex<()>>,
    /// 串行化版本目录变更（安装/卸载/切换/重装），避免并发写入同一目录。
    pub dsh_version_lock: Arc<AsyncMutex<()>>,
    /// 当前版本任务进度（安装/卸载/重装的真实进度与取消标志）。
    /// 实现收敛至 hosted（字段名不变，只换类型；结构体内部持 Arc，可直接存 state）。
    pub dsh_version_task: adl_hosted::ProgressTask,
    /// OpenCode 版本任务（安装/卸载/重装/升级；与 DSH 独立，可并行）。
    pub opencode_version_task: adl_hosted::ProgressTask,
    /// 串行化 OpenCode 版本目录变更。
    pub opencode_version_lock: Arc<AsyncMutex<()>>,
    /// 串行化 env 依赖安装（node/git PortableGit），避免并发写入同一宿主目录。
    /// 与 `dsh_version_lock` 同模式：`InstallLock::new()` 一次构造出共享 Arc。
    pub env_install_lock: Arc<AsyncMutex<()>>,
    /// 串行化 `env-sources.json` 的读取-修改-写入（select-source /
    /// set-custom-path），避免并发保存互相覆盖；`config::save` 另有进程内写锁。
    pub env_config_lock: Arc<AsyncMutex<()>>,
    /// 当前 env 安装任务进度（`env-{dep}-install` kind；结构体内部持 Arc）。
    pub env_task: adl_hosted::ProgressTask,
    /// `/env/status` 序列化快照缓存：空闲路径按 2s TTL 复用；活动任务期间忽略 TTL
    /// 复用最近依赖快照并覆盖最新 `task`（见 `env_status::resolve`）；任务结束由
    /// `RunGuard::drop` 失效。
    pub env_status_cache: Arc<AsyncMutex<Option<(std::time::Instant, serde_json::Value)>>>,
    /// 短超时（2s）registry 探测客户端缓存：key 为下载源配置快照，
    /// 配置变更即重建（`build_http_client` 不按请求重复构造）。
    pub env_probe_client: Arc<AsyncMutex<Option<(String, reqwest::Client)>>>,
    /// dsh 来源缓存：避免每次打开 dsh 时都重新检测来源
    pub dsh_source_cache: Arc<RwLock<Option<adl_harness_version::DshSource>>>,
    /// 官方版本目录缓存（聚合快照 `/dsh/settings-snapshot` 用）：TTL 内直接复用，
    /// 避免每次进入设置面板都走一次 registry 网络请求；拉取失败时回退旧值。
    pub dsh_catalog_cache:
        Arc<RwLock<Option<(std::time::Instant, adl_harness_version::VersionCatalog)>>>,
    /// 文件监听注册表：当前活动工作区 + 侧栏里所有已添加工作区（每根一个 watcher；
    /// 启动失败 warn 降级为该根无自动刷新，不影响其它根）。
    pub(crate) workspace_watchers: Arc<StdMutex<crate::workspace_watch::WorkspaceWatchers>>,
    /// 插件登记表。初始化失败时为 `None`，插件域返回可读错误而不阻断服务启动。
    pub plugins: Option<Arc<adl_plugin::PluginRegistry>>,
    /// 端侧翻译引擎。`None` 表示不可用（初始化失败），翻译端点返回可读错误。
    ///
    /// 引擎按语言对懒加载、每对独占一个线程（见 `adl_translate::Translator` 文档）。
    pub translator: Option<Arc<adl_translate::Translator>>,
    /// 当前模型下载进度（`None` = 没有进行中的下载）。
    ///
    /// 放在状态里而不是走事件流：一次安装就是单条长任务，前端轮询
    /// `GET /translate/status` 即可，无需为它引入任务队列。
    pub translate_progress: Arc<StdMutex<Option<adl_translate::DownloadProgress>>>,
}

/// 打开插件登记表（`<root>/plugins.db` + `<root>/plugins/`）。
///
/// 失败只记录日志并返回 `None`：插件子系统不可用不应阻断工作区、终端等主链路。
pub fn init_plugin_registry(root: &std::path::Path) -> Option<Arc<adl_plugin::PluginRegistry>> {
    let host_version = semver::Version::parse(env!("CARGO_PKG_VERSION"))
        .expect("CARGO_PKG_VERSION 必须是合法 semver");
    match adl_plugin::PluginRegistry::open(
        &root.join("plugins.db"),
        &root.join("plugins"),
        host_version,
    ) {
        Ok(registry) => Some(Arc::new(registry)),
        Err(error) => {
            tracing::warn!(error = %error, "插件登记表初始化失败，插件面板暂不可用");
            None
        },
    }
}
