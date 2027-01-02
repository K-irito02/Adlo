//! R5a browser UI state: real tabs/metadata from the server-owned CEF runtime,
//! latest decoded RGBA frame rendered through `rune::Pixels`, address draft,
//! explicit loading/unavailable states and viewport tracking. No page pixels or
//! metadata are ever fabricated here.

mod favicon;
mod state;

pub use favicon::decode_favicon_data_url;
pub use favicon::{BrowserFaviconCache, FAVICON_DATA_PREFIX};

pub mod downloads;
pub mod downloads_view;
pub mod landing;
pub mod landing_view;
pub mod nav_dnd;
pub mod restore;
pub mod view;

use nav_dnd::{BrowserNavDrag, BrowserNavDropTarget};
pub use restore::SavedBrowserTab;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use adlo_protocol::{
    BROWSER_HISTORY_MAX_ENTRIES, BROWSER_HISTORY_RETENTION_DAYS, BrowserBackgroundMode,
    BrowserBookmarkEntry, BrowserBookmarkFolder, BrowserBookmarkIndexEntry,
    BrowserBookmarksSnapshot, BrowserFocusInput, BrowserHistoryEntry, BrowserHistoryResponse,
    BrowserImeInput, BrowserKeyInput, BrowserLandingSettings, BrowserLocalPort,
    BrowserPointerInput, BrowserPortDetails, BrowserPortScanResponse, BrowserSearchEngine,
    BrowserSearchEnginesSnapshot, BrowserShortcut, BrowserState, BrowserTab, BrowserWheelInput,
    bookmark_url_key, builtin_search_engines, default_search_engine,
};
use rune::TextEdit;

use landing::{
    ManualPortDialogState, PortConfigState, PortDetailsPending, PortRenameState,
    ShortcutDialogState, details_from_scan_entry, unique_id,
};

/// Right-panel browser host prefix/key namespace.
pub const BROWSER_HOST_PANEL: &str = "browser";
/// Center browser host prefix/key namespace.
pub const BROWSER_HOST_CENTER: &str = "center-browser";

/// Width/height changes under half a point are treated as noise by the resize
/// contract; Rune's own `on_layout` deadband is also half a point.
pub const BROWSER_RESIZE_EPSILON: f32 = 0.5;

/// A measured browser viewport in window points plus display scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrowserViewport {
    pub width_pt: f32,
    pub height_pt: f32,
    pub scale: f32,
}

/// Last laid-out content rect for a browser host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrowserHostLayout {
    pub rect: [f32; 4],
    pub scale: f32,
}

impl BrowserHostLayout {
    pub fn viewport(&self) -> Option<BrowserViewport> {
        let width_pt = self.rect[2];
        let height_pt = self.rect[3];
        if width_pt.is_finite()
            && height_pt.is_finite()
            && width_pt > 0.0
            && height_pt > 0.0
            && self.scale.is_finite()
            && self.scale > 0.0
        {
            Some(BrowserViewport {
                width_pt,
                height_pt,
                scale: self.scale,
            })
        } else {
            None
        }
    }
}

/// Decoded latest browser frame. The pixels are the exact RGBA bytes returned
/// by `/api/v1/browser/frame` for the metadata announced by
/// `browser.frame.updated`.
pub struct BrowserFrame {
    pub tab_id: String,
    /// Tab URL current when the frame bytes were received; used only to show a
    /// real loading indicator while the old frame is retained after navigation.
    pub url: String,
    pub frame_id: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: rune::Pixels,
}

impl BrowserFrame {
    pub fn rgba(&self) -> Vec<u8> {
        self.pixels.rgba()
    }
}

/// In-flight frame fetch guarded by a monotonic generation so stale responses
/// for older frame ids/tabs are ignored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserFramePending {
    pub tab_id: String,
    pub frame_id: u64,
    pub width: u32,
    pub height: u32,
    pub generation: u64,
}

/// Whether an address is the browser's own blank/new-tab URL rather than a
/// loaded page.
pub fn is_new_tab_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("about:blank")
        || trimmed.eq_ignore_ascii_case("about:newtab")
        || trimmed.eq_ignore_ascii_case("adlo://newtab")
}

