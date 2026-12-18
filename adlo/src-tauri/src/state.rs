use adl_browser::BrowserManager;
use adl_browser::download_manager::DownloadManager;
use adl_kernel::config::AppConfig;
use adl_kernel::events::EventBus;
use adl_logging::LogManager;
use std::sync::{Arc, RwLock};

use crate::adl_server::AdServerHandle;

/// Narrowed system-shell state (Task 10). All business lives in the spawned
/// `adl-server` process (crates/server) over HTTP/SSE/WS; this struct holds only
/// what the KEPT Tauri system commands need: app config + diagnostics, the
/// WebView2 browser manager, log handling, and the adl-server child handle.
pub struct AppState {
    /// 解析后的存储路径（唯一真源：`storage-locator.json`）。
    /// 后续任务（Task 6 日志目录、Task 7 配置语义）起由各落点读取。
    #[allow(dead_code)]
    pub storage: Arc<adl_kernel::storage::StorageService>,
    /// 构造 `storage` 时使用的默认基准（供 Plan C 预检命令复用）。
    #[allow(dead_code)]
    pub storage_defaults: adl_kernel::storage::StorageDefaults,
    pub config: Arc<RwLock<AppConfig>>,
    pub event_bus: EventBus,
    pub browser_manager: Arc<BrowserManager>,
    pub log_manager: Arc<LogManager>,
    /// 本次进程的会话级日志覆盖（CLI/env）。供 ConfigWatcher 跳过被覆盖字段，
    /// 避免外部改 config.json 时冲掉 CLI 指定值。
    pub log_overrides: adl_logging::LogOverrides,
    pub started_at: i64,
    /// The spawned `adl-server` child + its discovered base URL (`None` when the
    /// engine could not start → system-only desktop).
    pub ad_server: Arc<AdServerHandle>,
    pub download_manager: Arc<DownloadManager>,
}
