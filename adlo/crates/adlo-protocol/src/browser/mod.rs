//! R5d browser data contracts: bookmarks/folders, history, search engines and
//! pure address/search-query helpers shared by the server and the Rune UI.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use url::Url;

mod models;
mod search;
mod transfer;

pub use models::*;
pub use search::*;
pub use transfer::*;

/// History retention window (days). Matches the legacy UI handbook baseline.
pub const BROWSER_HISTORY_RETENTION_DAYS: i64 = 180;
/// History entry cap after retention filtering.
pub const BROWSER_HISTORY_MAX_ENTRIES: usize = 1000;
/// Same-document SPA navigation coalescing window (milliseconds).
pub const BROWSER_HISTORY_COALESCE_WINDOW_MS: i64 = 2000;
/// Maximum accepted Netscape bookmark import payload.
pub const BROWSER_BOOKMARK_IMPORT_LIMIT_BYTES: usize = 10 * 1024 * 1024;

fn default_history_retention_days() -> i64 {
    BROWSER_HISTORY_RETENTION_DAYS
}

fn default_history_max_entries() -> usize {
    BROWSER_HISTORY_MAX_ENTRIES
}

/// Default search engine id.
pub const DEFAULT_SEARCH_ENGINE_ID: &str = "google";

fn is_tracking_param(key: &str, value: &str) -> bool {
    let key = key.to_ascii_lowercase();
    matches!(
        key.as_str(),
        "vd_source"
            | "spm_id_from"
            | "trackid"
            | "sfrom"
            | "ref"
            | "referrer"
            | "utm_source"
            | "utm_medium"
            | "utm_campaign"
            | "utm_term"
            | "utm_content"
            | "utm_id"
            | "utm_campaign_type"
            | "gclid"
            | "fbclid"
            | "yclid"
            | "igshid"
            | "igsh"
            | "token"
            | "start_radio"
    ) || (key == "list" && value.to_ascii_uppercase().starts_with("RD"))
}

fn normalized_query_for_dedup(url: &Url) -> String {
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    let is_radio = pairs
        .iter()
        .any(|(key, value)| key == "list" && value.to_ascii_uppercase().starts_with("RD"));
    let mut kept: Vec<(String, String)> = pairs
        .into_iter()
        .filter(|(key, value)| {
            if is_tracking_param(key, value) {
                return false;
            }
            if is_radio && matches!(key.to_ascii_lowercase().as_str(), "pp" | "index") {
                return false;
            }
            true
        })
        .collect();
    if kept.is_empty() {
        return String::new();
    }
    kept.sort_by(|left, right| left.0.cmp(&right.0));
    let query = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(kept)
        .finish();
    format!("?{query}")
}

#[derive(Debug)]
enum BookmarkToken {
    DlOpen,
    DlClose,
    DtOpen,
    Anchor {
        href: String,
        attrs: Vec<(String, String)>,
        text: String,
    },
    Heading {
        text: String,
    },
}

fn attr_val(attrs_raw: &str, name: &str) -> Option<String> {
    let lower = attrs_raw.to_ascii_lowercase();
    let lowered = lower.as_bytes();
    let mut search_from = 0;
    while let Some(offset) = lower[search_from..].find(name) {
        let start = search_from + offset;
        let before_ok = start == 0 || matches!(lowered[start - 1], b' ' | b'\t' | b'\n' | b'\r');
        let after = start + name.len();
        let after_ok = after < lowered.len() && matches!(lowered[after], b'=' | b' ' | b'\t');
        if before_ok && after_ok {
            if let Some(eq_rel) = lower[after..].find('=') {
                let value_start = after + eq_rel + 1;
                let rest = attrs_raw[value_start..].trim_start();
                let quote = rest.chars().next()?;
                if quote == '"' || quote == '\'' {
                    let rest = &rest[1..];
                    let end = rest.find(quote).unwrap_or(rest.len());
                    return Some(rest[..end].to_string());
                }
                let end = rest
                    .find(|ch: char| ch.is_whitespace() || ch == '>')
                    .unwrap_or(rest.len());
                return Some(rest[..end].to_string());
            }
        }
        search_from = start + name.len();
        if search_from >= lowered.len() {
            break;
        }
    }
    None
}

fn tokenize_html(html: &str, lower: &str, mut cursor: usize) -> Vec<BookmarkToken> {
    let mut tokens = Vec::new();
    while cursor < html.len() {
        let Some(lt) = html[cursor..].find('<') else {
            break;
        };
        let start = cursor + lt;
        let Some(gt_rel) = html[start..].find('>') else {
            break;
        };
        let tag_end = start + gt_rel + 1;
        let tag_inner = &html[start + 1..tag_end - 1];
        let tag_lower = &lower[start + 1..tag_end - 1];
        let trimmed_lower = tag_lower.trim_start();
        let closing = trimmed_lower.starts_with('/');
        let name_part = trimmed_lower
            .trim_start_matches('/')
            .split(|ch: char| ch.is_whitespace() || ch == '/' || ch == '>')
            .next()
            .unwrap_or("");
        match (closing, name_part) {
            (false, "dt") => {
                tokens.push(BookmarkToken::DtOpen);
                cursor = tag_end;
            }
            (false, "dl") => {
                tokens.push(BookmarkToken::DlOpen);
                cursor = tag_end;
            }
            (true, "dl") => {
                tokens.push(BookmarkToken::DlClose);
                cursor = tag_end;
            }
            (false, "a") => {
                let raw_trimmed = tag_inner.trim_start();
                let after_name = raw_trimmed.get(1..).unwrap_or("");
                let href = attr_val(after_name, "href").unwrap_or_default();
                let mut attrs = Vec::new();
                for key in ["add_date", "last_modified", "icon"] {
                    if let Some(value) = attr_val(after_name, key) {
                        attrs.push((key.to_string(), value));
                    }
                }
                let close_rel = lower[tag_end..].find("</a>");
                let (text, next) = match close_rel {
                    Some(offset) => (
                        strip_tags(&html[tag_end..tag_end + offset]),
                        tag_end + offset + 4,
                    ),
                    None => (String::new(), tag_end),
                };
                tokens.push(BookmarkToken::Anchor {
                    href,
                    attrs,
                    text: text.trim().to_string(),
                });
                cursor = next;
            }
            (false, "h3") => {
                let close_rel = lower[tag_end..].find("</h3>");
                let (text, next) = match close_rel {
                    Some(offset) => (
                        strip_tags(&html[tag_end..tag_end + offset]),
                        tag_end + offset + 5,
                    ),
                    None => (String::new(), tag_end),
                };
                tokens.push(BookmarkToken::Heading {
                    text: text.trim().to_string(),
                });
                cursor = next;
            }
            _ => cursor = tag_end,
        }
    }
    tokens
}

