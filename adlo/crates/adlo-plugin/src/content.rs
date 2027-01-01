//! 内容脚本：把清单声明的 origin 范围与页面 URL 比对，读出要注入的脚本与样式。
//!
//! 判定顺序固定为「已启用 → 已授权 → origin 匹配」，与 `set_status` / 授权记账保持一致：
//! 未启用或未授权的插件既不会被注入，也不会因为读取失败而影响其它插件（逐插件记账）。
//!
//! 这里只做「该不该注入、注入什么」的判定；真正执行注入的是宿主的 WebView 适配层，
//! 浏览器模式没有等价的 DOM 注入能力，由适配层返回不支持而不是伪造。

use url::Url;

use crate::assets::read_plugin_asset;
use crate::capability::CapabilityId;
use crate::error::PluginError;
use crate::manifest::{Capability, Manifest};
use crate::{InstalledPlugin, PluginRegistry, PluginStatus};

/// 单个脚本/样式文件的字节上限：内容脚本是本地文本，超出即视为异常。
pub(crate) const MAX_CONTENT_SCRIPT_BYTES: usize = 1024 * 1024;

/// 一条命中的注入声明（一个 `browser.contentScript` 条目）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentScript {
    /// 注入目标插件；宿主按它给页面去重，避免同一文档被重复注入。
    pub plugin_id: String,
    /// 命中的条目声明的 origin 范围。
    pub matches: Vec<String>,
    pub js: String,
    pub css: Option<String>,
}

/// 未注入的原因；`as_str` 是总线/HTTP 共用的稳定字符串。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    /// 插件未启用（含 stopped）。
    NotEnabled,
    /// 未授权 `browser.contentScript`。
    NotGranted,
    /// 已授权但页面 URL 不匹配任何声明。
    NoMatch,
    /// 声明在册但脚本文件读不出来（被删、超限、非 UTF-8）。
    Broken,
    /// 批量查询无法定位插件（未知/已卸载的陈旧 id）。
    Unavailable,
}

impl SkipReason {
    /// 稳定的线上原因字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotEnabled => "NOT_ENABLED",
            Self::NotGranted => "NOT_GRANTED",
            Self::NoMatch => "ORIGIN_MISMATCH",
            Self::Broken => "SCRIPT_UNREADABLE",
            Self::Unavailable => "PLUGIN_UNAVAILABLE",
        }
    }
}

/// 单个插件的注入判定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentScriptDecision {
    Inject(Vec<ContentScript>),
    Skipped(SkipReason),
}

impl ContentScriptDecision {
    /// 是否真的会注入。
    pub fn is_injected(&self) -> bool {
        matches!(self, Self::Inject(_))
    }

    /// 未注入时的稳定原因字符串；注入时为 `None`。
    pub fn skip_reason(&self) -> Option<&'static str> {
        match self {
            Self::Inject(_) => None,
            Self::Skipped(reason) => Some(reason.as_str()),
        }
    }
}

impl PluginRegistry {
    /// 判定某插件是否应注入当前页面，并读出要注入的内容。
    pub fn content_scripts_for(
        &self,
        id: &str,
        page_url: &str,
    ) -> Result<ContentScriptDecision, PluginError> {
        let plugin = self.get(id)?;
        let manifest = self.manifest_of(id)?;
        Ok(self.decide_content_scripts(&plugin, &manifest, page_url))
    }

    fn decide_content_scripts(
        &self,
        plugin: &InstalledPlugin,
        manifest: &Manifest,
        page_url: &str,
    ) -> ContentScriptDecision {
        if plugin.status != PluginStatus::Enabled {
            return ContentScriptDecision::Skipped(SkipReason::NotEnabled);
        }
        if !plugin.grants.contains(&CapabilityId::ContentScript) {
            return ContentScriptDecision::Skipped(SkipReason::NotGranted);
        }
        if !manifest.declares(CapabilityId::ContentScript) {
            return ContentScriptDecision::Skipped(SkipReason::NoMatch);
        }
        let Some(url) = parse_page_url(page_url) else {
            return ContentScriptDecision::Skipped(SkipReason::NoMatch);
        };

        let mut scripts = Vec::new();
        for capability in &manifest.capabilities {
            let Capability::ContentScript { matches, js, css } = capability else {
                continue;
            };
            if !matches
                .iter()
                .any(|pattern| url_matches_pattern(pattern, &url))
            {
                continue;
            }
            let js = match self.read_script(plugin.id.as_str(), js.as_str()) {
                Ok(text) => text,
                Err(error) => {
                    tracing::warn!(plugin = %plugin.id, error = %error, "读取内容脚本失败，跳过注入");
                    return ContentScriptDecision::Skipped(SkipReason::Broken);
                }
            };
            let css = match css {
                Some(css) => match self.read_script(plugin.id.as_str(), css.as_str()) {
                    Ok(text) => Some(text),
                    Err(error) => {
                        tracing::warn!(plugin = %plugin.id, error = %error, "读取内容脚本样式失败，跳过注入");
                        return ContentScriptDecision::Skipped(SkipReason::Broken);
                    }
                },
                None => None,
            };
            scripts.push(ContentScript {
                plugin_id: plugin.id.as_str().to_string(),
                matches: matches.clone(),
                js,
                css,
            });
        }

        if scripts.is_empty() {
            ContentScriptDecision::Skipped(SkipReason::NoMatch)
        } else {
            ContentScriptDecision::Inject(scripts)
        }
    }

