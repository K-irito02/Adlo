//! Host-side wire codec for the `adlo-browser-engine` newline-JSON socket.
//!
//! The engine crate owns the canonical `HostMsg`/`EngineMsg` definitions. This
//! module mirrors only the host subset R5a uses and decodes CPU frames once from
//! base64 BGRA8 into RGBA8 for rendering.

use serde::Deserialize;
use serde_json::{Value, json};

/// Encode one newline-delimited JSON wire message.
pub fn encode_line(value: &Value) -> Result<String, String> {
    let mut line = serde_json::to_string(value).map_err(|error| error.to_string())?;
    line.push('\n');
    Ok(line)
}

/// Host handshake asking for CPU software frames.
pub fn hello_message(pid: u32) -> Value {
    json!({
        "type": "hello",
        "mach_service": null,
        "pid": pid,
        "prompts": false,
        "extensions": false,
        "download_save": false,
        "tab_lifecycle": false,
        "software_frames": true,
        "cpu_shm_version": 0,
    })
}

pub fn open_tab_message(
    tab_id: u64,
    url: &str,
    width_pt: f32,
    height_pt: f32,
    scale: f32,
    focused: bool,
) -> Value {
    json!({
        "type": "open_tab",
        "tab_id": tab_id,
        "url": url,
        "width_pt": width_pt,
        "height_pt": height_pt,
        "scale": scale,
        "focused": focused,
        "context": { "kind": "default" },
        "agent_driven": false,
    })
}

pub fn navigate_message(tab_id: u64, url: &str) -> Value {
    json!({ "type": "navigate", "tab_id": tab_id, "url": url })
}

pub fn back_message(tab_id: u64) -> Value {
    json!({ "type": "back", "tab_id": tab_id })
}

pub fn forward_message(tab_id: u64) -> Value {
    json!({ "type": "forward", "tab_id": tab_id })
}

pub fn reload_message(tab_id: u64) -> Value {
    json!({ "type": "reload", "tab_id": tab_id, "ignore_cache": false })
}

pub fn stop_message(tab_id: u64) -> Value {
    json!({ "type": "stop", "tab_id": tab_id })
}

pub fn focus_message(tab_id: u64, focused: bool) -> Value {
    json!({ "type": "focus_tab", "tab_id": tab_id, "focused": focused })
}

pub fn mouse_move_message(tab_id: u64, x: f32, y: f32, mods: u8, leave: bool) -> Value {
    json!({
        "type": "mouse_move",
        "tab_id": tab_id,
        "x": x,
        "y": y,
        "mods": mods,
        "leave": leave,
    })
}

pub fn mouse_button_message(
    tab_id: u64,
    x: f32,
    y: f32,
    button: &str,
    up: bool,
    clicks: u32,
    mods: u8,
) -> Value {
    json!({
        "type": "mouse_button",
        "tab_id": tab_id,
        "x": x,
        "y": y,
        "button": button,
        "up": up,
        "clicks": clicks,
        "mods": mods,
    })
}

pub fn wheel_message(tab_id: u64, x: f32, y: f32, dx: f32, dy: f32, mods: u8) -> Value {
    json!({
        "type": "wheel",
        "tab_id": tab_id,
        "x": x,
        "y": y,
        "dx": dx,
        "dy": dy,
        "mods": mods,
    })
}

pub fn key_message(
    tab_id: u64,
    down: bool,
    text: Option<&str>,
    named: Option<&str>,
    mods: u8,
) -> Value {
    json!({
        "type": "key",
        "tab_id": tab_id,
        "down": down,
        "text": text,
        "named": named,
        "mods": mods,
    })
}

pub fn ime_message(tab_id: u64, commit: Option<&str>, preedit: Option<&str>) -> Value {
    json!({
        "type": "ime",
        "tab_id": tab_id,
        "commit": commit,
        "preedit": preedit,
    })
}

pub fn paste_text_message(tab_id: u64, text: &str) -> Value {
    json!({ "type": "paste_text", "tab_id": tab_id, "text": text })
}

pub fn copy_selection_message(tab_id: u64, cut: bool) -> Value {
    json!({ "type": "copy_selection", "tab_id": tab_id, "cut": cut })
}

pub fn close_tab_message(tab_id: u64) -> Value {
    json!({ "type": "close_tab", "tab_id": tab_id })
}

pub fn pause_download_message(file_id: &str) -> Value {
    json!({ "type": "pause_download", "file_id": file_id })
}

pub fn resume_download_message(file_id: &str) -> Value {
    json!({ "type": "resume_download", "file_id": file_id })
}

pub fn cancel_download_message(file_id: &str) -> Value {
    json!({ "type": "cancel_download", "file_id": file_id })
}

