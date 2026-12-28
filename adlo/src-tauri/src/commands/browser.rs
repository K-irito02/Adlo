use std::sync::{Arc, LazyLock, Mutex};

use crate::commands::ipc;
use crate::error::CommandError;
use crate::state::AppState;
use adl_browser::{
    META_SOURCE_COM, META_SOURCE_HTTP, PageMeta, PageMetaService, SiteMetaCacheEntry,
    is_placeholder_title, is_unsafe_title,
};
use adl_errors::AppError;
use adl_types::IpcResult;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures::StreamExt;
use tauri::{Manager, State};

/// 后台 favicon 字节下载并发上限：批量补齐/多标签刷新可能各自触发一次下载，
/// 无上限会对 CDN/远端打满连接（M2 移入后台任务后新引入的并发面）。
static FAVICON_DOWNLOAD_SEM: std::sync::OnceLock<std::sync::Arc<tokio::sync::Semaphore>> =
    std::sync::OnceLock::new();

fn favicon_download_semaphore() -> std::sync::Arc<tokio::sync::Semaphore> {
    FAVICON_DOWNLOAD_SEM.get_or_init(|| std::sync::Arc::new(tokio::sync::Semaphore::new(8))).clone()
}

/// 正在后台下载的 favicon URL 集合（per-URL in-flight 去重）：同 URL 数秒内多次
/// `get`/`get_silent` 触发多次下载时，仅首个下载真正执行，其余跳过（陈旧守卫仅
/// 在下载完成后校验，无法拦截并行重复）。
static FAVICON_DOWNLOADING: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashSet<String>>,
> = std::sync::OnceLock::new();

fn favicon_downloading() -> &'static std::sync::Mutex<std::collections::HashSet<String>> {
    FAVICON_DOWNLOADING.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()))
}

/// 退避短路判定（与预览端 `backedOff` 同构）：无成功记录（`last_ok_at == 0`）
/// 且仍在退避窗口（`now < next_retry_at`）→ 后台不再静默抓取。
/// 有成功记录的条目由缓存命中/TTL 语义管辖，backoff 不介入。
fn silent_backoff_active(e: &SiteMetaCacheEntry, now_ms: i64) -> bool {
    e.last_ok_at == 0 && now_ms < e.next_retry_at
}

/// 条目是否已有可显示图标（外部 URL 或内联 data-URI）。
/// 与 `silent_cache_hit` 关注点不同：后者表达「可直接返回」（有效标题 **或** 非空
/// `favicon_url`），本函数表达「有任何可显示图标」（`favicon_url` **或** data-URI）。
fn has_favicon(e: &SiteMetaCacheEntry) -> bool {
    !e.favicon_url.is_empty() || !e.favicon_data_uri.is_empty()
}

/// 无图标条目的补抓冷却（per cache key）：标题-only 条目在 `get` 缓存命中与显式
/// 刷新时会各触发一次静默补抓；冷却避免同一会话对无图标站点反复创建 WebView。
static FAVICON_LESS_REFETCH_COOLDOWN: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>,
> = std::sync::OnceLock::new();

fn favicon_less_refetch_cooldown()
-> &'static std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>> {
    FAVICON_LESS_REFETCH_COOLDOWN
        .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

const FAVICON_LESS_REFETCH_COOLDOWN_MS: u64 = 10 * 60 * 1000;

/// 检查并记录该 cache key 的无图标补抓尝试：冷却期内返回 false（跳过本次）。
fn favicon_less_refetch_allowed(key: &str) -> bool {
    let now = std::time::Instant::now();
    let mut map = favicon_less_refetch_cooldown().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&last) = map.get(key) {
        if now.duration_since(last).as_millis() < FAVICON_LESS_REFETCH_COOLDOWN_MS as u128 {
            return false;
        }
    }
    // 过期/超限清理：避免长会话按访问 URL 无界增长。
    map.retain(|_, last| {
        now.duration_since(*last).as_millis() < FAVICON_LESS_REFETCH_COOLDOWN_MS as u128 * 2
    });
    if map.len() >= 2000 {
        if let Some(oldest) = map.iter().min_by_key(|(_, last)| **last).map(|(k, _)| k.clone()) {
            map.remove(&oldest);
        }
    }
    map.insert(key.to_string(), now);
    true
}

/// 冷却表键：与站点元数据缓存同口径（`get` 与 `warmup` 必须命中同一条记录，
/// 否则 `https://a.com/p/` 与 `https://a.com/p` 会各抓一次）。
fn favicon_less_refetch_key(url: &str) -> String {
    adl_browser::normalize_cache_key(url)
}

/// warmup 目标判定（纯函数）：
/// - 无条目 → 抓（首次预热）；
/// - 退避期墓碑 → 跳过（失败退避与预览端同构）；
/// - 标题不成立且 `favicon_url` 为空 → 抓（HTTP 只补图标、不写标题，即便已有 data-URI 也会抓）；
/// - 有效缓存（`silent_cache_hit`）但没有任何图标 → 仍抓（标题-only 条目补 favicon）。
///   这与预览端不再把「有标题」当有效命中一致；但预览端另有 `META_TTL_MS` 到期重抓
///   （有图标也会重抓），桌面端本轮未引入 TTL 语义，此处只对齐「标题-only」这一条；
/// - 有效缓存且已有图标 → 跳过。
fn warmup_target_allowed(e: Option<&SiteMetaCacheEntry>, url: &str, now_ms: i64) -> bool {
    match e {
        None => true,
        Some(entry) if silent_backoff_active(entry, now_ms) => false,
        Some(entry) if !silent_cache_hit(entry, url) => true,
        Some(entry) => !has_favicon(entry),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 缓存命中判定：缓存条目含有效标题（非空且过 unsafe/placeholder 检查）或非空
/// favicon 视为有效缓存 → 可直接返回（零 WebView 创建）。
fn silent_cache_hit(e: &SiteMetaCacheEntry, url: &str) -> bool {
    let has_good_title =
        !e.title.is_empty() && !is_unsafe_title(&e.title) && !is_placeholder_title(&e.title, url);
    has_good_title || !e.favicon_url.is_empty()
}

/// 标题启发式：真实（非空、非占位标题、非反爬/验证码）标题才算有效。
fn silent_title_ok(title: &str, url: &str) -> bool {
    !title.is_empty() && !is_placeholder_title(title, url) && !is_unsafe_title(title)
}

/// Search-result, human-verification, and consent pages are not metadata
/// targets. Fetching them with the crawler UA adds a programmatic request to
/// the exact page the user is opening (the visible tab already reports its own
/// title/favicon). This deny-list is independent of robots.txt reachability.
fn is_search_or_challenge_url(parsed: &url::Url) -> bool {
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let path = parsed.path().to_ascii_lowercase();

    let google = matches!(host.as_str(), "google.com" | "www.google.com");
    if google && (path.starts_with("/search") || path.starts_with("/sorry")) {
        return true;
    }
    let bing = matches!(host.as_str(), "bing.com" | "www.bing.com" | "cn.bing.com");
    if bing && path.starts_with("/search") {
        return true;
    }
    let baidu = matches!(host.as_str(), "baidu.com" | "www.baidu.com");
    if baidu && path.starts_with("/s") {
        return true;
    }
    let sogou = matches!(host.as_str(), "sogou.com" | "www.sogou.com");
    if sogou && path.starts_with("/web") {
        return true;
    }
    let so = matches!(host.as_str(), "so.com" | "www.so.com");
    if so && path.starts_with("/s") {
        return true;
    }
    let ddg = matches!(host.as_str(), "duckduckgo.com" | "www.duckduckgo.com");
    if ddg
        && parsed.query().is_some_and(|query| {
            query.split('&').any(|part| part.starts_with("q=") || part.starts_with("query="))
        })
    {
        return true;
    }
    false
}

/// Download-URL extension list shared with the frontend `isDownloadUrl`
/// helper. Only the extension is matched so `/download/` paths stay valid pages.
static DOWNLOAD_EXTENSIONS: &[&str] = &[
    "exe", "msi", "dmg", "pkg", "deb", "rpm", "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "pdf",
    "apk", "ipa", "iso", "img", "cab", "msix", "appx", "bat", "cmd", "ps1", "scr", "com", "pif",
    "vbs", "wsf", "hta", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "csv", "rtf", "odt", "ods",
    "odp", "key", "mp3", "mp4", "avi", "mkv", "mov", "wmv", "flv", "webm", "ogg", "wav", "flac",
    "aac", "wma", "ttf", "otf", "woff", "woff2", "eot", "svg",
];

fn has_download_extension(url: &url::Url) -> bool {
    let path = url.path().to_lowercase();
    DOWNLOAD_EXTENSIONS.iter().any(|ext| {
        path.len() > ext.len() + 1
            && path.as_bytes()[path.len() - ext.len() - 1] == b'.'
            && path.ends_with(ext)
    })
}

/// 解析 HTML 属性值（大小写不敏感；允许 `attr = "value"` 的空格）。
fn extract_html_attr(tag: &str, attr: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = attr.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut search_from = 0usize;
    while let Some(pos) = lower[search_from..].find(&needle) {
        let name_pos = search_from + pos;
        let before = lower[..name_pos].chars().next_back();
        if !matches!(before, None | Some(' ' | '\t' | '\n' | '\r' | '<')) {
            search_from = name_pos + needle.len();
            continue;
        }
        let mut i = name_pos + needle.len();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            search_from = i;
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            return None;
        }
        let quote = bytes[i];
        if quote != b'"' && quote != b'\'' {
            let start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                i += 1;
            }
            return Some(tag[start..i].to_string());
        }
        let start = i + 1;
        let end = tag[start..].find(quote as char)? + start;
        return Some(tag[start..end].to_string());
    }
    None
}