fn parse_bookmark_list(
    tokens: &[BookmarkToken],
    index: &mut usize,
    now: i64,
    invalid: &mut usize,
) -> Vec<BrowserBookmarkTransferNode> {
    let mut out = Vec::new();
    while *index < tokens.len() {
        match &tokens[*index] {
            BookmarkToken::DlClose => {
                *index += 1;
                break;
            }
            BookmarkToken::DtOpen => {
                *index += 1;
            }
            BookmarkToken::DlOpen => {
                *index += 1;
                let nested = parse_bookmark_list(tokens, index, now, invalid);
                out.extend(nested);
            }
            BookmarkToken::Anchor { href, attrs, text } => {
                let url = href.trim().to_string();
                if url.is_empty() || !is_http_url(&url) {
                    *invalid += 1;
                } else {
                    let added_at = parse_timestamp(attrs, "add_date", now);
                    let last_modified_at = parse_timestamp(attrs, "last_modified", added_at);
                    let icon = attrs
                        .iter()
                        .find(|(key, _)| key == "icon")
                        .map(|(_, value)| value.trim().to_string())
                        .filter(|value| value.to_ascii_lowercase().starts_with("data:image/"));
                    let title = if text.is_empty() {
                        hostname_from_url(&url)
                    } else {
                        text.clone()
                    };
                    out.push(BrowserBookmarkTransferNode::Bookmark {
                        url: url.clone(),
                        title: if title.is_empty() { url } else { title },
                        added_at,
                        last_modified_at,
                        icon,
                    });
                }
                *index += 1;
            }
            BookmarkToken::Heading { text } => {
                let name = if text.is_empty() {
                    "Folder".to_string()
                } else {
                    text.clone()
                };
                *index += 1;
                let mut probe = *index;
                while probe < tokens.len() && matches!(tokens[probe], BookmarkToken::DtOpen) {
                    probe += 1;
                }
                let children =
                    if probe < tokens.len() && matches!(tokens[probe], BookmarkToken::DlOpen) {
                        *index = probe + 1;
                        parse_bookmark_list(tokens, index, now, invalid)
                    } else {
                        Vec::new()
                    };
                out.push(BrowserBookmarkTransferNode::Folder { name, children });
            }
        }
    }
    out
}

fn is_http_url(raw: &str) -> bool {
    Url::parse(raw)
        .map(|parsed| parsed.scheme() == "http" || parsed.scheme() == "https")
        .unwrap_or(false)
}

fn parse_timestamp(attrs: &[(String, String)], key: &str, fallback: i64) -> i64 {
    attrs
        .iter()
        .find(|(name, _)| name == key)
        .and_then(|(_, raw)| raw.trim().parse::<f64>().ok())
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
        .map(|seconds| (seconds * 1000.0).round() as i64)
        .unwrap_or(fallback)
}

fn find_first_between(html: &str, lower: &str, open: &str, close: &str) -> Option<String> {
    let start = lower.find(open)?;
    let open_end = html[start..].find('>').map(|offset| start + offset + 1)?;
    let end_rel = lower[open_end..].find(close)?;
    Some(html[open_end..open_end + end_rel].to_string())
}

fn strip_tags(raw: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_entities(&out)
}

fn decode_entities(raw: &str) -> String {
    raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

fn serialize_bookmark_nodes(
    nodes: &[BrowserBookmarkTransferNode],
    indent: &str,
    lines: &mut Vec<String>,
) {
    for node in nodes {
        match node {
            BrowserBookmarkTransferNode::Folder { name, children } => {
                if children.is_empty() {
                    continue;
                }
                lines.push(format!("{indent}<DT><H3>{}</H3>", escape_text(name)));
                lines.push(format!("{indent}<DL><p>"));
                serialize_bookmark_nodes(children, indent, lines);
                lines.push(format!("{indent}</DL><p>"));
            }
            BrowserBookmarkTransferNode::Bookmark {
                url,
                title,
                added_at,
                last_modified_at,
                icon,
            } => {
                let mut attrs = vec![
                    format!("HREF=\"{}\"", escape_attr(url)),
                    format!("ADD_DATE=\"{}\"", (added_at / 1000).max(0)),
                    format!("LAST_MODIFIED=\"{}\"", (last_modified_at / 1000).max(0)),
                ];
                if let Some(icon) = icon {
                    attrs.push(format!("ICON=\"{}\"", escape_attr(icon)));
                }
                lines.push(format!(
                    "{indent}<DT><A {}>{}</A>",
                    attrs.join(" "),
                    escape_text(title)
                ));
            }
        }
    }
}

fn escape_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_attr(value: &str) -> String {
    escape_text(value).replace('"', "&quot;")
}
#[cfg(test)]
mod tests;
