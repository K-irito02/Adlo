//! Windows clipboard capture/write-back using `clipboard-win` plus PNG/BMP
//! conversion. Capture is driven by the clipboard sequence number so polling
//! never relies on a hidden message window.

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use adlo_protocol::{ClipboardChangeOperation, ClipboardChanged, ClipboardItem, ClipboardKind};
use clipboard_win::options::NoClear;
use clipboard_win::{Clipboard, Format, Getter, formats, raw, register_format};
use image::{DynamicImage, ImageFormat, RgbaImage};
use uuid::Uuid;

use super::{ClipboardAsset, ClipboardStore, StoredClipboardItem};

const THUMB_MAX_SIDE: u32 = 256;
const MAX_RICH_PAYLOAD_BYTES: usize = 1024 * 1024;
const POLL_INTERVAL: Duration = Duration::from_millis(400);

pub struct ClipboardMonitorHandle {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Drop for ClipboardMonitorHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn fnv1a_digest(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn normalized_text(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn within_rich_cap(code: u32) -> bool {
    raw::size(code).is_some_and(|size| size.get() <= MAX_RICH_PAYLOAD_BYTES)
}

fn bitmap_to_rgba(bitmap: &[u8]) -> Result<RgbaImage, String> {
    let image = image::load_from_memory(bitmap).map_err(|error| format!("bmp decode: {error}"))?;
    Ok(image.to_rgba8())
}

fn write_image_files(
    rgba: &[u8],
    width: u32,
    height: u32,
    original: &std::path::Path,
    thumb: &std::path::Path,
) -> Result<u64, String> {
    let image = RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| "invalid image buffer".to_string())?;
    image
        .save(original)
        .map_err(|error| format!("png save: {error}"))?;
    let (thumb_width, thumb_height) = if width.max(height) > THUMB_MAX_SIDE {
        let scale = THUMB_MAX_SIDE as f32 / width.max(height) as f32;
        (
            ((width as f32 * scale) as u32).max(1),
            ((height as f32 * scale) as u32).max(1),
        )
    } else {
        (width, height)
    };
    image::imageops::resize(
        &image,
        thumb_width,
        thumb_height,
        image::imageops::FilterType::Triangle,
    )
    .save(thumb)
    .map_err(|error| format!("thumbnail save: {error}"))?;
    Ok(std::fs::metadata(original)
        .map_err(|error| format!("image metadata: {error}"))?
        .len())
}

fn build_image(store: &ClipboardStore, bitmap: &[u8]) -> Result<StoredClipboardItem, String> {
    let rgba = bitmap_to_rgba(bitmap)?;
    let (width, height) = (rgba.width(), rgba.height());
    let id = Uuid::new_v4().to_string();
    let original_path = store.images_dir().join(format!("{id}.png"));
    let thumb_path = store.thumbs_dir().join(format!("thumb-{id}.png"));
    let image_file = format!("images/{id}.png");
    let thumb_file = format!("thumbs/thumb-{id}.png");
    let image_bytes = write_image_files(rgba.as_raw(), width, height, &original_path, &thumb_path)?;
    Ok(StoredClipboardItem {
        item: ClipboardItem {
            id,
            kind: ClipboardKind::Image,
            content: None,
            digest: Some(fnv1a_digest(rgba.as_raw())),
            image_width: Some(width),
            image_height: Some(height),
            image_bytes: Some(image_bytes),
            source_app: None,
            created_at: now_ms(),
        },
        image_file: Some(image_file),
        thumb_file: Some(thumb_file),
        html_file: None,
        rtf_file: None,
    })
}

fn build_rich_or_text(
    store: &ClipboardStore,
    kind: ClipboardKind,
    text: Option<String>,
    html: Option<String>,
    rtf: Option<Vec<u8>>,
) -> Result<StoredClipboardItem, String> {
    let id = Uuid::new_v4().to_string();
    let digest = match kind {
        ClipboardKind::Html => html.as_deref().map(|value| fnv1a_digest(value.as_bytes())),
        ClipboardKind::Rtf => rtf.as_deref().map(fnv1a_digest),
        ClipboardKind::Text | ClipboardKind::Image => None,
    };
    let mut html_file = None;
    if kind == ClipboardKind::Html
        && let Some(html) = html
    {
        let name = format!("html/{id}.html");
        std::fs::write(store.root().join(&name), html).map_err(|error| error.to_string())?;
        html_file = Some(name);
    }
    let mut rtf_file = None;
    if kind == ClipboardKind::Rtf
        && let Some(rtf) = rtf
    {
        let name = format!("rtf/{id}.rtf");
        std::fs::write(store.root().join(&name), rtf).map_err(|error| error.to_string())?;
        rtf_file = Some(name);
    }
    Ok(StoredClipboardItem {
        item: ClipboardItem {
            id,
            kind,
            content: text,
            digest,
            image_width: None,
            image_height: None,
            image_bytes: None,
            source_app: None,
            created_at: now_ms(),
        },
        image_file: None,
        thumb_file: None,
        html_file,
        rtf_file,
    })
}

fn capture_current(store: &ClipboardStore) -> Result<Option<ClipboardChanged>, String> {
    let _clipboard =
        Clipboard::new_attempts(5).map_err(|error| format!("clipboard open failed: {error}"))?;
    let mut bitmap = Vec::new();
    let has_image = formats::Bitmap.is_format_avail()
        && formats::Bitmap.read_clipboard(&mut bitmap).is_ok()
        && !bitmap.is_empty();

    let (html, rtf, text) = if has_image {
        (None, None, None)
    } else {
        let html = formats::Html::new().and_then(|format| {
            if !format.is_format_avail() || !within_rich_cap(format.code()) {
                return None;
            }
            let mut value = String::new();
            if format.read_clipboard(&mut value).is_ok() && !value.trim().is_empty() {
                Some(value)
            } else {
                None
            }
        });
        let rtf = if html.is_none() {
            register_format("Rich Text Format").and_then(|code| {
                let format = formats::RawData(code.get());
                if !format.is_format_avail() || !within_rich_cap(code.get()) {
                    return None;
                }
                let mut value = Vec::new();
                if format.read_clipboard(&mut value).is_ok() && !value.is_empty() {
                    Some(value)
                } else {
                    None
                }
            })
        } else {
            None
        };
        let mut raw_text = String::new();
        let text = if formats::Unicode.is_format_avail()
            && formats::Unicode.read_clipboard(&mut raw_text).is_ok()
        {
            normalized_text(&raw_text)
        } else {
            None
        };
        (html, rtf, text)
    };

    let stored = if has_image {
        build_image(store, &bitmap)?
    } else {
        let kind = if html.is_some() {
            ClipboardKind::Html
        } else if rtf.is_some() {
            ClipboardKind::Rtf
        } else if text.is_some() {
            ClipboardKind::Text
        } else {
            return Ok(None);
        };
        build_rich_or_text(store, kind, text, html, rtf)?
    };

    let (item, created) = match store.upsert(stored.clone()) {
        Ok(result) => result,
        Err(error) => {
            store.remove_files(&stored);
            return Err(error);
        }
    };
    Ok(Some(ClipboardChanged {
        operation: if created {
            ClipboardChangeOperation::Added
        } else {
            ClipboardChangeOperation::Updated
        },
        item_id: Some(item.id),
    }))
}

pub fn spawn_monitor(
    store: Arc<ClipboardStore>,
    on_change: impl Fn(ClipboardChanged) + Send + 'static,
) -> ClipboardMonitorHandle {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let handle = thread::Builder::new()
        .name("adlo-clipboard-monitor".into())
        .spawn(move || {
            let mut last_seq = raw::seq_num().map(|value| value.get());
            while !stop_thread.load(Ordering::Relaxed) {
                thread::sleep(POLL_INTERVAL);
                let seq = raw::seq_num().map(|value| value.get());
                if seq.is_none() || seq == last_seq {
                    continue;
                }
                last_seq = seq;
                let mut captured = None;
                for (attempt, delay) in [0u64, 50, 100, 200].into_iter().enumerate() {
                    if delay > 0 {
                        thread::sleep(Duration::from_millis(delay));
                    }
                    match capture_current(&store) {
                        Ok(Some(change)) => {
                            captured = Some(change);
                            break;
                        }
                        Ok(None) if attempt < 3 => {}
                        Ok(None) => break,
                        Err(error) => {
                            eprintln!("adlo clipboard monitor: {error}");
                            break;
                        }
                    }
                }
                if let Some(change) = captured {
                    on_change(change);
                }
            }
        })
        .ok();
    ClipboardMonitorHandle { stop, handle }
}

enum FormatWrite {
    Unicode(String),
    Html(String),
    Rtf(Vec<u8>),
    Bitmap(Vec<u8>),
}

fn png_to_bmp24(png: &[u8]) -> Result<Vec<u8>, String> {
    let image = image::load_from_memory(png).map_err(|error| format!("image open: {error}"))?;
    let rgba = image.to_rgba8();
    let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let alpha = u32::from(pixel.0[3]);
        let background = 255 * (255 - alpha);
        let over_white = |channel: u8| ((u32::from(channel) * alpha + background) / 255) as u8;
        rgb.put_pixel(
            x,
            y,
            image::Rgb([
                over_white(pixel.0[0]),
                over_white(pixel.0[1]),
                over_white(pixel.0[2]),
            ]),
        );
    }
    let mut bitmap = Vec::new();
    DynamicImage::ImageRgb8(rgb)
        .write_to(&mut Cursor::new(&mut bitmap), ImageFormat::Bmp)
        .map_err(|error| format!("bmp encode: {error}"))?;
    Ok(bitmap)
}

fn plan_formats(
    item: &ClipboardItem,
    html: Option<&str>,
    rtf: Option<&[u8]>,
    bitmap: Option<&[u8]>,
) -> Vec<FormatWrite> {
    let text = item.content.as_deref().filter(|value| !value.is_empty());
    let unicode = || text.map(|value| FormatWrite::Unicode(value.to_string()));
    match item.kind {
        ClipboardKind::Image => bitmap
            .filter(|value| !value.is_empty())
            .map(|value| vec![FormatWrite::Bitmap(value.to_vec())])
            .unwrap_or_default(),
        ClipboardKind::Html => match html.filter(|value| !value.is_empty()) {
            Some(value) => unicode()
                .into_iter()
                .chain([FormatWrite::Html(value.to_string())])
                .collect(),
            None => unicode().into_iter().collect(),
        },
        ClipboardKind::Rtf => match rtf.filter(|value| !value.is_empty()) {
            Some(value) => unicode()
                .into_iter()
                .chain([FormatWrite::Rtf(value.to_vec())])
                .collect(),
            None => unicode().into_iter().collect(),
        },
        ClipboardKind::Text => unicode().into_iter().collect(),
    }
}

fn apply(writes: &[FormatWrite]) -> Result<(), String> {
    if writes.is_empty() {
        return Ok(());
    }
    let _clipboard =
        Clipboard::new_attempts(10).map_err(|error| format!("clipboard open failed: {error}"))?;
    clipboard_win::empty().map_err(|error| format!("clipboard clear failed: {error}"))?;
    for write in writes {
        match write {
            FormatWrite::Unicode(text) => {
                raw::set_string_with(text.as_str(), NoClear)
                    .map_err(|error| format!("clipboard text write: {error}"))?;
            }
            FormatWrite::Html(html) => {
                let format = formats::Html::new()
                    .ok_or_else(|| "HTML clipboard format unavailable".to_string())?;
                raw::set_html_with(format.code(), html.as_str(), NoClear)
                    .map_err(|error| format!("clipboard html write: {error}"))?;
            }
            FormatWrite::Rtf(bytes) => {
                let code = register_format("Rich Text Format")
                    .ok_or_else(|| "RTF clipboard format unavailable".to_string())?;
                raw::set_without_clear(code.get(), bytes.as_slice())
                    .map_err(|error| format!("clipboard rtf write: {error}"))?;
            }
            FormatWrite::Bitmap(bytes) => {
                raw::set_bitmap_with(bytes.as_slice(), NoClear)
                    .map_err(|error| format!("clipboard bitmap write: {error}"))?;
            }
        }
    }
    Ok(())
}

pub fn write_item_to_clipboard(store: &ClipboardStore, id: &str) -> Result<(), String> {
    let stored = store
        .get(id)?
        .ok_or_else(|| "clipboard item not found".to_string())?;
    let item = stored.item;
    let html = if item.kind == ClipboardKind::Html {
        store
            .asset_bytes(id, ClipboardAsset::Html)?
            .map(String::from_utf8)
            .transpose()
            .map_err(|error| format!("clipboard html not utf-8: {error}"))?
    } else {
        None
    };
    let rtf = if item.kind == ClipboardKind::Rtf {
        store.asset_bytes(id, ClipboardAsset::Rtf)?
    } else {
        None
    };
    let bitmap = if item.kind == ClipboardKind::Image {
        store
            .asset_bytes(id, ClipboardAsset::Image)?
            .map(|bytes| png_to_bmp24(&bytes))
            .transpose()?
    } else {
        None
    };
    let writes = plan_formats(&item, html.as_deref(), rtf.as_deref(), bitmap.as_deref());
    if writes.is_empty() {
        return Err("clipboard item has no writable payload".into());
    }
    apply(&writes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_formats_keeps_unicode_with_rich_payload_and_requires_payload() {
        let mut item = ClipboardItem {
            id: "x".into(),
            kind: ClipboardKind::Html,
            content: Some("plain".into()),
            digest: None,
            image_width: None,
            image_height: None,
            image_bytes: None,
            source_app: None,
            created_at: 1,
        };
        let writes = plan_formats(&item, Some("<b>x</b>"), None, None);
        assert_eq!(writes.len(), 2);
        assert!(matches!(writes[0], FormatWrite::Unicode(_)));
        assert!(matches!(writes[1], FormatWrite::Html(_)));
        item.kind = ClipboardKind::Image;
        assert!(plan_formats(&item, None, None, None).is_empty());
    }

    #[test]
    fn image_and_rich_builders_write_assets_without_exposing_paths() {
        let dir = tempfile::tempdir().unwrap();
        let store = ClipboardStore::open(dir.path()).unwrap();
        let mut bmp = Vec::new();
        let image = image::RgbImage::from_fn(2, 2, |x, y| {
            image::Rgb([(x * 120) as u8, (y * 120) as u8, 80])
        });
        DynamicImage::ImageRgb8(image)
            .write_to(&mut Cursor::new(&mut bmp), ImageFormat::Bmp)
            .unwrap();
        let stored = build_image(&store, &bmp).unwrap();
        assert_eq!(stored.item.kind, ClipboardKind::Image);
        assert_eq!(stored.item.image_width, Some(2));
        assert!(stored.item.digest.is_some());
        let (image_file, thumb_file) = (
            stored.image_file.clone().unwrap(),
            stored.thumb_file.clone().unwrap(),
        );
        assert!(dir.path().join(&image_file).is_file());
        assert!(dir.path().join(&thumb_file).is_file());
        let image_id = stored.item.id.clone();
        store.upsert(stored).unwrap();
        assert!(
            store
                .asset_bytes(&image_id, ClipboardAsset::Image)
                .unwrap()
                .is_some()
        );

        let stored = build_rich_or_text(
            &store,
            ClipboardKind::Html,
            Some("plain".into()),
            Some("<b>rich</b>".into()),
            None,
        )
        .unwrap();
        assert!(stored.item.digest.is_some());
        assert!(
            dir.path()
                .join(stored.html_file.as_ref().unwrap())
                .is_file()
        );
        assert_eq!(
            store
                .asset_bytes(&stored.item.id, ClipboardAsset::Html)
                .unwrap(),
            None,
            "asset routes only resolve items already accepted into the store"
        );
        let id = stored.item.id.clone();
        store.upsert(stored).unwrap();
        assert_eq!(
            store
                .asset_bytes(&id, ClipboardAsset::Html)
                .unwrap()
                .as_deref(),
            Some(b"<b>rich</b>".as_slice())
        );
    }
}
