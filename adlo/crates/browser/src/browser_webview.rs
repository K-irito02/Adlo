use adl_errors::AppError;
use adl_types::{AgentSiteOverride, AgentSiteRule};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::browser_pool::BrowserPool;
use crate::download_manager::DownloadManager;
use crate::page_meta_service::PageMetaService;
use crate::site_meta_cache::SiteMetaCacheStore;
use crate::webview_handle::{Bounds, CleanupDone, WebView2EventBridge, WebViewHandle};
use crate::webview2_background::normalize_color_scheme;

pub const BROWSER_WEBVIEW_LABEL: &str = "adl-browser-view";

pub fn webview_label(tab_id: &str) -> String {
    format!("adl-browser-view-{tab_id}")
}

#[cfg(windows)]
pub fn setup_webview2_handlers(
    core: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    tab_id: &str,
    label: &str,
    host: &str,
    bridge: &Arc<dyn WebView2EventBridge>,
    download_manager: &DownloadManager,
    is_silent: bool,
) {
    if let Err(e) = crate::webview2_message::setup_webview2_messaging(core, tab_id, bridge) {
        tracing::warn!(tab_id = tab_id, error = %e, "webview2 messaging setup failed");
    }
    if let Err(e) = crate::webview2_message::setup_document_title_handler(core, tab_id, bridge) {
        tracing::warn!(tab_id = tab_id, error = %e, "document title handler setup failed");
    }
    if let Err(e) = crate::webview2_message::setup_favicon_changed_handler(core, tab_id, bridge) {
        tracing::warn!(tab_id = tab_id, error = %e, "favicon changed handler setup failed");
    }
    if let Err(e) =
        crate::webview2_message::setup_history_changed_handler(core, tab_id, label, bridge)
    {
        tracing::warn!(tab_id = tab_id, error = %e, "history changed handler setup failed");
    }
    // Diagnostic-only challenge probe (debug builds / ADL_CHALLENGE_PROBE).
    // Read-only; no persistent injection; no UI.
    if let Err(e) =
        crate::webview2_challenge::setup_challenge_probe_handler(core, tab_id, host, label)
    {
        tracing::warn!(tab_id = tab_id, error = %e, "challenge probe handler setup failed");
    }
    if let Err(e) = crate::webview2_audio::setup_audio_changed_handler(core, tab_id, bridge) {
        tracing::warn!(tab_id = tab_id, error = %e, "audio handler setup failed");
    }
    // Capture the native WebView2 download operation so pause/resume/cancel can
    // actually control the engine instead of only flipping a DB flag.
    if let Err(e) = crate::webview2_download::setup_download_operation_capture(
        core,
        download_manager,
        is_silent,
    ) {
        tracing::warn!(tab_id = tab_id, error = %e, "download operation capture setup failed");
    }
}

#[cfg(not(windows))]
pub fn setup_webview2_handlers(
    _tab_id: &str,
    _label: &str,
    _host: &str,
    _download_manager: &DownloadManager,
    _is_silent: bool,
) {
}

pub struct BrowserManager {
    pool: BrowserPool,
    handles: Mutex<HashMap<String, Arc<dyn WebViewHandle>>>,
    current_color_scheme: Mutex<String>,
    /// 后端主题是否已被前端显式同步过（`set_color_scheme_for_all` 调用即置位）。
    /// 启动窗口内该标志为 false，此时 `current_color_scheme` 只是 `new()` 的硬编码
    /// 默认值（dark），不得作为主题真相；调用方应使用 `current_color_scheme_or`
    /// 并以后端传入的创建时刻值做 fallback（事项 10）。
    theme_initialized: AtomicBool,
    site_meta_cache: Arc<SiteMetaCacheStore>,
    page_meta_service: Arc<PageMetaService>,
}

impl BrowserManager {
    pub fn new(store: Arc<SiteMetaCacheStore>) -> Self {
        Self {
            pool: BrowserPool::new(),
            handles: Mutex::new(HashMap::new()),
            current_color_scheme: Mutex::new("dark".to_string()),
            theme_initialized: AtomicBool::new(false),
            site_meta_cache: store.clone(),
            page_meta_service: Arc::new(PageMetaService::new(store)),
        }
    }

    pub fn site_meta_cache(&self) -> &Arc<SiteMetaCacheStore> {
        &self.site_meta_cache
    }

    pub fn page_meta_service(&self) -> &Arc<PageMetaService> {
        &self.page_meta_service
    }

