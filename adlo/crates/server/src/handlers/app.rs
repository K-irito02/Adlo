//! App / preferences domain HTTP handlers — the browser-mode mirror of the shell's
//! `app_get_info` / `app_update_preferences` Tauri commands.
//!
//! Why this domain exists on ad-server: the browser (preview) surface has no Tauri
//! invoke, so `AppBridge.getInfo` / `AppBridge.updatePreferences` previously
//! resolved to `httpBridge` `NOT_SUPPORTED` stubs — which left `appInfo` undefined
//! and made the settings panel render nothing. `config.json` is the single source
//! of truth for these preferences on both surfaces, so the server reads/writes the
//! same file the shell does.
//!
//! Recipe (rust-server-handler-recipe-pattern): `State` extraction → body parse →
//! blocking I/O in `spawn_blocking` → [`crate::ipc::to_response`].

use crate::ServerState;
use crate::ipc;
use adl_errors::AppError;
use adl_kernel::events::AppEvent;
use adl_types::types::config::{AppPreferencePatch, RuntimeInfo, RuntimeShell};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use std::sync::Mutex as StdMutex;

/// 串行化 config.json 的 read-modify-write（同进程并发请求时避免丢更新）。
///
/// 已知限制（Phase 4 F11）：此锁仅进程内有效。桌面 `app_update_preferences`
/// （壳落盘）与浏览器 `/app/preferences`（server 落盘）仍可跨进程并发写同一文件
/// → read-modify-write 交叉 → last-writer-wins 丢字段。触发需双端同时操作，
/// 概率低；`/app/log-settings` 不落盘已消除桌面 UI 路径的竞写。根治需文件锁
/// 或落盘真源收敛到单一进程（架构决策，本次不做）。
static CONFIG_WRITE_LOCK: StdMutex<()> = StdMutex::new(());

/// 落盘失败后的运行期回滚（best-effort，忽略回滚错误，仅告警）。
/// `ctx` 标记触发来源（persist/join），便于日志区分。
/// 仅恢复本次实际应用的字段（`rollback_for`；空变更直接跳过，无误导性自证行）。
fn rollback_runtime(
    log_manager: &adl_logging::LogManager,
    previous: &Option<adl_logging::config::LogConfig>,
    applied: &adl_logging::LogSettingsChange,
    ctx: &str,
) {
    if let Some(previous) = previous {
        let rollback = adl_logging::LogSettingsChange::rollback_for(applied, previous);
        if rollback.is_empty() {
            return;
        }
        if let Err(e) = log_manager.apply_change(&rollback) {
            tracing::warn!(ctx, error = %e, "persist failed and runtime rollback failed");
        }
    }
}

/// GET `/app/info` — 当前 `AppInfo`（config + 活动工作区）。
pub async fn get_info(State(state): State<ServerState>, headers: HeaderMap) -> impl IntoResponse {
    let result = (|| -> Result<serde_json::Value, AppError> {
        let config = state
            .config
            .read()
            .map_err(|_| AppError::Internal("config lock poisoned".into()))?
            .clone();
        let workspace = state
            .current_workspace
            .read()
            .map_err(|_| AppError::Internal("workspace lock poisoned".into()))?
            .clone();
        Ok(serde_json::to_value(adl_kernel::app_info::build(
            &config,
            workspace,
            browser_runtime_info(&headers, state.log_manager.log_dir()),
        ))?)
    })();
    ipc::to_response(result)
}

/// 浏览器形态的运行时信息：ad-server 不跑在 Tauri 里，只能从调用方
/// User-Agent 取渲染引擎版本；取不到时留 `None`，由界面显示「未知」。
fn browser_runtime_info(headers: &HeaderMap, log_dir: &std::path::Path) -> RuntimeInfo {
    let ua = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    RuntimeInfo {
        shell: RuntimeShell::Browser,
        tauri_version: None,
        webview_version: engine_version_from_user_agent(ua),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        log_dir: log_dir.to_string_lossy().into_owned(),
        perf_telemetry_enabled: adl_logging::perf_telemetry::requested(),
    }
}

/// 从 User-Agent 提取引擎版本：Edge/WebView2(`Edg/`) → Opera(`OPR/`) →
/// Firefox → Chrome → Safari(`Version/`)。只取版本号本体（`141.0.x` 形态）。
fn engine_version_from_user_agent(ua: &str) -> Option<String> {
    for token in ["Edg/", "OPR/", "Firefox/", "Chrome/"] {
        if let Some(version) = version_after(ua, token) {
            return Some(version);
        }
    }
    version_after(ua, "Version/")
}

fn version_after(ua: &str, token: &str) -> Option<String> {
    let rest = &ua[ua.find(token)? + token.len()..];
    let version: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    if version.is_empty() { None } else { Some(version) }
}

