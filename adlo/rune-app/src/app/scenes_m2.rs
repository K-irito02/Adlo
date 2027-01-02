//! R5-R8 browser/plugin scene fixtures (deterministic headless scenes).

use adlo_protocol::{
    BrowserBackgroundConfig, BrowserBookmarkEntry, BrowserBookmarkFolder,
    BrowserBookmarkIndexEntry, BrowserDownloadMode, BrowserDownloadRecord, BrowserDownloadSettings,
    BrowserDownloadState, BrowserHistoryEntry, BrowserLandingSettings, BrowserLocalPort,
    BrowserSearchEngine, BrowserShortcut, BrowserState, BrowserTab, Language, PluginStatus,
    PluginSummary,
};
use rune::TextEdit;

use crate::app::state::{AppState, CenterTab, CenterTabKind, ToolId};
use crate::features::browser::{BrowserNavMode, BrowserSearchScope};
use crate::features::plugins::model::PluginCategory;

fn scene_shell(state: &mut AppState) {
    super::scenes::scene_shell(state);
}

fn browser_tab(id: &str, url: &str, title: &str) -> BrowserTab {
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
        favicon: None,
    }
}

fn browser_state(tabs: Vec<BrowserTab>, active: &str) -> BrowserState {
    BrowserState {
        connected: true,
        engine_version: Some("Chromium 158".into()),
        error: None,
        tabs,
        active_tab_id: Some(active.into()),
    }
}

fn shortcut(id: &str, name: &str, url: &str, order: i64) -> BrowserShortcut {
    BrowserShortcut {
        id: id.into(),
        name: name.into(),
        url: url.into(),
        icon: None,
        sort_order: order,
        created_at: order,
    }
}

fn local_port(id: &str, port: u16, order: i64, healthy: bool) -> BrowserLocalPort {
    BrowserLocalPort {
        id: id.into(),
        host: "localhost".into(),
        port,
        label: None,
        is_auto_discovered: true,
        healthy,
        last_alive_at: 1,
        sort_order: order,
    }
}

fn bookmark_entry(id: &str, url: &str, title: &str, added_at: i64) -> BrowserBookmarkEntry {
    BrowserBookmarkEntry {
        id: id.into(),
        url: url.into(),
        title: title.into(),
        added_at,
        last_modified_at: added_at,
        icon_uri: None,
        source_tab_id: None,
    }
}

fn bookmark_folder(
    id: &str,
    name: &str,
    parent: Option<&str>,
    entries: Vec<BrowserBookmarkEntry>,
) -> BrowserBookmarkFolder {
    BrowserBookmarkFolder {
        id: id.into(),
        name: name.into(),
        created_at: 1,
        is_user_created: true,
        parent_id: parent.map(str::to_string),
        parent_type: parent.map(|_| "folder".to_string()),
        entries,
    }
}

