//! Wire protocol primitives for the Adlo Browser Engine sidecar.
//!
//! Owns newline-delimited JSON framing and base64 frame-payload encoding; the
//! wire message/type definitions live in [`crate::wire`].

use serde::Serialize;

/// Encode one newline-delimited JSON wire message.
pub fn encode_line<T: Serialize>(message: &T) -> Result<String, serde_json::Error> {
    let mut line = serde_json::to_string(message)?;
    line.push('\n');
    Ok(line)
}

/// Standard base64 encoding (no line breaks) for CPU BGRA frame payloads.
pub fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map(u32::from);
        let b2 = chunk.get(2).copied().map(u32::from);
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0b11) << 4) | (b1.unwrap_or(0) >> 4)) as usize] as char);
        if let Some(b1) = b1 {
            out.push(TABLE[(((b1 & 0b1111) << 2) | (b2.unwrap_or(0) >> 6)) as usize] as char);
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

/// Decode one newline-delimited JSON wire message (test helper).
#[cfg(test)]
pub fn decode_line<T: for<'de> serde::Deserialize<'de>>(
    line: &str,
) -> Result<T, serde_json::Error> {
    serde_json::from_str(line.trim_end_matches(['\r', '\n']))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{
        CPU_SHM_PROTOCOL_VERSION, CookieSameSite, CpuPixelFormat, CursorKind, MOD_ALT, MOD_CMD,
        MOD_CTRL, MOD_SHIFT, Playback, PointerBtn,
    };

    #[test]
    fn wire_constants_match_reference_protocol() {
        assert_eq!(MOD_SHIFT | MOD_CTRL | MOD_ALT | MOD_CMD, 0b1111);
        assert_eq!(MOD_SHIFT, 1);
        assert_eq!(MOD_CMD, 8);
        assert_eq!(CPU_SHM_PROTOCOL_VERSION, 1);
    }

    #[test]
    fn enums_use_snake_case_wire_names() {
        assert_eq!(
            serde_json::to_string(&Playback::Started).unwrap(),
            "\"started\""
        );
        assert_eq!(
            serde_json::to_string(&CpuPixelFormat::Bgra8Premul).unwrap(),
            "\"bgra8_premul\""
        );
        assert_eq!(
            serde_json::to_string(&CursorKind::ResizeColumn).unwrap(),
            "\"resize_column\""
        );
        assert_eq!(
            serde_json::from_str::<PointerBtn>("\"primary\"").unwrap(),
            PointerBtn::Primary
        );
    }

    #[test]
    fn base64_encodes_frame_payloads() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"hello"), "aGVsbG8=");
    }

    #[test]
    fn line_framing_roundtrips_newline_delimited_json() {
        let encoded = encode_line(&CookieSameSite::Lax).unwrap();
        assert!(encoded.ends_with('\n'));
        assert_eq!(
            decode_line::<CookieSameSite>(&encoded).unwrap(),
            CookieSameSite::Lax
        );
        assert!(decode_line::<CookieSameSite>("not-json").is_err());
    }
}
