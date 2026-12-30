//! The Adlo skeleton shell: titlebar, leftbar, center and right panel, plus
//! overlay hosts for the first-run wizard and toasts.

pub mod center;
pub mod leftbar;
pub mod right_panel;
pub mod titlebar;

use rune::{El, col, el, row};

use crate::app::state::{AppState, ConnectionState, Screen, ToastKind};
use crate::app::update::{Action, dispatch};
use crate::design::theme::{AdloTokens, LEFT_WIDTH, RIGHT_MIN, RIGHT_WIDTH};
use crate::features::environment::view::wizard;
use crate::kit::widgets::txt;

/// Root shell view.
pub fn view(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> El {
    let root_key = if state.screen == Screen::Base {
        "base-root"
    } else {
        "shell-root"
    };
    let mut body = row()
        .key("shell-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .shrink()
        .fill(tokens.bg);
    if !state.shell.left_collapsed {
        body = body.child(leftbar::view(state, tokens));
    }
    body = body.child(center::view(state, tokens));
    let panel_width = RIGHT_WIDTH.min(width * 0.5).max(RIGHT_MIN);
    body = body.child(right_panel::view(state, tokens, panel_width));

    let mut root = col()
        .key(root_key)
        .w_full()
        .h_full()
        .fill(tokens.bg)
        .child(titlebar::view(state, tokens, width))
        .child(body);
    if !state.toasts.is_empty() {
        root = root.child(toasts_overlay(state, tokens, width));
    }
    if state.environment.wizard_visible && state.screen != Screen::Gallery {
        root = root.child(wizard::overlay(state, tokens, width, height));
    }
    root
}

/// Connection status label used by the titlebar and center pane.
pub fn connection_label(state: &AppState) -> &'static str {
    match state.connection {
        ConnectionState::Disconnected => crate::i18n::t(state.language, "conn.disconnected"),
        ConnectionState::Connecting => crate::i18n::t(state.language, "conn.connecting"),
        ConnectionState::Connected(_) => crate::i18n::t(state.language, "conn.connected"),
        ConnectionState::Error(_) => crate::i18n::t(state.language, "conn.error"),
    }
}

fn toasts_overlay(state: &AppState, tokens: AdloTokens, width: f32) -> El {
    let mut list = col()
        .key("toasts")
        .absolute((width - 284.0).max(8.0), 44.0)
        .w(276.0)
        .gap(4.0);
    for toast in &state.toasts {
        let (tone, accent) = match toast.kind {
            ToastKind::Info => ("toast.info", tokens.accent),
            ToastKind::Success => ("toast.success", tokens.success),
            ToastKind::Error => ("toast.error", tokens.danger),
        };
        let id = toast.id;
        list = list.child(
            row()
                .key(format!("toast-{id}"))
                .role("status")
                .label(toast.text.clone())
                .w_full()
                .padding(8.0)
                .gap(6.0)
                .items_center()
                .radius(6.0)
                .fill(tokens.surface_raised)
                .border(1.0, tokens.border_strong)
                .hover_fill(tokens.hover)
                .child(
                    txt(
                        format!("{}: {}", crate::i18n::t(state.language, tone), toast.text),
                        accent,
                        12.0,
                        500.0,
                    )
                    .wrap(),
                )
                .on_press(move |s: &mut AppState| dispatch(s, Action::ClearToast(id))),
        );
    }
    list
}

/// A plain 1x1 transparent filler used for flexible gaps.
pub fn spacer() -> El {
    el().grow(1.0)
}

#[allow(dead_code)]
fn _left_width_marker() -> f32 {
    LEFT_WIDTH
}
