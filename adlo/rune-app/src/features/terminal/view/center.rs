//! Right-panel view, center terminal view and center chooser.

use rune::{El, col, el, icon, row};

use crate::app::state::AppState;
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::i18n::t;
use crate::icons;
use crate::kit::widgets::{hint, txt};

use super::super::shell_display_name;
use super::add_pane::{
    add_pane_menu, add_pane_tooltip, terminal_add_pane_key, terminal_add_pane_pointer_move,
};
use super::body::body;
use super::controls::terminal_button;
use super::group_menu::group_menu;
use super::layout_card::{layout_card, layout_card_scrim};
use super::menus::{more_menu, selector_menu, tab_menu};
use super::navigator::navigator;
use super::toolbar::{center_toolbar, right_toolbar};

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let prefix = "terminal";
    let toolbar = right_toolbar(state, tokens, prefix).on_press_within(|s: &mut AppState| {
        dispatch(s, Action::TerminalClearNavigatorActiveWorkspace);
    });
    let mut surface = row()
        .key(format!("{prefix}-surface"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.terminal_bg);
    if !state.terminal.navigator_collapsed {
        surface = surface.child(navigator(state, tokens, prefix));
    }
    surface = surface.child(
        body(state, tokens, prefix).on_press_within(|s: &mut AppState| {
            dispatch(s, Action::TerminalClearNavigatorActiveWorkspace);
        }),
    );
    let mut root = col()
        .key(format!("{prefix}-panel"))
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg)
        .child(toolbar)
        .child(surface);
    if state.terminal.selector_menu_open {
        root = root.child(
            el().key(format!("{prefix}-shell-menu-scrim"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(|s: &mut AppState| dispatch(s, Action::TerminalToggleSelectorMenu)),
        );
        root = root.child(selector_menu(state, tokens, prefix, 45.0, 36.0));
    }
    if state.terminal.more_menu_open_for(prefix) {
        let host = prefix.to_string();
        root = root.child(
            el().key(format!("{prefix}-more-menu-scrim"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::TerminalToggleMoreMenu {
                            prefix: host.clone(),
                        },
                    );
                }),
        );
        root = root.child(more_menu(state, tokens, prefix));
    }
    if state.terminal.tab_menu.is_some() {
        root = root.child(
            el().key(format!("{prefix}-tab-menu-scrim"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(|s: &mut AppState| dispatch(s, Action::TerminalCloseTabMenu)),
        );
        root = root.child(tab_menu(state, tokens, prefix));
    }
    if state.terminal.group_menu.is_some() {
        root = root.child(
            el().key(format!("{prefix}-group-menu-scrim"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(|s: &mut AppState| dispatch(s, Action::TerminalCloseGroupMenu)),
        );
        root = root.child(group_menu(state, tokens, prefix));
    }
    if state.terminal.add_pane_menu_open_for(prefix) {
        root = root.child(
            el().key(format!("{prefix}-add-pane-menu-scrim"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(|s: &mut AppState| dispatch(s, Action::TerminalCloseAddPaneMenu)),
        );
        root = root.child(add_pane_menu(state, tokens, prefix, false));
    }
    if let Some(tooltip) = add_pane_tooltip(state, tokens, prefix) {
        root = root.child(tooltip);
    }
    if state.terminal.layout_card.is_open(prefix) {
        root = root.child(layout_card_scrim(prefix));
        root = root.child(layout_card(state, tokens, prefix));
    }
    let key_prefix = prefix.to_string();
    let pointer_prefix = prefix.to_string();
    root = root
        .on_key_preview(move |s: &mut AppState, event, tx| {
            terminal_add_pane_key(s, event, &key_prefix, tx)
        })
        .on_pointer_move_local(move |s: &mut AppState, event, _tx| {
            terminal_add_pane_pointer_move(s, &event, &pointer_prefix);
        });
    root
}

pub(super) fn center_chooser(state: &AppState, tokens: AdloTokens, prefix: &str) -> El {
    let language = state.language;
    let shell_label = shell_display_name(&state.terminal.center_effective_profile());
    let workspace_label = state
        .terminal
        .center_workspace_id
        .as_deref()
        .and_then(|id| {
            state
                .files
                .workspaces
                .iter()
                .find(|workspace| workspace.id == id)
        })
        .map(|workspace| workspace.name.clone())
        .unwrap_or_else(|| t(language, "terminal.defaultDirectory").to_string());
    let can_create = state.base_url.is_some() && !state.terminal.creating;
    let return_button = terminal_button(
        tokens,
        &format!("{prefix}-return-entry"),
        t(language, "terminal.returnEntry"),
        false,
        true,
        |s: &mut AppState| dispatch(s, Action::TerminalCenterReturnEntry),
    );
    let type_trigger = row()
        .key(format!("{prefix}-type"))
        .role("button")
        .label(format!(
            "{} · {}",
            t(language, "terminal.shellType"),
            shell_label
        ))
        .help(format!(
            "{} · {}",
            t(language, "terminal.shellType"),
            shell_label
        ))
        .focusable(true)
        .w_full()
        .h(31.0)
        .min_h(31.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .radius(4.0)
        .fill(tokens.bg)
        .border(1.0, tokens.border)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(
            txt(shell_label, tokens.text, 12.0, 400.0)
                .grow(1.0)
                .truncate(),
        )
        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(tokens.text_secondary))
        .on_press(|s: &mut AppState| dispatch(s, Action::TerminalToggleSelectorMenu));
    let workspace_trigger = row()
        .key(format!("{prefix}-workspace"))
        .role("button")
        .label(format!(
            "{} · {}",
            t(language, "terminal.workspace"),
            workspace_label
        ))
        .help(format!(
            "{} · {}",
            t(language, "terminal.workspace"),
            workspace_label
        ))
        .focusable(true)
        .w_full()
        .h(31.0)
        .min_h(31.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .radius(4.0)
        .fill(tokens.bg)
        .border(1.0, tokens.border)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(
            txt(workspace_label, tokens.text, 12.0, 400.0)
                .grow(1.0)
                .truncate(),
        )
        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(tokens.text_secondary))
        .on_press(|s: &mut AppState| dispatch(s, Action::TerminalToggleSelectorMenu));
    let mut create = row()
        .key(format!("{prefix}-create"))
        .role("button")
        .label(t(language, "terminal.new").to_string())
        .help(t(language, "terminal.new").to_string())
        .focusable(can_create)
        .disabled(!can_create)
        .w_full()
        .h(42.0)
        .min_h(42.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(tokens.accent)
        .border(1.0, tokens.accent)
        .hover_fill(tokens.accent_hover)
        .press_fill(tokens.accent_hover)
        .layer_opacity(if can_create { 1.0 } else { 0.45 })
        .child(txt(
            t(language, "terminal.new"),
            tokens.on_accent,
            12.0,
            600.0,
        ));
    if can_create {
        create = create.on_press(|s: &mut AppState| dispatch(s, Action::TerminalCenterCreate));
    }
    let mut card = col()
        .key(format!("{prefix}-chooser-card"))
        .role("group")
        .label(t(language, "terminal.new").to_string())
        .w(360.0)
        .padding(18.0)
        .gap(8.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(12.0, 24.0, rune::Color::BLACK.alpha(0.18))
        .child(txt(
            t(language, "terminal.shellType"),
            tokens.text_secondary,
            11.0,
            600.0,
        ))
        .child(type_trigger)
        .child(txt(
            t(language, "terminal.workspace"),
            tokens.text_secondary,
            11.0,
            600.0,
        ))
        .child(workspace_trigger)
        .child(create);
    if state.base_url.is_none() {
        card = card.child(hint(tokens, t(language, "terminal.offline")));
    }
    let mut root = col()
        .key(format!("{prefix}-panel"))
        .w_full()
        .h_full()
        .min_h(0.0)
        .items_center()
        .justify_center()
        .fill(tokens.bg)
        .child(card)
        .child(
            row()
                .key(format!("{prefix}-chooser-return-row"))
                .absolute(0.0, 8.0)
                .w_full()
                .px(14.0)
                .justify_end()
                .child(return_button),
        );
    if state.terminal.selector_menu_open {
        root = root.child(
            el().key(format!("{prefix}-shell-menu-scrim"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(|s: &mut AppState| dispatch(s, Action::TerminalToggleSelectorMenu)),
        );
        root = root.child(selector_menu(state, tokens, prefix, 180.0, 330.0));
    }
    root
}

pub fn center_view(state: &AppState, tokens: AdloTokens) -> El {
    let prefix = "center-terminal";
    if state.terminal.center_chooser_open {
        return center_chooser(state, tokens, prefix);
    }
    let mut root = col()
        .key(format!("{prefix}-panel"))
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .fill(tokens.bg)
        .child(center_toolbar(state, tokens, prefix))
        .child(body(state, tokens, prefix));
    if state.terminal.more_menu_open_for(prefix) {
        let host = prefix.to_string();
        root = root.child(
            el().key(format!("{prefix}-more-menu-scrim"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::TerminalToggleMoreMenu {
                            prefix: host.clone(),
                        },
                    );
                }),
        );
        root = root.child(more_menu(state, tokens, prefix));
    }
    if state.terminal.add_pane_menu_open_for(prefix) {
        root = root.child(
            el().key(format!("{prefix}-add-pane-menu-scrim"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(|s: &mut AppState| dispatch(s, Action::TerminalCloseAddPaneMenu)),
        );
        root = root.child(add_pane_menu(state, tokens, prefix, true));
    }
    if let Some(tooltip) = add_pane_tooltip(state, tokens, prefix) {
        root = root.child(tooltip);
    }
    if state.terminal.layout_card.is_open(prefix) {
        root = root.child(layout_card_scrim(prefix));
        root = root.child(layout_card(state, tokens, prefix));
    }
    let key_prefix = prefix.to_string();
    let pointer_prefix = prefix.to_string();
    root = root
        .on_key_preview(move |s: &mut AppState, event, tx| {
            terminal_add_pane_key(s, event, &key_prefix, tx)
        })
        .on_pointer_move_local(move |s: &mut AppState, event, _tx| {
            terminal_add_pane_pointer_move(s, &event, &pointer_prefix);
        });
    root
}
