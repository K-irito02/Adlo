//! Shared test harness for `ad-server` handler smoke tests: builds a throwaway
//! `ServerState` (temp DB + fresh ClipboardStore / SystemMonitor) so handlers can
//! be driven through the real router without a full app bootstrap.

#![cfg(test)]

use crate::state::ServerState;
use adl_clipboard::ClipboardStore;
use adl_kernel::config::AppConfig;
use adl_kernel::events::EventBus;
use adl_pty::AsyncSessionManager;
use adl_storage::Database;
use adl_storage::durable::DurableSessionManager;
use adl_sysmon::SystemMonitor;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex as StdMutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex as AsyncMutex;

static COUNTER: AtomicU16 = AtomicU16::new(0);

/// Per-run temp dir. A PID alone is not a unique key: Windows recycles PIDs, so
/// a new test process can land on a stale dir whose DB still holds rows from a
/// previous run (this made clipboard `clear` count leftover items). Per-run
/// nanosecond entropy keeps two runs apart even when the PID is reused.
fn test_data_dir(n: u16) -> PathBuf {
    let nanos =
        SystemTime::now().duration_since(UNIX_EPOCH).expect("system clock before epoch").as_nanos();
    std::env::temp_dir().join(format!("adl-server-test-{}-{nanos}-{n}", std::process::id()))
}

/// Build a temp `ServerState` with real (empty) clipboard/sysmon backing.
pub fn test_server_state() -> ServerState {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = test_data_dir(n);
    std::fs::create_dir_all(&dir).ok();
    let db = Database::open(&dir.join("test.db")).expect("open test db");
    db.init_schema().expect("init test schema");
    adl_migration::run_pending(&db).expect("run pending migrations");

    let root = dir.clone();
    let defaults = adl_kernel::storage::StorageDefaults {
        root: root.clone(),
        credentials_dir: root.join("credentials"),
        downloads_dir: root.clone(),
    };
    let storage = std::sync::Arc::new(adl_kernel::storage::StorageService::from_locator(
        &adl_kernel::storage::StorageLocator::default(),
        &defaults,
    ));

    // LogManager::init 在同一进程内重复调用是容错的（try_init 失败仅告警），
    // 此处取默认日志配置与独立前缀，不干扰其它测试的断言。
    let log_manager = adl_logging::LogManager::init(
        &AppConfig::default().to_log_config(),
        &dir.join("logs"),
        adl_logging::SERVER_TERMINAL_PREFIX,
    )
    .expect("init test log manager");

    let pty_sessions = Arc::new(AsyncSessionManager::new());
    let terminal_engines =
        Arc::new(crate::terminal_engine::TerminalEngineManager::new(pty_sessions.clone()));
    ServerState {
        data_dir: dir.clone(),
        storage,
        plugins: crate::state::init_plugin_registry(&dir),
        db: db.clone(),
        config: Arc::new(RwLock::new(AppConfig::default())),
        event_bus: EventBus::new(256),
        log_manager: Arc::new(log_manager),
        log_overrides: adl_logging::LogOverrides::default(),
        current_workspace: Arc::new(RwLock::new(None)),
        editor_dirty_paths: Arc::new(StdMutex::new(HashSet::new())),
        pty_sessions,
        terminal_engines,
        started_at: 0,
        durable_manager: DurableSessionManager::new(db.clone()),
        server_port: Arc::new(AtomicU16::new(0)),
        clipboard_store: Arc::new(ClipboardStore::new(db, dir)),
        sysmon: Arc::new(StdMutex::new(SystemMonitor::new())),
        dsh_state: Arc::new(AsyncMutex::new(None)),
        dsh_starting: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        dsh_start_lock: Arc::new(AsyncMutex::new(())),
        dsh_version_lock: adl_hosted::InstallLock::new(),
        dsh_version_task: adl_hosted::ProgressTask::new(),
        opencode_version_task: adl_hosted::ProgressTask::new(),
        opencode_version_lock: adl_hosted::InstallLock::new(),
        env_install_lock: adl_hosted::InstallLock::new(),
        env_config_lock: Arc::new(AsyncMutex::new(())),
        env_task: adl_hosted::ProgressTask::new(),
        env_status_cache: Arc::new(AsyncMutex::new(None)),
        env_probe_client: Arc::new(AsyncMutex::new(None)),
        dsh_source_cache: Arc::new(RwLock::new(None)),
        dsh_catalog_cache: Arc::new(RwLock::new(None)),
        workspace_watchers: Arc::new(StdMutex::new(
            crate::workspace_watch::WorkspaceWatchers::new(),
        )),
        translator: Some(Arc::new(adl_translate::Translator::new())),
        translate_progress: Arc::new(StdMutex::new(None)),
    }
}

#[cfg(test)]
mod tests {
    use super::test_data_dir;

    #[test]
    fn temp_dir_is_unique_per_process_run() {
        // Two invocations with the same PID and counter simulate two separate
        // test processes (PID reuse); they must not resolve to the same dir.
        assert_ne!(test_data_dir(7), test_data_dir(7));
    }
}
