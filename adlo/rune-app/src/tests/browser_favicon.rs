use super::support::*;
use crate::app::scenes;
use crate::app::state::{AppState, ToolId};
use crate::app::update::{Action, update};
use crate::features::browser::{BrowserFaviconCache, FAVICON_DATA_PREFIX, decode_favicon_data_url};
use adlo_protocol::{
    BrowserBookmarkEntry, BrowserBookmarkFolder, BrowserBookmarkIndexEntry,
    BrowserBookmarksSnapshot, BrowserHistoryResponse, BrowserSearchEnginesSnapshot, BrowserState,
    BrowserTab,
};

fn png_bytes(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([30, 140, 220, 255]));
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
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
        if b2.is_some() {
            out.push(TABLE[(b2.unwrap_or(0) & 0b11_1111) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn png_data_url(width: u32, height: u32) -> String {
    format!(
        "{FAVICON_DATA_PREFIX}{}",
        base64_encode(&png_bytes(width, height))
    )
}

fn tab_fixture(id: &str, url: &str, title: &str, favicon: Option<String>) -> BrowserTab {
    BrowserTab {
        id: id.into(),
        engine_id: Some(1),
        url: url.into(),
        title: title.into(),
        loading: false,
        can_go_back: false,
        can_go_forward: false,
        width_pt: 800.0,
        height_pt: 600.0,
        scale: 1.0,
        favicon,
    }
}

#[test]
fn favicon_data_url_decodes_real_png_and_rejects_invalid_payloads() {
    let url = png_data_url(4, 4);
    let pixels = decode_favicon_data_url(&url).expect("valid png data url");
    assert_eq!(pixels.size(), (4, 4));
    assert_eq!(pixels.rgba().len(), 4 * 4 * 4);

    assert!(decode_favicon_data_url("").is_none());
    assert!(decode_favicon_data_url("data:image/png;base64,").is_none());
    assert!(decode_favicon_data_url("data:image/png;base64,!!!!").is_none());
    assert!(decode_favicon_data_url("https://example.test/favicon.ico").is_none());
    assert!(decode_favicon_data_url("data:image/svg+xml;base64,AAAA").is_none());
    let not_image = format!(
        "{FAVICON_DATA_PREFIX}{}",
        base64_encode(b"this is not a png")
    );
    assert!(decode_favicon_data_url(&not_image).is_none());
    let oversized = png_data_url(513, 1);
    assert!(decode_favicon_data_url(&oversized).is_none());
}

#[test]
fn favicon_cache_keys_valid_real_favicons_by_origin() {
    let data_url = png_data_url(4, 4);
    let mut cache = BrowserFaviconCache::default();
    cache.ingest("https://rust.test/guide", Some(&data_url));
    assert_eq!(cache.len(), 1);
    assert!(cache.for_url("https://rust.test/other").is_some());
    assert!(cache.for_url("https://other.test/guide").is_none());
    assert!(cache.for_url("about:blank").is_none());

    cache.ingest("https://invalid.test/", Some("data:image/png;base64,AAAA"));
    assert!(cache.for_url("https://invalid.test/").is_none());
    assert_eq!(cache.len(), 1);
    cache.ingest("https://missing.test/", None);
    assert!(cache.for_url("https://missing.test/").is_none());
    cache.clear();
    assert!(cache.is_empty());
}

fn favicon_state(favicon: Option<String>) -> AppState {
    let mut state = AppState::new(None, None);
    scenes::scene_shell(&mut state);
    state.shell.active_tool = ToolId::Browser;
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: true,
            engine_version: Some("Chromium 158".into()),
            error: None,
            tabs: vec![tab_fixture(
                "browser-1",
                "https://rust.test/",
                "Rust Home",
                favicon,
            )],
            active_tab_id: Some("browser-1".into()),
        }),
    );
    let entry = BrowserBookmarkEntry {
        id: "bm-1".into(),
        url: "https://rust.test/guide".into(),
        title: "Rust Guide".into(),
        added_at: 1,
        last_modified_at: 1,
        icon_uri: None,
        source_tab_id: None,
    };
    let generation = state.browser.next_library_generation();
    update(
        &mut state,
        Action::BrowserLibraryLoaded {
            bookmarks: BrowserBookmarksSnapshot {
                bookmarks: vec![BrowserBookmarkIndexEntry {
                    url: entry.url.clone(),
                    title: entry.title.clone(),
                }],
                folders: vec![BrowserBookmarkFolder {
                    id: "folder-1".into(),
                    name: "Docs".into(),
                    created_at: 1,
                    is_user_created: true,
                    parent_id: None,
                    parent_type: None,
                    entries: vec![entry],
                }],
                workspace_bookmarks: Default::default(),
            },
            history: BrowserHistoryResponse {
                entries: Vec::new(),
                total: 0,
                retention_days: 180,
                max_entries: 1000,
            },
            search_engines: BrowserSearchEnginesSnapshot {
                engines: Vec::new(),
                default_engine_id: "google".into(),
            },
            generation,
        },
    );
    state.browser.nav_expanded.insert("folder-1".into(), true);
    state
}

#[test]
fn state_actions_ingest_tab_favicons_and_render_them_with_static_fallback() {
    let data_url = png_data_url(4, 4);
    let mut state = favicon_state(Some(data_url.clone()));
    assert!(
        state
            .browser
            .favicon_for_url("https://rust.test/")
            .is_some()
    );

    // Tab update replaces metadata and ingests new real favicon data.
    update(
        &mut state,
        Action::BrowserTabUpdated(tab_fixture(
            "browser-2",
            "https://docs.test/book",
            "Docs",
            Some(data_url.clone()),
        )),
    );
    assert!(
        state
            .browser
            .favicon_for_url("https://docs.test/book")
            .is_some()
    );

    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "browser-tab-nav-favicon-0",
        "browser-tab-favicon-0",
        "browser-tab-nav-0",
    ] {
        assert!(rt.find(key).is_some(), "missing favicon key {key}");
    }
    click(&mut rt, "browser-nav-mode-bookmarks");
    for key in ["browser-bookmark-bm-1", "browser-bookmark-favicon-bm-1"] {
        assert!(rt.find(key).is_some(), "missing bookmark favicon key {key}");
    }

    // Missing/invalid favicon data keeps the exact existing static fallback.
    for favicon in [None, Some("data:image/png;base64,AAAA".into())] {
        let state = favicon_state(favicon);
        assert!(
            state
                .browser
                .favicon_for_url("https://rust.test/")
                .is_none()
        );
        let mut rt = runtime(state, 1280.0, 800.0);
        assert!(rt.find("browser-tab-nav-0").is_some());
        assert!(rt.find("browser-tab-nav-favicon-0").is_none());
        assert!(rt.find("browser-tab-favicon-0").is_none());
        click(&mut rt, "browser-nav-mode-bookmarks");
        assert!(rt.find("browser-bookmark-bm-1").is_some());
        assert!(rt.find("browser-bookmark-favicon-bm-1").is_none());
    }
}