    fn read_script(&self, id: &str, relative: &str) -> Result<String, PluginError> {
        let asset = read_plugin_asset(self.plugins_dir(), id, relative)?;
        if asset.bytes.len() > MAX_CONTENT_SCRIPT_BYTES {
            return Err(PluginError::InvalidInput(format!(
                "内容脚本 {relative} 超过 {} KB 上限",
                MAX_CONTENT_SCRIPT_BYTES / 1024
            )));
        }
        String::from_utf8(asset.bytes).map_err(|error| {
            PluginError::InvalidInput(format!("内容脚本 {relative} 不是 UTF-8：{error}"))
        })
    }
}

/// 只接受 http(s) 页面；`data:` / `file:` / `about:` 不注入。
fn parse_page_url(page_url: &str) -> Option<Url> {
    let url = Url::parse(page_url).ok()?;
    match url.scheme() {
        "http" | "https" => Some(url),
        _ => None,
    }
}

/// 页面 URL 是否命中一条 `matches` 声明。
///
/// 形态为 `scheme://host[:port]/path`，与浏览器扩展的匹配模式同构：
/// - `scheme` 取 `*`（仅 http/https）、`http`、`https`；
/// - `host` 支持 `*`（任意主机）与 `*.` 前缀（任意子域，不含裸域）；
/// - `port` 缺省表示不限端口，写死则要求精确相等；
/// - `path` 按 glob 比对，`*` 匹配任意长度（含 `/`），`?` 匹配单个字符。
fn url_matches_pattern(pattern: &str, url: &Url) -> bool {
    let Some((scheme_pattern, rest)) = pattern.split_once("://") else {
        return false;
    };
    if !scheme_allows(scheme_pattern, url.scheme()) {
        return false;
    }
    let (authority_pattern, path_pattern) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/*"),
    };
    if !authority_matches(authority_pattern, url) {
        return false;
    }
    glob_matches(path_pattern, url.path())
}

fn scheme_allows(pattern: &str, scheme: &str) -> bool {
    match pattern {
        "*" => scheme == "http" || scheme == "https",
        other => other.eq_ignore_ascii_case(scheme),
    }
}

fn authority_matches(pattern: &str, url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let (host_pattern, port_pattern) = split_host_port(pattern);
    if !host_matches(&host_pattern, host) {
        return false;
    }
    match port_pattern {
        // 声明里没写端口：不限制端口（与浏览器扩展的匹配模式一致），否则
        // `*://*/*` 会因为开发服务器常用非默认端口而整体失效。
        None => true,
        Some(port) => match port.parse::<u16>() {
            Ok(value) => url.port_or_known_default() == Some(value),
            Err(_) => false,
        },
    }
}

/// 拆出 `host[:port]`；IPv6 的方括号原样保留（当前不支持按字面量匹配）。
fn split_host_port(authority: &str) -> (String, Option<String>) {
    if let Some(stripped) = authority.strip_prefix('[') {
        // `[::1]:8080` / `[::1]`
        return match stripped.split_once(']') {
            Some((host, tail)) => {
                let host = format!("[{host}]");
                match tail.strip_prefix(':') {
                    Some(port) => (host, Some(port.to_string())),
                    None => (host, None),
                }
            }
            None => (authority.to_string(), None),
        };
    }
    match authority.rsplit_once(':') {
        Some((host, port)) => (host.to_string(), Some(port.to_string())),
        None => (authority.to_string(), None),
    }
}

fn host_matches(pattern: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    let pattern = pattern.to_ascii_lowercase();
    if pattern == "*" {
        return true;
    }
    if let Some(suffix) = pattern.strip_prefix("*.") {
        // `*.example.com` 只匹配子域，不匹配 `example.com` 本身。
        return host.len() > suffix.len() + 1
            && host.ends_with(suffix)
            && host.as_bytes()[host.len() - suffix.len() - 1] == b'.';
    }
    pattern == host
}

/// 简易 glob：`*` 匹配任意长度（含 `/`），`?` 匹配单个字符，其余按字面量。
fn glob_matches(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut resume) = (None, 0usize);
    while ti < text.len() {
        if pi < pattern.len() && (pattern[pi] == '?' || pattern[pi] == text[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star = Some(pi);
            resume = ti;
            pi += 1;
        } else if let Some(star_index) = star {
            pi = star_index + 1;
            resume += 1;
            ti = resume;
        } else {
            return false;
        }
    }
    while pi < pattern.len() && pattern[pi] == '*' {
        pi += 1;
    }
    pi == pattern.len()
}

/// 解析页面 URL 用到的路径校验；供宿主在注入前复用（避免重复实现）。
pub fn is_injectable_url(page_url: &str) -> bool {
    parse_page_url(page_url).is_some()
}

/// 宿主环境（语言 / 主题）：注入给插件脚本，让页面内的 UI 跟随应用设置。
///
/// 内容脚本运行在第三方页面的主世界里，拿不到宿主 `config.json`，也无法从页面
/// 可靠推断用户偏好，因此两项都由宿主显式下发：
/// - `language`：`config.language` 原值（`zh-CN` / `en-US` / `system`）；
///   取 `system` 时脚本按 `navigator.language` 解析，与宿主 `resolveLanguage` 同规则。
/// - `theme`：`config.theme_mode` 原值（`light` / `dark` / `system`）；
///   取 `system` 时脚本按 `prefers-color-scheme` 解析（WebView2 的
///   `PreferredColorScheme` 已按应用主题设置，该媒体查询与宿主解析结果一致）。
#[derive(Debug, Clone, Copy)]
pub struct HostEnv<'a> {
    pub language: &'a str,
    pub theme: &'a str,
}

impl Default for HostEnv<'_> {
    fn default() -> Self {
        // 拿不到配置时按「跟随系统」注入，脚本自行解析，不会硬编码成某个语言/主题。
        Self {
            language: "system",
            theme: "system",
        }
    }
}

/// 把一条注入内容包成可直接 `eval` 的脚本（宿主适配层只负责把字符串交给 WebView）。
///
/// 形态：IIFE + 内部 try/catch，插件脚本抛错不影响页面；样式立即插入，脚本等
/// `DOMContentLoaded`（页面仍在解析时）再跑，避免脚本拿到半成品 DOM。
/// 注入的代码在页面主世界执行、与页面脚本同权——这是内容脚本的固有语义，宿主不
/// 额外传任何上下文对象，插件要跨到宿主只能走消息总线。
///
/// **配置先落在 IIFE 局部变量与按 id 分槽的钩子表里，共享全局只在 `run()` 内、插件代码
/// 之前一刻写**：`run()` 可能被推迟到 `DOMContentLoaded`，若在包装时就写全局，同批注入的
/// 另一个插件会在本插件执行前把它覆盖掉，本插件随后就拿着别人的配置执行。
pub fn wrap_for_eval(script: &ContentScript, config: Option<&str>, env: HostEnv<'_>) -> String {
    let plugin_id = serde_json::to_string(&script.plugin_id).unwrap_or_else(|_| "\"\"".to_string());
    // 配置来自插件的私有存储（不可信输入）。解析后重新序列化，避免插件写坏一个 JSON
    // 就让整个包装脚本（含 CSS 插入）语法错误、静默失效；解析失败按「无配置」处理。
    let config_json = config
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
        .map(|value| value.to_string())
        .unwrap_or_else(|| "null".to_string());
    // 宿主语言 / 主题同样是外部输入：按 JSON 字符串转义，避免引号打断包装脚本。
    let language = serde_json::to_string(env.language).unwrap_or_else(|_| "\"system\"".to_string());
    let theme = serde_json::to_string(env.theme).unwrap_or_else(|_| "\"system\"".to_string());
    let css = script
        .css
        .as_ref()
        .map(|css| serde_json::to_string(css).unwrap_or_else(|_| "\"\"".to_string()))
        .unwrap_or_else(|| "null".to_string());
    // 插件代码内联执行：页面普遍有 CSP，`new Function` / `eval` 可能被
    // `unsafe-eval` 禁用。末尾强制换行，防止插件代码以 `//` 注释结尾时吞掉本函数的
    // 闭合括号；语法错误仍属于插件自身的无效代码，页面控制台会记录运行时错误。
    format!(
        r#"(function(){{
  try {{
    var key = {plugin_id};
    var marks = window.__adloPluginInjected || (window.__adloPluginInjected = {{}});
    if (marks[key]) {{ return; }}
    marks[key] = true;
    var cfg = {config_json};
    var css = {css};
    // 宿主语言 / 主题：页面内 UI（如角标）据此跟随应用设置，而不是写死中文/深色。
    var hostEnv = {{ language: {language}, theme: {theme} }};
    window.__adloPluginHostEnv = hostEnv;
    if (css) {{
      var style = document.createElement('style');
      style.setAttribute('data-adlo-plugin', key);
      style.textContent = css;
      (document.head || document.documentElement).appendChild(style);
    }}
    // 还原钩子按插件 id 分槽：单例全局会让 restore_script(A) 调到 B 的函数。
    var hooks = window.__adloPluginHooks || (window.__adloPluginHooks = {{}});
    var mine = hooks[key] || (hooks[key] = {{}});
    mine.config = cfg;
    function run() {{
      try {{
        // 全局便利通道只在插件代码**执行前一刻**写：注入包装时文档可能还在解析，
        // run() 会被推迟到 DOMContentLoaded，那时同批注入的另一个插件可能已经写过全局。
        window.__adloPluginConfig = cfg;
{js}

      }} catch (error) {{
        console.error('[adlo-plugin] content script failed', error);
      }}
    }}
    if (document.readyState === 'loading') {{
      document.addEventListener('DOMContentLoaded', run, {{ once: true }});
    }} else {{
      run();
    }}
  }} catch (error) {{
    console.error('[adlo-plugin] injection failed', error);
  }}
}})();"#,
        js = script.js
    )
}

