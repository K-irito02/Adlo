//! Per-tab browser event dedup state and favicon cache (cross-platform).

use std::collections::{HashMap, VecDeque};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Per-tab dedup window for `browser-url-changed` emitted from `on_navigation`.
pub(crate) const URL_EMIT_DEDUP_WINDOW: Duration = Duration::from_secs(4);
/// Per-tab dedup window for meta (title/favicon/url) emissions.
#[cfg(any(windows, test))]
pub(crate) const META_DEDUP_WINDOW: Duration = Duration::from_secs(2);
/// Per-tab dedup window for `HistoryChanged` URL emissions.
#[cfg(any(windows, test))]
pub(crate) const HISTORY_DEDUP_WINDOW: Duration = Duration::from_millis(500);
/// Global maximum number of cached favicon entries across all tabs (FIFO).
#[cfg(any(windows, test))]
pub(crate) const FAVICON_CACHE_CAPACITY: usize = 256;

/// Emitted browser metadata tuple returned after per-tab dedup accepts it.
#[cfg(any(windows, test))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MetaEvent {
    pub(crate) title: String,
    pub(crate) favicon: String,
    pub(crate) url: String,
}

/// Per-tab browser event dedup state and favicon cache, testable with an
/// injected clock. A single mutex guards the whole ledger in production.
#[derive(Default)]
pub(crate) struct EventLedger {
    tabs: HashMap<String, TabEventState>,
    favicon_order: VecDeque<(String, String)>,
    favicon_total: usize,
}

#[derive(Default)]
struct TabEventState {
    last_url: Option<(String, Instant)>,
    #[cfg(any(windows, test))]
    last_meta: Option<(String, String, String, Instant)>,
    #[cfg(any(windows, test))]
    last_history: Option<(String, Instant)>,
    favicons: HashMap<String, String>,
}

impl EventLedger {
    /// Creates an empty ledger (production uses the global facade below).
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Returns true when a navigation URL for `tab_id` is outside its 4s dedup
    /// window and records it as the latest emitted URL.
    pub(crate) fn should_emit_navigation(&mut self, tab_id: &str, url: &str, now: Instant) -> bool {
        let state = self.tabs.entry(tab_id.to_string()).or_default();
        if let Some((last_url, last_time)) = state.last_url.as_ref() {
            if last_url == url && now.saturating_duration_since(*last_time) < URL_EMIT_DEDUP_WINDOW
            {
                return false;
            }
        }
        state.last_url = Some((url.to_string(), now));
        true
    }

    #[cfg(any(windows, test))]
    fn should_emit_meta_for_state(
        state: &mut TabEventState,
        url: &str,
        title: &str,
        favicon: &str,
        now: Instant,
    ) -> bool {
        if title.is_empty() {
            return false;
        }
        if let Some((last_url, last_title, last_favicon, last_time)) = state.last_meta.as_ref() {
            if last_url == url
                && last_title == title
                && last_favicon == favicon
                && now.saturating_duration_since(*last_time) < META_DEDUP_WINDOW
            {
                return false;
            }
        }
        state.last_meta = Some((url.to_string(), title.to_string(), favicon.to_string(), now));
        true
    }

    /// Returns true when a meta tuple for `tab_id` is non-empty and outside
    /// its 2s dedup window, then records the tuple.
    #[cfg(any(windows, test))]
    pub(crate) fn should_emit_meta(
        &mut self,
        tab_id: &str,
        url: &str,
        title: &str,
        favicon: &str,
        now: Instant,
    ) -> bool {
        if title.is_empty() {
            return false;
        }
        let state = self.tabs.entry(tab_id.to_string()).or_default();
        Self::should_emit_meta_for_state(state, url, title, favicon, now)
    }

