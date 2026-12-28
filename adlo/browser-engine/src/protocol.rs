//! Wire protocol primitives for the Adlo Browser Engine sidecar.
//!
//! Ported from OpenCode `apps/browser-engine/src/wire/mod.rs` (MIT, see
//! `NOTICE.md`). The full HostMsg/EngineMsg enum set is ported with the CEF OSR
//! host loop; this module owns the shared framing constants and small enums.

use serde::{Deserialize, Serialize};

pub const MOD_SHIFT: u8 = 1 << 0;
pub const MOD_CTRL: u8 = 1 << 1;
pub const MOD_ALT: u8 = 1 << 2;
pub const MOD_CMD: u8 = 1 << 3;
/// Damage-aware shared-memory CPU OSR transport version negotiated in Hello/Ready.
pub const CPU_SHM_PROTOCOL_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Playback {
    #[default]
    Idle,
    Started,
    Playing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpuPixelFormat {
    #[default]
    Bgra8Premul,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointerBtn {
    #[default]
    Primary,
    Secondary,
    Middle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorKind {
    #[default]
    Default,
    Pointer,
    Text,
    Crosshair,
    ResizeColumn,
    ResizeRow,
    Grab,
    Grabbing,
    NotAllowed,
    Move,
}

/// Encode one newline-delimited JSON wire message.
pub fn encode_line<T: Serialize>(message: &T) -> Result<String, serde_json::Error> {
    let mut line = serde_json::to_string(message)?;
    line.push('\n');
    Ok(line)
}

/// Decode one newline-delimited JSON wire message.
pub fn decode_line<T: for<'de> Deserialize<'de>>(line: &str) -> Result<T, serde_json::Error> {
    serde_json::from_str(line.trim_end_matches(['\r', '\n']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_constants_match_reference_protocol() {
        assert_eq!(MOD_SHIFT | MOD_CTRL | MOD_ALT | MOD_CMD, 0b1111);
        assert_eq!(MOD_SHIFT, 1);
        assert_eq!(MOD_CMD, 8);
        assert_eq!(CPU_SHM_PROTOCOL_VERSION, 1);
    }

    #[test]
    fn enums_use_snake_case_wire_names() {
        assert_eq!(serde_json::to_string(&Playback::Started).unwrap(), "\"started\"");
        assert_eq!(
            serde_json::to_string(&CpuPixelFormat::Bgra8Premul).unwrap(),
            "\"bgra8_premul\""
        );
        assert_eq!(serde_json::to_string(&CursorKind::ResizeColumn).unwrap(), "\"resize_column\"");
        assert_eq!(serde_json::from_str::<PointerBtn>("\"primary\"").unwrap(), PointerBtn::Primary);
    }

    #[test]
    fn line_framing_roundtrips_newline_delimited_json() {
        let encoded = encode_line(&Playback::Playing).unwrap();
        assert!(encoded.ends_with('\n'));
        assert_eq!(decode_line::<Playback>(&encoded).unwrap(), Playback::Playing);
        assert!(decode_line::<Playback>("not-json").is_err());
    }
}
