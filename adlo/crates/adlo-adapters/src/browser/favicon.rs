//! Real site favicon acquisition for the browser runtime.
//!
//! The CEF engine reports the page's real favicon URL candidates through
//! `DisplayHandler::on_favicon_urlchange`. This module fetches those URLs over
//! real HTTP (falling back to `/favicon.ico` for engines/pages without reported
//! URLs), validates/decodes the image, normalizes it to a small bounded PNG
//! data URL, and caches successes per origin in memory plus a bounded disk
//! cache under the browser data directory. Failures never fabricate a favicon.

use super::*;

use std::collections::{BTreeMap, HashSet};
use std::io::{Cursor, Read};
use std::time::{Duration, SystemTime};

use adlo_protocol::normalize_origin;
use image::GenericImageView;
use sha2::{Digest, Sha256};

const MAX_ORIGINS: usize = 256;
const MAX_DISK_ENTRIES: usize = 64;
const MAX_FAVICON_INPUT_BYTES: usize = 256 * 1024;
const MAX_FAVICON_PNG_BYTES: usize = 64 * 1024;
const MAX_FAVICON_DATA_URL_BYTES: usize = 96 * 1024;
const MAX_FAVICON_OUTPUT_DIMENSION: u32 = 32;
const MAX_FAVICON_ACCEPTED_DIMENSION: u32 = 512;
const MAX_FAVICON_CANDIDATES: usize = 8;
const FAVICON_FETCH_TIMEOUT: Duration = Duration::from_secs(4);
const FAVICON_DATA_PREFIX: &str = "data:image/png;base64,";

#[derive(Default)]
struct FaviconEntry {
    data_url: Option<String>,
    attempted: HashSet<String>,
    pending: HashSet<String>,
}

pub(super) struct FaviconStore {
    dir: PathBuf,
    entries: BTreeMap<String, FaviconEntry>,
    client: Option<reqwest::blocking::Client>,
}

impl FaviconStore {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            entries: BTreeMap::new(),
            client: None,
        }
    }

    fn prune_origins(&mut self, origin: &str) {
        if self.entries.contains_key(origin) {
            return;
        }
        while self.entries.len() >= MAX_ORIGINS {
            let Some(oldest) = self.entries.keys().next().cloned() else {
                break;
            };
            self.entries.remove(&oldest);
        }
    }

    fn insert_ready(&mut self, origin: &str, data_url: String) {
        self.prune_origins(origin);
        self.entries.entry(origin.to_string()).or_default().data_url = Some(data_url);
    }

    fn client(&mut self) -> Option<reqwest::blocking::Client> {
        if self.client.is_none() {
            let built = reqwest::blocking::Client::builder()
                .timeout(FAVICON_FETCH_TIMEOUT)
                .connect_timeout(Duration::from_secs(2))
                .redirect(reqwest::redirect::Policy::limited(4))
                .user_agent("AdloBrowserFavicon/1.0")
                .build()
                .ok()?;
            self.client = Some(built);
        }
        self.client.clone()
    }

    fn disk_path(&self, origin: &str) -> PathBuf {
        let digest = hex::encode(Sha256::digest(origin.as_bytes()));
        self.dir.join(format!("{digest}.png"))
    }

    fn load_disk(&self, origin: &str) -> Option<String> {
        let path = self.disk_path(origin);
        let metadata = fs::metadata(&path).ok()?;
        if !metadata.is_file() {
            return None;
        }
        if metadata.len() == 0 || metadata.len() as usize > MAX_FAVICON_PNG_BYTES {
            return None;
        }
        let bytes = fs::read(&path).ok()?;
        if bytes.len() > MAX_FAVICON_PNG_BYTES {
            return None;
        }
        validate_png_bytes(&bytes)?;
        data_url_from_png(&bytes)
    }

    fn save_disk(&self, origin: &str, png: &[u8]) {
        if png.is_empty() || png.len() > MAX_FAVICON_PNG_BYTES {
            return;
        }
        if fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        self.prune_disk(&self.disk_path(origin));
        let _ = fs::write(self.disk_path(origin), png);
    }

    fn prune_disk(&self, keep: &Path) {
        let Ok(read_dir) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<(SystemTime, PathBuf)> = read_dir
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("png") {
                    return None;
                }
                let modified = entry
                    .metadata()
                    .ok()
                    .and_then(|meta| meta.modified().ok())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                Some((modified, path))
            })
            .collect();
        if files.len() < MAX_DISK_ENTRIES {
            return;
        }
        files.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
        let remove_count = files.len() + 1 - MAX_DISK_ENTRIES;
        for (_, path) in files
            .into_iter()
            .filter(|(_, path)| path != keep)
            .take(remove_count)
        {
            let _ = fs::remove_file(path);
        }
    }
}

/// Validate a bounded `data:image/png;base64,...` payload produced by an engine.
pub(super) fn validate_favicon_data_url(data: &str) -> Option<String> {
    let data = data.trim();
    if data.len() > MAX_FAVICON_DATA_URL_BYTES {
        return None;
    }
    let payload = data.strip_prefix(FAVICON_DATA_PREFIX)?;
    let bytes = wire::base64_decode(payload).ok()?;
    if bytes.len() > MAX_FAVICON_PNG_BYTES {
        return None;
    }
    validate_png_bytes(&bytes)?;
    Some(data.to_string())
}