    /// Resolves the tab's cached favicon for `url`, applies the meta dedup
    /// check and records the emission under one ledger lock.
    #[cfg(any(windows, test))]
    pub(crate) fn meta_event_with_cached_favicon(
        &mut self,
        tab_id: &str,
        url: &str,
        title: &str,
        now: Instant,
    ) -> Option<MetaEvent> {
        if title.is_empty() {
            return None;
        }
        let state = self.tabs.entry(tab_id.to_string()).or_default();
        let favicon = if url.is_empty() {
            String::new()
        } else {
            state.favicons.get(url).cloned().unwrap_or_default()
        };
        if !Self::should_emit_meta_for_state(state, url, title, &favicon, now) {
            return None;
        }
        Some(MetaEvent { title: title.to_string(), favicon, url: url.to_string() })
    }

    /// Caches a favicon URI for `tab_id`/`url` and returns whether it changed;
    /// evicts the oldest global entry when the 256-entry cap is exceeded.
    #[cfg(any(windows, test))]
    pub(crate) fn remember_favicon(&mut self, tab_id: &str, url: &str, favicon: &str) -> bool {
        if url.is_empty() {
            return false;
        }
        let unchanged = self
            .tabs
            .get(tab_id)
            .and_then(|state| state.favicons.get(url))
            .is_some_and(|cached| cached == favicon);
        if unchanged {
            return false;
        }
        let is_new_key = {
            let state = self.tabs.entry(tab_id.to_string()).or_default();
            state.favicons.insert(url.to_string(), favicon.to_string()).is_none()
        };
        if is_new_key {
            self.favicon_order.push_back((tab_id.to_string(), url.to_string()));
            self.favicon_total += 1;
            self.evict_favicons_over_capacity();
        }
        true
    }

    #[cfg(any(windows, test))]
    fn evict_favicons_over_capacity(&mut self) {
        while self.favicon_total > FAVICON_CACHE_CAPACITY {
            let Some((old_tab, old_url)) = self.favicon_order.pop_front() else {
                break;
            };
            if let Some(state) = self.tabs.get_mut(&old_tab) {
                if state.favicons.remove(&old_url).is_some() {
                    self.favicon_total -= 1;
                }
            }
        }
    }

    /// Returns true when a history URL for `tab_id` is outside its 500ms dedup
    /// window and records it.
    #[cfg(any(windows, test))]
    pub(crate) fn should_emit_history_changed(
        &mut self,
        tab_id: &str,
        url: &str,
        now: Instant,
    ) -> bool {
        let state = self.tabs.entry(tab_id.to_string()).or_default();
        if let Some((last_url, last_time)) = state.last_history.as_ref() {
            if last_url == url && now.saturating_duration_since(*last_time) < HISTORY_DEDUP_WINDOW {
                return false;
            }
        }
        state.last_history = Some((url.to_string(), now));
        true
    }

    /// Drops all dedup and favicon state owned by `tab_id`.
    pub(crate) fn forget_tab(&mut self, tab_id: &str) {
        if let Some(state) = self.tabs.remove(tab_id) {
            if !state.favicons.is_empty() {
                self.favicon_total = self.favicon_total.saturating_sub(state.favicons.len());
                self.favicon_order.retain(|(tab, _)| tab != tab_id);
            }
        }
    }

    #[cfg(test)]
    fn favicon_count(&self) -> usize {
        self.favicon_total
    }

    #[cfg(test)]
    fn cached_favicon(&self, tab_id: &str, url: &str) -> Option<&str> {
        self.tabs.get(tab_id).and_then(|s| s.favicons.get(url)).map(String::as_str)
    }

    #[cfg(test)]
    fn tracked_tab_count(&self) -> usize {
        self.tabs.len()
    }
}

fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| {
        tracing::warn!("browser event state mutex was poisoned, recovering");
        poisoned.into_inner()
    })
}

static EVENT_LEDGER: LazyLock<Mutex<EventLedger>> =
    LazyLock::new(|| Mutex::new(EventLedger::new()));

fn with_ledger<R>(f: impl FnOnce(&mut EventLedger) -> R) -> R {
    let mut guard = lock_or_recover(&EVENT_LEDGER);
    f(&mut guard)
}

