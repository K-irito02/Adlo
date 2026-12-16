use std::sync::{Mutex, OnceLock};

static PENDING_TARGETS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
static APP_HANDLE: OnceLock<tauri::AppHandle> = OnceLock::new();

fn pending() -> &'static Mutex<Vec<String>> {
    PENDING_TARGETS.get_or_init(|| Mutex::new(Vec::new()))
}

fn push_target(target: String) {
    let mut queue = pending().lock().unwrap_or_else(|e| e.into_inner());
    queue.push(target);
}

/// 取出并清空冷启动/单实例转发积累的外部打开目标。
/// 消费方：`commands::default_browser::external_open_take_pending`。
pub(crate) fn take_pending_targets() -> Vec<String> {
    let mut queue = pending().lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *queue)
}

/// 启动期单实例引导：解析 `--adl-open` 参数，secondary 转发并退出；primary 记录待打开目标。
/// 消费方：`main`。
pub(crate) fn boot(args: &[String]) {
    let target = crate::default_browser::extract_external_open_target(args);
    #[cfg(windows)]
    {
        if imp::boot(target.clone()) {
            return;
        }
    }
    if let Some(target) = target {
        push_target(target);
    }
}

/// 保存主窗口 AppHandle 供单实例转发时聚焦/发事件。
/// 消费方：`main` setup 阶段。
pub(crate) fn attach_app_handle(app: tauri::AppHandle) {
    let _ = APP_HANDLE.set(app);
}

