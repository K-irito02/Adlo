//! Extra grouped actions for browser navigator drag/drop and reorder flows,
//! kept outside the root `Action` enum body so the frozen enum file stays small.

use super::shared::*;
use super::*;
use crate::features::browser::nav_dnd::{
    BrowserNavDrag, BrowserNavDropTarget, reorder_tab_ids, resolve_browser_nav_drop,
};

#[derive(Clone, Debug)]
pub enum ExtraAction {
    BrowserReorderTabs(Vec<String>),
    BrowserMoveBookmark {
        kind: String,
        id: String,
        target_id: Option<String>,
        zone: String,
    },
    BrowserBookmarksMoved(BrowserBookmarksSnapshot),
    BrowserNavDragStart {
        kind: String,
        id: String,
        x: f32,
        y: f32,
    },
    BrowserNavDragMove {
        x: f32,
        y: f32,
    },
    BrowserNavDragEnd {
        x: f32,
        y: f32,
        cancelled: bool,
    },
    BrowserNavDropTarget {
        kind: String,
        id: String,
        rect: [f32; 4],
    },
}

fn apply_tab_order(state: &mut AppState, ids: Vec<String>) -> Vec<Effect> {
    let valid = ids.len() == state.browser.tabs.len()
        && ids
            .iter()
            .all(|id| state.browser.tabs.iter().any(|tab| &tab.id == id))
        && {
            let unique: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
            unique.len() == ids.len()
        };
    if !valid || ids.is_empty() {
        return Vec::new();
    }
    let old = std::mem::take(&mut state.browser.tabs);
    let mut ordered = Vec::with_capacity(old.len());
    for id in &ids {
        if let Some(index) = old.iter().position(|tab| &tab.id == id) {
            ordered.push(old[index].clone());
        }
    }
    state.browser.tabs = ordered;
    vec![Effect::BrowserReorderTabs { ids }]
}

pub(super) fn reduce(state: &mut AppState, action: ExtraAction) -> Vec<Effect> {
    match action {
        ExtraAction::BrowserReorderTabs(ids) => apply_tab_order(state, ids),
        ExtraAction::BrowserMoveBookmark {
            kind,
            id,
            target_id,
            zone,
        } => {
            if state.base_url.is_none() || id.trim().is_empty() || target_id.is_none() {
                return Vec::new();
            }
            vec![Effect::BrowserMoveBookmark {
                kind,
                id,
                target_id,
                zone,
            }]
        }
        ExtraAction::BrowserBookmarksMoved(snapshot) => {
            state.browser.bookmarks = snapshot.bookmarks;
            state.browser.folders = snapshot.folders;
            state.browser.workspace_bookmarks = snapshot.workspace_bookmarks;
            state.browser.library_error = None;
            Vec::new()
        }
        ExtraAction::BrowserNavDragStart { kind, id, x, y } => {
            state.browser.nav_drag = Some(BrowserNavDrag::new(kind, id, x, y));
            Vec::new()
        }
        ExtraAction::BrowserNavDragMove { x, y } => {
            if let Some(drag) = state.browser.nav_drag.as_mut() {
                drag.update_pointer(x, y);
            }
            Vec::new()
        }
        ExtraAction::BrowserNavDragEnd { x, y, cancelled } => {
            let Some(mut drag) = state.browser.nav_drag.take() else {
                return Vec::new();
            };
            drag.update_pointer(x, y);
            if cancelled || !drag.is_active() {
                return Vec::new();
            }
            let Some(drop) = resolve_browser_nav_drop(&drag, &state.browser.nav_drop_targets, x, y)
            else {
                return Vec::new();
            };
            if drop.kind == "tab" {
                let current: Vec<String> =
                    state.browser.tabs.iter().map(|t| t.id.clone()).collect();
                let Some(ids) = reorder_tab_ids(&current, &drop.id, &drop.target_id, &drop.zone)
                else {
                    return Vec::new();
                };
                return apply_tab_order(state, ids);
            }
            ExtraAction::BrowserMoveBookmark {
                kind: drop.kind,
                id: drop.id,
                target_id: Some(drop.target_id),
                zone: drop.zone,
            }
            .pipe(|action| reduce(state, action))
        }
        ExtraAction::BrowserNavDropTarget { kind, id, rect } => {
            if state
                .browser
                .nav_drop_targets
                .iter()
                .any(|target| target.kind == kind && target.id == id && target.rect == rect)
            {
                return Vec::new();
            }
            state
                .browser
                .nav_drop_targets
                .retain(|target| !(target.kind == kind && target.id == id));
            state
                .browser
                .nav_drop_targets
                .push(BrowserNavDropTarget { kind, id, rect });
            Vec::new()
        }
    }
}

trait Pipe: Sized {
    fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T {
        f(self)
    }
}
impl<T> Pipe for T {}