fn decode_html_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ")
}

fn extract_html_title(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    if let Some(start) = lower.find("<title") {
        if let Some(gt) = lower[start..].find('>') {
            let content_start = start + gt + 1;
            if let Some(end) = lower[content_start..].find("</title>") {
                let title = html[content_start..content_start + end].trim();
                return decode_html_entities(title).chars().take(200).collect();
            }
        }
    }
    // og:title 兜底
    let mut offset = 0usize;
    while let Some(pos) = lower[offset..].find("<meta") {
        let tag_start = offset + pos;
        let Some(tag_end) = lower[tag_start..].find('>') else { break };
        let tag = &html[tag_start..tag_start + tag_end];
        let property = extract_html_attr(tag, "property").unwrap_or_default();
        if property.eq_ignore_ascii_case("og:title") {
            if let Some(content) = extract_html_attr(tag, "content") {
                return decode_html_entities(content.trim()).chars().take(200).collect();
            }
        }
        offset = tag_start + tag_end + 1;
    }
    String::new()
}

fn extract_icon_url(html: &str, page_url: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let base = url::Url::parse(page_url).ok()?;
    let mut offset = 0usize;
    while let Some(pos) = lower[offset..].find("<link") {
        let tag_start = offset + pos;
        let tag_end = lower[tag_start..].find('>')? + tag_start;
        let tag = &html[tag_start..tag_end];
        let rel = extract_html_attr(tag, "rel").unwrap_or_default();
        if rel.to_ascii_lowercase().contains("icon") {
            if let Some(href) = extract_html_attr(tag, "href") {
                let href = href.trim();
                if !href.is_empty() {
                    if let Ok(resolved) = base.join(href) {
                        return Some(resolved.to_string());
                    }
                }
            }
        }
        offset = tag_end + 1;
    }
    None
}

fn origin_favicon_url(page_url: &str) -> Option<String> {
    let parsed = url::Url::parse(page_url).ok()?;
    let host = parsed.host_str()?;
    let port = parsed.port().map(|value| format!(":{value}")).unwrap_or_default();
    Some(format!("{}://{host}{port}/favicon.ico", parsed.scheme()))
}

fn is_private_http_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::IpAddr>().is_ok()
        || (host.len() == 1 && host.as_bytes()[0].is_ascii_alphabetic())
}

/// 解析 robots.txt 分组（RFC 9309 子集，与预览端 `crawlerRobots.parseRobotsTxt` 同构）：
/// 注释只剥到行尾、空行不结束分组；`User-agent` 在已有规则后开新组；无前缀的
/// `Allow`/`Disallow` 归入 `*` 组。
#[derive(Default)]
struct RobotsGroup {
    user_agents: Vec<String>,
    allow: Vec<String>,
    disallow: Vec<String>,
}

fn parse_robots_txt(raw: &str) -> Vec<RobotsGroup> {
    let mut groups: Vec<RobotsGroup> = Vec::new();
    let mut current: Option<RobotsGroup> = None;
    for raw_line in raw.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((field, value)) = line.split_once(':') else { continue };
        let field = field.trim().to_ascii_lowercase();
        // 单条规则字符上限：防止超长 Disallow 让下面的 DP 分配膨胀。
        let value: String = value.trim().chars().take(MAX_ROBOTS_RULE_CHARS).collect();
        let value = value.as_str();
        match field.as_str() {
            "user-agent" => {
                let has_rules =
                    current.as_ref().is_some_and(|g| !g.allow.is_empty() || !g.disallow.is_empty());
                if has_rules {
                    if let Some(group) = current.take() {
                        groups.push(group);
                    }
                }
                current
                    .get_or_insert_with(RobotsGroup::default)
                    .user_agents
                    .push(value.to_string());
            },
            "allow" if !value.is_empty() => current
                .get_or_insert_with(|| RobotsGroup {
                    user_agents: vec!["*".to_string()],
                    ..RobotsGroup::default()
                })
                .allow
                .push(value.to_string()),
            "disallow" if !value.is_empty() => current
                .get_or_insert_with(|| RobotsGroup {
                    user_agents: vec!["*".to_string()],
                    ..RobotsGroup::default()
                })
                .disallow
                .push(value.to_string()),
            _ => {},
        }
    }
    if let Some(group) = current {
        groups.push(group);
    }
    groups
}

/// robots.txt 解析上限：正文 64KB、单条规则 512 字符。恶意/损坏站点不能让
/// 常驻桌面进程为 DP 匹配分配 GB 级内存。
const MAX_ROBOTS_BODY: usize = 64 * 1024;
const MAX_ROBOTS_RULE_CHARS: usize = 512;
const MAX_ROBOTS_DP_CELLS: usize = 250_000;

/// 通配符模式（`*` 任意串、尾部 `$` 锚定）的最长前缀匹配长度；不匹配返回 None。
/// 与预览端 `longestMatch` 的 DP 语义一致。
#[allow(clippy::needless_range_loop)] // DP 表按行列下标推进，迭代器形式反而难读。
fn robots_longest_match(pattern: &str, path: &str) -> Option<usize> {
    let anchored = pattern.ends_with('$');
    let core = if anchored { &pattern[..pattern.len() - 1] } else { pattern };
    let pat: Vec<char> = core.chars().collect();
    let self_chars: Vec<char> = path.chars().collect();
    // 乘积上限保护：正常规则（≤512 字符 + 短路径）远低于阈值。
    if pat.len().saturating_mul(self_chars.len()) > MAX_ROBOTS_DP_CELLS {
        return None;
    }
    let mut dp = vec![vec![false; self_chars.len() + 1]; pat.len() + 1];
    dp[0][0] = true;
    for i in 1..=pat.len() {
        if pat[i - 1] == '*' {
            for j in 0..=self_chars.len() {
                if dp[i - 1][j] {
                    dp[i][j] = true;
                }
            }
            for j in 1..=self_chars.len() {
                if dp[i][j - 1] {
                    dp[i][j] = true;
                }
            }
        } else {
            for j in 1..=self_chars.len() {
                if dp[i - 1][j - 1] && pat[i - 1] == self_chars[j - 1] {
                    dp[i][j] = true;
                }
            }
        }
    }
    if anchored {
        return dp[pat.len()][self_chars.len()].then_some(self_chars.len());
    }
    (0..=self_chars.len()).rev().find(|&j| dp[pat.len()][j])
}

/// robots 判定（与预览端 `crawlerRobots.isAllowed` 同语义）：
/// 精确 UA 分组优先、否则 `*`；`Allow`/`Disallow` 取最长匹配，等长时 Allow 胜。
fn robots_allows(robots: &str, user_agent: &str, path: &str) -> bool {
    let groups = parse_robots_txt(robots);
    let token = user_agent.split('/').next().unwrap_or(user_agent).trim();
    let group = groups
        .iter()
        .find(|g| g.user_agents.iter().any(|ua| ua.eq_ignore_ascii_case(token)))
        .or_else(|| groups.iter().find(|g| g.user_agents.iter().any(|ua| ua == "*")));
    let Some(group) = group else { return true };
    let path = if path.is_empty() { "/" } else { path };
    let allow_max =
        group.allow.iter().filter_map(|pattern| robots_longest_match(pattern, path)).max();
    let disallow_max =
        group.disallow.iter().filter_map(|pattern| robots_longest_match(pattern, path)).max();
    match (allow_max, disallow_max) {
        (None, None) => true,
        (None, Some(_)) => false,
        (Some(_), None) => true,
        (Some(allow), Some(disallow)) => allow >= disallow,
    }
}

static ROBOTS_CACHE: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, Vec<String>>>,
> = std::sync::OnceLock::new();

/// robots 正文封顶并按行切分（纯函数：便于用超长正文验证上限）。
fn robots_lines_from_body(mut body: Vec<u8>) -> Vec<String> {
    if body.len() > MAX_ROBOTS_BODY {
        body.truncate(MAX_ROBOTS_BODY);
    }
    trim_incomplete_utf8_tail(&mut body);
    String::from_utf8_lossy(&body).lines().take(500).map(str::to_string).collect()
}

async fn robots_allows_url(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else { return true };
    let Some(host) = parsed.host_str() else { return true };
    if is_private_http_host(host) {
        return true;
    }
    let origin = format!(
        "{}://{}{}",
        parsed.scheme(),
        host,
        parsed.port().map(|port| format!(":{port}")).unwrap_or_default()
    );
    let cache =
        ROBOTS_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    if let Some(lines) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&origin) {
        return robots_allows(&lines.join("\n"), USER_AGENT, parsed.path());
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(2))
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::limited(3))
        .build();
    let Ok(client) = client else { return true };
    let robots_url = format!("{origin}/robots.txt");
    let lines = match client.get(&robots_url).send().await {
        Ok(response) if response.status().is_success() => {
            let mut body = Vec::with_capacity(MAX_ROBOTS_BODY);
            let mut stream = response.bytes_stream();
            while let Some(chunk) = stream.next().await {
                let Ok(chunk) = chunk else { break };
                body.extend_from_slice(&chunk);
                if body.len() >= MAX_ROBOTS_BODY {
                    body.truncate(MAX_ROBOTS_BODY);
                    trim_incomplete_utf8_tail(&mut body);
                    break;
                }
            }
            robots_lines_from_body(body)
        },
        _ => Vec::new(),
    };
    let allowed = robots_allows(&lines.join("\n"), USER_AGENT, parsed.path());
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if !guard.contains_key(&origin) && guard.len() >= 500 {
        if let Some(oldest) = guard.keys().next().cloned() {
            guard.remove(&oldest);
        }
    }
    guard.insert(origin, lines);
    allowed
}