fn seed_browser_library(state: &mut AppState) {
    let work = bookmark_entry(
        "bm-1",
        "https://github.com/anomalyco/adlo",
        "Adlo repository",
        10,
    );
    let docs = bookmark_entry(
        "bm-2",
        "https://doc.rust-lang.org/book/",
        "The Rust Programming Language",
        20,
    );
    let design = bookmark_entry(
        "bm-3",
        "https://rune.example.test/docs/layout",
        "Rune layout guide",
        30,
    );
    state.browser.library_loaded = true;
    state.browser.library_loading = false;
    state.browser.bookmarks = vec![
        BrowserBookmarkIndexEntry {
            url: work.url.clone(),
            title: work.title.clone(),
        },
        BrowserBookmarkIndexEntry {
            url: docs.url.clone(),
            title: docs.title.clone(),
        },
        BrowserBookmarkIndexEntry {
            url: design.url.clone(),
            title: design.title.clone(),
        },
    ];
    state.browser.folders = vec![
        bookmark_folder("folder-1", "Work", None, vec![work]),
        bookmark_folder("folder-2", "Docs", None, vec![docs, design]),
    ];
    state.browser.history = vec![
        BrowserHistoryEntry {
            id: "hist-1".into(),
            url: "https://github.com/anomalyco/adlo".into(),
            title: "Adlo repository".into(),
            visited_at: 1_700_000_100,
        },
        BrowserHistoryEntry {
            id: "hist-2".into(),
            url: "https://doc.rust-lang.org/book/".into(),
            title: "The Rust Programming Language".into(),
            visited_at: 1_700_000_000,
        },
        BrowserHistoryEntry {
            id: "hist-3".into(),
            url: "https://rune.example.test/docs/layout".into(),
            title: "Rune layout guide".into(),
            visited_at: 1_699_990_000,
        },
    ];
    state.browser.history_retention_days = 180;
    state.browser.history_max_entries = 1000;
    state.browser.search_engines = vec![BrowserSearchEngine {
        id: "duckduckgo".into(),
        name: "DuckDuckGo".into(),
        url_template: "https://duckduckgo.com/?q={query}".into(),
        is_built_in: true,
        is_default: true,
        favicon_url: None,
    }];
    state.browser.default_search_engine_id = "duckduckgo".into();
    state.browser.nav_expanded.insert("folder-1".into(), true);
    state.browser.nav_expanded.insert("folder-2".into(), true);
}

pub fn scene_browser_landing(state: &mut AppState) {
    super::scenes::scene_files(state);
    state.shell.active_tool = ToolId::Files;
    state.browser_layout(&browser_state(
        vec![browser_tab("browser-1", "about:blank", "")],
        "browser-1",
    ));
    state.browser.landing = BrowserLandingSettings {
        shortcuts: vec![
            shortcut(
                "sc-1",
                "Adlo repository",
                "https://github.com/anomalyco/adlo",
                0,
            ),
            shortcut("sc-2", "Rust docs", "https://doc.rust-lang.org/book/", 1),
            shortcut("sc-3", "Local console", "http://localhost:3080", 2),
        ],
        local_ports: vec![
            local_port("port-1", 3080, 0, true),
            local_port("port-2", 5173, 1, false),
        ],
        background: BrowserBackgroundConfig::default(),
        configured_ports: vec![3080, 5173],
    };
    state.browser.port_scan_loaded = true;
    state.shell.center_tabs = vec![CenterTab {
        id: "center-browser".into(),
        kind: CenterTabKind::Browser,
        ref_id: Some("browser-1".into()),
    }];
    state.shell.center_active_tab_id = Some("center-browser".into());
}

fn browser_panel_state(state: &mut AppState, tabs: Vec<BrowserTab>, active: &str) {
    scene_shell(state);
    state.shell.active_tool = ToolId::Browser;
    state.browser_layout(&browser_state(tabs.clone(), active));
    if let Some(tab) = tabs.iter().find(|tab| tab.id == active) {
        state.browser.address = TextEdit::new(tab.url.clone());
        state.browser.address_tab_id = Some(tab.id.clone());
        state.browser.address_synced_url = tab.url.clone();
    }
    seed_browser_library(state);
}

fn browser_layout(state: &mut AppState, snapshot: &BrowserState) {
    state.browser.loaded = true;
    state.browser.loading = false;
    state.browser.connected = snapshot.connected;
    state.browser.engine_version = snapshot.engine_version.clone();
    state.browser.error = snapshot.error.clone();
    state.browser.tabs = snapshot.tabs.clone();
    state.browser.active_tab_id = snapshot.active_tab_id.clone();
    if let Some(tab_id) = snapshot.active_tab_id.clone() {
        state.browser.address_tab_id = Some(tab_id);
    }
}

trait BrowserLayoutExt {
    fn browser_layout(&mut self, snapshot: &BrowserState);
}

