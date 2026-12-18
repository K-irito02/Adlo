// Windows 非测试构建使用 GUI 子系统：默认浏览器接管后 Explorer 启动的 adlo.exe（含
// 单实例转发的第二次启动）走 GUI 子系统，测试构建保留控制台子系统以便输出测试结果。
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
// The MSVC linker prints an informational "creating library .lib/.exp" message
// for the Tauri import library. Harmless output, not an actual error, so allow
// the linker_messages lint to avoid a spurious warning on every build.
#![allow(linker_messages)]

use std::sync::Arc;
use tauri::Emitter;
use tauri::Manager;
use tauri::webview::PageLoadEvent;
use tracing::info;

mod adl_server;
mod app_identity;
mod commands;
mod default_browser;
mod drop_target;
mod error;
mod file_drop;
mod setup;
mod single_instance;
mod state;
mod tauri_webview_handle;
mod webview_event_bridge;
mod window_shape;

const BROWSER_TITLE_SCRIPT: &str = include_str!("../scripts/browser-title-eval.js");

/// 发布构建的诊断开关（默认关闭）。
///
/// 只有用户**同时**显式设置 `ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1` 与
/// `ADL_WEBVIEW_DEBUG_PORT=<port>` 时，才把调试端口拼进 WebView2 参数。
/// 用途：用户在正式版能复现、dev 版复现不出的渲染/绘制类缺陷——此时没有 CDP
/// 就只能靠肉眼描述。端口由 WebView2 固定监听本机回环，且仅对这一次进程有效。
fn release_debug_allowed(allow_value: Option<&str>) -> bool {
    allow_value.map(|value| value.trim() == "1").unwrap_or(false)
}

fn release_debug_port_from_env() -> Option<String> {
    let allowed =
        release_debug_allowed(std::env::var("ADL_WEBVIEW_DEBUG_ALLOW_RELEASE").ok().as_deref());
    if !allowed {
        return None;
    }
    std::env::var("ADL_WEBVIEW_DEBUG_PORT").ok()
}

