//! R5a browser hosts for the right panel and the center area.
//!
//! The view only draws real runtime metadata/frames. Unavailable CEF, offline
//! transport and frame-wait states are shown explicitly instead of a fake page.

use adlo_protocol::{
    BrowserClipboardAction, BrowserClipboardInput, BrowserImeAction, BrowserImeInput,
    BrowserKeyAction, BrowserKeyInput, BrowserModifiers, BrowserPointerAction,
    BrowserPointerButton, BrowserPointerInput, BrowserWheelInput,
};
use rune::{
    El, FileDialogOptions, Icon, PointerButton, ScrollSpec, SurfaceFit, TextStyle, col, el, icon,
    row, text_input,
};

use crate::app::state::{AppState, CenterTabKind};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{button_sm, hint, txt};

use super::{
    BROWSER_HOST_CENTER, BROWSER_HOST_PANEL, BrowserNavMode, BrowserSearchScope,
    BrowserSearchSource, display_title, is_new_tab_url, is_url_bookmarked,
};

/// Right-panel browser tool host: legacy navigator column plus the browser
/// content host. Center browser hosts never render the navigator.
mod helpers;
use helpers::*;
mod toolbar;
use toolbar::*;
mod navigator;
use navigator::*;
mod navigator_modes;
use navigator_modes::*;
mod host;
use host::*;
mod overlays;
use overlays::*;

pub fn panel(state: &AppState, tokens: AdloTokens, toolbar_collapsed: bool) -> El {
    row()
        .key("browser-panel-shell")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg)
        .child(navigator(state, tokens))
        .child(host_view(
            state,
            tokens,
            BROWSER_HOST_PANEL,
            false,
            toolbar_collapsed,
        ))
}

/// Center `CenterTabKind::Browser` host.
pub fn center(state: &AppState, tokens: AdloTokens) -> El {
    host_view(state, tokens, BROWSER_HOST_CENTER, true, false)
}

pub(crate) fn browser_modifiers(mods: rune::Mods) -> BrowserModifiers {
    BrowserModifiers {
        ctrl: mods.ctrl,
        shift: mods.shift,
        alt: mods.alt,
        super_key: mods.logo || (mods.cmd && !mods.ctrl),
    }
}

/// Translate a Rune key event into the engine's logical `key` and printable
/// `text` fields. Returns `None` for keys the page does not receive.
pub(crate) fn browser_key_fields(event: &rune::KeyEvent) -> Option<(String, Option<String>)> {
    match &event.key {
        rune::Key::Text(text) => {
            if text.is_empty() || text.chars().any(char::is_control) {
                None
            } else if text == " " {
                Some(("space".to_string(), Some(" ".to_string())))
            } else {
                Some((text.clone(), Some(text.clone())))
            }
        }
        rune::Key::Enter => Some(("enter".to_string(), None)),
        rune::Key::Backspace => Some(("backspace".to_string(), None)),
        rune::Key::Delete => Some(("delete".to_string(), None)),
        rune::Key::Left => Some(("arrowleft".to_string(), None)),
        rune::Key::Right => Some(("arrowright".to_string(), None)),
        rune::Key::Up => Some(("arrowup".to_string(), None)),
        rune::Key::Down => Some(("arrowdown".to_string(), None)),
        rune::Key::Home => Some(("home".to_string(), None)),
        rune::Key::End => Some(("end".to_string(), None)),
        rune::Key::PageUp => Some(("pageup".to_string(), None)),
        rune::Key::PageDown => Some(("pagedown".to_string(), None)),
        rune::Key::Insert => Some(("insert".to_string(), None)),
        rune::Key::Escape => Some(("escape".to_string(), None)),
        rune::Key::Tab => Some(("tab".to_string(), None)),
        rune::Key::Function(number) => Some((format!("f{number}"), None)),
        rune::Key::Command(ch) => Some((ch.to_ascii_lowercase().to_string(), None)),
        _ => None,
    }
}

/// `App::on_ime` hook for browser page composition. Returns `true` when the
/// focused browser frame consumed the event.
pub fn browser_on_ime(state: &mut AppState, event: &rune::Ime, _tx: &mut rune::Tx) -> bool {
    let Some(tab_id) = state.browser.page_focus_tab.clone() else {
        return false;
    };
    let send = |state: &mut AppState, action: BrowserImeAction, text: String| {
        dispatch(
            state,
            Action::BrowserImeInput(BrowserImeInput {
                tab_id: tab_id.clone(),
                action,
                text,
            }),
        );
    };
    match event {
        rune::Ime::Preedit(text, _cursor, _clauses) => {
            if text.is_empty() {
                if state.browser.ime_composing(&tab_id) {
                    state.browser.clear_ime();
                    send(state, BrowserImeAction::Cancel, String::new());
                }
            } else {
                let action = if state.browser.ime_composing(&tab_id) {
                    BrowserImeAction::Update
                } else {
                    BrowserImeAction::Start
                };
                send(state, action, text.clone());
            }
            true
        }
        rune::Ime::Commit(text) => {
            let composing = state.browser.ime_composing(&tab_id);
            state.browser.clear_ime();
            if !text.is_empty() {
                send(state, BrowserImeAction::Commit, text.clone());
            } else if composing {
                send(state, BrowserImeAction::Cancel, String::new());
            }
            true
        }
        rune::Ime::Enabled => true,
        rune::Ime::Disabled => {
            if state.browser.ime_composing(&tab_id) {
                state.browser.clear_ime();
                send(state, BrowserImeAction::Cancel, String::new());
            }
            true
        }
        rune::Ime::Select(_) => false,
    }
}

/// Full-window modal overlay for browser bookmark and delete-all dialogs.
pub fn overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> Option<El> {
    if let Some(dialog) = delete_all_dialog_overlay(state, tokens, width, height) {
        return Some(dialog);
    }
    bookmark_dialog_overlay(state, tokens, width, height)
}
