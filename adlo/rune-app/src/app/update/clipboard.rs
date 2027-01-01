//! clipboard panel actions

use super::shared::*;
use super::*;

pub(super) fn clipboard_thumb_effects(state: &mut AppState) -> Vec<Effect> {
    if state.base_url.is_none() {
        return Vec::new();
    }
    let ids: Vec<String> = state
        .clipboard
        .filtered_items()
        .into_iter()
        .take(state.clipboard.visible_count)
        .filter(|item| {
            item.kind == ClipboardKind::Image
                && !state.clipboard.thumbnails.contains_key(&item.id)
                && !state.clipboard.thumb_requested.contains(&item.id)
        })
        .map(|item| item.id)
        .collect();
    let mut effects = Vec::new();
    for id in ids {
        state.clipboard.thumb_requested.insert(id.clone());
        effects.push(Effect::FetchClipboardThumb(id));
    }
    effects
}

/// Reduce clipboard panel actions actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    match action {
        Action::ClipboardFetch { silent } => {
            if state.base_url.is_none() {
                state.clipboard.loaded = true;
                state.clipboard.loading = false;
                return Vec::new();
            }
            if !silent && !state.clipboard.loaded {
                state.clipboard.loading = true;
            }
            state.clipboard.error = None;
            vec![Effect::FetchClipboard { silent }]
        }
        Action::ClipboardLoaded(response) => {
            state.clipboard.apply_response(response);
            clipboard_thumb_effects(state)
        }
        Action::ClipboardFailed(message) => {
            state.clipboard.loading = false;
            state.clipboard.loaded = true;
            state.clipboard.error = Some(message);
            Vec::new()
        }
        Action::ClipboardSearchToggle => {
            state.clipboard.search_open = !state.clipboard.search_open;
            state.clipboard.reset_page();
            state.clipboard.scroll_y = 0.0;
            state.clipboard.scroll_restored = false;
            clipboard_thumb_effects(state)
        }
        Action::ClipboardMatchCaseToggle => {
            state.clipboard.match_case = !state.clipboard.match_case;
            state.clipboard.reset_page();
            state.clipboard.scroll_y = 0.0;
            state.clipboard.scroll_restored = false;
            clipboard_thumb_effects(state)
        }
        Action::ClipboardWholeWordToggle => {
            state.clipboard.whole_word = !state.clipboard.whole_word;
            state.clipboard.reset_page();
            state.clipboard.scroll_y = 0.0;
            state.clipboard.scroll_restored = false;
            clipboard_thumb_effects(state)
        }
        Action::ClipboardUseRegexToggle => {
            state.clipboard.use_regex = !state.clipboard.use_regex;
            state.clipboard.reset_page();
            state.clipboard.scroll_y = 0.0;
            state.clipboard.scroll_restored = false;
            clipboard_thumb_effects(state)
        }
        Action::ClipboardKindMenuToggle => {
            state.clipboard.kind_menu_open = !state.clipboard.kind_menu_open;
            Vec::new()
        }
        Action::ClipboardKindSelected(kind) => {
            state.clipboard.kind_filter = kind;
            state.clipboard.kind_menu_open = false;
            state.clipboard.reset_page();
            state.clipboard.scroll_y = 0.0;
            state.clipboard.scroll_restored = false;
            clipboard_thumb_effects(state)
        }
        Action::ClipboardShowMore => {
            state.clipboard.visible_count = state
                .clipboard
                .visible_count
                .saturating_add(crate::features::clipboard::PAGE_SIZE);
            clipboard_thumb_effects(state)
        }
        Action::ClipboardClearRequested => {
            state.clipboard.confirm_clear = true;
            Vec::new()
        }
        Action::ClipboardClearDismissed => {
            state.clipboard.confirm_clear = false;
            Vec::new()
        }
        Action::ClipboardClearConfirmed => {
            state.clipboard.confirm_clear = false;
            if state.base_url.is_none() {
                return Vec::new();
            }
            if !state.clipboard.has_active_filter() {
                vec![Effect::ClipboardClear]
            } else {
                state
                    .clipboard
                    .filtered_items()
                    .into_iter()
                    .map(|item| Effect::ClipboardRemove(item.id))
                    .collect()
            }
        }
        Action::ClipboardRemove(id) => {
            if state.base_url.is_some() {
                vec![Effect::ClipboardRemove(id)]
            } else {
                Vec::new()
            }
        }
        Action::ClipboardWrite(id) => {
            if state.base_url.is_some() {
                vec![Effect::ClipboardWrite(id)]
            } else {
                Vec::new()
            }
        }
        Action::ClipboardViewerOpen(id) => {
            state.clipboard.viewer_id = Some(id.clone());
            state.clipboard.edit_id = None;
            state.clipboard.action_error = None;
            state.clipboard.image_zoom = 1.0;
            if state.base_url.is_some()
                && state
                    .clipboard
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .is_some_and(|item| item.kind == ClipboardKind::Image)
                && !state.clipboard.full_images.contains_key(&id)
            {
                vec![Effect::FetchClipboardImage(id)]
            } else {
                Vec::new()
            }
        }
        Action::ClipboardViewerClose => {
            state.clipboard.viewer_id = None;
            state.clipboard.edit_id = None;
            state.clipboard.action_error = None;
            Vec::new()
        }
        Action::ClipboardEditStart(id) => {
            if let Some(item) = state.clipboard.items.iter().find(|item| item.id == id)
                && matches!(item.kind, ClipboardKind::Text | ClipboardKind::Html)
            {
                state.clipboard.edit_id = Some(id);
                state.clipboard.edit_draft =
                    rune::TextEdit::new(item.content.clone().unwrap_or_default());
            }
            Vec::new()
        }
        Action::ClipboardEditSave => {
            let Some(id) = state.clipboard.edit_id.clone() else {
                return Vec::new();
            };
            if state.base_url.is_none() {
                return Vec::new();
            }
            let content = state.clipboard.edit_draft.text.clone();
            vec![Effect::ClipboardUpdate { id, content }]
        }
        Action::ClipboardEditCancel => {
            state.clipboard.edit_id = None;
            state.clipboard.edit_draft = rune::TextEdit::new("");
            Vec::new()
        }
        Action::ClipboardEditUndo => {
            state.clipboard.edit_draft.undo();
            Vec::new()
        }
        Action::ClipboardActionFailed(message) => {
            state.clipboard.loading = false;
            state.clipboard.action_error = Some(message.clone());
            toast(state, ToastKind::Error, message);
            Vec::new()
        }
        Action::ClipboardThumbLoaded { id, bytes } => {
            state.clipboard.thumb_requested.remove(&id);
            if let Some(pixels) = decode_pixels(&bytes) {
                state.clipboard.thumbnails.insert(id, pixels);
            }
            Vec::new()
        }
        Action::ClipboardThumbFailed { id } => {
            state.clipboard.thumb_requested.remove(&id);
            Vec::new()
        }
        Action::ClipboardImageLoaded { id, bytes } => {
            if let Some(pixels) = decode_pixels(&bytes) {
                state.clipboard.full_images.insert(id, pixels);
                state.clipboard.action_error = None;
            } else {
                state.clipboard.action_error =
                    Some(i18n::t(state.language, "clipboard.imageDecodeFailed").to_string());
            }
            Vec::new()
        }
        Action::ClipboardImageFailed(message) => {
            state.clipboard.action_error = Some(message);
            Vec::new()
        }
        Action::ClipboardImageZoomIn => {
            state.clipboard.image_zoom = (state.clipboard.image_zoom * 1.25).min(5.0);
            Vec::new()
        }
        Action::ClipboardImageZoomOut => {
            state.clipboard.image_zoom = (state.clipboard.image_zoom / 1.25).max(0.25);
            Vec::new()
        }
        Action::ClipboardImageZoomReset => {
            state.clipboard.image_zoom = 1.0;
            Vec::new()
        }
        _ => unreachable!("clipboard received an action outside its domain"),
    }
}