fn validate_png_bytes(bytes: &[u8]) -> Option<(u32, u32)> {
    let image = image::load_from_memory(bytes).ok()?;
    let (width, height) = image.dimensions();
    if width == 0
        || height == 0
        || width > MAX_FAVICON_ACCEPTED_DIMENSION
        || height > MAX_FAVICON_ACCEPTED_DIMENSION
    {
        return None;
    }
    Some((width, height))
}

fn data_url_from_png(png: &[u8]) -> Option<String> {
    if png.is_empty() || png.len() > MAX_FAVICON_PNG_BYTES {
        return None;
    }
    let url = format!("{FAVICON_DATA_PREFIX}{}", wire::base64_encode(png));
    if url.len() > MAX_FAVICON_DATA_URL_BYTES {
        return None;
    }
    Some(url)
}

fn normalize_image_to_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let image = image::load_from_memory(bytes).ok()?;
    let (width, height) = image.dimensions();
    if width == 0
        || height == 0
        || width > MAX_FAVICON_ACCEPTED_DIMENSION
        || height > MAX_FAVICON_ACCEPTED_DIMENSION
    {
        return None;
    }
    let image = if width > MAX_FAVICON_OUTPUT_DIMENSION || height > MAX_FAVICON_OUTPUT_DIMENSION {
        image.resize(
            MAX_FAVICON_OUTPUT_DIMENSION,
            MAX_FAVICON_OUTPUT_DIMENSION,
            image::imageops::FilterType::Triangle,
        )
    } else {
        image
    };
    let rgba = image.to_rgba8();
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(rgba)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    if png.is_empty() || png.len() > MAX_FAVICON_PNG_BYTES {
        return None;
    }
    Some(png)
}

fn resolve_candidate(page_url: &str, raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.starts_with("data:") {
        return None;
    }
    let base = url::Url::parse(page_url).ok()?;
    let joined = base.join(raw).ok()?;
    if !matches!(joined.scheme(), "http" | "https") {
        return None;
    }
    Some(joined.to_string())
}