/// 截断点可能落在多字节字符中间：仅当尾部是「不完整字符」时回退到字符边界；
/// 页面本身含非法字节（GBK 等）时保留原样，由解码步骤判定。
fn trim_incomplete_utf8_tail(buffer: &mut Vec<u8>) {
    if let Err(error) = std::str::from_utf8(buffer) {
        if error.error_len().is_none() {
            buffer.truncate(error.valid_up_to());
        }
    }
}

/// 从 HTML 字节解码标题：仅接受合法 UTF-8，并过滤占位/反爬标题。
fn decode_html_title(bytes: &[u8], url: &str) -> Option<String> {
    let html = std::str::from_utf8(bytes).ok()?;
    let raw = extract_html_title(html);
    silent_title_ok(&raw, url).then_some(raw)
}

/// 解析已截断的 HTML 字节（标题 + 图标）。内部再对齐一次 UTF-8 尾字节，
/// 让截断/解码走同一条路径（`parse_html_meta_trims_half_char_and_rejects_gbk` 覆盖）。
fn parse_html_meta(mut buffer: Vec<u8>, url: &str, final_url: &url::Url) -> (String, String) {
    trim_incomplete_utf8_tail(&mut buffer);
    let title = decode_html_title(&buffer, url).unwrap_or_default();
    let html = String::from_utf8_lossy(&buffer);
    // 相对图标按重定向后的最终 URL 解析（短链 / http→https / 目录跳转）。
    let favicon = extract_icon_url(&html, final_url.as_str())
        .or_else(|| origin_favicon_url(final_url.as_str()))
        .unwrap_or_default();
    (title, favicon)
}

/// HTTP 元数据抓取（不做 WebView）：HTML 前 64KB 解析 title / link icon，
/// 图标 URL 缺失时回退 `{origin}/favicon.ico`。失败返回 None，由调用方落失败墓碑。
async fn fetch_page_meta_http(url: &str) -> Option<PageMeta> {
    let parsed = url::Url::parse(url).ok()?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return None;
    }
    if is_search_or_challenge_url(&parsed) {
        return None;
    }
    // 安装包/压缩包等下载目标没有可解析的页面元数据；GET 安装包只会消耗带宽。
    if has_download_extension(&parsed) {
        return None;
    }
    if !robots_allows_url(parsed.as_str()).await {
        return None;
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .ok()?;
    let response = client
        .get(parsed.clone())
        .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml")
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let final_url = response.url().clone();
    // 响应不整包读入：只保留解析所需的 64KB（不依赖 Content-Length）。
    let mut stream = response.bytes_stream();
    let mut buffer = Vec::with_capacity(64 * 1024);
    while let Some(chunk) = stream.next().await {
        let Ok(chunk) = chunk else { break };
        buffer.extend_from_slice(&chunk);
        if buffer.len() >= 64 * 1024 {
            buffer.truncate(64 * 1024);
            // 截断点可能落在多字节字符中间：回退到最近字符边界，避免正常 UTF-8
            // 页面因尾部半个字符被误判为「非 UTF-8」而丢标题。
            trim_incomplete_utf8_tail(&mut buffer);
            break;
        }
    }
    // 只有真正的非法 UTF-8（GBK/Shift-JIS 等）才丢弃标题；截断已对齐字符边界。
    // 反爬/验证码页与占位标题也不返回给调用方（新建书签、显式刷新都消费该返回值）。
    let (title, favicon) = parse_html_meta(buffer, url, &final_url);
    if title.is_empty() && favicon.is_empty() {
        return None;
    }
    Some(PageMeta {
        title,
        favicon,
        url: url.to_string(),
        favicon_data_uri: String::new(),
        source: META_SOURCE_HTTP.to_string(),
    })
}

/// Metadata fetch without a desktop browser webview: uses the shared HTTP
/// metadata path (cache write + favicon data-URI backfill happen inside
/// `fetch_and_store_http_meta`). Returns an empty `PageMeta` on failure.
async fn fetch_meta_via_http(
    app: &tauri::AppHandle,
    state: &AppState,
    url: &str,
) -> Result<PageMeta, AppError> {
    let svc = state.browser_manager.page_meta_service().clone();
    Ok(fetch_and_store_http_meta(app, svc, url).await.unwrap_or_else(|| empty_page_meta(url)))
}

#[tauri::command]
pub async fn browser_page_meta_get_silent(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> Result<IpcResult<PageMeta>, CommandError> {
    tracing::debug!(url = %url, "[ADL-META] browser_page_meta_get_silent: ENTER (tauri IPC hit)");
    match fetch_meta_via_http(&app, &state, &url).await {
        Ok(page_meta) => {
            let src = if page_meta.source.is_empty() {
                META_SOURCE_COM
            } else {
                page_meta.source.as_str()
            };
            emit_page_meta_updated(&app, &page_meta, src);
            tracing::debug!(
                url = %url,
                title_len = page_meta.title.len(),
                title = %page_meta.title,
                favicon_len = page_meta.favicon.len(),
                data_uri_len = page_meta.favicon_data_uri.len(),
                "[ADL-META] browser_page_meta_get_silent: OK"
            );
            Ok(ipc(Ok(page_meta)))
        },
        Err(e) => {
            tracing::error!(url = %url, error = %e, "[ADL-META] browser_page_meta_get_silent: FAILED");
            Err(e.into())
        },
    }
}

/// 浏览器标签命令队列：每个 `tab_id` 持有独立的异步 gate，同标签页的命令按
/// invoke 到达顺序串行执行，避免旧 bounds 晚到覆盖新 bounds。
/// 不同标签页的 gate 相互独立，可并行推进。
static BROWSER_TAB_CMD_LOCKS: LazyLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 跨标签页 / 全局操作的串行 gate（主题切换、agent intercept 等）。
static BROWSER_GLOBAL_CMD_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn tab_cmd_lock_map() -> std::sync::MutexGuard<'static, HashMap<String, Arc<tokio::sync::Mutex<()>>>>
{
    BROWSER_TAB_CMD_LOCKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn tab_cmd_lock(tab_id: &str) -> Arc<tokio::sync::Mutex<()>> {
    tab_cmd_lock_map()
        .entry(tab_id.to_owned())
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .clone()
}

fn remove_tab_cmd_lock_entry(tab_id: &str, lock: &Arc<tokio::sync::Mutex<()>>) {
    let mut map = tab_cmd_lock_map();
    if map.get(tab_id).is_some_and(|current| Arc::ptr_eq(current, lock)) {
        map.remove(tab_id);
    }
}

struct TabCmdLockCleanup {
    tab_id: String,
    lock: Arc<tokio::sync::Mutex<()>>,
}

impl Drop for TabCmdLockCleanup {
    fn drop(&mut self) {
        remove_tab_cmd_lock_entry(&self.tab_id, &self.lock);
    }
}

async fn spawn_blocking_browser<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(f).await.map_err(|e| format!("spawn_blocking failed: {e}"))
}

async fn spawn_blocking_command<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, CommandError> {
    spawn_blocking_browser(f)
        .await
        .map_err(|message| CommandError::from(AppError::Internal(message)))
}

async fn serial_browser_cmd_for_tab_inner<T: Send + 'static>(
    tab_id: String,
    release_entry_on_exit: bool,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, CommandError> {
    let lock = tab_cmd_lock(&tab_id);
    let _guard = lock.lock().await;
    let _cleanup =
        release_entry_on_exit.then(|| TabCmdLockCleanup { tab_id, lock: Arc::clone(&lock) });
    spawn_blocking_command(f).await
}

/// 按 `tab_id` 获取对应 gate，并在 blocking 线程执行命令。
pub(crate) async fn serial_browser_cmd_for_tab<T: Send + 'static>(
    tab_id: impl Into<String>,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, CommandError> {
    serial_browser_cmd_for_tab_inner(tab_id.into(), false, f).await
}

/// 在标签页 gate 内执行命令，并在命令完成或任务被 drop 时移除该 `tab_id` 的映射项。
/// 映射项在仍持有 gate 时移除；此前已在该 gate 上排队的命令继续经由旧 gate 串行，
/// 清理之后到达的同 `tab_id` 命令会创建新的 gate。清理守卫在取得 gate 后创建，
/// 排队等待期间取消的任务不触发守卫。
pub(crate) async fn serial_browser_cmd_for_tab_and_cleanup<T: Send + 'static>(
    tab_id: impl Into<String>,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, CommandError> {
    serial_browser_cmd_for_tab_inner(tab_id.into(), true, f).await
}

/// 在独立的全局 gate 上执行跨标签页 / 全局浏览器命令；join 失败返回
/// `spawn_blocking failed: ...` 文本。
pub(crate) async fn serial_browser_global_cmd<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let _guard = BROWSER_GLOBAL_CMD_LOCK.lock().await;
    spawn_blocking_browser(f).await
}

#[cfg(test)]
pub(crate) fn tab_cmd_lock_registered(tab_id: &str) -> bool {
    tab_cmd_lock_map().contains_key(tab_id)
}