/// Right-panel browser navigator modes (legacy tree/list collapsed into a
/// folder tree, plus dedicated history and cross-source search modes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrowserNavMode {
    #[default]
    Tabs,
    Bookmarks,
    History,
    Search,
}

impl BrowserNavMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tabs => "tabs",
            Self::Bookmarks => "bookmarks",
            Self::History => "history",
            Self::Search => "search",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "tabs" | "open" => Some(Self::Tabs),
            "bookmarks" | "tree" | "list" => Some(Self::Bookmarks),
            "history" => Some(Self::History),
            "search" => Some(Self::Search),
            _ => None,
        }
    }
}

/// Search mode source filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrowserSearchScope {
    #[default]
    All,
    Bookmarks,
    History,
}

impl BrowserSearchScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Bookmarks => "bookmarks",
            Self::History => "history",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "all" => Some(Self::All),
            "bookmarks" => Some(Self::Bookmarks),
            "history" => Some(Self::History),
            _ => None,
        }
    }
}

/// Where a navigator search result originated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserSearchSource {
    OpenTab,
    Bookmark,
    History,
}

impl BrowserSearchSource {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::OpenTab => "browser.source.open",
            Self::Bookmark => "browser.source.bookmark",
            Self::History => "browser.source.history",
        }
    }
}

/// One merged navigator search result row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserSearchResult {
    pub title: String,
    pub url: String,
    pub source: BrowserSearchSource,
    pub tab_id: Option<String>,
    pub history_id: Option<String>,
}

/// Bookmark-to-folder dialog draft.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserBookmarkDialogState {
    pub url: String,
    pub title: String,
    pub title_input: TextEdit,
    pub selected_folder_id: Option<String>,
    pub creating_folder: bool,
    pub new_folder_name: TextEdit,
}

/// Inline new-folder draft in the navigator.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserFolderCreateState {
    pub parent_id: Option<String>,
    pub name: TextEdit,
}

/// Inline folder rename draft.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserFolderRenameState {
    pub id: String,
    pub name: TextEdit,
}

/// Custom search engine add/edit form draft.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserSearchEngineFormState {
    pub editing_id: Option<String>,
    pub name: TextEdit,
    pub url_template: TextEdit,
    pub error: Option<String>,
}

/// Where opening a URL from the navigator/dialog should navigate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrowserOpenMode {
    /// Focused tab (current center/panel tab) or create one when absent.
    #[default]
    Current,
    /// Always create a fresh browser tab (panel unless a center tab owns it).
    NewTab,
    /// Ensure/use an active center browser tab.
    Center,
}

/// A bookmarked URL identity check using strict bookmark URL equality.
pub fn is_url_bookmarked(bookmarks: &[BrowserBookmarkIndexEntry], url: &str) -> bool {
    if url.trim().is_empty() {
        return false;
    }
    let key = bookmark_url_key(url);
    bookmarks
        .iter()
        .any(|entry| !entry.url.is_empty() && bookmark_url_key(&entry.url) == key)
}

/// Test-observable copy of page input forwarded through the reducer.
#[derive(Clone, Debug, PartialEq)]
pub enum BrowserTestTrace {
    Pointer(BrowserPointerInput),
    Wheel(BrowserWheelInput),
    Key(BrowserKeyInput),
    Ime(BrowserImeInput),
    Focus(BrowserFocusInput),
}

pub struct BrowserUiState {
    /// A `GET /browser/state` answer (or an explicit offline state) has been
    /// observed.
    pub loaded: bool,
    /// A state fetch is currently in flight.
    pub loading: bool,
    pub connected: bool,
    pub engine_version: Option<String>,
    /// Real server/backend error, including unavailable CEF distributions.
    pub error: Option<String>,
    pub tabs: Vec<BrowserTab>,
    pub active_tab_id: Option<String>,
    /// Real favicons decoded from current tab metadata, keyed by origin.
    pub favicons: BrowserFaviconCache,
    /// Shared address bar draft, synced to the focused browser tab.
    pub address: TextEdit,
    pub address_tab_id: Option<String>,
    pub address_synced_url: String,
    /// A `POST /browser/tabs` request is in flight.
    pub creating: bool,
    pub frame: Option<BrowserFrame>,
    pub frame_pending: Option<BrowserFramePending>,
    pub frame_generation: u64,
    pub frame_error: Option<String>,
    pub layouts: BTreeMap<String, BrowserHostLayout>,
    /// Last resize target per tab; cleared when the matching tab metadata
    /// arrives or the request fails.
    pub resize_pending: BTreeMap<String, BrowserViewport>,

