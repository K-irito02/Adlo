//! Local-socket browser pane client for `adl-browser-engine`.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use rune::{Pixels, Waker};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DownloadEntry {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    pub state: String,
    pub path: String,
    pub error: Option<String>,
    pub source_url: Option<String>,
}

pub fn origin_from_url(url: &str) -> Option<String> {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://")?;
    if scheme.is_empty() {
        return None;
    }
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host_port.is_empty() {
        return None;
    }
    Some(format!("{}://{}", scheme.to_ascii_lowercase(), host_port.to_ascii_lowercase()))
}

/// Whether `url` points at the DSH application on loopback port 3080 (not
/// `/api` endpoints). Such URLs need the authenticated launch URL from
/// `/dsh/open` (`?token=...`), mirroring `routeLocalUrl` in the React shell.
pub fn is_dsh_local_app_url(url: &str) -> bool {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return false;
    }
    let after_authority = &rest[authority.len()..];
    let path = after_authority.split(['?', '#']).next().unwrap_or("");
    let path = if path.is_empty() { "/" } else { path };
    if path == "/api" || path.starts_with("/api/") {
        return false;
    }
    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        let Some((host, tail)) = stripped.split_once(']') else {
            return false;
        };
        let Some(port) = tail.strip_prefix(':') else {
            return false;
        };
        (host, port)
    } else {
        let Some((host, port)) = authority.rsplit_once(':') else {
            return false;
        };
        (host, port)
    };
    if port.parse::<u16>().ok() != Some(3080) {
        return false;
    }
    let host = host.to_ascii_lowercase();
    if host == "localhost" || host == "::1" {
        return true;
    }
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4
        && parts[0] == "127"
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.len() <= 3
                && part.chars().all(|ch| ch.is_ascii_digit())
                && part.parse::<u8>().is_ok()
        })
}

pub fn bookmarks_to_html(bookmarks: &[BookmarkView]) -> String {
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
    );
    for bookmark in bookmarks {
        out.push_str(&format!(
            "  <DT><A HREF=\"{}\">{}</A>\n",
            bookmark.url.replace('"', "&quot;"),
            bookmark.title.replace('<', "&lt;").replace('>', "&gt;")
        ));
    }
    out.push_str("</DL><p>\n");
    out
}

fn html_unescape(input: &str) -> String {
    input
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

pub fn parse_bookmark_html(html: &str) -> Vec<(String, String)> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel) = lower[cursor..].find("<a") {
        let start = cursor + rel;
        let Some(gt_rel) = html[start..].find('>') else {
            break;
        };
        let tag_end = start + gt_rel;
        let tag = &html[start..tag_end];
        let lower_tag = &lower[start..tag_end];
        let href = lower_tag.find("href").and_then(|href_pos| {
            let rest = &tag[href_pos + 4..];
            let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '=');
            let quote = rest.chars().next()?;
            if quote != '"' && quote != '\'' {
                return None;
            }
            let value = &rest[1..];
            let end = value.find(quote)?;
            Some(html_unescape(&value[..end]))
        });
        let text_start = tag_end + 1;
        let close_rel = lower[text_start..].find("</a>").unwrap_or(0);
        let text_end = text_start + close_rel;
        let raw_title = html.get(text_start..text_end).unwrap_or("");
        let title = html_unescape(raw_title.trim());
        if let Some(url) = href
            && !url.is_empty()
        {
            out.push((url, title));
        }
        cursor = text_end + 4;
        if cursor >= html.len() {
            break;
        }
    }
    out
}