#[cfg(windows)]
fn deliver(target: Option<String>, focus: bool) {
    if let Some(target) = target {
        push_target(target);
    }
    if let Some(app) = APP_HANDLE.get() {
        use tauri::{Emitter, Manager};
        if focus {
            if let Some(window) = app.get_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
        let _ = app.emit("digital-life://external-open-ready", ());
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GENERIC_WRITE, GetLastError, INVALID_HANDLE_VALUE,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, FlushFileBuffers,
        OPEN_EXISTING, PIPE_ACCESS_INBOUND, ReadFile, WriteFile,
    };
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::PCWSTR;

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn instance_hash() -> String {
        let key = std::env::var("ADL_INSTANCE_ID")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                std::env::current_exe().ok().map(|path| path.to_string_lossy().to_lowercase())
            })
            .unwrap_or_else(|| "adlo".to_string());
        let mut hash: u64 = 0xcbf29ce484222325;
        for byte in key.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        format!("{hash:016x}")
    }

    fn mutex_name() -> String {
        format!("Local\\adlo-single-{}", instance_hash())
    }

    fn pipe_name() -> String {
        format!("\\\\.\\pipe\\adlo-single-{}", instance_hash())
    }

    #[derive(serde::Deserialize)]
    struct Message {
        target: Option<String>,
        focus: bool,
    }

    fn open_pipe_client(pipe_name: &str) -> Option<windows::Win32::Foundation::HANDLE> {
        let pipe_w = wide(pipe_name);
        for _ in 0..40 {
            // SAFETY: pipe_w 是 NUL 结尾 UTF-16 且调用期间存活；其余参数为常量标志。
            let result = unsafe {
                CreateFileW(
                    PCWSTR(pipe_w.as_ptr()),
                    GENERIC_WRITE.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                )
            };
            if let Ok(handle) = result {
                return Some(handle);
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        None
    }

    fn send_to_primary(pipe_name: &str, target: Option<String>) {
        let Some(handle) = open_pipe_client(pipe_name) else {
            tracing::warn!("single instance: primary pipe unavailable; exiting secondary process");
            return;
        };
        let payload = serde_json::json!({ "target": target, "focus": true });
        let data = payload.to_string();
        let mut written: u32 = 0;
        let write_result =
        // SAFETY: handle 来自成功的 CreateFileW 且未关闭；data 字节与 written 在调用期间存活且可写。
            unsafe { WriteFile(handle, Some(data.as_bytes()), Some(&mut written), None) };
        if let Err(error) = write_result {
            tracing::warn!(%error, "single instance: failed to forward args to primary");
        }
        // SAFETY: handle 是上面打开且尚未关闭的句柄；此处仅 Flush 与关闭一次。
        unsafe {
            let _ = FlushFileBuffers(handle);
            let _ = CloseHandle(handle);
        }
    }

    fn read_message(handle: windows::Win32::Foundation::HANDLE) -> Option<Message> {
        let mut data = Vec::new();
        let mut buffer = [0u8; 2048];
        loop {
            let mut read: u32 = 0;
            // SAFETY: handle 是服务端已连接管道；buffer 与 read 是本函数内有效可写本地变量。
            let result = unsafe { ReadFile(handle, Some(&mut buffer), Some(&mut read), None) };
            if result.is_err() || read == 0 {
                break;
            }
            data.extend_from_slice(&buffer[..read as usize]);
            if data.contains(&b'\n') || data.len() > 64 * 1024 {
                break;
            }
        }
        let text = String::from_utf8_lossy(&data);
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        serde_json::from_str::<Message>(trimmed).ok()
    }

    fn is_pipe_handle_valid(handle: windows::Win32::Foundation::HANDLE) -> bool {
        handle != INVALID_HANDLE_VALUE && !handle.0.is_null()
    }

    fn pipe_server_loop(pipe_name: String) {
        let pipe_w = wide(&pipe_name);
        loop {
            // SAFETY: pipe_w 是 NUL 结尾 UTF-16 且 loop 期间存活；参数为常量标志，返回句柄随后检查 INVALID_HANDLE_VALUE。
            let handle = unsafe {
                CreateNamedPipeW(
                    PCWSTR(pipe_w.as_ptr()),
                    PIPE_ACCESS_INBOUND,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    PIPE_UNLIMITED_INSTANCES,
                    4096,
                    4096,
                    0,
                    None,
                )
            };
            if !is_pipe_handle_valid(handle) {
                tracing::warn!("single instance: CreateNamedPipeW failed");
                break;
            }
            // SAFETY: handle 已检查为有效管道句柄；传入 None 表示同步等待。
            let _ = unsafe { ConnectNamedPipe(handle, None) };
            if let Some(message) = read_message(handle) {
                deliver(message.target, message.focus);
            }
            // SAFETY: handle 是本轮创建的管道句柄；断开后关闭，且仅在此处关闭一次。
            unsafe {
                let _ = DisconnectNamedPipe(handle);
                let _ = CloseHandle(handle);
            }
        }
    }

    /// 返回 true 表示当前进程是 secondary，已尝试转发参数并应退出。
    pub(super) fn boot(target: Option<String>) -> bool {
        let mutex_w = wide(&mutex_name());
        // SAFETY: mutex_w 是 NUL 结尾 UTF-16 且调用期间存活；None 安全属性与 false 初始所有权均合法。
        let created = unsafe { CreateMutexW(None, false, PCWSTR(mutex_w.as_ptr())) };
        let Ok(mutex) = created else {
            tracing::warn!("single instance: CreateMutexW failed; continuing without lock");
            return false;
        };
        // SAFETY: 紧跟 CreateMutexW 之后读取线程局部 LastError，无中间 Win32 调用。
        let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if already_exists {
            let pipe_name = pipe_name();
            send_to_primary(&pipe_name, target);
            // SAFETY: mutex 是 CreateMutexW 成功返回的句柄，在此路径关闭一次。
            unsafe {
                let _ = CloseHandle(mutex);
            }
            std::process::exit(0);
        }
        let pipe_name = pipe_name();
        let spawn_result = std::thread::Builder::new()
            .name("adlo-single-instance".to_string())
            .spawn(move || pipe_server_loop(pipe_name));
        if let Err(error) = spawn_result {
            tracing::warn!(%error, "single instance: failed to start pipe server; continuing without single-instance");
            // SAFETY: mutex 是 CreateMutexW 成功返回的句柄；pipe server 启动失败时关闭它，
            // 让后续启动可成为新的 primary，避免持有互斥却无服务端。
            unsafe {
                let _ = CloseHandle(mutex);
            }
        }
        false
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows::Win32::Foundation::HANDLE;

        #[test]
        fn pipe_handle_validity_rejects_invalid_sentinels() {
            assert!(!is_pipe_handle_valid(INVALID_HANDLE_VALUE));
            assert!(!is_pipe_handle_valid(HANDLE(std::ptr::null_mut())));
        }
    }
}
