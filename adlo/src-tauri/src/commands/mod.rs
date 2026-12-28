pub mod app;
pub mod background_asset;
// Transitional: WebView2 browser lifecycle commands are unregistered (ADR-0071);
// the remaining browser.rs data commands stay registered until the CEF slices land.
#[allow(dead_code)]
pub mod browser;
#[allow(dead_code)]
pub mod browser_memory;
#[allow(dead_code)]
pub(crate) mod browser_webview_setup;
pub mod default_browser;
pub mod download_commands;
pub mod file_save;
pub mod media_session;
pub mod platform;
pub mod plugin_activation;
pub mod plugin_assets;
#[allow(dead_code)]
pub mod plugin_content;
pub mod plugin_docs;
pub mod port_scan;
pub mod reserved;
pub mod storage;
pub mod update;
pub mod workspace;

use crate::error::CommandError;
use adl_errors::AppError;
use adl_types::IpcResult;

pub fn ipc<T>(result: Result<T, AppError>) -> IpcResult<T> {
    match result {
        Ok(data) => IpcResult::ok(data),
        Err(error) => {
            let cmd_err = CommandError::from(error);
            IpcResult::err(cmd_err.code, cmd_err.message)
        },
    }
}

/// Run blocking work (`SQLite`, disk, OS calls) on the blocking thread pool.
/// Join errors become `AppError::Internal("<label> join failed: ...")`; work
/// errors pass through unchanged.
pub(crate) async fn run_blocking<T, F>(label: &str, work: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(format!("{label} join failed: {e}")))?
}

