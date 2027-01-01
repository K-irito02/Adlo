//! Terminal image payload (kitty / sixel) decoding into Rune pixel buffers.
//!
//! The backend stores placement metadata on `TerminalSnapshot::graphics` and
//! base64 payloads on `GET /api/v1/pty/graphics`. This module decodes the
//! payloads without touching the network or the view so the pure reducer can
//! cache decoded pixels per session.

use adlo_protocol::{TerminalGraphic, TerminalGraphicPlacement, TerminalGraphicProtocol};

/// One decoded graphic anchored on the visible grid.
pub struct TerminalGraphicEntry {
    pub placement: TerminalGraphicPlacement,
    pub pixels: rune::Pixels,
}

impl std::fmt::Debug for TerminalGraphicEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TerminalGraphicEntry")
            .field("placement", &self.placement)
            .finish()
    }
}

impl Clone for TerminalGraphicEntry {
    fn clone(&self) -> Self {
        Self {
            placement: self.placement.clone(),
            pixels: self.pixels.clone(),
        }
    }
}

impl PartialEq for TerminalGraphicEntry {
    fn eq(&self, other: &Self) -> bool {
        self.placement == other.placement
    }
}

/// Decode base64 (standard alphabet, optional whitespace, optional padding).
pub(crate) fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut accumulator: u32 = 0;
    let mut bits = 0u32;
    for byte in input.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        accumulator = (accumulator << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((accumulator >> bits) as u8);
            accumulator &= (1 << bits) - 1;
        }
    }
    if bits == 6 {
        // A dangling sextet cannot form a byte.
        return None;
    }
    Some(out)
}

fn decode_raw_pixels(
    placement: &TerminalGraphicPlacement,
    bytes: &[u8],
) -> Option<(u32, u32, Vec<u8>)> {
    let width = placement.pixel_width;
    let height = placement.pixel_height;
    if width == 0 || height == 0 {
        return None;
    }
    let count = (width as usize).checked_mul(height as usize)?;
    let format = placement.format.to_ascii_lowercase();
    match format.as_str() {
        "rgba" | "rgba8888" => {
            if bytes.len() < count.checked_mul(4)? {
                return None;
            }
            Some((width, height, bytes[..count * 4].to_vec()))
        }
        "rgb" | "rgb888" => {
            if bytes.len() < count.checked_mul(3)? {
                return None;
            }
            let mut out = Vec::with_capacity(count * 4);
            for pixel in bytes[..count * 3].chunks_exact(3) {
                out.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
            Some((width, height, out))
        }
        "gray" | "gray8" => {
            if bytes.len() < count {
                return None;
            }
            let mut out = Vec::with_capacity(count * 4);
            for value in &bytes[..count] {
                out.extend_from_slice(&[*value, *value, *value, 255]);
            }
            Some((width, height, out))
        }
        _ => None,
    }
}

fn decode_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let image = image::load_from_memory(bytes).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    Some((width, height, rgba.into_raw()))
}

/// Decode every graphic whose payload format is supported. Sixel streams and
/// malformed payloads are skipped (they stay visible in the snapshot metadata
/// so the caller can report them instead of fabricating pixels).
pub fn decode_terminal_graphics(graphics: &[TerminalGraphic]) -> Vec<TerminalGraphicEntry> {
    let mut entries = Vec::new();
    for graphic in graphics {
        if graphic.placement.protocol == TerminalGraphicProtocol::Sixel {
            continue;
        }
        let format = graphic.placement.format.to_ascii_lowercase();
        if format == "sixel" {
            continue;
        }
        let Some(bytes) = decode_base64(&graphic.payload_base64) else {
            continue;
        };
        if bytes.is_empty() {
            continue;
        }
        let decoded = if format == "png" || bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            decode_png(&bytes)
        } else {
            decode_raw_pixels(&graphic.placement, &bytes)
        };
        let Some((width, height, rgba)) = decoded else {
            continue;
        };
        entries.push(TerminalGraphicEntry {
            placement: graphic.placement.clone(),
            pixels: rune::Pixels::from_rgba(width, height, rgba),
        });
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::decode_base64;

    #[test]
    fn base64_decodes_standard_alphabet_and_rejects_garbage() {
        assert_eq!(decode_base64("QUJD"), Some(b"ABC".to_vec()));
        assert_eq!(decode_base64("QUI="), Some(b"AB".to_vec()));
        assert_eq!(decode_base64("Q"), None);
        assert_eq!(decode_base64("!!!"), None);
    }
}