/// POST `/app/preferences` — 应用偏好补丁：日志字段先运行时生效，再把 config.json
/// 落盘并广播 `ConfigChanged`，最后返回更新后的 `AppInfo` + 被会话覆盖锁定的字段。
///
/// 顺序语义（all-or-nothing 未声明即默认整补丁语义）：日志字段先行校验，失败则
/// 整个补丁被拒绝（含无关字段）；落盘失败时 best-effort 回滚已应用的运行期变更。
pub async fn update_preferences(
    State(state): State<ServerState>,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let patch: AppPreferencePatch = match ipc::json_body(body).await {
        Ok(p) => p,
        Err((status, message)) => {
            return (
                status,
                axum::Json(serde_json::json!({
                    "ok": false,
                    "error": { "code": "INVALID_INPUT", "message": message },
                })),
            );
        },
    };

    // 会话覆盖锁定见 `adl_logging::{lock_out_session_overrides,
    // session_locked_field_names}`（双端单一真源，Phase 4 D5）。
    let locked_fields = adl_logging::session_locked_field_names(&patch, &state.log_overrides);
    let change = adl_logging::lock_out_session_overrides(
        &adl_logging::LogSettingsChange::from_patch(&patch),
        &state.log_overrides,
    );
    // 回滚锚点：落盘失败时把运行期恢复到补丁前的值（best-effort）。
    // apply_change 失败仅 poison 可触发（锁损坏即进程状态不可信），不回滚。
    let previous_log_config = state.log_manager.config().ok();
    let log_manager = state.log_manager.clone();

    let config_dir = state.storage.paths().config_dir.clone();
    let config_arc = state.config.clone();
    let overrides = state.log_overrides;
    let runtime = browser_runtime_info(&headers, state.log_manager.log_dir());
    let spawned = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, AppError> {
        let _guard = CONFIG_WRITE_LOCK
            .lock()
            .map_err(|_| AppError::Internal("config write lock poisoned".into()))?;
        // 运行期应用移入锁内（Closing N1）：与"内存改写→落盘"同序，
        // 并发请求不再出现"运行期 A→B、落盘 B→A"的错序分歧。
        // apply_change 内的 warn 日志在 blocking 线程打是安全的。
        if let Err(e) = log_manager.apply_change(&change) {
            return Err(AppError::Internal(format!("failed to apply log settings: {e}")));
        }
        let mut config = config_arc
            .read()
            .map_err(|_| AppError::Internal("config lock poisoned".into()))?
            .clone();
        config.apply_patch(&patch);
        // 落盘前剥离会话覆盖泄漏（Closing M1）：被锁且补丁未提供的字段恢复磁盘值。
        let disk = adl_kernel::config::load_from(&config_dir).unwrap_or_default();
        let to_save =
            adl_kernel::config::resolve_persisted_config(&config, &patch, &overrides, &disk);
        adl_kernel::config::save_to(&config_dir, &to_save)?;
        *config_arc.write().map_err(|_| AppError::Internal("config lock poisoned".into()))? =
            config.clone();
        // workspace 快照与 config 同一次锁内读取：避免与并发的
        // `/workspace/open` 竞争导致响应中的 currentWorkspace 过期（Phase 4 F5）。
        // （current_workspace 另有独立 RwLock；此处读到的值至多略旧，
        // 下次 get_info 自愈，故不引入跨锁排序。）
        let workspace = state.current_workspace.read().ok().and_then(|w| w.clone());
        let info = adl_kernel::app_info::build(&config, workspace, runtime);
        let result = adl_types::types::config::UpdatePreferencesResult {
            info,
            session_locked_fields: locked_fields,
        };
        serde_json::to_value(&result).map_err(AppError::from)
    })
    .await;

    let value = match spawned {
        Ok(inner) => inner,
        Err(e) => {
            // Join 失败意味着落盘状态未知而运行期已变 —— 同样回滚运行期
            // （Phase 4 R2；概率极低：需闭包 panic/取消）。
            rollback_runtime(&state.log_manager, &previous_log_config, &change, "join");
            return ipc::to_response(Err(AppError::Internal(format!(
                "spawn_blocking failed: {e}"
            ))));
        },
    };
    // spawn 链上任何失败（落盘/锁/序列化）→ 回滚运行期，避免"运行期新 +
    // 磁盘旧"的三方漂移（Phase 4 F2；"凡非成功值即回滚"，不再用字符串判别）。
    if value.is_err() {
        rollback_runtime(&state.log_manager, &previous_log_config, &change, "persist");
        return ipc::to_response(value.map(|_| serde_json::json!(null)));
    }
    state.event_bus.emit(AppEvent::ConfigChanged);
    ipc::to_response(value)
}

