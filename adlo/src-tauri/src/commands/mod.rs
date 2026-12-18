pub mod app;
pub mod background_asset;
pub mod browser;
pub mod browser_memory;
pub(crate) mod browser_webview_setup;
pub mod default_browser;
pub mod divider_strip;
pub mod download_commands;
pub mod file_save;
pub mod media_session;
pub mod platform;
pub mod plugin_activation;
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
    async fn serial_browser_cmd_preserves_arrival_order() {
        use std::sync::{Arc, Mutex};
        let order = Arc::new(Mutex::new(Vec::new()));
        let first_order = order.clone();
        let second_order = order.clone();
        let first = browser::serial_browser_cmd(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            first_order.lock().unwrap().push(1u8);
        });
        let second = browser::serial_browser_cmd(move || {
            second_order.lock().unwrap().push(2u8);
        });
        let (first, second) = tokio::join!(first, second);
        first.unwrap();
        second.unwrap();
        assert_eq!(*order.lock().unwrap(), vec![1u8, 2u8]);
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
}
