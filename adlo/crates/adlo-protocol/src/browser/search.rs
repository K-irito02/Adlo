use super::*;

/// Built-in engines in legacy display order (Google is the initial default).
pub fn builtin_search_engines() -> Vec<BrowserSearchEngine> {
    const SPECS: [(&str, &str, &str, &str); 7] = [
        (
            "google",
            "Google",
            "https://www.google.com/search?q=%s",
            "/search-engines/google.ico",
        ),
        (
            "bing",
            "Bing",
            "https://www.bing.com/search?q=%s",
            "/search-engines/bing.ico",
        ),
        (
            "duckduckgo",
            "DuckDuckGo",
            "https://duckduckgo.com/?q=%s",
            "/search-engines/duckduckgo.ico",
        ),
        (
            "百度",
            "百度",
            "https://www.baidu.com/s?wd=%s",
            "/search-engines/baidu.ico",
        ),
        (
            "搜狗",
            "搜狗",
            "https://www.sogou.com/web?query=%s",
            "/search-engines/sogou.ico",
        ),
        (
            "360搜索",
            "360搜索",
            "https://www.so.com/s?q=%s",
            "/search-engines/360.ico",
        ),
        (
            "必应中国",
            "必应中国",
            "https://cn.bing.com/search?q=%s",
            "/search-engines/cnbing.ico",
        ),
    ];
    SPECS
        .into_iter()
        .enumerate()
        .map(
            |(index, (id, name, template, favicon))| BrowserSearchEngine {
                id: id.to_string(),
                name: name.to_string(),
                url_template: template.to_string(),
                is_built_in: true,
                is_default: index == 0,
                favicon_url: Some(favicon.to_string()),
            },
        )
        .collect()
}

/// Return the default engine from a list, falling back to the first engine.
pub fn default_search_engine(engines: &[BrowserSearchEngine]) -> Option<&BrowserSearchEngine> {
    engines
        .iter()
        .find(|engine| engine.is_default)
        .or_else(|| {
            engines
                .iter()
                .find(|engine| engine.id == DEFAULT_SEARCH_ENGINE_ID)
        })
        .or_else(|| engines.first())
}

/// Validate a search engine URL template: must be a valid `http(s)` URL with
/// a literal `%s` placeholder.
pub fn validate_search_engine_template(template: &str) -> Result<(), String> {
    let trimmed = template.trim();
    if !trimmed.contains("%s") {
        return Err("search engine URL template must contain %s".into());
    }
    let probe = trimmed.replace("%s", "test");
    let parsed = Url::parse(&probe).map_err(|error| format!("invalid URL template: {error}"))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err("search engine URL template must use http or https".into());
    }
    Ok(())
}

/// Percent-encode a search query like JavaScript's `encodeURIComponent`.
pub fn encode_query_component(query: &str) -> String {
    let mut out = String::new();
    for byte in query.as_bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
            );
        if keep {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

/// Build a search URL for `query` with `engine`.
pub fn build_search_url(engine: &BrowserSearchEngine, query: &str) -> String {
    let encoded = encode_query_component(query.trim());
    if engine.url_template.contains("%s") {
        engine.url_template.replace("%s", &encoded)
    } else {
        format!("{}?q={}", engine.url_template, encoded)
    }
}

/// Whether raw address input should be treated as a search query.
pub fn is_search_query(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("about:")
        || lower.starts_with("file://")
        || lower.starts_with("adlo://")
    {
        return false;
    }
    if trimmed.chars().any(char::is_whitespace) {
        return true;
    }
    if trimmed
        .chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
    {
        return true;
    }
    if trimmed.parse::<std::net::Ipv4Addr>().is_ok() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower == "localhost"
        || lower
            .strip_prefix("localhost:")
            .is_some_and(|port| !port.is_empty() && port.chars().all(|ch| ch.is_ascii_digit()))
    {
        return false;
    }
    if !trimmed.contains('.') {
        return true;
    }
    false
}

/// Ensure raw URL input has a scheme (adding `https://` when absent).
pub fn ensure_protocol(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("about:") || lower.starts_with("file://") || lower.starts_with("adlo://") {
        return trimmed.to_string();
    }
    if let Some(index) = lower.find("://") {
        if index > 0
            && lower[..index]
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
        {
            return trimmed.to_string();
        }
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        let rest = trimmed[2..].replace('\\', "/");
        return format!("file:///{}", rest.trim_start_matches('/'));
    }
    format!("https://{trimmed}")
}

/// Resolve address-bar input to the navigation URL. Search queries use
/// `engine` (falling back to Google when absent); URLs are normalized with
/// `ensure_protocol`.
pub fn resolve_address_query(query: &str, engine: Option<&BrowserSearchEngine>) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if is_search_query(trimmed) {
        if let Some(engine) = engine {
            return build_search_url(engine, trimmed);
        }
        let fallback = builtin_search_engines().into_iter().next();
        if let Some(engine) = fallback {
            return build_search_url(&engine, trimmed);
        }
        return trimmed.to_string();
    }
    ensure_protocol(trimmed)
}

