//! Center area: legacy launcher/browser/terminal tab host. The titlebar owns
//! the tab strip; this module renders the active tab's content.

use rune::{El, Icon, col, icon, row};

use crate::app::state::{AppState, CenterTabKind, ConnectionState, Screen};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{Tone, badge, button_sm, card, hint, section_title, txt};
use crate::shell::connection_label;

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let content = if state.screen == Screen::Base {
        base_page(state, tokens)
    } else {
        match state.shell.active_center_tab().map(|tab| tab.kind) {
            Some(CenterTabKind::Launcher) | None => entry_page(state, tokens),
            Some(CenterTabKind::Browser) => crate::features::browser::view::center(state, tokens),
            Some(CenterTabKind::Terminal) => {
                crate::features::terminal::view::center_view(state, tokens)
            }
        }
    };
    col()
        .key("center-pane")
        .role("region")
        .label(t(language, "center.entry.label").to_string())
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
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
        .grow(1.0)
        .padding(16.0)
        .gap(10.0)
        .child(txt(t(language, "base.title"), tokens.text, 24.0, 700.0).key("base-title"))
        .child(hint(tokens, t(language, "base.hint")))
        .child(connection_card(state, tokens))
}

fn entry_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static Icon,
    label: &str,
    grow: bool,
    enabled: bool,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let mut button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .disabled(!enabled)
        .focusable(enabled)
        .h(37.0)
        .py(8.0)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .radius(2.0)
        .layer_opacity(if enabled { 1.0 } else { 0.5 })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(
            row()
                .w(24.0)
                .items_center()
                .justify_center()
                .child(icon(glyph, 16.0).color(tokens.text)),
        )
        .child(txt(label, tokens.text, 14.0, 600.0));
    if enabled {
        button = button.on_press(handler);
    }
    if grow {
        button = button.grow(1.0).min_w(0.0);
    } else {
        button = button.w_full();
    }
    button
}

fn entry_restart(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    enabled: bool,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let mut button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .disabled(!enabled)
        .focusable(enabled)
        .size(32.0, 32.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .layer_opacity(if enabled { 1.0 } else { 0.5 })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(&icons::POWER, 16.0).color(tokens.text_secondary));
    if enabled {
        button = button.on_press(handler);
    }
    button
}

fn entry_page(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let busy = state.harness.dsh.version.busy() || state.dsh.opening || state.dsh.restarting;
    let offline = state.base_url.is_none();
    let unavailable = state
        .harness
        .dsh
        .source_status
        .as_ref()
        .is_some_and(|status| {
            status.version_source.effective == adlo_protocol::HarnessEffectiveSource::None
        });
    let enabled = !busy && !offline;
    let status_text = if state.dsh.opening || state.dsh.restarting || state.dsh.starting {
        t(language, "harness.runtimeStarting").to_string()
    } else if offline {
        t(language, "harness.offline").to_string()
    } else if unavailable {
        t(language, "dsh.openNoVersion").to_string()
    } else if state.dsh.running() {
        t(language, "harness.runtimeRunning").to_string()
    } else {
        t(language, "harness.runtimeStopped").to_string()
    };
    let entries = col()
        .key("launcher-entries")
        .w(244.0)
        .max_w_full()
        .gap(4.0)
        .items_start()
        .child(
            row()
                .key("launcher-entry-dsh-row")
                .w_full()
                .gap(4.0)
                .items_center()
                .child(entry_button(
                    tokens,
                    "entry-open-dsh",
                    &icons::DEEPSEEK,
                    t(language, "center.openDsh"),
                    true,
                    enabled,
                    |s: &mut AppState| dispatch(s, Action::DshOpenRequested),
                ))
                .child(entry_restart(
                    tokens,
                    "entry-dsh-restart",
                    t(language, "center.restartDsh"),
                    enabled,
                    |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::DshRestartRequested {
                                from_launcher: true,
                            },
                        );
                    },
                )),
        )
        .child(entry_button(
            tokens,
            "entry-open-browser",
            &icons::GLOBE,
            t(language, "center.openBrowser"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::CenterOpenBrowser),
        ))
        .child(entry_button(
            tokens,
            "entry-open-terminal",
            &icons::TERMINAL,
            t(language, "center.openTerminal"),
            false,
            true,
            |s: &mut AppState| dispatch(s, Action::CenterOpenTerminal),
        ))
        .child(
            txt(status_text, tokens.text_muted, 11.0, 400.0)
                .key("center-entry-dsh-status")
                .w_full()
                .wrap(),
        );
    col()
        .key("center-entry-page")
        .role("region")
        .label(t(language, "center.entry.label").to_string())
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(24.0)
        .gap(16.0)
        .items_center()
        .justify_center()
        .child(entries)
}