#[tauri::command]
pub async fn browser_site_meta_get_all(
    state: State<'_, AppState>,
) -> Result<IpcResult<HashMap<String, adl_browser::SiteMetaCacheEntry>>, CommandError> {
    let store = state.browser_manager.site_meta_cache().clone();
    tokio::task::spawn_blocking(move || ipc(store.get_all()))
        .await
        .map_err(|e| CommandError::from(AppError::Internal(format!("spawn_blocking failed: {e}"))))
}

#[tauri::command]
pub async fn browser_site_meta_clear(
    state: State<'_, AppState>,
) -> Result<IpcResult<()>, CommandError> {
    let store = state.browser_manager.site_meta_cache().clone();
    let service = state.browser_manager.page_meta_service().clone();
    spawn_blocking_command(move || {
        let count = store.count().unwrap_or(0);
        // 经 PageMetaService::clear 清空：仅清 store 会留下会话内 peek 命中陈旧内存条目的窗口。
        let result = service.clear();
        if result.is_ok() {
            tracing::info!(cleared = count, "browser_site_meta_clear: site meta cache cleared");
        }
        ipc(result)
    })
    .await
}

#[tauri::command]
pub async fn browser_site_meta_upsert(
    state: State<'_, AppState>,
    entries: HashMap<String, adl_browser::SiteMetaCacheEntry>,
) -> Result<IpcResult<()>, CommandError> {
    let service = state.browser_manager.page_meta_service().clone();
    spawn_blocking_command(move || {
        let count = entries.len();
        let result = service.upsert(&entries);
        if result.is_ok() {
            tracing::info!(count, "browser_site_meta_upsert: site meta cache upserted");
        }
        ipc(result)
    })
    .await
}

#[tauri::command]
pub async fn browser_site_meta_remove(
    state: State<'_, AppState>,
    urls: Vec<String>,
) -> Result<IpcResult<()>, CommandError> {
    let service = state.browser_manager.page_meta_service().clone();
    spawn_blocking_command(move || {
        let count = urls.len();
        let result = service.remove(&urls);
        if result.is_ok() {
            tracing::info!(count, "browser_site_meta_remove: site meta cache removed");
        }
        ipc(result)
    })
    .await
}

#[tauri::command]
pub async fn browser_page_meta_get(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
    force: Option<bool>,
) -> Result<IpcResult<PageMeta>, CommandError> {
    let svc = state.browser_manager.page_meta_service();
    // 静默主路径：缓存优先（零 WebView）。命中有效缓存（有效标题或非空 favicon）
    // 直接返回；`force=true` 绕过缓存。Tauri 桌面应用只用 WebView2 静默渲染抓取，
    // 不再保留任何 HTTP 爬虫回退。
    if !force.unwrap_or(false) {
        if let Some(e) = svc.peek(&url) {
            // 退避期中的墓碑条目（从未成功过且仍在 next_retry_at 窗口）：不创建
            // WebView，直接返回空 meta；不 emit——避免空 meta 广播清空前端镜像。
            if !silent_cache_hit(&e, &url) && silent_backoff_active(&e, now_ms()) {
                return Ok(ipc(Ok(PageMeta { url: url.clone(), ..PageMeta::default() })));
            }
            if silent_cache_hit(&e, &url) {
                // 标题-only 缓存（无任何图标）：命中仍即时返回，但后台补抓一次
                // 静默渲染补上 favicon 并广播自愈。否则该 URL 的图标会永久停在
                // 兜底首字母，只能靠用户手动「刷新网站图标与标题」。
                let needs_favicon_refetch = !has_favicon(&e);
                let meta = PageMeta {
                    title: e.title,
                    favicon: e.favicon_url,
                    favicon_data_uri: e.favicon_data_uri,
                    url: url.clone(),
                    source: e.title_source,
                };
                let src =
                    if meta.source.is_empty() { META_SOURCE_COM } else { meta.source.as_str() };
                emit_page_meta_updated(&app, &meta, src);
                // 缓存命中但缺 data-URI（重启后 / 此前下载与退出竞态）：后台补全，
                // 使可见标签的防盗链 favicon 不再长期停留在兜底图标（去重/冷却/信号量兜底）。
                if !meta.favicon.is_empty() && meta.favicon_data_uri.is_empty() {
                    let cache_key = meta.url.clone();
                    let favicon_url = meta.favicon.clone();
                    let req_url = url.clone();
                    let svc_backfill = state.browser_manager.page_meta_service().clone();
                    spawn_favicon_download(&app, svc_backfill, cache_key, favicon_url, req_url);
                } else if needs_favicon_refetch
                    && favicon_less_refetch_allowed(&favicon_less_refetch_key(&url))
                {
                    spawn_meta_refetch(&app, url.clone());
                }
                return Ok(ipc(Ok(meta)));
            }
        }
    }
    let meta = fetch_meta_via_http(&app, &state, &url).await?;
    let src = if meta.source.is_empty() { META_SOURCE_HTTP } else { meta.source.as_str() };
    emit_page_meta_updated(&app, &meta, src);
    Ok(ipc(Ok(meta)))
}

/// HTTP 抓取 + 缓存写入 + 图标 data-URI 补全 + 广播。供命令与显式 warmup 复用。
async fn fetch_and_store_http_meta(
    app: &tauri::AppHandle,
    svc: std::sync::Arc<PageMetaService>,
    url: &str,
) -> Option<PageMeta> {
    let Some(mut meta) = fetch_page_meta_http(url).await else {
        if let Err(error) = svc.note_failure_async(url).await {
            tracing::debug!(url = %url, error = %error, "page_meta_fetch_http: note_failure failed");
        }
        return None;
    };
    let incoming_favicon = meta.favicon.clone();
    // 静态 HTTP 标题不得覆盖渲染期 COM 标题（SPA 静态 title 常是站点名）。
    // 这里只上报图标；标题仅在返回值里供「新建书签」等显式入口使用，不落缓存。
    if let Err(error) = svc.report(url, "", &meta.favicon, META_SOURCE_HTTP).await {
        tracing::debug!(url = %url, error = %error, "page_meta_fetch_http: report failed");
    }
    let key = adl_browser::normalize_cache_key(url);
    let Some(entry) = svc.peek(&key) else {
        return Some(meta);
    };
    meta.favicon = entry.favicon_url.clone();
    meta.favicon_data_uri = entry.favicon_data_uri.clone();
    // 只有质量门控真正采纳了本次图标 URL 才下载，且下载放后台（旧路径的
    // in-flight 去重/冷却/陈旧守卫都在 spawn_favicon_download 内）。
    if !entry.favicon_url.is_empty()
        && entry.favicon_url == incoming_favicon
        && entry.favicon_data_uri.is_empty()
    {
        spawn_favicon_download(
            app,
            svc.clone(),
            url.to_string(),
            entry.favicon_url.clone(),
            url.to_string(),
        );
    }
    // 只广播图标：空标题让前端保留现有标题，避免 HTTP 静态标题覆盖渲染标题。
    let mut broadcast_entry = entry.clone();
    broadcast_entry.title.clear();
    broadcast_entry.title_source.clear();
    emit_page_meta_updated_raw(app, url, &broadcast_entry, META_SOURCE_HTTP);
    Some(meta)
}