/// Extract a search query from a URL matching one of `engines`' templates.
/// Returns an empty string for non-search URLs.
pub fn extract_search_query_from_url(url: &str, engines: &[BrowserSearchEngine]) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return String::new();
    };
    for engine in engines {
        let probe = engine.url_template.replace("%s", "___PLACEHOLDER___");
        let Ok(template) = Url::parse(&probe) else {
            continue;
        };
        if parsed.host_str().map(str::to_ascii_lowercase)
            != template.host_str().map(str::to_ascii_lowercase)
        {
            continue;
        }
        let param_name = template
            .query_pairs()
            .find(|(_, value)| value == "___PLACEHOLDER___")
            .map(|(key, _)| key.into_owned());
        let Some(param_name) = param_name else {
            continue;
        };
        if let Some((_, value)) = parsed
            .query_pairs()
            .find(|(key, _)| key.as_ref() == param_name.as_str())
        {
            if !value.is_empty() {
                return value.into_owned();
            }
        }
    }
    String::new()
}

/// Remove the credential `token` query parameter from a URL for history.
pub fn strip_token_param(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return url.to_string();
    };
    if !parsed.query_pairs().any(|(key, _)| key == "token") {
        return url.to_string();
    }
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(key, _)| key != "token")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(kept)
            .finish();
        parsed.set_query(Some(&query));
    }
    parsed.to_string()
}

/// Strip fragment, `modal_id`, and trailing slashes for URL comparison.
pub fn normalize_url_for_compare(url: &str) -> String {
    if let Ok(mut parsed) = Url::parse(url) {
        if parsed.query_pairs().any(|(key, _)| key == "modal_id") {
            let kept: Vec<(String, String)> = parsed
                .query_pairs()
                .filter(|(key, _)| key != "modal_id")
                .map(|(key, value)| (key.into_owned(), value.into_owned()))
                .collect();
            if kept.is_empty() {
                parsed.set_query(None);
            } else {
                let query = url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(kept)
                    .finish();
                parsed.set_query(Some(&query));
            }
        }
        parsed.set_fragment(None);
        let path = parsed.path().to_string();
        if path.len() > 1 && path.ends_with('/') {
            parsed.set_path(path.trim_end_matches('/'));
        }
        return parsed.to_string();
    }
    let no_hash = url.split('#').next().unwrap_or(url);
    if no_hash.len() > 8 && no_hash.ends_with('/') {
        no_hash.trim_end_matches('/').to_string()
    } else {
        no_hash.to_string()
    }
}

/// History dedup key: hostname (minus `www.`), trailing-slash-trimmed path and
/// normalized query string (tracking/token params stripped, sorted).
pub fn history_dedup_key(url: &str) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return url.to_string();
    };
    let host = parsed
        .host_str()
        .unwrap_or("")
        .to_ascii_lowercase()
        .trim_start_matches("www.")
        .to_string();
    let path = parsed.path();
    let path = if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    };
    format!("{host}{path}{}", normalized_query_for_dedup(&parsed))
}

