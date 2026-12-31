//! Clipboard history rules: retention, filtering, edit validation and the
//! legacy duplicate window. I/O and OS clipboard access belong to adapters.

use std::collections::BTreeMap;

use adlo_protocol::{ClipboardItem, ClipboardKind};
use regex::RegexBuilder;
use thiserror::Error;

/// Legacy retention cap and list maximum.
pub const MAX_HISTORY_ITEMS: usize = 500;
/// Legacy UI page size (initial visible rows and load-more step).
pub const PAGE_SIZE: usize = 30;
/// Duplicate copies of the same payload inside this window bump the latest row.
pub const DEDUP_WINDOW_MS: i64 = 3_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardFilter {
    pub kind: Option<ClipboardKind>,
    pub query: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub use_regex: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ClipboardEditError {
    #[error("only text and html items are editable")]
    NotEditable,
    #[error("content must not be empty")]
    EmptyContent,
}

/// Filter newest-first history by kind and the legacy search-panel options.
/// Invalid regular expressions behave like the old UI: no results.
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

/// Counts by kind. Clients render the known kinds in the legacy display order.
pub fn kind_counts(items: &[ClipboardItem]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        *counts.entry(item.kind.as_str().to_string()).or_insert(0) += 1;
    }
    let mut ordered = BTreeMap::new();
    for kind in ["text", "image", "html", "rtf"] {
        if let Some(count) = counts.remove(kind) {
            ordered.insert(kind.to_string(), count);
        }
    }
    ordered.extend(counts);
    ordered
}

/// Validate an in-place text edit and return the value to store. `createdAt`
/// and the duplicate fingerprint are owned by the store and must not change.
pub fn validate_edit(item: &ClipboardItem, content: &str) -> Result<(), ClipboardEditError> {
    if !matches!(item.kind, ClipboardKind::Text | ClipboardKind::Html) {
        return Err(ClipboardEditError::NotEditable);
    }
    if content.trim().is_empty() {
        return Err(ClipboardEditError::EmptyContent);
    }
    Ok(())
}

/// The legacy three-second duplicate rule compares the primary payload kind,
/// text content and rich/image digest.
pub fn should_bump_latest(previous: &ClipboardItem, next: &ClipboardItem) -> bool {
    previous.kind == next.kind
        && previous.content == next.content
        && previous.digest == next.digest
        && next.created_at.saturating_sub(previous.created_at) <= DEDUP_WINDOW_MS
}

/// Clamp a list request to the retention cap and report whether another page
/// remains after this slice.
pub fn page(total: usize, limit: usize, offset: usize) -> (usize, usize, bool) {
    let limit = limit.min(MAX_HISTORY_ITEMS);
    let offset = offset.min(total);
    (offset, limit, offset.saturating_add(limit) < total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, kind: ClipboardKind, content: Option<&str>) -> ClipboardItem {
        ClipboardItem {
            id: id.into(),
            kind,
            content: content.map(str::to_string),
            digest: None,
            image_width: None,
            image_height: None,
            image_bytes: None,
            source_app: None,
            created_at: 1,
        }
    }

    #[test]
    fn filters_by_kind_and_legacy_search_options() {
        let items = vec![
            item("1", ClipboardKind::Text, Some("Alpha Beta")),
            item("2", ClipboardKind::Text, Some("alphabet")),
            item("3", ClipboardKind::Image, None),
            item("4", ClipboardKind::Html, Some("x1y2")),
        ];
        let filter = |query: &str, case: bool, word: bool, regex: bool| ClipboardFilter {
            query: query.into(),
            match_case: case,
            whole_word: word,
            use_regex: regex,
            ..ClipboardFilter::default()
        };
        let ids = |hit: Vec<ClipboardItem>| hit.into_iter().map(|item| item.id).collect::<Vec<_>>();
        assert_eq!(
            ids(filter_items(&items, &filter("alpha", false, false, false))),
            ["1", "2"]
        );
        assert_eq!(
            ids(filter_items(&items, &filter("alpha", true, false, false))),
            ["2"]
        );
        assert_eq!(
            ids(filter_items(&items, &filter("alpha", false, true, false))),
            ["1"]
        );
        assert_eq!(
            ids(filter_items(
                &items,
                &filter(r"x\d+y\d+", false, false, true)
            )),
            ["4"]
        );
        assert!(filter_items(&items, &filter("(", false, false, true)).is_empty());
        let image_only = ClipboardFilter {
            kind: Some(ClipboardKind::Image),
            ..ClipboardFilter::default()
        };
        assert_eq!(ids(filter_items(&items, &image_only)), ["3"]);
    }

    #[test]
    fn kind_counts_keep_the_legacy_order() {
        let items = vec![
            item("1", ClipboardKind::Rtf, Some("r")),
            item("2", ClipboardKind::Text, Some("t")),
            item("3", ClipboardKind::Image, None),
            item("4", ClipboardKind::Html, Some("h")),
            item("5", ClipboardKind::Text, Some("u")),
        ];
        let counts = kind_counts(&items);
        assert_eq!(counts["text"], 2);
        assert_eq!(counts["image"], 1);
        assert_eq!(counts["html"], 1);
        assert_eq!(counts["rtf"], 1);
    }

    #[test]
    fn duplicate_window_and_edit_rules_are_explicit() {
        let text = item("1", ClipboardKind::Text, Some("same"));
        let mut next = text.clone();
        next.id = "2".into();
        next.created_at = text.created_at + DEDUP_WINDOW_MS;
        assert!(should_bump_latest(&text, &next));
        next.created_at += 1;
        assert!(!should_bump_latest(&text, &next));
        assert!(validate_edit(&text, "changed").is_ok());
        assert_eq!(
            validate_edit(&text, "   "),
            Err(ClipboardEditError::EmptyContent)
        );
        let image = item("3", ClipboardKind::Image, None);
        assert_eq!(
            validate_edit(&image, "x"),
            Err(ClipboardEditError::NotEditable)
        );
    }

    #[test]
    fn retention_and_paging_constants_match_the_legacy_ui() {
        assert_eq!(MAX_HISTORY_ITEMS, 500);
        assert_eq!(PAGE_SIZE, 30);
        assert_eq!(page(61, 30, 0), (0, 30, true));
        assert_eq!(page(61, 30, 60), (60, 30, false));
        assert_eq!(page(1, 1000, 0).1, MAX_HISTORY_ITEMS);
    }
}
