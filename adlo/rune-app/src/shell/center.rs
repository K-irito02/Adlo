//! Center area: entry placeholder and the M0 base connection page.

use rune::{El, col, row};

use crate::app::state::{AppState, ConnectionState, Screen};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::kit::widgets::{Tone, badge, button_sm, card, hint, section_title, txt};
use crate::shell::connection_label;

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let content = if state.screen == Screen::Base {
        base_page(state, tokens)
    } else {
        shell_entry(state, tokens)
    };
    col()
        .key("center-pane")
        .role("region")
        .label(t(language, "shell.center.entry").to_string())
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .padding(16.0)
        .gap(12.0)
        .fill(tokens.bg)
        .child(content)
}

fn connection_card(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let tone = match state.connection {
        ConnectionState::Connected(_) => Tone::Success,
        ConnectionState::Connecting => Tone::Warning,
        ConnectionState::Disconnected => Tone::Neutral,
        ConnectionState::Error(_) => Tone::Danger,
    };
    let mut card = card(tokens, "center-connection").child(
        row()
            .w_full()
            .items_center()
            .justify_between()
            .gap(6.0)
            .child(section_title(tokens, t(language, "base.health")))
            .child(badge(
                tokens,
                "base-connection-status",
                connection_label(state),
                tone,
            )),
    );
    match &state.connection {
        ConnectionState::Connected(info) => {
            card = card
                .child(
                    hint(
                        tokens,
                        format!(
                            "Protocol v{} · 127.0.0.1:{}",
                            adlo_protocol::PROTOCOL_VERSION,
                            info.port
                        ),
                    )
                    .key("base-protocol"),
                )
                .child(
                    hint(
                        tokens,
                        format!("{}: {}", t(language, "base.dataDir"), info.data_dir),
                    )
                    .key("base-data-dir"),
                )
                .child(
                    hint(tokens, format!("adlo-server v{}", info.version))
                        .key("base-server-version"),
                );
        }
        ConnectionState::Connecting => {
            card = card.child(hint(tokens, t(language, "base.protocol")));
        }
        ConnectionState::Disconnected => {
            card = card
                .child(hint(tokens, t(language, "conn.disconnected")))
                .child(button_sm::<AppState>(
                    tokens,
                    "base-retry",
                    t(language, "common.retry"),
                    false,
                    state.base_url.is_some(),
                    |s| dispatch(s, Action::RetryBootstrap),
                ));
        }
        ConnectionState::Error(message) => {
            card = card
                .child(
                    txt(message.clone(), tokens.danger, 12.0, 400.0)
                        .wrap()
                        .key("base-connection-error"),
                )
                .child(button_sm::<AppState>(
                    tokens,
                    "base-retry",
                    t(language, "common.retry"),
                    false,
                    true,
                    |s| dispatch(s, Action::RetryBootstrap),
                ));
        }
    }
    card
}

fn base_page(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    col()
        .key("base-page")
        .w_full()
        .gap(10.0)
        .child(txt(t(language, "base.title"), tokens.text, 24.0, 700.0).key("base-title"))
        .child(hint(tokens, t(language, "base.hint")))
        .child(connection_card(state, tokens))
}

fn shell_entry(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    col()
        .key("center-entry-page")
        .w_full()
        .gap(10.0)
        .child(section_title(tokens, t(language, "shell.center.entry")))
        .child(hint(tokens, t(language, "shell.center.hint")))
        .child(connection_card(state, tokens))
}