/// 配置推送脚本：可重复执行，不参与注入去重。
///
/// 页面已在运行时改配置 / 激活宿主都走它；它不写 `__adloPluginInjected`，因此
/// 与「同一文档每插件只注入一次」不冲突。
pub fn config_eval(plugin_id: &str, config_json: &str, env: HostEnv<'_>) -> String {
    let key = serde_json::to_string(plugin_id).unwrap_or_else(|_| "\"\"".to_string());
    // 与 wrap_for_eval 同一套净化：配置是不可信输入，解析失败按「无配置」处理。
    let safe = serde_json::from_str::<serde_json::Value>(config_json)
        .map(|value| value.to_string())
        .unwrap_or_else(|_| "null".to_string());
    let language = serde_json::to_string(env.language).unwrap_or_else(|_| "\"system\"".to_string());
    let theme = serde_json::to_string(env.theme).unwrap_or_else(|_| "\"system\"".to_string());
    format!(
        r#"(function(){{ try {{
  var cfg = {safe};
  var hostEnv = {{ language: {language}, theme: {theme} }};
  window.__adloPluginConfig = cfg;
  window.__adloPluginHostEnv = hostEnv;
  // 已注入的插件若已在页面上画了 UI（如角标），配置推送时就地更新语言与主题。
  window.dispatchEvent(new CustomEvent('adlo:plugin-host-env', {{ detail: hostEnv }}));
  var hooks = window.__adloPluginHooks || (window.__adloPluginHooks = {{}});
  var mine = hooks[{key}] || (hooks[{key}] = {{}});
  mine.config = cfg;
  window.dispatchEvent(new CustomEvent('adlo:plugin-config', {{ detail: {{ pluginId: {key}, config: cfg }} }}));
}} catch (e) {{ console.error('[adlo-plugin] config push failed', e); }} }})();"#
    )
}

