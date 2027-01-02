//! Real site favicon decoding and per-origin cache for browser chrome.
//!
//! The adapter sends a bounded `data:image/png;base64,...` payload only after
//! fetching and validating a real favicon. Invalid/absent payloads decode to
//! `None` so every view keeps its existing static fallback icon.

use std::collections::BTreeMap;

use adlo_protocol::normalize_origin;
use image::GenericImageView;

pub const FAVICON_DATA_PREFIX: &str = "data:image/png;base64,";
pub const MAX_FAVICON_DATA_URL_BYTES: usize = 128 * 1024;
pub const MAX_FAVICON_DIMENSION: u32 = 512;

/// Decode a bounded PNG data URL into Rune pixels. Returns `None` for empty,
/// non-PNG, malformed base64, non-image, oversized or zero-sized payloads.
pub fn decode_favicon_data_url(value: &str) -> Option<rune::Pixels> {
    let value = value.trim();
    if value.len() > MAX_FAVICON_DATA_URL_BYTES {
        return None;
    }
    let payload = value.strip_prefix(FAVICON_DATA_PREFIX)?;
    let bytes = base64_decode(payload)?;
    let image = image::load_from_memory(&bytes).ok()?;
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 || width > MAX_FAVICON_DIMENSION || height > MAX_FAVICON_DIMENSION
    {
        return None;
    }
    let rgba = image.to_rgba8();
    let pixels = rune::Pixels::from_rgba(width, height, rgba.into_raw());
    if pixels.size() != (width, height) {
        return None;
    }
    Some(pixels)
}

/// Per-origin decoded favicon cache derived only from real tab metadata.
#[derive(Default)]
pub struct BrowserFaviconCache {
    by_origin: BTreeMap<String, rune::Pixels>,
}

impl BrowserFaviconCache {
    pub fn clear(&mut self) {
        self.by_origin.clear();
    }

    /// Ingest one tab's real favicon metadata. Missing/invalid data leaves any
    /// previously cached real favicon untouched and never creates a placeholder.
    pub fn ingest(&mut self, url: &str, favicon: Option<&str>) {
        let Some(origin) = normalize_origin(url) else {
            return;
        };
        let Some(data) = favicon else {
            return;
        };
        if let Some(pixels) = decode_favicon_data_url(data) {
            self.by_origin.insert(origin, pixels);
        }
    }

    pub fn for_url(&self, url: &str) -> Option<&rune::Pixels> {
        let origin = normalize_origin(url)?;
        self.by_origin.get(&origin)
    }

    pub fn len(&self) -> usize {
        self.by_origin.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_origin.is_empty()
    }
}

fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    if clean.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for (chunk_index, chunk) in clean.chunks(4).enumerate() {
        let last_chunk = chunk_index + 1 == clean.len() / 4;
        let mut values = [0u8; 4];
        let mut padding = 0usize;
        for (index, byte) in chunk.iter().copied().enumerate() {
            if byte == b'=' {
                if !last_chunk || index < 2 {
                    return None;
                }
                padding += 1;
                values[index] = 0;
                continue;
            }
            if padding > 0 {
                return None;
            }
            values[index] = match byte {
                b'A'..=b'Z' => byte - b'A',
                b'a'..=b'z' => byte - b'a' + 26,
                b'0'..=b'9' => byte - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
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
    Some(out)
}