    #[cfg(test)]
    pub fn set_site_meta_cache(&mut self, store: Arc<SiteMetaCacheStore>) {
        // 必须同时重建 page_meta_service，否则 service 仍指向旧 store，
        // 后续 get/report/preload 读写全部落到旧库（②）。
        self.site_meta_cache = store.clone();
        self.page_meta_service = Arc::new(PageMetaService::new(store));
    }

    pub fn current_color_scheme(&self) -> String {
        // 警告：启动窗口内可能返回 new() 硬编码默认值（dark）。可见创建路径必须用
        // current_color_scheme_or；直接读本方法仅允许确知已同步后或接受默认值的场景。
        self.current_color_scheme
            .lock()
            .unwrap_or_else(|e| {
                tracing::warn!("current_color_scheme mutex was poisoned, recovering");
                e.into_inner()
            })
            .clone()
    }

    /// 主题真相（含启动窗口修正）：后端已被显式同步过则用后端最新值，否则用
    /// 调用方传入的创建时刻值（前端 localStorage 解析，重启恢复时正确）。
    /// 初始化后以后端值为准（与创建-闭包竞态处理一致：以最后一次显式同步的值
    /// 为准；在途的主题切换在下一次同步生效）。
    pub fn current_color_scheme_or(&self, fallback: &str) -> String {
        if self.theme_initialized.load(Ordering::Acquire) {
            self.current_color_scheme()
        } else {
            fallback.to_string()
        }
    }

    /// 后端主题是否已被前端显式同步过（供调用方在没有可用 fallback 时诚实降级）。
    pub fn is_theme_initialized(&self) -> bool {
        self.theme_initialized.load(Ordering::Acquire)
    }

    /// 锁定 handles 表并克隆目标 tab 的 handle；缺 tab 时返回 `Ok(None)`。
    ///
    /// 与 `with_handle` 的区别：缺 handle **不视为错误** —— `activate_tab` /
    /// `can_go_*_tab` / `set_color_scheme_for_all` 的契约是「WebView 尚未创建时
    /// 保持 Ok（前端会重试/禁用按钮）」，而非报错。
    fn try_handle(&self, tab_id: &str) -> Result<Option<Arc<dyn WebViewHandle>>, AppError> {
        let guard = self
            .handles
            .lock()
            .map_err(|e| AppError::Internal(format!("handles lock poisoned: {e}")))?;
        Ok(guard.get(tab_id).cloned())
    }

    fn with_handle<F, R>(&self, tab_id: &str, f: F) -> Result<R, AppError>
    where
        F: FnOnce(&Arc<dyn WebViewHandle>) -> Result<R, AppError>,
    {
        let handle = self
            .try_handle(tab_id)?
            .ok_or_else(|| AppError::Internal(format!("webview for tab {tab_id} not found")))?;
        f(&handle)
    }

    pub fn create_for_tab(
        &self,
        handle: Arc<dyn WebViewHandle>,
        tab_id: &str,
    ) -> Result<Option<String>, AppError> {
        let evicted = self.pool.register(tab_id.to_string());

        // 锁中毒必须报错而非静默跳过：原生 WebView 已创建但 manager 无记录时，
        // 后续 activate_tab 会 no-op、tab 永久不可见且无任何日志。
        let mut handles = self
            .handles
            .lock()
            .map_err(|e| AppError::Internal(format!("handles lock poisoned: {e}")))?;
        let key = tab_id.to_string();
        if let Some(old) = handles.insert(key, handle) {
            // R-M2：同 tab 已存在旧 handle（重复创建覆盖）时先 close 旧 WebView，
            // 复用 destroy_tab 的 close 语义，防止旧原生资源泄漏。
            let _ = old.close();
        }

        tracing::info!(tab_id = tab_id, "browser webview registered for tab");
        Ok(evicted)
    }

    /// 确保目标 tab 的原生表面处于显示态。
    ///
    /// **只作用于目标 tab**：中心与右侧面板是两个独立宿主，共享同一个 WebView 池。
    /// 历史上这里会先 `touch` 再遍历整个池并隐藏除激活者外的全部 tab —— 那是单宿主
    /// 时代的语义（当时同一时刻只允许一个浏览器 WebView 可见），引入第二宿主后会让
    /// "面板激活自己的标签"顺手隐藏中心正在显示的 WebView，且中心生命周期不会重跑、
    /// 无法自愈。各宿主隐藏自己不再显示的 tab 由前端按 bounds 移出画面负责。
    pub fn activate_tab(&self, tab_id: &str) -> Result<(), AppError> {
        // WebView 尚未创建（前端先 create 后 activate，正常路径下必存在）时保持 Ok：
        // 与旧实现一致 —— 缺 handle 不视为错误，前端会继续走 bounds 同步。
        if let Some(handle) = self.try_handle(tab_id)? {
            handle.show()?;
        }

        Ok(())
    }

