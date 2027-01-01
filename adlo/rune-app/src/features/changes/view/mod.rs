//! R3a Changes tool: legacy 40px context toolbar, 180px change navigator with
//! tree/list modes and status filters, real empty/loading/error states and a
//! truthful placeholder in the primary pane until R3b supplies diff preview.

use rune::{El, FileDialogOptions, ScrollSpec, TextStyle, col, el, icon, row, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::features::changes::{
    ChangeNode, ChangeState, ChangesMode, DiffLayout, DiffLine, DiffLineKind,
    build_side_by_side_rows, compute_line_diff,
};
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{hint, txt};
use adlo_protocol::WorkspaceChangeKind;

mod helpers;
use helpers::*;
mod toolbar;
use toolbar::*;
mod navigator;
use navigator::*;
mod detail;
use detail::*;
mod overlays;
use overlays::*;

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let mut surface = row()
        .key("changes-surface")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0);
    if !state.changes.navigator_collapsed {
        surface = surface.child(navigator(state, tokens));
    }
    surface = surface.child(primary_detail(state, tokens));
    col()
        .key("changes-panel")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg)
        .child(top_toolbar(state, tokens))
        .child(surface)
}

/// Full-window modal layer for Git commit and destructive-discard dialogs.
pub fn overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    if let Some(path) = &state.changes.discard_file_confirm {
        Some(discard_file_overlay(state, tokens, width, height, path))
    } else if state.changes.discard_all_confirm {
        Some(discard_all_overlay(state, tokens, width, height))
    } else if state.changes.commit_open {
        Some(commit_overlay(state, tokens, width, height))
    } else {
        None
    }
}