pub fn resize_message(tab_id: u64, width_pt: f32, height_pt: f32, scale: f32) -> Value {
    json!({
        "type": "resize",
        "tab_id": tab_id,
        "width_pt": width_pt,
        "height_pt": height_pt,
        "scale": scale,
    })
}

pub fn shutdown_message() -> Value {
    json!({ "type": "shutdown" })
}

/// Tab metadata carried by an engine `tab_update`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineTab {
    pub tab_id: u64,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub favicon: Option<String>,
    pub favicon_urls: Vec<String>,
}

#[derive(Deserialize)]
struct RawTab {
    tab_id: u64,
    #[serde(default)]
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    loading: bool,
    #[serde(default)]
    can_go_back: bool,
    #[serde(default)]
    can_go_forward: bool,
    #[serde(default)]
    favicon: Option<String>,
    #[serde(default)]
    favicon_urls: Vec<String>,
}

impl EngineTab {
    fn from_value(value: &Value) -> Result<Self, String> {
        let raw: RawTab =
            serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
        Ok(Self {
            tab_id: raw.tab_id,
            url: raw.url,
            title: raw.title,
            loading: raw.loading,
            can_go_back: raw.can_go_back,
            can_go_forward: raw.can_go_forward,
            favicon: raw.favicon,
            favicon_urls: raw.favicon_urls,
        })
    }
}

/// Decoded `EngineMsg::Download` payload (`file` object).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineDownloadFile {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub bytes: u64,
    pub total_bytes: Option<u64>,
    pub state: String,
    pub path: String,
    pub error: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Deserialize)]
struct RawDownloadFile {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    mime: String,
    #[serde(default)]
    bytes: u64,
    #[serde(default)]
    total_bytes: Option<u64>,
    #[serde(default)]
    state: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    source_url: Option<String>,
}

impl EngineDownloadFile {
    fn from_value(value: &Value) -> Result<Self, String> {
        let raw: RawDownloadFile =
            serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
        Ok(Self {
            id: raw.id,
            name: raw.name,
            mime: raw.mime,
            bytes: raw.bytes,
            total_bytes: raw.total_bytes,
            state: raw.state,
            path: raw.path,
            error: raw.error,
            source_url: raw.source_url,
        })
    }
}

/// Decoded engine-to-host messages relevant to R5a.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineInbound {
    Ready {
        chromium_major: u32,
        pid: u32,
        software_frames: bool,
        downloads: bool,
        extensions: bool,
        /// True when the engine reported capability fields and none of the CEF
        /// capabilities (`software_frames`/`downloads`/`extensions`) were set.
        /// A default non-CEF build must surface as unavailable, never fake success.
        non_cef: bool,
    },
    TabUpdate {
        tab: EngineTab,
    },
    Download {
        tab_id: u64,
        file: EngineDownloadFile,
    },
    TabClosed {
        tab_id: u64,
    },
    CpuFrame {
        tab_id: u64,
        frame_id: u64,
        width: u32,
        height: u32,
        bgra: Vec<u8>,
    },
    CopiedText {
        tab_id: u64,
        text: String,
    },
    Error {
        message: String,
    },
    Other {
        kind: String,
    },
}