    // R5d library state (bookmarks, history, search engines).
    pub library_loaded: bool,
    pub library_loading: bool,
    pub library_error: Option<String>,
    pub library_generation: u64,
    pub bookmarks: Vec<BrowserBookmarkIndexEntry>,
    pub folders: Vec<BrowserBookmarkFolder>,
    pub workspace_bookmarks: BTreeMap<String, Vec<BrowserBookmarkEntry>>,
    pub history: Vec<BrowserHistoryEntry>,
    pub history_retention_days: i64,
    pub history_max_entries: usize,
    pub search_engines: Vec<BrowserSearchEngine>,
    pub default_search_engine_id: String,
    pub search_engine_menu_open: bool,
    pub search_engine_form: Option<BrowserSearchEngineFormState>,
    pub search_engine_error: Option<String>,

    // Navigator interactive state.
    pub nav_query: TextEdit,
    pub nav_scope: BrowserSearchScope,
    pub nav_expanded: BTreeMap<String, bool>,
    pub folder_create: Option<BrowserFolderCreateState>,
    pub folder_rename: Option<BrowserFolderRenameState>,
    pub bookmark_dialog: Option<BrowserBookmarkDialogState>,
    pub bookmark_open_after: Option<String>,
    pub delete_all_confirm: bool,
    /// Result of the last bookmark HTML import/export or its error.
    pub bookmark_transfer_summary: Option<String>,
    pub bookmark_transfer_error: Option<String>,
    /// Tab whose page frame currently owns Rune keyboard/IME focus.
    pub page_focus_tab: Option<String>,
    /// Active IME preedit for the focused page frame (if composing).
    pub ime_preedit: Option<String>,
    pub ime_tab_id: Option<String>,
    /// Last forwarded viewport pointer position per tab (used for leave events).
    pub pointer_positions: BTreeMap<String, (f32, f32)>,
    /// Test-only trace of forwarded page input.
    pub test_trace: Vec<BrowserTestTrace>,
    /// Server-backed new-tab landing settings (shortcuts, local ports,
    /// background config and scan candidate ports).
    pub landing: BrowserLandingSettings,
    pub shortcut_dialog: ShortcutDialogState,
    pub manual_port_dialog: ManualPortDialogState,
    pub port_config_dialog: PortConfigState,
    pub port_rename: Option<PortRenameState>,
    pub port_scanning: bool,
    pub port_scan_loaded: bool,
    pub port_scan_error: Option<String>,
    pub port_scan_generation: u64,
    pub port_scan_pending: Option<u64>,
    pub port_details: BTreeMap<u16, BrowserPortDetails>,
    pub port_details_errors: BTreeMap<u16, String>,
    pub port_details_pending: Option<PortDetailsPending>,
    pub port_details_generation: u64,
    pub port_details_open: Option<u16>,
    pub background_pixels: Option<rune::Pixels>,
    pub background_loaded_path: Option<String>,
    pub background_loading: bool,
    pub background_error: Option<String>,
    pub background_generation: u64,
    pub background_dialog_open: bool,
    pub copy_notice: Option<String>,
    /// R5e download ledger, settings, popover and progress samples.
    pub downloads: downloads::BrowserDownloadsState,
    /// Cross-restart browser tab descriptors + startup restore queue.
    pub saved_tabs: Vec<SavedBrowserTab>,
    pub restore_queue: VecDeque<SavedBrowserTab>,
    pub restore_active: Option<SavedBrowserTab>,
    /// Per-tab URL marks for already requested content-script injection.
    pub content_script_marks: BTreeSet<String>,
    /// Navigator drag session and measured drop targets.
    pub nav_drag: Option<BrowserNavDrag>,
    pub nav_drop_targets: Vec<BrowserNavDropTarget>,
}

/// Free helper used by the reducer and tests: display title for rows.
pub fn display_title(title: &str, url: &str) -> String {
    BrowserUiState::display_title(title, url)
}
