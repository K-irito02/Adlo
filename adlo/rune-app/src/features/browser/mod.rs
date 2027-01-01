//! R5a browser UI state: real tabs/metadata from the server-owned CEF runtime,
//! latest decoded RGBA frame rendered through `rune::Pixels`, address draft,
//! explicit loading/unavailable states and viewport tracking. No page pixels or
//! metadata are ever fabricated here.

pub mod view;

use std::collections::BTreeMap;

use adlo_protocol::{
    BrowserFocusInput, BrowserImeInput, BrowserKeyInput, BrowserPointerInput, BrowserState,
    BrowserTab, BrowserWheelInput,
};
use rune::TextEdit;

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
    /// Tab whose page frame currently owns Rune keyboard/IME focus.
    pub page_focus_tab: Option<String>,
    /// Active IME preedit for the focused page frame (if composing).
    pub ime_preedit: Option<String>,
    pub ime_tab_id: Option<String>,
    /// Last forwarded viewport pointer position per tab (used for leave events).
    pub pointer_positions: BTreeMap<String, (f32, f32)>,
    /// Test-only trace of forwarded page input.
    pub test_trace: Vec<BrowserTestTrace>,
}

impl Default for BrowserUiState {
    fn default() -> Self {
        Self {
            loaded: false,
            loading: false,
            connected: false,
            engine_version: None,
            error: None,
            tabs: Vec::new(),
            active_tab_id: None,
            address: TextEdit::new(""),
            address_tab_id: None,
            address_synced_url: String::new(),
            creating: false,
            frame: None,
            frame_pending: None,
            frame_generation: 0,
            frame_error: None,
            layouts: BTreeMap::new(),
            resize_pending: BTreeMap::new(),
            page_focus_tab: None,
            ime_preedit: None,
            ime_tab_id: None,
            pointer_positions: BTreeMap::new(),
            test_trace: Vec::new(),
        }
    }
}

impl BrowserUiState {
    pub fn tab(&self, id: &str) -> Option<&BrowserTab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    pub fn active_tab(&self) -> Option<&BrowserTab> {
        self.active_tab_id
            .as_deref()
            .and_then(|id| self.tab(id))
            .or_else(|| self.tabs.first())
    }

    /// Tab id shown in the right panel: the server-active browser tab.
    pub fn panel_tab_id(&self) -> Option<String> {
        self.active_tab_id
            .as_deref()
            .filter(|id| self.tab(id).is_some())
            .map(str::to_string)
            .or_else(|| self.tabs.first().map(|tab| tab.id.clone()))
    }

    /// Latest frame only when it belongs to `tab_id`.
    pub fn frame_for(&self, tab_id: &str) -> Option<&BrowserFrame> {
        self.frame.as_ref().filter(|frame| frame.tab_id == tab_id)
    }

    pub fn frame_pending_for(&self, tab_id: &str) -> bool {
        self.frame_pending
            .as_ref()
            .is_some_and(|pending| pending.tab_id == tab_id)
    }

    pub fn upsert_tab(&mut self, tab: BrowserTab) {
        if let Some(existing) = self.tabs.iter_mut().find(|entry| entry.id == tab.id) {
            *existing = tab;
        } else {
            self.tabs.push(tab);
        }
        if self
            .active_tab_id
            .as_deref()
            .is_none_or(|id| self.tab(id).is_none())
        {
            self.active_tab_id = self.tabs.last().map(|entry| entry.id.clone());
        }
    }

    pub fn remove_tab(&mut self, tab_id: &str) -> Option<BrowserTab> {
        let index = self.tabs.iter().position(|tab| tab.id == tab_id)?;
        let removed = self.tabs.remove(index);
        if self.active_tab_id.as_deref() == Some(tab_id) {
            self.active_tab_id = self
                .tabs
                .get(index.min(self.tabs.len().saturating_sub(1)))
                .or_else(|| self.tabs.last())
                .map(|tab| tab.id.clone());
            if self.tabs.is_empty() {
                self.active_tab_id = None;
            }
        }
        if self
            .frame
            .as_ref()
            .is_some_and(|frame| frame.tab_id == tab_id)
        {
            self.frame = None;
        }
        if self
            .frame_pending
            .as_ref()
            .is_some_and(|pending| pending.tab_id == tab_id)
        {
            self.frame_pending = None;
        }
        self.resize_pending.remove(tab_id);
        self.pointer_positions.remove(tab_id);
        self.clear_page_focus(tab_id);
        Some(removed)
    }