impl BrowserLayoutExt for AppState {
    fn browser_layout(&mut self, snapshot: &BrowserState) {
        browser_layout(self, snapshot);
    }
}

pub fn scene_browser_navigator_bookmarks(state: &mut AppState) {
    browser_panel_state(
        state,
        vec![
            browser_tab(
                "browser-1",
                "https://github.com/anomalyco/adlo",
                "Adlo repository",
            ),
            browser_tab(
                "browser-2",
                "https://doc.rust-lang.org/book/",
                "The Rust Book",
            ),
        ],
        "browser-1",
    );
    state.browser.tabs[0].can_go_back = true;
    state.browser.tabs[0].can_go_forward = true;
    state.browser.nav_query = TextEdit::new("");
    state.shell.browser_navigator_mode = BrowserNavMode::Bookmarks;
    state.browser.bookmark_transfer_summary =
        Some("Imported 2 bookmarks from bookmarks.html".into());
}

pub fn scene_browser_history(state: &mut AppState) {
    browser_panel_state(
        state,
        vec![browser_tab(
            "browser-1",
            "https://github.com/anomalyco/adlo",
            "Adlo repository",
        )],
        "browser-1",
    );
    state.shell.browser_navigator_mode = BrowserNavMode::History;
}

pub fn scene_browser_search(state: &mut AppState) {
    browser_panel_state(
        state,
        vec![browser_tab(
            "browser-1",
            "https://github.com/anomalyco/adlo",
            "Adlo repository",
        )],
        "browser-1",
    );
    state.shell.browser_navigator_mode = BrowserNavMode::Search;
    state.browser.nav_scope = BrowserSearchScope::All;
    state.browser.nav_query = TextEdit::new("rust");
}

fn download_record(
    id: &str,
    filename: &str,
    state: BrowserDownloadState,
    received: u64,
    total: Option<u64>,
) -> BrowserDownloadRecord {
    BrowserDownloadRecord {
        id: id.into(),
        tab_id: Some("browser-1".into()),
        url: format!("https://example.test/{filename}"),
        filename: filename.into(),
        path: format!("C:/Downloads/{filename}"),
        received_bytes: received,
        total_bytes: total,
        state,
        started_at: 100,
        completed_at: None,
        error: None,
        can_resume: false,
        paused: state == BrowserDownloadState::Paused,
        from_default_path: true,
        file_exists: false,
        mime_type: None,
        etag: None,
        last_modified: None,
    }
}

pub fn scene_browser_downloads(state: &mut AppState) {
    browser_panel_state(
        state,
        vec![browser_tab(
            "browser-1",
            "https://example.test/downloads",
            "Downloads",
        )],
        "browser-1",
    );
    state.browser.downloads.loaded = true;
    state.browser.downloads.open = true;
    state
        .browser
        .downloads
        .apply_settings(BrowserDownloadSettings {
            mode: BrowserDownloadMode::Auto,
            default_dir: "C:/Downloads".into(),
            migrate_tracked_on_change: false,
        });
    let mut active = download_record(
        "d1",
        "adlo-setup.exe",
        BrowserDownloadState::InProgress,
        420_000,
        Some(1_200_000),
    );
    active.file_exists = true;
    let mut paused = download_record(
        "d2",
        "dataset.zip",
        BrowserDownloadState::Paused,
        600_000,
        Some(1_400_000),
    );
    paused.can_resume = true;
    let mut failed = download_record(
        "d3",
        "broken.bin",
        BrowserDownloadState::Failed,
        10_000,
        Some(200_000),
    );
    failed.error = Some("network_failed".into());
    let mut completed = download_record(
        "d4",
        "report.pdf",
        BrowserDownloadState::Completed,
        2048,
        Some(2048),
    );
    completed.completed_at = Some(110);
    completed.file_exists = true;
    completed.from_default_path = false;
    state.browser.downloads.records = vec![active, paused, failed, completed];
}

