//! 36-point titlebar with panel collapse controls and connection badges.

use rune::{El, col, row};

use crate::app::state::{AppState, ConnectionState};
use crate::app::update::{Action, dispatch};
use crate::design::theme::{AdloTokens, TITLEBAR_HEIGHT};
use crate::i18n::t;
use crate::kit::widgets::{Tone, badge, icon_button, txt};
use crate::shell::{connection_label, spacer};

pub fn view(state: &AppState, tokens: AdloTokens, _width: f32) -> El {
    let language = state.language;
    let connection_tone = match state.connection {
        ConnectionState::Connected(_) => Tone::Success,
        ConnectionState::Connecting => Tone::Warning,
        ConnectionState::Disconnected => Tone::Neutral,
        ConnectionState::Error(_) => Tone::Danger,
    };
    let left_label = if state.shell.left_collapsed {
        t(language, "tool.expandLeft")
    } else {
        t(language, "tool.collapseLeft")
    };
    let right_label = if state.shell.right_collapsed {
        t(language, "tool.expandRight")
    } else {
        t(language, "tool.collapseRight")
    };
    let content = row()
        .w_full()
        .h_full()
        .padding(6.0)
        .gap(6.0)
        .items_center()
        .child(txt("Adlo", tokens.text, 14.0, 700.0).key("titlebar-title"))
        .child(icon_button::<AppState>(
            tokens,
            "titlebar-toggle-left",
            "L",
            left_label,
            !state.shell.left_collapsed,
            true,
            24.0,
            false,
            |s| dispatch(s, Action::ToggleLeft),
        ))
        .child(spacer())
        .child(badge(
            tokens,
            "titlebar-connection",
            connection_label(state),
            connection_tone,
        ))
        .child(badge(
            tokens,
            "titlebar-events",
            format!(
                "{}: {}",
                t(language, "conn.events"),
                if state.ws_connected {
                    t(language, "conn.events.ok")
                } else {
                    t(language, "conn.events.off")
                }
            ),
            if state.ws_connected {
                Tone::Success
            } else {
                Tone::Neutral
            },
        ))
        .child(icon_button::<AppState>(
            tokens,
            "titlebar-toggle-right",
            "R",
            right_label,
            !state.shell.right_collapsed,
            true,
            24.0,
            false,
            |s| dispatch(s, Action::ToggleRight),
        ));
    col()
        .key("titlebar")
        .role("region")
        .label("Titlebar")
        .w_full()
        .h(TITLEBAR_HEIGHT)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .child(content)
}