pub fn profile_dir_name(mode: &str) -> &'static str {
    match mode {
        "isolated" => "rune-profile-isolated",
        "silent" => "rune-profile-silent",
        _ => "rune-profile",
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookmarkView {
    pub id: u64,
    pub url: String,
    pub title: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryView {
    pub url: String,
    pub title: String,
    pub visited_at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SiteRuleView {
    pub origin: String,
    pub kind: String,
    pub allow: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserTabView {
    pub tab_id: u64,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub muted: bool,
    pub favicon: Option<String>,
}

#[derive(Clone, Default)]
pub struct BrowserState {
    pub status: String,
    pub connected: bool,
    pub tabs: Vec<BrowserTabView>,
    pub active_tab_id: u64,
    pub next_tab_id: u64,
    pub cpu_frames: u64,
    pub shared_frames: u64,
    pub frame_id: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Option<Pixels>,
    pub tab_url: String,
    pub tab_title: String,
    pub tab_loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub zoom: f64,
    pub muted: bool,
    pub favicon: Option<String>,
    pub last_shared_texture: Option<String>,
    pub events: Vec<String>,
    pub downloads: Vec<DownloadEntry>,
    pub bookmarks: Vec<BookmarkView>,
    pub history: Vec<HistoryView>,
    pub site_rules: Vec<SiteRuleView>,
    pub cdp_pending: usize,
    pub cdp_events: usize,
    pub cdp_request_id: u64,
    pub cdp_last: Option<String>,
    pub screenshot: Option<Pixels>,
    pub screenshot_tab: u64,
    pub error: Option<String>,
    pub generation: u64,
}

fn b64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let bytes = input.as_bytes();
    if bytes.len() % 4 != 0 {
        return Err("invalid base64 length".to_string());
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks_exact(4) {
        let a = b64_value(chunk[0]).ok_or_else(|| "invalid base64 byte".to_string())?;
        let b = b64_value(chunk[1]).ok_or_else(|| "invalid base64 byte".to_string())?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = b64_value(chunk[2]).ok_or_else(|| "invalid base64 byte".to_string())?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = b64_value(chunk[3]).ok_or_else(|| "invalid base64 byte".to_string())?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

/// Decode a `CpuFrame` BGRA base64 payload into RGBA `Pixels`.
pub fn decode_cpu_frame(width: u32, height: u32, bgra_b64: &str) -> Result<Pixels, String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "frame dimensions overflow".to_string())?;
    let bytes = base64_decode(bgra_b64)?;
    if bytes.len() != expected {
        return Err(format!("frame byte length {} != expected {expected}", bytes.len()));
    }
    let mut rgba = vec![0u8; bytes.len()];
    for (src, dst) in bytes.chunks_exact(4).zip(rgba.chunks_exact_mut(4)) {
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
        dst[3] = src[3];
    }
    Ok(Pixels::from_rgba(width, height, rgba))
}

pub fn apply_engine_line(state: &mut BrowserState, line: &str) {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else { return };
    let kind = value.get("type").and_then(|v| v.as_str()).unwrap_or("");
    match kind {
        "ready" => {
            state.connected = true;
            state.status = "引擎已就绪".to_string();
        },
        "tab_update" => {
            if let Some(tab) = value.get("tab") {
                let tab_id = tab.get("tab_id").and_then(|v| v.as_u64()).unwrap_or(1);
                let url = tab.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let title = tab.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let loading = tab.get("loading").and_then(|v| v.as_bool()).unwrap_or(false);
                let can_back = tab.get("can_go_back").and_then(|v| v.as_bool()).unwrap_or(false);
                let can_forward =
                    tab.get("can_go_forward").and_then(|v| v.as_bool()).unwrap_or(false);
                let muted = tab.get("muted").and_then(|v| v.as_bool()).unwrap_or(false);
                let favicon = tab.get("favicon").and_then(|v| v.as_str()).map(str::to_string);
                let view = BrowserTabView {
                    tab_id,
                    url,
                    title,
                    loading,
                    can_go_back: can_back,
                    can_go_forward: can_forward,
                    muted,
                    favicon,
                };
                if let Some(existing) = state.tabs.iter_mut().find(|item| item.tab_id == tab_id) {
                    *existing = view;
                } else {
                    state.tabs.push(view);
                    if state.next_tab_id <= tab_id {
                        state.next_tab_id = tab_id + 1;
                    }
                }
                if state.active_tab_id == 0 {
                    state.active_tab_id = tab_id;
                }
                if state.active_tab_id == tab_id {
                    sync_active_tab(state);
                    state.status = if state.tab_loading {
                        "页面加载中…".to_string()
                    } else {
                        "标签已就绪".to_string()
                    };
                }
            }
        },
        "tab_closed" => {
            let tab_id = value.get("tab_id").and_then(|v| v.as_u64()).unwrap_or(0);
            state.tabs.retain(|tab| tab.tab_id != tab_id);
            if state.active_tab_id == tab_id {
                state.active_tab_id = state.tabs.first().map(|tab| tab.tab_id).unwrap_or(0);
                sync_active_tab(state);
            }
        },
        "cpu_frame" => {
            let frame_tab = value.get("tab_id").and_then(|v| v.as_u64()).unwrap_or(1);
            if state.active_tab_id != 0 && frame_tab != state.active_tab_id {
                state.generation = state.generation.saturating_add(1);
                return;
            }
            let width = value.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let height = value.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let frame_id = value.get("frame_id").and_then(|v| v.as_u64()).unwrap_or(0);
            let b64 = value.get("bgra_b64").and_then(|v| v.as_str()).unwrap_or("");
            match decode_cpu_frame(width, height, b64) {
                Ok(pixels) => {
                    state.pixels = Some(pixels);
                    state.width = width;
                    state.height = height;
                    state.frame_id = frame_id;
                    state.cpu_frames = state.cpu_frames.saturating_add(1);
                    state.status = format!("CPU 帧 · {width}×{height}");
                    state.error = None;
                },
                Err(error) => {
                    state.error = Some(format!("CPU 帧解码失败：{error}"));
                    state.status = "CPU 帧解码失败".to_string();
                },
            }
        },
        "shared_frame" => {
            let frame_tab = value.get("tab_id").and_then(|v| v.as_u64()).unwrap_or(1);
            if state.active_tab_id != 0 && frame_tab != state.active_tab_id {
                state.generation = state.generation.saturating_add(1);
                return;
            }
            let width = value.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let height = value.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let frame_id = value.get("frame_id").and_then(|v| v.as_u64()).unwrap_or(0);
            let texture = value.get("texture").and_then(|v| v.as_str()).unwrap_or("").to_string();
            state.width = width;
            state.height = height;
            state.frame_id = frame_id;
            state.last_shared_texture = Some(texture);
            state.shared_frames = state.shared_frames.saturating_add(1);
            state.status = format!("共享纹理帧 · {width}×{height}");
        },
        "extension_action" => {
            let ext = value.pointer("/action/ext_id").and_then(|v| v.as_str()).unwrap_or("unknown");
            state.events.push(format!("扩展 action：{ext}"));
        },
        "extension_popup_requested" => {
            let ext = value.get("ext_id").and_then(|v| v.as_str()).unwrap_or("unknown");
            let url = value.get("url").and_then(|v| v.as_str()).unwrap_or("");
            state.events.push(format!("扩展 popup：{ext} → {url}"));
        },
        "extension_uninstalled" | "extension_reloaded" => {
            let ext = value.get("ext_id").and_then(|v| v.as_str()).unwrap_or("unknown");
            state.events.push(format!("{kind}：{ext}"));
        },
        "bookmarks_state" => {
            state.bookmarks = value
                .get("bookmarks")
                .and_then(|v| v.as_array())
                .map(|items| {
                    items
                        .iter()
                        .map(|item| BookmarkView {
                            id: item.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
                            url: item.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            title: item
                                .get("title")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
        },
        "history_state" => {
            state.history = value
                .get("entries")
                .and_then(|v| v.as_array())
                .map(|items| {
                    items
                        .iter()
                        .map(|item| HistoryView {
                            url: item.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            title: item
                                .get("title")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string(),
                            visited_at: item
                                .get("visited_at")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0),
                        })
                        .collect()
                })
                .unwrap_or_default();
        },
        "site_rules_state" => {
            state.site_rules = value
                .get("entries")
                .and_then(|v| v.as_array())
                .map(|items| {
                    items
                        .iter()
                        .map(|item| SiteRuleView {
                            origin: item
                                .get("origin")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string(),
                            kind: item
                                .get("kind")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string(),
                            allow: item.get("allow").and_then(|v| v.as_bool()).unwrap_or(false),
                        })
                        .collect()
                })
                .unwrap_or_default();
        },
        "cdp_response" => {
            let request_id = value.get("request_id").and_then(|v| v.as_u64()).unwrap_or(0);
            let ok = value.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
            let result = value
                .get("result")
                .or_else(|| value.get("error"))
                .map(|v| v.to_string())
                .unwrap_or_default();
            if ok {
                let data = value
                    .pointer("/result/result/data")
                    .or_else(|| value.pointer("/result/data"))
                    .and_then(|v| v.as_str())
                    .filter(|data| !data.is_empty());
                let tab_id = value.get("tab_id").and_then(|v| v.as_u64()).unwrap_or(0);
                if let Some(data) = data
                    && let Ok(bytes) = base64_decode(data)
                    && let Some((width, height, rgba)) = rune::image::png_rgba_bytes(&bytes)
                {
                    state.screenshot = Some(Pixels::from_rgba(width, height, rgba));
                    state.screenshot_tab = tab_id;
                }
            }
            let summary = format!("cdp #{request_id} ok={ok}: {result}");
            state.cdp_last = Some(summary);
            state.cdp_pending = state.cdp_pending.saturating_sub(1);
        },
        "cdp_event" => {
            let method = value.get("method").and_then(|v| v.as_str()).unwrap_or("");
            state.cdp_events = state.cdp_events.saturating_add(1);
            state.events.push(format!("CDP 事件：{method}"));
        },
        "cdp_ledger_state" => {
            state.cdp_pending = value
                .get("pending")
                .and_then(|v| v.as_array())
                .map(|items| items.len())
                .unwrap_or(0);
            state.cdp_events = value
                .get("recent_events")
                .and_then(|v| v.as_array())
                .map(|items| items.len())
                .unwrap_or(0);
        },
        "download" => {
            if let Some(file) = value.get("file") {
                let entry = DownloadEntry {
                    id: file.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    name: file.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    bytes: file.get("bytes").and_then(|v| v.as_u64()).unwrap_or(0),
                    state: file
                        .get("state")
                        .and_then(|v| v.as_str())
                        .unwrap_or("pending")
                        .to_string(),
                    path: file.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    error: file.get("error").and_then(|v| v.as_str()).map(str::to_string),
                    source_url: file.get("source_url").and_then(|v| v.as_str()).map(str::to_string),
                };
                if let Some(existing) = state.downloads.iter_mut().find(|item| item.id == entry.id)
                {
                    *existing = entry;
                } else {
                    state.downloads.push(entry);
                    if state.downloads.len() > 20 {
                        state.downloads.remove(0);
                    }
                }
            }
        },
        "error" => {
            let message = value.get("message").and_then(|v| v.as_str()).unwrap_or("engine error");
            state.error = Some(message.to_string());
            state.status = format!("错误：{message}");
        },
        _ => {},
    }
    state.generation = state.generation.saturating_add(1);
}

fn sync_active_tab(state: &mut BrowserState) {
    let active = state
        .tabs
        .iter()
        .find(|tab| tab.tab_id == state.active_tab_id)
        .cloned()
        .unwrap_or_default();
    state.tab_url = active.url;
    state.tab_title = active.title;
    state.tab_loading = active.loading;
    state.can_go_back = active.can_go_back;
    state.can_go_forward = active.can_go_forward;
    state.muted = active.muted;
    state.favicon = active.favicon;
}

pub fn step_zoom(current: f64, delta: f64) -> f64 {
    let base = if current.is_finite() { current } else { 1.0 };
    (((base + delta).clamp(0.25, 5.0)) * 10.0).round() / 10.0
}

#[derive(Clone, Debug)]
pub struct EngineLaunch {
    pub executable: String,
    pub profile: String,
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::io::{BufRead, BufReader, Write};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;

    #[cfg(unix)]
    use std::os::unix::net::UnixStream;
    #[cfg(windows)]
    use uds_windows::UnixStream;

    pub struct BrowserClient {
        state: Arc<Mutex<BrowserState>>,
        writer: Arc<Mutex<Option<UnixStream>>>,
        waker: Waker,
        child: Arc<Mutex<Option<std::process::Child>>>,
        stop: Arc<AtomicBool>,
    }

    impl Drop for BrowserClient {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Ok(mut guard) = self.child.lock() {
                if let Some(mut child) = guard.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
    }

    impl BrowserClient {
        pub fn start_with_engine(
            socket_path: String,
            url: String,
            waker: Waker,
            launch: Option<EngineLaunch>,
        ) -> Self {
            let state = Arc::new(Mutex::new(BrowserState {
                status: "连接引擎…".to_string(),
                tabs: vec![BrowserTabView {
                    tab_id: 1,
                    url: url.clone(),
                    ..BrowserTabView::default()
                }],
                active_tab_id: 1,
                next_tab_id: 2,
                tab_url: url.clone(),
                ..BrowserState::default()
            }));
            let child_slot: Arc<Mutex<Option<std::process::Child>>> = Arc::new(Mutex::new(None));
            if let Some(launch) = launch {
                let mut command = std::process::Command::new(&launch.executable);
                command.arg("--listen").arg(&socket_path).arg("--profile").arg(&launch.profile);
                if let Some(parent) = std::path::Path::new(&launch.executable).parent() {
                    command.current_dir(parent);
                }
                match command.spawn() {
                    Ok(child) => {
                        if let Ok(mut slot) = child_slot.lock() {
                            *slot = Some(child);
                        }
                    },
                    Err(error) => {
                        if let Ok(mut state) = state.lock() {
                            state.connected = false;
                            state.status = format!("启动 CEF 引擎失败：{error}");
                            state.error = Some(format!("启动 CEF 引擎失败：{error}"));
                            state.generation = state.generation.saturating_add(1);
                        }
                    },
                }
            }
            let writer_slot: Arc<Mutex<Option<UnixStream>>> = Arc::new(Mutex::new(None));
            let stop = Arc::new(AtomicBool::new(false));
            let thread_stop = Arc::clone(&stop);
            let shared = Arc::clone(&state);
            let shared_writer = Arc::clone(&writer_slot);
            let thread_waker = waker.clone();
            std::thread::spawn(move || {
                loop {
                    if thread_stop.load(Ordering::SeqCst) {
                        break;
                    }
                    match UnixStream::connect(&socket_path) {
                        Ok(mut writer) => {
                            let reader_stream = writer.try_clone();
                            if let Ok(reader_stream) = reader_stream {
                                let _ = writer.set_read_timeout(Some(Duration::from_millis(200)));
                                if let Ok(mut state) = shared.lock() {
                                    state.connected = true;
                                    state.status = "已连接，发送 Hello/OpenTab".to_string();
                                    state.generation = state.generation.saturating_add(1);
                                }
                                if let Ok(mut slot) = shared_writer.lock() {
                                    *slot = writer.try_clone().ok();
                                }
                                thread_waker();
                                let hello = serde_json::json!({
                                    "type": "hello",
                                    "mach_service": null,
                                    "pid": std::process::id(),
                                    "prompts": false,
                                    "extensions": true,
                                    "download_save": false,
                                    "tab_lifecycle": true,
                                    "software_frames": true,
                                    "cpu_shm_version": 0,
                                });
                                let open_tab = serde_json::json!({
                                    "type": "open_tab",
                                    "tab_id": 1,
                                    "url": url,
                                    "width_pt": 800.0,
                                    "height_pt": 600.0,
                                    "scale": 1.0,
                                    "focused": true,
                                });
                                let _ = writeln!(writer, "{hello}");
                                let _ = writeln!(writer, "{open_tab}");
                                for request in [
                                    serde_json::json!({"type":"list_bookmarks","request_id":1}),
                                    serde_json::json!({"type":"list_history","request_id":2,"limit":20}),
                                    serde_json::json!({"type":"list_site_rules","request_id":3}),
                                    serde_json::json!({"type":"cdp_ledger","request_id":4}),
                                ] {
                                    let _ = writeln!(writer, "{request}");
                                }
                                let _ = writer.flush();
                                let mut reader = BufReader::new(reader_stream);
                                let mut line = String::new();
                                loop {
                                    if thread_stop.load(Ordering::SeqCst) {
                                        break;
                                    }
                                    line.clear();
                                    match reader.read_line(&mut line) {
                                        Ok(0) => break,
                                        Err(error)
                                            if matches!(
                                                error.kind(),
                                                std::io::ErrorKind::WouldBlock
                                                    | std::io::ErrorKind::TimedOut
                                            ) =>
                                        {
                                            continue;
                                        },
                                        Err(_) => break,
                                        Ok(_) => {
                                            if line.trim().is_empty() {
                                                continue;
                                            }
                                            if let Ok(mut state) = shared.lock() {
                                                apply_engine_line(&mut state, line.trim_end());
                                            }
                                            thread_waker();
                                        },
                                    }
                                }
                            }
                        },
                        Err(error) => {
                            if let Ok(mut state) = shared.lock() {
                                state.connected = false;
                                state.error = Some(format!("连接失败：{error}"));
                                state.status = "连接引擎失败，1s 后重试…".to_string();
                                state.generation = state.generation.saturating_add(1);
                            }
                            thread_waker();
                        },
                    }
                    if let Ok(mut slot) = shared_writer.lock() {
                        *slot = None;
                    }
                    if thread_stop.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(mut state) = shared.lock() {
                        state.connected = false;
                        state.status = "连接断开，1s 后重连…".to_string();
                        state.generation = state.generation.saturating_add(1);
                    }
                    thread_waker();
                    std::thread::sleep(Duration::from_secs(1));
                }
            });
            Self { state, writer: writer_slot, waker, child: child_slot, stop }
        }

        pub fn state(&self) -> Arc<Mutex<BrowserState>> {
            Arc::clone(&self.state)
        }

        fn send_command(&self, message: serde_json::Value) -> bool {
            let mut slot = match self.writer.lock() {
                Ok(slot) => slot,
                Err(_) => return false,
            };
            match slot.as_mut() {
                Some(writer) => writeln!(writer, "{message}").is_ok() && writer.flush().is_ok(),
                None => false,
            }
        }

        fn active_tab_id(&self) -> u64 {
            self.state.lock().ok().map(|state| state.active_tab_id.max(1)).unwrap_or(1)
        }

        pub fn open_tab(&self, url: String) -> u64 {
            let tab_id = {
                let mut state = match self.state.lock() {
                    Ok(state) => state,
                    Err(_) => return 0,
                };
                let id = state.next_tab_id.max(2);
                state.next_tab_id = id + 1;
                state.tabs.push(BrowserTabView {
                    tab_id: id,
                    url: url.clone(),
                    ..BrowserTabView::default()
                });
                state.active_tab_id = id;
                sync_active_tab(&mut state);
                state.generation = state.generation.saturating_add(1);
                id
            };
            let open_tab = serde_json::json!({
                "type": "open_tab",
                "tab_id": tab_id,
                "url": url,
                "width_pt": 800.0,
                "height_pt": 600.0,
                "scale": 1.0,
                "focused": true,
            });
            let _ = self.send_command(open_tab);
            (self.waker)();
            tab_id
        }

        pub fn close_tab(&self, tab_id: u64) {
            if let Ok(mut state) = self.state.lock() {
                state.tabs.retain(|tab| tab.tab_id != tab_id);
                if state.active_tab_id == tab_id {
                    state.active_tab_id = state.tabs.first().map(|tab| tab.tab_id).unwrap_or(0);
                    sync_active_tab(&mut state);
                }
                state.generation = state.generation.saturating_add(1);
            }
            let _ = self.send_command(serde_json::json!({"type": "close_tab", "tab_id": tab_id}));
            (self.waker)();
        }

        pub fn select_tab(&self, tab_id: u64) {
            if let Ok(mut state) = self.state.lock() {
                if !state.tabs.iter().any(|tab| tab.tab_id == tab_id) {
                    return;
                }
                state.active_tab_id = tab_id;
                sync_active_tab(&mut state);
                state.generation = state.generation.saturating_add(1);
            }
            let _ = self.send_command(serde_json::json!({"type": "focus_tab", "tab_id": tab_id}));
            (self.waker)();
        }

        pub fn navigate(&self, url: String) {
            let tab_id = self.active_tab_id();
            let navigate = serde_json::json!({
                "type": "navigate",
                "tab_id": tab_id,
                "url": url,
            });
            let sent = self.send_command(navigate);
            if let Ok(mut state) = self.state.lock() {
                if sent {
                    if let Some(tab) = state.tabs.iter_mut().find(|tab| tab.tab_id == tab_id) {
                        tab.url = url;
                    }
                    sync_active_tab(&mut state);
                    state.status = "导航中…".to_string();
                    state.error = None;
                } else {
                    state.error = Some("引擎未连接".to_string());
                    state.status = "引擎未连接，无法导航".to_string();
                }
                state.generation = state.generation.saturating_add(1);
            }
            (self.waker)();
        }

        pub fn go_back(&self) {
            self.send_history_command("back", "后退");
        }

        pub fn go_forward(&self) {
            self.send_history_command("forward", "前进");
        }

        pub fn reload(&self) {
            self.send_history_command("reload", "刷新");
        }

        pub fn add_bookmark(&self, url: String, title: String) {
            let message = serde_json::json!({
                "type": "add_bookmark",
                "request_id": 101,
                "url": url,
                "title": title,
            });
            let _ = self.send_command(message);
        }

        pub fn clear_history(&self) {
            let message = serde_json::json!({"type": "clear_history", "request_id": 102});
            let _ = self.send_command(message);
        }

        pub fn stop(&self) {
            let tab_id = self.active_tab_id();
            let sent = self.send_command(serde_json::json!({"type": "stop", "tab_id": tab_id}));
            self.note_command(sent, "停止");
        }

        pub fn set_zoom(&self, factor: f64) {
            let tab_id = self.active_tab_id();
            let sent = self.send_command(serde_json::json!({
                "type": "set_zoom",
                "tab_id": tab_id,
                "factor": factor,
            }));
            if sent && let Ok(mut state) = self.state.lock() {
                state.zoom = factor;
                state.generation = state.generation.saturating_add(1);
            }
            self.note_command(sent, "缩放");
        }

        pub fn set_audio_muted(&self, muted: bool) {
            let tab_id = self.active_tab_id();
            let sent = self.send_command(serde_json::json!({
                "type": "set_audio_muted",
                "tab_id": tab_id,
                "muted": muted,
            }));
            if sent && let Ok(mut state) = self.state.lock() {
                state.muted = muted;
                state.generation = state.generation.saturating_add(1);
            }
            self.note_command(sent, "静音");
        }

        pub fn remove_bookmark(&self, id: u64) {
            let message = serde_json::json!({
                "type": "remove_bookmark",
                "request_id": 103,
                "id": id,
            });
            let _ = self.send_command(message);
        }

        pub fn remove_site_rule(&self, origin: String, kind: String) {
            let message = serde_json::json!({
                "type": "remove_site_rule",
                "request_id": 104,
                "origin": origin,
                "kind": kind,
            });
            let _ = self.send_command(message);
        }

        pub fn clear_downloads(&self) {
            if let Ok(mut state) = self.state.lock() {
                state.downloads.clear();
                state.generation = state.generation.saturating_add(1);
            }
            (self.waker)();
        }

        pub fn remove_download(&self, id: &str) {
            if let Ok(mut state) = self.state.lock() {
                state.downloads.retain(|entry| entry.id != id);
                state.generation = state.generation.saturating_add(1);
            }
            (self.waker)();
        }

        pub fn set_inspect(&self, enabled: bool) {
            let tab_id = self.active_tab_id();
            let sent = self.send_command(serde_json::json!({
                "type": "set_inspect",
                "tab_id": tab_id,
                "enabled": enabled,
            }));
            self.note_command(sent, "DevTools");
        }

        pub fn clear_site(&self) {
            let tab_id = self.active_tab_id();
            let sent = self.send_command(serde_json::json!({
                "type": "clear_site",
                "tab_id": tab_id,
                "request_id": 201,
            })) && self.send_command(serde_json::json!({
                "type": "clear_site_cache",
                "tab_id": tab_id,
                "request_id": 202,
            }));
            self.note_command(sent, "清理站点");
        }

        pub fn cdp_call(&self, method: String, params: serde_json::Value) {
            let tab_id = self.active_tab_id();
            self.cdp_call_for_tab(tab_id, method, params);
        }

        pub fn cdp_call_for_tab(&self, tab_id: u64, method: String, params: serde_json::Value) {
            let (tab_id, request_id) = match self.state.lock() {
                Ok(mut state) => {
                    state.cdp_request_id = state.cdp_request_id.saturating_add(1);
                    state.cdp_pending = state.cdp_pending.saturating_add(1);
                    state.generation = state.generation.saturating_add(1);
                    (tab_id.max(1), state.cdp_request_id)
                },
                Err(_) => return,
            };
            let message = serde_json::json!({
                "type": "cdp_call",
                "tab_id": tab_id,
                "request_id": request_id,
                "method": method,
                "params": params,
            });
            let sent = self.send_command(message);
            if !sent {
                self.note_command(false, "CDP");
            } else {
                (self.waker)();
            }
        }

        pub fn capture_screenshot(&self) {
            let tab_id = self.active_tab_id();
            self.capture_tab_screenshot(tab_id);
        }

        pub fn capture_tab_screenshot(&self, tab_id: u64) {
            self.cdp_call_for_tab(
                tab_id,
                "Page.captureScreenshot".to_string(),
                serde_json::json!({ "format": "png" }),
            );
        }

        pub fn clear_screenshot(&self) {
            if let Ok(mut state) = self.state.lock() {
                state.screenshot = None;
                state.screenshot_tab = 0;
                state.generation = state.generation.saturating_add(1);
            }
            (self.waker)();
        }

        pub fn refresh_cdp_ledger(&self) {
            let request_id = match self.state.lock() {
                Ok(mut state) => {
                    state.cdp_request_id = state.cdp_request_id.saturating_add(1);
                    state.cdp_request_id
                },
                Err(_) => return,
            };
            let sent = self.send_command(serde_json::json!({
                "type": "cdp_ledger",
                "request_id": request_id,
            }));
            if !sent {
                self.note_command(false, "CDP 账本");
            }
        }

        pub fn set_site_rule(&self, origin: String, kind: String, allow: bool) {
            let message = serde_json::json!({
                "type": "set_site_rule",
                "request_id": 105,
                "entry": {
                    "origin": origin,
                    "kind": kind,
                    "allow": allow,
                },
            });
            let _ = self.send_command(message);
        }

        pub fn clear_profile_data(&self) {
            let sent = self.send_command(serde_json::json!({
                "type": "clear_profile_data",
                "request_id": 203,
                "sites": [],
            }));
            self.note_command(sent, "清理全部站点数据");
        }

        fn note_command(&self, sent: bool, label: &str) {
            if let Ok(mut state) = self.state.lock() {
                if sent {
                    state.error = None;
                } else {
                    state.error = Some("引擎未连接".to_string());
                    state.status = format!(
                        "{}{}",
                        crate::i18n::tr("引擎未连接，无法"),
                        crate::i18n::tr(label)
                    );
                }
                state.generation = state.generation.saturating_add(1);
            }
            (self.waker)();
        }

        fn send_history_command(&self, kind: &str, label: &str) {
            let tab_id = self.active_tab_id();
            let sent = self.send_command(serde_json::json!({"type": kind, "tab_id": tab_id}));
            if let Ok(mut state) = self.state.lock() {
                if sent {
                    state.error = None;
                } else {
                    state.error = Some("引擎未连接".to_string());
                    state.status = format!(
                        "{}{}",
                        crate::i18n::tr("引擎未连接，无法"),
                        crate::i18n::tr(label)
                    );
                }
                state.generation = state.generation.saturating_add(1);
            }
            (self.waker)();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::BrowserClient;

#[cfg(target_arch = "wasm32")]
pub struct BrowserClient {
    state: std::sync::Arc<std::sync::Mutex<BrowserState>>,
}

#[cfg(target_arch = "wasm32")]
impl BrowserClient {
    pub fn start_with_engine(
        _socket_path: String,
        url: String,
        _waker: Waker,
        _launch: Option<EngineLaunch>,
    ) -> Self {
        Self {
            state: std::sync::Arc::new(std::sync::Mutex::new(BrowserState {
                status: "Web 端浏览器 pane 待接入".to_string(),
                tab_url: url,
                ..BrowserState::default()
            })),
        }
    }

    pub fn state(&self) -> std::sync::Arc<std::sync::Mutex<BrowserState>> {
        std::sync::Arc::clone(&self.state)
    }

    pub fn navigate(&self, url: String) {
        if let Ok(mut state) = self.state.lock() {
            state.tab_url = url;
            state.error = Some("Web 端浏览器 pane 暂不可用".to_string());
            state.generation = state.generation.saturating_add(1);
        }
    }

    pub fn go_back(&self) {}

    pub fn go_forward(&self) {}

    pub fn reload(&self) {}

    pub fn add_bookmark(&self, _url: String, _title: String) {}

    pub fn clear_history(&self) {}

    pub fn stop(&self) {}

    pub fn set_zoom(&self, _factor: f64) {}

    pub fn set_audio_muted(&self, _muted: bool) {}

    pub fn remove_bookmark(&self, _id: u64) {}

    pub fn remove_site_rule(&self, _origin: String, _kind: String) {}

    pub fn open_tab(&self, _url: String) -> u64 {
        0
    }

    pub fn close_tab(&self, _tab_id: u64) {}

    pub fn select_tab(&self, _tab_id: u64) {}

    pub fn clear_downloads(&self) {}

    pub fn remove_download(&self, _id: &str) {}

    pub fn set_inspect(&self, _enabled: bool) {}

    pub fn clear_site(&self) {}

    pub fn clear_profile_data(&self) {}

    pub fn set_site_rule(&self, _origin: String, _kind: String, _allow: bool) {}

    pub fn cdp_call(&self, _method: String, _params: serde_json::Value) {}

    pub fn refresh_cdp_ledger(&self) {}

    pub fn capture_screenshot(&self) {}

    pub fn capture_tab_screenshot(&self, _tab_id: u64) {}

    pub fn clear_screenshot(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b64_encode(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b0 = u32::from(chunk[0]);
            let b1 = chunk.get(1).copied().map(u32::from);
            let b2 = chunk.get(2).copied().map(u32::from);
            out.push(TABLE[(b0 >> 2) as usize] as char);
            out.push(TABLE[(((b0 & 0b11) << 4) | (b1.unwrap_or(0) >> 4)) as usize] as char);
            if b1.is_some() {
                out.push(
                    TABLE[(((b1.unwrap_or(0) & 0b1111) << 2) | (b2.unwrap_or(0) >> 6)) as usize]
                        as char,
                );
            } else {
                out.push('=');
            }
            if let Some(b2) = b2 {
                out.push(TABLE[(b2 & 0b11_1111) as usize] as char);
            } else {
                out.push('=');
            }
        }
        out
    }

    #[test]
    fn base64_decode_and_bgra_to_rgba_frame() {
        // BGRA pixels: (B=10,G=20,R=30,A=255), (B=40,G=50,R=60,A=255)
        let bytes = [10u8, 20, 30, 255, 40, 50, 60, 255];
        let encoded = b64_encode(&bytes);
        assert_eq!(base64_decode(&encoded).unwrap(), bytes.to_vec());
        let pixels = decode_cpu_frame(2, 1, &encoded).unwrap();
        assert_eq!(pixels.size(), (2, 1));
        let (_, _, rgba) = pixels.to_rgba().unwrap();
        assert_eq!(rgba, vec![30, 20, 10, 255, 60, 50, 40, 255]);
    }

    #[test]
    fn apply_engine_line_tracks_frames_and_extension_events() {
        let mut state = BrowserState::default();
        apply_engine_line(
            &mut state,
            r#"{"type":"tab_update","tab":{"url":"https://a.test/","title":"A Test","loading":true,"can_go_back":true,"can_go_forward":false}}"#,
        );
        assert_eq!(state.tab_url, "https://a.test/");
        assert_eq!(state.tab_title, "A Test");
        assert!(state.tab_loading);
        assert!(state.can_go_back);
        assert!(!state.can_go_forward);
        let encoded = b64_encode(&[10u8, 20, 30, 255, 40, 50, 60, 255]);
        let frame = format!(
            r#"{{"type":"cpu_frame","tab_id":1,"frame_id":7,"width":2,"height":1,"bgra_b64":"{encoded}"}}"#
        );
        apply_engine_line(&mut state, &frame);
        assert_eq!(state.frame_id, 7);
        assert_eq!(state.cpu_frames, 1);
        assert_eq!(state.width, 2);
        assert!(state.pixels.is_some());
        apply_engine_line(
            &mut state,
            r#"{"type":"shared_frame","tab_id":1,"frame_id":8,"width":800,"height":600,"texture":"tex-42","release_fence":""}"#,
        );
        assert_eq!(state.shared_frames, 1);
        assert_eq!(state.last_shared_texture.as_deref(), Some("tex-42"));
        apply_engine_line(
            &mut state,
            r#"{"type":"extension_popup_requested","ext_id":"abcdefghijklmnopabcdefghijklmnop","url":"popup.html"}"#,
        );
        assert!(state.events.last().unwrap().contains("popup.html"));
        apply_engine_line(
            &mut state,
            r#"{"type":"download","tab_id":1,"file":{"id":"file_1","name":"a.txt","mime":"text/plain","bytes":5,"state":"pending","path":"/tmp/file_1_a.txt"}}"#,
        );
        assert_eq!(state.downloads.len(), 1);
        assert_eq!(state.downloads[0].state, "pending");
        apply_engine_line(
            &mut state,
            r#"{"type":"download","tab_id":1,"file":{"id":"file_1","name":"a.txt","mime":"text/plain","bytes":12,"state":"completed","path":"/tmp/file_1_a.txt"}}"#,
        );
        assert_eq!(state.downloads.len(), 1);
        assert_eq!(state.downloads[0].bytes, 12);
        assert_eq!(state.downloads[0].state, "completed");
    }

    #[test]
    fn apply_engine_line_tracks_bookmarks_history_site_rules_and_cdp_ledger() {
        let mut state = BrowserState::default();
        apply_engine_line(
            &mut state,
            r#"{"type":"bookmarks_state","request_id":1,"bookmarks":[{"id":1,"url":"https://a.test/","title":"A","created_at":1}]}"#,
        );
        assert_eq!(state.bookmarks.len(), 1);
        assert_eq!(state.bookmarks[0].title, "A");
        apply_engine_line(
            &mut state,
            r#"{"type":"history_state","request_id":2,"entries":[{"id":1,"url":"https://a.test/","title":"A","visited_at":5}]}"#,
        );
        assert_eq!(state.history.len(), 1);
        assert_eq!(state.history[0].visited_at, 5);
        apply_engine_line(
            &mut state,
            r#"{"type":"site_rules_state","request_id":3,"entries":[{"origin":"https://a.test","kind":"location","allow":true}]}"#,
        );
        assert_eq!(state.site_rules.len(), 1);
        assert!(state.site_rules[0].allow);
        apply_engine_line(
            &mut state,
            r#"{"type":"cdp_ledger_state","request_id":4,"pending":[{"tab_id":1,"request_id":7,"method":"Page.navigate","session_id":null,"typed":true,"frame_id":null}],"recent_events":[{"tab_id":1,"method":"Runtime.consoleAPICalled","session_id":null}]}"#,
        );
        assert_eq!(state.cdp_pending, 1);
        assert_eq!(state.cdp_events, 1);
    }

    #[test]
    fn cdp_screenshot_response_decodes_png_pixels() {
        fn base64_encode(bytes: &[u8]) -> String {
            const TABLE: &[u8; 64] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut out = String::new();
            for chunk in bytes.chunks(3) {
                let b0 = chunk[0] as u32;
                let b1 = *chunk.get(1).unwrap_or(&0) as u32;
                let b2 = *chunk.get(2).unwrap_or(&0) as u32;
                let n = (b0 << 16) | (b1 << 8) | b2;
                out.push(TABLE[((n >> 18) & 63) as usize] as char);
                out.push(TABLE[((n >> 12) & 63) as usize] as char);
                out.push(if chunk.len() > 1 {
                    TABLE[((n >> 6) & 63) as usize] as char
                } else {
                    '='
                });
                out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
            }
            out
        }
        let png = rune::image::encode_png_rgba8(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255])
            .expect("png fixture");
        let line = serde_json::json!({
            "type": "cdp_response",
            "tab_id": 2,
            "request_id": 9,
            "ok": true,
            "result": { "result": { "data": base64_encode(&png) } },
        })
        .to_string();
        let mut state = BrowserState::default();
        apply_engine_line(&mut state, &line);
        let pixels = state.screenshot.as_ref().expect("screenshot pixels");
        let (width, height, rgba) = pixels.to_rgba().expect("rgba pixels");
        assert_eq!((width, height), (2, 1));
        assert_eq!(rgba.len(), 8);
        assert_eq!(state.screenshot_tab, 2);
    }

    #[test]
    fn cdp_response_and_event_update_ledger_summary() {
        let mut state = BrowserState::default();
        apply_engine_line(
            &mut state,
            r#"{"type":"cdp_response","tab_id":1,"request_id":7,"ok":true,"result":{"result":{"value":3,"type":"number"}}}"#,
        );
        assert!(state.cdp_last.as_deref().unwrap_or("").contains("cdp #7 ok=true"));
        assert!(state.cdp_last.as_deref().unwrap_or("").contains("\"value\":3"));
        apply_engine_line(
            &mut state,
            r#"{"type":"cdp_event","tab_id":1,"method":"Runtime.executionContextCreated","params":{}}"#,
        );
        assert_eq!(state.cdp_events, 1);
        assert!(state.events.iter().any(|event| event.contains("Runtime.executionContextCreated")));
    }

    #[test]
    fn origin_from_url_extracts_scheme_and_host_port() {
        assert_eq!(
            origin_from_url("https://Example.COM:8443/path?q=1"),
            Some("https://example.com:8443".to_string())
        );
        assert_eq!(
            origin_from_url("http://127.0.0.1:3080/x"),
            Some("http://127.0.0.1:3080".into())
        );
        assert_eq!(origin_from_url("about:blank"), None);
        assert_eq!(origin_from_url("https://"), None);
    }

    #[test]
    fn dsh_local_app_url_detection_matches_local_auth_ports() {
        assert!(is_dsh_local_app_url("http://127.0.0.1:3080"));
        assert!(is_dsh_local_app_url("http://127.0.0.1:3080/?token=abc"));
        assert!(is_dsh_local_app_url("https://localhost:3080/session/1"));
        assert!(is_dsh_local_app_url("http://[::1]:3080/"));
        assert!(is_dsh_local_app_url("http://127.0.0.2:3080"));
        assert!(!is_dsh_local_app_url("http://127.0.0.1:3080/api"));
        assert!(!is_dsh_local_app_url("http://127.0.0.1:3080/api/status"));
        assert!(!is_dsh_local_app_url("http://127.0.0.1:5173"));
        assert!(!is_dsh_local_app_url("http://192.168.1.10:3080"));
        assert!(!is_dsh_local_app_url("http://127.0.0.1"));
        assert!(!is_dsh_local_app_url("ftp://127.0.0.1:3080"));
        assert!(!is_dsh_local_app_url("not a url"));
    }

    #[test]
    fn bookmark_html_roundtrip_and_parse() {
        let bookmarks = vec![
            BookmarkView { id: 1, url: "https://a.test/?q=1&x=2".into(), title: "A & B".into() },
            BookmarkView { id: 2, url: "https://b.test/".into(), title: "B".into() },
        ];
        let html = bookmarks_to_html(&bookmarks);
        let parsed = parse_bookmark_html(&html);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].0, "https://a.test/?q=1&x=2");
        assert_eq!(parsed[0].1, "A & B");
        assert_eq!(parsed[1].0, "https://b.test/");
        let custom = parse_bookmark_html("<A HREF='https://c.test'>C &amp; D</A>");
        assert_eq!(custom, vec![("https://c.test".into(), "C & D".into())]);
        assert!(parse_bookmark_html("<p>no links</p>").is_empty());
    }

    #[test]
    fn profile_dirs_and_download_source_url() {
        assert_eq!(profile_dir_name("shared"), "rune-profile");
        assert_eq!(profile_dir_name("isolated"), "rune-profile-isolated");
        assert_eq!(profile_dir_name("silent"), "rune-profile-silent");
        let mut state = BrowserState::default();
        apply_engine_line(
            &mut state,
            r#"{"type":"download","file":{"id":"file_1","name":"a.txt","bytes":4,"state":"failed","path":"/tmp/a.txt","error":"network_failed","source_url":"https://a.test/file"}}"#,
        );
        assert_eq!(state.downloads.len(), 1);
        assert_eq!(state.downloads[0].source_url.as_deref(), Some("https://a.test/file"));
        assert_eq!(state.downloads[0].error.as_deref(), Some("network_failed"));
    }

    #[test]
    fn tab_updates_track_pool_and_switch_active_frames() {
        let mut state = BrowserState {
            tabs: vec![BrowserTabView {
                tab_id: 1,
                url: "https://a.test".into(),
                ..Default::default()
            }],
            active_tab_id: 1,
            next_tab_id: 2,
            ..Default::default()
        };
        sync_active_tab(&mut state);
        apply_engine_line(
            &mut state,
            r#"{"type":"tab_update","tab":{"tab_id":2,"url":"https://b.test","title":"B","loading":false,"can_go_back":true,"can_go_forward":false,"muted":true,"favicon":"data:image/png;base64,AA=="}}"#,
        );
        assert_eq!(state.tabs.len(), 2);
        assert_eq!(state.active_tab_id, 1);
        assert_eq!(state.tab_url, "https://a.test");
        state.active_tab_id = 2;
        sync_active_tab(&mut state);
        assert_eq!(state.tab_url, "https://b.test");
        assert!(state.muted);
        assert_eq!(state.favicon.as_deref(), Some("data:image/png;base64,AA=="));
        apply_engine_line(&mut state, r#"{"type":"tab_closed","tab_id":2}"#);
        assert_eq!(state.tabs.len(), 1);
        assert_eq!(state.active_tab_id, 1);
        assert_eq!(state.tab_url, "https://a.test");
    }

    #[test]
    fn zoom_steps_and_clamps() {
        assert_eq!(step_zoom(1.0, 0.1), 1.1);
        assert_eq!(step_zoom(5.0, 0.1), 5.0);
        assert_eq!(step_zoom(0.25, -0.1), 0.3);
        assert_eq!(step_zoom(f64::NAN, 0.1), 1.1);
    }

    #[test]
    fn apply_engine_line_reports_decode_errors() {
        let mut state = BrowserState::default();
        apply_engine_line(
            &mut state,
            r#"{"type":"cpu_frame","tab_id":1,"frame_id":1,"width":2,"height":2,"bgra_b64":"AAAA"}"#,
        );
        assert!(state.error.as_deref().unwrap().contains("解码失败"));
        assert!(state.pixels.is_none());
    }
}