    pub fn destroy_tab(&self, tab_id: &str) -> Result<(), AppError> {
        self.pool.remove(tab_id);

        crate::webview2_audio::cleanup_audio_handler(tab_id);
        crate::browser_events::cleanup_history_dedup(tab_id);

        let mut handles = self
            .handles
            .lock()
            .map_err(|e| AppError::Internal(format!("handles lock poisoned: {e}")))?;
        if let Some(handle) = handles.remove(tab_id) {
            let _ = handle.close();
        }

        tracing::info!(tab_id = tab_id, "browser webview destroyed for tab");
        Ok(())
    }

    pub fn navigate_tab(&self, tab_id: &str, url: &str) -> Result<(), AppError> {
        self.with_handle(tab_id, |handle| {
            handle.navigate(url)?;
            tracing::debug!(
                tab_id = tab_id,
                url = url,
                "BrowserManager::navigate_tab: navigate() succeeded"
            );
            Ok(())
        })
    }

    pub fn set_tab_bounds(&self, tab_id: &str, bounds: Bounds) -> Result<(), AppError> {
        self.with_handle(tab_id, |handle| {
            handle.set_bounds(bounds)?;
            Ok(())
        })
    }

    pub fn go_back_tab(&self, tab_id: &str) -> Result<bool, AppError> {
        self.with_handle(tab_id, |handle| handle.go_back())
    }
    pub fn go_forward_tab(&self, tab_id: &str) -> Result<bool, AppError> {
        self.with_handle(tab_id, |handle| handle.go_forward())
    }

    /// Whether the tab's WebView has a previous history entry to go back to.
    /// Returns `Ok(false)` when the WebView is not registered yet (tab exists but
    /// webview still being created) instead of an error — the frontend keeps the
    /// button disabled and re-queries after the webview is ready.
    pub fn can_go_back_tab(&self, tab_id: &str) -> Result<bool, AppError> {
        match self.try_handle(tab_id)? {
            Some(handle) => handle.can_go_back(),
            None => Ok(false),
        }
    }

    /// Whether the tab's WebView has a forward history entry to go forward to.
    pub fn can_go_forward_tab(&self, tab_id: &str) -> Result<bool, AppError> {
        match self.try_handle(tab_id)? {
            Some(handle) => handle.can_go_forward(),
            None => Ok(false),
        }
    }

    pub fn reload_tab(&self, tab_id: &str) -> Result<(), AppError> {
        tracing::info!(tab_id, "reload_tab");
        self.with_handle(tab_id, |handle| {
            handle.eval_js("location.reload()")?;
            tracing::info!(tab_id, "reload_tab ok");
            Ok(())
        })
    }

    /// 「强制刷新」：尽力忽略 HTTP 缓存重新加载该标签页（失败时按平台约定退化）。
    ///
    /// 与 `reload_tab`（软刷新）区分开：菜单 hint 写的是「忽略本地缓存重新请求」，
    /// 由平台侧的 `Page.reload{ignoreCache}` 兑现。
    pub fn hard_reload_tab(&self, tab_id: &str) -> Result<(), AppError> {
        tracing::info!(tab_id, "hard_reload_tab");
        Self::require_handle(self.try_handle(tab_id)?, tab_id)?.hard_reload()
    }

    /// 为指定标签页打开它自己的 DevTools 窗口。
    ///
    /// 必须按 tab 定位：中心与右侧面板共用同一个 WebView 池，标签页 WebView 的
    /// label 是 `adl-browser-view-{tab_id}`；由调用方（应用壳）直接 toggle 只会
    /// 调试到应用壳自身。
    pub fn open_devtools_for_tab(&self, tab_id: &str) -> Result<(), AppError> {
        tracing::info!(tab_id, "open_devtools_for_tab");
        Self::require_handle(self.try_handle(tab_id)?, tab_id)?.open_devtools()
    }

