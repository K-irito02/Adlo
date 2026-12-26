pub mod app;
pub mod ci;
pub mod clipboard;
pub mod dsh;
pub mod durable;
pub mod env;
mod env_status;
pub mod harness;
pub mod health;
pub mod patch;
pub mod plugin;
pub mod reference;
pub mod retrieval;
pub mod snapshot;
pub mod storage;
pub mod system_monitor;
pub mod translate;
pub mod workspace;
pub mod workspace_git;
pub mod workspace_git_vis;
pub mod workspace_sidebar;

use adl_errors::AppError;

/// Run a blocking closure on `spawn_blocking` and collapse a join error into
/// `AppError::Internal` (shared by handler modules).
pub(crate) async fn run_blocking<T, F>(f: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| AppError::Internal(format!("spawn_blocking failed: {e}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn run_blocking_returns_value_and_maps_join_error() {
        let value = run_blocking(|| Ok(5u8)).await.unwrap();
        assert_eq!(value, 5);

        let err =
            run_blocking::<(), _>(|| -> Result<(), AppError> { panic!("simulated handler panic") })
                .await
                .unwrap_err();
        match err {
            AppError::Internal(msg) => assert!(msg.contains("spawn_blocking failed")),
            other => panic!("expected Internal, got {other:?}"),
        }
    }
}