/// HTTP-first 元数据抓取（无 WebView）：启动不再批量预热；书签/标签的缺图标补齐
/// 先走本条。显式刷新/可见标签可再调用 `browser_page_meta_refresh` 回退静默 WebView。
#[tauri::command]
pub async fn browser_page_meta_fetch_http(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> Result<IpcResult<PageMeta>, CommandError> {
    let svc = state.browser_manager.page_meta_service();
    let meta = fetch_and_store_http_meta(&app, svc.clone(), &url)
        .await
        .unwrap_or_else(|| PageMeta { url: url.clone(), ..PageMeta::default() });
    Ok(ipc(Ok(meta)))
}

#[tauri::command]
pub async fn browser_page_meta_report(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
    title: String,
    favicon: String,
    source: String,
) -> Result<IpcResult<bool>, CommandError> {
    let svc = state.browser_manager.page_meta_service();
    let changed = svc.report(&url, &title, &favicon, &source).await?;
    if changed {
        if let Some(e) = svc.peek(&url) {
            emit_page_meta_updated_raw(&app, &url, &e, &source);
        }
    }
    Ok(ipc(Ok(changed)))
}

#[tauri::command]
pub async fn browser_page_meta_refresh(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> Result<IpcResult<PageMeta>, CommandError> {
    // 刷新强制重新抓取：桌面浏览器 WebView2 移除后走 HTTP 元数据路径。
    let meta = fetch_meta_via_http(&app, &state, &url).await?;
    let src = if meta.source.is_empty() { META_SOURCE_HTTP } else { meta.source.as_str() };
    emit_page_meta_updated(&app, &meta, src);
    Ok(ipc(Ok(meta)))
}

#[tauri::command]
pub async fn browser_page_meta_warmup(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    urls: Vec<String>,
) -> Result<IpcResult<()>, CommandError> {
    // 输入验证：URL 数量超过下方代码中的上限时返回 InvalidInput。
    if urls.len() > 200 {
        return Ok(ipc(Err(AppError::InvalidInput(
            "URL list exceeds maximum length of 200".to_string(),
        ))));
    }
    let svc = state.browser_manager.page_meta_service();
    // 显式批量补齐（不再由启动调用）：HTTP-first，绝不创建隐藏 WebView。
    // 缺图标的条目走 reqwest 抓 HTML + 图标（不写标题）；失败落失败墓碑，下一次按退避窗口跳过。
    if let Err(e) = svc.preload().await {
        tracing::warn!(error = %e, "browser_page_meta_warmup: preload failed (继续，过滤可能偏保守)");
    }
    // 单次批量最多补抓多少个「标题-only」条目。
    const WARMUP_FAVICON_BACKFILL_MAX: usize = 40;
    let mut seen = std::collections::HashSet::new();
    let mut favicon_backfills = 0usize;
    let now = now_ms();
    let targets: Vec<String> = urls
        .into_iter()
        .filter(|u| {
            let key = adl_browser::normalize_cache_key(u);
            if !seen.insert(key.clone()) {
                return false;
            }
            let entry = svc.peek(&key);
            if !warmup_target_allowed(entry.as_ref(), u, now) {
                return false;
            }
            // 仅「已有有效缓存但缺图标」的补抓消耗预算与冷却；首次补齐不设限。
            let is_favicon_backfill =
                entry.as_ref().is_some_and(|e| silent_cache_hit(e, u) && !has_favicon(e));
            if is_favicon_backfill {
                if favicon_backfills >= WARMUP_FAVICON_BACKFILL_MAX
                    || !favicon_less_refetch_allowed(&favicon_less_refetch_key(u))
                {
                    return false;
                }
                favicon_backfills += 1;
            }
            true
        })
        .collect();
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
    let mut handles = Vec::with_capacity(targets.len());
    for url in targets {
        let permit = sem.clone();
        let app = app.clone();
        handles.push(tokio::spawn(async move {
            let _permit = permit.acquire_owned().await.ok()?;
            let g = app.state::<AppState>();
            let svc = g.browser_manager.page_meta_service();
            fetch_and_store_http_meta(&app, svc.clone(), &url).await.map(|_| ())
        }));
    }
    for handle in handles {
        let _ = handle.await;
    }
    Ok(ipc(Ok(())))
}

fn emit_page_meta_updated(app: &tauri::AppHandle, meta: &PageMeta, source: &str) {
    emit_page_meta_updated_raw(
        app,
        &meta.url,
        &adl_browser::SiteMetaCacheEntry {
            title: meta.title.clone(),
            title_source: source.to_string(),
            favicon_url: meta.favicon.clone(),
            favicon_data_uri: meta.favicon_data_uri.clone(),
            fetched_at: 0,
            last_ok_at: 0,
            next_retry_at: 0,
            fail_count: 0,
        },
        source,
    );
}

fn emit_page_meta_updated_raw(
    app: &tauri::AppHandle,
    url: &str,
    e: &adl_browser::SiteMetaCacheEntry,
    source: &str,
) {
    use tauri::Emitter;
    let _ = app.emit(
        "digital-life://page-meta-updated",
        serde_json::json!({
            "url": url, "title": e.title, "faviconUrl": e.favicon_url,
            "faviconDataUri": e.favicon_data_uri, "source": source,
        }),
    );
}

/// Canonical User-Agent for outbound HTTP requests that fetch favicon bytes.
///
/// Mirrors `frontend/src/shared/userAgent.ts` (`USER_AGENT`). Update both
/// locations together — they must stay in sync so Tauri-mode and preview-mode
/// requests appear identical to servers.
const USER_AGENT: &str = "Adlo/1.0 (+https://github.com/K-irito02/Adlo; MetaFetcher)";

use std::collections::HashMap;

/// 统一构造空 PageMeta（抓取无结果时的兜底返回值）。
fn empty_page_meta(url: &str) -> PageMeta {
    PageMeta {
        title: String::new(),
        favicon: String::new(),
        url: url.to_string(),
        favicon_data_uri: String::new(),
        source: String::new(),
    }
}

fn normalized_content_type(raw: &str) -> String {
    raw.split(';').next().unwrap_or("").trim().to_lowercase()
}

/// Favicon body size cap. Must be bounded (each favicon is persisted as a
/// base64 data-URI in the site-meta cache), but generous enough for legitimate
/// multi-resolution .ico / PNG / SVG icons that routinely exceed 64KB.
const MAX_FAVICON_BYTES: usize = 512 * 1024;

/// Magic-byte content sniffing fallback for favicons. Many CDNs serve `.ico` /
/// `.png` without (or with a non-image) `Content-Type`, which would otherwise
/// block data-URI generation. Detect from the decoded body when the declared
/// header is unusable. Returns a stable `image/*` mime or `None` when unknown.
fn sniff_image_content_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a] {
        Some("image/png")
    } else if bytes.len() >= 3 && bytes[..3] == [0xff, 0xd8, 0xff] {
        Some("image/jpeg")
    } else if bytes.len() >= 4 && bytes[..4] == [0x47, 0x49, 0x46, 0x38] {
        Some("image/gif")
    } else if bytes.len() >= 4 && bytes[..4] == [0x00, 0x00, 0x01, 0x00] {
        Some("image/x-icon") // ICO
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.len() >= 2 && &bytes[..2] == b"BM" {
        Some("image/bmp")
    } else {
        None
    }
}

/// Download favicon image bytes as a base64 data-URI. Returns empty string on
/// any failure (network / timeout / non-success / > `MAX_FAVICON_BYTES` /
/// unrecognized image format). Callers must not cache a failed result — the
/// previous cached entry stays intact.
///
/// `referer`（可选）：传入目标页面 URL 以模拟页面内资源加载，规避 CDN 防盗链
/// （如 bilibili `i0.hdslb.com`、runoob `static.char123.com`）的 Referer 校验。
async fn download_favicon_data_uri(
    client: &reqwest::Client,
    favicon_url: &str,
    referer: Option<&str>,
) -> String {
    if favicon_url.is_empty()
        || !favicon_url.starts_with("http://") && !favicon_url.starts_with("https://")
    {
        return String::new();
    }
    let mut req = client.get(favicon_url);
    if let Some(referer) = referer {
        if !referer.is_empty() {
            req = req.header(reqwest::header::REFERER, referer);
        }
    }
    tracing::debug!(
        favicon_url = %favicon_url,
        referer = referer.unwrap_or(""),
        "download_favicon_data_uri: attempt (resolving via backend client)"
    );
    let Ok(resp) = req.send().await else {
        // favicon 是 best-effort：站点无图标 / 证书异常 / 超时都很常见，
        // 被动补齐/批量刷新时会成批出现；用 DEBUG 记录，避免把外部站点问题当应用告警。
        tracing::debug!(
            favicon_url = %favicon_url,
            referer = ?referer,
            "download_favicon_data_uri: request send failed (network/timeout/TLS)"
        );
        return String::new();
    };
    if !resp.status().is_success() {
        tracing::debug!(
            favicon_url = %favicon_url,
            status = resp.status().as_u16(),
            "download_favicon_data_uri: non-success status"
        );
        return String::new();
    }
    // Precheck the declared Content-Length so an oversized favicon is rejected
    // before its body is buffered (bounded memory against hostile/large
    // endpoints). The post-download check remains as the backstop for servers
    // that omit Content-Length.
    let content_length = resp
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<usize>().ok());
    if content_length.is_some_and(|len| len > MAX_FAVICON_BYTES) {
        tracing::debug!(
            favicon_url = %favicon_url,
            content_length,
            "download_favicon_data_uri: Content-Length exceeds MAX_FAVICON_BYTES"
        );
        return String::new();
    }
    // Capture the declared `Content-Type` before the body is consumed (bytes()
    // moves the response); it drives the data-URI mime when usable as an image.
    let declared: Option<String> = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(normalized_content_type)
        .filter(|ct| ct.starts_with("image/"));
    let Ok(bytes) = resp.bytes().await else {
        tracing::debug!(favicon_url = %favicon_url, "download_favicon_data_uri: read body failed");
        return String::new();
    };
    if bytes.is_empty() || bytes.len() > MAX_FAVICON_BYTES {
        tracing::debug!(
            favicon_url = %favicon_url,
            bytes_len = bytes.len(),
            "download_favicon_data_uri: empty/oversized body"
        );
        return String::new();
    }
    // 兜底：声明头缺失或非 image/* 时，用魔数判定真实格式（很多 CDN 提供
    // .ico/.png 时不带可用 Content-Type，如 kimi.com/favicon.ico）。
    let content_type: String = declared.unwrap_or_else(|| {
        sniff_image_content_type(&bytes).map(str::to_string).unwrap_or_default()
    });
    if content_type.is_empty() {
        tracing::debug!(
            favicon_url = %favicon_url,
            content_type = "(unrecognized by sniffing)",
            "download_favicon_data_uri: unrecognized image format"
        );
        return String::new();
    }
    let data_uri = to_data_uri(&bytes, &content_type);
    tracing::debug!(
        favicon_url = %favicon_url,
        content_type = %content_type,
        bytes_len = bytes.len(),
        "download_favicon_data_uri: SUCCESS"
    );
    data_uri
}

fn to_data_uri(bytes: &[u8], content_type: &str) -> String {
    format!("data:{content_type};base64,{}", STANDARD.encode(bytes))
}

/// per-URL 下载冷却窗口：缓存命中缺 data-URI 的重试（重启后 / 此前失败）若每次
/// cache-hit 都触发下载，会对永久无法生成 data-URI 的站点反复打 CDN。窗口内不重复。
static FAVICON_DOWNLOAD_COOLDOWN: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>,
> = std::sync::OnceLock::new();

fn favicon_download_cooldown()
-> &'static std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>> {
    FAVICON_DOWNLOAD_COOLDOWN
        .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