/// Parse one engine newline-JSON message.
pub fn parse_engine_line(line: &str) -> Result<EngineInbound, String> {
    let value: Value =
        serde_json::from_str(line.trim()).map_err(|error| format!("invalid JSON: {error}"))?;
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| "wire message is missing string type".to_string())?;
    match kind {
        "ready" => {
            let chromium_major = value
                .get("chromium_major")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32;
            let pid = value.get("pid").and_then(Value::as_u64).unwrap_or(0) as u32;
            let software_frames = value
                .get("software_frames")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let downloads = value
                .get("downloads")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let extensions = value
                .get("extensions")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let has_capability_fields = value.get("software_frames").is_some()
                || value.get("downloads").is_some()
                || value.get("extensions").is_some();
            let non_cef = has_capability_fields && !(software_frames || downloads || extensions);
            Ok(EngineInbound::Ready {
                chromium_major,
                pid,
                software_frames,
                downloads,
                extensions,
                non_cef,
            })
        }
        "tab_update" => {
            let tab_value = value
                .get("tab")
                .ok_or_else(|| "tab_update is missing tab".to_string())?;
            Ok(EngineInbound::TabUpdate {
                tab: EngineTab::from_value(tab_value)?,
            })
        }
        "tab_closed" => {
            let tab_id = value
                .get("tab_id")
                .and_then(Value::as_u64)
                .ok_or_else(|| "tab_closed is missing tab_id".to_string())?;
            Ok(EngineInbound::TabClosed { tab_id })
        }
        "download" => {
            let tab_id = value
                .get("tab_id")
                .and_then(Value::as_u64)
                .ok_or_else(|| "download is missing tab_id".to_string())?;
            let file_value = value
                .get("file")
                .ok_or_else(|| "download is missing file".to_string())?;
            Ok(EngineInbound::Download {
                tab_id,
                file: EngineDownloadFile::from_value(file_value)?,
            })
        }
        "cpu_frame" => {
            let tab_id = value
                .get("tab_id")
                .and_then(Value::as_u64)
                .ok_or_else(|| "cpu_frame is missing tab_id".to_string())?;
            let frame_id = value
                .get("frame_id")
                .and_then(Value::as_u64)
                .ok_or_else(|| "cpu_frame is missing frame_id".to_string())?;
            let width = value
                .get("width")
                .and_then(Value::as_u64)
                .ok_or_else(|| "cpu_frame is missing width".to_string())?
                as u32;
            let height = value
                .get("height")
                .and_then(Value::as_u64)
                .ok_or_else(|| "cpu_frame is missing height".to_string())?
                as u32;
            let bgra_b64 = value
                .get("bgra_b64")
                .and_then(Value::as_str)
                .ok_or_else(|| "cpu_frame is missing bgra_b64".to_string())?;
            let bgra = base64_decode(bgra_b64)?;
            Ok(EngineInbound::CpuFrame {
                tab_id,
                frame_id,
                width,
                height,
                bgra,
            })
        }
        "copied_text" => {
            let tab_id = value
                .get("tab_id")
                .and_then(Value::as_u64)
                .ok_or_else(|| "copied_text is missing tab_id".to_string())?;
            let text = value
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            Ok(EngineInbound::CopiedText { tab_id, text })
        }
        "error" => {
            let message = value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("browser engine error")
                .to_string();
            Ok(EngineInbound::Error { message })
        }
        other => Ok(EngineInbound::Other {
            kind: other.to_string(),
        }),
    }
}

/// Convert a BGRA8 buffer to RGBA8, validating exact dimensions.
pub fn bgra_to_rgba(bgra: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("frame dimensions must be non-zero".into());
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "frame dimensions overflow".to_string())?;
    if bgra.len() != expected {
        return Err(format!(
            "frame byte length {} does not match {width}x{height}x4 ({expected})",
            bgra.len()
        ));
    }
    let mut rgba = Vec::with_capacity(expected);
    for pixel in bgra.chunks_exact(4) {
        rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    Ok(rgba)
}

/// Decode one base64 BGRA CPU frame into RGBA bytes.
#[cfg(test)]
pub fn decode_cpu_frame(bgra_b64: &str, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let bgra = base64_decode(bgra_b64)?;
    bgra_to_rgba(&bgra, width, height)
}

const BASE64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map(u32::from);
        let b2 = chunk.get(2).copied().map(u32::from);
        out.push(BASE64_TABLE[(b0 >> 2) as usize] as char);
        out.push(BASE64_TABLE[(((b0 & 0b11) << 4) | (b1.unwrap_or(0) >> 4)) as usize] as char);
        if let Some(b1) = b1 {
            out.push(
                BASE64_TABLE[(((b1 & 0b1111) << 2) | (b2.unwrap_or(0) >> 6)) as usize] as char,
            );
        } else {
            out.push('=');
        }
        if let Some(b2) = b2 {
            out.push(BASE64_TABLE[(b2 & 0b11_1111) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    if clean.len() % 4 != 0 {
        return Err("base64 length is not a multiple of 4".into());
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for (chunk_index, chunk) in clean.chunks(4).enumerate() {
        let last_chunk = chunk_index + 1 == clean.len() / 4;
        let mut values = [0u8; 4];
        let mut padding = 0usize;
        for (index, byte) in chunk.iter().copied().enumerate() {
            if byte == b'=' {
                if !last_chunk || index < 2 {
                    return Err("invalid base64 padding".into());
                }
                padding += 1;
                values[index] = 0;
                continue;
            }
            if padding > 0 {
                return Err("base64 data after padding".into());
            }
            values[index] = match byte {
                b'A'..=b'Z' => byte - b'A',
                b'a'..=b'z' => byte - b'a' + 26,
                b'0'..=b'9' => byte - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return Err(format!("invalid base64 character: {}", byte as char)),
            };
        }
        let combined = (u32::from(values[0]) << 18)
            | (u32::from(values[1]) << 12)
            | (u32::from(values[2]) << 6)
            | u32::from(values[3]);
        out.push((combined >> 16) as u8);
        if padding < 2 {
            out.push((combined >> 8) as u8);
        }
        if padding < 1 {
            out.push(combined as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