fn fetch_favicon_png(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>, String> {
    let parsed = reqwest::Url::parse(url).map_err(|error| error.to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("unsupported favicon url scheme".into());
    }
    let response = client
        .get(parsed)
        .header(
            reqwest::header::ACCEPT,
            "image/png,image/x-icon,image/*;q=0.8,*/*;q=0.1",
        )
        .send()
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("favicon http status {}", response.status()));
    }
    if let Some(length) = response.content_length()
        && length as usize > MAX_FAVICON_INPUT_BYTES
    {
        return Err("favicon response too large".into());
    }
    let mut bytes = Vec::new();
    response
        .take((MAX_FAVICON_INPUT_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > MAX_FAVICON_INPUT_BYTES {
        return Err("favicon response too large".into());
    }
    normalize_image_to_png(&bytes).ok_or_else(|| "favicon is not a supported image".to_string())
}

impl Shared {
    /// After a tab metadata update, return a cached favicon if one exists or
    /// schedule one background fetch for the page origin. Never blocks the
    /// engine reader thread and never returns a fabricated placeholder.
    pub(super) fn resolve_favicon(
        self: &Arc<Self>,
        origin: String,
        page_url: &str,
        urls: &[String],
        loading: bool,
    ) -> Option<String> {
        let plan = {
            let mut store = self.favicons.lock().ok()?;
            if let Some(entry) = store.entries.get(&origin) {
                if let Some(data_url) = entry.data_url.clone() {
                    return Some(data_url);
                }
                if !entry.pending.is_empty() {
                    return None;
                }
            }
            if let Some(data_url) = store.load_disk(&origin) {
                store.insert_ready(&origin, data_url.clone());
                return Some(data_url);
            }
            let client = store.client();
            let candidates = {
                store.prune_origins(&origin);
                let entry = store.entries.entry(origin.clone()).or_default();
                let mut candidates = Vec::new();
                for raw in urls {
                    let Some(candidate) = resolve_candidate(page_url, raw) else {
                        continue;
                    };
                    if entry.attempted.contains(&candidate) || candidates.contains(&candidate) {
                        continue;
                    }
                    candidates.push(candidate);
                    if candidates.len() >= MAX_FAVICON_CANDIDATES {
                        break;
                    }
                }
                let has_any_url = urls.iter().any(|raw| !raw.trim().is_empty());
                if candidates.is_empty() && !has_any_url && !loading {
                    let fallback = format!("{}/favicon.ico", origin.trim_end_matches('/'));
                    if !entry.attempted.contains(&fallback) {
                        candidates.push(fallback);
                    }
                }
                if candidates.is_empty() {
                    return None;
                }
                for candidate in &candidates {
                    entry.attempted.insert(candidate.clone());
                    entry.pending.insert(candidate.clone());
                }
                candidates
            };
            (candidates, client)
        };
        let (candidates, client) = plan;
        let shared = Arc::clone(self);
        let _ = thread::Builder::new()
            .name("adlo-browser-favicon".into())
            .spawn(move || {
                let mut fetched: Option<(String, Vec<u8>)> = None;
                if let Some(client) = client {
                    for candidate in &candidates {
                        if let Ok(png) = fetch_favicon_png(&client, candidate)
                            && let Some(data_url) = data_url_from_png(&png)
                        {
                            fetched = Some((data_url, png));
                            break;
                        }
                    }
                }
                let data_url = fetched.as_ref().map(|(url, _)| url.clone());
                if let Ok(mut store) = shared.favicons.lock() {
                    if let Some(entry) = store.entries.get_mut(&origin) {
                        for candidate in &candidates {
                            entry.pending.remove(candidate);
                        }
                    }
                    if let Some((data_url, png)) = &fetched {
                        store.insert_ready(&origin, data_url.clone());
                        store.save_disk(&origin, png);
                    }
                }
                if data_url.is_some() {
                    shared.apply_favicon_for_origin(&origin, data_url);
                }
            });
        None
    }

    /// Apply a favicon outcome to every tab currently on `origin` and emit
    /// real `TabUpdated` events for the tabs whose metadata changed.
    pub(super) fn apply_favicon_for_origin(&self, origin: &str, data_url: Option<String>) {
        let changed: Vec<BrowserTab> = match self.core.lock() {
            Ok(mut core) => {
                let mut changed = Vec::new();
                for tab in &mut core.tabs {
                    if normalize_origin(&tab.url).as_deref() != Some(origin) {
                        continue;
                    }
                    if tab.favicon != data_url {
                        tab.favicon = data_url.clone();
                        changed.push(tab.clone());
                    }
                }
                changed
            }
            Err(_) => Vec::new(),
        };
        for tab in changed {
            self.emit(BrowserEvent::TabUpdated(tab));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_png(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba(rgba));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        png
    }

    #[test]
    fn data_url_validation_accepts_real_png_and_rejects_invalid_payloads() {
        let png = tiny_png(2, 2, [255, 0, 0, 255]);
        let valid = data_url_from_png(&png).unwrap();
        assert_eq!(
            validate_favicon_data_url(&valid).as_deref(),
            Some(valid.as_str())
        );
        assert!(validate_favicon_data_url("").is_none());
        assert!(validate_favicon_data_url("data:image/png;base64,!!!!").is_none());
        assert!(validate_favicon_data_url("data:image/svg+xml;base64,AAAA").is_none());
        let garbage = format!(
            "{FAVICON_DATA_PREFIX}{}",
            wire::base64_encode(b"not an image")
        );
        assert!(validate_favicon_data_url(&garbage).is_none());
        let huge = format!(
            "{FAVICON_DATA_PREFIX}{}",
            "A".repeat(MAX_FAVICON_DATA_URL_BYTES)
        );
        assert!(validate_favicon_data_url(&huge).is_none());
    }

    #[test]
    fn normalize_image_resizes_and_rejects_garbage() {
        let png = tiny_png(64, 48, [10, 20, 30, 255]);
        let normalized = normalize_image_to_png(&png).unwrap();
        let image = image::load_from_memory(&normalized).unwrap();
        assert!(image.width() <= MAX_FAVICON_OUTPUT_DIMENSION);
        assert!(image.height() <= MAX_FAVICON_OUTPUT_DIMENSION);
        assert!(normalize_image_to_png(b"<svg/>").is_none());
        let oversized = tiny_png(MAX_FAVICON_ACCEPTED_DIMENSION + 1, 2, [0, 0, 0, 0]);
        assert!(normalize_image_to_png(&oversized).is_none());
    }

    #[test]
    fn candidates_resolve_relative_urls_and_skip_non_http() {
        assert_eq!(
            resolve_candidate("https://example.test/a/b", "/icon.png").as_deref(),
            Some("https://example.test/icon.png")
        );
        assert_eq!(
            resolve_candidate("https://example.test/a", "favicon.ico").as_deref(),
            Some("https://example.test/favicon.ico")
        );
        assert_eq!(
            resolve_candidate("https://example.test/a/", "favicon.ico").as_deref(),
            Some("https://example.test/a/favicon.ico")
        );
        assert!(resolve_candidate("https://example.test/", "javascript:alert(1)").is_none());
        assert!(resolve_candidate("https://example.test/", "data:image/png;base64,AAAA").is_none());
        assert!(resolve_candidate("about:blank", "/favicon.ico").is_none());
    }

    #[test]
    fn disk_cache_round_trips_valid_png_and_ignores_corrupt_files() {
        let temp = tempfile::tempdir().unwrap();
        let store = FaviconStore::new(temp.path().to_path_buf());
        let png = tiny_png(16, 16, [1, 2, 3, 255]);
        store.save_disk("https://example.test", &png);
        assert!(store.load_disk("https://example.test").is_some());
        assert!(store.load_disk("https://other.test").is_none());
        fs::write(store.disk_path("https://broken.test"), b"not a png").unwrap();
        assert!(store.load_disk("https://broken.test").is_none());
    }
}
