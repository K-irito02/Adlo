//! Right-panel and center terminal toolbars.

use rune::{El, el, row};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;

use super::add_pane::add_pane_button;
use super::controls::{IconButton, custom_layout_button, icon_button, layout_toggle, shell_pill};
use super::geometry::host_tab_id;

pub(super) fn right_toolbar(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let nav_label = t(language, "terminal.navigatorToggle");
    let auto_label = t(language, "terminal.autoLayout");
    let host_tab = host_tab_id(state, prefix);
    row()
        .key(format!("{prefix}-toolbar"))
        .role("toolbar")
        .label(t(language, "tool.terminal").to_string())
        .w_full()
        .h(41.0)
        .min_h(41.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .fill(tokens.bg)
        .child(icon_button(
            tokens,
            IconButton {
                key: &format!("{prefix}-navigator-toggle"),
                glyph: if state.terminal.navigator_collapsed {
                    &icons::PANEL_LEFT
                } else {
                    &icons::PANEL_LEFT_CLOSE
                },
                label: nav_label,
                help: nav_label,
                enabled: true,
                active: false,
                size: 28.0,
            },
            |s: &mut AppState| dispatch(s, Action::TerminalToggleNavigator),
        ))
        .child(el().w(1.0).h(18.0).fill(tokens.border))
        .child(shell_pill(state, tokens, prefix))
        .child(layout_toggle(state, tokens, prefix, 30.0))
        .child(icon_button(
            tokens,
            IconButton {
                key: &format!("{prefix}-auto-layout"),
                glyph: &icons::AUTO_LAYOUT,
                label: auto_label,
                help: auto_label,
                enabled: host_tab.is_some(),
                active: false,
                size: 28.0,
            },
            {
                let tab_id = host_tab.clone();
                move |s: &mut AppState| {
                    if let Some(tab_id) = tab_id.clone() {
                        dispatch(s, Action::TerminalAutoLayout { tab_id });
                    }
                }
            },
        ))
        .child(add_pane_button(state, tokens, prefix, false))
        .child(custom_layout_button(state, tokens, prefix))
        .child(el().grow(1.0))
        .child(icon_button(
            tokens,
            IconButton {
                key: &format!("{prefix}-more"),
                glyph: &icons::MORE_VERTICAL,
                label: t(language, "terminal.moreActions"),
                help: t(language, "terminal.moreActions"),
                enabled: true,
                active: state.terminal.more_menu_open_for(prefix),
                size: 28.0,
            },
            {
                let host = prefix.to_string();
                move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::TerminalToggleMoreMenu {
                            prefix: host.clone(),
                        },
                    );
                }
            },
        ))
}

pub(super) fn center_toolbar(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let auto_label = t(language, "terminal.autoLayout");
    let host_tab = host_tab_id(state, prefix);
    row()
        .key(format!("{prefix}-toolbar"))
        .role("toolbar")
        .label(t(language, "tool.terminal").to_string())
        .w_full()
        .h(31.0)
        .min_h(31.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .fill(tokens.bg)
        .child(layout_toggle(state, tokens, prefix, 28.0))
        .child(icon_button(
            tokens,
            IconButton {
                key: &format!("{prefix}-auto-layout"),
                glyph: &icons::AUTO_LAYOUT,
                label: auto_label,
                help: auto_label,
                enabled: host_tab.is_some(),
                active: false,
                size: 28.0,
            },
            {
                let tab_id = host_tab.clone();
                move |s: &mut AppState| {
                    if let Some(tab_id) = tab_id.clone() {
                        dispatch(s, Action::TerminalAutoLayout { tab_id });
                    }
                }
            },
        ))
        .child(add_pane_button(state, tokens, prefix, true))
        .child(custom_layout_button(state, tokens, prefix))
        .child(el().grow(1.0))
        .child(icon_button(
            tokens,
            IconButton {
                key: &format!("{prefix}-more"),
                glyph: &icons::MORE_VERTICAL,
                label: t(language, "terminal.moreActions"),
                help: t(language, "terminal.moreActions"),
                enabled: true,
                active: state.terminal.more_menu_open_for(prefix),
                size: 30.0,
            },
            {
                let host = prefix.to_string();
                move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::TerminalToggleMoreMenu {
                            prefix: host.clone(),
                        },
                    );
                }
            },
        ))
}
