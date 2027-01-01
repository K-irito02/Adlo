//! R5e browser downloads popover, settings dialog and pause confirmation.

use adlo_protocol::{BrowserDownloadMode, BrowserDownloadRecord, BrowserDownloadState};
use rune::{El, FileDialogOptions, Icon, ScrollSpec, TextStyle, col, el, icon, row, text_input};

use crate::app::state::{AppState, CenterTabKind, ToolId};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::{format_t, t};
use crate::icons;
use crate::kit::widgets::{button_sm, hint, txt};

/// Window-level overlay for the downloads popover, settings dialog and pause
/// confirmation dialog. Returns `None` when none are open.
mod helpers;
use helpers::*;
mod item;
use item::*;
mod popover;
use popover::*;
mod dialogs;
use dialogs::*;

pub fn overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    let downloads = &state.browser.downloads;
    if !downloads.open && !downloads.settings_dialog_open && downloads.pause_confirm.is_none() {
        return None;
    }
    let mut root = el()
        .key("browser-downloads-overlay")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height);
    if downloads.open {
        root = root
            .child(
                el().key("browser-downloads-scrim")
                    .absolute(0.0, 0.0)
                    .w(width)
                    .h(height)
                    .fill(rune::Color::TRANSPARENT)
                    .on_press(|s: &mut AppState| dispatch(s, Action::BrowserDownloadsClose)),
            )
            .child(popover(state, tokens, height));
    }
    if downloads.settings_dialog_open {
        let (left, top) = modal_position(width, height, 440.0, 300.0);
        root = root
            .child(
                el().key("browser-download-settings-scrim")
                    .absolute(0.0, 0.0)
                    .w(width)
                    .h(height)
                    .fill(tokens.text.alpha(0.22))
                    .on_press(|s: &mut AppState| {
                        dispatch(s, Action::BrowserDownloadSettingsDialogClose)
                    }),
            )
            .child(settings_dialog(state, tokens).absolute(left, top).w(440.0));
    }
    if downloads.pause_confirm.is_some() {
        let (left, top) = modal_position(width, height, 380.0, 200.0);
        root = root
            .child(
                el().key("browser-download-pause-scrim")
                    .absolute(0.0, 0.0)
                    .w(width)
                    .h(height)
                    .fill(tokens.text.alpha(0.22))
                    .on_press(|s: &mut AppState| dispatch(s, Action::BrowserDownloadPauseCancel)),
            )
            .child(pause_dialog(state, tokens).absolute(left, top).w(380.0));
    }
    Some(root)
}
