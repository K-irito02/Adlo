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

#[cfg(test)]
const BASE64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[cfg(test)]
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
mod tests {
    use super::*;

    #[test]
    fn host_messages_are_newline_framed_snake_case_json() {
        let hello = hello_message(42);
        assert_eq!(hello["type"], "hello");
        assert_eq!(hello["pid"], 42);
        assert_eq!(hello["software_frames"], true);
        let line = encode_line(&hello).unwrap();
        assert!(line.ends_with('\n'));
        assert_eq!(line.matches('\n').count(), 1);

        let open = open_tab_message(3, "https://example.test", 800.0, 600.0, 1.5, true);
        assert_eq!(open["type"], "open_tab");
        assert_eq!(open["tab_id"], 3);
        assert_eq!(open["width_pt"], 800.0);
        assert_eq!(open["height_pt"], 600.0);
        assert_eq!(open["scale"], 1.5);
        assert_eq!(open["focused"], true);
        assert_eq!(open["url"], "https://example.test");

        assert_eq!(navigate_message(3, "https://a.test")["tab_id"], 3);
        assert_eq!(back_message(3)["type"], "back");
        assert_eq!(forward_message(3)["type"], "forward");
        assert_eq!(reload_message(3)["type"], "reload");
        assert_eq!(stop_message(3)["type"], "stop");
        let focus = focus_message(3, true);
        assert_eq!(focus["type"], "focus_tab");
        assert_eq!(focus["tab_id"], 3);
        assert_eq!(focus["focused"], true);
        assert_eq!(focus_message(3, false)["focused"], false);
        let move_msg = mouse_move_message(3, 12.5, 20.0, 5, false);
        assert_eq!(move_msg["type"], "mouse_move");
        assert_eq!(move_msg["tab_id"], 3);
        assert_eq!(move_msg["x"], 12.5);
        assert_eq!(move_msg["y"], 20.0);
        assert_eq!(move_msg["mods"], 5);
        assert_eq!(move_msg["leave"], false);
        let leave = mouse_move_message(3, 0.0, 0.0, 0, true);
        assert_eq!(leave["leave"], true);
        let button = mouse_button_message(3, 10.0, 11.0, "secondary", true, 2, 2);
        assert_eq!(button["type"], "mouse_button");
        assert_eq!(button["button"], "secondary");
        assert_eq!(button["up"], true);
        assert_eq!(button["clicks"], 2);
        assert_eq!(button["mods"], 2);
        let wheel = wheel_message(3, 5.0, 6.0, -4.0, 24.0, 1);
        assert_eq!(wheel["type"], "wheel");
        assert_eq!(wheel["dx"], -4.0);
        assert_eq!(wheel["dy"], 24.0);
        assert_eq!(wheel["mods"], 1);
        let key = key_message(3, true, Some("a"), None, 1);
        assert_eq!(key["type"], "key");
        assert_eq!(key["down"], true);
        assert_eq!(key["text"], "a");
        assert_eq!(key["named"], Value::Null);
        assert_eq!(key["mods"], 1);
        let ime = ime_message(3, None, Some("ni"));
        assert_eq!(ime["type"], "ime");
        assert_eq!(ime["commit"], Value::Null);
        assert_eq!(ime["preedit"], "ni");
        let paste = paste_text_message(5, "hello");
        assert_eq!(paste["type"], "paste_text");
        assert_eq!(paste["tab_id"], 5);
        assert_eq!(paste["text"], "hello");
        let copy = copy_selection_message(5, false);
        assert_eq!(copy["type"], "copy_selection");
        assert_eq!(copy["tab_id"], 5);
        assert_eq!(copy["cut"], false);
        assert_eq!(close_tab_message(3)["type"], "close_tab");
        for (message, kind) in [
            (pause_download_message("file_1"), "pause_download"),
            (resume_download_message("file_1"), "resume_download"),
            (cancel_download_message("file_1"), "cancel_download"),
        ] {
            assert_eq!(message["type"], kind);
            assert_eq!(message["file_id"], "file_1");
        }
        let resize = resize_message(3, 640.0, 480.0, 2.0);
        assert_eq!(resize["type"], "resize");
        assert_eq!(resize["width_pt"], 640.0);
        assert_eq!(resize["scale"], 2.0);
        assert_eq!(shutdown_message()["type"], "shutdown");
    }

    #[test]
    fn base64_round_trips_and_rejects_invalid_input() {
        for bytes in [
            &b""[..],
            &b"f"[..],
            &b"fo"[..],
            &b"foo"[..],
            &b"hello"[..],
            &[0x10, 0x20, 0x30, 0xff][..],
        ] {
            let encoded = base64_encode(bytes);
            assert_eq!(base64_decode(&encoded).unwrap(), bytes);
        }
        assert_eq!(base64_encode(&[0x10, 0x20, 0x30, 0xff]), "ECAw/w==");
        assert!(base64_decode("!!").is_err());
        assert!(base64_decode("abc").is_err());
        assert!(base64_decode("Zg=a").is_err());
    }