const FAVICON_DOWNLOAD_COOLDOWN_MS: u64 = 60_000;

/// 检查并记录该 URL 的下载尝试：冷却期内返回 false（跳过），否则记录本次尝试时间。
fn favicon_download_cooldown_check(url: &str) -> bool {
    let now = std::time::Instant::now();
    let mut map = favicon_download_cooldown().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&last) = map.get(url) {
        if now.duration_since(last).as_millis() < FAVICON_DOWNLOAD_COOLDOWN_MS as u128 {
            return false;
        }
    }
    map.retain(|_, last| {
        now.duration_since(*last).as_millis() < FAVICON_DOWNLOAD_COOLDOWN_MS as u128 * 2
    });
    if map.len() >= 2000 {
        if let Some(oldest) = map.iter().min_by_key(|(_, last)| **last).map(|(k, _)| k.clone()) {
            map.remove(&oldest);
        }
    }
    map.insert(url.to_string(), now);
    true
}

/// 后台补抓无图标条目的元数据（静默 WebView 渲染 + 图标字节下载）：
/// `get` 命中标题-only 缓存时的自愈入口。完成后广播，前端镜像即时换上真实图标。
///
/// 触发面与预算：仅"已结算成功但一个图标都没有"的条目，且受
/// `FAVICON_LESS_REFETCH_COOLDOWN` 冷却（同一 URL 10 分钟一次）约束。
fn spawn_meta_refetch(app: &tauri::AppHandle, url: String) {
    let app = app.clone();
    tokio::spawn(async move {
        let state = app.state::<AppState>();
        let svc = state.browser_manager.page_meta_service().clone();
        match fetch_and_store_http_meta(&app, svc, &url).await {
            Some(meta) => {
                tracing::debug!(
                    url = %url,
                    favicon_len = meta.favicon.len(),
                    data_uri_len = meta.favicon_data_uri.len(),
                    "spawn_meta_refetch: favicon-less entry refetched"
                );
            },
            None => {
                tracing::debug!(url = %url, "spawn_meta_refetch: HTTP refetch returned no metadata");
            },
        }
    });
}

/// 惯例 favicon 兜底：抓取 `{origin}/favicon.ico` 并写入站点元数据缓存。
///
/// 只在静默渲染完全没拿到图标时调用；下载失败（非图片 / 超时 / 404 / 超限）静默跳过。
/// 与预览端 `previewFetchPageMeta` 的 origin 惯例兜底同语义（双端一致）。
fn spawn_convention_favicon(
    app: tauri::AppHandle,
    svc: Arc<PageMetaService>,
    req_url: String,
    title: String,
) {
    let Some(origin) = url_origin(&req_url) else {
        return;
    };
    let favicon_url = format!("{origin}/favicon.ico");
    // 60s per-origin 冷却：避免同一站点被静默渲染/显式刷新反复探测惯例图标。
    if !favicon_download_cooldown_check(&format!("convention:{favicon_url}")) {
        return;
    }
    tokio::spawn(async move {
        let Ok(_permit) = favicon_download_semaphore().acquire_owned().await else {
            return;
        };
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent(USER_AGENT)
            .redirect(reqwest::redirect::Policy::limited(10))
            .build();
        let Ok(client) = client else {
            return;
        };
        let data_uri = download_favicon_data_uri(&client, &favicon_url, Some(&req_url)).await;
        if data_uri.is_empty() {
            tracing::debug!(
                req_url = %req_url,
                favicon_url = %favicon_url,
                "spawn_convention_favicon: no usable icon at convention path"
            );
            return;
        }
        // `report` 的质量门控只保护 favicon_url 一侧：图标被门控拒绝时 favicon_url
        // 仍是既有（更优）图标。data-URI 必须与它所属的 URL 一致，否则会把惯例图标的
        // 字节配到更优图标上，并被 `should_replace_favicon` 的 `data:` 锁永久固化。
        // 因此回填前复核条目当前 favicon_url（与 `spawn_favicon_download` 的陈旧守卫同口径）。
        if let Err(e) = svc.report(&req_url, &title, &favicon_url, META_SOURCE_COM).await {
            tracing::warn!(url = %req_url, error = %e, "spawn_convention_favicon: report failed");
            return;
        }
        if !svc.peek(&req_url).is_some_and(|e| e.favicon_url == favicon_url) {
            tracing::debug!(
                req_url = %req_url,
                favicon_url = %favicon_url,
                "spawn_convention_favicon: convention icon not adopted (entry kept a better icon)"
            );
            return;
        }
        match svc.update_favicon_data_uri_async(&req_url, &data_uri).await {
            Ok(true) => {
                if let Some(e) = svc.peek(&req_url) {
                    emit_page_meta_updated_raw(&app, &req_url, &e, META_SOURCE_COM);
                }
                tracing::debug!(
                    req_url = %req_url,
                    favicon_url = %favicon_url,
                    data_uri_len = data_uri.len(),
                    "spawn_convention_favicon: convention icon persisted"
                );
            },
            Ok(false) => {},
            Err(e) => {
                tracing::warn!(url = %req_url, error = %e, "spawn_convention_favicon: persist failed");
            },
        }
    });
}

/// `scheme://host[:port]`（仅 http/https）；解析失败返回 `None`。
fn url_origin(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let host = parsed.host_str()?;
    Some(match parsed.port() {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    })
}

/// 后台补全 favicon data-URI（M2 共享入口）：`fetch_silent_meta`（静默渲染后）与
/// `browser_page_meta_get` 缓存命中缺 data-URI 的路径（重启后补全）共用。
///
/// - 并发上限：`FAVICON_DOWNLOAD_SEM`（8 路）限制对 CDN 的并发连接。
/// - per-URL in-flight 去重：`FAVICON_DOWNLOADING` 防止同 URL 并行重复下载。
/// - 冷却窗口：`FAVICON_DOWNLOAD_COOLDOWN` 防止永久失败的 favicon 被反复重试。
/// - 竞态守卫：下载期间条目 favicon 变更则丢弃陈旧 data-URI。
///
/// 完成后持久化 + emit 广播，前端镜像自愈。
fn spawn_favicon_download(
    app: &tauri::AppHandle,
    svc: std::sync::Arc<PageMetaService>,
    cache_key: String,
    favicon_url: String,
    req_url: String,
) {
    // 冷却窗口：窗口内已尝试过（含失败）则跳过，避免 cache-hit 反复触发。
    if !favicon_download_cooldown_check(&favicon_url) {
        tracing::debug!(
            favicon_url = %favicon_url,
            "spawn_favicon_download: within cooldown, skip"
        );
        return;
    }
    let app = app.clone();
    tokio::spawn(async move {
        // 并发上限：同一 URL 多次重叠抓取/大批量 warmup 时限制并发 HTTP 下载。
        let Ok(_permit) = favicon_download_semaphore().acquire_owned().await else {
            return;
        };
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .user_agent(USER_AGENT)
            .redirect(reqwest::redirect::Policy::limited(10))
            .build();
        let Ok(client) = client else {
            tracing::warn!(favicon_url = %favicon_url, "spawn_favicon_download: http client build failed");
            return;
        };
        // per-URL in-flight 去重：同 URL 已有下载在进行则跳过本次（信号量只管总量）。
        if !favicon_downloading()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(favicon_url.clone())
        {
            tracing::debug!(favicon_url = %favicon_url, "spawn_favicon_download: already in flight");
            return;
        }
        // 仅对公有/合法 http(s) CDN 尝试，避免向不可达地址阻塞太久（内部自带超时）。
        let data_uri = download_favicon_data_uri(&client, &favicon_url, Some(&cache_key)).await;
        if data_uri.is_empty() {
            favicon_downloading().lock().unwrap_or_else(|e| e.into_inner()).remove(&favicon_url);
            return;
        }
        // 竞态守卫：下载期间该 URL 可能被重新抓取且 favicon 已更换 → 陈旧下载的
        // data-URI 不得配到新 favicon_url 上（否则被 should_replace_favicon 冻结）。
        if svc.peek(&cache_key).is_some_and(|e| e.favicon_url != favicon_url) {
            tracing::debug!(
                req_url = %req_url,
                cache_key = %cache_key,
                "spawn_favicon_download: stale download dropped (entry favicon changed)"
            );
            favicon_downloading().lock().unwrap_or_else(|e| e.into_inner()).remove(&favicon_url);
            return;
        }
        match svc.update_favicon_data_uri_async(&cache_key, &data_uri).await {
            Ok(true) => {
                tracing::debug!(
                    req_url = %req_url,
                    cache_key = %cache_key,
                    favicon_len = favicon_url.len(),
                    data_uri_len = data_uri.len(),
                    "spawn_favicon_download: data-URI resolved & persisted (background)"
                );
                // 广播回填后的完整条目，前端镜像自愈（替换命令层先行的空 data-URI 事件）。
                if let Some(e) = svc.peek(&cache_key) {
                    emit_page_meta_updated_raw(&app, &cache_key, &e, META_SOURCE_COM);
                }
            },
            Ok(false) => {
                tracing::debug!(
                    req_url = %req_url,
                    cache_key = %cache_key,
                    "spawn_favicon_download: no backfill performed (missing entry or unchanged data-URI)"
                );
            },
            Err(error) => {
                tracing::warn!(
                    req_url = %req_url,
                    cache_key = %cache_key,
                    error = %error,
                    "spawn_favicon_download: persist favicon data-URI failed"
                );
            },
        }
        favicon_downloading().lock().unwrap_or_else(|e| e.into_inner()).remove(&favicon_url);
    });
}

