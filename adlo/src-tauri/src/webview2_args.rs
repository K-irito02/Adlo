//! WebView2 附加启动参数的共享定义点。
//!
//! WebView2 对每个用户数据目录只接受一个环境，附加参数串需要与
//! `tauri.conf.json` 的 `additionalBrowserArgs` 逐字对应；进程环境变量
//! `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` 的优先级高于 wry 传入的
//! environment options，因此启动时由这里写入。`--allow-file-access-from-files`
//! 对应 ADR-0022：本地 HTML 需要读取同目录资源。

/// 共享的 WebView2 附加参数串（含 `--allow-file-access-from-files`）。
pub(crate) const WEBVIEW_ADDITIONAL_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,MediaSessionService --allow-file-access-from-files";

const ENV_VAR: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";

/// 构造启动参数：基础串 + 可选调试端口（仅 ASCII 数字端口生效，最多追加一次）。
pub(crate) fn args_for(debug_port: Option<&str>) -> String {
    let mut args = String::from(WEBVIEW_ADDITIONAL_ARGS);
    if let Some(port) = debug_port
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.chars().all(|c| c.is_ascii_digit()))
    {
        args.push_str(&format!(" --remote-debugging-port={port}")); // hygiene-allow: dev-only CDP port
    }
    args
}

/// 在启动早期写入 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` 并返回实际写入的参数串，早于任何 WebView2 环境创建。
pub(crate) fn apply_startup_env(debug_port: Option<&str>) -> String {
    let args = args_for(debug_port);
    // SAFETY: `main` 在 `single_instance::boot` 启动管道线程前调用一次，此时进程为单线程，无并发环境变量访问。
    unsafe {
        std::env::set_var(ENV_VAR, &args);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_args_keep_local_file_access() {
        assert!(WEBVIEW_ADDITIONAL_ARGS.contains("--allow-file-access-from-files"));
        assert!(WEBVIEW_ADDITIONAL_ARGS.contains(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,MediaSessionService"
        ));
    }

    #[test]
    fn args_for_appends_only_a_valid_debug_port_once() {
        assert_eq!(args_for(None), WEBVIEW_ADDITIONAL_ARGS);
        assert_eq!(args_for(Some("")), WEBVIEW_ADDITIONAL_ARGS);
        assert_eq!(args_for(Some("   ")), WEBVIEW_ADDITIONAL_ARGS);
        assert_eq!(args_for(Some("12ab")), WEBVIEW_ADDITIONAL_ARGS);
        assert_eq!(args_for(Some("9334;x")), WEBVIEW_ADDITIONAL_ARGS);
        let with_port = args_for(Some(" 9334 "));
        assert_eq!(
            with_port,
            format!("{WEBVIEW_ADDITIONAL_ARGS} --remote-debugging-port=9334") // hygiene-allow: assertion on debug port literal
        );
        assert_eq!(
            with_port.matches("--remote-debugging-port=").count(), // hygiene-allow: single appended debug port
            1
        );
    }

    #[test]
    fn main_delegates_startup_env_to_shared_module() {
        let source = include_str!("main.rs");
        let apply_at = source
            .find("webview2_args::apply_startup_env(")
            .expect("main.rs must call webview2_args::apply_startup_env");
        let boot_at =
            source.find("single_instance::boot(").expect("main.rs must call single_instance::boot");
        assert!(
            apply_at < boot_at,
            "WebView2 args must be applied before single_instance::boot starts threads"
        );
        assert!(source.contains("webview2 startup args"));
        assert!(!source.contains("--disable-features=msWebOOUI"));
    }
}
