//! Clipboard-history UI state and pure view projection. The shell renders it;
//! all I/O is performed through app Effects and the transport.

pub mod view;

use std::collections::{BTreeMap, BTreeSet};

use adlo_protocol::{ClipboardItem, ClipboardKind, ClipboardListResponse};
use regex::RegexBuilder;
use rune::{Pixels, TextEdit};

pub const PAGE_SIZE: usize = 30;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardFilter {
    pub kind: Option<ClipboardKind>,
    pub query: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub use_regex: bool,
}

pub struct ClipboardUiState {
    pub items: Vec<ClipboardItem>,
    pub loading: bool,
    pub loaded: bool,
    pub error: Option<String>,
    pub search_open: bool,
    pub search: TextEdit,
    pub match_case: bool,
    pub whole_word: bool,
    pub use_regex: bool,
    pub kind_filter: Option<ClipboardKind>,
    pub kind_menu_open: bool,
    pub visible_count: usize,
    pub confirm_clear: bool,
    pub viewer_id: Option<String>,
    pub edit_id: Option<String>,
    pub edit_draft: TextEdit,
    pub action_error: Option<String>,
    pub thumbnails: BTreeMap<String, Pixels>,
    pub thumb_requested: BTreeSet<String>,
    pub full_images: BTreeMap<String, Pixels>,
    pub image_zoom: f32,
    pub scroll_y: f32,
    pub scroll_restored: bool,
}

impl Default for ClipboardUiState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            loading: false,
            loaded: false,
            error: None,
            search_open: false,
            search: TextEdit::new(""),
            match_case: false,
            whole_word: false,
            use_regex: false,
            kind_filter: None,
            kind_menu_open: false,
            visible_count: PAGE_SIZE,
            confirm_clear: false,
            viewer_id: None,
            edit_id: None,
            edit_draft: TextEdit::new(""),
            action_error: None,
            thumbnails: BTreeMap::new(),
            thumb_requested: BTreeSet::new(),
            full_images: BTreeMap::new(),
            image_zoom: 1.0,
            scroll_y: 0.0,
            scroll_restored: false,
        }
    }
}

impl ClipboardUiState {
    pub fn filter(&self) -> ClipboardFilter {
        ClipboardFilter {
            kind: self.kind_filter,
            query: if self.search_open {
                self.search.text.clone()
            } else {
                String::new()
            },
            match_case: self.match_case,
            whole_word: self.whole_word,
            use_regex: self.use_regex,
        }
    }

    pub fn filtered_items(&self) -> Vec<ClipboardItem> {
        filter_items(&self.items, &self.filter())
    }

    pub fn kind_counts(&self) -> BTreeMap<String, usize> {
        kind_counts(&self.items)
    }

    pub fn viewer_item(&self) -> Option<&ClipboardItem> {
        let id = self.viewer_id.as_deref()?;
        self.items.iter().find(|item| item.id == id)
    }

    pub fn reset_page(&mut self) {
        self.visible_count = PAGE_SIZE;
    }

    pub fn apply_response(&mut self, response: ClipboardListResponse) {
        self.items = response.items;
        self.loading = false;
        self.loaded = true;
        self.error = None;
        if let Some(kind) = self.kind_filter {
            let key = kind.as_str();
            if !response.kind_counts.contains_key(key) {
                self.kind_filter = None;
            }
        }
        if let Some(id) = self.viewer_id.clone()
            && !self.items.iter().any(|item| item.id == id)
        {
            self.viewer_id = None;
            self.edit_id = None;
        }
    }

    pub fn has_active_filter(&self) -> bool {
        self.kind_filter.is_some() || (self.search_open && !self.search.text.trim().is_empty())
    }

    pub fn active_filter_key(&self) -> Option<ClipboardKind> {
        if self.kind_filter.is_some() {
            self.kind_filter
        } else {
            None
        }
    }
}

pub fn filter_items(items: &[ClipboardItem], filter: &ClipboardFilter) -> Vec<ClipboardItem> {
    let by_kind: Vec<&ClipboardItem> = items
        .iter()
        .filter(|item| filter.kind.is_none_or(|kind| item.kind == kind))
        .collect();
    if filter.query.trim().is_empty() {
        return by_kind.into_iter().cloned().collect();
    }
    let source = if filter.use_regex {
        filter.query.clone()
    } else {
        regex::escape(&filter.query)
    };
    let wrapped = if filter.whole_word {
        format!(r"\b{source}\b")
    } else {
        source
    };
    let Ok(pattern) = RegexBuilder::new(&wrapped)
        .case_insensitive(!filter.match_case)
        .build()
    else {
        return Vec::new();
    };
    by_kind
        .into_iter()
        .filter(|item| {
            let source = format!(
                "{}\n{}",
                item.kind.as_str(),
                item.content.as_deref().unwrap_or_default()
            );
            pattern.is_match(&source)
        })
        .cloned()
        .collect()
}

pub fn kind_counts(items: &[ClipboardItem]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        *counts.entry(item.kind.as_str().to_string()).or_insert(0) += 1;
    }
    counts
}