    #[test]
    fn cpu_frame_decodes_base64_bgra_to_rgba() {
        // BGRA [B=0x10, G=0x20, R=0x30, A=0xff] -> RGBA [0x30, 0x20, 0x10, 0xff].
        let rgba = decode_cpu_frame("ECAw/w==", 1, 1).unwrap();
        assert_eq!(rgba, vec![0x30, 0x20, 0x10, 0xff]);

        let bgra = [0x10, 0x20, 0x30, 0xff, 0x01, 0x02, 0x03, 0x04];
        let rgba = bgra_to_rgba(&bgra, 2, 1).unwrap();
        assert_eq!(rgba, vec![0x30, 0x20, 0x10, 0xff, 0x03, 0x02, 0x01, 0x04]);
        assert!(bgra_to_rgba(&bgra, 1, 1).is_err());
        assert!(bgra_to_rgba(&bgra, 0, 1).is_err());
    }

    #[test]
    fn engine_messages_parse_ready_tab_and_error_shapes() {
        let ready = parse_engine_line(
            r#"{"type":"ready","chromium_major":158,"pid":9,"downloads":true,"software_frames":true}"#,
        )
        .unwrap();
        assert_eq!(
            ready,
            EngineInbound::Ready {
                chromium_major: 158,
                pid: 9,
                software_frames: true,
                downloads: true,
                extensions: false,
                non_cef: false,
            }
        );

        let non_cef = parse_engine_line(
            r#"{"type":"ready","chromium_major":158,"pid":9,"downloads":false,"software_frames":false,"extensions":false}"#,
        )
        .unwrap();
        assert!(matches!(
            non_cef,
            EngineInbound::Ready { non_cef: true, .. }
        ));

        let tab = parse_engine_line(
            r#"{"type":"tab_update","tab":{"tab_id":4,"url":"https://x.test","title":"X","loading":true,"can_go_back":true,"can_go_forward":false,"zoom":1.0,"cursor":"default"}}"#,
        )
        .unwrap();
        assert_eq!(
            tab,
            EngineInbound::TabUpdate {
                tab: EngineTab {
                    tab_id: 4,
                    url: "https://x.test".into(),
                    title: "X".into(),
                    loading: true,
                    can_go_back: true,
                    can_go_forward: false,
                }
            }
        );

        assert_eq!(
            parse_engine_line(r#"{"type":"tab_closed","tab_id":4}"#).unwrap(),
            EngineInbound::TabClosed { tab_id: 4 }
        );

        let frame = parse_engine_line(
            r#"{"type":"cpu_frame","tab_id":4,"frame_id":11,"width":1,"height":1,"bgra_b64":"ECAw/w=="}"#,
        )
        .unwrap();
        assert_eq!(
            frame,
            EngineInbound::CpuFrame {
                tab_id: 4,
                frame_id: 11,
                width: 1,
                height: 1,
                bgra: vec![0x10, 0x20, 0x30, 0xff],
            }
        );

        assert_eq!(
            parse_engine_line(r#"{"type":"error","message":"bad command"}"#).unwrap(),
            EngineInbound::Error {
                message: "bad command".into()
            }
        );
        assert_eq!(
            parse_engine_line(r#"{"type":"bookmarks_state","request_id":1}"#).unwrap(),
            EngineInbound::Other {
                kind: "bookmarks_state".into()
            }
        );

        let download = parse_engine_line(
            r#"{"type":"download","tab_id":4,"file":{"id":"file_1","name":"a.bin","mime":"application/octet-stream","bytes":12,"total_bytes":24,"state":"pending","path":"C:/dl/a.bin","source_url":"https://x.test/a.bin"}}"#,
        )
        .unwrap();
        assert_eq!(
            download,
            EngineInbound::Download {
                tab_id: 4,
                file: EngineDownloadFile {
                    id: "file_1".into(),
                    name: "a.bin".into(),
                    mime: "application/octet-stream".into(),
                    bytes: 12,
                    total_bytes: Some(24),
                    state: "pending".into(),
                    path: "C:/dl/a.bin".into(),
                    error: None,
                    source_url: Some("https://x.test/a.bin".into()),
                }
            }
        );
        let copied =
            parse_engine_line(r#"{"type":"copied_text","tab_id":4,"text":"hello"}"#).unwrap();
        assert_eq!(
            copied,
            EngineInbound::CopiedText {
                tab_id: 4,
                text: "hello".into(),
            }
        );
        let failed = parse_engine_line(
            r#"{"type":"download","tab_id":4,"file":{"id":"file_1","name":"a.bin","mime":"","bytes":24,"state":"failed","path":"C:/dl/a.bin","error":"too_large"}}"#,
        )
        .unwrap();
        assert!(matches!(
            failed,
            EngineInbound::Download { file, .. }
                if file.state == "failed" && file.error.as_deref() == Some("too_large")
        ));
        assert!(parse_engine_line(r#"{"type":"download","tab_id":4}"#).is_err());
        assert!(parse_engine_line("not-json").is_err());
        assert!(parse_engine_line(r#"{"type":"cpu_frame"}"#).is_err());
    }
}