#[cfg(test)]
mod html_meta_tests {
    use super::*;

    #[test]
    fn extracts_title_entities_and_og_fallback() {
        assert_eq!(
            extract_html_title("<html><head><title>A &amp; B</title></head></html>"),
            "A & B"
        );
        assert_eq!(
            extract_html_title(r#"<meta property="og:title" content="OG &quot;T&quot;">"#),
            "OG \"T\""
        );
        assert_eq!(extract_html_title("<html><body>no title</body></html>"), "");
    }

    #[test]
    fn extracts_relative_and_absolute_icon_links() {
        let html = r#"<link rel="shortcut icon" href="/static/favicon.png">"#;
        assert_eq!(
            extract_icon_url(html, "https://example.com/a/b").as_deref(),
            Some("https://example.com/static/favicon.png")
        );
        let svg = r#"<link rel="icon" type="image/svg+xml" href="//cdn.example.com/i.svg">"#;
        assert_eq!(
            extract_icon_url(svg, "https://example.com/").as_deref(),
            Some("https://cdn.example.com/i.svg")
        );
    }

    #[test]
    fn extracts_icon_with_attribute_order_and_single_quotes() {
        let html = r#"<LINK HREF='/favicon.ico' REL='icon'>"#;
        assert_eq!(
            extract_icon_url(html, "https://example.com/").as_deref(),
            Some("https://example.com/favicon.ico")
        );
        let unquoted = r#"<link rel=icon href=/icon.png>"#;
        assert_eq!(
            extract_icon_url(unquoted, "https://example.com/").as_deref(),
            Some("https://example.com/icon.png")
        );
    }

    #[test]
    fn falls_back_to_origin_favicon() {
        assert_eq!(
            origin_favicon_url("https://example.com:8443/path?q=1").as_deref(),
            Some("https://example.com:8443/favicon.ico")
        );
        assert_eq!(origin_favicon_url("not-a-url"), None);
    }

    #[test]
    fn parse_html_meta_trims_half_char_and_rejects_gbk() {
        let final_url = url::Url::parse("https://example.com/").unwrap();
        // 64KB 上限处正好切在「中」的中间：解析入口必须回退尾字节后仍取到标题。
        let mut bytes = "<title>中文标题</title>".as_bytes().to_vec();
        bytes.resize(64 * 1024 - 1, b'a');
        bytes.extend_from_slice(&"中".as_bytes()[..1]);
        let (title, _) = parse_html_meta(bytes, "https://example.com/", &final_url);
        assert_eq!(title, "中文标题");

        // 真实非法 UTF-8（GBK「中文」）不返回标题。
        let (gbk_title, _) = parse_html_meta(
            vec![b'<', b't', 0xD6, 0xD0, 0xCE, 0xC4, b'>'],
            "https://example.com/",
            &final_url,
        );
        assert_eq!(gbk_title, "");
    }

    #[test]
    fn robots_body_cap_ignores_rules_beyond_limit() {
        let mut body = vec![b'a'; MAX_ROBOTS_BODY];
        body.extend_from_slice(b"\nUser-agent: *\nDisallow: /\n");
        let lines = robots_lines_from_body(body);
        // 超过 64KB 的尾部规则被截掉：没有生效的 Disallow。
        assert!(robots_allows(&lines.join("\n"), USER_AGENT, "/x"));
    }

    #[test]
    fn robots_ignores_oversized_rule_without_panic() {
        // 超长 Disallow 被截到上限，DP 乘积守卫兜底；不应 panic/分配爆炸。
        let long_rule = format!("User-agent: *\nDisallow: /{}\n", "a".repeat(2_000_000));
        assert!(robots_allows(&long_rule, USER_AGENT, "/x"));
        // 乘积守卫：能匹配但超过上限的规则按不匹配处理，避免 GB 级分配。
        let long_path = "/".repeat(500);
        assert_eq!(robots_longest_match(&"*".repeat(600), &long_path), None);
        assert_eq!(robots_longest_match(&"*".repeat(10), &long_path), Some(500));
    }

    #[test]
    fn robots_allow_overrides_disallow_by_longest_match() {
        let robots = "User-agent: *\nDisallow: /private\nAllow: /private/public\n";
        assert!(!robots_allows(robots, USER_AGENT, "/private/x"));
        assert!(robots_allows(robots, USER_AGENT, "/private/public/page"));
        assert!(robots_allows(robots, USER_AGENT, "/public"));
        // Disallow: / + Allow: /$ → 首页允许、其余禁止。
        let root = "User-agent: *\nDisallow: /\nAllow: /$\n";
        assert!(robots_allows(root, USER_AGENT, "/"));
        assert!(!robots_allows(root, USER_AGENT, "/docs"));
    }

    #[test]
    fn robots_groups_comments_and_wildcards() {
        // 注释不是分组边界：注释后的 Disallow 仍属于当前分组。
        let commented = "User-agent: *\n# 注释\nDisallow: /private\n";
        assert!(!robots_allows(commented, USER_AGENT, "/private/x"));
        // 通配符与锚定。
        let wildcard = "User-agent: *\nDisallow: /*?*\nDisallow: /*.pdf$\n";
        assert!(!robots_allows(wildcard, USER_AGENT, "/page?q=1"));
        assert!(!robots_allows(wildcard, USER_AGENT, "/a/b.pdf"));
        assert!(robots_allows(wildcard, USER_AGENT, "/a/b.pdfx"));
        // 精确 UA 分组优先于 `*`。
        let other = "User-agent: Googlebot\nDisallow: /\n\nUser-agent: Adlo\nDisallow: /no-adl\n";
        assert!(robots_allows(other, USER_AGENT, "/whatever"));
        assert!(!robots_allows(other, USER_AGENT, "/no-adl/page"));
    }
}

#[cfg(test)]
mod favicon_data_uri_tests {
    use super::*;

    fn sample_meta() -> PageMeta {
        PageMeta {
            title: "T".into(),
            favicon: "https://a.com/favicon.ico".into(),
            url: "https://a.com/".into(),
            favicon_data_uri: String::new(),
            source: String::new(),
        }
    }

    #[test]
    fn page_meta_serializes_camel_case() {
        let json = serde_json::to_string(&sample_meta()).unwrap();
        assert!(json.contains("\"faviconDataUri\""));
    }

    #[test]
    fn empty_bytes_produce_valid_data_uri() {
        let out = to_data_uri(&[], "image/x-icon");
        assert!(out.starts_with("data:image/x-icon;base64,"));
    }

    #[test]
    fn normalized_content_type_strips_parameters_and_whitespace() {
        assert_eq!(normalized_content_type("image/png"), "image/png");
        assert_eq!(normalized_content_type("image/svg+xml; charset=utf-8"), "image/svg+xml");
        assert_eq!(normalized_content_type("  image/png; boundary=xyz  "), "image/png");
        assert_eq!(normalized_content_type("image/png;"), "image/png");
    }

    #[test]
    fn favicon_content_type_must_be_an_image() {
        // Acceptance set: any image/* mime is acceptable.
        for ct in ["image/png", "image/x-icon", "image/svg+xml", "image/webp"] {
            assert!(
                ct.starts_with("image/"),
                "expected {ct} to be accepted as an image content type"
            );
        }
        // Reject set: non-image and empty content types must not be persisted.
        for ct in ["text/html", "application/octet-stream", "image", ""] {
            assert!(
                !ct.starts_with("image/"),
                "expected {ct:?} to be rejected as a favicon content type"
            );
        }
    }

    #[test]
    fn favicon_download_cooldown_allows_retry_after_window() {
        // 冷却窗口（60s）内同 URL 重试被拒绝；窗口过后允许再次尝试。
        let url = "https://cooldown.test/favicon.ico";
        // 首次尝试 → 允许
        assert!(favicon_download_cooldown_check(url));
        // 窗口内立即重试 → 拒绝（防 CDN 反复打）
        assert!(!favicon_download_cooldown_check(url));
        // 模拟窗口流逝：直接改写记录时间戳
        {
            let mut map = favicon_download_cooldown().lock().unwrap();
            let now = std::time::Instant::now();
            map.insert(
                url.to_string(),
                now - std::time::Duration::from_millis(FAVICON_DOWNLOAD_COOLDOWN_MS + 1),
            );
        }
        // 窗口过后 → 允许重试
        assert!(favicon_download_cooldown_check(url));
    }

    #[test]
    fn sniff_image_content_type_recognizes_common_formats() {
        let png = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        assert_eq!(sniff_image_content_type(&png), Some("image/png"));

        let jpeg = [0xff, 0xd8, 0xff, 0xe0];
        assert_eq!(sniff_image_content_type(&jpeg), Some("image/jpeg"));

        let gif = *b"GIF89a";
        assert_eq!(sniff_image_content_type(&gif), Some("image/gif"));

        // ICO 头：0x00 0x00 0x01 0x00 —— 常见于无 Content-Type 的 favicon.ico
        let ico = [0x00, 0x00, 0x01, 0x00, 0x01, 0x00];
        assert_eq!(sniff_image_content_type(&ico), Some("image/x-icon"));

        let webp = [b'R', b'I', b'F', b'F', 0, 0, 0, 0, b'W', b'E', b'B', b'P'];
        assert_eq!(sniff_image_content_type(&webp), Some("image/webp"));

        let bmp = [b'B', b'M', 0, 0];
        assert_eq!(sniff_image_content_type(&bmp), Some("image/bmp"));
    }

