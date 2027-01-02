use super::*;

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
            favicons: BrowserFaviconCache::default(),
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
            library_loaded: false,
            library_loading: false,
            library_error: None,
            library_generation: 0,
            bookmarks: Vec::new(),
            folders: Vec::new(),
            workspace_bookmarks: BTreeMap::new(),
            history: Vec::new(),
            history_retention_days: BROWSER_HISTORY_RETENTION_DAYS,
            history_max_entries: BROWSER_HISTORY_MAX_ENTRIES,
            search_engines: Vec::new(),
            default_search_engine_id: String::new(),
            search_engine_menu_open: false,
            search_engine_form: None,
            search_engine_error: None,
            nav_query: TextEdit::new(""),
            nav_scope: BrowserSearchScope::All,
            nav_expanded: BTreeMap::new(),
            folder_create: None,
            folder_rename: None,
            bookmark_dialog: None,
            bookmark_open_after: None,
            delete_all_confirm: false,
            bookmark_transfer_summary: None,
            bookmark_transfer_error: None,
            page_focus_tab: None,
            ime_preedit: None,
            ime_tab_id: None,
            pointer_positions: BTreeMap::new(),
            test_trace: Vec::new(),
            landing: BrowserLandingSettings::default(),
            shortcut_dialog: ShortcutDialogState::default(),
            manual_port_dialog: ManualPortDialogState::default(),
            port_config_dialog: PortConfigState::default(),
            port_rename: None,
            port_scanning: false,
            port_scan_loaded: false,
            port_scan_error: None,
            port_scan_generation: 0,
            port_scan_pending: None,
            port_details: BTreeMap::new(),
            port_details_errors: BTreeMap::new(),
            port_details_pending: None,
            port_details_generation: 0,
            port_details_open: None,
            background_pixels: None,
            background_loaded_path: None,
            background_loading: false,
            background_error: None,
            background_generation: 0,
            background_dialog_open: false,
            copy_notice: None,
            downloads: downloads::BrowserDownloadsState::default(),
            saved_tabs: Vec::new(),
            restore_queue: VecDeque::new(),
            restore_active: None,
            content_script_marks: BTreeSet::new(),
            nav_drag: None,
            nav_drop_targets: Vec::new(),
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
        self.ingest_favicons();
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
        self.ingest_favicons();
    }

    /// Decode real favicon data URLs from current tab metadata into the
    /// per-origin cache. Invalid/absent payloads are ignored.
    pub fn ingest_favicons(&mut self) {
        for tab in &self.tabs {
            self.favicons.ingest(&tab.url, tab.favicon.as_deref());
        }
    }

    pub fn favicon_for_url(&self, url: &str) -> Option<&rune::Pixels> {
        self.favicons.for_url(url)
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

    pub fn next_library_generation(&mut self) -> u64 {
        self.library_generation = self.library_generation.wrapping_add(1).max(1);
        self.library_generation
    }

    pub fn apply_bookmarks(&mut self, snapshot: BrowserBookmarksSnapshot) {
        self.bookmarks = snapshot.bookmarks;
        self.folders = snapshot.folders;
        self.workspace_bookmarks = snapshot.workspace_bookmarks;
        self.library_error = None;
    }

    pub fn apply_history(&mut self, response: BrowserHistoryResponse) {
        self.history = response.entries;
        self.history_retention_days = response.retention_days;
        self.history_max_entries = response.max_entries;
        self.library_error = None;
    }

    pub fn apply_search_engines(&mut self, snapshot: BrowserSearchEnginesSnapshot) {
        if !snapshot.engines.is_empty() {
            self.search_engines = snapshot.engines;
        }
        if !snapshot.default_engine_id.is_empty() {
            self.default_search_engine_id = snapshot.default_engine_id;
        }
        self.library_error = None;
    }

    /// Selected engine, falling back to built-in Google before the first
    /// library response arrives (offline/empty state never fakes a server
    /// selection, but address resolution still needs a real engine).
    pub fn current_engine(&self) -> BrowserSearchEngine {
        if let Some(engine) = self
            .search_engines
            .iter()
            .find(|engine| engine.id == self.default_search_engine_id)
        {
            return engine.clone();
        }
        if let Some(engine) = default_search_engine(&self.search_engines) {
            return engine.clone();
        }
        builtin_search_engines()
            .into_iter()
            .next()
            .unwrap_or(BrowserSearchEngine {
                id: "google".into(),
                name: "Google".into(),
                url_template: "https://www.google.com/search?q=%s".into(),
                is_built_in: true,
                is_default: true,
                favicon_url: None,
            })
    }

    pub fn is_current_url_bookmarked(&self, url: &str) -> bool {
        is_url_bookmarked(&self.bookmarks, url)
    }

    /// Merged navigator search results: open tabs > bookmarks > history,
    /// deduplicated by strict bookmark URL identity; empty query returns none.
    pub fn search_results(&self) -> Vec<BrowserSearchResult> {
        let query = self.nav_query.text.trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        let matches = |title: &str, url: &str| {
            title.to_lowercase().contains(&query) || url.to_lowercase().contains(&query)
        };
        if self.nav_scope == BrowserSearchScope::Bookmarks {
            return self
                .bookmarks
                .iter()
                .filter(|entry| matches(&entry.title, &entry.url))
                .map(|entry| BrowserSearchResult {
                    title: if entry.title.trim().is_empty() {
                        entry.url.clone()
                    } else {
                        entry.title.clone()
                    },
                    url: entry.url.clone(),
                    source: BrowserSearchSource::Bookmark,
                    tab_id: None,
                    history_id: None,
                })
                .collect();
        }
        if self.nav_scope == BrowserSearchScope::History {
            return self
                .history
                .iter()
                .filter(|entry| matches(&entry.title, &entry.url))
                .map(|entry| BrowserSearchResult {
                    title: if entry.title.trim().is_empty() {
                        entry.url.clone()
                    } else {
                        entry.title.clone()
                    },
                    url: entry.url.clone(),
                    source: BrowserSearchSource::History,
                    tab_id: None,
                    history_id: Some(entry.id.clone()),
                })
                .collect();
        }
        let mut out = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for tab in &self.tabs {
            if is_new_tab_url(&tab.url) || !matches(&tab.title, &tab.url) {
                continue;
            }
            let key = bookmark_url_key(&tab.url);
            if seen.insert(key) {
                out.push(BrowserSearchResult {
                    title: if tab.title.trim().is_empty() {
                        tab.url.clone()
                    } else {
                        tab.title.clone()
                    },
                    url: tab.url.clone(),
                    source: BrowserSearchSource::OpenTab,
                    tab_id: Some(tab.id.clone()),
                    history_id: None,
                });
            }
        }
        for entry in &self.bookmarks {
            if !matches(&entry.title, &entry.url) {
                continue;
            }
            let key = bookmark_url_key(&entry.url);
            if seen.insert(key) {
                out.push(BrowserSearchResult {
                    title: if entry.title.trim().is_empty() {
                        entry.url.clone()
                    } else {
                        entry.title.clone()
                    },
                    url: entry.url.clone(),
                    source: BrowserSearchSource::Bookmark,
                    tab_id: None,
                    history_id: None,
                });
            }
        }
        for entry in &self.history {
            if !matches(&entry.title, &entry.url) {
                continue;
            }
            let key = bookmark_url_key(&entry.url);
            if seen.insert(key) {
                out.push(BrowserSearchResult {
                    title: if entry.title.trim().is_empty() {
                        entry.url.clone()
                    } else {
                        entry.title.clone()
                    },
                    url: entry.url.clone(),
                    source: BrowserSearchSource::History,
                    tab_id: None,
                    history_id: Some(entry.id.clone()),
                });
            }
        }
        out
    }

    pub fn folder(&self, id: &str) -> Option<&BrowserBookmarkFolder> {
        self.folders.iter().find(|folder| folder.id == id)
    }

    /// Descendant folder ids including `id` itself (used for expand-all and
    /// cascade deletion previews).
    pub fn folder_tree_ids(&self, id: &str) -> Vec<String> {
        let mut ids = vec![id.to_string()];
        let mut index = 0;
        while index < ids.len() {
            let parent = ids[index].clone();
            for folder in &self.folders {
                if folder.parent_id.as_deref() == Some(parent.as_str()) && !ids.contains(&folder.id)
                {
                    ids.push(folder.id.clone());
                }
            }
            index += 1;
        }
        ids
    }

    /// Display title helper: real titles win, placeholders fall back to URL/host.
    pub fn display_title(title: &str, url: &str) -> String {
        if !title.trim().is_empty() {
            title.trim().to_string()
        } else {
            let key = adlo_protocol::hostname_from_url(url);
            if key.is_empty() { url.to_string() } else { key }
        }
    }
    /// Apply persisted/new-tab settings, filtering invalid entries.
    pub fn apply_landing_settings(&mut self, settings: BrowserLandingSettings) {
        let sanitized = settings.sanitized();
        let previous_path = self.landing.background.asset_path.clone();
        let previous_mode = self.landing.background.mode;
        self.landing = sanitized;
        if self.landing.background.asset_path != previous_path
            || self.landing.background.mode != previous_mode
        {
            self.background_pixels = None;
            self.background_loaded_path = None;
            self.background_error = None;
            self.background_loading = false;
        }
    }

    pub fn sorted_shortcuts(&self) -> Vec<BrowserShortcut> {
        landing::sorted_shortcuts(&self.landing)
    }

    pub fn sorted_local_ports(&self) -> Vec<BrowserLocalPort> {
        landing::sorted_local_ports(&self.landing)
    }

    pub fn shortcut(&self, id: &str) -> Option<&BrowserShortcut> {
        self.landing
            .shortcuts
            .iter()
            .find(|shortcut| shortcut.id == id)
    }

    pub fn local_port_by_id(&self, id: &str) -> Option<&BrowserLocalPort> {
        self.landing.local_ports.iter().find(|entry| entry.id == id)
    }

    pub fn local_port_by_port(&self, port: u16) -> Option<&BrowserLocalPort> {
        self.landing
            .local_ports
            .iter()
            .find(|entry| entry.port == port)
    }

    pub fn next_port_scan_generation(&mut self) -> u64 {
        self.port_scan_generation = self.port_scan_generation.wrapping_add(1).max(1);
        self.port_scan_generation
    }

    pub fn next_port_details_generation(&mut self) -> u64 {
        self.port_details_generation = self.port_details_generation.wrapping_add(1).max(1);
        self.port_details_generation
    }

    pub fn next_background_generation(&mut self) -> u64 {
        self.background_generation = self.background_generation.wrapping_add(1).max(1);
        self.background_generation
    }

    pub fn clear_background_runtime(&mut self) {
        self.background_pixels = None;
        self.background_loaded_path = None;
        self.background_loading = false;
        self.background_error = None;
        self.background_generation = self.background_generation.wrapping_add(1);
    }

    /// Apply a real scan result: cache endpoint/process details, update health
    /// of existing manual/auto ports and add newly discovered open ports.
    /// Returns whether persisted local-port settings changed.
    pub fn apply_port_scan_response(&mut self, response: &BrowserPortScanResponse) -> bool {
        for entry in &response.ports {
            self.port_details
                .insert(entry.port, details_from_scan_entry(entry));
            self.port_details_errors.remove(&entry.port);
        }
        let mut changed = false;
        for existing in &mut self.landing.local_ports {
            if let Some(entry) = response.ports.iter().find(|entry| {
                entry.port == existing.port && entry.host.eq_ignore_ascii_case(&existing.host)
            }) && existing.healthy != entry.is_open
            {
                existing.healthy = entry.is_open;
                changed = true;
            }
        }
        let mut existing_ids: Vec<String> = self
            .landing
            .local_ports
            .iter()
            .map(|entry| entry.id.clone())
            .collect();
        let mut max_sort = self
            .landing
            .local_ports
            .iter()
            .map(|entry| entry.sort_order)
            .max()
            .unwrap_or(0);
        for entry in &response.ports {
            if !entry.is_open {
                continue;
            }
            let host = if entry.host.trim().is_empty() {
                "localhost"
            } else {
                entry.host.as_str()
            };
            let exists = self
                .landing
                .local_ports
                .iter()
                .any(|port| port.port == entry.port && port.host.eq_ignore_ascii_case(host));
            if exists {
                continue;
            }
            max_sort = max_sort.saturating_add(1);
            let id = unique_id("localport", existing_ids.iter().cloned());
            existing_ids.push(id.clone());
            self.landing.local_ports.push(BrowserLocalPort {
                id,
                host: host.to_string(),
                port: entry.port,
                label: None,
                is_auto_discovered: true,
                healthy: true,
                last_alive_at: 0,
                sort_order: max_sort,
            });
            changed = true;
        }
        if changed {
            self.landing = self.landing.clone().sanitized();
        }
        changed
    }

    pub fn background_needs_load(&self) -> bool {
        self.landing.background.mode == BrowserBackgroundMode::Image
            && self
                .landing
                .background
                .asset_path
                .as_deref()
                .is_some_and(|path| self.background_loaded_path.as_deref() != Some(path))
    }
}