pub fn scene_browser_bookmark_dialog(state: &mut AppState) {
    browser_panel_state(
        state,
        vec![browser_tab(
            "browser-1",
            "https://example.test/guide",
            "Guide",
        )],
        "browser-1",
    );
    state.browser.bookmark_dialog = Some(crate::features::browser::BrowserBookmarkDialogState {
        url: "https://example.test/guide".into(),
        title: "Guide".into(),
        title_input: TextEdit::new("Guide"),
        selected_folder_id: Some("folder-2".into()),
        creating_folder: false,
        new_folder_name: TextEdit::new(""),
    });
}

pub fn scene_browser_delete_all(state: &mut AppState) {
    browser_panel_state(
        state,
        vec![browser_tab(
            "browser-1",
            "https://github.com/anomalyco/adlo",
            "Adlo repository",
        )],
        "browser-1",
    );
    state.shell.browser_navigator_mode = BrowserNavMode::History;
    state.browser.delete_all_confirm = true;
}

fn plugin(
    id: &str,
    name: &str,
    status: PluginStatus,
    capabilities: &[&str],
    grants: &[&str],
    category: Option<&str>,
) -> PluginSummary {
    PluginSummary {
        id: id.to_string(),
        name: name.to_string(),
        version: "1.0.0".to_string(),
        description: Some(format!("{name} plugin fixture")),
        author: Some("Adlo".to_string()),
        status,
        capabilities: capabilities.iter().map(|value| value.to_string()).collect(),
        grants: grants.iter().map(|value| value.to_string()).collect(),
        consented: true,
        origins: Vec::new(),
        category: category.map(str::to_string),
        panel_entry: capabilities
            .contains(&"panel.ui")
            .then(|| "panel/index.html".to_string()),
        icon: None,
        source_path: format!("E:/sources/{id}"),
        installed_path: format!("E:/data/plugins/{id}"),
        builtin: false,
        tombstone: false,
        installed_at: "1".to_string(),
        error: None,
    }
}

pub fn scene_plugins_navigator(state: &mut AppState) {
    scene_shell(state);
    state.shell.active_tool = ToolId::Plugins;
    state.language = Language::EnUs;
    let alpha = plugin(
        "dev.example.alpha",
        "Alpha",
        PluginStatus::Enabled,
        &["panel.ui", "plugin.storage"],
        &["panel.ui", "plugin.storage"],
        Some("tools"),
    );
    let beta = plugin(
        "dev.example.beta",
        "Beta",
        PluginStatus::Stopped,
        &["panel.ui"],
        &["panel.ui"],
        Some("tools"),
    );
    let gamma = plugin(
        "dev.example.gamma",
        "Gamma",
        PluginStatus::Disabled,
        &["browser.contentScript"],
        &["browser.contentScript"],
        Some("browser"),
    );
    state.plugins.loaded = true;
    state.plugins.plugins = vec![alpha, beta, gamma];
    state.plugins.selected = Some("dev.example.alpha".into());
    state.plugins.categories = vec![
        PluginCategory {
            id: "tools".into(),
            name: "Tools".into(),
            parent: None,
        },
        PluginCategory {
            id: "browser".into(),
            name: "Browser".into(),
            parent: None,
        },
    ];
    state
        .plugins
        .category_by_plugin
        .insert("dev.example.alpha".into(), "tools".into());
    state
        .plugins
        .category_by_plugin
        .insert("dev.example.beta".into(), "tools".into());
    state
        .plugins
        .category_by_plugin
        .insert("dev.example.gamma".into(), "browser".into());
    state.plugins.category_order.insert(
        "tools".into(),
        vec!["dev.example.alpha".into(), "dev.example.beta".into()],
    );
    state
        .plugins
        .category_order
        .insert("browser".into(), vec!["dev.example.gamma".into()]);
    state.plugins.category_expanded.insert("tools".into(), true);
    state
        .plugins
        .category_expanded
        .insert("browser".into(), true);
}
