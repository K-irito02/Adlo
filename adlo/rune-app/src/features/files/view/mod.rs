//! R2b right-panel Files tool: real workspace tree, explicit file-operation
//! forms, filename/content search, outline and a read-only document preview.
//! Full editing and previews remain R2c work.

use adlo_protocol::WorkspaceTreeNode;
use rune::{El, FileDialogOptions, ScrollSpec, TextStyle, col, el, icon, row, text_input};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::features::files::{FileEditor, FileOpKind, FilesNavigatorMode, FilesSearchMode};
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{button_sm, hint, txt};

mod menus;
use menus::*;
mod navigator;
use navigator::*;
mod search;
use search::*;
mod tree;
use tree::*;
mod editor;
use editor::*;

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut root = col()
        .key("files-panel")
        .role("region")
        .label(t(language, "workspace.files").to_string())
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(0.0);
    if !state
        .shell
        .toolbar_is_collapsed(crate::app::state::ToolId::Files)
    {
        root = root.child(toolbar(state, tokens));
    }
    if state.files.current.is_none() {
        return root.child(empty(state, tokens));
    }
    let mut surface = row()
        .key("files-surface")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .child(primary_panel(state, tokens));
    if !state.files.navigator_collapsed {
        surface = row()
            .key("files-surface")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .child(navigator_panel(state, tokens))
            .child(primary_panel(state, tokens));
    }
    root.child(surface)
}

/// Legacy-style workspace removal confirmation. The dialog sits above every
/// other shell layer and traps Escape; confirming flushes a dirty editor first.
pub fn remove_overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    let id = state.files.workspace_remove_confirm.as_ref()?;
    let name = state
        .files
        .current
        .as_ref()
        .filter(|workspace| &workspace.id == id)
        .or_else(|| {
            state
                .files
                .workspaces
                .iter()
                .find(|workspace| &workspace.id == id)
        })
        .map(|workspace| workspace.name.clone())
        .unwrap_or_default();
    let language = state.language;
    let title = t(language, "workspace.removeConfirmTitle").to_string();
    let message = crate::i18n::format_t(
        language,
        "workspace.removeConfirmMessage",
        &[("name", &name)],
    );
    let (cancel_fg, cancel_border, confirm_fg, confirm_bg, confirm_border) = if tokens.dark {
        (
            rune::Color::srgb(0xc2bcb0),
            rune::Color::srgb(0xece9e2).alpha(0.2),
            rune::Color::srgb(0xe79a8e),
            rune::Color::srgb(0xd9776a).alpha(0.16),
            rune::Color::srgb(0xd9776a).alpha(0.42),
        )
    } else {
        (
            rune::Color::srgb(0x55524b),
            rune::Color::srgb(0x1f1e1b).alpha(0.18),
            rune::Color::srgb(0x8a2f21),
            rune::Color::srgb(0xa33a2a).alpha(0.1),
            rune::Color::srgb(0xa33a2a).alpha(0.35),
        )
    };
    let cancel = row()
        .key("workspace-remove-cancel")
        .role("button")
        .label(t(language, "workspace.cancel").to_string())
        .focusable(true)
        .h(28.39)
        .px(13.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(rune::Color::TRANSPARENT)
        .border(1.0, cancel_border)
        .hover_brightness(0.96)
        .focus_ring(3.0, 0.0, tokens.focus)
        .child(
            txt(t(language, "workspace.cancel"), cancel_fg, 12.0, 500.0)
                .font(TextStyle::new(12.0, 500.0).lh(14.4)),
        )
        .on_press(|s: &mut AppState| dispatch(s, Action::WorkspaceRemoveCancelled));
    let confirm = row()
        .key("workspace-remove-confirm")
        .role("button")
        .label(t(language, "terminal.removeFromWorkspace").to_string())
        .focusable(true)
        .h(28.39)
        .px(13.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(confirm_bg)
        .border(1.0, confirm_border)
        .hover_brightness(0.96)
        .focus_ring(3.0, 0.0, tokens.focus)
        .child(
            txt(
                t(language, "terminal.removeFromWorkspace"),
                confirm_fg,
                12.0,
                500.0,
            )
            .font(TextStyle::new(12.0, 500.0).lh(14.4)),
        )
        .on_press(|s: &mut AppState| dispatch(s, Action::WorkspaceRemoveConfirmed));
    let dialog = col()
        .key("workspace-remove-dialog")
        .role("dialog")
        .label(title.clone())
        .absolute(
            ((width - 480.0) / 2.0).max(0.0),
            ((height - 174.58) / 2.0).max(0.0),
        )
        .w(480.0)
        .min_h(174.58)
        .padding(16.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border_subtle)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
            tx.focus("workspace-remove-confirm", true);
        })
        .child(
            txt(title.clone(), tokens.text, 14.0, 600.0)
                .key("workspace-remove-title")
                .font(TextStyle::new(14.0, 600.0).lh(21.0))
                .h(21.0),
        )
        .child(el().w_full().h(8.0).shrink())
        .child(
            txt(message, tokens.text_secondary, 12.0, 400.0)
                .key("workspace-remove-message")
                .font(TextStyle::new(12.0, 400.0).lh(16.8))
                .wrap(),
        )
        .child(el().w_full().h(16.0).shrink())
        .child(
            row()
                .w_full()
                .h(28.39)
                .gap(8.0)
                .items_center()
                .justify_end()
                .child(cancel)
                .child(confirm),
        );
    let scrim = el()
        .key("workspace-remove-scrim")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.text.alpha(0.2))
        .on_press(|s: &mut AppState| dispatch(s, Action::WorkspaceRemoveCancelled));
    Some(
        el().key("workspace-remove-layer")
            .absolute(0.0, 0.0)
            .w(width)
            .h(height)
            .child(scrim)
            .child(dialog),
    )
}