/// `run_blocking` wrapped in the `IpcResult` envelope (`CommandError` mapping).
pub(crate) async fn offload<T, F>(label: &str, work: F) -> IpcResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    ipc(run_blocking(label, work).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use adl_types::IpcResult;

    #[test]
    fn ipc_ok_wraps_data() {
        let result: IpcResult<i32> = ipc(Ok(42));
        match result {
            IpcResult::Ok { ok: true, data: 42 } => {},
            other => panic!("expected Ok(42), got {other:?}"),
        }
    }

    #[tokio::test]
    async fn serial_browser_cmd_for_tab_preserves_arrival_order() {
        use std::sync::{Arc, Mutex};
        use std::time::Duration;
        use tokio::sync::oneshot;

        let tab_id = "test-tab-arrival-order";
        let order = Arc::new(Mutex::new(Vec::new()));
        let first_order = order.clone();
        let second_order = order.clone();
        let (started_tx, started_rx) = oneshot::channel();
        let (release_tx, release_rx) = oneshot::channel();
        let first = tokio::spawn(browser::serial_browser_cmd_for_tab(tab_id, move || {
            first_order.lock().unwrap().push(1u8);
            started_tx.send(()).unwrap();
            let _ = release_rx.blocking_recv();
        }));
        started_rx.await.unwrap();
        let (second_done_tx, mut second_done_rx) = oneshot::channel();
        let second = tokio::spawn(browser::serial_browser_cmd_for_tab(tab_id, move || {
            second_order.lock().unwrap().push(2u8);
            let _ = second_done_tx.send(());
        }));
        assert!(
            tokio::time::timeout(Duration::from_millis(50), &mut second_done_rx).await.is_err(),
            "second same-tab command must wait while the first holds the tab gate"
        );
        release_tx.send(()).unwrap();
        first.await.unwrap().unwrap();
        second.await.unwrap().unwrap();
        assert_eq!(*order.lock().unwrap(), vec![1u8, 2u8]);
    }

    #[tokio::test]
    async fn serial_browser_cmd_for_tab_allows_other_tabs_to_progress() {
        use std::time::Duration;
        use tokio::sync::oneshot;

        let (a_started_tx, a_started_rx) = oneshot::channel();
        let (a_release_tx, a_release_rx) = oneshot::channel();
        let a =
            tokio::spawn(browser::serial_browser_cmd_for_tab("test-tab-concurrent-a", move || {
                a_started_tx.send(()).unwrap();
                let _ = a_release_rx.blocking_recv();
                1u8
            }));
        a_started_rx.await.unwrap();
        let b = tokio::spawn(browser::serial_browser_cmd_for_tab("test-tab-concurrent-b", || 2u8));
        let b_result = tokio::time::timeout(Duration::from_secs(5), b)
            .await
            .expect("tab B should finish while tab A holds its gate")
            .unwrap()
            .unwrap();
        assert_eq!(b_result, 2);
        a_release_tx.send(()).unwrap();
        let a_result = a.await.unwrap().unwrap();
        assert_eq!(a_result, 1);
    }

    #[tokio::test]
    async fn serial_browser_cmd_for_tab_and_cleanup_removes_tab_gate_entry() {
        let tab_id = "test-tab-cleanup";
        browser::serial_browser_cmd_for_tab(tab_id, || ()).await.unwrap();
        assert!(browser::tab_cmd_lock_registered(tab_id));
        browser::serial_browser_cmd_for_tab_and_cleanup(tab_id, || ()).await.unwrap();
        assert!(!browser::tab_cmd_lock_registered(tab_id));

        let error_tab_id = "test-tab-cleanup-join-error";
        let result = browser::serial_browser_cmd_for_tab_and_cleanup(error_tab_id, || -> () {
            panic!("simulated blocking task panic")
        })
        .await;
        assert!(result.is_err());
        assert!(!browser::tab_cmd_lock_registered(error_tab_id));
    }

    #[tokio::test]
    async fn serial_browser_global_cmd_serializes_global_operations() {
        use std::time::Duration;
        use tokio::sync::oneshot;

        let (started_tx, started_rx) = oneshot::channel();
        let (release_tx, release_rx) = oneshot::channel();
        let first = tokio::spawn(browser::serial_browser_global_cmd(move || {
            started_tx.send(()).unwrap();
            let _ = release_rx.blocking_recv();
            1u8
        }));
        started_rx.await.unwrap();
        let (second_done_tx, mut second_done_rx) = oneshot::channel();
        let second = tokio::spawn(browser::serial_browser_global_cmd(move || {
            let _ = second_done_tx.send(());
            2u8
        }));
        assert!(
            tokio::time::timeout(Duration::from_millis(50), &mut second_done_rx).await.is_err(),
            "second global command must wait while the first holds the global gate"
        );
        release_tx.send(()).unwrap();
        assert_eq!(first.await.unwrap().unwrap(), 1);
        assert_eq!(second.await.unwrap().unwrap(), 2);
    }

    #[test]
    fn ipc_err_wraps_error() {
        let result: IpcResult<i32> = ipc(Err(AppError::NotFound("test".into())));
        match result {
            IpcResult::Err { ok: false, error } => {
                assert_eq!(error.code, "NOT_FOUND");
                assert!(error.message.contains("test"));
            },
            other => panic!("expected Err, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn run_blocking_returns_work_value() {
        let value = run_blocking("test_ok", || Ok(7u8)).await.unwrap();
        assert_eq!(value, 7);
    }

    #[tokio::test]
    async fn run_blocking_passes_through_work_error() {
        let err =
            run_blocking::<(), _>("test_work_err", || Err(AppError::NotFound("missing".into())))
                .await
                .unwrap_err();
        match err {
            AppError::NotFound(msg) => assert!(msg.contains("missing")),
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn run_blocking_maps_join_error_to_internal() {
        let err = run_blocking::<(), _>("test_join", || -> Result<(), AppError> {
            panic!("simulated blocking panic")
        })
        .await
        .unwrap_err();
        match err {
            AppError::Internal(msg) => assert!(msg.contains("test_join join failed")),
            other => panic!("expected Internal, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn offload_maps_join_error_to_ipc_internal() {
        let result: IpcResult<()> = offload("test_offload_join", || -> Result<(), AppError> {
            panic!("simulated offload panic")
        })
        .await;
        match result {
            IpcResult::Err { ok: false, error } => {
                assert_eq!(error.code, "INTERNAL_ERROR");
                assert!(error.message.contains("test_offload_join join failed"));
            },
            other => panic!("expected Err, got {other:?}"),
        }
    }
}