/// POST `/app/log-settings` — **仅运行时**应用日志设置（不触碰 `config.json`）。
///
/// 桌面壳在 UI 改设置后用它把日志字段推给 adl-server 子进程（该进程只在启动时读
/// `config.json`，运行中不跟随）。刻意**不落盘**：`config.json` 的写入真源是调用方
/// （壳），若此处再落盘会用 server 的旧内存快照覆盖调用方刚写的其它字段。
/// 全锁定时返回裸 `null` 成功体（不做可区分体）：壳从同一份 env 继承了同样的
/// overrides，能自行算出锁定集并提示用户，无需 server 回传（Phase 4 F3 结论）。
pub async fn apply_log_settings(
    State(state): State<ServerState>,
    body: Bytes,
) -> impl IntoResponse {
    let patch: AppPreferencePatch = match ipc::json_body(body).await {
        Ok(p) => p,
        Err((status, message)) => {
            return (
                status,
                axum::Json(serde_json::json!({
                    "ok": false,
                    "error": { "code": "INVALID_INPUT", "message": message },
                })),
            );
        },
    };

    let change = adl_logging::lock_out_session_overrides(
        &adl_logging::LogSettingsChange::from_patch(&patch),
        &state.log_overrides,
    );
    // 非日志字段被静默忽略：打一条 warn 避免调用方误以为整补丁生效
    // （Phase 4 F4；不直接 400 —— 壳的最小体 + 未来扩展不应被误伤）。
    if patch.language.is_some()
        || patch.theme_mode.is_some()
        || patch.keybinds.is_some()
        || patch.fonts.is_some()
        || patch.max_concurrent_workspaces.is_some()
        || patch.workspace_priority_ids.is_some()
        || patch.workspace_deferred_ids.is_some()
        || patch.workspace_natural_order.is_some()
        || patch.browser_inactive_tab_suspend_ms.is_some()
    {
        tracing::warn!("/app/log-settings ignores non-log fields (runtime-only endpoint)");
    }
    if change.is_empty() {
        return ipc::to_response(Ok(serde_json::json!(null)));
    }
    if let Err(e) = state.log_manager.apply_change(&change) {
        return ipc::to_response(Err(AppError::Internal(format!(
            "failed to apply log settings: {e}"
        ))));
    }
    ipc::to_response(Ok(serde_json::json!(null)))
}

/// POST `/app/host-env` — **仅运行时**同步宿主语言 / 主题（不触碰 `config.json`）。
///
/// 桌面壳改语言 / 主题时，落盘由壳完成；adl-server 只在启动时读 `config.json`，
/// 内存里的 `state.config.language` / `theme_mode` 会停在启动值。插件内容脚本注入
/// （`/plugin/content-scripts`）读的正是这份内存值，不同步就会「切了语言要重启才生效」
/// 且与浏览器模式（走 `/app/preferences` 就地更新）行为不一致。
///
/// 与 `/app/log-settings` 同一条思路：只改运行期、不落盘 —— 桌面壳负责落盘，
/// 此处若再写盘会用 server 的旧内存快照覆盖壳刚写的其它字段。
pub async fn sync_host_env(State(state): State<ServerState>, body: Bytes) -> impl IntoResponse {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct HostEnvBody {
        language: Option<String>,
        theme_mode: Option<adl_types::types::ThemeMode>,
    }

    let parsed: HostEnvBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((status, message)) => {
            return (
                status,
                axum::Json(serde_json::json!({
                    "ok": false,
                    "error": { "code": "INVALID_INPUT", "message": message },
                })),
            );
        },
    };
    if parsed.language.is_none() && parsed.theme_mode.is_none() {
        return ipc::to_response(Ok(serde_json::json!(null)));
    }
    let mut config = match state.config.write() {
        Ok(config) => config,
        Err(_) => {
            return ipc::to_response(Err(AppError::Internal("config lock poisoned".into())));
        },
    };
    if let Some(language) = parsed.language {
        config.language = language;
    }
    if let Some(theme_mode) = parsed.theme_mode {
        config.theme_mode = theme_mode;
    }
    drop(config);
    ipc::to_response(Ok(serde_json::json!(null)))
}

#[cfg(test)]
mod tests {
    use super::engine_version_from_user_agent;
    #[test]
    fn extracts_edge_version_from_webview2_user_agent() {
        let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                  (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36 Edg/141.0.3537.99";
        assert_eq!(engine_version_from_user_agent(ua), Some("141.0.3537.99".into()));
    }

    #[test]
    fn extracts_chrome_version_when_no_edge_token() {
        let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                  (KHTML, like Gecko) Chrome/140.0.7339.82 Safari/537.36";
        assert_eq!(engine_version_from_user_agent(ua), Some("140.0.7339.82".into()));
    }

    #[test]
    fn falls_back_to_safari_version_token() {
        let ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
                  (KHTML, like Gecko) Version/18.3 Safari/605.1.15";
        assert_eq!(engine_version_from_user_agent(ua), Some("18.3".into()));
    }

    #[test]
    fn missing_user_agent_yields_none_instead_of_guessing() {
        assert_eq!(engine_version_from_user_agent(""), None);
        assert_eq!(engine_version_from_user_agent("curl/8.0"), None);
    }
}
