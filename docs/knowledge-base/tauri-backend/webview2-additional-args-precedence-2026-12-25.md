# WebView2 附加启动参数：进程环境变量压过显式 options（2026-12-25）

## 事实

- wry 0.55.1 在 `webview2/mod.rs` 创建 environment 时只调用 `CoreWebView2EnvironmentOptions::set_additional_browser_arguments(...)`；`additional_browser_args` 与 `tauri.conf.json` 的 `additionalBrowserArgs` 都走这里。
- WebView2 运行时给进程环境变量 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` 更高优先级（WebView2Feedback #5571：显式 `AdditionalBrowserArguments` 不会覆盖该环境变量）。进程里设置了该变量时，所有 WebView2 环境实际都拿环境变量的值。
- 2026-12-19 时 `main.rs` 手写了该环境变量串但不含 `--allow-file-access-from-files`，导致主窗口 / 面板 / 中心 / 静默 WebView 实际都缺本地文件同目录资源访问开关（ADR-0022）。

## 当前实现（2026-12-25 起，B-20）

- 唯一常量 `WEBVIEW_ADDITIONAL_ARGS` 在 `adlo/src-tauri/src/webview2_args.rs`（含 `--allow-file-access-from-files`）；`browser_webview_setup.rs` 重导出，构建器复用它。
- `main.rs` 在 `single_instance::boot` 启动管道线程前调用 `webview2_args::apply_startup_env(debug_port)`：`args_for` 过滤非 ASCII 数字端口，只追加一次 `--remote-debugging-port`；`release` 构建仍只在显式 `ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1` 时开启调试端口。
- `tauri.conf.json:31` 是独立字面量，`main_window_shares_webview_additional_args` 测试用 `include_str!` 断言它与常量逐字一致；`main_delegates_startup_env_to_shared_module` 断言 `main.rs` 不再手写串且 apply 早于 `single_instance::boot`。

## 排查提示

- 桌面壳启动日志 `.adl-logs/app-*.log` 的 `webview2 startup args` 行带 `args=...` 字段，记录进程实际写入 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` 的参数串（含可选调试端口），可直接核对是否带 `--allow-file-access-from-files`。
- 打开桌面实例 CDP 用 `ADL_WEBVIEW_DEBUG_PORT`（不是 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`，后者会被启动覆盖）。
- 本地 HTML 读不到同目录 `fetch` / module script 时，先确认当前进程实际参数串含 `--allow-file-access-from-files`；改参数串只改 `webview2_args.rs` 常量并同步 `tauri.conf.json`（parity 测试会拦截不一致）。