/// 取消激活脚本：请插件自行还原，再清注入标记、移除它注入的样式并派发停用事件。
///
/// 还原钩子按插件 id 分槽（`window.__adloPluginHooks[id].restore`）：单例全局时，
/// `restore_script(A)` 取到的是最后一次注册的钩子，多插件同页会调错插件。
///
/// 标记必须清：否则用户再次点激活时会被页面内的去重逻辑挡掉，表现为「点了没反应」。
pub fn restore_script(plugin_id: &str) -> String {
    let key = serde_json::to_string(plugin_id).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(function(){{ try {{
  var key = {key};
  var hooks = window.__adloPluginHooks && window.__adloPluginHooks[key];
  try {{
    if (hooks && typeof hooks.restore === 'function') {{ hooks.restore(); }}
  }} catch (e) {{ console.error('[adlo-plugin] restore hook failed', e); }}
  if (hooks) {{ delete hooks.restore; }}
  if (window.__adloPluginInjected) {{ delete window.__adloPluginInjected[key]; }}
  var styles = document.querySelectorAll('style[data-adlo-plugin]');
  for (var i = 0; i < styles.length; i += 1) {{
    if (styles[i].getAttribute('data-adlo-plugin') === key) {{ styles[i].remove(); }}
  }}
  window.dispatchEvent(new CustomEvent('adlo:plugin-deactivate', {{ detail: {{ pluginId: key }} }}));
}} catch (e) {{ console.error('[adlo-plugin] restore failed', e); }} }})();"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(raw: &str) -> Url {
        Url::parse(raw).unwrap()
    }

    #[test]
    fn matches_scheme_host_and_path() {
        assert!(url_matches_pattern(
            "https://example.com/*",
            &url("https://example.com/a/b")
        ));
        assert!(url_matches_pattern(
            "https://example.com/",
            &url("https://example.com/")
        ));
        assert!(!url_matches_pattern(
            "https://example.com/*",
            &url("http://example.com/a")
        ));
        assert!(!url_matches_pattern(
            "https://example.com/*",
            &url("https://other.com/a")
        ));
    }

    #[test]
    fn wildcard_scheme_covers_http_and_https_only() {
        assert!(url_matches_pattern(
            "*://example.com/*",
            &url("http://example.com/")
        ));
        assert!(url_matches_pattern(
            "*://example.com/*",
            &url("https://example.com/")
        ));
        assert!(!url_matches_pattern(
            "*://example.com/*",
            &url("file://example.com/")
        ));
    }

    #[test]
    fn subdomain_wildcard_excludes_the_bare_domain() {
        assert!(url_matches_pattern(
            "https://*.example.com/*",
            &url("https://a.example.com/")
        ));
        assert!(url_matches_pattern(
            "https://*.example.com/*",
            &url("https://a.b.example.com/x")
        ));
        assert!(!url_matches_pattern(
            "https://*.example.com/*",
            &url("https://example.com/")
        ));
        assert!(!url_matches_pattern(
            "https://*.example.com/*",
            &url("https://evilexample.com/")
        ));
    }

    #[test]
    fn host_wildcard_matches_any_host() {
        assert!(url_matches_pattern(
            "http://*/*",
            &url("http://127.0.0.1:5173/x")
        ));
        assert!(url_matches_pattern(
            "*://*/*",
            &url("https://anything.test/path")
        ));
    }

    #[test]
    fn port_is_part_of_the_match() {
        assert!(url_matches_pattern(
            "http://localhost:5173/*",
            &url("http://localhost:5173/app")
        ));
        assert!(!url_matches_pattern(
            "http://localhost:5173/*",
            &url("http://localhost:5174/app")
        ));
        // 未声明端口表示不限端口：开发服务器常用非默认端口，`*://*/*` 必须能命中。
        assert!(url_matches_pattern(
            "http://localhost/*",
            &url("http://localhost:5173/app")
        ));
        assert!(url_matches_pattern(
            "*://*/*",
            &url("http://127.0.0.1:5173/x#y")
        ));
    }

    #[test]
    fn path_glob_and_query_are_handled() {
        assert!(url_matches_pattern(
            "https://example.com/docs/*",
            &url("https://example.com/docs/a/b")
        ));
        assert!(!url_matches_pattern(
            "https://example.com/docs/*",
            &url("https://example.com/blog/a")
        ));
        assert!(url_matches_pattern(
            "https://example.com/a?c",
            &url("https://example.com/abc")
        ));
        assert!(url_matches_pattern(
            "https://example.com/*",
            &url("https://example.com/x?q=1#h")
        ));
        assert!(!url_matches_pattern(
            "https://example.com/",
            &url("https://example.com/x")
        ));
    }

    #[test]
    fn case_insensitive_host_and_scheme() {
        assert!(url_matches_pattern(
            "HTTPS://Example.COM/*",
            &url("https://example.com/")
        ));
    }

    #[test]
    fn malformed_patterns_never_match() {
        for pattern in ["", "example.com/*", "https:/example.com", "://example.com/"] {
            assert!(
                !url_matches_pattern(pattern, &url("https://example.com/")),
                "{pattern}"
            );
        }
    }

    #[test]
    fn only_http_pages_are_injectable() {
        assert!(is_injectable_url("https://example.com"));
        assert!(!is_injectable_url("file:///C:/x.html"));
        assert!(!is_injectable_url("about:blank"));
        assert!(!is_injectable_url("data:text/html,<b>x</b>"));
        assert!(!is_injectable_url("not a url"));
    }

    #[test]
    fn wrapping_injects_css_before_js_and_escapes_css() {
        let script = ContentScript {
            plugin_id: "dev.example.demo".to_string(),
            matches: vec!["*://*/*".to_string()],
            js: "window.__x = 1;".to_string(),
            css: Some("body{background:\"red\"}".to_string()),
        };

        let wrapped = wrap_for_eval(&script, None, HostEnv::default());

        assert!(wrapped.contains("createElement('style')"), "{wrapped}");
        assert!(wrapped.contains(&script.js));
        assert!(
            wrapped.contains("body{background:\\\"red\\\"}"),
            "{wrapped}"
        );
        assert!(wrapped.find("createElement('style')").unwrap() < wrapped.find("__x = 1").unwrap());
        assert!(
            wrapped.contains("DOMContentLoaded"),
            "脚本要等 DOM 就绪再跑"
        );
        assert!(
            wrapped.contains("__adloPluginInjected"),
            "同一文档按插件去重"
        );
        assert!(wrapped.contains("marks[key]"), "{wrapped}");
    }

    #[test]
    fn wrapping_keeps_a_trailing_line_comment_from_swallowing_the_closure() {
        let script = ContentScript {
            plugin_id: "dev.example.demo".to_string(),
            matches: vec!["*://*/*".to_string()],
            js: "window.__x = 1; // trailing comment".to_string(),
            css: None,
        };

        let wrapped = wrap_for_eval(&script, None, HostEnv::default());

        assert!(
            wrapped.contains("// trailing comment\n"),
            "插件代码后必须有换行"
        );
        assert!(wrapped.trim_end().ends_with("})();"));
    }

    #[test]
    fn wrapping_writes_the_global_config_only_inside_run_before_the_plugin_code() {
        let script = ContentScript {
            plugin_id: "dev.example.demo".to_string(),
            matches: vec!["*://*/*".to_string()],
            js: "window.__seen = window.__adloPluginConfig;".to_string(),
            css: None,
        };

        let wrapped = wrap_for_eval(&script, Some(r#"{"targetLang":"ja"}"#), HostEnv::default());

        // 配置必须先进 IIFE 局部变量（`cfg`）：run() 可能被推迟到 DOMContentLoaded，
        // 那时同批注入的另一个插件可能已经写过全局。
        assert!(
            wrapped.contains(r#"var cfg = {"targetLang":"ja"};"#),
            "{wrapped}"
        );
        assert!(
            wrapped.find("var cfg = ").unwrap() < wrapped.find("__seen = ").unwrap(),
            "配置必须写在插件代码之前"
        );

        // 共享全局只能有一个写入点，且必须在 run() 内、插件代码之前：
        // 包装时写全局会让后注入的插件覆盖先注入插件的配置。
        assert_eq!(
            wrapped.matches("window.__adloPluginConfig = ").count(),
            1,
            "共享全局只能有一个写入点：{wrapped}"
        );
        let write = wrapped.find("window.__adloPluginConfig = ").unwrap();
        let run_start = wrapped.find("function run()").unwrap();
        assert!(
            write > run_start,
            "全局配置必须在 run() 内写，而不是包装时写：{wrapped}"
        );
        assert!(
            write < wrapped.find("__seen = ").unwrap(),
            "全局配置必须先于插件代码：{wrapped}"
        );

        // 按插件 id 分槽的钩子表必须同时拿到这份配置
        assert!(wrapped.contains("mine.config = cfg;"), "{wrapped}");
    }

    #[test]
    fn wrapping_sanitises_malformed_config_instead_of_breaking_the_wrapper() {
        let script = ContentScript {
            plugin_id: "dev.example.demo".to_string(),
            matches: vec!["*://*/*".to_string()],
            js: "void 0;".to_string(),
            css: Some("body{outline:1px solid red;}".to_string()),
        };

        // 插件自己写坏的 JSON：不能让整个包装脚本语法错误（那会连 CSS 一起失效）。
        let wrapped = wrap_for_eval(&script, Some(r#"{"targetLang":"#), HostEnv::default());

        assert!(wrapped.contains("var cfg = null;"), "{wrapped}");
        assert!(wrapped.contains("outline:1px solid red"), "CSS 仍须插入");
    }

    #[test]
    fn wrapping_embeds_null_config_when_absent() {
        let script = ContentScript {
            plugin_id: "dev.example.demo".to_string(),
            matches: vec!["*://*/*".to_string()],
            js: "void 0;".to_string(),
            css: None,
        };

        let wrapped = wrap_for_eval(&script, None, HostEnv::default());

        assert!(wrapped.contains("var cfg = null;"), "{wrapped}");
        // 缺省也只在 run() 内写全局：包装时不写，避免覆盖同批其它插件的配置。
        assert_eq!(
            wrapped.matches("window.__adloPluginConfig = ").count(),
            1,
            "{wrapped}"
        );
        assert!(
            wrapped.find("window.__adloPluginConfig = ").unwrap()
                > wrapped.find("function run()").unwrap(),
            "{wrapped}"
        );
    }

    #[test]
    fn config_eval_is_repeatable_and_does_not_mark_injected() {
        let eval = config_eval(
            "dev.example.demo",
            r#"{"targetLang":"ja"}"#,
            HostEnv::default(),
        );

        assert!(eval.contains(r#"var cfg = {"targetLang":"ja"};"#), "{eval}");
        assert!(eval.contains("adlo:plugin-config"), "必须派发配置变更事件");
        assert!(
            !eval.contains("__adloPluginInjected"),
            "配置推送不得写入注入去重标记"
        );
    }

    #[test]
    fn config_eval_rejects_malformed_json() {
        let eval = config_eval("dev.example.demo", r#"{"targetLang":"#, HostEnv::default());

        assert!(eval.contains("var cfg = null;"), "{eval}");
    }

    #[test]
    fn wrapping_carries_the_host_language_and_theme() {
        // 页面内 UI（翻译角标）要跟随应用语言与主题：两者随注入包装下发，
        // 且以 JSON 字符串形式出现，避免引号打断包装脚本。
        let script = ContentScript {
            plugin_id: "dev.example.demo".to_string(),
            matches: vec!["*://*/*".to_string()],
            js: "void 0;".to_string(),
            css: None,
        };

        let wrapped = wrap_for_eval(
            &script,
            None,
            HostEnv {
                language: "en-US",
                theme: "light",
            },
        );

        assert!(
            wrapped.contains(r#"language: "en-US", theme: "light""#),
            "{wrapped}"
        );
        assert!(wrapped.contains("window.__adloPluginHostEnv"), "{wrapped}");
    }

    #[test]
    fn config_eval_broadcasts_host_env_for_live_repaint() {
        let eval = config_eval(
            "dev.example.demo",
            "null",
            HostEnv {
                language: "zh-CN",
                theme: "dark",
            },
        );

        assert!(
            eval.contains("adlo:plugin-host-env"),
            "必须派发宿主环境变更事件：{eval}"
        );
        assert!(
            eval.contains(r#"language: "zh-CN", theme: "dark""#),
            "{eval}"
        );
    }

    #[test]
    fn config_eval_has_no_bare_identifier_placeholders() {
        // 模板里的 `{key}` 占位必须落在字符串字面量位置上：漏写一处会生成
        // 未定义的裸标识符（如 `hooks[key]`），运行时抛 `ReferenceError` 被 catch 吞掉，
        // 表现为「配置推送静默失效」。
        let eval = config_eval("dev.example.demo", "null", HostEnv::default());

        assert!(
            eval.contains(r#"hooks["dev.example.demo"]"#),
            "钩子槽必须用字符串字面量索引：{eval}"
        );
        assert!(
            !eval.contains("hooks[key]"),
            "不得残留裸标识符 hooks[key]：{eval}"
        );
        assert!(
            !eval.contains("hooks[key] ="),
            "创建钩子槽也必须用字符串字面量：{eval}"
        );
    }

    #[test]
    fn restore_script_clears_the_mark_and_calls_the_per_plugin_hook() {
        let eval = restore_script("dev.example.demo");

        // 必须是「删除」而不是「读取」：只断言 contains 的话，把 delete 换成一次读取也照样通过。
        assert!(
            eval.contains("delete window.__adloPluginInjected[key];"),
            "必须清除注入标记，否则无法再次激活：{eval}"
        );
        // 钩子按 id 分槽，不能是单例全局——否则多插件同页会调到别人的还原函数。
        assert!(eval.contains("window.__adloPluginHooks[key]"), "{eval}");
        assert!(eval.contains("hooks.restore"), "{eval}");
        assert!(
            eval.contains("adlo:plugin-deactivate"),
            "必须派发停用事件兜底"
        );
        // 插件注入的样式也要一并移除，否则停用后页面样式残留。
        assert!(eval.contains("style[data-adlo-plugin]"), "{eval}");
    }
}

#[cfg(test)]
mod registry_tests {
    use std::fs;

    use super::*;
    use crate::capability::CapabilityId;
    use crate::test_support::{Fixture, INSTALLED_AT, fixture_multi, manifest_body};

    /// 声明 `panel.ui` + `plugin.storage` + 给定的 contentScript 条目。
    ///
    /// `plugin.storage` 只声明、不自动授权：配置读取用例需要它，默认 `ready()` 不授予。
    fn fixture(entries: &str) -> Fixture {
        let manifest = manifest_body(
            "dev.example.demo",
            "1.0.0",
            &format!(r#"{{ "id": "panel.ui" }}, {{ "id": "plugin.storage" }}{entries}"#),
            "",
        );
        let fixture = fixture_multi(&[("demo", &manifest)]);
        fs::write(
            fixture.dir("demo").join("content.js"),
            "document.body.dataset.adlo = '1';",
        )
        .unwrap();
        fs::write(
            fixture.dir("demo").join("content.css"),
            "body{outline:1px solid red;}",
        )
        .unwrap();
        fs::write(
            fixture.dir("demo").join("other.js"),
            "document.title = 'other';",
        )
        .unwrap();
        fixture
    }

    fn script_caps(matches: &str) -> String {
        format!(
            r#", {{ "id": "browser.contentScript", "matches": {matches}, "js": "content.js", "css": "content.css" }}"#
        )
    }

    fn ready(registry: &PluginRegistry, source: &std::path::Path) {
        registry.install_from_dir(source, INSTALLED_AT).unwrap();
        registry
            .record_consent(
                "dev.example.demo",
                &[CapabilityId::PanelUi, CapabilityId::ContentScript],
            )
            .unwrap();
        registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .unwrap();
    }

    #[test]
    fn injects_only_after_consent_and_enable() {
        let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
        let registry = fixture.open();
        registry
            .install_from_dir(&fixture.dir("demo"), INSTALLED_AT)
            .unwrap();

        assert_eq!(
            registry
                .content_scripts_for("dev.example.demo", "https://example.com/a")
                .unwrap(),
            ContentScriptDecision::Skipped(SkipReason::NotEnabled)
        );

        registry
            .record_consent("dev.example.demo", &[CapabilityId::ContentScript])
            .unwrap();
        assert_eq!(
            registry
                .content_scripts_for("dev.example.demo", "https://example.com/a")
                .unwrap(),
            ContentScriptDecision::Skipped(SkipReason::NotEnabled),
            "同意但不启用仍不注入"
        );

        registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .unwrap();
        let decision = registry
            .content_scripts_for("dev.example.demo", "https://example.com/a")
            .unwrap();
        let ContentScriptDecision::Inject(scripts) = decision else {
            panic!("授权并启用后应注入");
        };
        assert_eq!(scripts.len(), 1);
        assert!(scripts[0].js.contains("document.body.dataset.adlo"));
        assert_eq!(
            scripts[0].css.as_deref(),
            Some("body{outline:1px solid red;}")
        );
        assert_eq!(
            scripts[0].matches,
            vec!["https://example.com/*".to_string()]
        );
    }

    #[test]
    fn enabled_but_not_granted_is_rejected() {
        let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
        let registry = fixture.open();
        registry
            .install_from_dir(&fixture.dir("demo"), INSTALLED_AT)
            .unwrap();
        registry
            .record_consent("dev.example.demo", &[CapabilityId::PanelUi])
            .unwrap();
        registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .unwrap();

        let decision = registry
            .content_scripts_for("dev.example.demo", "https://example.com/a")
            .unwrap();

        assert_eq!(
            decision,
            ContentScriptDecision::Skipped(SkipReason::NotGranted)
        );
        assert_eq!(decision.skip_reason(), Some("NOT_GRANTED"));
    }

    #[test]
    fn unmatched_origin_is_not_injected() {
        let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"));

        assert_eq!(
            registry
                .content_scripts_for("dev.example.demo", "https://evil.test/a")
                .unwrap(),
            ContentScriptDecision::Skipped(SkipReason::NoMatch)
        );
        assert_eq!(
            registry
                .content_scripts_for("dev.example.demo", "https://example.com/a")
                .unwrap(),
            ContentScriptDecision::Inject(vec![ContentScript {
                plugin_id: "dev.example.demo".to_string(),
                matches: vec!["https://example.com/*".to_string()],
                js: "document.body.dataset.adlo = '1';".to_string(),
                css: Some("body{outline:1px solid red;}".to_string()),
            }])
        );
    }

    #[test]
    fn each_declared_origin_is_decided_independently() {
        let fixture = fixture(&script_caps(
            r#"["https://a.example/*", "https://b.example/*"]"#,
        ));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"));

        for page in ["https://a.example/x", "https://b.example/y"] {
            assert!(
                registry
                    .content_scripts_for("dev.example.demo", page)
                    .unwrap()
                    .is_injected(),
                "{page} 在声明范围内"
            );
        }
        assert_eq!(
            registry
                .content_scripts_for("dev.example.demo", "https://c.example/x")
                .unwrap(),
            ContentScriptDecision::Skipped(SkipReason::NoMatch)
        );
        assert_eq!(
            registry
                .content_scripts_for("dev.example.demo", "https://a.example.evil.test/")
                .unwrap(),
            ContentScriptDecision::Skipped(SkipReason::NoMatch),
            "子域后缀不得被当作同一 origin"
        );
    }

    #[test]
    fn stopped_plugin_is_not_injected() {
        let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"));
        registry
            .set_status("dev.example.demo", PluginStatus::Stopped)
            .unwrap();

        assert_eq!(
            registry
                .content_scripts_for("dev.example.demo", "https://example.com/a")
                .unwrap(),
            ContentScriptDecision::Skipped(SkipReason::NotEnabled)
        );
    }

    #[test]
    fn missing_script_file_is_reported_not_silently_skipped() {
        let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"));
        fs::remove_file(
            registry
                .get("dev.example.demo")
                .unwrap()
                .install_dir
                .join("content.js"),
        )
        .unwrap();

        assert_eq!(
            registry
                .content_scripts_for("dev.example.demo", "https://example.com/a")
                .unwrap(),
            ContentScriptDecision::Skipped(SkipReason::Broken)
        );
    }

    #[test]
    fn non_http_pages_are_never_injected() {
        let fixture = fixture(&script_caps(r#"["*://*/*"]"#));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"));

        for url in [
            "file:///C:/x.html",
            "about:blank",
            "data:text/html,<b>x</b>",
        ] {
            assert_eq!(
                registry
                    .content_scripts_for("dev.example.demo", url)
                    .unwrap(),
                ContentScriptDecision::Skipped(SkipReason::NoMatch),
                "{url}"
            );
        }
    }

    #[test]
    fn each_plugin_is_evaluated_independently_by_id() {
        let a = manifest_body(
            "dev.example.a",
            "1.0.0",
            &format!(
                r#"{{ "id": "panel.ui" }}{}"#,
                script_caps(r#"["https://a.example/*"]"#)
            ),
            "",
        );
        let b = manifest_body("dev.example.b", "1.0.0", r#"{ "id": "panel.ui" }"#, "");
        let fixture = fixture_multi(&[("a", &a), ("b", &b)]);
        for name in ["a", "b"] {
            fs::write(fixture.dir(name).join("content.js"), "void 0;").unwrap();
            fs::write(fixture.dir(name).join("content.css"), "").unwrap();
        }
        let registry = fixture.open();
        registry
            .install_from_dir(&fixture.dir("a"), INSTALLED_AT)
            .unwrap();
        registry
            .install_from_dir(&fixture.dir("b"), INSTALLED_AT)
            .unwrap();
        registry
            .record_consent("dev.example.a", &[CapabilityId::ContentScript])
            .unwrap();
        registry
            .set_status("dev.example.a", PluginStatus::Enabled)
            .unwrap();

        let a_decision = registry
            .content_scripts_for("dev.example.a", "https://a.example/x")
            .unwrap();
        let b_decision = registry
            .content_scripts_for("dev.example.b", "https://a.example/x")
            .unwrap();

        assert!(a_decision.is_injected(), "a 命中并已授权");
        assert_eq!(a_decision.skip_reason(), None);
        assert_eq!(b_decision.skip_reason(), Some("NOT_ENABLED"));
    }

    #[test]
    fn config_of_returns_none_without_storage_grant() {
        let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
        let registry = fixture.open();
        ready(&registry, &fixture.dir("demo"));
        // ready() 只授予了 PanelUi + ContentScript，没有 Storage
        assert_eq!(registry.config_of("dev.example.demo").unwrap(), None);
    }

    #[test]
    fn config_of_reads_the_reserved_key() {
        let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
        let registry = fixture.open();
        registry
            .install_from_dir(&fixture.dir("demo"), INSTALLED_AT)
            .unwrap();
        registry
            .record_consent(
                "dev.example.demo",
                &[
                    CapabilityId::PanelUi,
                    CapabilityId::ContentScript,
                    CapabilityId::Storage,
                ],
            )
            .unwrap();
        registry
            .set_status("dev.example.demo", PluginStatus::Enabled)
            .unwrap();
        registry
            .storage_set(
                "dev.example.demo",
                "__adlo.config",
                r#"{"targetLang":"zh-Hans"}"#,
                INSTALLED_AT,
            )
            .unwrap();

        assert_eq!(
            registry.config_of("dev.example.demo").unwrap().as_deref(),
            Some(r#"{"targetLang":"zh-Hans"}"#)
        );
    }

    #[test]
    fn config_of_returns_none_when_key_absent() {
        let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
        let registry = fixture.open();
        registry
            .install_from_dir(&fixture.dir("demo"), INSTALLED_AT)
            .unwrap();
        registry
            .record_consent("dev.example.demo", &[CapabilityId::Storage])
            .unwrap();
        assert_eq!(registry.config_of("dev.example.demo").unwrap(), None);
    }
}