    /// 清除指定标签页**当前站点**的 Cookie（站点级），完成后由平台层重载该标签。
    ///
    /// `done` 是完成回执：cookie 枚举、逐条删除与重载都在异步回调里，命令层必须
    /// 拿到结果才能决定是否对用户报成功。
    pub fn clear_site_cookies_for_tab(
        &self,
        tab_id: &str,
        done: CleanupDone,
    ) -> Result<(), AppError> {
        tracing::info!(tab_id, "clear_site_cookies_for_tab");
        Self::require_handle(self.try_handle(tab_id)?, tab_id)?.clear_site_cookies(done)
    }

    /// 本轮新增的 DevTools / 强制刷新 / 清理动作共用：标签仍停在 iframe 渲染
    /// （未入池 / 静默预热 / 尚未创建）时返回 `NotFound`，好让上层把“还没准备好”
    /// 与真正的内部错误区分开。其它历史动作仍走 `with_handle`（返回 `Internal`）。
    fn require_handle(
        handle: Option<Arc<dyn WebViewHandle>>,
        tab_id: &str,
    ) -> Result<Arc<dyn WebViewHandle>, AppError> {
        handle.ok_or_else(|| {
            AppError::NotFound(format!("browser webview for tab {tab_id} is not created yet"))
        })
    }

    /// 事项 17 路线 A：把系统卡片上的播放/暂停/停止作用到标签页内的媒体元素。
    ///
    /// 身份与口径与注入脚本一致：挑「正在播放优先、其次进度最大」的首选
    /// `<video>/<audio>`。`action` 由命令层校验为 `play|pause|stop`。
    pub fn control_media(&self, tab_id: &str, action: &str) -> Result<(), AppError> {
        let script = media_control_script(action);
        tracing::info!(tab_id, action, "browser media control");
        self.with_handle(tab_id, |handle| handle.eval_js(&script).map(|_| ()))
    }

    pub fn set_color_scheme_for_all(&self, color_scheme: &str) -> Result<(), AppError> {
        // 存储侧归一化（关闭审查）：非法输入在此收敛为 dark，随后存储/下发的值恒为
        // "light"|"dark"，首帧背景与 Profile 不再分裂。
        let color_scheme = normalize_color_scheme(color_scheme);
        {
            let mut cs = self.current_color_scheme.lock().unwrap_or_else(|e| {
                tracing::warn!("current_color_scheme mutex was poisoned, recovering");
                e.into_inner()
            });
            *cs = color_scheme.to_string();
        }
        self.theme_initialized.store(true, Ordering::Release);

        let tab_ids = self.pool.tab_ids();
        tracing::info!(
            tab_count = tab_ids.len(),
            color_scheme,
            "set_color_scheme_for_all starting"
        );

        for tab_id in &tab_ids {
            if let Some(handle) = self.try_handle(tab_id)? {
                tracing::info!(tab_id = tab_id, color_scheme, "calling set_color_scheme for tab");
                handle.set_color_scheme(&color_scheme)?;
            } else {
                tracing::warn!(tab_id = tab_id, "browser webview not found for set_color_scheme");
            }
        }

        Ok(())
    }

    /// Refresh the agent-site link-interception parameters on every registered
    /// tab's WebView. Click interception reads the globals dynamically, so
    /// re-assigning them takes effect on already-loaded pages. Two paths are
    /// installed when the document loads: enabling them requires a reload,
    /// while disabling takes effect immediately through their runtime checks.
    pub fn set_agent_intercept_for_all(
        &self,
        origins: &[String],
        enabled: bool,
        rules: &[AgentSiteRule],
        overrides: &[AgentSiteOverride],
    ) -> Result<(), AppError> {
        let origins_json = serde_json::to_string(origins)
            .map_err(|e| AppError::Internal(format!("serialize origins: {e}")))?;
        let rules_json = serde_json::to_string(rules)
            .map_err(|e| AppError::Internal(format!("serialize agent site rules: {e}")))?;
        let overrides_json = serde_json::to_string(overrides)
            .map_err(|e| AppError::Internal(format!("serialize agent site overrides: {e}")))?;
        let js = format!(
            "window.__adlAgentOrigins = {origins_json}; window.__adlAgentInterceptEnabled = {enabled}; window.__adlAgentRules = {rules_json}; window.__adlAgentOverridesByOrigin = {overrides_json};"
        );
        // 单 tab 缺失/刷新失败不中断其余 tab（事项 5 审查 R-F5）：逐个 warn 留痕，
        // 有失败仅汇总告警，仍返回 Ok（部分成功即生效）。
        let mut failures = 0usize;
        for tab_id in self.pool.tab_ids() {
            let handle = match self.try_handle(&tab_id) {
                Ok(Some(handle)) => handle,
                Ok(None) => {
                    tracing::warn!(
                        tab_id = tab_id,
                        "browser webview handle missing; skipping agent-intercept refresh"
                    );
                    failures += 1;
                    continue;
                },
                Err(e) => {
                    tracing::warn!(
                        tab_id = tab_id,
                        error = %e,
                        "failed to resolve browser webview handle; skipping agent-intercept refresh"
                    );
                    failures += 1;
                    continue;
                },
            };
            if let Err(e) = handle.eval_js(&js) {
                tracing::warn!(
                    tab_id = tab_id,
                    error = %e,
                    "failed to refresh agent-intercept globals on tab"
                );
                failures += 1;
            }
        }
        if failures > 0 {
            tracing::warn!(
                failures = failures,
                "agent-intercept refresh partially failed; see per-tab warnings above"
            );
        }
        Ok(())
    }