    /// Apply an authoritative `BrowserState` snapshot (HTTP or
    /// `browser.state.changed`).
    pub fn apply_state(&mut self, next: BrowserState) {
        self.loaded = true;
        self.loading = false;
        self.connected = next.connected;
        self.engine_version = next.engine_version;
        self.error = if next.connected {
            None
        } else {
            next.error.clone()
        };
        let previous_active = self.active_tab_id.take();
        self.tabs = next.tabs;
        self.active_tab_id = next
            .active_tab_id
            .filter(|id| self.tabs.iter().any(|tab| &tab.id == id))
            .or_else(|| previous_active.filter(|id| self.tabs.iter().any(|tab| &tab.id == id)))
            .or_else(|| self.tabs.first().map(|tab| tab.id.clone()));
        let keep_tab = |id: &str| self.tabs.iter().any(|tab| tab.id == id);
        if self
            .frame
            .as_ref()
            .is_some_and(|frame| !keep_tab(&frame.tab_id))
        {
            self.frame = None;
        }
        if self
            .frame_pending
            .as_ref()
            .is_some_and(|pending| !keep_tab(&pending.tab_id))
        {
            self.frame_pending = None;
        }
        self.resize_pending.retain(|tab_id, _| keep_tab(tab_id));
        self.pointer_positions.retain(|tab_id, _| keep_tab(tab_id));
        if self
            .page_focus_tab
            .as_deref()
            .is_some_and(|tab_id| !keep_tab(tab_id))
        {
            self.page_focus_tab = None;
        }
        if self
            .ime_tab_id
            .as_deref()
            .is_some_and(|tab_id| !keep_tab(tab_id))
        {
            self.clear_ime();
        }
        if !self.connected {
            // Unavailable sessions never show stale page pixels or metadata.
            self.frame = None;
            self.frame_pending = None;
            self.frame_error = None;
            self.creating = false;
        }
    }

    /// Apply real tab metadata from a route response or `browser.tab.updated`.
    pub fn apply_tab_updated(&mut self, tab: BrowserTab) {
        if let Some(pending) = self.resize_pending.get(&tab.id).copied()
            && (tab.width_pt - pending.width_pt).abs() < BROWSER_RESIZE_EPSILON
            && (tab.height_pt - pending.height_pt).abs() < BROWSER_RESIZE_EPSILON
            && (tab.scale - pending.scale).abs() < 0.001
        {
            self.resize_pending.remove(&tab.id);
        }
        self.upsert_tab(tab);
    }

    pub fn next_frame_generation(&mut self) -> u64 {
        self.frame_generation = self.frame_generation.wrapping_add(1).max(1);
        self.frame_generation
    }

    pub fn trace(&mut self, event: BrowserTestTrace) {
        self.test_trace.push(event);
    }

    /// Whether `tab_id` currently owns page keyboard/IME focus.
    pub fn page_focused(&self, tab_id: &str) -> bool {
        self.page_focus_tab.as_deref() == Some(tab_id)
    }

    /// Whether an IME composition is active for `tab_id`.
    pub fn ime_composing(&self, tab_id: &str) -> bool {
        self.ime_preedit.is_some() && self.ime_tab_id.as_deref() == Some(tab_id)
    }

    /// Drop page focus and any active composition for `tab_id`.
    pub fn clear_page_focus(&mut self, tab_id: &str) -> bool {
        let was_focused = self.page_focus_tab.as_deref() == Some(tab_id);
        if was_focused {
            self.page_focus_tab = None;
        }
        if self.ime_tab_id.as_deref() == Some(tab_id) {
            self.ime_preedit = None;
            self.ime_tab_id = None;
        }
        was_focused
    }

    pub fn clear_ime(&mut self) {
        self.ime_preedit = None;
        self.ime_tab_id = None;
    }

    pub fn layout(&self, host: &str) -> Option<BrowserHostLayout> {
        self.layouts.get(host).copied()
    }

    /// Viewport used for a new tab in `host`; falls back to any measured host
    /// so a tab created from a collapsed/hidden sibling still starts with the
    /// real content size.
    pub fn viewport_for_host(&self, host: &str) -> Option<BrowserViewport> {
        self.layouts
            .get(host)
            .and_then(BrowserHostLayout::viewport)
            .or_else(|| self.layouts.values().find_map(BrowserHostLayout::viewport))
    }
}