/// Strict bookmark URL identity key: scheme + host:port + path + normalized query.
pub fn bookmark_url_key(url: &str) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return url.to_string();
    };
    let host = parsed
        .host_str()
        .unwrap_or("")
        .to_ascii_lowercase()
        .trim_start_matches("www.")
        .to_string();
    let host = match parsed.port() {
        Some(port) => format!("{host}:{port}"),
        None => host,
    };
    let path = parsed.path();
    let path = if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    };
    format!(
        "{}://{host}{path}{}",
        parsed.scheme(),
        normalized_query_for_dedup(&parsed)
    )
}

/// Same-document identity used by history coalescing: host + path +
/// value of content-identity params (`v`, `q`, `modal_id`, ...).
pub fn history_document_key(url: &str) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return url.to_string();
    };
    let host = parsed
        .host_str()
        .unwrap_or("")
        .to_ascii_lowercase()
        .trim_start_matches("www.")
        .to_string();
    let path = parsed.path();
    let path = if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    };
    let mut identity: Vec<String> = parsed
        .query_pairs()
        .filter(|(key, _)| {
            matches!(
                key.to_ascii_lowercase().as_str(),
                "modal_id"
                    | "v"
                    | "bvid"
                    | "q"
                    | "id"
                    | "skuid"
                    | "itemid"
                    | "aid"
                    | "search_query"
                    | "wd"
                    | "keyword"
            )
        })
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    identity.sort();
    if identity.is_empty() {
        format!("{host}{path}")
    } else {
        format!("{host}{path}?{}", identity.join("&"))
    }
}

/// Hostname without leading `www.`; empty on parse failure.
pub fn hostname_from_url(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .map(|host| host.trim_start_matches("www.").to_string())
        .unwrap_or_default()
}

/// Whether a page title is an empty/URL/host placeholder.
pub fn is_placeholder_title(title: &str, url: &str) -> bool {
    let trimmed = title.trim();
    if trimmed.is_empty() || trimmed == url || trimmed == title && title != title.trim() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return true;
    }
    let host = hostname_from_url(url).to_ascii_lowercase();
    if !host.is_empty() {
        let title_lower = lower.trim_end_matches('/').to_string();
        if title_lower == host || title_lower == format!("www.{host}") {
            return true;
        }
    }
    // Scheme-less "host/path" labels such as `douyin.com/jingxuan`.
    if !trimmed.chars().any(char::is_whitespace) {
        let head = trimmed.split('/').next().unwrap_or(trimmed);
        if head.contains('.')
            && !head.starts_with('.')
            && !head.ends_with('.')
            && head
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
        {
            return true;
        }
    }
    false
}

/// Strip newtab/blank URLs from history recording.
pub fn is_history_candidate(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    !(lower == "about:blank"
        || lower == "about:newtab"
        || lower == "adlo://newtab"
        || lower.starts_with("javascript:"))
}

/// UTC date parts `(year, month, day)` for a millisecond timestamp.
pub fn utc_date_parts(ms: i64) -> (i32, u32, u32) {
    let days = ms.div_euclid(86_400_000);
    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year as i32, month as u32, day as u32)
}

/// UTC `YYYY-MM-DD`.
pub fn history_day_key(ms: i64) -> String {
    let (year, month, day) = utc_date_parts(ms);
    format!("{year:04}-{month:02}-{day:02}")
}

/// UTC `YYYY-MM`.
pub fn history_month_key(ms: i64) -> String {
    let (year, month, _) = utc_date_parts(ms);
    format!("{year:04}-{month:02}")
}

/// UTC `YYYY`.
pub fn history_year_key(ms: i64) -> String {
    let (year, _, _) = utc_date_parts(ms);
    format!("{year:04}")
}