    pub fn mute_tab(&self, tab_id: &str, muted: bool) -> Result<(), AppError> {
        self.with_handle(tab_id, |handle| handle.mute(muted))
    }

    /// 清除全局 Cookie 罐（同一 profile 的所有标签共享；`tab_id` 只用于定位句柄），
    /// 完成后由平台层重载该标签。
    pub fn clear_cookies_for_tab(&self, tab_id: &str, done: CleanupDone) -> Result<(), AppError> {
        tracing::info!(tab_id = tab_id, "clear_cookies_for_tab");
        Self::require_handle(self.try_handle(tab_id)?, tab_id)?.clear_cookies(done)
    }

    /// 「清除全部缓存」：全局 HTTP 缓存 + 重载该标签页（只重载它自己）。
    pub fn clear_cache_for_tab(&self, tab_id: &str, done: CleanupDone) -> Result<(), AppError> {
        tracing::info!(tab_id = tab_id, "clear_cache_for_tab");
        Self::require_handle(self.try_handle(tab_id)?, tab_id)?.clear_cache_and_reload(done)
    }

    /// 「清除本站缓存」：该标签页当前站点的站点数据 + 重载该标签页。
    pub fn clear_site_cache_for_tab(
        &self,
        tab_id: &str,
        done: CleanupDone,
    ) -> Result<(), AppError> {
        tracing::info!(tab_id = tab_id, "clear_site_cache_for_tab");
        Self::require_handle(self.try_handle(tab_id)?, tab_id)?.clear_site_cache(done)
    }

    pub fn set_zoom(&self, tab_id: &str, zoom_factor: f64) -> Result<(), AppError> {
        self.with_handle(tab_id, |handle| {
            handle.set_zoom(zoom_factor)?;
            tracing::info!(tab_id = tab_id, zoom_factor = zoom_factor, "webview zoom set");
            Ok(())
        })
    }
}

/// 标签页媒体控制脚本模板（事项 17 路线 A）。
///
/// `action` 由命令层校验为 `play|pause|stop`，并以 JSON 字面量替换占位符（不做字符串
/// 拼接注入）。挑选元素的规则必须与 `init_script.js` 的上报口径一致（正在播放优先、
/// 其次进度最大），否则卡片按钮会作用到另一个媒体元素上。
const MEDIA_CONTROL_TEMPLATE: &str = r#"(function() {
    var action = __ADL_MEDIA_ACTION__;
    var nodes = document.querySelectorAll('video,audio');
    var target = null;
    for (var i = 0; i < nodes.length; i++) {
        var m = nodes[i];
        if (!m.currentSrc && !m.src && !m.srcObject) continue;
        if (!target) { target = m; continue; }
        if (target.paused && !m.paused) { target = m; continue; }
        if (target.paused === m.paused && m.currentTime > target.currentTime) target = m;
    }
    if (!target) return;
    if (action === 'play') {
        var played = target.play();
        if (played && played.catch) played.catch(function() {});
    } else if (action === 'pause') {
        target.pause();
    } else if (action === 'stop') {
        target.pause();
        try { target.currentTime = 0; } catch (err) {}
    }
})();"#;