fn normalize_url(raw: &str) -> String {
    let mut s = raw.split('#').next().unwrap_or(raw).to_string();
    if s.len() > 8 && s.ends_with('/') {
        let trimmed = s.trim_end_matches('/');
        if !trimmed.is_empty() {
            s = trimmed.to_string();
        }
    }
    s
}

#[cfg(windows)]
/// Applies per-tab meta dedup for a postMessage/favicon-sourced meta event.
pub(crate) fn record_meta_change(tab_id: &str, url: &str, title: &str, favicon: &str) -> bool {
    let now = Instant::now();
    with_ledger(|ledger| ledger.should_emit_meta(tab_id, url, title, favicon, now))
}

#[cfg(windows)]
/// Resolves cached favicon + per-tab meta dedup for DocumentTitleChanged.
pub(crate) fn meta_event_with_cached_favicon(
    tab_id: &str,
    url: &str,
    title: &str,
) -> Option<MetaEvent> {
    let now = Instant::now();
    with_ledger(|ledger| ledger.meta_event_with_cached_favicon(tab_id, url, title, now))
}

#[cfg(windows)]
/// Stores a FaviconChanged URI in the tab's cache and reports whether it changed.
pub(crate) fn remember_favicon(tab_id: &str, url: &str, favicon: &str) -> bool {
    with_ledger(|ledger| ledger.remember_favicon(tab_id, url, favicon))
}

#[cfg(windows)]
/// Applies per-tab history URL dedup for HistoryChanged.
pub(crate) fn should_emit_history_changed(tab_id: &str, url: &str) -> bool {
    let now = Instant::now();
    with_ledger(|ledger| ledger.should_emit_history_changed(tab_id, url, now))
}

/// Clears all per-tab dedup state and cached favicons when a tab (or its silent
/// WebView) is destroyed.
pub fn forget_tab(tab_id: &str) {
    with_ledger(|ledger| ledger.forget_tab(tab_id));
}