fn main() {
    tracing::info!("[ADL-PERF] app start");

    // 应用身份（AUMID）必须在窗口 / WebView2 创建前落定：WebView2 在宿主未设置时会
    // 自造一个未注册的 AUMID，Windows 媒体卡片因此显示「未知应用」且没有图标（事项 17）。
    app_identity::init_app_identity();

    // CLI 日志覆盖（session-only，不写 config.json）：解析成环境变量，供本 shell 与
    // 它派生的 adl-server 子进程共同读取（子进程继承环境变量）。
    // 支持 --log-level / --terminal-log-mode / --debug-log-mode 与兼容简写 --log-mode。
    // 跳过 argv[0]（exe 路径）：与 server 入口同口径（Closing L11；虽无害但统一）。
    let cli_args: Vec<String> = std::env::args().skip(1).collect();
    adl_logging::LogOverrides::from_cli_args(&cli_args).export_to_env();
    single_instance::boot(&cli_args);

    // 移除了 --disable-gpu-compositing 以启用 GPU 合成加速，
    // 解决软件渲染导致的启动绘制缓慢和主线程阻塞问题。
    //
    // 事项 17 路线 A：`MediaSessionService` 关掉 Chromium 自带的媒体会话（它归属
    // `msedgewebview2.exe`，卡片恒显示「未知应用」），改由 Rust 侧自建 SMTC
    // （见 `commands::media_session`）。与 `tauri.conf.json` 的 additionalBrowserArgs 同步。
    //
    // 调试端口：本函数会**覆盖**外部传入的 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`
    // （直接 export 无效），故另认 `ADL_WEBVIEW_DEBUG_PORT`，把调试端口参数
    // 拼进同一份 args，供 CDP 读页面像素与运行时状态 // hygiene-allow: dev-only CDP port
    // （渲染类缺陷只能这样取证，见 `adlo/AGENTS.md#调试工具`）。
    // 发布构建默认忽略该变量；需要用户配合复现时，必须**同时**显式设置
    // `ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1` 才开放（端口固定本机回环，只在用户主动
    // 开启的这次进程内有效，见 `docs/agents/session-evidence.md`）。
    let debug_port = if cfg!(debug_assertions) {
        std::env::var("ADL_WEBVIEW_DEBUG_PORT").ok()
    } else {
        release_debug_port_from_env()
    };
    let mut webview_args = String::from(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,MediaSessionService",
    );
    if let Some(port) = debug_port
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.chars().all(|c| c.is_ascii_digit()))
    {
        webview_args.push_str(&format!(" --remote-debugging-port={port}")); // hygiene-allow: dev-only CDP port
    }
    // SAFETY: Called once at startup before any other threads. Safe despite
    // Rust 2024 marking set_var as unsafe (no concurrent reads of these vars).
    unsafe {
        std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", webview_args);
    }

    let builder = tauri::Builder::default();
    // Desktop E2E (feature `e2e`): the embedded WebDriver server is only linked in
    // test builds, and only starts when the WDIO runner sets TAURI_WEBDRIVER_PORT.
    // Normal `cargo run` / `tauri dev` runs stay identical to production.
    #[cfg(feature = "e2e")]
    let builder = if std::env::var_os("TAURI_WEBDRIVER_PORT").is_some() {
        builder.plugin(tauri_plugin_wdio_webdriver::init()).plugin(tauri_plugin_wdio::init())
    } else {
        builder
    };

    builder
        .register_uri_scheme_protocol("plugin", |context, request| {
            commands::plugin_assets::serve(context.app_handle(), request)
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let t0 = std::time::Instant::now();
            let defaults = setup::resolve_defaults(app)?;
            std::fs::create_dir_all(&defaults.root)?;
            // 迁移必须先于任何 DB/日志句柄打开执行。
            let _migration_report = setup::run_startup_migration(&defaults);
            let locator = adl_kernel::storage::load_locator();
            let storage =
                Arc::new(adl_kernel::storage::StorageService::from_locator(&locator, &defaults));
            let data_dir = storage.paths().root.clone();
            let app_state =
                setup::init_app_state(data_dir.clone(), storage.clone(), defaults.clone())?;
            info!("[ADL-PERF] setup COMPLETE: {}ms", t0.elapsed().as_millis());

            // 剪贴板/系统监控全走 adl-server HTTP（adl-server 的 init_server_state 已启动
            // 唯一剪贴板监听并写 data.db；桌面/浏览器前端均读 data.db），桌面壳不注入
            // Managed 剪贴板/系统监控 state，也不启动重复监听。
            setup::start_background_tasks(&app.handle().clone(), &app_state);
            app.manage(app_state);
            single_instance::attach_app_handle(app.handle().clone());
            app.manage(commands::update::UpdateState::default());
            Ok(())
        })
        .on_page_load(|webview, payload| {
            if webview.label() == "main" && matches!(payload.event(), PageLoadEvent::Finished) {
                tracing::info!("[ADL-PERF] main webview page load finished: url={}", payload.url());
                // 窗口配置了 visible: false，在页面加载完成后才显示窗口，
                // 消除 WebView2 默认白色背景导致的启动闪烁。
                let window = webview.window();
                // 事项 17：WebView2 会在创建期给根窗口写入「生成的 AUMID」，系统媒体卡片
                // 也因此显示「未知应用」。WebView 就绪后再写一次窗口身份，覆盖该生成值。
                app_identity::apply_window_identity(&window);
                let _ = window.show();
                window_shape::apply(&window);
                tracing::info!("[ADL-PERF] main window shown after page load");

                #[cfg(target_os = "windows")]
                {
                    use std::sync::atomic::{AtomicBool, Ordering};
                    static DROP_TARGET_INSTALLED: AtomicBool = AtomicBool::new(false);
                    if !DROP_TARGET_INSTALLED.swap(true, Ordering::SeqCst) {
                        if let Ok(hwnd) = window.hwnd() {
                            drop_target::install(webview.app_handle().clone(), hwnd);
                        } else {
                            tracing::warn!("[ADL-DROP] failed to resolve main window hwnd");
                        }
                    }
                }
            }
            if !webview.label().starts_with("adl-browser-view") {
                return;
            }
            if !matches!(payload.event(), PageLoadEvent::Finished) {
                return;
            }
            // Ignore hash-only navigations (set by our eval'd script)
            if payload.url().fragment().is_some_and(|f| f.starts_with("adl-title=")) {
                return;
            }
            tracing::info!(url = %payload.url(), "browser page finished loading");
            // 通知前端该标签页面已加载完成（用于把新建的屏外 WebView2 在内容就绪后揭示，
            // 避免空白首帧闪烁）。标签格式 `adl-browser-view-{tabId}`。
            // 只对真实可渲染页面发（跳过初始 about:blank，否则会在真实页面加载前就揭示）。
            // `file` 也必须发：本地文件没有 page-ready 时只能等兜底定时器揭示，
            // 表现为"打开本地文件明显变慢"。
            // 插件内容脚本：只在真实 http(s) 页面上按 origin 注入；判定在 ad-server
            // 内核里做（未启用 / 未授权 / origin 不命中都不执行任何代码）。
            if adl_plugin::is_injectable_url(payload.url().as_str()) {
                if let Some(tab_id) = webview.label().strip_prefix("adl-browser-view-") {
                    commands::plugin_content::inject_for_page(
                        webview.app_handle().clone(),
                        webview.label().to_string(),
                        tab_id.to_string(),
                        payload.url().to_string(),
                    );
                }
            }
            if matches!(payload.url().scheme(), "http" | "https" | "file") {
                if let Some(tab_id) = webview.label().strip_prefix("adl-browser-view-") {
                    let _ = webview.app_handle().emit(
                        "digital-life://browser-page-ready",
                        serde_json::json!({ "tabId": tab_id }),
                    );
                }
            }
            let app = webview.app_handle().clone();
            let wv_label = webview.label().to_string();
            // Use std::thread instead of tokio::spawn because on_page_load runs
            // outside the tokio runtime context. The thread exits within ~600ms
            // (3 retries × 200ms sleep), so OS thread churn is negligible.
            std::thread::spawn(move || {
                for attempt in 1..=3 {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    if let Some(wv) = app.get_webview(&wv_label) {
                        match wv.eval(BROWSER_TITLE_SCRIPT) {
                            Ok(()) => tracing::info!("browser on_page_load: eval ok"),
                            Err(e) => tracing::error!("browser on_page_load: eval failed: {e}"),
                        }
                        return;
                    } else {
                        tracing::warn!(
                            "browser on_page_load: webview not found (attempt {}/3)",
                            attempt
                        );
                    }
                }
            });
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_get_info,
            commands::app::app_get_health,
            commands::app::app_get_diagnostics,
            commands::app::app_update_preferences,
            commands::app::write_debug_logs,
            commands::app::write_debug_logs_to_project,
            commands::app::write_perf_telemetry,
            commands::app::app_get_server_info,
            commands::update::app_update_check,
            commands::update::app_update_download,
            commands::update::app_update_install,
            commands::workspace::workspace_pick_directory,
            commands::file_save::app_save_file,
            commands::platform::workspace_reveal_in_file_manager,
            commands::platform::workspace_open_in_default_app,
            commands::media_session::media_session_update,
            commands::plugin_content::plugin_inject_content,
            commands::plugin_content::plugin_toggle_activation,
            commands::plugin_content::plugin_push_config,
            commands::plugin_content::plugin_active_for_tab,
            commands::plugin_docs::plugin_local_spec_doc,
            commands::media_session::media_session_clear,
            commands::default_browser::default_browser_get_status,
            commands::default_browser::default_browser_open_settings,
            commands::default_browser::external_open_take_pending,
            commands::default_browser::window_open_external_url,
            commands::browser::browser_create_for_tab,
            commands::browser::browser_activate_tab,
            commands::browser::browser_destroy_tab,
            commands::browser::browser_navigate_tab,
            commands::browser::browser_set_tab_bounds,
            commands::browser::browser_go_back_tab,
            commands::browser::browser_go_forward_tab,
            commands::browser::browser_can_go_back_tab,
            commands::browser::browser_can_go_forward_tab,
            commands::browser::browser_reload_tab,
            commands::browser::browser_hard_reload_tab,
            commands::browser::browser_open_devtools,
            commands::browser::browser_mute_tab,
            commands::browser::browser_media_control_tab,
            commands::browser::browser_set_color_scheme,
            commands::browser::browser_set_agent_intercept,
            commands::browser::browser_set_zoom,
            commands::browser::browser_clear_cookies,
            commands::browser::browser_clear_site_cookies,
            commands::browser::browser_clear_cache,
            commands::browser::browser_clear_site_cache,
            commands::browser::browser_site_meta_get_all,
            commands::browser::browser_site_meta_clear,
            commands::browser::browser_site_meta_upsert,
            commands::browser::browser_site_meta_remove,
            commands::browser::browser_page_meta_get,
            commands::browser::browser_page_meta_report,
            commands::browser::browser_page_meta_refresh,
            commands::browser::browser_page_meta_warmup,
            commands::browser::browser_page_meta_fetch_http,
            commands::browser::browser_page_meta_get_silent,
            commands::browser::browser_memory_pressure,
            commands::divider_strip::divider_strip_show,
            commands::divider_strip::divider_strip_set_bounds,
            commands::divider_strip::divider_strip_hide,
            commands::divider_strip::divider_strip_drag,
            commands::reserved::acp_get_status,
            commands::reserved::acp_get_config,
            commands::reserved::http_api_get_status,
            commands::reserved::http_api_get_config,
            commands::reserved::codemode_execute,
            commands::reserved::codemode_get_config,
            commands::download_commands::download_list,
            commands::download_commands::download_get_settings,
            commands::download_commands::download_update_settings,
            commands::download_commands::download_change_default_path,
            commands::download_commands::download_clear_history,
            commands::download_commands::download_delete_file_and_record,
            commands::download_commands::download_remove_record,
            commands::download_commands::download_resolve_conflict_path,
            commands::download_commands::download_check_disk_space,
            commands::download_commands::download_file_states,
            commands::download_commands::download_get_default_path,
            commands::download_commands::download_open_default_folder,
            commands::download_commands::download_open_file,
            commands::download_commands::download_show_in_folder,
            commands::download_commands::download_pause,
            commands::download_commands::download_resume,
            commands::download_commands::download_cancel,
            commands::download_commands::download_redownload,
            commands::download_commands::download_prepare_redownload,
            commands::platform::workspace_open_in_file_manager,
            commands::platform::platform_open_path,
            commands::port_scan::browser_scan_ports,
            commands::port_scan::browser_get_port_details,
            commands::background_asset::browser_pick_background_file,
            commands::background_asset::browser_import_background_file,
            commands::background_asset::browser_prune_background_assets,
            commands::background_asset::browser_take_pending_drop,
            commands::storage::storage_get_status,
            commands::storage::storage_scan_foreign_cmd,
            commands::storage::storage_preflight_cmd,
            commands::storage::storage_set_paths,
            commands::storage::storage_cancel_pending,
            commands::storage::storage_tree_cache_stats,
            commands::storage::storage_tree_cache_options,
            commands::storage::storage_tree_cache_clear,
            commands::storage::app_restart,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            // 最大化/还原会改变圆角偏好：尺寸变化后按当前状态重新应用。
            if let tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::Resized(_),
                ..
            } = &event
            {
                if label == "main" {
                    if let Some(window) = app_handle.get_window(label) {
                        window_shape::apply(&window);
                    }
                }
            }
            // 窗口级文件拖放：Rust 侧先记下落点并由前端轮询消费，
            // 避免覆盖层收不到 `tauri://drag-drop` 时拖拽完全失效。
            if let tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::DragDrop(drag),
                ..
            } = &event
            {
                if label == "main" {
                    match drag {
                        tauri::DragDropEvent::Enter { paths, .. } => {
                            let paths: Vec<String> = paths
                                .iter()
                                .map(|path| path.to_string_lossy().into_owned())
                                .collect();
                            tracing::info!(count = paths.len(), "[ADL-DROP] enter");
                            let _ = app_handle.emit(
                                "adl:file-drop",
                                serde_json::json!({ "type": "enter", "paths": paths }),
                            );
                        },
                        tauri::DragDropEvent::Drop { paths, .. } => {
                            let paths: Vec<String> = paths
                                .iter()
                                .map(|path| path.to_string_lossy().into_owned())
                                .collect();
                            crate::file_drop::record_drop(&paths);
                            tracing::info!(count = paths.len(), "[ADL-DROP] drop");
                            let _ = app_handle.emit(
                                "adl:file-drop",
                                serde_json::json!({ "type": "drop", "paths": paths }),
                            );
                        },
                        tauri::DragDropEvent::Leave => {
                            let _ = app_handle
                                .emit("adl:file-drop", serde_json::json!({ "type": "leave" }));
                        },
                        _ => {},
                    }
                }
            }
            // Explicit graceful cleanup: Job object handles hard kills; this
            // covers normal window close paths that may not drop managed state
            // before the process exits (users reported sidecar residue).
            if matches!(event, tauri::RunEvent::Exit | tauri::RunEvent::ExitRequested { .. }) {
                if let Some(state) = app_handle.try_state::<state::AppState>() {
                    tracing::info!("[adl-shell] app exit; terminating adl-server");
                    state.ad_server.terminate();
                }
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn release_debug_port_requires_the_explicit_opt_in() {
        // 发布构建只认「同时设置允许变量 + 端口」的组合；默认关闭，
        // 避免普通用户的环境变量意外打开调试端口。
        assert!(!super::release_debug_allowed(None));
        assert!(!super::release_debug_allowed(Some("0")));
        assert!(!super::release_debug_allowed(Some("true")));
        assert!(super::release_debug_allowed(Some("1")));
        assert!(super::release_debug_allowed(Some(" 1 ")));
    }

    #[test]
    fn browser_title_eval_skips_non_http_documents() {
        // wry's IPC handler parses the message source URL; file:// paths with
        // non-ASCII characters abort the app. The title backfill script must not
        // post from those documents.
        assert!(super::BROWSER_TITLE_SCRIPT.contains("location.protocol !== 'http:'"));
        assert!(super::BROWSER_TITLE_SCRIPT.contains("location.protocol !== 'https:'"));
        assert!(super::BROWSER_TITLE_SCRIPT.contains("{ return; }"));
    }

    /// 崩溃修复的实际落点是 vendored wry 运行时：浏览器/静默 WebView 不注册
    /// wry IPC handler（`file://` 中文路径的 source URI 会让 wry IPC 解析 panic，
    /// 拖垮整个应用）。fork 内没有测试、重新 vendor 也可能丢掉补丁，所以在非
    /// vendored crate 里对源码文件做断言，让门禁先变红。
    #[test]
    fn vendored_wry_runtime_skips_ipc_for_untrusted_browser_webviews() {
        let runtime = include_str!("../../crates/tauri-runtime-wry-patched/src/lib.rs");
        assert!(
            runtime.contains("if !is_untrusted_browser_webview(&label)"),
            "vendored wry runtime lost the IPC skip call site"
        );
        assert!(runtime.contains("\"adl-browser-view-\""));
        assert!(runtime.contains("\"adl-silent-view-\""));
        // The source assertion is only meaningful while the patch route still
        // points at this directory: removing [patch.crates-io] would silently
        // switch back to the upstream crate while leaving the directory behind.
        let workspace_manifest = include_str!("../../Cargo.toml");
        assert!(
            workspace_manifest
                .contains("tauri-runtime-wry = { path = \"crates/tauri-runtime-wry-patched\" }"),
            "workspace no longer patches tauri-runtime-wry to the vendored fork"
        );
    }

    /// `generate_handler!` 里注册的每条命令都必须在
    /// `permissions/digital-life.toml` 的 `commands.allow` 白名单中登记。
    ///
    /// Tauri v2 在 invoke 层做能力校验：漏登记的命令会被直接拒绝，前端只会看到
    /// 一个没有原因的 `INVOKE_ERROR`（开发期表现为"点了没反应"）。白名单是手工维护的，
    /// 新增命令极易漏登（`app_save_file` 就这样漏过一次），故在此做机器校验。
    #[test]
    fn every_registered_command_is_allowlisted() {
        let main_src = include_str!("main.rs");
        let permissions = include_str!("../permissions/digital-life.toml");

        let handler = main_src
            .split_once("generate_handler![")
            .and_then(|(_, rest)| rest.split_once("])"))
            .map(|(body, _)| body)
            .expect("generate_handler! block not found in main.rs");
        let allowlist = permissions
            .split_once("commands.allow = [")
            .and_then(|(_, rest)| rest.split_once(']'))
            .map(|(body, _)| body)
            .expect("commands.allow list not found in digital-life.toml");

        let missing: Vec<&str> = handler
            .split(',')
            .filter_map(|entry| entry.trim().rsplit("::").next())
            .filter(|name| !name.is_empty())
            .filter(|name| !allowlist.contains(&format!("\"{name}\"")))
            .collect();

        assert!(
            missing.is_empty(),
            "commands registered in generate_handler! but missing from \
             permissions/digital-life.toml commands.allow (Tauri will reject them \
             at invoke time with a bare INVOKE_ERROR): {missing:?}"
        );
    }
}