fn media_control_script(action: &str) -> String {
    let literal = match action {
        "play" => "\"play\"",
        "pause" => "\"pause\"",
        "stop" => "\"stop\"",
        // 命令层已拒绝其它值；兜底停住而不是误播。
        _ => "\"pause\"",
    };
    MEDIA_CONTROL_TEMPLATE.replace("__ADL_MEDIA_ACTION__", literal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta_merge::META_SOURCE_HTTP;
    use crate::site_meta_cache::SiteMetaCacheEntry;

    #[test]
    fn test_webview_label_format() {
        let label = webview_label("test-tab-123");
        assert_eq!(label, "adl-browser-view-test-tab-123");
    }

    #[test]
    fn media_control_script_embeds_quoted_action() {
        // 事项 17：动作以 JSON 字面量嵌入，只有命令层校验过的三个值；
        // 未知值收敛到 pause（与「宁可停住也不要误播」的取向一致）。
        for action in ["play", "pause", "stop"] {
            let script = media_control_script(action);
            assert!(script.contains(&format!("var action = \"{action}\";")));
            assert!(script.contains("querySelectorAll('video,audio')"));
            // 与 init_script.js 的上报口径一致：仅 srcObject（MediaStream）的元素也算主媒体，
            // 否则卡片会显示 A、按钮却作用到 B（P4 R1 F1）。
            assert!(script.contains("!m.srcObject"), "control script must accept srcObject");
        }
        assert!(media_control_script("rm -rf").contains("var action = \"pause\";"));
    }

    #[test]
    fn current_color_scheme_or_uses_fallback_before_first_sync() {
        // 事项 10：启动窗口内后端主题从未显式同步，后端默认值（dark）是脏的；
        // 此时必须用创建时刻的前端值（fallback），否则首帧 WebView 落到旧主题。
        let dir =
            std::env::temp_dir().join(format!("adl-bwm-theme-fallback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = crate::site_meta_cache::SiteMetaCacheStore::open(&dir).unwrap();
        let manager = BrowserManager::new(store);

        assert_eq!(manager.current_color_scheme_or("light"), "light");

        // 首次显式同步后，后端最新值永远优先（保留创建/闭包竞态防护语义）。
        manager.set_color_scheme_for_all("dark").unwrap();
        assert_eq!(manager.current_color_scheme_or("light"), "dark");
        manager.set_color_scheme_for_all("light").unwrap();
        assert_eq!(manager.current_color_scheme_or("dark"), "light");

        // 存储侧同样归一化：非法输入落盘即收敛，后续重读不再分裂。
        manager.set_color_scheme_for_all("LIGHT").unwrap();
        assert_eq!(manager.current_color_scheme_or("light"), "dark");

        // 归一化 helper 本体。
        assert_eq!(crate::webview2_background::normalize_color_scheme("light"), "light");
        assert_eq!(crate::webview2_background::normalize_color_scheme("auto"), "dark");
    }

    #[tokio::test]
    async fn set_site_meta_cache_rebuilds_page_meta_service() {
        // ② set_site_meta_cache 必须同时重建 page_meta_service（旧实现只换 store，
        // service 仍指向旧 store，交换后读不到新数据）。
        let dir_a =
            std::env::temp_dir().join(format!("adl-bwm-set-cache-a-{}", std::process::id()));
        let dir_b =
            std::env::temp_dir().join(format!("adl-bwm-set-cache-b-{}", std::process::id()));
        for d in [&dir_a, &dir_b] {
            let _ = std::fs::remove_dir_all(d);
            std::fs::create_dir_all(d).unwrap();
        }

        let store_a = crate::site_meta_cache::SiteMetaCacheStore::open(&dir_a).unwrap();
        let mut manager = BrowserManager::new(store_a.clone());

        // 新 store（不同目录，含预置元数据）——旧实现只换 store 不重建 service，
        // service 仍指向 store_a，peek 读不到 x.com 条目。
        let store_b = crate::site_meta_cache::SiteMetaCacheStore::open(&dir_b).unwrap();
        let mut map = HashMap::new();
        map.insert(
            "https://x.com/".to_string(),
            SiteMetaCacheEntry {
                title: "NewTitle".into(),
                title_source: META_SOURCE_HTTP.into(),
                favicon_url: String::new(),
                favicon_data_uri: String::new(),
                fetched_at: 0,
                last_ok_at: 0,
                next_retry_at: 0,
                fail_count: 0,
            },
        );
        store_b.upsert(&map).unwrap();

        manager.set_site_meta_cache(store_b);
        manager.page_meta_service().preload().await.unwrap();

        let e = manager.page_meta_service().peek("https://x.com/");
        assert_eq!(e.unwrap().title, "NewTitle");
        let all = manager.site_meta_cache().get_all().unwrap();
        assert_eq!(all.get("https://x.com/").unwrap().title, "NewTitle");
    }
}