    #[test]
    fn sniff_image_content_type_rejects_unknown_or_short_buffers() {
        assert_eq!(sniff_image_content_type(b""), None);
        // Too short to hold any signature.
        assert_eq!(sniff_image_content_type(&[0x89, b'P']), None);
        // SVG 文本 / 未知二进制不应误判成位图。
        assert_eq!(sniff_image_content_type(b"<svg xmlns=\"http://www.w3.org/2000/svg\">"), None);
    }

    #[test]
    fn to_data_uri_embeds_sniffed_mime() {
        let out = to_data_uri(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a], "image/png");
        assert!(out.starts_with("data:image/png;base64,"));
    }
}

#[cfg(test)]
mod page_meta_service_cmd_tests {
    #[test]
    fn report_merge_keeps_http_title_over_com() {
        // 命令层冒烟：browser_page_meta_report 走 PageMetaService::report 的
        // 来源优先级决策 —— com 来源不得覆盖 http 权威标题。
        assert!(!adl_browser::should_apply_exact_match_title(
            "真实标题",
            "https://example.com/",
            "陈旧标题",
            adl_browser::META_SOURCE_COM,
            Some(adl_browser::META_SOURCE_HTTP)
        ));
    }
}

#[cfg(test)]
mod silent_meta_tests {
    use super::*;
    use adl_browser::SiteMetaCacheEntry;

    #[test]
    fn silent_title_ok_rejects_unsafe_and_placeholder() {
        let url = "https://www.bilibili.com/";
        assert!(!silent_title_ok("", url));
        assert!(!silent_title_ok("验证码_哔哩哔哩", url));
        assert!(!silent_title_ok("安全验证", url));
        assert!(!silent_title_ok("bilibili.com", url));
        assert!(!silent_title_ok("https://www.bilibili.com/", url));
    }

    #[test]
    fn silent_title_ok_accepts_real_title() {
        assert!(silent_title_ok("哔哩哔哩 (゜-゜)つロ 干杯~", "https://www.bilibili.com/"));
        assert!(silent_title_ok("真实的标题", "https://a.com/"));
    }

    #[test]
    fn silent_backoff_active_scopes_to_never_succeeded_entries() {
        // 退避短路只约束 last_ok_at==0（从未成功过）的墓碑条目；已有成功记录的条目
        // 由 TTL/缓存命中语义管辖，backoff 不介入。
        let url_entry = |last_ok_at: i64, next_retry_at: i64| SiteMetaCacheEntry {
            title: String::new(),
            title_source: String::new(),
            favicon_url: String::new(),
            favicon_data_uri: String::new(),
            fetched_at: 0,
            last_ok_at,
            next_retry_at,
            fail_count: 1,
        };
        let now = 1_800_000_000_000_i64;
        assert!(silent_backoff_active(&url_entry(0, now + 60_000), now), "未来退避期应短路");
        assert!(!silent_backoff_active(&url_entry(0, now - 1), now), "退避期已过应放行");
        assert!(
            !silent_backoff_active(&url_entry(now, now + 60_000), now),
            "已成功条目不受 backoff 约束"
        );
        assert!(!silent_backoff_active(&url_entry(0, 0), now), "无退避记录放行");
    }

    #[test]
    fn warmup_target_allowed_heals_title_only_entries() {
        // warmup 目标判定：标题-only 条目必须继续补抓 favicon（与预览端口径对齐），
        // 已有图标的有效缓存 / 退避期墓碑才跳过。
        let mut e = SiteMetaCacheEntry {
            title: String::new(),
            title_source: String::new(),
            favicon_url: String::new(),
            favicon_data_uri: String::new(),
            fetched_at: 0,
            last_ok_at: 0,
            next_retry_at: 0,
            fail_count: 0,
        };
        let url = "https://a.example/";
        let now = 1_800_000_000_000_i64;
        // 无条目 → 抓
        assert!(warmup_target_allowed(None, url, now));
        // 全空 → 抓
        assert!(warmup_target_allowed(Some(&e), url, now));
        // 标题-only（有效缓存命中但无图标）→ 仍抓（本次修复的核心口径）
        e.title = "Example".into();
        e.last_ok_at = now;
        assert!(silent_cache_hit(&e, url), "标题-only 条目仍算缓存命中");
        assert!(!has_favicon(&e));
        assert!(warmup_target_allowed(Some(&e), url, now));
        // 有图标 → 跳过
        e.favicon_url = "https://cdn.example/i.ico".into();
        assert!(!warmup_target_allowed(Some(&e), url, now));
        // 仅 data-URI 也算有图标 → 跳过
        e.favicon_url.clear();
        e.favicon_data_uri = "data:image/png;base64,AA".into();
        assert!(!warmup_target_allowed(Some(&e), url, now));
        // 退避期墓碑 → 跳过（即使无图标）
        let tombstone = SiteMetaCacheEntry {
            title: String::new(),
            title_source: String::new(),
            favicon_url: String::new(),
            favicon_data_uri: String::new(),
            fetched_at: now,
            last_ok_at: 0,
            next_retry_at: now + 60_000,
            fail_count: 1,
        };
        assert!(!warmup_target_allowed(Some(&tombstone), url, now));
    }

    #[test]
    fn favicon_less_refetch_cooldown_allows_retry_after_window() {
        // 无图标补抓冷却：同一 cache key 10 分钟内只允许一次，窗口过后再放行。
        let key = "https://cooldown-refetch.example/";
        assert!(favicon_less_refetch_allowed(key));
        assert!(!favicon_less_refetch_allowed(key));
        {
            let mut map = favicon_less_refetch_cooldown().lock().unwrap_or_else(|e| e.into_inner());
            let stale = std::time::Instant::now()
                - std::time::Duration::from_millis(FAVICON_LESS_REFETCH_COOLDOWN_MS + 1);
            map.insert(key.to_string(), stale);
        }
        assert!(favicon_less_refetch_allowed(key));
    }

    #[test]
    fn favicon_less_refetch_key_shares_one_cooldown_across_url_forms() {
        // `get` 传原始 URL、`warmup` 传归一化 URL：冷却键必须同口径，否则同一缓存
        // 条目在 10 分钟内会被抓两次（各建一个隐藏 WebView）。
        assert_eq!(
            favicon_less_refetch_key("https://shared-cooldown.example/p/"),
            favicon_less_refetch_key("https://shared-cooldown.example/p")
        );
        assert_eq!(
            favicon_less_refetch_key("https://shared-cooldown.example/p#section"),
            favicon_less_refetch_key("https://shared-cooldown.example/p")
        );
        assert!(favicon_less_refetch_allowed(&favicon_less_refetch_key(
            "https://shared-cooldown.example/p/"
        )));
        assert!(!favicon_less_refetch_allowed(&favicon_less_refetch_key(
            "https://shared-cooldown.example/p"
        )));
    }

    #[test]
    fn url_origin_builds_conventional_favicon_base() {
        // 惯例兜底 `{origin}/favicon.ico` 的 origin 口径：保留非默认端口、丢弃路径/查询。
        assert_eq!(
            url_origin("https://gitee.com/K_irito/Adlo?tab=readme"),
            Some("https://gitee.com".to_string())
        );
        assert_eq!(
            url_origin("http://127.0.0.1:8082/admin"),
            Some("http://127.0.0.1:8082".to_string())
        );
        assert_eq!(url_origin("file:///C:/a.html"), None);
        assert_eq!(url_origin("about:blank"), None);
    }

    /// 构造一个 SiteMetaCacheEntry 便于断言 `silent_cache_hit`。
    fn cache_entry(title: &str, favicon: &str) -> SiteMetaCacheEntry {
        SiteMetaCacheEntry {
            title: title.into(),
            title_source: META_SOURCE_COM.into(),
            favicon_url: favicon.into(),
            favicon_data_uri: String::new(),
            fetched_at: 0,
            last_ok_at: 0,
            next_retry_at: 0,
            fail_count: 0,
        }
    }

    #[test]
    fn silent_cache_hit_rejects_unsafe_title() {
        // 验证码/反爬标题不得作为有效缓存命中 → 需重新抓取。
        assert!(!silent_cache_hit(
            &cache_entry("验证码_哔哩哔哩", ""),
            "https://www.bilibili.com/"
        ));
        assert!(!silent_cache_hit(&cache_entry("安全验证", ""), "https://www.bilibili.com/"));
    }

    #[test]
    fn silent_cache_hit_rejects_placeholder_title() {
        // 占位标题（宿主名/裸 URL）不做有效命中。
        assert!(!silent_cache_hit(&cache_entry("", ""), "https://a.com/"));
        assert!(!silent_cache_hit(&cache_entry("bilibili.com", ""), "https://www.bilibili.com/"));
        assert!(!silent_cache_hit(
            &cache_entry("https://www.bilibili.com/", ""),
            "https://www.bilibili.com/"
        ));
    }

    #[test]
    fn silent_cache_hit_accepts_valid_title_or_favicon() {
        // 真实标题（无 favicon 也命中）。
        assert!(silent_cache_hit(
            &cache_entry("哔哩哔哩 (゜-゜)つロ 干杯~", ""),
            "https://www.bilibili.com/"
        ));
        // 仅 favicon 命中。
        assert!(silent_cache_hit(&cache_entry("", "https://a.com/favicon.ico"), "https://a.com/"));
        // 两者皆有更命中。
        assert!(silent_cache_hit(
            &cache_entry("真实标题", "https://a.com/favicon.ico"),
            "https://a.com/"
        ));
    }
}