/// Handles an `on_navigation` URL for `tab_id`: rejects unsupported schemes,
/// normalizes the URL, dedups per tab for 4s, and emits through `emit_url`.
pub fn navigation_handler<F: Fn(&str)>(tab_id: &str, url: &url::Url, emit_url: &F) -> bool {
    if url.scheme() != "http" && url.scheme() != "https" && url.scheme() != "file" {
        tracing::debug!(
            tab_id = tab_id,
            scheme = url.scheme(),
            "navigation_handler: non-http(s) scheme, returning false"
        );
        return false;
    }
    let normalized = normalize_url(url.as_str());
    let now = Instant::now();
    let should_emit = with_ledger(|ledger| ledger.should_emit_navigation(tab_id, &normalized, now));
    if should_emit {
        tracing::debug!(
            tab_id = tab_id,
            normalized = %normalized,
            "navigation_handler: EMITTING url-changed event"
        );
        emit_url(&normalized);
    } else {
        tracing::debug!(
            tab_id = tab_id,
            normalized = %normalized,
            "navigation_handler: SKIPPED emit (dedup)"
        );
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::{Arc, Mutex};

    #[test]
    fn navigation_differs_by_tab_and_dedups_within_window() {
        let t0 = Instant::now();
        let mut ledger = EventLedger::new();
        assert!(ledger.should_emit_navigation("tab-a", "https://a.com/x", t0));
        assert!(ledger.should_emit_navigation(
            "tab-b",
            "https://a.com/x",
            t0 + Duration::from_millis(10)
        ));
        assert!(!ledger.should_emit_navigation(
            "tab-a",
            "https://a.com/x",
            t0 + Duration::from_millis(100)
        ));
        assert!(ledger.should_emit_navigation(
            "tab-a",
            "https://a.com/x",
            t0 + Duration::from_millis(4000)
        ));
    }

    #[test]
    fn meta_dedup_differs_by_tab_and_dedups_within_window() {
        let t0 = Instant::now();
        let mut ledger = EventLedger::new();
        assert!(ledger.should_emit_meta(
            "tab-a",
            "https://a.com/",
            "Title",
            "https://a.com/fav.ico",
            t0
        ));
        assert!(ledger.should_emit_meta(
            "tab-b",
            "https://a.com/",
            "Title",
            "https://a.com/fav.ico",
            t0 + Duration::from_millis(10)
        ));
        assert!(!ledger.should_emit_meta(
            "tab-a",
            "https://a.com/",
            "Title",
            "https://a.com/fav.ico",
            t0 + Duration::from_millis(100)
        ));
        assert!(!ledger.should_emit_meta(
            "tab-a",
            "https://a.com/",
            "Title",
            "https://a.com/fav.ico",
            t0 + Duration::from_millis(1999)
        ));
        assert!(ledger.should_emit_meta(
            "tab-a",
            "https://a.com/",
            "Title",
            "https://a.com/fav.ico",
            t0 + Duration::from_millis(2000)
        ));
        // Different title or favicon is a new tuple and emits inside the window.
        assert!(ledger.should_emit_meta(
            "tab-a",
            "https://a.com/",
            "Title 2",
            "https://a.com/fav.ico",
            t0 + Duration::from_millis(2100)
        ));
        assert!(ledger.should_emit_meta(
            "tab-a",
            "https://a.com/",
            "Title 2",
            "https://a.com/fav2.ico",
            t0 + Duration::from_millis(2200)
        ));
    }

    #[test]
    fn meta_dedup_skips_empty_title_without_recording() {
        let t0 = Instant::now();
        let mut ledger = EventLedger::new();
        assert!(!ledger.should_emit_meta("tab-a", "https://a.com/", "", "fav", t0));
        assert!(ledger.should_emit_meta("tab-a", "https://a.com/", "Title", "fav", t0));
        assert!(ledger.meta_event_with_cached_favicon("tab-b", "https://a.com/", "", t0).is_none());
        assert!(
            ledger.meta_event_with_cached_favicon("tab-b", "https://a.com/", "Title", t0).is_some()
        );
    }

    #[test]
    fn title_meta_resolves_cached_favicon_and_dedups_per_tab_under_one_lock() {
        let t0 = Instant::now();
        let mut ledger = EventLedger::new();
        assert!(ledger.remember_favicon("tab-a", "https://a.com/", "https://a.com/fav.ico"));
        let event = ledger
            .meta_event_with_cached_favicon("tab-a", "https://a.com/", "Title", t0)
            .expect("first title event should emit");
        assert_eq!(event.title, "Title");
        assert_eq!(event.favicon, "https://a.com/fav.ico");
        assert_eq!(event.url, "https://a.com/");
        assert!(
            ledger
                .meta_event_with_cached_favicon(
                    "tab-a",
                    "https://a.com/",
                    "Title",
                    t0 + Duration::from_millis(100)
                )
                .is_none()
        );
        // Another tab has no cached favicon yet but emits independently.
        let event_b = ledger
            .meta_event_with_cached_favicon(
                "tab-b",
                "https://a.com/",
                "Title",
                t0 + Duration::from_millis(100),
            )
            .expect("other tab should emit");
        assert_eq!(event_b.favicon, "");
        assert!(
            ledger
                .meta_event_with_cached_favicon(
                    "tab-a",
                    "https://a.com/",
                    "Title",
                    t0 + Duration::from_millis(2000)
                )
                .is_some()
        );
    }

    #[test]
    fn favicon_cache_is_per_tab_and_reports_changes() {
        let mut ledger = EventLedger::new();
        assert!(ledger.remember_favicon("tab-a", "https://a.com/", "fav-1"));
        assert!(!ledger.remember_favicon("tab-a", "https://a.com/", "fav-1"));
        assert!(ledger.remember_favicon("tab-a", "https://a.com/", "fav-2"));
        assert!(ledger.remember_favicon("tab-b", "https://a.com/", "fav-b"));
        assert_eq!(ledger.cached_favicon("tab-a", "https://a.com/"), Some("fav-2"));
        assert_eq!(ledger.cached_favicon("tab-b", "https://a.com/"), Some("fav-b"));
        assert_eq!(ledger.favicon_count(), 2);
        assert!(!ledger.remember_favicon("tab-a", "", "fav"));
        assert_eq!(ledger.favicon_count(), 2);
    }

    #[test]
    fn favicon_cache_evicts_oldest_globally_beyond_capacity() {
        let mut ledger = EventLedger::new();
        for i in 0..FAVICON_CACHE_CAPACITY {
            let tab = if i % 2 == 0 { "tab-even" } else { "tab-odd" };
            let url = format!("https://site.test/{i}");
            assert!(ledger.remember_favicon(tab, &url, "fav"));
        }
        assert_eq!(ledger.favicon_count(), FAVICON_CACHE_CAPACITY);
        assert_eq!(ledger.cached_favicon("tab-even", "https://site.test/0"), Some("fav"));
        assert!(ledger.remember_favicon("tab-odd", "https://site.test/new", "fav"));
        assert_eq!(ledger.favicon_count(), FAVICON_CACHE_CAPACITY);
        assert_eq!(ledger.cached_favicon("tab-even", "https://site.test/0"), None);
        assert_eq!(ledger.cached_favicon("tab-odd", "https://site.test/new"), Some("fav"));
        // Updating an existing entry does not consume extra capacity.
        assert!(ledger.remember_favicon("tab-even", "https://site.test/2", "fav-updated"));
        assert_eq!(ledger.favicon_count(), FAVICON_CACHE_CAPACITY);
        assert_eq!(ledger.cached_favicon("tab-even", "https://site.test/2"), Some("fav-updated"));
        assert_eq!(ledger.cached_favicon("tab-even", "https://site.test/4"), Some("fav"));
    }

    #[test]
    fn forget_tab_clears_all_state_and_favicon_entries() {
        let t0 = Instant::now();
        let mut ledger = EventLedger::new();
        assert!(ledger.should_emit_navigation("tab-x", "https://x.com/", t0));
        assert!(ledger.should_emit_meta("tab-x", "https://x.com/", "T", "fav", t0));
        assert!(ledger.should_emit_history_changed("tab-x", "https://x.com/", t0));
        assert!(ledger.remember_favicon("tab-x", "https://x.com/", "fav"));
        assert!(ledger.should_emit_navigation("tab-y", "https://x.com/", t0));
        assert!(ledger.remember_favicon("tab-y", "https://x.com/", "fav-y"));
        assert_eq!(ledger.tracked_tab_count(), 2);

        ledger.forget_tab("tab-x");
        assert_eq!(ledger.tracked_tab_count(), 1);
        assert_eq!(ledger.favicon_count(), 1);
        assert_eq!(ledger.cached_favicon("tab-x", "https://x.com/"), None);
        assert!(ledger.favicon_order.iter().all(|(tab, _)| tab != "tab-x"));

        let later = t0 + Duration::from_millis(10);
        assert!(ledger.should_emit_navigation("tab-x", "https://x.com/", later));
        assert!(ledger.should_emit_meta("tab-x", "https://x.com/", "T", "fav", later));
        assert!(ledger.should_emit_history_changed("tab-x", "https://x.com/", later));

        assert!(!ledger.should_emit_navigation("tab-y", "https://x.com/", later));
        assert_eq!(ledger.cached_favicon("tab-y", "https://x.com/"), Some("fav-y"));
    }

    #[test]
    fn history_dedup_suppresses_rapid_same_url() {
        let t0 = Instant::now();
        let mut ledger = EventLedger::new();
        assert!(ledger.should_emit_history_changed("tab-dedup-1", "https://a.com", t0));
        assert!(!ledger.should_emit_history_changed(
            "tab-dedup-1",
            "https://a.com",
            t0 + Duration::from_millis(300)
        ));
        assert!(ledger.should_emit_history_changed(
            "tab-dedup-1",
            "https://a.com",
            t0 + Duration::from_millis(600)
        ));
    }

    #[test]
    fn history_dedup_allows_back_to_previous_url_after_window() {
        let t0 = Instant::now();
        let mut ledger = EventLedger::new();
        assert!(ledger.should_emit_history_changed("tab-back-1", "https://a.com", t0));
        assert!(ledger.should_emit_history_changed(
            "tab-back-1",
            "https://b.com",
            t0 + Duration::from_millis(100)
        ));
        assert!(ledger.should_emit_history_changed(
            "tab-back-1",
            "https://a.com",
            t0 + Duration::from_millis(600)
        ));
    }

    #[test]
    fn history_dedup_is_isolated_per_tab() {
        let t0 = Instant::now();
        let mut ledger = EventLedger::new();
        assert!(ledger.should_emit_history_changed("tab-iso-1", "https://a.com", t0));
        assert!(ledger.should_emit_history_changed("tab-iso-2", "https://a.com", t0));
        assert!(!ledger.should_emit_history_changed(
            "tab-iso-1",
            "https://a.com",
            t0 + Duration::from_millis(50)
        ));
    }

    #[test]
    fn forget_tab_removes_history_entry() {
        let t0 = Instant::now();
        let mut ledger = EventLedger::new();
        assert!(ledger.should_emit_history_changed("tab-cleanup", "https://a.com", t0));
        assert!(!ledger.should_emit_history_changed(
            "tab-cleanup",
            "https://a.com",
            t0 + Duration::from_millis(50)
        ));
        ledger.forget_tab("tab-cleanup");
        assert!(ledger.should_emit_history_changed(
            "tab-cleanup",
            "https://a.com",
            t0 + Duration::from_millis(100)
        ));
    }

    #[test]
    fn poisoned_mutex_is_recovered() {
        let ledger = Arc::new(Mutex::new(EventLedger::new()));
        let poisoned = Arc::clone(&ledger);
        let _ = std::thread::spawn(move || {
            let _guard = poisoned.lock().expect("first lock should succeed");
            panic!("poison event ledger");
        })
        .join();
        assert!(ledger.is_poisoned());
        let mut guard = lock_or_recover(&ledger);
        assert!(guard.should_emit_navigation("tab-poison", "https://a.com", Instant::now()));
    }

    #[test]
    fn navigation_handler_allows_file_scheme_for_tauri_local_files() {
        let url = url::Url::parse("file:///D:/Desktop/a.html").expect("file url should parse");
        let allowed = navigation_handler("tab-file-scheme", &url, &|_| {});
        forget_tab("tab-file-scheme");
        assert!(allowed);
    }

    #[test]
    fn navigation_handler_rejects_non_web_scheme() {
        let url = url::Url::parse("mailto:a@b.test").expect("mailto url should parse");
        let emitted = RefCell::new(false);
        let allowed = navigation_handler("tab-mailto", &url, &|_| *emitted.borrow_mut() = true);
        forget_tab("tab-mailto");
        assert!(!allowed);
        assert!(!emitted.into_inner());
    }

    #[test]
    fn navigation_handler_dedups_per_tab_through_global_facade() {
        let url = url::Url::parse("https://global.test/page#frag").expect("http url should parse");
        let emitted = RefCell::new(Vec::new());
        let push = |u: &str| emitted.borrow_mut().push(u.to_string());
        assert!(navigation_handler("tab-nav-global-a", &url, &push));
        assert!(navigation_handler("tab-nav-global-b", &url, &push));
        assert!(navigation_handler("tab-nav-global-a", &url, &push));
        assert_eq!(
            emitted.into_inner(),
            vec!["https://global.test/page".to_string(), "https://global.test/page".to_string()]
        );
        forget_tab("tab-nav-global-a");
        forget_tab("tab-nav-global-b");
    }
}
