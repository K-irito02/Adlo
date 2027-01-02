//! Browser panel/center actions, runtime state events, frame fetching and
//! viewport resize coordination. Effects describe all I/O; no reducer arm
//! performs HTTP.

use super::shared::*;
use super::*;

use crate::features::browser::landing::{self, PortDetailsPending, PortRenameState};
use crate::features::browser::{
    BROWSER_HOST_CENTER, BROWSER_HOST_PANEL, BROWSER_RESIZE_EPSILON, BrowserBookmarkDialogState,
    BrowserFolderCreateState, BrowserFolderRenameState, BrowserFrame, BrowserFramePending,
    BrowserHostLayout, BrowserOpenMode, BrowserSearchEngineFormState, BrowserTestTrace,
    SavedBrowserTab, display_title, is_new_tab_url,
};
use adlo_protocol::{
    BrowserAddBookmarkRequest, build_search_url, extract_search_query_from_url,
    is_history_candidate, is_placeholder_title, resolve_address_query,
    validate_search_engine_template,
};

mod actions;
mod helpers;
mod part1;
mod part2;
mod part3;
mod part4;
mod part5;
mod part6;
mod restore;

pub(crate) use actions::*;
pub(super) use helpers::*;
use part1::*;
use part2::*;
use part3::*;
use part4::*;
use part5::*;
use part6::*;
pub(super) use restore::*;

/// Reduce browser actions; returns effects for the root executor.
pub(super) fn reduce(state: &mut AppState, action: Action) -> Vec<Effect> {
    type ReducePart = fn(&mut AppState, Option<Action>) -> (Vec<Effect>, Option<Action>);
    const PARTS: [ReducePart; 6] = [
        reduce_part1,
        reduce_part2,
        reduce_part3,
        reduce_part4,
        reduce_part5,
        reduce_part6,
    ];
    let mut next = Some(action);
    for part in PARTS {
        let (effects, rest) = part(state, next.take());
        if rest.is_none() {
            return effects;
        }
        next = rest;
    }
    Vec::new()
}
