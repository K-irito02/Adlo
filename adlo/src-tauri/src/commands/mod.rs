pub mod app;
pub mod background_asset;
pub mod browser;
pub mod default_browser;
pub mod download_commands;
pub mod file_save;
pub mod media_session;
pub mod platform;
pub mod plugin_assets;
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
